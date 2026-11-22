//! macOS support lands at M5. This stub keeps the trait boundary honest and
//! compiles on macOS so CI matrix can be enabled without code changes.
use super::{Platform, WindowEffect};

pub struct MacOsPlatform;

impl Platform for MacOsPlatform {
    fn device_name() -> &'static str {
        "macOS"
    }
    fn platform_name() -> &'static str {
        "macos"
    }
    fn window_effect() -> WindowEffect {
        WindowEffect::Vibrancy
    }
}
