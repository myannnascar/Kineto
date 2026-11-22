import ctypes, ctypes.wintypes as wt, sys
u=ctypes.windll.user32; k=ctypes.windll.kernel32
pid_k=[]
# find kineto pids
TH32CS_SNAPPROCESS=2
class PE(ctypes.Structure):
    _fields_=[("cb",wt.DWORD),("cnt32",wt.DWORD),("cnt995",wt.DWORD),("exe",wt.WCHAR*256),
    ("prc",wt.WCHAR*256),("pid",wt.DWORD),("ld",wt.DWORD),("dfl",wt.DWORD),("h",wt.HANDLE)]
e=k.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0); pe=PE(); pe.cb=ctypes.sizeof(PE)
k.Process32FirstW(e,ctypes.byref(pe))
while k.Process32NextW(e,ctypes.byref(pe)):
    if pe.exe.lower()=="kineto.exe": pid_k.append(pe.pid)
found=[]
EnumProc=ctypes.WINFUNCTYPE(wt.BOOL,wt.HWND,wt.LPARAM)
def cb(h,l):
    p=wt.DWORD(); u.GetWindowThreadProcessId(h,ctypes.byref(p))
    if p.value in pid_k and u.IsWindowVisible(h):
        c=ctypes.create_unicode_buffer(256); u.GetClassNameW(h,c,256)
        r=wt.RECT(); u.GetWindowRect(h,ctypes.byref(r))
        found.append((h,c.value,r.left,r.top,r.right,r.bottom))
    return True
u.EnumWindows(EnumProc(cb),0)
for f in found: print(f)
# largest window = player
cand=[f for f in found if f[1]=="Tauri Window"]
if cand:
    h=max(cand,key=lambda f:(f[4]-f[2])*(f[5]-f[3]))[0]
    u.MoveWindow(h,-250,120,1920,1080,True); print("moved",h)
