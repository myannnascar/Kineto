//! libmpv wrapper: runtime-loaded (libloading), thread-safe calls only.
//! FFI signatures mirror mpv/client.h (kept in src-tauri/mpv-headers/).
use libloading::Library;
use serde_json::{Value, json};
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
const EV_END_FILE: c_int = 7;
const EV_PROPERTY_CHANGE: c_int = 22; // verified against bundled mpv client.h
/// mpv_end_file_reason: 0=EOF 2=STOP 3=QUIT 4=ERROR 5=REDIRECT
const END_FILE_ERROR: i32 = 4;

/// mpv_event_end_file (field order per bundled client.h). NOTE: `reason` is a C
/// **enum** (4 bytes) — reading it as i64 silently misreads every field.
#[repr(C)]
struct MpvEventEndFile {
    reason: i32,
    error: i32,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: i32,
}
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
    /// Typed setter — some choice properties (sub-border-style) reject STRING
    /// format (-9 PROPERTY_FORMAT) but accept MPV_FORMAT_INT64.
    pub set_property: extern "C" fn(*mut c_void, *const c_char, c_int, *const c_void) -> c_int,
    pub get_property_string: extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
    pub free: extern "C" fn(*mut c_void),
    pub command: extern "C" fn(*mut c_void, *const *const c_char) -> c_int,
    pub observe_property: extern "C" fn(*mut c_void, u64, *const c_char, c_int) -> c_int,
    pub wait_event: extern "C" fn(*mut c_void, f64) -> *mut MpvEvent,
    pub request_log_messages: extern "C" fn(*mut c_void, *const c_char) -> c_int,
    /// Human-readable name for an mpv error code (M4.5-1: 错误中文直显).
    pub error_string: extern "C" fn(c_int) -> *const c_char,
    /// Frees the core. Safe only once every client (our event pump thread!) has
    /// released it — see `PlayerCore::destroy` (M4-6: the host-rebuild path used
    /// to leak the whole old mpv instance).
    pub terminate_destroy: extern "C" fn(*mut c_void),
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
            set_property: sym!(b"mpv_set_property\0"),
            get_property_string: sym!(b"mpv_get_property_string\0"),
            free: sym!(b"mpv_free\0"),
            command: sym!(b"mpv_command\0"),
            observe_property: sym!(b"mpv_observe_property\0"),
            wait_event: sym!(b"mpv_wait_event\0"),
            request_log_messages: sym!(b"mpv_request_log_messages\0"),
            error_string: sym!(b"mpv_error_string\0"),
            terminate_destroy: sym!(b"mpv_terminate_destroy\0"),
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
    /// The mpv event pump thread (must exit before terminate_destroy).
    event_thread: Option<std::thread::JoinHandle<()>>,
}

