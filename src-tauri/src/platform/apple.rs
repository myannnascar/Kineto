//! iOS platform implementation (M26).
//!
//! Phone playback is a single full-screen surface: no player window, no HWND
//! popup and no DWM frame. The native MPVUI view is bridged in Swift; Rust's
//! job here is to keep Jellyfin server authority — resolve the direct stream
//! URL and the server-side resume point, then own the PlaybackInfo/Progress/
//! Stopped reporting for the native player.
//!
//! All platform `cfg` branches stay in `src-tauri/src/platform/`.

use crate::AppState;
use serde::Serialize;
use serde_json::Value;
use tauri::State;

pub struct ApplePlatform;

impl super::Platform for ApplePlatform {
    fn device_name() -> &'static str {
        "iOS"
    }
    fn platform_name() -> &'static str {
        "ios"
    }
    fn window_effect() -> super::WindowEffect {
        // No desktop window chrome on iOS; keep the frontend capability enum
        // stable until a native/iOS-specific theme is defined.
        super::WindowEffect::Vibrancy
    }
}

/// What the WebView needs to hand to the Swift MPVUI bridge.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IosStreamInfo {
    pub url: String,
    pub start_seconds: f64,
    pub subtitle_url: Option<String>,
}

/// Resolve a Jellyfin direct-play URL + authoritative resume position.
/// Called once when the iOS shell mounts; the Swift bridge starts playback and
/// reports progress back through `ios_player_progress`.
#[tauri::command]
pub async fn ios_stream_url(
    item_id: String,
    app: State<'_, AppState>,
) -> Result<IosStreamInfo, String> {
    let client = app
        .client
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "尚未连接 Jellyfin 服务器".to_string())?;

    let info = client.playback_info(&item_id).await?;
    let source_id = info
        .get("MediaSources")
        .and_then(|sources| sources.get(0))
        .and_then(|source| source.get("Id"))
        .and_then(Value::as_str)
        .ok_or_else(|| "找不到可播放的媒体源".to_string())?
        .to_string();
    let meta = client
        .item_meta(&item_id)
        .await
        .ok_or_else(|| "读取条目信息失败".to_string())?;

    let play_session_id = info
        .get("PlaySessionId")
        .and_then(Value::as_str)
        .map(String::from);
    // Jellyfin 12: resume point lives on Item.UserData, not PlaybackInfo.
    let start_ticks = meta.resume_ticks.max(0);
    let subtitle_url = meta
        .sub_streams
        .iter()
        .find(|stream| stream.external)
        .map(|stream| client.subtitle_url(&item_id, &source_id, stream.index));
    let url = client.stream_url(&item_id, &source_id);

    crate::session::begin(
        app.inner(),
        &item_id,
        &source_id,
        play_session_id,
        start_ticks,
    );

    Ok(IosStreamInfo {
        url,
        start_seconds: start_ticks as f64 / 1e7,
        subtitle_url,
    })
}

/// Progress reported by the Swift bridge (seconds -> 100ns ticks). Keeps the
/// server as the single source of truth for watch state (铁律 3).
#[tauri::command]
pub fn ios_player_progress(seconds: f64, app: State<'_, AppState>) -> Result<(), String> {
    let ticks = (seconds.max(0.0) * 1e7) as i64;
    crate::session::progress(app.inner(), Some(ticks));
    Ok(())
}

/// Stop the server session; Swift calls this when the surface is torn down.
#[tauri::command]
pub fn ios_player_stop(seconds: f64, app: State<'_, AppState>) -> Result<(), String> {
    let ticks = (seconds.max(0.0) * 1e7) as i64;
    crate::session::stop(app.inner(), Some(ticks));
    Ok(())
}

