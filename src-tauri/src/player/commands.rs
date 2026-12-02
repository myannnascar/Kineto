use crate::AppState;
use crate::jellyfin::client::{AudioStream, SubStream};
use crate::platform;
use crate::player::core::{MpvLib, PlayerCore};
use crate::player::subadj::SubAdj;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use tauri::utils::config::{BackgroundThrottlingPolicy, Color};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

static MPV_LIB: OnceLock<Arc<MpvLib>> = OnceLock::new();

fn mpv_lib() -> Result<Arc<MpvLib>, String> {
    if let Some(l) = MPV_LIB.get() {
        return Ok(l.clone());
    }
    let path =
        platform::mpv_lib_path().ok_or("未找到 libmpv-2.dll（请运行 scripts/fetch-mpv.ps1）")?;
    let lib = MpvLib::load(&path)?;
    let _ = MPV_LIB.set(lib.clone());
    Ok(lib)
}

fn with_player<T>(
    app: &AppState,
    f: impl FnOnce(&mut PlayerCore) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = app.player.lock().unwrap();
    let core = guard.as_mut().ok_or("播放器未启动")?;
    f(core)
}

/// Ensure the mpv instance exists (created against the video host window).
fn ensure_player(app: &AppState) -> Result<(), String> {
    if app.player.lock().unwrap().is_some() {
        return Ok(());
    }
    let wid = *app.host_hwnd.lock().unwrap();
    if wid == 0 {
        return Err("视频宿主窗口不可用".into());
    }
    let mut core = PlayerCore::new(mpv_lib()?, wid)?;
    core.spawn_event_loop(app.app_handle.clone());
    *app.player.lock().unwrap() = Some(core);
    Ok(())
}

/// CSS chrome height inside the player window (.player-head 64 + .osc 64).
/// (M3: chrome now overlays the video — window size == video display size.)

/// Compute a logical inner size fitting the video into the work area.
fn fit_logical(app: &AppHandle, vw: f64, vh: f64) -> (f64, f64, f64) {
    let (mut scale, mut wa_w, mut wa_h) = (1.0f64, 1920.0, 1080.0);
    if let Some(Some(m)) = app
        .get_webview_window("player")
        .or_else(|| app.get_webview_window("main"))
        .and_then(|w| w.current_monitor().ok())
    {
        scale = m.scale_factor().max(0.5);
        let wa = m.work_area();
        wa_w = wa.size.width as f64 / scale;
        wa_h = wa.size.height as f64 / scale;
    }
    let w = (vw / scale).min(wa_w);
    let h = (vh / scale).min(wa_h);
    (w.max(320.0), h.max(240.0), scale)
}

