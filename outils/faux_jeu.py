# faux_jeu.py <bord|exclusif|brut> : une fenêtre qui couvre l'écran, enferme la souris et, en « exclusif », se réduit dès qu'elle perd le clavier.
# « brut » : comme « bord », mais demande le clavier directement au pilote en refusant les raccourcis des autres programmes (RIDEV_NOHOTKEYS).
import ctypes as C,ctypes.wintypes as W,sys
u,k=C.windll.user32,C.windll.kernel32; mode=sys.argv[1]
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
P=C.WINFUNCTYPE(C.c_ssize_t,C.c_void_p,W.UINT,C.c_size_t,C.c_ssize_t); u.DefWindowProcW.argtypes=[C.c_void_p,W.UINT,C.c_size_t,C.c_ssize_t]; u.DefWindowProcW.restype=C.c_ssize_t
class WC(C.Structure): _fields_=[('s',W.UINT),('p',P),('a',C.c_int),('b',C.c_int),('i',C.c_void_p),('ic',C.c_void_p),('cu',C.c_void_p),('br',C.c_void_p),('m',W.LPCWSTR),('n',W.LPCWSTR)]
l,h=u.GetSystemMetrics(0),u.GetSystemMetrics(1)
def recevoir(f,m,w,x):
    if m==0x1C: # WM_ACTIVATEAPP
        if w: r=W.RECT(l//4,h//4,l*3//4,h*3//4); u.ClipCursor(C.byref(r))
        else:
            u.ClipCursor(None)
            if mode=='exclusif': u.ShowWindow(C.c_void_p(f),6)
    if m==2: u.PostQuitMessage(0)
    if m==0x14: return 1
    return u.DefWindowProcW(f,m,w,x)
p=P(recevoir); c=WC(0,p,0,0,None,None,None,C.windll.gdi32.CreateSolidBrush(0x402010),None,'FauxJeu'); u.RegisterClassW(C.byref(c))
u.CreateWindowExW.restype=C.c_void_p; f=u.CreateWindowExW(0,'FauxJeu','Faux jeu',0x90000000|0x20000,0,0,l,h,None,None,None,None)
if mode=='brut':
    class RI(C.Structure): _fields_=[('p',W.USHORT),('u',W.USHORT),('f',W.DWORD),('h',C.c_void_p)]
    r=RI(1,6,0x200,f); print('brut',u.RegisterRawInputDevices(C.byref(r),1,C.sizeof(RI)),flush=True)
u.SetForegroundWindow(C.c_void_p(f)); m=W.MSG()
while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
