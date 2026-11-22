use super::{Platform, WindowEffect};
use std::path::PathBuf;
use std::sync::Once;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_BOTTOM, RegisterClassExW, SW_HIDE, SW_SHOW,
    SWP_NOACTIVATE, SetWindowPos, ShowWindow, WINDOW_STYLE, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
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

// ---- mpv video host: WS_CHILD window stacked below the webview ------------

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

pub fn create_video_host(parent: isize) -> Option<isize> {
    if parent == 0 {
        return None;
    }
    let hinst = unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?;
    HOST_CLASS.call_once(|| unsafe {
        let mut wc = WNDCLASSEXW::default();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(host_wndproc);
        wc.hInstance = hinst.into();
        wc.hbrBackground = CreateSolidBrush(COLORREF(0x0000FF)); // debug red (BGR)
        wc.lpszClassName = w!("KinetoMpvHost");
        RegisterClassExW(&wc);
    });
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            w!("KinetoMpvHost"),
            PCWSTR::null(),
            WINDOW_STYLE(WS_CHILD.0 | WS_CLIPSIBLINGS.0),
            0,
            0,
            640,
            360,
            Some(HWND(parent as *mut _)),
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

pub fn set_host_rect(host: isize, x: i32, y: i32, w: i32, h: i32, restack_bottom: bool) {
    if host == 0 {
        return;
    }
    let hwnd = HWND(host as *mut _);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            if restack_bottom {
                Some(HWND_BOTTOM)
            } else {
                None
            },
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE,
        );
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
        GetParent, GetWindowLongPtrW, GetWindowRect, IsWindow, IsWindowVisible, GWL_STYLE,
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
            "parent": GetParent(hwnd).map(|p| p.0 as isize).unwrap_or(0),
        })
    }
}