/// Open (or reuse) the player window and start playback with server resume.
/// `transcode` (M4-3): None = ask the server (SupportsDirectPlay), Some(true) =
/// force the HLS fallback, Some(false) = force direct play.
#[tauri::command]
pub async fn player_open(
    item_id: String,
    transcode: Option<bool>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Value, String> {
    let client = state.client.lock().unwrap().clone().ok_or("未登录")?;
    let info = client.playback_info(&item_id).await?;

    // Server-authoritative source & resume position.
    let ms = info
        .get("MediaSources")
        .and_then(|m| m.get(0))
        .ok_or("服务器未返回可用播放源")?;
    let ms_id = ms
        .get("Id")
        .and_then(Value::as_str)
        .ok_or("MediaSource 无 Id")?;
    let play_session_id = info
        .get("PlaySessionId")
        .and_then(Value::as_str)
        .map(String::from);
    let play_state_ticks = info
        .get("PlayState")
        .and_then(|p| p.get("PositionTicks"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    // M4-3 (user decision 2026-11-25): a desktop mpv player must NOT transcode
    // unless it has to — server-side jobs cost CPU/bitrate and cap quality.
    // `SupportsDirectPlay` is deliberately ignored: it is computed for browser
    // clients, while mpv demuxes/decodes essentially everything Jellyfin can
    // hand out. So: direct play always, HLS only when explicitly asked (the
    // frontend does that once after mpv reports END_FILE reason=ERROR).
    let src_bitrate = ms.get("Bitrate").and_then(Value::as_i64).unwrap_or(0);
    let use_hls = transcode == Some(true);

    // Jellyfin 12.x: PlaybackInfo.PlayState AND MediaSources[].UserData are
    // null (curl-verified), so the resume point comes from the item's own
    // UserData.PlaybackPositionTicks — plus the real resolution & runtime.
    let meta = client.item_meta(&item_id).await;
    let (vw, vh) = match &meta {
        Some(m) if m.width > 0 && m.height > 0 => (m.width as f64, m.height as f64),
        _ => (1280.0, 720.0), // audio-only / unknown fallback
    };
    let runtime_ticks = meta.as_ref().map(|m| m.runtime_ticks).unwrap_or(0);
    // Cache the server's audio streams for the track menu + aid->Index mapping
    // (menu naming is server-authoritative; mpv ids are container-local).
    *state.jf_audio.lock().unwrap() = meta
        .as_ref()
        .map(|m| m.audio_streams.clone())
        .unwrap_or_default();
    state.track_map.lock().unwrap().clear();
    *state.jf_subs.lock().unwrap() = meta
        .as_ref()
        .map(|m| m.sub_streams.clone())
        .unwrap_or_default();
    state.sub_map.lock().unwrap().clear();
    state.sub_added.lock().unwrap().clear();
    // Server-authoritative resume: whichever report is further along.
    let mut pos_ticks = play_state_ticks.max(meta.as_ref().map(|m| m.resume_ticks).unwrap_or(0));
    // Ignore crumbs, and restart when the stored point is effectively the end
    // (mpv would hit eof on the first frame and re-mark the item played).
    if pos_ticks < 10_000_000
        || (runtime_ticks > 0 && pos_ticks >= runtime_ticks.saturating_sub(10_000_000))
    {
        pos_ticks = 0;
    }
    // HLS variants are bitrate-capped by the server (default 640kbps!), so hand
    // it the source bitrate with headroom — we want a remux, not a downscale.
    let url = if use_hls {
        client.hls_url(
            &item_id,
            ms_id,
            play_session_id.as_deref(),
            Some((src_bitrate as f64 * 1.3) as i64),
        )
    } else {
        client.stream_url(&item_id, ms_id)
    };
    *state.transcode.lock().unwrap() = use_hls;

    // Open (or resize) the "player" window to the video display size. The
    // window is TRANSPARENT: the native video popup is z-ordered directly
    // below it, so the webview's translucent OSC/title bars overlay the video.
    let (w_l, h_l, scale) = fit_logical(&app, vw, vh);
    let fresh = app.get_webview_window("player").is_none();
    let win = match app.get_webview_window("player") {
        Some(w) => {
            let cur = w.inner_size().map_err(|e| e.to_string())?;
            let want = ((w_l * scale) as u32, (h_l * scale) as u32);
            if cur.width != want.0 || cur.height != want.1 {
                // A maximized OR fullscreen frameless window ignores
                // set_size; leave both states before resizing.
                // M26: these desktop window state APIs do not exist on iOS.
                #[cfg(not(target_os = "ios"))]
                {
                    if w.is_maximized().unwrap_or(false) {
                        let _ = w.unmaximize();
                    }
                    if w.is_fullscreen().unwrap_or(false) {
                        let _ = w.set_fullscreen(false);
                    }
                }
                let _ = w.set_size(tauri::PhysicalSize::new(want.0, want.1));
                #[cfg(not(target_os = "ios"))]
                let _ = w.center();
            }
            w
        }
        None => {
            let builder = WebviewWindowBuilder::new(&app, "player", WebviewUrl::App("index.html".into()))
                .title("Kineto")
                // Frameless: the player draws its own floating min/max/close
                // buttons (top-right, same style as the OSC) and the head strip
                // is the drag handle (frontend calls startDragging).
                // M26: `decorations` is desktop-only; iOS is always fullscreen.
                .inner_size(w_l, h_l);
            #[cfg(not(target_os = "ios"))]
            let builder = builder.decorations(false).center();
            builder
                .transparent(true)
                .background_color(Color(0, 0, 0, 0))
                // Keep the rAF player_track loop at full rate even minimized,
                // otherwise the host popup would freeze on screen.
                .background_throttling(BackgroundThrottlingPolicy::Disabled)
                // M24: create hidden so our style/DWM recipe is applied BEFORE
                // DWM ever renders this window's frame — the caption metrics are
                // decided at first paint and survive a later style change.
                .visible(false)
                .build()
                .map_err(|e| e.to_string())?
        }
    };

    // If the host popup was destroyed with an earlier window (force-destroy
    // edge case), rebuild it on the UI thread and retire the bound mpv core.
    let mut host = *state.host_hwnd.lock().unwrap();
    if !platform::host_alive(host) {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = app.run_on_main_thread(move || {
            let _ = tx.send(platform::create_video_host());
        });
        host = rx
            .recv()
            .map_err(|_| "视频宿主重建失败")?
            .ok_or("视频宿主创建失败")?;
        *state.host_hwnd.lock().unwrap() = host;
        // mpv still references the dead wid: tear the whole core down (M4-6) —
        // quit, join the pump thread, mpv_terminate_destroy (no more leak).
        let old = state.player.lock().unwrap().take();
        if let Some(core) = old {
            core.destroy();
        }
    }
    // M26: HWND is a Windows-only concept. iOS is a single full-screen WebView
    // with a native video view underneath; there is no popup to anchor and no
    // DWM frame to collapse. Keep the state slot at 0 so the no-op platform
    // fallbacks in `platform/mod.rs` stay inert.
    #[cfg(windows)]
    let player_hwnd = win.hwnd().map_err(|e| e.to_string())?.0 as isize;
    #[cfg(not(windows))]
    let player_hwnd = 0isize;
    *state.player_hwnd.lock().unwrap() = player_hwnd;
    // M21-4: no DWM minimize/restore zoom for this window (it would animate a
    // border-only ghost of the transparent webview). M21-9: also drop Win11's
    // 1px light border — the video covers the whole window rect now, so that
    // line would be drawn over the picture.
    platform::disable_dwm_transitions(player_hwnd);
    platform::hide_window_border(player_hwnd);
    // M22: kill the invisible 8px non-client frame — otherwise the picture is
    // ~0.8% larger than the webview overlay and a translucent seam ring shows
    // at the left/right/bottom edges.
    platform::collapse_nc_frame(player_hwnd);
    // Created hidden (M24) — reveal it only after the frame recipe is in place.
    let _ = win.show();
    if fresh {
        // tao sized the outer frame around its own invisible 8px border, so the
        // window came out 16x9 px bigger than requested; with client == window
        // that would stretch/offset the picture. Snap to the exact video size
        // (same as the reuse path above).
        let _ = win.set_size(tauri::PhysicalSize::new(
            (w_l * scale) as u32,
            (h_l * scale) as u32,
        ));
        #[cfg(not(target_os = "ios"))]
        let _ = win.center();
    }

    {
        let _g = state.player_op.lock().unwrap(); // serialize player mutations
        ensure_player(&state)?;
        // Server session bookkeeping: reports PlaybackStopped for whatever was
        // playing before (mpv still knows its position) + PlaybackStart here.
        crate::session::begin(&state, &item_id, ms_id, play_session_id, pos_ticks);
        *state.pending_item.lock().unwrap() = Some(item_id.clone());
        with_player(&state, |p| {
            if pos_ticks > 10_000_000 {
                p.set("start", &format!("{}", pos_ticks as f64 / 1e7))?;
            } else {
                p.set("start", "0")?;
            }
            // mpv auto-pauses at eof (keep-open=yes); without this the next
            // loadfile would sit paused at 0:00.
            p.set("pause", "no")?;
            p.command(&["loadfile", &url])
        })?;
        // Re-apply the persisted subtitle adjustments (M3-4) for the new item
        // — mpv resets nothing, but PGS re-render + defensive re-set keep the
        // user's size/color/delay choices authoritative.
        let adj = state.sub_adj.lock().unwrap().clone();
        let _ = with_player(&state, |p| adj.apply(p));
        // 持久化倍速（用户 2026-11-24）：mpv 的 speed 只在同实例跨 loadfile 保留，
        // 重启后新实例默认 1.0 → 这里把存的值应用到新载入的条目。
        let sp = state.store.lock().unwrap().speed;
        let sp = if sp > 0.0 { sp } else { 1.0 };
        let _ = with_player(&state, |p| p.set("speed", &sp.to_string()));
        // M4.6：AMD 补帧（AMF FRC）持久化开关，同 speed 套路重 apply。HLS 转码路径是
        // 软解码，帧不在 D3D11，amf_frc 初始化会失败 → 转码模式不应用。
        let frc_on = state.store.lock().unwrap().frc;
        if frc_on && !use_hls {
            let vf = frc_vf(&state.store.lock().unwrap().frc_mode.clone());
            let _ = with_player(&state, |p| p.set("vf", &vf));
        }
    }
    // Place the popup under the (already correctly sized) player window and
    // reveal it right away so the first frame never flashes a transparent hole.
    // Clear any stale minimize-animation state (a previous play could have
    // been minimized when it was closed) before revealing the popup.
    *state.host_anim.lock().unwrap() = Default::default();
    platform::track_host_below(host, player_hwnd);
    platform::set_host_visible(host, true);
    let _ = win.set_focus();
    // Reused windows are already loaded: tell them to switch item. Fresh
    // windows pick it up via `player_pending` on mount.
    let _ = win.emit("player-open", json!({ "itemId": item_id }));
    Ok(json!({ "positionTicks": pos_ticks, "transcode": use_hls }))
}

/// M4-3: is the current item playing through server-side HLS? (OSC badge.)
#[tauri::command]
pub fn player_mode(state: State<'_, AppState>) -> Value {
    json!({ "transcode": *state.transcode.lock().unwrap() })
}

/// Item the player window should currently show (for freshly opened windows).
#[tauri::command]
pub fn player_pending(state: State<'_, AppState>) -> Option<String> {
    state.pending_item.lock().unwrap().clone()
}

#[tauri::command]
pub fn player_set_pause(pause: bool, state: State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| p.set("pause", if pause { "yes" } else { "no" }))
}

#[tauri::command]
pub fn player_seek(seconds: f64, state: State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| {
        p.command(&["seek", &format!("{seconds}"), "absolute"])
    })?;
    // Report the seek immediately (mpv time-pos has not caught up yet).
    crate::session::progress(&state, Some((seconds.max(0.0) * 1e7) as i64));
    Ok(())
}

#[tauri::command]
pub fn player_set_volume(volume: i32, state: State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| p.set("volume", &volume.to_string()))
}

