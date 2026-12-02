#[macro_use]
mod dbg;
mod jellyfin;
mod platform;
mod player;
mod session;

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// Host repositioning/z-order is driven ONLY by the frontend `player_track`
/// poll (rAF; proven safe path — SWP_ASYNCWINDOWPOS from command threads).
/// Any Moved-event-driven window op on the popup during a maximize/restore
/// transition deadlocks the UI thread against mpv's VO thread — never do it
/// from window events.

/// Tracks the minimize/restore animation of the player window so the native
/// video popup can be hidden during it (DWM animates the transparent webview
/// window but NOT the unowned popup — repositioning it every rAF tick tears
/// the picture away from the frame). See `player_track`.
#[derive(Default)]
pub struct HostAnimState {
    pub minimized: bool,
    /// True while the frontend owns the visible surface (minimize/restore CSS
    /// animation with its own opaque still); the native popup must stay hidden.
    pub frontend_overlay: bool,
}

/// Global app state. `client` is None until the user logs in.
pub struct AppState {
    pub client: Mutex<Option<jellyfin::Client>>,
    pub store: Mutex<jellyfin::ConfigStore>,
    pub config_dir: PathBuf,
    /// Native video host window handle (mpv `wid` target), created in setup.
    pub host_hwnd: Mutex<isize>,
    /// Player window HWND — the host popup is z-ordered directly below it.
    pub player_hwnd: Mutex<isize>,
    /// Minimize/restore animation state for the video popup (see HostAnimState).
    pub host_anim: Mutex<HostAnimState>,
    /// Item the player window should display (set by player_open).
    pub pending_item: Mutex<Option<String>>,
    /// Lazily created mpv instance.
    pub player: Mutex<Option<player::core::PlayerCore>>,
    /// Serializes play/stop mutations against each other.
    pub player_op: Mutex<()>,
    /// Server-side playback session being reported (M3-1). None = not playing.
    pub session: Mutex<Option<session::Session>>,
    /// Completion signal of the in-flight PlaybackStopped request.
    pub pending_stop: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    /// Server audio streams for the item loaded by player_open (M3-2: track
    /// menu names + pairing basis). Empty = unknown/not yet loaded.
    pub jf_audio: Mutex<Vec<jellyfin::client::AudioStream>>,
    /// Server subtitle streams for the loaded item (M3-3). External ones are
    /// invisible to mpv until fetched via the Subtitles endpoint.
    pub jf_subs: Mutex<Vec<jellyfin::client::SubStream>>,
    /// mpv track id -> Jellyfin MediaStream Index (M3-2 audio, M3-3 subs).
    /// The session reports Jellyfin indexes, mpv ids mean nothing to the server.
    pub track_map: Mutex<std::collections::HashMap<i64, i64>>,
    pub sub_map: Mutex<std::collections::HashMap<i64, i64>>,
    /// JF subtitle Index -> mpv track id of a sub-added EXTERNAL subtitle
    /// (added once, reused on re-select; M3-3).
    pub sub_added: Mutex<std::collections::HashMap<i64, i64>>,
    /// M4-3: whether the loaded item goes through server-side HLS (transcode /
    /// remux) instead of direct play — drives the OSC badge + retry logic.
    pub transcode: Mutex<bool>,
    /// M3-4 subtitle adjustment prefs (persisted; re-applied every loadfile).
    pub sub_adj: Mutex<player::subadj::SubAdj>,
    pub app_handle: AppHandle,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let mut store = jellyfin::ConfigStore::load(&config_dir);
            // M4-1: the Jellyfin DeviceId is generated once and reused for every
            // request forever (a fresh uuid per launch piles up a new device and
            // stale sessions in the server's device list).
            if store.device_id.is_empty() {
                store.device_id = uuid::Uuid::new_v4().to_string();
            }
            // Rewriting once at startup also migrates a legacy plain-text token
            // out of kineto.json into the OS vault (M4-2).
            store.save(&config_dir);
            let app_handle = app.handle().clone();
            let sub_adj = player::subadj::SubAdj::load(&config_dir);
            app.manage(AppState {
                client: Mutex::new(None),
                store: Mutex::new(store),
                config_dir,
                host_hwnd: Mutex::new(0),
                player_hwnd: Mutex::new(0),
                host_anim: Mutex::new(HostAnimState::default()),
                pending_item: Mutex::new(None),
                player: Mutex::new(None),
                player_op: Mutex::new(()),
                session: Mutex::new(None),
                pending_stop: Mutex::new(None),
                jf_audio: Mutex::new(Vec::new()),
                jf_subs: Mutex::new(Vec::new()),
                track_map: Mutex::new(std::collections::HashMap::new()),
                sub_map: Mutex::new(std::collections::HashMap::new()),
                transcode: Mutex::new(false),
                sub_added: Mutex::new(std::collections::HashMap::new()),
                sub_adj: Mutex::new(sub_adj),
                app_handle: app_handle.clone(),
            });

