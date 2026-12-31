"""Une interface minuscule : fenêtre de bureau, écoute de Windows, et au choix la partie « immersive ». interface.py <journal> [immersif]"""
from commun import *
J=open(sys.argv[1],'w',encoding='utf-8',buffering=1)
def ecrire(*a): print(time.strftime('%H:%M:%S'),*a,file=J)
WP=C.WINFUNCTYPE(C.c_ssize_t,H,W.UINT,W.WPARAM,W.LPARAM); u.DefWindowProcW.restype=C.c_ssize_t; u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]
u.RegisterWindowMessageW.argtypes=[W.LPCWSTR]; CROCHET=u.RegisterWindowMessageW('SHELLHOOK'); VUS={}
@WP
def proc(f,m,w,l):
    if m==CROCHET: ecrire('shellhook',hex(w),hex(l))
    elif m==0x112: ecrire('WM_SYSCOMMAND',hex(w)); 
    elif m==0x312: ecrire('raccourci',w)
    elif m not in VUS: VUS[m]=1; ecrire('message',hex(m),hex(w))
    if m==0x112 and (w&0xFFF0)==0xF130: return 0
    return u.DefWindowProcW(f,m,w,l)
class WC(C.Structure): _fields_=[('style',W.UINT),('proc',WP),('a',C.c_int),('b',C.c_int),('inst',C.c_void_p),('ico',C.c_void_p),('cur',C.c_void_p),('br',C.c_void_p),('menu',W.LPCWSTR),('nom',W.LPCWSTR)]
g=C.WinDLL('gdi32'); g.CreateSolidBrush.restype=C.c_void_p
u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,W.HMENU,C.c_void_p,C.c_void_p]; u.SetShellWindow.argtypes=[H]; u.SetTaskmanWindow.argtypes=[H]; u.RegisterShellHookWindow.argtypes=[H]; u.SetWindowPos.argtypes=[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; u.RegisterHotKey.argtypes=[H,C.c_int,W.UINT,W.UINT]
w=WC(proc=proc,nom='EssaiBureau',br=g.CreateSolidBrush(0x604020)); u.RegisterClassW(C.byref(w))
f=u.CreateWindowExW(0x80,'EssaiBureau','bureau',0x90000000,0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1),None,None,None,None); u.SetWindowPos(f,1,0,0,0,0,0x13)
ecrire('SetShellWindow',u.SetShellWindow(f),'SetTaskmanWindow',u.SetTaskmanWindow(f),'RegisterShellHookWindow',u.RegisterShellHookWindow(f))
for n,(m,v,t) in enumerate([(8,0x45,'E'),(8,0x44,'D'),(8,0x52,'R'),(8,0x49,'I'),(8,0x56,'V'),(12,0x53,'Maj+S'),(8,0x41,'A'),(8,0x4E,'N'),(8,0x09,'Tab'),(8,0x20,'Espace'),(8,0x25,'gauche'),(8,0x27,'droite'),(8,0x26,'haut'),(8,0x28,'bas'),(8,0x4C,'L'),(8,0x31,'1'),(8,0x58,'X'),(8,0x50,'P'),(8,0x2C,'Impr'),(8,0x4D,'M'),(8,0xBE,'point'),(8,0x47,'G'),(9,0x09,'Alt+Tab'),(1,0x09,'Alt+Tab seul'),(2,0x1B,'Ctrl+Echap'),(8,0x5B,'Windows seule')]): ecrire('raccourci demandé',n,t,u.RegisterHotKey(f,n,m|0x4000,v),C.get_last_error())
if 'immersif' in sys.argv:
    class GUID(C.Structure): _fields_=[('a',C.c_uint32),('b',C.c_uint16),('c',C.c_uint16),('d',C.c_ubyte*8)]
    def gu(s): x=GUID(); o.CLSIDFromString(C.c_wchar_p(s),C.byref(x)); return x
    o.CoInitializeEx(None,2); p=C.c_void_p()
    r=o.CoCreateInstance(C.byref(gu('{c71c41f1-ddad-42dc-a8fc-f5bfc61df957}')),None,1,C.byref(gu('{1c56b3e4-e6ea-4ced-8a74-73b72c6bd435}')),C.byref(p)); ecrire('constructeur',hex(r&0xffffffff),p.value)
    if r==0:
        def appel(p,n,*a): vt=C.cast(C.cast(p,C.POINTER(C.c_void_p))[0],C.POINTER(C.c_void_p)); return C.WINFUNCTYPE(C.c_long,C.c_void_p,*[C.c_void_p]*len(a))(vt[n])(p,*a)&0xffffffff
        c=C.c_void_p(); r=appel(p,3,C.cast(C.byref(c),C.c_void_p)); ecrire('commande',hex(r),c.value)
        if c.value: ecrire('démarrée',hex(appel(c,3)))
m=W.MSG(); u.GetMessageW.argtypes=[C.c_void_p,H,W.UINT,W.UINT]
while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