/// M4.5-2 逐帧：mpv 的 frame-step/frame-back-step 会自行进入暂停态；
/// back 版需要可 seek 的源（直连 http URL 可）。
#[tauri::command]
pub fn player_frame(back: bool, state: State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| {
        p.command(&[if back {
            "frame-back-step"
        } else {
            "frame-step"
        }])
    })
}

#[tauri::command]
pub fn player_stop(state: State<'_, AppState>) -> Result<(), String> {
    let _g = state.player_op.lock().unwrap();
    crate::session::stop(&state, None); // read position before mpv wipes it
    with_player(&state, |p| p.command(&["stop"]))
}

/// Generic property setter — M3 uses it for aid/sid/sub-* options.
#[tauri::command]
pub fn player_set(key: String, value: String, state: State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| p.set(&key, &value))
}

/// M3-4: current persisted subtitle-adjustment preferences.
#[tauri::command]
pub fn player_sub_adj_get(state: State<'_, AppState>) -> SubAdj {
    state.sub_adj.lock().unwrap().clone()
}

/// M3-4: store + immediately apply subtitle preferences (delay/font-size/pos/
/// color/border-color/back-color). Player may be gone (panel raced a stop) —
/// the stored value is re-applied at the next loadfile regardless.
#[tauri::command]
pub fn player_sub_adj_set(mut adj: SubAdj, state: State<'_, AppState>) -> Result<(), String> {
    adj.clamp();
    with_player(&state, |p| adj.apply(p))?;
    *state.sub_adj.lock().unwrap() = adj.clone();
    adj.save(&state.config_dir);
    Ok(())
}

