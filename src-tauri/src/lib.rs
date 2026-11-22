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

/// Global app state. `client` is None until the user logs in.
pub struct AppState {
    pub client: Mutex<Option<jellyfin::Client>>,
    pub store: Mutex<jellyfin::ConfigStore>,
    pub config_dir: PathBuf,
    /// Native video host window handle (mpv `wid` target), created in setup.
    pub host_hwnd: Mutex<isize>,
    /// Player window HWND — the host popup is z-ordered directly below it.
    pub player_hwnd: Mutex<isize>,
    /// Item the player window should display (set by player_open).
    pub pending_item: Mutex<Option<String>>,
    /// Lazily created mpv instance.
    pub player: Mutex<Option<player::core::PlayerCore>>,
    /// Serializes play/stop mutations against each other.
    pub player_op: Mutex<()>,
    pub app_handle: AppHandle,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let store = jellyfin::ConfigStore::load(&config_dir);
            let app_handle = app.handle().clone();
            app.manage(AppState {
                client: Mutex::new(None),
                store: Mutex::new(store),
                config_dir,
                host_hwnd: Mutex::new(0),
                player_hwnd: Mutex::new(0),
                pending_item: Mutex::new(None),
                player: Mutex::new(None),
                player_op: Mutex::new(()),
                app_handle,
            });

            // Video host MUST be created on the UI thread (message queue affinity).
            if let Some(host) = platform::create_video_host() {
                *app.state::<AppState>().host_hwnd.lock().unwrap() = host;
            }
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
                    if let Some(core) = state.player.lock().unwrap().as_mut() {
                        let _ = core.command(&["stop"]);
                    }
                    *state.player_hwnd.lock().unwrap() = 0;
                    platform::set_host_visible(host, false);
                    platform::park_host(host);
                }
                tauri::WindowEvent::Destroyed if window.label() == "player" => {
                    let _g = state.player_op.lock().unwrap();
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
            jellyfin::commands::jf_probe_server,
            jellyfin::commands::jf_login,
            jellyfin::commands::jf_restore,
            jellyfin::commands::jf_logout,
            jellyfin::commands::jf_views,
            jellyfin::commands::jf_items,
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
            player::commands::player_stop,
            player::commands::player_set,
            player::commands::player_cmd,
            player::commands::player_get,
            player::commands::player_track,
            player::commands::player_show_host,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
