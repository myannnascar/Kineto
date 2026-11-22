//! libmpv wrapper: runtime-loaded (libloading), thread-safe calls only.
//! FFI signatures mirror mpv/client.h (kept in src-tauri/mpv-headers/).
use libloading::Library;
use serde_json::json;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::Arc;
use tauri::Emitter;

#[repr(C)]
pub struct MpvEvent {
    pub event_id: c_int,
    pub error: c_int,
    /// Field order verified against bundled client.h (reply_userdata BEFORE data).
    pub reply_user_data: u64,
    pub data: *mut c_void,
}

#[repr(C)]
struct MpvEventProperty {
    name: *mut c_char,
    format: c_int,
    data: *mut c_void,
}

const EV_NONE: c_int = 0;
const EV_SHUTDOWN: c_int = 1;
const EV_LOG_MESSAGE: c_int = 2;
const EV_PROPERTY_CHANGE: c_int = 22; // verified against bundled mpv client.h
const FMT_STRING: c_int = 1;

#[repr(C)]
struct MpvEventLogMessage {
    prefix: *mut c_char,
    level: *mut c_char,
    text: *mut c_char,
    _error_code: c_int,
}

/// Send/Sync wrapper for the mpv handle (mpv client API is thread-safe).
pub struct MpvHandle(pub *mut c_void);
unsafe impl Send for MpvHandle {}
unsafe impl Sync for MpvHandle {}

pub struct MpvLib {
    _lib: Library,
    pub create: extern "C" fn() -> *mut c_void,
    pub initialize: extern "C" fn(*mut c_void) -> c_int,
    pub set_option_string: extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    pub set_property_string: extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    pub get_property_string: extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
    pub free: extern "C" fn(*mut c_void),
    pub command: extern "C" fn(*mut c_void, *const *const c_char) -> c_int,
    pub observe_property: extern "C" fn(*mut c_void, u64, *const c_char, c_int) -> c_int,
    pub wait_event: extern "C" fn(*mut c_void, f64) -> *mut MpvEvent,
    pub request_log_messages: extern "C" fn(*mut c_void, *const c_char) -> c_int,
}

fn load_fn<'a>(
    lib: &'a Library,
    name: &[u8],
) -> Result<libloading::Symbol<'a, unsafe extern "C" fn()>, String> {
    unsafe { lib.get(name) }
        .map_err(|e| format!("mpv 符号缺失 {:?}: {e}", String::from_utf8_lossy(name)))
}

impl MpvLib {
    pub fn load(path: &std::path::Path) -> Result<Arc<Self>, String> {
        let lib = unsafe { Library::new(path) }.map_err(|e| format!("加载 libmpv 失败: {e}"))?;

        macro_rules! sym {
            ($n:literal) => {{
                let raw = load_fn(&lib, $n)?;
                let f: unsafe extern "C" fn() = *raw;
                unsafe { std::mem::transmute::<unsafe extern "C" fn(), _>(f) }
            }};
        }
        let out = Arc::new(Self {
            create: sym!(b"mpv_create\0"),
            initialize: sym!(b"mpv_initialize\0"),
            set_option_string: sym!(b"mpv_set_option_string\0"),
            set_property_string: sym!(b"mpv_set_property_string\0"),
            get_property_string: sym!(b"mpv_get_property_string\0"),
            free: sym!(b"mpv_free\0"),
            command: sym!(b"mpv_command\0"),
            observe_property: sym!(b"mpv_observe_property\0"),
            wait_event: sym!(b"mpv_wait_event\0"),
            request_log_messages: sym!(b"mpv_request_log_messages\0"),
            _lib: lib,
        });
        Ok(out)
    }
}

fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}

pub struct PlayerCore {
    lib: Arc<MpvLib>,
    handle: MpvHandle,
}

