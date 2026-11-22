//! The ONLY platform-branching boundary in the app.
//! Everything platform-specific (window surface, effects, mpv lib loading,
//! device naming) goes behind this module. Windows is implemented now;
//! macOS plugs in at M5 by filling `macos`.

use std::path::PathBuf;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)] // Mica/Vibrancy used by Win11-alt & macOS(M5)
pub enum WindowEffect {
    Acrylic,  // Win11
    Mica,     // Win11 alt
    Vibrancy, // macOS
    None,     // Win10 / fallback
}

pub trait Platform {
    /// Human-readable device name sent in the Jellyfin auth header.
    fn device_name() -> &'static str;
    fn platform_name() -> &'static str;
    /// Best translucent effect the OS supports; frontend degrades CSS accordingly.
    fn window_effect() -> WindowEffect;
}

#[cfg(target_os = "macos")]
pub use macos::MacOsPlatform as Current;
#[cfg(windows)]
pub use windows::WindowsPlatform as Current;
#[cfg(not(any(windows, target_os = "macos")))]
pub struct Current;
#[cfg(not(any(windows, target_os = "macos")))]
impl Platform for Current {
    fn device_name() -> &'static str {
        "Desktop"
    }
    fn platform_name() -> &'static str {
        "linux"
    }
    fn window_effect() -> WindowEffect {
        WindowEffect::None
    }
}

pub fn device_name() -> &'static str {
    Current::device_name()
}
pub fn platform_name() -> &'static str {
    Current::platform_name()
}

#[tauri::command]
pub fn platform_info() -> serde_json::Value {
    serde_json::json!({
        "platform": platform_name(),
        "effect": Current::window_effect(),
    })
}

// ---- Video host surface (for mpv `wid`) -----------------------------------
// Implemented ONLY on windows.rs for now; other platforms return None and
// PlayerCore degrades to audio-only until M5.

/// Path of the runtime mpv library bundled next to the exe.
pub fn mpv_lib_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        windows::mpv_lib_path()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Create a child window under `parent` (native HWND/NSView handle as isize).
/// Must be called on the UI thread (tauri setup). Returns host handle.
pub fn create_video_host(parent: isize) -> Option<isize> {
    #[cfg(windows)]
    {
        windows::create_video_host(parent)
    }
    #[cfg(not(windows))]
    {
        let _ = parent;
        None
    }
}

/// Move/resize the host (parent client coords, physical px). `restack_bottom`
/// keeps it below the webview child so transparent CSS regions reveal video.
pub fn set_host_rect(host: isize, x: i32, y: i32, w: i32, h: i32, restack_bottom: bool) {
    #[cfg(windows)]
    windows::set_host_rect(host, x, y, w, h, restack_bottom);
    #[cfg(not(windows))]
    {
        let _ = (host, x, y, w, h, restack_bottom);
    }
}

pub fn set_host_visible(host: isize, visible: bool) {
    #[cfg(windows)]
    windows::set_host_visible(host, visible);
    #[cfg(not(windows))]
    {
        let _ = (host, visible);
    }
}

/// Debug: host window geometry/visibility (video-not-visible troubleshooting).
#[tauri::command]
pub fn host_debug(state: tauri::State<'_, crate::AppState>) -> serde_json::Value {
    let host = *state.host_hwnd.lock().unwrap();
    #[cfg(windows)]
    {
        windows::host_debug(host)
    }
    #[cfg(not(windows))]
    {
        serde_json::json!({ "host": host, "platform": platform_name() })
    }
}
