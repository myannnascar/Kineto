use super::{Platform, WindowEffect};
use std::path::PathBuf;
use std::sync::Once;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetParent, GetWindow, GetWindowRect, IsWindow,
    RegisterClassExW, SW_HIDE, SW_SHOW, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
    SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSEXW, GW_HWNDNEXT,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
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
        // Win11 build 22000+ supports Acrylic; Win10 falls back to opaque.
        if is_windows_11() {
            WindowEffect::Acrylic
        } else {
            WindowEffect::None
        }
    }
}

fn is_windows_11() -> bool {
    // RtlGetVersion reports the real build number (GetVersionLie on 8.1+).
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfoExW) -> i32;
    }
    #[repr(C)]
    struct OsVersionInfoExW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
        w_service_pack_major: u16,
        w_service_pack_minor: u16,
    }
    let mut info = OsVersionInfoExW {
        dw_os_version_info_size: std::mem::size_of::<OsVersionInfoExW>() as u32,
        dw_major_version: 0,
        dw_minor_version: 0,
        dw_build_number: 0,
        dw_platform_id: 0,
        sz_csd_version: [0; 128],
        w_service_pack_major: 0,
        w_service_pack_minor: 0,
    };
    unsafe {
        RtlGetVersion(&mut info);
    }
    info.dw_build_number >= 22000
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
    let p = dir.join("libmpv-2.dll");
    p.exists().then_some(p)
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

/// Cover `anchor`'s client area exactly and sit DIRECTLY BELOW it in z-order
/// (the player window is transparent there, so the video shows through).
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
        let _ = GetClientRect(anchor_h, &mut rc);
        let (w, h) = (rc.right.max(1), rc.bottom.max(1));
        let mut pt = windows::Win32::Foundation::POINT { x: 0, y: 0 };
        let _ = windows::Win32::Graphics::Gdi::ClientToScreen(anchor_h, &mut pt);
        let mut cur = windows::Win32::Foundation::RECT::default();
        let _ = GetWindowRect(hwnd, &mut cur);
        let pos_ok = cur.left == pt.x
            && cur.top == pt.y
            && cur.right - cur.left == w
            && cur.bottom - cur.top == h;
        let z_ok = GetWindow(anchor_h, GW_HWNDNEXT)
            .map(|n| n.0 == hwnd.0)
            .unwrap_or(false);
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
            pt.x,
            pt.y,
            w,
            h,
            SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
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
