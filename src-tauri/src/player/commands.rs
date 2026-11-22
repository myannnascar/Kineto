use crate::AppState;
use crate::platform;
use crate::player::core::{MpvLib, PlayerCore};
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, State};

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

#[tauri::command]
pub async fn player_play(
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
    let url = client.stream_url(&item_id, ms_id);

    {
        let _g = state.player_op.lock().unwrap(); // serialize player mutations
        ensure_player(&state)?;
        with_player(&state, |p| {
            if pos_ticks > 10_000_000 {
                p.set("start", &format!("{}", pos_ticks as f64 / 1e7))?;
            } else {
                p.set("start", "0")?;
            }
            p.command(&["loadfile", &url])
        })?;
    }
    let _ = app;
    Ok(json!({ "positionTicks": pos_ticks }))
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

/// Generic property getter (debug & UI polling).
#[tauri::command]
pub fn player_get(key: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut guard = state.player.lock().unwrap();
    let core = guard.as_mut().ok_or("播放器未启动")?;
    Ok(core.get_string(&key))
}

/// Sync the native video host rect (physical px, main-window client coords).
#[tauri::command]
pub fn player_layout(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let host = *state.host_hwnd.lock().unwrap();
    platform::set_host_rect(host, x, y.max(0), w.max(1), h.max(1), true);
    Ok(())
}

#[tauri::command]
pub fn player_show_host(show: bool, state: State<'_, AppState>) -> Result<(), String> {
    let host = *state.host_hwnd.lock().unwrap();
    platform::set_host_visible(host, show);
    Ok(())
}