impl PlayerCore {
    /// Create an mpv instance rendering into the platform video host window.
    pub fn new(lib: Arc<MpvLib>, wid: isize) -> Result<Self, String> {
        let handle = (lib.create)();
        if handle.is_null() {
            return Err("mpv_create 失败".into());
        }
        let wid_s = wid.to_string();
        let opts: [(&str, &str); 10] = [
            ("wid", wid_s.as_str()),
            ("vo", "gpu"),
            ("gpu-context", "win"),
            ("config", "no"),
            ("idle", "yes"),
            ("keep-open", "yes"),
            ("hwdec", "auto-safe"),
            ("terminal", "no"),
            ("load-scripts", "no"),
            ("input-default-bindings", "no"),
        ];
        for (k, v) in opts {
            let (k, v) = (cstr(k), cstr(v));
            (lib.set_option_string)(handle, k.as_ptr(), v.as_ptr());
        }
        if (lib.initialize)(handle) != 0 {
            return Err("mpv_initialize 失败".into());
        }
        // Surface mpv internal errors in the dev log (invisible otherwise; terminal=no).
        (lib.request_log_messages)(handle, c"status".as_ptr());
        let core = Self {
            lib,
            handle: MpvHandle(handle),
        };
        for p in [
            "time-pos",
            "duration",
            "pause",
            "eof-reached",
            "idle-active",
            "audio-bitrate",
            "video-bitrate",
        ] {
            let p = cstr(p);
            (core.lib.observe_property)(handle, 0, p.as_ptr(), FMT_STRING);
        }
        Ok(core)
    }

    pub fn set(&self, key: &str, value: &str) -> Result<(), String> {
        let (k, v) = (cstr(key), cstr(value));
        let r = (self.lib.set_property_string)(self.handle.0, k.as_ptr(), v.as_ptr());
        if r == 0 {
            Ok(())
        } else {
            Err(format!("set {key} 失败 (mpv {r})"))
        }
    }

    pub fn get_string(&self, key: &str) -> Option<String> {
        let k = cstr(key);
        let p = (self.lib.get_property_string)(self.handle.0, k.as_ptr());
        if p.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        (self.lib.free)(p as *mut c_void);
        Some(s)
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let cs: Vec<CString> = args.iter().map(|a| cstr(a)).collect();
        let mut ptrs: Vec<*const c_char> = cs
            .iter()
            .map(|c| c.as_ptr())
            .chain(std::iter::once(std::ptr::null()))
            .collect();
        let r = (self.lib.command)(self.handle.0, ptrs.as_mut_ptr());
        if r == 0 {
            Ok(())
        } else {
            Err(format!("mpv 命令失败 ({r})"))
        }
    }

    /// Pump mpv events -> tauri `player-event` { name, value }.
    pub fn spawn_event_loop(&self, app: tauri::AppHandle) {
        let handle = MpvHandle(self.handle.0);
        let lib = self.lib.clone();
        std::thread::spawn(move || pump_events(app, lib, handle));
    }
}

fn pump_events(app: tauri::AppHandle, lib: Arc<MpvLib>, handle: MpvHandle) {
    eprintln!("[pump] event thread started");
    loop {
        let ev = (lib.wait_event)(handle.0, 1.0);
        if ev.is_null() {
            continue;
        }
        let ev = unsafe { &*ev };
        if ev.event_id != EV_NONE {
            eprintln!("[ev] id={} err={}", ev.event_id, ev.error);
        }
        match ev.event_id {
            EV_NONE => {}
            EV_SHUTDOWN => break,
            EV_LOG_MESSAGE => {
                if !ev.data.is_null() {
                    let m = unsafe { &*(ev.data as *const MpvEventLogMessage) };
                    let s = |p: *mut c_char| unsafe {
                        if p.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(p).to_string_lossy().into_owned()
                        }
                    };
                    eprintln!("[mpv:{}] {}", s(m.level), s(m.text));
                }
            }
            EV_PROPERTY_CHANGE => {
                if ev.data.is_null() {
                    continue;
                }
                let prop = unsafe { &*(ev.data as *const MpvEventProperty) };
                if prop.format != FMT_STRING || prop.name.is_null() {
                    let nm = if prop.name.is_null() {
                        "<null>".to_string()
                    } else {
                        unsafe { CStr::from_ptr(prop.name) }
                            .to_string_lossy()
                            .into_owned()
                    };
                    eprintln!("[prop-skip] fmt={} name={nm}", prop.format);
                    continue;
                }
                let name = unsafe { CStr::from_ptr(prop.name) }
                    .to_string_lossy()
                    .into_owned();
                let value = if prop.data.is_null() {
                    serde_json::Value::Null
                } else {
                    // client.h: value is char** — data points to the string pointer.
                    let s = unsafe { *(prop.data as *const *const c_char) };
                    if s.is_null() {
                        serde_json::Value::Null
                    } else {
                        json!(unsafe { CStr::from_ptr(s) }.to_string_lossy())
                    }
                };
                let _ = app.emit("player-event", json!({ "name": name, "value": value }));
                eprintln!("[pump] {name}={value:?}");
            }
            _ => {}
        }
    }
}