impl PlayerCore {
    /// Create an mpv instance rendering into the platform video host window.
    pub fn new(lib: Arc<MpvLib>, wid: isize) -> Result<Self, String> {
        let handle = (lib.create)();
        if handle.is_null() {
            return Err("mpv_create 失败".into());
        }
        let wid_s = wid.to_string();
        let opts: [(&str, &str); 12] = [
            ("wid", wid_s.as_str()),
            ("vo", "gpu"),
            // M4.6: d3d11 原生渲染后端（mpv 0.42+）。原 "win"(桌面 GL) 在 AMD 上无 DX
            // interop，auto-safe 只能退 d3d11va-copy；d3d11 上下文下拿到真零拷贝
            // d3d11va，且是 amf_frc（AMD 补帧）的硬前提（.dbg/frc_probe3.py 实测，
            // 2026-11-24：24→47.9fps）。ANGLE 缺 libEGL 直接段错误，不用。
            ("gpu-context", "d3d11"),
            ("config", "no"),
            ("idle", "yes"),
            ("keep-open", "yes"),
            ("hwdec", "auto-safe"),
            ("terminal", "no"),
            ("load-scripts", "no"),
            ("input-default-bindings", "no"),
            // Seekable http direct-play counts as a "file" for mpv: cache is
            // OFF by default, which also makes `cache-bps` (the OSC throughput,
            // M3-7) null. Force it on.
            ("cache", "yes"),
            ("cache-secs", "10"),
        ];
        for (k, v) in opts {
            let (k, v) = (cstr(k), cstr(v));
            (lib.set_option_string)(handle, k.as_ptr(), v.as_ptr());
        }
        if (lib.initialize)(handle) != 0 {
            return Err("mpv_initialize 失败".into());
        }
        let core = Self {
            lib,
            handle: MpvHandle(handle),
            event_thread: None,
        };
        // mpv stays silent unless asked (terminal=no): only the debug switch
        // requests its log stream (M4-5).
        if crate::dbg::enabled() {
            (core.lib.request_log_messages)(handle, c"status".as_ptr());
        }
        for p in [
            "time-pos",
            "duration",
            "pause",
            "eof-reached",
            "idle-active",
            "audio-bitrate",
            "video-bitrate",
            "cache-bps", // legacy; kept harmlessly (null on modern mpv)
            // Live network throughput for the OSC (M3-7): node marshalled to
            // JSON STRING; frontend reads .["raw-input-rate"] from it.
            "demuxer-cache-state",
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

    /// MPV_FORMAT_INT64 = 4 (client.h v0.42；旧注释写 2 是错的—2=OSD_STRING，
    /// 备用函数未接线所以从未暴露，M4.6 没它时用就坏)。
    pub fn set_int(&self, key: &str, value: i64) -> Result<(), String> {
        let k = cstr(key);
        let r = (self.lib.set_property)(
            self.handle.0,
            k.as_ptr(),
            4,
            &value as *const i64 as *const c_void,
        );
        if r == 0 {
            Ok(())
        } else {
            Err(format!("set_int {key} 失败 (mpv {r})"))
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

    /// mpv's own track list, read leaf-by-leaf as sub-properties (node-typed
    /// `track-list` itself cannot be fetched as STRING -> -9 FORMAT).
    /// kind: "audio" | "video" | "sub". The `id` here is exactly what the
    /// `aid`/`sid` properties expect — NOT the Jellyfin MediaStream Index.
    pub fn tracks(&self, kind: &str) -> Vec<Value> {
        let count: i64 = self
            .get_string("track-list/count")
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        let mut out = Vec::new();
        for i in 0..count {
            let leaf = |k: &str| self.get_string(&format!("track-list/{i}/{k}"));
            if leaf("type").as_deref() != Some(kind) {
                continue;
            }
            out.push(json!({
                "id": leaf("id").and_then(|s| s.trim().parse::<i64>().ok()),
                "lang": leaf("lang"),
                "title": leaf("title"),
                "codec": leaf("codec"),
                "default": leaf("default").as_deref() == Some("yes"),
                "selected": leaf("selected").as_deref() == Some("yes"),
            }));
        }
        out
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
    pub fn spawn_event_loop(&mut self, app: tauri::AppHandle) {
        let handle = MpvHandle(self.handle.0);
        let lib = self.lib.clone();
        self.event_thread = Some(std::thread::spawn(move || pump_events(app, lib, handle)));
    }

    /// Tear the mpv core down completely (M4-6). Order matters: `quit` shuts the
    /// core down, the pump thread gets SHUTDOWN and returns from its
    /// mpv_wait_event, and only then may terminate_destroy run — calling it
    /// while a client is still waiting is a use-after-free.
    pub fn destroy(mut self) {
        let _ = self.command(&["quit"]);
        if let Some(t) = self.event_thread.take() {
            let _ = t.join();
        }
        (self.lib.terminate_destroy)(self.handle.0);
        self.handle = MpvHandle(std::ptr::null_mut());
    }
}

fn pump_events(app: tauri::AppHandle, lib: Arc<MpvLib>, handle: MpvHandle) {
    dlog!("[pump] event thread started");
    loop {
        let ev = (lib.wait_event)(handle.0, 1.0);
        if ev.is_null() {
            continue;
        }
        let ev = unsafe { &*ev };
        if ev.event_id != EV_NONE && ev.event_id != EV_PROPERTY_CHANGE {
            dlog!("[ev] id={} err={}", ev.event_id, ev.error);
        }
        match ev.event_id {
            EV_NONE => {}
            EV_SHUTDOWN => break,
            EV_END_FILE => {
                // The load/playback attempt ended; reason=ERROR is the signal the
                // HLS transcode fallback reacts to (M4-3).
                if !ev.data.is_null() {
                    let f = unsafe { &*(ev.data as *const MpvEventEndFile) };
                    if f.reason == END_FILE_ERROR {
                        // M4.5-1: surface a readable reason (mpv error name) so the
                        // player window can show 「直连与转码均失败：…」 verbatim.
                        let name = unsafe {
                            let p = (lib.error_string)(f.error);
                            if p.is_null() {
                                String::new()
                            } else {
                                CStr::from_ptr(p).to_string_lossy().into_owned()
                            }
                        };
                        let why = if name.is_empty() || name == "error" {
                            format!("mpv 错误码 {}", f.error)
                        } else {
                            name
                        };
                        let _ = app.emit(
                            "player-event",
                            json!({ "name": "end-file-error", "value": why }),
                        );
                    }
                }
            }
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
                    dlog!("[mpv:{}] {}", s(m.level), s(m.text));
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
                    dlog!("[prop-skip] fmt={} name={nm}", prop.format);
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
                dlog!("[pump] {name}={value:?}");
            }
            _ => {}
        }
    }
}
