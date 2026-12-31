"""Ce dont les essais ont besoin : fenêtres, mémoire, photos. Machines de GitHub seulement."""
import ctypes as C, ctypes.wintypes as W, os, subprocess as S, sys, time, winreg
if os.environ.get('GITHUB_ACTIONS')!='true': raise SystemExit('seulement sur une machine de GitHub')
u=C.WinDLL('user32',use_last_error=True); k=C.WinDLL('kernel32',use_last_error=True); nt=C.WinDLL('ntdll'); ps=C.WinDLL('psapi'); sh=C.WinDLL('shell32'); o=C.WinDLL('ole32')
u.SetProcessDpiAwarenessContext.argtypes=[C.c_void_p]; u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
H=W.HWND
for n,r,a in [('GetShellWindow',H,[]),('GetTaskmanWindow',H,[]),('FindWindowExW',H,[H,H,W.LPCWSTR,W.LPCWSTR]),('PostMessageW',W.BOOL,[H,W.UINT,W.WPARAM,W.LPARAM]),('GetWindowThreadProcessId',W.DWORD,[H,C.POINTER(W.DWORD)]),('IsWindowVisible',W.BOOL,[H]),('GetClassNameW',C.c_int,[H,W.LPWSTR,C.c_int]),('GetWindowTextW',C.c_int,[H,W.LPWSTR,C.c_int]),('GetWindowRect',W.BOOL,[H,C.POINTER(W.RECT)]),('IsWindow',W.BOOL,[H]),('GetThreadDesktop',C.c_void_p,[W.DWORD]),('GetUserObjectInformationW',W.BOOL,[C.c_void_p,C.c_int,C.c_void_p,W.DWORD,C.c_void_p]),('GetForegroundWindow',H,[])]:
    f=getattr(u,n); f.restype=r; f.argtypes=a
k.OpenProcess.restype=C.c_void_p; k.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD]; k.CloseHandle.argtypes=[C.c_void_p]; k.TerminateProcess.argtypes=[C.c_void_p,C.c_uint]; k.GetExitCodeProcess.argtypes=[C.c_void_p,C.POINTER(W.DWORD)]; k.WaitForSingleObject.argtypes=[C.c_void_p,W.DWORD]
nt.NtQuerySystemInformation.argtypes=[C.c_ulong,C.c_void_p,C.c_ulong,C.c_void_p]
SORTIE=sys.argv[1] if len(sys.argv)>1 else 'sortie'
def dire(*a): print(time.strftime('%H:%M:%S'),*a,flush=True)
def titre(t): print('\n=====',t,flush=True)
def ps1(c,t=60):
    """Par un fichier, jamais par un tuyau : un programme lancé au passage le garderait ouvert, et la lecture ne finirait pas."""
    import tempfile
    with tempfile.TemporaryFile() as f:
        p=S.Popen(['powershell','-NoProfile','-Command',c],stdin=S.DEVNULL,stdout=f,stderr=f)
        try: p.wait(t)
        except S.TimeoutExpired: p.kill(); return 'trop long'
        f.seek(0); return f.read().decode('utf-8','replace').strip()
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
class PI(C.Structure): _fields_=[('cb',W.DWORD)]+[(n,C.c_size_t) for n in 'valide limite pic total libre cache noyau pagine nonpagine page'.split()]+[(n,W.DWORD) for n in('h','p','t')]
def systeme():
    i=PI(); i.cb=C.sizeof(PI); ps.GetPerformanceInfo(C.byref(i),i.cb); return i.valide*i.page/2**20,(i.total-i.libre)*i.page/2**20
