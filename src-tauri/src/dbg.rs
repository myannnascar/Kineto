//! Debug diagnostics switch (M4-5). Everything chatty (mpv log pump, event
//! trace, [jf-login] dump) and the raw debug commands (`player_cmd`,
//! `host_debug`) are OFF in normal runs:
//!   KINETO_DEBUG=1  → logs on + debug commands allowed even in release builds
//! Debug (dev) builds additionally allow the debug commands without the env var,
//! so the CDP self-test tooling keeps working.
use std::sync::OnceLock;

pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("KINETO_DEBUG")
            .ok()
            .map(|v| !v.is_empty() && v != "0")
            .unwrap_or(false)
    })
}

/// True in dev builds (debug commands available without KINETO_DEBUG).
pub fn debug_build() -> bool {
    cfg!(debug_assertions)
}

#[macro_export]
macro_rules! dlog {
    ($($arg:tt)*) => {
        if $crate::dbg::enabled() {
            eprintln!($($arg)*);
        }
    };
}