            // Video host MUST be created on the UI thread (message queue affinity).
            if let Some(host) = platform::create_video_host() {
                *app.state::<AppState>().host_hwnd.lock().unwrap() = host;
            }
            // 5s PlaybackProgress loop + eof -> PlaybackStopped (server owns
            // watch progress, so this must not depend on any window living).
            session::spawn_pump(&app_handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            let state = window.state::<AppState>();
            let host = *state.host_hwnd.lock().unwrap();
            match event {
                tauri::WindowEvent::Moved(_) => {}
                // Player window is closing/destroyed: stop playback, hide and
                // park the (unowned!) popup off-screen until the next open.
                tauri::WindowEvent::CloseRequested { .. } if window.label() == "player" => {
                    let _g = state.player_op.lock().unwrap();
                    // Report Stopped while mpv still knows the position.
                    session::stop(&state, None);
                    if let Some(core) = state.player.lock().unwrap().as_mut() {
                        let _ = core.command(&["stop"]);
                    }
                    *state.player_hwnd.lock().unwrap() = 0;
                    platform::set_host_visible(host, false);
                    platform::park_host(host);
                }
                tauri::WindowEvent::Destroyed if window.label() == "player" => {
                    let _g = state.player_op.lock().unwrap();
                    session::stop(&state, None);
                    if let Some(core) = state.player.lock().unwrap().as_mut() {
                        let _ = core.command(&["stop"]);
                    }
                    *state.player_hwnd.lock().unwrap() = 0;
                    platform::set_host_visible(host, false);
                    platform::park_host(host);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            platform::platform_info,
            platform::host_debug,
            #[cfg(target_os = "ios")]
            platform::apple::ios_stream_url,
            #[cfg(target_os = "ios")]
            platform::apple::ios_player_progress,
            #[cfg(target_os = "ios")]
            platform::apple::ios_player_stop,
            jellyfin::commands::jf_probe_server,
            jellyfin::commands::jf_get_insecure,
            jellyfin::commands::jf_servers,
            jellyfin::commands::jf_switch_server,
            jellyfin::commands::jf_remove_server,
            jellyfin::commands::jf_set_insecure,
            jellyfin::commands::jf_login,
            jellyfin::commands::jf_restore,
            jellyfin::commands::jf_logout,
            jellyfin::commands::jf_views,
            jellyfin::commands::jf_items,
            jellyfin::commands::jf_recent,
            jellyfin::commands::jf_seasons,
            jellyfin::commands::jf_episodes,
            jellyfin::commands::jf_get_item,
            jellyfin::commands::jf_resume,
            jellyfin::commands::jf_image_url,
            player::commands::player_open,
            player::commands::player_pending,
            player::commands::player_set_pause,
            player::commands::player_seek,
            player::commands::player_set_volume,
            player::commands::player_frame,
            player::commands::player_stop,
            player::commands::player_set,
            player::commands::player_freeze_frame,
            player::commands::player_cmd,
            player::commands::player_get,
            player::commands::player_audio_tracks,
            player::commands::player_subtitle_tracks,
            player::commands::player_select_subtitle,
            player::commands::player_sub_adj_get,
            player::commands::player_sub_adj_set,
            player::commands::player_speed_get,
            player::commands::player_speed_set,
            player::commands::player_frc_get,
            player::commands::player_frc_set,
            player::commands::player_frc_mode_get,
            player::commands::player_frc_mode_set,
            player::commands::player_stats,
            player::commands::player_mode,
            player::commands::player_track,
            player::commands::player_show_host,
            player::commands::player_minimize,
            player::commands::player_pip,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // Exit path: the player window may be closed as the LAST window (or the
    // app quit while playing) — report PlaybackStopped and wait for it, or the
    // progress of the last seconds is lost.
    app.run(|app_handle, event| {
        if let tauri::RunEvent::ExitRequested { .. } = event {
            let state = app_handle.state::<AppState>();
            session::stop(&state, None);
            session::flush_pending(&state);
            // M4-6: shut mpv down properly (quit -> pump thread joins ->
            // mpv_terminate_destroy) instead of leaking the core on exit.
            let old = state.player.lock().unwrap().take();
            if let Some(core) = old {
                core.destroy();
            }
        }
    });
}
