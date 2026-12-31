# Un programme avec une icône près de l'heure. « sourd » : il n'écoute pas TaskbarCreated.
import ctypes as C,ctypes.wintypes as W,sys,time
mode,sortie=sys.argv[1:3]; u=C.WinDLL('user32'); s=C.WinDLL('shell32'); k=C.WinDLL('kernel32')
def dire(*a): open(sortie,'a',encoding='utf-8').write(time.strftime('%H:%M:%S ')+' '.join(map(str,a))+'\n')
class NID(C.Structure): _fields_=[('cb',W.DWORD),('f',C.c_void_p),('n',W.UINT),('quels',W.UINT),('m',W.UINT),('icone',C.c_void_p),('texte',C.c_wchar*128),('etat',W.DWORD),('masque',W.DWORD),('info',C.c_wchar*256),('v',W.UINT),('titre',C.c_wchar*64),('fl',W.DWORD),('g',C.c_byte*16),('b',C.c_void_p)]
class NII(C.Structure): _fields_=[('cb',W.DWORD),('f',C.c_void_p),('n',W.UINT),('g',C.c_byte*16)]
P=C.WINFUNCTYPE(C.c_ssize_t,C.c_void_p,W.UINT,C.c_size_t,C.c_ssize_t); u.DefWindowProcW.argtypes=[C.c_void_p,W.UINT,C.c_size_t,C.c_ssize_t]; u.DefWindowProcW.restype=C.c_ssize_t; u.CreateWindowExW.restype=C.c_void_p; u.LoadIconW.restype=C.c_void_p; u.LoadIconW.argtypes=[C.c_void_p,C.c_void_p]
cree=u.RegisterWindowMessageW('TaskbarCreated')
def ajouter():
    n=NID(); n.cb=C.sizeof(n); n.f=f; n.n=7; n.quels=7; n.m=0x8001; n.icone=u.LoadIconW(None,32515 if mode=='sourd' else 32516); n.texte='Faux '+mode; 
    for essai in range(20): # Windows la refuse tant que sa barre s'ouvre
        x=s.Shell_NotifyIconW(0,C.byref(n)); dire('ajoutée',x)
        if x: return
        time.sleep(1)
def ou(): i=NII(); i.cb=C.sizeof(i); i.f=f; i.n=7; r=W.RECT(); h=s.Shell_NotifyIconGetRect(C.byref(i),C.byref(r)); dire('place',hex(h&0xffffffff),(r.left,r.top,r.right,r.bottom))
def recevoir(h,m,w,l):
    if m==cree: dire('annonce entendue'); mode=='poli' and ajouter()
    if m==0x113: ou()
    if m==0x8001 and l in (0x202,0x205): dire('clic',hex(l))
    return u.DefWindowProcW(h,m,w,l)
rappel=P(recevoir)
class WC(C.Structure): _fields_=[('style',W.UINT),('p',P),('a',C.c_int),('b',C.c_int),('i',C.c_void_p),('ic',C.c_void_p),('cu',C.c_void_p),('br',C.c_void_p),('menu',W.LPCWSTR),('nom',W.LPCWSTR)]
c=WC(p=rappel,nom='FauxPlateau'+mode); u.RegisterClassW(C.byref(c)); f=u.CreateWindowExW(0,'FauxPlateau'+mode,'Faux '+mode,0,0,0,10,10,None,None,None,None); ajouter(); u.SetTimer(C.c_void_p(f),1,8000,None); m=W.MSG()
while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
