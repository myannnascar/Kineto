mod jellyfin;
mod platform;
mod player;
mod session;

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// Global app state. `client` is None until the user logs in.
pub struct AppState {
    pub client: Mutex<Option<jellyfin::Client>>,
    pub store: Mutex<jellyfin::ConfigStore>,
    pub config_dir: PathBuf,
    /// Native video host window handle (mpv `wid` target), created in setup.
    pub host_hwnd: Mutex<isize>,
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
                player: Mutex::new(None),
                player_op: Mutex::new(()),
                app_handle,
            });

            // Video host MUST be created on the UI thread (message queue affinity).
            if let Some(main) = app.get_webview_window("main") {
                // Make the webview itself fully transparent so the native mpv
                // host child window shows through transparent CSS regions.
                let _ = main.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
                let parent = main.hwnd().map(|h| h.0 as isize).unwrap_or(0);
                if let Some(host) = platform::create_video_host(parent) {
                    *app.state::<AppState>().host_hwnd.lock().unwrap() = host;
                }
            }
            Ok(())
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
            player::commands::player_play,
            player::commands::player_set_pause,
            player::commands::player_seek,
            player::commands::player_set_volume,
            player::commands::player_stop,
            player::commands::player_set,
            player::commands::player_get,
            player::commands::player_layout,
            player::commands::player_show_host,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
