use super::{Platform, WindowEffect};
use std::path::PathBuf;
use std::sync::Once;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GW_HWNDNEXT, GetParent, GetWindow, GetWindowRect, IsIconic,
    IsWindow, IsWindowVisible, RegisterClassExW, SW_HIDE, SW_SHOW, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
    WNDCLASSEXW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

pub struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn device_name() -> &'static str {
        "Windows PC"
    }
    fn platform_name() -> &'static str {
        "windows"
    }
    fn window_effect() -> WindowEffect {
        // 铁律 9（Win11 only）：不再探测版本/降级，Acrylic 恒可用。
        WindowEffect::Acrylic
    }
}

// ---- mpv video host: unowned WS_POPUP kept DIRECTLY BELOW the player -----
// WHY: WebView2 paints via DirectComposition visuals attached above normal
// child-HWND content — a WS_CHILD host is NEVER composited (verified 2025-11:
// red host invisible in every z-order), not even through transparent webview
// pixels. An UNOWNED top-level popup inserted just below the (transparent)
// player window shows through the webview's alpha — giving true translucent
// OSC/title overlays painted by the webview ON TOP of the native video.
// `track_host_below` re-asserts size+pos+z each poll; safe from any thread
// thanks to SWP_ASYNCWINDOWPOS (M2-12b deadlock lesson: never touch the
// popup synchronously from window-event handlers).

pub fn mpv_lib_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    // dev: build.rs copies the dll next to the exe; INSTALLED (NSIS
    // bundle.resources) it lives in `resources/` next to the exe — M4.5-3
    // installer test found the installed build could not find its mpv.
    [
        dir.join("libmpv-2.dll"),
        dir.join("resources").join("libmpv-2.dll"),
    ]
    .into_iter()
    .find(|p| p.exists())
}

static HOST_CLASS: Once = Once::new();

unsafe extern "system" fn host_wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

pub fn create_video_host() -> Option<isize> {
    let hinst = unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?;
    HOST_CLASS.call_once(|| unsafe {
        let mut wc = WNDCLASSEXW::default();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(host_wndproc);
        wc.hInstance = hinst.into();
        wc.hbrBackground = CreateSolidBrush(COLORREF(0)); // black letterbox
        wc.lpszClassName = w!("KinetoMpvHost");
        RegisterClassExW(&wc);
    });
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0),
            w!("KinetoMpvHost"),
            PCWSTR::null(),
            WINDOW_STYLE(WS_POPUP.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0),
            -32000, // parked off-screen until first tracking tick
            -32000,
            1,
            1,
            None, // unowned: z-order vs the player window is explicit
            None,
            Some(hinst.into()),
            None,
        )
    };
    let hwnd = hwnd.ok()?;
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    Some(hwnd.0 as isize)
}