/// 持久化倍速（用户 2026-11-24）：UI 菜单/快捷键统一走这里——存 kineto.json +
/// 即时应用到正在播放的 mpv（播放器不在只存盘，player_open 会重 apply）。
#[tauri::command]
pub fn player_speed_set(v: f64, state: State<'_, AppState>) -> Result<(), String> {
    let v = v.clamp(0.1, 100.0); // SPEEDS 列表是 UI 约束，这里只防离谱值
    {
        let mut store = state.store.lock().unwrap();
        store.speed = v;
    }
    state.store.lock().unwrap().save(&state.config_dir);
    let _ = with_player(&state, |p| p.set("speed", &v.to_string()));
    Ok(())
}

/// 当前持久化倍速（前端菜单种子；0/未设过 = 1.0）。
#[tauri::command]
pub fn player_speed_get(state: State<'_, AppState>) -> f64 {
    let v = state.store.lock().unwrap().speed;
    if v > 0.0 { v } else { 1.0 }
}

/// M4.6d：amf_frc 滤镜串组装（路线 A 调优，调研见 PROJECT_STATE M4.6c）。
/// - `profile=super` 全局强开：auto 在 ≤1440p 只给 high；super 运动搜索层级
///   更深→错矢量更少→低置信糊区更少（用户反馈运动画面糊）。6750 GRE 4K super
///   实测无压力，1080p 更没问题。
/// - `fallback`（开关型，混合退路）只在 mode=blend 时加：低置信区退帧混合
///   （顺滑但运动处发糊）；mode=repeat 不加→重复上一帧（锐利无糊但低置信
///   处 cadence 卡顿）。两模式都是 2× 倍帧。
fn frc_vf(mode: &str) -> String {
    if mode == "repeat" {
        "amf_frc=profile=super".into()
    } else {
        "amf_frc=profile=super:fallback".into()
    }
}

#[tauri::command]
pub fn player_frc_set(on: bool, state: State<'_, AppState>) -> Result<(), String> {
    if on {
        if *state.transcode.lock().unwrap() {
            return Err("补帧仅在直连播放时可用（转码路径为软解，无 D3D11 帧）".into());
        }
        let vf = frc_vf(&state.store.lock().unwrap().frc_mode.clone());
        let r = with_player(&state, |p| p.set("vf", &vf));
        if let Err(e) = r {
            if e != "播放器未启动" {
                return Err(format!(
                    "开启 AMD 补帧失败：{e}（需 AMD 显卡+新版驱动，或切换直连播放）"
                ));
            }
        }
    } else {
        let _ = with_player(&state, |p| p.set("vf", ""));
    }
    state.store.lock().unwrap().frc = on;
    state.store.lock().unwrap().save(&state.config_dir);
    Ok(())
}

/// 补帧开关当前持久化状态（前端菜单种子）。
#[tauri::command]
pub fn player_frc_get(state: State<'_, AppState>) -> bool {
    state.store.lock().unwrap().frc
}

/// M4.6d：低置信场景策略（blend=帧混合顺滑 / repeat=重复帧锐利）。
/// 切换即时 apply（补帧开启中且播放器存活）。
#[tauri::command]
pub fn player_frc_mode_set(mode: String, state: State<'_, AppState>) -> Result<(), String> {
    if mode != "blend" && mode != "repeat" {
        return Err("非法补帧模式".into());
    }
    let (on, vf) = {
        let mut st = state.store.lock().unwrap();
        st.frc_mode = mode.clone();
        st.save(&state.config_dir);
        (st.frc, frc_vf(&mode))
    };
    if on {
        let _ = with_player(&state, |p| p.set("vf", &vf));
    }
    Ok(())
}

#[tauri::command]
pub fn player_frc_mode_get(state: State<'_, AppState>) -> String {
    let m = state.store.lock().unwrap().frc_mode.clone();
    if m == "repeat" { m } else { "blend".into() }
}

