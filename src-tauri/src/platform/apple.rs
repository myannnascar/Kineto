//! iOS platform stub — PoC stage (M26).
//!
//! Phone playback is a single full-screen surface: there is no separate
//! player window, no HWND popup and no DWM frame to collapse. Those platform
//! hooks stay no-ops via the `cfg(not(windows))` fallbacks in `mod.rs`.
//! The native mpv view (MPVUI / libmpv XCFramework) is bridged on the Swift
//! side of the generated Xcode project, not here.

use super::{Platform, WindowEffect};

pub struct ApplePlatform;

impl Platform for ApplePlatform {
    fn device_name() -> &'static str {
        "iOS"
    }
    fn platform_name() -> &'static str {
        "ios"
    }
    fn window_effect() -> WindowEffect {
        // No desktop window chrome on iOS; keep the frontend capability enum
        // stable until a native/iOS-specific theme is defined.
        WindowEffect::Vibrancy
    }
}
