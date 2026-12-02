//! The ONLY platform-branching boundary in the app.
//! Everything platform-specific (window surface, effects, mpv lib loading,
//! device naming) goes behind this module. Windows is implemented now;
//! macOS plugs in at M5 by filling `macos`.

use std::path::PathBuf;

#[cfg(target_os = "ios")]
pub mod apple;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)] // Mica reserved for a Win11-alt theme; Vibrancy = macOS (M5)
pub enum WindowEffect {
    Acrylic,  // Win11 (铁律 9：Win11 only，无 Win10 降级)
    Mica,     // Win11 alt
    Vibrancy, // macOS
}

pub trait Platform {
    /// Human-readable device name sent in the Jellyfin auth header.
    fn device_name() -> &'static str;
    fn platform_name() -> &'static str;
    /// Best translucent effect the OS supports; frontend degrades CSS accordingly.
    fn window_effect() -> WindowEffect;
}

#[cfg(target_os = "ios")]
pub use apple::ApplePlatform as Current;
#[cfg(target_os = "macos")]
pub use macos::MacOsPlatform as Current;
#[cfg(windows)]
pub use windows::WindowsPlatform as Current;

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

/// Create the native video host window (mpv `wid` target). Must be called on
/// the UI thread (tauri setup). Returns host handle.
pub fn create_video_host() -> Option<isize> {
    #[cfg(windows)]
    {
        windows::create_video_host()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Track the player window: host covers its client area, z-ordered directly
/// below it (player webview is transparent → video shows through).
pub fn track_host_below(host: isize, anchor: isize) {
    #[cfg(windows)]
    windows::track_host_below(host, anchor);
    #[cfg(not(windows))]
    {
        let _ = (host, anchor);
    }
}

/// Hide + park the host off-screen (idle / player closed).
pub fn park_host(host: isize) {
    #[cfg(windows)]
    windows::park_host(host);
    #[cfg(not(windows))]
    {
        let _ = host;
    }
}

/// Whether the host window is still alive.
pub fn host_alive(host: isize) -> bool {
    #[cfg(windows)]
    {
        windows::host_alive(host)
    }
    #[cfg(not(windows))]
    {
        host != 0
    }
}

/// Topmost band on/off for the host popup (PiP, M4-4).
pub fn set_host_topmost(host: isize, on: bool) {
    #[cfg(windows)]
    windows::set_host_topmost(host, on);
    #[cfg(not(windows))]
    {
        let _ = (host, on);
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

/// Whether a window is minimized (iconic). macOS returns false (M5 stub).
pub fn is_iconic(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        windows::is_iconic(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Kill Win11's 1px window border / rounded corners (M21-9) — the video fills
/// the whole window rect, so that light border line shows up over the picture.
pub fn hide_window_border(hwnd: isize) {
    #[cfg(windows)]
    windows::hide_window_border(hwnd);
    #[cfg(not(windows))]
    {
        let _ = hwnd;
    }
}

/// M22: collapse the invisible non-client frame so client == window rect —
/// webview overlay and mpv popup then share one exact rect (no edge seam).
pub fn collapse_nc_frame(hwnd: isize) {
    #[cfg(windows)]
    windows::collapse_nc_frame(hwnd);
    #[cfg(not(windows))]
    {
        let _ = hwnd;
    }
}

/// Move the video popup off every monitor while it must stay invisible (M21-8)
/// — hiding it stalls mpv's swapchain and blacks the picture ~200ms on restore.
pub fn stash_host(host: isize) {
    #[cfg(windows)]
    windows::stash_host(host);
    #[cfg(not(windows))]
    {
        let _ = host;
    }
}

/// Turn off DWM's minimize/restore animation for a window (M21-4: the frontend
/// animates picture+OSC itself). No-op on non-Windows.
pub fn disable_dwm_transitions(hwnd: isize) {
    #[cfg(windows)]
    windows::disable_dwm_transitions(hwnd);
    #[cfg(not(windows))]
    {
        let _ = hwnd;
    }
}

// ---- Secret vault (M4-2) -------------------------------------------------
// The Jellyfin access token must not live as plain JSON in the config file.
// Windows: Credential Manager (generic credential). macOS Keychain plugs in at
// M5. Callers get `false`/`None` when no vault exists on this platform and are
// expected to fall back to their own storage rather than lose the login.

/// Store (or overwrite) the secret for `target`.
pub fn credential_store(target: &str, user: &str, secret: &str) -> bool {
    #[cfg(windows)]
    {
        windows::credential_store(target, user, secret)
    }
    #[cfg(not(windows))]
    {
        let _ = (target, user, secret);
        false
    }
}

/// Read the secret for `target`, or None when absent.
pub fn credential_load(target: &str) -> Option<String> {
    #[cfg(windows)]
    {
        windows::credential_load(target)
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        None
    }
}

/// Remove the secret (logout). Missing = success.
pub fn credential_delete(target: &str) -> bool {
    #[cfg(windows)]
    {
        windows::credential_delete(target)
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        false
    }
}

/// Debug: host window geometry/visibility (video-not-visible troubleshooting).
/// Debug builds / KINETO_DEBUG=1 only (M4-5).
#[tauri::command]
pub fn host_debug(state: tauri::State<'_, crate::AppState>) -> Result<serde_json::Value, String> {
    if !crate::dbg::enabled() && !crate::dbg::debug_build() {
        return Err("host_debug 仅在调试模式可用".into());
    }
    let host = *state.host_hwnd.lock().unwrap();
    #[cfg(windows)]
    {
        Ok(windows::host_debug(host))
    }
    #[cfg(not(windows))]
    {
        Ok(serde_json::json!({ "host": host, "platform": platform_name() }))
    }
}