/// 统计信息面板（播放器设置菜单）：一次命令取齐 mpv 统计（避免前端几十个
/// player_get 往返）。**故意不取 path/filename**：直连 URL 带 ApiKey，不上屏。
/// 坑（实测）：node 属性的 STRING 渲染不可靠（video-codec 只给预置描述串、
/// audio-params 直接 (unknown)）→ 统一取**叶子子属性**，哨兵串（(unknown)/no/
/// 空）洗成 null，数字解析成 f64。
#[tauri::command]
pub fn player_stats(state: State<'_, AppState>) -> Result<Value, String> {
    let mut out = with_player(&state, |p| {
        let leaf = |prop: &str| -> Value {
            match p.get_string(prop) {
                Some(s) if !s.is_empty() && !s.starts_with('(') && s != "no" && s != "unknown" => {
                    if s.starts_with('{') || s.starts_with('[') {
                        // node/array 属性（demuxer-cache-state、vf/af）STRING 就是真 JSON。
                        return serde_json::from_str(&s).unwrap_or(Value::String(s));
                    }
                    match s.parse::<f64>() {
                        Ok(n) => json!(n),
                        Err(_) => json!(s),
                    }
                }
                _ => Value::Null,
            }
        };
        let mut m = serde_json::Map::new();
        // codec 用 mpv 的预置描述串（"H.265 / HEVC (High Efficiency Video
        // Coding)"）；叶子 codec/profile 实测读不到（(unknown)），描述串更好读。
        m.insert("video-codec".into(), leaf("video-codec"));
        m.insert("audio-codec".into(), leaf("audio-codec"));
        m.insert(
            "video-params".into(),
            json!({
                "w": leaf("video-params/w"),
                "h": leaf("video-params/h"),
                "aspect": leaf("video-params/aspect"),
                "pix_fmt": leaf("video-params/pix_fmt"),
            }),
        );
        m.insert(
            "audio-params".into(),
            json!({
                "samplerate": leaf("audio-params/samplerate"),
                "format": leaf("audio-params/format"),
                "channel_layout": leaf("audio-params/channel-layout"),
            }),
        );
        for k in [
            "container-fps",
            // M4.6：补帧后的实测输出帧率（滤镜链输出）——补帧是否真生效的硬指标。
            "estimated-vf-fps",
            "hwdec-current",
            "dropped-frame-count",
            "demuxer-cache-duration",
            "demuxer-cache-state",
            "file-size",
            "duration",
            "video-bitrate",
            "audio-bitrate",
            "vf",
            "af",
        ] {
            m.insert(k.to_string(), leaf(k));
        }
        // 容器：父级 STRING 实测给 "mkv"（叶子 file-format/format 读不到）。
        m.insert("container".into(), leaf("file-format"));
        // pix_fmt：硬解 copy 模式下 video-params/pix_fmt 常 (unknown)，退而求
        // 其次读转换后的目标格式（nv12 即 8bit、p010 即 10bit → 顺带推位深）。
        let mut pix = leaf("video-params/pix_fmt");
        let mut bit_depth = Value::Null;
        if pix.is_null() {
            pix = leaf("video-target-params/pix_fmt");
        }
        if let Value::String(p) = &pix {
            if p == "nv12" || p == "yuv420p" {
                bit_depth = json!(8);
            } else if p == "p010" || p == "yuv420p10le" {
                bit_depth = json!(10);
            }
        }
        if let Some(obj) = m.get_mut("video-params").and_then(|v| v.as_object_mut()) {
            obj.insert("pix_fmt".into(), pix);
            obj.insert("bit_depth".into(), bit_depth);
        }
        Ok(Value::Object(m))
    })?;
    // 模式（直连/HLS 转码，M4-3）不在 mpv 属性里，后端直接盖章。
    out["transcode"] = json!(*state.transcode.lock().unwrap());
    Ok(out)
}

