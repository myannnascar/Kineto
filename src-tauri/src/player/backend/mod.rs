//! Platform-neutral playback backend seam (M26 iOS PoC).
//!
//! Windows keeps using `PlayerCore` (libloading + HWND popup) through
//! `player::commands`. iOS has no window/popup model: its backend will be a
//! thin Rust wrapper around a Swift MPVUI bridge. This trait records the
//! minimal command surface that bridge must expose, so the platform split
//! stays explicit instead of growing more `cfg` branches in `commands.rs`.

#[allow(dead_code)]
pub trait PlaybackBackend {
    /// Open a Jellyfin media URL at a resume position (seconds).
    fn open(&mut self, url: &str, start_seconds: f64) -> Result<(), String>;
    fn set_pause(&mut self, pause: bool) -> Result<(), String>;
    fn seek(&mut self, seconds: f64) -> Result<(), String>;
    fn stop(&mut self) -> Result<(), String>;
    /// Current playback position in seconds (for session progress).
    fn position(&self) -> Result<f64, String>;
}

#[cfg(target_os = "ios")]
pub mod ios;
