use crate::AppState;
use crate::platform;
use crate::player::core::{MpvLib, PlayerCore};
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri::utils::config::{BackgroundThrottlingPolicy, Color};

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
    let core = PlayerCore::new(mpv_lib()?, wid)?;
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
#[tauri::command]
pub async fn player_open(
    item_id: String,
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
    let pos_ticks = info
        .get("PlayState")
        .and_then(|p| p.get("PositionTicks"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    // Jellyfin 12 PlaybackInfo has VideoWidth/Height = null → ask the item's
    // video MediaStream for the real resolution (fixes fixed-size windows).
    let (vw, vh) = match client.video_size(&item_id).await {
        Some((w, h)) => (w as f64, h as f64),
        None => (1280.0, 720.0), // audio-only / unknown fallback
    };
    let url = client.stream_url(&item_id, ms_id);

    // Open (or resize) the "player" window to the video display size. The
    // window is TRANSPARENT: the native video popup is z-ordered directly
    // below it, so the webview's translucent OSC/title bars overlay the video.
    let (w_l, h_l, scale) = fit_logical(&app, vw, vh);
    let win = match app.get_webview_window("player") {
        Some(w) => {
            let cur = w.inner_size().map_err(|e| e.to_string())?;
            let want = ((w_l * scale) as u32, (h_l * scale) as u32);
            if cur.width != want.0 || cur.height != want.1 {
                let _ = w.set_size(tauri::PhysicalSize::new(want.0, want.1));
                let _ = w.center();
            }
            w
        }
        None => WebviewWindowBuilder::new(&app, "player", WebviewUrl::App("index.html".into()))
            .title("Kineto")
            .inner_size(w_l, h_l)
            .center()
            .transparent(true)
            .background_color(Color(0, 0, 0, 0))
            // Keep the rAF player_track loop at full rate even minimized,
            // otherwise the host popup would freeze on screen.
            .background_throttling(BackgroundThrottlingPolicy::Disabled)
            .build()
            .map_err(|e| e.to_string())?,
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
        // mpv still references the dead wid: quit it (pump thread ends on
        // SHUTDOWN). The core object leaks — only reachable on abnormal paths.
        if let Some(core) = state.player.lock().unwrap().take() {
            let _ = core.command(&["quit"]);
        }
    }
    let player_hwnd = win.hwnd().map_err(|e| e.to_string())?.0 as isize;
    *state.player_hwnd.lock().unwrap() = player_hwnd;

    {
        let _g = state.player_op.lock().unwrap(); // serialize player mutations
        ensure_player(&state)?;
        *state.pending_item.lock().unwrap() = Some(item_id.clone());
        with_player(&state, |p| {
            if pos_ticks > 10_000_000 {
                p.set("start", &format!("{}", pos_ticks as f64 / 1e7))?;
            } else {
                p.set("start", "0")?;
            }
            p.command(&["loadfile", &url])
        })?;
    }
    // Place the popup under the (already correctly sized) player window and
    // reveal it right away so the first frame never flashes a transparent hole.
    platform::track_host_below(host, player_hwnd);
    platform::set_host_visible(host, true);
    let _ = win.set_focus();
    // Reused windows are already loaded: tell them to switch item. Fresh
    // windows pick it up via `player_pending` on mount.
    let _ = win.emit("player-open", json!({ "itemId": item_id }));
    Ok(json!({ "positionTicks": pos_ticks }))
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
    })
}

#[tauri::command]
pub fn player_set_volume(volume: i32, state: State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| p.set("volume", &volume.to_string()))
}

#[tauri::command]
pub fn player_stop(state: State<'_, AppState>) -> Result<(), String> {
    let _g = state.player_op.lock().unwrap();
    with_player(&state, |p| p.command(&["stop"]))
}

/// Generic property setter — M3 uses it for aid/sid/sub-* options.
#[tauri::command]
pub fn player_set(key: String, value: String, state: State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| p.set(&key, &value))
}

/// DEBUG: raw mpv command passthrough (diagnostics).
#[tauri::command]
pub fn player_cmd(args: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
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
    platform::track_host_below(host, anchor);
    Ok(())
}

#[tauri::command]
pub fn player_show_host(show: bool, state: State<'_, AppState>) -> Result<(), String> {
    let host = *state.host_hwnd.lock().unwrap();
    platform::set_host_visible(host, show);
    Ok(())
}
