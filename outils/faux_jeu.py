# faux_jeu.py <bord|exclusif|brut> : une fenêtre qui couvre l'écran, enferme la souris et, en « exclusif », se réduit dès qu'elle perd le clavier.
# « brut » : comme « bord », mais demande le clavier directement au pilote en refusant les raccourcis des autres programmes (RIDEV_NOHOTKEYS).
import ctypes as C,ctypes.wintypes as W,random,sys,time
hasard=random.Random(5)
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
            if mode=='lent': u.SetTimer(C.c_void_p(f),7,hasard.choice((80,200,350,600)),None)
    if m==0x113 and w==7:
        u.KillTimer(C.c_void_p(f),7)
        if u.GetForegroundWindow()!=f: u.ShowWindow(C.c_void_p(f),6)
    if m==2: u.PostQuitMessage(0)
    if m==0x14: return 1
    return u.DefWindowProcW(f,m,w,x)
p=P(recevoir); c=WC(0,p,0,0,None,None,None,C.windll.gdi32.CreateSolidBrush(0x402010),None,'FauxJeu'); u.RegisterClassW(C.byref(c))
u.CreateWindowExW.restype=C.c_void_p; f=u.CreateWindowExW(0,'FauxJeu','Faux jeu',0x90000000|0x20000,0,0,l,h,None,None,None,None)
if mode=='brut':
    class RI(C.Structure): _fields_=[('p',W.USHORT),('u',W.USHORT),('f',W.DWORD),('h',C.c_void_p)]
    r=RI(1,6,0x200,f); print('brut',u.RegisterRawInputDevices(C.byref(r),1,C.sizeof(RI)),flush=True)
u.SetForegroundWindow(C.c_void_p(f)); m=W.MSG()
if mode=='lent':
    # Un jeu qui occupe tout le processeur, n'écoute Windows qu'une fois par image, et ne lâche l'écran qu'après un moment.
    import threading,subprocess,os
    for n in range(max(1,(os.cpu_count() or 2)-1)): subprocess.Popen([sys.executable,'-c',f"import ctypes as C\nk=C.windll.kernel32; h=k.OpenProcess(0x100000,False,{os.getpid()})\nwhile k.WaitForSingleObject(h,0)==258: sum(range(20000))"],creationflags=0x08000000)
    while True:
        while u.PeekMessageW(C.byref(m),None,0,0,1):
            if m.message==0x12: sys.exit()
            u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
        time.sleep(.045)
while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