SUIVIS=('explorer.exe','StartMenuExperienceHost.exe','ShellExperienceHost.exe','SearchHost.exe','SearchApp.exe','ShellHost.exe','RuntimeBroker.exe','TextInputHost.exe','sihost.exe','ApplicationFrameHost.exe','LockApp.exe','Widgets.exe','WidgetService.exe','msedgewebview2.exe','CrossDeviceResume.exe','dllhost.exe','dwm.exe','ctfmon.exe','backgroundTaskHost.exe','taskhostw.exe','SystemSettings.exe','Dossiers.exe')
def releve(quoi,n=5,pause=3):
    a=[]
    for i in range(n): a.append(systeme()); time.sleep(pause)
    v=sorted(x[0] for x in a); p=sorted(x[1] for x in a); P=processus(); d={}
    for x in P:
        if x['nom'] in SUIVIS: e=d.setdefault(x['nom'],[0,0,0]); e[0]+=1; e[1]+=x['privee']/1024; e[2]+=x['presente']/1024
    dire(f"MESURE {quoi} : validée {v[n//2]:.0f} Mo ({v[0]:.0f}–{v[-1]:.0f}), physique {p[n//2]:.0f} Mo ({p[0]:.0f}–{p[-1]:.0f}), {len(P)} programmes")
    for m,e in sorted(d.items(),key=lambda x:-x[1][1]): print(f'      {m:32} {e[0]} programme(s), privée {e[1]:7.1f} Mo, présente {e[2]:7.1f} Mo')
    global TOUS
    T={}
    for x in P: e=T.setdefault(x['nom'],[0,0]); e[0]+=x['privee']/1024; e[1]+=1
    TOUS=T; return v[n//2],p[n//2],d
def ecarts(a,b):
    r=sorted(((b.get(n,[0,0])[0]-a.get(n,[0,0])[0],n,a.get(n,[0,0])[1],b.get(n,[0,0])[1]) for n in set(a)|set(b)),key=lambda x:-abs(x[0]))
    dire(f"ÉCARTS, somme de tous les programmes : {sum(x[0] for x in r):+.0f} Mo privés"); [print(f'      {n:36} {d:+8.1f} Mo, programmes {i} -> {j}') for d,n,i,j in r[:14] if abs(d)>=1]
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
def montrer_fenetres(t=''):
    c={x['pid']:x['nom'] for x in processus()}; print('   fenêtres visibles',t)
    for f in fenetres():
        r=rect(f)
        if r[2]>r[0] and r[3]>r[1]: print(f'      {classe(f):40} «{texte(f)[:40]}» {r} {c.get(pid_de(f))}')
def trouver(c): return u.FindWindowExW(None,None,c,None)
def attendre(q,s=10,pas=.05):
    d=time.time()
    while time.time()-d<s:
        if q(): return round(time.time()-d,2)
        time.sleep(pas)
    return None
def photo(n):
    """L'écran, sans lancer d'autre programme : rien ne prend le clavier."""
    import zlib,struct
    g=C.WinDLL('gdi32'); V=C.c_void_p
    for f,a in (('CreateCompatibleDC',[V]),('CreateCompatibleBitmap',[V,C.c_int,C.c_int]),('SelectObject',[V,V])): getattr(g,f).restype=V; getattr(g,f).argtypes=a
    u.GetDC.restype=V; u.GetDC.argtypes=[V]; g.BitBlt.argtypes=[V]+[C.c_int]*4+[V,C.c_int,C.c_int,W.DWORD]; g.GetDIBits.argtypes=[V,V,C.c_uint,C.c_uint,V,V,C.c_uint]; g.DeleteObject.argtypes=[V]; g.DeleteDC.argtypes=[V]; u.ReleaseDC.argtypes=[V,V]
    w,h=u.GetSystemMetrics(0),u.GetSystemMetrics(1); e=u.GetDC(None); m=g.CreateCompatibleDC(e); b=g.CreateCompatibleBitmap(e,w,h); a=g.SelectObject(m,b); g.BitBlt(m,0,0,w,h,e,0,0,0xCC0020|0x40000000); g.SelectObject(m,a)
    t=struct.pack('<IiiHHIIiiII',40,w,-h,1,32,0,0,0,0,0,0); i=C.create_string_buffer(t+b'\0'*16); o=C.create_string_buffer(w*h*4); g.GetDIBits(m,b,0,h,o,i,0); g.DeleteObject(b); g.DeleteDC(m); u.ReleaseDC(None,e)
    r=bytearray(w*h*3); x=o.raw; r[0::3]=x[2::4]; r[1::3]=x[1::4]; r[2::3]=x[0::4]
    c=lambda k,d: struct.pack('>I',len(d))+k+d+struct.pack('>I',zlib.crc32(k+d))
    open(os.path.join(SORTIE,n+'.png'),'wb').write(b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',w,h,8,2,0,0,0))+c(b'IDAT',zlib.compress(b''.join(b'\0'+bytes(r[y*w*3:(y+1)*w*3]) for y in range(h)),6))+c(b'IEND',b'')); dire('photo',n)
def quitter_explorateur(s=20):
    """Comme « Quitter l'Explorateur » : rend le temps et le code de sortie."""
    f=trouver('Shell_TrayWnd')
    if not f: return None,'pas de barre'
    p=pid_de(f); h=k.OpenProcess(0x100400,False,p); u.PostMessageW(f,0x5B4,0,0); d=time.time(); r=k.WaitForSingleObject(h,s*1000); c=W.DWORD(); k.GetExitCodeProcess(h,C.byref(c)); k.CloseHandle(h)
    return (round(time.time()-d,2) if r==0 else None),c.value
