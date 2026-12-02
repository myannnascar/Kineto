// Standalone control experiment: plain Win32 window + libmpv embed.
// Double-click safe: resolves dll/url relative to the exe.
use libloading::Library;
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_OWNDC, CreateWindowExW, DefWindowProcW, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
    RegisterClassExW, SW_SHOW, ShowWindow, TranslateMessage, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn main() {
    unsafe {
        let hinst = GetModuleHandleW(PCWSTR::null()).unwrap();
        let mut wc = WNDCLASSEXW::default();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.style = CS_OWNDC;
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinst.into();
        wc.hbrBackground = windows::Win32::Graphics::Gdi::CreateSolidBrush(
            windows::Win32::Foundation::COLORREF(0x202020),
        );
        wc.lpszClassName = w!("MpvTest");
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("MpvTest"),
            w!("mpv test"),
            WS_OVERLAPPEDWINDOW,
            100,
            100,
            1280,
            720,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .unwrap();
        let _ = ShowWindow(hwnd, SW_SHOW);

        let exe_dir = std::path::PathBuf::from(std::env::current_exe().unwrap());
        let exe_dir = exe_dir.parent().unwrap().to_path_buf();
        let lib = Library::new(exe_dir.join("libmpv-2.dll")).unwrap();
        type Create = unsafe extern "C" fn() -> *mut c_void;
        type Init = unsafe extern "C" fn(*mut c_void) -> i32;
        type SetOpt = unsafe extern "C" fn(*mut c_void, *const i8, *const i8) -> i32;
        type Cmd = unsafe extern "C" fn(*mut c_void, *const *const i8) -> i32;
        let create: libloading::Symbol<Create> = lib.get(b"mpv_create\0").unwrap();
        let init: libloading::Symbol<Init> = lib.get(b"mpv_initialize\0").unwrap();
        let setopt: libloading::Symbol<SetOpt> = lib.get(b"mpv_set_option_string\0").unwrap();
        let cmd: libloading::Symbol<Cmd> = lib.get(b"mpv_command\0").unwrap();
        let m = create();
        let cs = |s: &str| std::ffi::CString::new(s).unwrap();
        let opts: [(&str, String); 6] = [
            ("wid", (hwnd.0 as isize).to_string()),
            ("vo", "gpu".into()),
            ("gpu-context", "win".into()),
            ("hwdec", "auto-safe".into()),
            ("terminal", "yes".into()),
            ("load-scripts", "no".into()),
        ];
        for (k, v) in opts {
            let (k, v) = (cs(&k), cs(&v));
            setopt(m, k.as_ptr(), v.as_ptr());
        }
        init(m);
        let url = std::fs::read_to_string(exe_dir.join("../../../.dbg/streamurl.txt"))
            .or_else(|_| std::fs::read_to_string("../.dbg/streamurl.txt"))
            .unwrap();
        let url = cs(url.trim());
        let args = [
            b"loadfile\0".as_ptr() as *const i8,
            url.as_ptr(),
            std::ptr::null(),
        ];
        cmd(m, args.as_ptr());
        println!("playing ~30s - LOOK AT THE WINDOW");
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_secs() < 30 {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
