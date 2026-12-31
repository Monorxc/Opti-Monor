# faux_fond.py : un fond d'écran animé, accroché derrière les icônes de la façon que ces programmes décrivent publiquement :
# message 0x052C à Progman, puis la fenêtre WorkerW qui apparaît, sinon Progman. Il se raccroche quand Windows annonce une barre neuve.
import ctypes as C,ctypes.wintypes as W,time
u,k=C.windll.user32,C.windll.kernel32; u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
for f in ('FindWindowW','FindWindowExW','CreateWindowExW','SetParent','GetParent'): getattr(u,f).restype=C.c_void_p
u.FindWindowExW.argtypes=[C.c_void_p,C.c_void_p,W.LPCWSTR,W.LPCWSTR]; u.SetParent.argtypes=[C.c_void_p,C.c_void_p]
P=C.WINFUNCTYPE(C.c_ssize_t,C.c_void_p,W.UINT,C.c_size_t,C.c_ssize_t); u.DefWindowProcW.argtypes=[C.c_void_p,W.UINT,C.c_size_t,C.c_ssize_t]; u.DefWindowProcW.restype=C.c_ssize_t
class WC(C.Structure): _fields_=[('s',W.UINT),('p',P),('a',C.c_int),('b',C.c_int),('i',C.c_void_p),('ic',C.c_void_p),('cu',C.c_void_p),('br',C.c_void_p),('m',W.LPCWSTR),('n',W.LPCWSTR)]
neuve=u.RegisterWindowMessageW('TaskbarCreated'); fond=None; l,h=u.GetSystemMetrics(0),u.GetSystemMetrics(1)
def dire(*a): print(time.strftime('%H:%M:%S'),*a,flush=True)
def accrocher():
    global fond
    pm=u.FindWindowW('Progman',None)
    if not pm: dire('pas de Progman'); return
    r=C.c_size_t(); u.SendMessageTimeoutW(C.c_void_p(pm),0x052C,C.c_size_t(0xD),C.c_ssize_t(1),0,1000,C.byref(r)); time.sleep(.3)
    ou=u.FindWindowExW(pm,None,'WorkerW',None); f=None
    while not ou:
        f=u.FindWindowExW(None,f,'WorkerW',None)
        if not f: break
        if u.FindWindowExW(f,None,'SHELLDLL_DefView',None): ou=u.FindWindowExW(None,f,'WorkerW',None); break
    if not fond or not u.IsWindow(C.c_void_p(fond)):
        fond=u.CreateWindowExW(0x08000080,'FauxFond','Faux fond animé',0x80000000,0,0,l,h,None,None,None,None)
    u.SetParent(fond,ou or pm); u.SetWindowPos(C.c_void_p(fond),None,0,0,l,h,0x54); dire('accroché à',hex(ou or pm),'WorkerW' if ou else 'Progman',bool(u.GetParent(C.c_void_p(fond))))
def recevoir(f,m,w,x):
    if m==neuve: dire('barre neuve'); u.SetTimer(C.c_void_p(f),1,1500,None)
    if m==0x113 and w==2: dire('vivant, fond',bool(fond and u.IsWindow(C.c_void_p(fond))))
    if m==0x113 and w==1: u.KillTimer(C.c_void_p(f),1); accrocher()
    return u.DefWindowProcW(f,m,w,x)
p=P(recevoir)
for n,q in (('FauxFond',P(lambda *a: u.DefWindowProcW(*a))),('FauxFondChef',p)):
    c=WC(0,q,0,0,None,None,None,C.windll.gdi32.CreateSolidBrush(0x30A0F0),None,n); u.RegisterClassW(C.byref(c)); globals()['garde_'+n]=(c,q)
chef_=u.CreateWindowExW(0,'FauxFondChef','',0x80000000,0,0,1,1,None,None,None,None); u.SetTimer(C.c_void_p(chef_),2,10000,None); accrocher(); m=W.MSG()
while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