/// Cover `anchor`'s WHOLE window rect and sit DIRECTLY BELOW it in z-order (the
/// player window is transparent there, so the video shows through).
/// M21-8: the rect used to be the CLIENT area only, but tao keeps an 8px
/// invisible resize border on frameless windows (window 1936x1089 vs client
/// 1920x1080) — on a transparent window that band showed the desktop as a
/// permanent "transparent frame" around the video. Covering the window rect
/// hides it; the aspect is unchanged (16/9 either way), so nothing is
/// letterboxed or cropped.
/// Cheap: skips SetWindowPos when geometry and z-order are already correct.
pub fn track_host_below(host: isize, anchor: isize) {
    if host == 0 || anchor == 0 {
        return;
    }
    let hwnd = HWND(host as *mut _);
    let anchor_h = HWND(anchor as *mut _);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() || !IsWindow(Some(anchor_h)).as_bool() {
            return;
        }
        let mut rc = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(anchor_h, &mut rc);
        let (x, y) = (rc.left, rc.top);
        let (w, h) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
        let mut cur = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(hwnd, &mut cur);
        let pos_ok =
            cur.left == x && cur.top == y && cur.right - cur.left == w && cur.bottom - cur.top == h;
        // z-order check: the host must sit directly below the anchor. Invisible
        // top-level helper windows (tauri's "Default IME" window becomes one once
        // the window goes always-on-top in PiP mode, M4-4) sit in between and are
        // skipped — otherwise the cheap no-op path would never trigger again and
        // every rAF tick would call SetWindowPos.
        let mut next = GetWindow(anchor_h, GW_HWNDNEXT).ok();
        for _ in 0..8 {
            let Some(w) = next else { break };
            if IsWindow(Some(w)).as_bool() && IsWindowVisible(w).as_bool() {
                break;
            }
            next = GetWindow(w, GW_HWNDNEXT).ok();
        }
        let z_ok = next.map(|w| w.0 == hwnd.0).unwrap_or(false);
        if pos_ok && z_ok {
            return;
        }
        // SWP_ASYNCWINDOWPOS: post the request instead of synchronously sending
        // window messages — the sync cascade into mpv's child-window thread
        // deadlocked the UI thread on maximize/restore (M2-12b).
        // hwndInsertAfter = anchor → host lands just below the player window.
        let _ = SetWindowPos(
            hwnd,
            Some(anchor_h),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Put the popup in the topmost band (PiP small-window mode, M4-4) or take it
/// back out. Needed because `track_host_below` inserts it after the anchor
/// window: when the anchor becomes topmost, a non-topmost popup cannot follow
/// it into the topmost band.
pub fn set_host_topmost(host: isize, on: bool) {
    if host == 0 {
        return;
    }
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE,
    };
    unsafe {
        let _ = SetWindowPos(
            HWND(host as *mut _),
            Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// Hide + move the popup far off-screen (idle state).
pub fn park_host(host: isize) {
    if host == 0 {
        return;
    }
    unsafe {
        let _ = ShowWindow(HWND(host as *mut _), SW_HIDE);
        let _ = SetWindowPos(
            HWND(host as *mut _),
            None,
            -32000,
            -32000,
            1,
            1,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// True if the host HWND is still a live window.
pub fn host_alive(host: isize) -> bool {
    host != 0
        && unsafe {
            windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(HWND(host as *mut _))).as_bool()
        }
}

pub fn set_host_visible(host: isize, visible: bool) {
    if host == 0 {
        return;
    }
    unsafe {
        let _ = ShowWindow(
            HWND(host as *mut _),
            if visible { SW_SHOW } else { SW_HIDE },
        );
    }
}

/// True while the anchor window is minimized (iconic). Used by the rAF track
/// loop to skip repositioning the video popup during the minimize/restore
/// animation — moving the popup while DWM animates the (transparent) player
/// window tears the picture away from the frame and looks broken.
pub fn is_iconic(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { IsIconic(HWND(hwnd as *mut _)).as_bool() }
}

/// M21-8: keep the video popup ALIVE while the player window is minimized or
/// animating. SW_HIDE makes mpv's swapchain go stale — on restore the picture
/// stays black for ~200ms (measured), which users read as a stutter at the
/// moment of restore. Moving it far off every monitor keeps it presenting
/// frames; the normal tracking call puts it back.
pub fn stash_host(host: isize) {
    if host == 0 {
        return;
    }
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    };
    let hwnd = HWND(host as *mut _);
    unsafe {
        let mut rc = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(hwnd, &mut rc);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let _ = SetWindowPos(
            hwnd,
            None,
            -30000,
            -30000,
            w,
            h,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        );
    }
}

/// M21-9 + M24: the DWM setup the player window needs.
///
/// Win11 draws a light frame (1px visible border + rounded corners) around a
/// top-level window. The video popup covers the whole window rect, so that
/// border is painted ON TOP of the picture. `DWMWA_BORDER_COLOR = COLOR_NONE`
/// plus `DWMWCP_DONOTROUND` switch it off — and that is ALL this window needs.
///
/// M24 (2026-12-02) — do NOT resurrect these three "helpful" calls, all
/// measured on real hardware to make the picture worse (a 30px white caption
/// strip carrying the window title + 7px white strips left/right/bottom, the
/// user's "失焦白带" report):
///   * `DwmExtendFrameIntoClientArea(-1)` ("sheet of glass", the old M21-9 hack
///     against the 1px border) — DWM then composites its OWN frame into the
///     window surface; the webview is transparent there, so those frame pixels
///     cover the video. `DWMWA_CAPTION_BUTTON_BOUNDS` still reports a 29px
///     caption region even with WS_CAPTION stripped, so DWM has a frame to draw.
///   * `DWMWA_NCRENDERING_POLICY = DISABLED` — forces a frame re-render, band back.
///   * swallowing `WM_NCACTIVATE(FALSE)`/`WM_NCPAINT` in our proc — band back.
/// The band is instead prevented by never letting DWM render a frame for this
/// window in the first place: the window is created hidden and
/// `collapse_nc_frame` runs before the first paint (see player_open).
fn apply_borderless_dwm(h: HWND) {
    use windows::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DwmSetWindowAttribute,
    };
    let none: u32 = DWMWA_COLOR_NONE;
    let square = DWMWCP_DONOTROUND;
    unsafe {
        let hr_border = DwmSetWindowAttribute(
            h,
            DWMWA_BORDER_COLOR,
            &none as *const u32 as *const core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let hr_corner = DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &square as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        dlog!("[dwm] border={:?} corner={:?}", hr_border, hr_corner);
    }
}

pub fn hide_window_border(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    apply_borderless_dwm(HWND(hwnd as *mut _));
}

/// M22: make the client rect cover the WHOLE window rect.
///
/// tao keeps WS_CAPTION|WS_THICKFRAME on `decorations(false)` windows and only
/// hides the frame via WM_NCCALCSIZE, so a 1920x1080 client lives inside a
/// 1936x1089 window (8px on left/right/bottom, 1px on top). The video popup
/// covers the window rect to avoid showing the desktop through that band
/// (M21-8), which makes the picture ~0.8% larger than the webview's overlay
/// layer — the user sees a translucent "layer seam" ring at the left, right
/// and bottom edges (2026-11-30 report).
///
/// Answering WM_NCCALCSIZE with 0 collapses the non-client area: client ==
/// window, so the webview and the mpv popup share one exact rect and the ring
/// disappears. Setting the style bits with SetWindowLong does NOT work (tao
/// recomputes them in its own WM_NCCALCSIZE handler), hence the proc hook.
///
/// M24: the hook has to be installed before the window is ever shown
/// (`player_open` builds it with `.visible(false)` and calls this first). DWM
/// renders its frame into the window surface on the first paint, and a window
/// it has already rendered keeps those frame pixels — see apply_borderless_dwm.
/// M25: this runs on EVERY player_open, so the guard is per-HWND: a new window
/// after close/reopen must be set up again, while the same window must not be
/// re-hooked or given a visible-window SWP_FRAMECHANGED.
/// (owner HWND, original wndproc) for the player subclass. The owner is part
/// of the state on purpose (M25): closing the player destroys the window but
/// a process-global "already hooked" flag would survive, making the NEXT
/// window skip the whole recipe and show a 1px white DWM caption line.
static FRAMELESS_STATE: std::sync::Mutex<Option<(isize, isize)>> = std::sync::Mutex::new(None);

unsafe extern "system" fn frameless_exact_proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, WM_NCCALCSIZE, WNDPROC,
    };
    if msg == WM_NCCALCSIZE && wp.0 != 0 {
        return LRESULT(0);
    }
    // Never hold this lock across a Win32 call that can send window messages.
    let prev = FRAMELESS_STATE
        .lock()
        .ok()
        .and_then(|g| g.map(|(_, prev)| prev))
        .unwrap_or(0);
    if prev != 0 {
        let f: WNDPROC = unsafe { std::mem::transmute(prev) };
        return unsafe { CallWindowProcW(f, h, msg, wp, lp) };
    }
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

pub fn collapse_nc_frame(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GWLP_WNDPROC, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_CAPTION, WS_SYSMENU,
    };
    let h = HWND(hwnd as *mut _);
    unsafe {
        // Guard against double-hooking the SAME window: chaining
        // frameless_exact_proc onto itself is infinite recursion -> stack
        // overflow (0xc000041d). A DIFFERENT hwnd is a new player window after
        // close/reopen and MUST get the full recipe again — the old global-only
        // guard skipped it and left a 1px white DWM caption line (M25).
        // On the reuse path do nothing: the hook already answers WM_NCCALCSIZE,
        // and a visible-window SWP_FRAMECHANGED can make DWM repaint its frame.
        {
            let g = FRAMELESS_STATE.lock().unwrap();
            if g.map(|(owner, _)| owner == hwnd).unwrap_or(false) {
                return;
            }
        }
        let prev = SetWindowLongPtrW(h, GWLP_WNDPROC, frameless_exact_proc as *const () as isize);
        if prev == 0 {
            return; // hook failed — keep tao's proc rather than losing messages
        }
        *FRAMELESS_STATE.lock().unwrap() = Some((hwnd, prev));
        // M23: tao's decorations(false) keeps WS_CAPTION|WS_SYSMENU, so DWM draws
        // its own min/max/close buttons on top of our self-drawn OSC set. Strip
        // the caption bits (only possible here: our hook answers WM_NCCALCSIZE, so
        // tao can no longer add them back).
        // M24: this now happens while the window is still HIDDEN, i.e. before DWM
        // ever renders it — that is what keeps DWM's frame (29px caption + 7px
        // sizing border) out of the picture. Do the same trick from a visible
        // window and the frame stays painted; see the M24 experiment matrix.
        let style = GetWindowLongPtrW(h, GWL_STYLE) & !((WS_CAPTION | WS_SYSMENU).0 as isize);
        let _ = SetWindowLongPtrW(h, GWL_STYLE, style);
        // Force a non-client recalculation so the new client rect takes effect
        // before the first frame is tracked.
        let _ = SetWindowPos(
            h,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        // Diagnostic (KINETO_DEBUG=1): what frame does DWM still think this
        // window has, and is client == window?
        use windows::Win32::Foundation::{POINT, RECT};
        use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_BUTTON_BOUNDS, DwmGetWindowAttribute};
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect};
        let mut cb = RECT::default();
        let hr = DwmGetWindowAttribute(
            h,
            DWMWA_CAPTION_BUTTON_BOUNDS,
            &mut cb as *mut RECT as *mut core::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        );
        let mut wr = RECT::default();
        let mut cr = RECT::default();
        let mut pt = POINT { x: 0, y: 0 };
        let _ = GetWindowRect(h, &mut wr);
        let _ = GetClientRect(h, &mut cr);
        let _ = ClientToScreen(h, &mut pt);
        dlog!(
            "[dwm] style={:#x} captionBtn={} {:?} win=({},{})-({},{}) client={}x{} origin=({},{})",
            GetWindowLongPtrW(h, GWL_STYLE) & 0xFFFF_FFFF,
            hr.is_ok(),
            (cb.left, cb.top, cb.right, cb.bottom),
            wr.left,
            wr.top,
            wr.right,
            wr.bottom,
            cr.right - cr.left,
            cr.bottom - cr.top,
            pt.x - wr.left,
            pt.y - wr.top
        );
    }
}

/// Disable DWM's own minimize/restore zoom animation for the player window.
/// M21-4: the frontend already animates picture+OSC as ONE surface with CSS;
/// leaving DWM's animation on makes a second, border-only zoom chase it (the
/// webview is transparent and its still has already faded out by then).
/// `DWMWA_TRANSITIONS_FORCEDISABLED = 3`, value is a BOOL(TRUE).
pub fn disable_dwm_transitions(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
    let disable: i32 = 1;
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut _),
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &disable as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Debug: geometry + visibility of the host window (client & screen coords).
pub fn host_debug(host: isize) -> serde_json::Value {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, GetWindowRect, IsWindow, IsWindowVisible,
    };
    if host == 0 {
        return serde_json::json!({"host": 0});
    }
    let hwnd = HWND(host as *mut _);
    let mut rc = windows::Win32::Foundation::RECT::default();
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        let _ = GetWindowRect(hwnd, &mut rc);
        let _ = ClientToScreen(hwnd, &mut pt);
        serde_json::json!({
            "host": host,
            "isWindow": IsWindow(Some(hwnd)).as_bool(),
            "visible": IsWindowVisible(hwnd).as_bool(),
            "style": format!("{:#x}", GetWindowLongPtrW(hwnd, GWL_STYLE)),
            "screenRect": [rc.left, rc.top, rc.right, rc.bottom],
            "below": GetParent(hwnd).map(|p| p.0 as isize).unwrap_or(0),
        })
    }
}