/// Grab the current video frame as a small JPEG data URL so the frontend can
/// paint it inside the (transparent) webview before minimizing. DWM animates
/// the webview window on minimize but NOT our unowned video popup (M21): with
/// a still of the picture inside the window, the picture + OSC zoom together.
/// Call BEFORE window.minimize(); the frontend clears it after restore.
#[tauri::command]
pub fn player_freeze_frame(state: State<'_, AppState>) -> Result<String, String> {
    use base64::Engine;
    let path = state.config_dir.join("freeze-frame.jpg");
    let path_s = path.to_string_lossy().to_string();
    with_player(&state, |p| {
        p.command(&["set", "screenshot-format", "jpeg"])?;
        p.command(&["set", "screenshot-jpeg-quality", "70"])?;
        p.command(&["screenshot-to-file", &path_s, "video"])
    })?;
    let bytes = std::fs::read(&path).map_err(|e| format!("抓帧失败: {e}"))?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// DEBUG ONLY (M4-5): raw mpv command passthrough. Allowed in dev builds or
/// with KINETO_DEBUG=1; rejected in normal release runs.
#[tauri::command]
pub fn player_cmd(args: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
    if !crate::dbg::enabled() && !crate::dbg::debug_build() {
        return Err("player_cmd 仅在调试模式可用".into());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    with_player(&state, |p| p.command(&refs))
}

/// Generic property getter (debug & UI polling).
#[tauri::command]
pub fn player_get(key: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut guard = state.player.lock().unwrap();
    let core = guard.as_mut().ok_or("播放器未启动")?;
    Ok(core.get_string(&key))
}

/// Pair mpv audio track ids with Jellyfin MediaStream indexes (both lists are
/// in container order — live-verified on 速度与激情: mpv aid 1..3 <-> JF Index
/// 1..3) and store the result for the session's AudioStreamIndex report.
pub fn refresh_track_map(state: &AppState) {
    let jf = state.jf_audio.lock().unwrap().clone();
    if jf.is_empty() {
        return;
    }
    let mut pg = state.player.lock().unwrap();
    let tracks = match pg.as_mut() {
        Some(core) => core.tracks("audio"),
        None => return,
    };
    drop(pg);
    let mut map = state.track_map.lock().unwrap();
    map.clear();
    for (i, t) in tracks.iter().enumerate() {
        if let (Some(aid), Some(s)) = (t.get("id").and_then(Value::as_i64), jf.get(i)) {
            map.insert(aid, s.index);
        }
    }
}

fn lang_cn(l: &str) -> String {
    match l.to_ascii_lowercase().as_str() {
        "zho" | "chi" | "zh" | "chs" | "cht" => "中文".into(),
        "eng" | "en" => "英文".into(),
        "jpn" | "ja" => "日语".into(),
        "kor" | "ko" => "韩语".into(),
        "fra" | "fre" | "fr" => "法语".into(),
        "deu" | "ger" | "de" => "德语".into(),
        "spa" | "es" => "西班牙语".into(),
        "rus" | "ru" => "俄语".into(),
        other => other.to_string(),
    }
}

fn ch_label(ch: i64) -> String {
    match ch {
        1 => "单声道".into(),
        2 => "立体声".into(),
        6 => "5.1".into(),
        8 => "7.1".into(),
        n => format!("{n}声道"),
    }
}

/// Menu label: the server's Title wins (it carries human names like
/// 「中文(国语)DTSHD」); otherwise build one from language + codec/channels.
fn audio_display(s: Option<&AudioStream>, t: &Value, n: usize) -> String {
    if let Some(x) = s {
        if let Some(ti) = x.title.as_deref().map(str::trim) {
            if !ti.is_empty() {
                return ti.to_string();
            }
        }
        if let Some(l) = &x.language {
            let mut name = lang_cn(l);
            if let Some(c) = &x.codec {
                name.push_str(&format!(" · {}", c.to_ascii_uppercase()));
            }
            if let Some(ch) = x.channels {
                name.push_str(&format!(" {}", ch_label(ch)));
            }
            return name;
        }
    }
    if let Some(ti) = t.get("title").and_then(Value::as_str).map(str::trim) {
        if !ti.is_empty() {
            return ti.to_string();
        }
    }
    if let Some(l) = t.get("lang").and_then(Value::as_str) {
        return format!("音轨 {} · {}", n + 1, lang_cn(l));
    }
    format!("音轨 {}", n + 1)
}

/// M3-2 audio-track menu data. mpv aid != Jellyfin Index: pair mpv tracks
/// (container order, source of the `aid` values to pass to player_set) with
/// the server's audio streams (Index order, source of the display names).
#[tauri::command]
pub fn player_audio_tracks(state: State<'_, AppState>) -> Result<Value, String> {
    let jf = state.jf_audio.lock().unwrap().clone();
    let tracks = with_player(&state, |p| Ok(p.tracks("audio")))?;
    if tracks.is_empty() {
        return Err("当前没有可切换的音轨".into());
    }
    refresh_track_map(&state);
    let current = with_player(&state, |p| Ok(p.get_string("aid")))?;
    let out: Vec<Value> = tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let s = jf.get(i);
            json!({
                "aid": t.get("id"),
                "index": s.map(|x| x.index),
                "lang": t.get("lang"),
                "title": s.and_then(|x| x.title.as_deref()).or(t.get("title").and_then(Value::as_str)),
                "name": audio_display(s, t, i),
                "default": s.map(|x| x.default).unwrap_or_else(|| t.get("default").and_then(Value::as_bool).unwrap_or(false)),
                "selected": t.get("selected").and_then(Value::as_bool).unwrap_or(false),
                "codec": s.and_then(|x| x.codec.as_deref()).or(t.get("codec").and_then(Value::as_str)),
            })
        })
        .collect();
    Ok(json!({ "tracks": out, "current": current }))
}

/// mpv sub tracks that came from the container (sub-added externals would
/// otherwise shift the ordinal pairing with the server's internal streams).
fn mpv_internal_subs(tracks: &[Value]) -> Vec<&Value> {
    tracks
        .iter()
        .filter(|t| !t.get("external").and_then(Value::as_bool).unwrap_or(false))
        .collect()
}

