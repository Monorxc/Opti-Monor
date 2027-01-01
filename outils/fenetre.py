"""Une fenêtre témoin, dans la session d'essai : fenetre.py <nom> <sorte> <dossier>. À la fermeture de la session, elle écrit ce qui se voit. Machines de GitHub seulement."""
import ctypes as C, ctypes.wintypes as W, json, os, sys, time
if os.environ.get('GITHUB_ACTIONS')!='true': raise SystemExit('seulement sur une machine de GitHub')
u=C.WinDLL('user32'); H=W.HWND; L=C.c_ssize_t; PROC=C.WINFUNCTYPE(L,H,W.UINT,W.WPARAM,W.LPARAM); nom,sorte,ou=sys.argv[1:4]
class CL(C.Structure): _fields_=[('style',W.UINT),('proc',PROC),('a',C.c_int),('b',C.c_int),('i',C.c_void_p),('icone',C.c_void_p),('curseur',C.c_void_p),('fond',C.c_void_p),('menu',W.LPCWSTR),('nom',W.LPCWSTR)]
u.DefWindowProcW.restype=L; u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]; u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD]+[C.c_int]*4+[H]+[C.c_void_p]*3
u.ShowWindow.argtypes=[H,C.c_int]; u.IsWindowVisible.argtypes=[H]; u.GetWindowTextW.argtypes=[H,W.LPWSTR,C.c_int]; u.GetMessageW.argtypes=[C.POINTER(W.MSG),H,W.UINT,W.UINT]; u.DispatchMessageW.argtypes=[C.POINTER(W.MSG)]
E=C.WINFUNCTYPE(W.BOOL,H,W.LPARAM)
def noter(quoi):
    v={}
    @E
    def un(f,_):
        b=C.create_unicode_buffer(80); u.GetWindowTextW(f,b,80)
        if b.value.startswith('Témoin '): v[b.value[7:]]=bool(u.IsWindowVisible(f))
        return True
    u.EnumWindows(un,0); open(os.path.join(ou,nom+'.txt'),'a',encoding='utf-8').write(json.dumps([time.time(),quoi,v])+'\n')
def proc(f,m,w,l):
    if m==0x11:
        noter('question')
        if sorte=='retient':
            # Comme un programme qui demande d'enregistrer : il ne répond pas encore à Windows, mais sa fenêtre vit.
            fin=time.time()+1.5; x=W.MSG(); u.PeekMessageW.argtypes=[C.POINTER(W.MSG),H,W.UINT,W.UINT,W.UINT]; dit=False
            while time.time()<fin:
                while u.PeekMessageW(C.byref(x),None,0,0,1): u.DispatchMessageW(C.byref(x))
                if not dit and u.IsWindowVisible(f): dit=True; noter('elle est à l\'écran')
                time.sleep(.01)
            noter('question, 1,5 s après')
        return 1
    if m==0x16: noter(f'fin {w}'); return 0
    if m==2: u.PostQuitMessage(0); return 0
    return u.DefWindowProcW(f,m,w,l)
p=PROC(proc); c=CL(proc=p,nom='Temoin',fond=6); u.RegisterClassW(C.byref(c)); i=sum(map(ord,nom))%6
f=u.CreateWindowExW(0,'Temoin','Témoin '+nom,0x00CF0000,60+50*i,40+35*i,460,300,None,None,None,None)
if sorte!='cachee': u.ShowWindow(f,3 if sorte=='agrandie' else 1)
m=W.MSG()
while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
