"""Ce dont les essais ont besoin : fenêtres, mémoire, photos. Machines de GitHub seulement."""
import ctypes as C, ctypes.wintypes as W, os, subprocess as S, sys, time, winreg
if os.environ.get('GITHUB_ACTIONS')!='true': raise SystemExit('seulement sur une machine de GitHub')
u=C.WinDLL('user32',use_last_error=True)
k=C.WinDLL('kernel32',use_last_error=True)
nt=C.WinDLL('ntdll')
sh=C.WinDLL('shell32')
o=C.WinDLL('ole32')
u.SetProcessDpiAwarenessContext.argtypes=[C.c_void_p]
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
H=W.HWND
for n,r,a in [('GetShellWindow',H,[]),('GetTaskmanWindow',H,[]),('FindWindowExW',H,[H,H,W.LPCWSTR,W.LPCWSTR]),('PostMessageW',W.BOOL,[H,W.UINT,W.WPARAM,W.LPARAM]),('GetWindowThreadProcessId',W.DWORD,[H,C.POINTER(W.DWORD)]),('IsWindowVisible',W.BOOL,[H]),('GetClassNameW',C.c_int,[H,W.LPWSTR,C.c_int]),('GetWindowTextW',C.c_int,[H,W.LPWSTR,C.c_int]),('GetWindowRect',W.BOOL,[H,C.POINTER(W.RECT)]),('IsWindow',W.BOOL,[H]),('GetThreadDesktop',C.c_void_p,[W.DWORD]),('GetUserObjectInformationW',W.BOOL,[C.c_void_p,C.c_int,C.c_void_p,W.DWORD,C.c_void_p]),('GetForegroundWindow',H,[])]:
    f=getattr(u,n); f.restype=r; f.argtypes=a
k.OpenProcess.restype=C.c_void_p
k.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD]
k.CloseHandle.argtypes=[C.c_void_p]
k.TerminateProcess.argtypes=[C.c_void_p,C.c_uint]
k.GetExitCodeProcess.argtypes=[C.c_void_p,C.POINTER(W.DWORD)]
k.WaitForSingleObject.argtypes=[C.c_void_p,W.DWORD]
nt.NtQuerySystemInformation.argtypes=[C.c_ulong,C.c_void_p,C.c_ulong,C.c_void_p]
SORTIE=sys.argv[1] if len(sys.argv)>1 else 'sortie'
def dire(*a): print(time.strftime('%H:%M:%S'),*a,flush=True)
def titre(t): print('\n=====',t,flush=True)
def processus():
    """nom, pid, session, mémoire privée validée (Ko), privée présente (Ko), fils"""
    t=C.c_ulong(1<<21)
    while True:
        b=C.create_string_buffer(t.value)
        if nt.NtQuerySystemInformation(5,b,t,C.byref(t))==0: break
        t=C.c_ulong(t.value+(1<<18))
    v=[];p=0
    while True:
        s=C.c_ulong.from_buffer(b,p).value; l=C.c_ushort.from_buffer(b,p+56).value; q=C.c_size_t.from_buffer(b,p+64).value
        v.append(dict(nom=C.wstring_at(q,l//2) if l and q else '-',pid=C.c_size_t.from_buffer(b,p+80).value,pere=C.c_size_t.from_buffer(b,p+88).value,ses=C.c_ulong.from_buffer(b,p+100).value,privee=C.c_size_t.from_buffer(b,p+200).value//1024,presente=C.c_longlong.from_buffer(b,p+8).value//1024,fils=C.c_ulong.from_buffer(b,p+4).value))
        if not s: return v
        p+=s
def des(nom): return [x for x in processus() if x['nom'].lower()==nom.lower()]
def nom_de(pid): return next((x['nom'] for x in processus() if x['pid']==pid),'?')
def pid_de(f): p=W.DWORD(); u.GetWindowThreadProcessId(f,C.byref(p)); return p.value
def classe(f): b=C.create_unicode_buffer(256); u.GetClassNameW(f,b,256); return b.value
def texte(f): b=C.create_unicode_buffer(256); u.GetWindowTextW(f,b,256); return b.value
def rect(f): r=W.RECT(); u.GetWindowRect(f,C.byref(r)); return r.left,r.top,r.right,r.bottom
def fenetres(visibles=True):
    v=[]
    @C.WINFUNCTYPE(W.BOOL,H,W.LPARAM)
    def un(f,_):
        if not visibles or u.IsWindowVisible(f): v.append(f)
        return True
    u.EnumWindows(un,0); return v
def trouver(c): return u.FindWindowExW(None,None,c,None)
def attendre(q,s=10,pas=.05):
    d=time.time()
    while time.time()-d<s:
        if q(): return round(time.time()-d,2)
        time.sleep(pas)
    return None