// ---- Secret vault: Windows Credential Manager (M4-2) ---------------------
// Generic credentials keyed by "kineto:jellyfin:<serverUrl>", persisted for the
// local machine. The access token used to sit in kineto.json in plain text.

fn wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

pub fn credential_store(target: &str, user: &str, secret: &str) -> bool {
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW,
    };
    use windows::core::PWSTR;
    if secret.is_empty() || secret.len() as u32 > 512 {
        return false; // generic-credential blob limit (tokens are ~32 bytes)
    }
    let mut t = wide(target);
    let mut u = wide(user);
    let blob = secret.as_bytes();
    let mut cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(t.as_mut_ptr()),
        Comment: PWSTR::null(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(u.as_mut_ptr()),
        ..Default::default()
    };
    unsafe { CredWriteW(&mut cred, 0).is_ok() }
}

pub fn credential_load(target: &str) -> Option<String> {
    use windows::Win32::Security::Credentials::{
        CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW,
    };
    let t = wide(target);
    let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
    let ok = unsafe {
        CredReadW(
            windows::core::PCWSTR(t.as_ptr()),
            CRED_TYPE_GENERIC,
            None,
            &mut ptr,
        )
    };
    if ok.is_err() || ptr.is_null() {
        return None;
    }
    let out = unsafe {
        let c = &*ptr;
        let secret = if c.CredentialBlob.is_null() || c.CredentialBlobSize == 0 {
            String::new()
        } else {
            let b = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            String::from_utf8_lossy(b).into_owned()
        };
        CredFree(ptr as *const _);
        secret
    };
    (!out.is_empty()).then_some(out)
}

pub fn credential_delete(target: &str) -> bool {
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
    let t = wide(target);
    unsafe { CredDeleteW(windows::core::PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None).is_ok() }
}