/// Pair internal (container-embedded) mpv sub tracks with the server's
/// non-external subtitle streams by ordinal (both in container order, M3-3),
/// then re-add the mapping for any already sub-added external tracks.
pub fn refresh_sub_map(state: &AppState) {
    let jf = state.jf_subs.lock().unwrap().clone();
    let jf_internal: Vec<&SubStream> = jf.iter().filter(|s| !s.external).collect();
    let mut pg = state.player.lock().unwrap();
    let tracks = match pg.as_mut() {
        Some(core) => core.tracks("sub"),
        None => return,
    };
    drop(pg);
    let mut map = state.sub_map.lock().unwrap();
    map.clear();
    for (i, t) in mpv_internal_subs(&tracks).iter().enumerate() {
        if let (Some(aid), Some(s)) = (t.get("id").and_then(Value::as_i64), jf_internal.get(i)) {
            map.insert(aid, s.index);
        }
    }
    for (idx, aid) in state.sub_added.lock().unwrap().iter() {
        map.insert(*aid, *idx);
    }
}

/// Subtitle menu name is 100% server-sourced (用户约定 2026-11-24):
/// Jellyfin web shows the stream's `DisplayTitle` (Title/默认/强制/外部 are
/// already baked into it by the server) — show it verbatim, never rename,
/// localize or re-number it client-side.
fn sub_display(s: &SubStream, n: usize) -> String {
    for v in [s.display_title.as_deref(), s.title.as_deref()] {
        if let Some(t) = v.map(str::trim) {
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    // 服务器连 DisplayTitle 都没给（理论不应发生）：保留极简兜底供排查。
    format!("字幕 {}", n + 1)
}

/// M3-3 subtitle menu: the server's subtitle streams are the menu (the
/// authority on names/flags); internal ones get the mpv sid via ordinal
/// pairing, external ones show up only once they have been sub-added.
#[tauri::command]
pub fn player_subtitle_tracks(state: State<'_, AppState>) -> Result<Value, String> {
    let jf = state.jf_subs.lock().unwrap().clone();
    let tracks = with_player(&state, |p| Ok(p.tracks("sub")))?;
    if jf.is_empty() && tracks.is_empty() {
        return Err("该视频没有字幕轨".into());
    }
    refresh_sub_map(&state);
    let sid = with_player(&state, |p| Ok(p.get_string("sid")))?;
    let cur: Option<i64> = sid.as_deref().and_then(|s| s.trim().parse().ok());
    let added = state.sub_added.lock().unwrap().clone();
    let mut out: Vec<Value> = Vec::new();
    if !jf.is_empty() {
        let mpv_int = mpv_internal_subs(&tracks);
        let mut i = 0usize;
        for s in jf.iter() {
            let aid = if s.external {
                added.get(&s.index).copied()
            } else {
                let t = mpv_int.get(i);
                i += 1;
                t.and_then(|t| t.get("id").and_then(Value::as_i64))
            };
            out.push(json!({
                "index": s.index,
                "name": sub_display(s, i),
                "lang": s.language,
                "forced": s.forced,
                "default": s.default,
                "external": s.external,
                "aid": aid,
                "selected": aid.is_some() && cur == aid,
            }));
        }
    } else {
        // Fallback when the server meta fetch failed: show mpv's own tracks.
        for t in tracks.iter() {
            let aid = t.get("id").and_then(Value::as_i64);
            out.push(json!({
                "index": aid,
                "name": t
                    .get("lang")
                    .and_then(Value::as_str)
                    .map(lang_cn)
                    .unwrap_or_else(|| "字幕".into()),
                "lang": t.get("lang"),
                "forced": false,
                "default": t.get("default").and_then(Value::as_bool).unwrap_or(false),
                "external": t.get("external").and_then(Value::as_bool).unwrap_or(false),
                "aid": aid,
                "selected": aid.is_some() && cur == aid,
            }));
        }
    }
    Ok(json!({ "tracks": out, "sid": sid }))
}

/// Choose a subtitle by Jellyfin MediaStream Index (server authority), or
/// None = subtitles off. Internal: map to the mpv sid by ordinal pairing.
/// External (file next to the video, mpv cannot see it): fetch through the
/// server's Subtitles endpoint, `sub-add` it once, remember the new track id.
#[tauri::command]
pub fn player_select_subtitle(
    index: Option<i64>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let _g = state.player_op.lock().unwrap();
    if index.is_none() {
        return with_player(&state, |p| p.set("sid", "no"));
    }
    let index = index.unwrap();
    let jf = state.jf_subs.lock().unwrap().clone();
    let s = jf
        .iter()
        .find(|s| s.index == index)
        .ok_or("服务器未列出该字幕轨")?
        .clone();

    let aid: i64;
    if s.external {
        aid = match state.sub_added.lock().unwrap().get(&index).copied() {
            Some(a) => a,
            None => {
                let sess = state
                    .session
                    .lock()
                    .unwrap()
                    .as_ref()
                    .ok_or("未在播放")?
                    .clone();
                let client = state.client.lock().unwrap().clone().ok_or("未登录")?;
                let url = client.subtitle_url(&sess.item_id, &sess.media_source_id, index);
                let before: Vec<i64> = with_player(&state, |p| {
                    Ok(p.tracks("sub")
                        .iter()
                        .filter(|t| t.get("external").and_then(Value::as_bool).unwrap_or(false))
                        .filter_map(|t| t.get("id").and_then(Value::as_i64))
                        .collect())
                })?;
                with_player(&state, |p| p.command(&["sub-add", &url]))?;
                let after = with_player(&state, |p| Ok(p.tracks("sub")))?;
                let new_aid = after
                    .iter()
                    .filter(|t| t.get("external").and_then(Value::as_bool).unwrap_or(false))
                    .filter_map(|t| t.get("id").and_then(Value::as_i64))
                    .find(|id| !before.contains(id))
                    .ok_or("外挂字幕加载失败")?;
                state.sub_added.lock().unwrap().insert(index, new_aid);
                state.sub_map.lock().unwrap().insert(new_aid, index);
                new_aid
            }
        };
    } else {
        let pos = jf
            .iter()
            .filter(|x| !x.external)
            .position(|x| x.index == index)
            .ok_or("非内嵌字幕轨")?;
        let mpv_id = with_player(&state, |p| {
            Ok(mpv_internal_subs(&p.tracks("sub"))
                .get(pos)
                .and_then(|t| t.get("id").and_then(Value::as_i64)))
        })?
        .ok_or("mpv 未载入该内嵌字幕")?;
        aid = mpv_id;
    }
    with_player(&state, |p| p.set("sid", &aid.to_string()))?;
    refresh_sub_map(&state);
    Ok(())
}

/// Follow the player window: put the native video host exactly over its
/// client area, z-ordered directly below the (transparent) window. Driven by
/// a frontend rAF loop; cheap no-op when geometry+z are already correct.
#[tauri::command]
pub fn player_track(state: State<'_, AppState>) -> Result<(), String> {
    let host = *state.host_hwnd.lock().unwrap();
    let anchor = *state.player_hwnd.lock().unwrap();
    if anchor == 0 {
        return Ok(());
    }

    // Minimize/restore animation sync (2026-11-30). The player window is a
    // frameless transparent webview; DWM animates it on minimize/restore but
    // the UNWNED video popup is not part of that animation. Left alone, rAF
    // drags the popup to the iconic window's -32000 rect (picture vanishes
    // with no animation) and snaps it back full-size while the window is still
    // zooming in — the "weird" animation the user reported. Hide the popup for
    // the whole transition and only re-show it once the window has settled.
    let iconic = platform::is_iconic(anchor);
    let mut anim = state.host_anim.lock().unwrap();
    if iconic {
        if !anim.minimized {
            // Park (not hide): mpv keeps presenting while it stays on-screen,
            // so the picture is already live when the window comes back.
            platform::stash_host(host);
            anim.minimized = true;
            anim.frontend_overlay = true;
        }
        return Ok(());
    }
    if anim.minimized {
        // Restore (M21-9): put the popup back and clear the overlay flag in the
        // SAME tick the window comes back — the frontend no longer runs any
        // animation, so there is nothing to wait for (and no frozen frame).
        anim.minimized = false;
        anim.frontend_overlay = false;
        platform::track_host_below(host, anchor);
        let _ = state.app_handle.emit("player-restored", ());
        return Ok(());
    }
    if anim.frontend_overlay {
        return Ok(()); // popup stays hidden while the CSS zoom-in is playing
    }

    platform::track_host_below(host, anchor);
    Ok(())
}

/// PiP (M4-4): the webview window goes always-on-top; the native video popup
/// below it must join the topmost band or it would fall behind normal windows.
#[tauri::command]
pub fn player_pip(on: bool, state: State<'_, AppState>) -> Result<(), String> {
    let host = *state.host_hwnd.lock().unwrap();
    platform::set_host_topmost(host, on);
    Ok(())
}

/// M21-9: minimize in one round trip — park the video popup first (it must not
/// linger as a full-size frame over the desktop) and then minimize natively.
/// DWM transitions are disabled for this window, so this is instant; there is
/// no frozen still and no self-made animation any more.
#[tauri::command]
pub fn player_minimize(window: tauri::Window, state: State<'_, AppState>) -> Result<(), String> {
    let host = *state.host_hwnd.lock().unwrap();
    platform::stash_host(host);
    {
        let mut anim = state.host_anim.lock().unwrap();
        anim.minimized = true;
        anim.frontend_overlay = true;
    }
    #[cfg(not(target_os = "ios"))]
    {
        window.minimize().map_err(|e| e.to_string())
    }
    #[cfg(target_os = "ios")]
    {
        let _ = window;
        Ok(())
    }
}

#[tauri::command]
pub fn player_show_host(show: bool, state: State<'_, AppState>) -> Result<(), String> {
    let host = *state.host_hwnd.lock().unwrap();
    if show {
        // Frontend finished its CSS overlay animation (M21-6): hand the
        // visible surface back to the real popup, aligned first.
        let mut anim = state.host_anim.lock().unwrap();
        anim.frontend_overlay = false;
        let anchor = *state.player_hwnd.lock().unwrap();
        if anchor != 0 && !platform::is_iconic(anchor) {
            platform::track_host_below(host, anchor);
        }
    } else {
        // M21-8: park instead of hide — a hidden popup blacks out ~200ms on
        // the way back; an off-screen one keeps mpv presenting frames.
        platform::stash_host(host);
        return Ok(());
    }
    platform::set_host_visible(host, show);
    Ok(())
}
