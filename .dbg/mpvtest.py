import ctypes, ctypes.wintypes as wt, time
dll=ctypes.CDLL("D:/Kineto/src-tauri/target/debug/libmpv-2.dll")
user32=ctypes.windll.user32
WNDPROC=ctypes.WINFUNCTYPE(ctypes.c_longlong,wt.HWND,wt.UINT,ctypes.c_void_p,ctypes.c_longlong)
def wp(h,m,w,l): return user32.DefWindowProcW(h,m,w,l)
cb=WNDPROC(wp)
class WC(ctypes.Structure):
    _fields_=[("cbSize",wt.UINT),("style",wt.UINT),("lpfnWndProc",WNDPROC),
    ("cbClsExtra",ctypes.c_int),("cbWndExtra",ctypes.c_int),("hInstance",wt.HINSTANCE),
    ("hIcon",wt.HICON),("hCursor",wt.HANDLE),("hbrBackground",wt.HBRUSH),
    ("lpszMenuName",wt.LPCWSTR),("lpszClassName",wt.LPCWSTR),("hIconSm",wt.HICON)]
wc=WC(cbSize=ctypes.sizeof(WC),lpfnWndProc=cb,hInstance=ctypes.windll.kernel32.GetModuleHandleW(None),
     lpszClassName="MpvTest",hbrBackground=ctypes.c_void_p(5))
user32.RegisterClassW(ctypes.byref(wc))
hwnd=user32.CreateWindowExW(0,"MpvTest","mpv test",0x00CF0000|0x10000000,100,100,1280,720,None,None,None,None)
user32.ShowWindow(hwnd,5); user32.UpdateWindow(hwnd)
dll.mpv_create.restype=ctypes.c_void_p
m=dll.mpv_create()
def opt(k,v): dll.mpv_set_option_string(m,k.encode(),v.encode())
opt("wid",str(hwnd)); opt("vo","gpu"); opt("gpu-context","win")
opt("hwdec","auto-safe"); opt("terminal","no"); opt("load-scripts","no")
dll.mpv_initialize(m)
url=open(".dbg/streamurl.txt").read().strip()
dll.mpv_command(m,(ctypes.c_char_p*3)(b"loadfile",url.encode(),None))
t=time.time()
while time.time()-t<8:
    user32.PeekMessageW(None,None,0,0,1); time.sleep(0.01)
print("done")
