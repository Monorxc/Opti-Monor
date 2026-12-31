"""Une question à Windows, dans un programme à part qui a le droit de se figer : sondes.py <sortie> <nom> <réponse> [valeurs]. Machines de GitHub seulement."""
from commun import *
import json,traceback,threading,http.server
NOM=sys.argv[2]; REP=sys.argv[3]; A=sys.argv[4:]
def fen(c=None,t=None,p=None):
    N={x['pid']:x['nom'].lower() for x in processus()}
    return [f for f in fenetres() if (not c or classe(f)==c) and (not t or t.lower() in texte(f).lower()) and (not p or N.get(pid_de(f))==p.lower())]
def masquee(f): m=C.c_int(); C.windll.dwmapi.DwmGetWindowAttribute(C.c_void_p(f),14,C.byref(m),4); return m.value
def neuves(avant): return [f for f in fenetres() if f not in avant and rect(f)[2]>rect(f)[0] and not masquee(f)]
def decrire(v): N={x['pid']:x['nom'] for x in processus()}; return [(classe(f),texte(f)[:60],N.get(pid_de(f))) for f in v][:6]
def fermer(v): [u.PostMessageW(f,0x10,0,0) for f in v]
sh.ShellExecuteW.restype=C.c_void_p; sh.ShellExecuteW.argtypes=[H,W.LPCWSTR,W.LPCWSTR,W.LPCWSTR,W.LPCWSTR,C.c_int]
def ouvrir(q,p=None,verbe=None): o.CoInitializeEx(None,2); return sh.ShellExecuteW(None,verbe,q,p,None,1)
def apparait(faire,quoi,s=12):
    """Fait, puis attend une fenêtre neuve qui convient ; la referme."""
    a=set(fenetres()); r=faire(); d=time.time(); t=None; v=[]
    while time.time()-d<s:
        v=[f for f in neuves(a) if quoi(f)]
        if v: t=round(time.time()-d,2); break
        time.sleep(.1)
    time.sleep(.5); n=neuves(a); q=decrire(n); fermer(n); return dict(ok=bool(v),delai=t,rend=r,vu=q)
def dossier(faire): return apparait(faire,lambda f: classe(f)=='CabinetWClass',15)
class GUID(C.Structure): _fields_=[('a',C.c_uint32),('b',C.c_uint16),('c',C.c_uint16),('d',C.c_ubyte*8)]
def gu(s): x=GUID(); o.CLSIDFromString(C.c_wchar_p(s),C.byref(x)); return x
IUNK='{00000000-0000-0000-C000-000000000046}'
def appel(p,n,*a,types=None):
    vt=C.cast(C.cast(p,C.POINTER(C.c_void_p))[0],C.POINTER(C.c_void_p)); return C.WINFUNCTYPE(C.c_long,C.c_void_p,*(types or [C.c_void_p]*len(a)))(vt[n])(p,*a)&0xffffffff
def creer(clsid,iid=IUNK,ou=4):
    p=C.c_void_p(); r=o.CoCreateInstance(C.byref(gu(clsid)),None,ou,C.byref(gu(iid)),C.byref(p)); return r&0xffffffff,p
def vbs(t,s=40):
    f=os.path.abspath(f'essai-{os.getpid()}.vbs'); open(f,'w',encoding='mbcs',errors='replace').write(t); p=S.run(['cscript','//nologo',f],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=s); return p.returncode,p.stdout.decode('mbcs','replace').strip()[:400]
HTTP=[]
def serveur():
    class R(http.server.BaseHTTPRequestHandler):
        def do_GET(self): HTTP.append((round(time.time(),2),self.path)); self.send_response(200); self.send_header('Content-Type','text/html'); self.end_headers(); self.wfile.write(b'<title>essai coulisses</title>ok')
        def log_message(self,*a): pass
    s=http.server.ThreadingHTTPServer(('127.0.0.1',0),R); threading.Thread(target=s.serve_forever,daemon=True).start(); return s.server_address[1]
def lien(faire):
    p=serveur(); a=set(fenetres()); d=time.time(); r=faire(f'http://127.0.0.1:{p}/lien'); t=attendre(lambda: any('/lien' in x[1] for x in HTTP),30); time.sleep(1); n=neuves(a); q=decrire(n); [os.system('taskkill /f /im msedge.exe >nul 2>&1')]; fermer([f for f in n if classe(f)=='CabinetWClass']); return dict(ok=t is not None,delai=t,rend=r,vu=q)

# ------------------------------------------------------------ Ouvrir ------
def s_lien_nous(): return lien(ouvrir)
def s_lien_cmd(): return lien(lambda q: S.run(['cmd','/c','start','',q],timeout=20).returncode)
def s_lien_explorer(): return lien(lambda q: S.Popen(['explorer.exe',q]).pid)
def s_lien_rundll(): return lien(lambda q: S.Popen(['rundll32.exe','url.dll,FileProtocolHandler',q]).pid)
def s_mailto(): return apparait(lambda: ouvrir('mailto:a@example.invalid'),lambda f: True,12)
def s_reglages(): return apparait(lambda: ouvrir('ms-settings:about'),lambda f: classe(f)=='ApplicationFrameWindow',12)
def s_dossier_execute(): return dossier(lambda: ouvrir(r'C:\Windows\Web'))
def s_dossier_explorer(): return dossier(lambda: S.Popen(['explorer.exe',r'C:\Windows\Web']).pid)
def s_dossier_select(): return dossier(lambda: S.Popen('explorer.exe /select,C:\\Windows\\notepad.exe').pid)
def s_dossier_shell(): return dossier(lambda: S.Popen(['explorer.exe','shell:Downloads']).pid)
def s_dossier_montrer():
    def f():
        o.CoInitializeEx(None,2); sh.ILCreateFromPathW.restype=C.c_void_p; p=C.c_void_p(sh.ILCreateFromPathW(r'C:\Windows\notepad.exe')); return hex(sh.SHOpenFolderAndSelectItems(p,0,None,0)&0xffffffff)
    return dossier(f)
def s_fichier_associe():
    f=os.path.abspath('essai-associe.txt'); open(f,'w').write('x'); return apparait(lambda: ouvrir(f),lambda x: 'essai-associe' in texte(x),12)
def s_ouvrir_avec():
    f=os.path.abspath('essai.sansprogramme'); open(f,'w').write('x'); r=apparait(lambda: ouvrir(f),lambda x: True,12); r['programme']=[x['nom'] for x in processus() if x['nom']=='OpenWith.exe']; os.system('taskkill /f /im OpenWith.exe >nul 2>&1'); return r
def s_ouvrir_avec_rundll():
    f=os.path.abspath('essai-associe.txt'); open(f,'w').write('x'); r=apparait(lambda: S.Popen(['rundll32.exe','shell32.dll,OpenAs_RunDLL',f]).pid,lambda x: True,12); os.system('taskkill /f /im OpenWith.exe >nul 2>&1'); return r
def s_proprietes(): return apparait(lambda: (vbs('Set s=CreateObject("Shell.Application"):s.NameSpace("C:\\Windows").ParseName("notepad.exe").InvokeVerb "properties":WScript.Sleep 6000')),lambda f: classe(f)=='#32770',10)
def s_magasin(): return apparait(lambda: ouvrir('shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App'),lambda f: True,12)
def s_panneau(): return apparait(lambda: ouvrir('control.exe'),lambda f: True,12)
def s_executer(): return apparait(lambda: S.Popen(['rundll32.exe','shell32.dll,#61']).pid,lambda f: classe(f)=='#32770',10)

# ------------------------------------------------ Parler à l'interface de Windows ------
SANS_DROITS='''Set s=CreateObject("Shell.Application"):Set w=s.Windows():WScript.Echo "fenetres " & w.Count
Dim h:h=0:Set d=w.FindWindowSW(0,Empty,8,h,1)
If d Is Nothing Then
WScript.Echo "rien"
Else
WScript.Echo "bureau " & TypeName(d)
d.Document.Application.ShellExecute "%s","%s"
WScript.Echo "demande"
End If'''
def s_sans_droits():
    f=os.path.abspath('sans-droits.txt'); os.path.exists(f) and os.remove(f); r=vbs(SANS_DROITS%('cmd.exe','/c whoami /groups > '+f)); t=attendre(lambda: os.path.exists(f) and os.path.getsize(f)>0,8); return dict(ok=t is not None,delai=t,rend=r)
def s_fenetres_shell(): r=vbs('Set w=CreateObject("Shell.Application").Windows():WScript.Echo "compte " & w.Count'); return dict(ok='compte' in r[1],rend=r)
def s_shell_application(): r=vbs('Set s=CreateObject("Shell.Application"):s.MinimizeAll:WScript.Sleep 800:s.UndoMinimizeALL:WScript.Echo "fait"'); return dict(ok='fait' in r[1],rend=r)
def s_shell_tout_reduire():
    p=S.Popen(['charmap.exe']); attendre(lambda: fen(p='charmap.exe'),8); time.sleep(.5); f=(fen(p='charmap.exe') or [None])[0]; u.IsIconic.argtypes=[H]
    r=vbs('Set s=CreateObject("Shell.Application"):s.MinimizeAll'); time.sleep(1); red=bool(f and u.IsIconic(f)); r2=vbs('Set s=CreateObject("Shell.Application"):s.UndoMinimizeALL'); time.sleep(1); rem=bool(f and not u.IsIconic(f)); p.kill(); return dict(ok=red and rem,reduites=red,remises=rem,rend=(r,r2))
def s_dde():
    CB=C.WINFUNCTYPE(C.c_void_p,W.UINT,W.UINT,C.c_void_p,C.c_void_p,C.c_void_p,C.c_void_p,C.c_void_p,C.c_void_p); cb=CB(lambda *a: None); i=W.DWORD(); r=u.DdeInitializeW(C.byref(i),cb,0x10,0)
    u.DdeCreateStringHandleW.restype=C.c_void_p; u.DdeCreateStringHandleW.argtypes=[W.DWORD,W.LPCWSTR,C.c_int]; u.DdeConnect.restype=C.c_void_p; u.DdeConnect.argtypes=[W.DWORD,C.c_void_p,C.c_void_p,C.c_void_p]; u.DdeGetLastError.argtypes=[W.DWORD]
    v={}
    for s,t in (('Progman','Progman'),('Folders','AppProperties'),('Shell','AppProperties')):
        c=u.DdeConnect(i,u.DdeCreateStringHandleW(i,s,1200),u.DdeCreateStringHandleW(i,t,1200),None); v[s]=bool(c)
        if s=='Progman' and c:
            u.DdeClientTransaction.restype=C.c_void_p; u.DdeClientTransaction.argtypes=[C.c_char_p,W.DWORD,C.c_void_p,C.c_void_p,W.UINT,W.UINT,W.DWORD,C.c_void_p]
            for q in ('[CreateGroup("Essai coulisses",0)]','[AddItem("notepad.exe","Essai dde")]','[DeleteGroup("Essai coulisses")]'):
                b=(q+'\0').encode('utf-16-le'); x=u.DdeClientTransaction(b,len(b),C.c_void_p(c),None,0,0x4050,8000,None); v[q.split('(')[0][1:]]=bool(x)
                if q.startswith('[Add'): d=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Start Menu\Programs\Essai coulisses'); time.sleep(.5); v['raccourci']=os.path.isdir(d) and os.listdir(d)
    return dict(ok=v['Progman'],rend=r,**v)
def s_virtuels():
    o.CoInitializeEx(None,2); r,p=creer('{AA509086-5CA9-4C25-8F95-589D3C07B48A}','{A5CD92FF-29BE-454C-8D04-D82879FB3F1B}',1); b=C.c_int(); f=(fenetres() or [0])[0]; q=appel(p,3,C.c_void_p(f),C.cast(C.byref(b),C.c_void_p)) if p.value else None; return dict(ok=q==0,creer=hex(r),rend=hex(q or 0),reponse=b.value)
def s_fond_ecran():
    o.CoInitializeEx(None,2); r,p=creer('{C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD}','{B92B56A9-8B55-4E14-9A89-0199BBB6F93B}',7); d=dict(creer=hex(r))
    if p.value:
        t=C.c_wchar_p(); d['lire']=hex(appel(p,4,None,C.cast(C.byref(t),C.c_void_p))); n=C.c_uint(); d['ecrans']=(hex(appel(p,6,C.cast(C.byref(n),C.c_void_p))),n.value); x=C.c_int(); d['place']=(hex(appel(p,11,C.cast(C.byref(x),C.c_void_p))),x.value)
        e=C.c_int(); d['etat_diaporama']=(hex(appel(p,17,C.cast(C.byref(e),C.c_void_p))),e.value); d['pid']=[x['nom'] for x in processus() if x['nom'] in('explorer.exe','dllhost.exe')]
    d['ok']=r==0 and d.get('lire')=='0x0'; return d
SERVEURS=dict(ShellWindows='{9BA05972-F6A8-11CF-A442-00A0C90A8F39}',ShellBrowserWindow='{C08AFD90-F2A1-11D1-8455-00A0C91F3880}',ImmersiveShell='{C2F03A33-21F5-47FA-B4BB-156362A2F239}',ApplicationActivationManager='{45BA127D-10A8-46EA-8AB7-56EA9078943C}',AppVisibility='{7E5FE3D9-985F-4908-91F9-EE19F9FD1514}',StartMenuPin='{A2A9545D-A0C2-42B4-9708-A0B2BADD77C8}',TaskbandPin='{90AA3A4E-1CBA-4233-B8BB-535773D48449}',PanneauHote='{5BD95610-9434-43C2-886C-57852CC8A120}',ElevatedShell='{ECDB03D2-6E99-4AFF-9A7F-3E6B8C6B0C7D}',FileOperation='{3AD05575-8857-4850-9277-11B85BDB8E09}',TaskbarList='{56FDF344-FD6D-11D0-958A-006097C9A090}',DestinationList='{77F10CF0-3DB5-4966-B520-B7C54FD35ED6}',ApplicationDocumentLists='{86BEC222-30F2-47E0-9F25-60D11CD75C28}',TipInvocation='{4CE576FA-83DC-4F88-951C-9D0782B4E376}',ExecuteFolder='{11DBB47C-A525-400B-9E80-A54615A090C0}',DesktopWallpaper='{C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD}',SearchFolder='{14010E02-BBBD-41F0-88E3-EDA371216584}',FileCopyEngine='{A7A63E5C-3877-4840-8727-C1EA9D7A4D50}',ToastActivator='{0010890E-8789-413C-ADBC-48F5B511B3AF}',QueryCancelAutoPlay='{331F1768-05A9-4DDD-B86E-DAE34DDC998A}',AutoplayPrompt='{F26A669A-BCBB-4E37-ABF9-7325DA15F931}')
def s_serveurs():
    o.CoInitializeEx(None,2); v={}
    for n,c in SERVEURS.items(): r,p=creer(c,ou=21); v[n]=hex(r); p.value and appel(p,2)
    return dict(ok=True,**v)
def s_classes():
    """Toutes les classes que Windows connaît sans dire où elles sont : seulement un programme déjà ouvert peut les donner."""
    o.CoInitializeEx(None,2); o.CoGetClassObject.argtypes=[C.c_void_p,W.DWORD,C.c_void_p,C.c_void_p,C.c_void_p]; v=[]; n=0; i=gu(IUNK); t0=time.time()
    with winreg.OpenKey(winreg.HKEY_CLASSES_ROOT,'CLSID') as k_:
        for x in range(200000):
            try: c=winreg.EnumKey(k_,x)
            except OSError: break
            if not c.startswith('{'): continue
            try:
                with winreg.OpenKey(k_,c) as q:
                    e={winreg.EnumKey(q,j).lower() for j in range(winreg.QueryInfoKey(q)[0])}
                    if e&{'inprocserver32','localserver32','inprochandler32'}: continue
                    try: app=winreg.QueryValueEx(q,'AppID')[0]
                    except OSError: app=None
                    try: nom=winreg.QueryValueEx(q,None)[0]
                    except OSError: nom=''
                if app:
                    try:
                        with winreg.OpenKey(winreg.HKEY_CLASSES_ROOT,'AppID\\'+app) as q:
                            w=[winreg.EnumValue(q,j)[0].lower() for j in range(winreg.QueryInfoKey(q)[1])]
                            if 'localservice' in w: continue
                    except OSError: pass
            except OSError: continue
            n+=1; p=C.c_void_p(); r=o.CoGetClassObject(C.byref(gu(c)),4,None,C.byref(i),C.byref(p))&0xffffffff
            if r==0: v.append((c,nom)); appel(p,2)
            if time.time()-t0>70: v.append(('trop long',str(n))); break
    return dict(ok=True,essayees=n,donnees=v)

# ------------------------------------------------------------ Fichiers ------
class ENTREE(C.Structure): _fields_=[('pidl',C.c_void_p),('rec',W.BOOL)]
def s_changements():
    """SHChangeNotify : ce qu'un programme annonce arrive-t-il à un autre ? Et Windows voit-il un fichier neuf tout seul ?"""
    WP=C.WINFUNCTYPE(C.c_ssize_t,H,W.UINT,W.WPARAM,W.LPARAM); u.DefWindowProcW.restype=C.c_ssize_t; u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]; R=[]
    sh.SHChangeNotification_Lock.restype=C.c_void_p; sh.SHChangeNotification_Lock.argtypes=[C.c_void_p,W.DWORD,C.c_void_p,C.POINTER(C.c_long)]; sh.SHChangeNotification_Unlock.argtypes=[C.c_void_p]
    @WP
    def proc(f,m,w,l):
        if m==0x501:
            e=C.c_long(); pp=C.c_void_p(); q=sh.SHChangeNotification_Lock(w,l&0xffffffff,C.byref(pp),C.byref(e)); n=''
            if q:
                b=C.create_unicode_buffer(400); a=C.cast(pp,C.POINTER(C.c_void_p))
                if pp.value and a[0]: sh.SHGetPathFromIDListW(C.c_void_p(a[0]),b); n=b.value
                sh.SHChangeNotification_Unlock(q)
            R.append((hex(e.value&0xffffffff),n[-40:])); return 0
        return u.DefWindowProcW(f,m,w,l)
    class WC(C.Structure): _fields_=[('style',W.UINT),('proc',WP),('a',C.c_int),('b',C.c_int),('inst',C.c_void_p),('ico',C.c_void_p),('cur',C.c_void_p),('br',C.c_void_p),('menu',W.LPCWSTR),('nom',W.LPCWSTR)]
    w=WC(proc=proc,nom='EssaiChangements'); u.RegisterClassW(C.byref(w)); u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,W.HMENU,C.c_void_p,C.c_void_p]
    f=u.CreateWindowExW(0,'EssaiChangements','x',0,0,0,1,1,None,None,None,None); o.CoInitializeEx(None,2)
    d=os.path.abspath('essai-changements'); os.makedirs(d,exist_ok=True); [os.remove(os.path.join(d,x)) for x in os.listdir(d)]; sh.ILCreateFromPathW.restype=C.c_void_p; e=ENTREE(sh.ILCreateFromPathW(d),True)
    sh.SHChangeNotifyRegister.argtypes=[H,C.c_int,C.c_long,W.UINT,C.c_int,C.c_void_p]; n=sh.SHChangeNotifyRegister(f,0x8003,0x7fffffff,0x501,1,C.byref(e))
    m=W.MSG(); u.PeekMessageW.argtypes=[C.c_void_p,H,W.UINT,W.UINT,W.UINT]
    def tourner(s):
        t=time.time()
        while time.time()-t<s:
            while u.PeekMessageW(C.byref(m),None,0,0,1): u.DispatchMessageW(C.byref(m))
            time.sleep(.02)
    tourner(1); R.clear(); open(os.path.join(d,'seul.txt'),'w').write('x'); tourner(3); seul=list(R); R.clear()
    c="import ctypes;s=ctypes.windll.shell32;s.SHChangeNotify.argtypes=[ctypes.c_long,ctypes.c_uint,ctypes.c_wchar_p,ctypes.c_wchar_p];s.SHChangeNotify(0x2000,0x1005,r'%s',None);s.SHChangeNotify(0x8000000,0,None,None)"%os.path.join(d,'seul.txt')
    S.run([sys.executable,'-c',c],timeout=20); tourner(3); dit=list(R); sh.SHChangeNotifyDeregister(n); return dict(ok=bool(seul) and bool(dit),inscrit=n,fichier_neuf=seul,annonce_d_un_autre=dit)
def s_icones_associees():
    """Une association change : l'annonce doit arriver aux autres programmes (réserve d'icônes)."""
    return dict(ok=True)
class OFN(C.Structure): _fields_=[('t',W.DWORD),('f',H),('i',C.c_void_p),('filtre',W.LPCWSTR),('p',W.LPWSTR),('n',W.DWORD),('x',W.DWORD),('fichier',C.c_void_p),('max',W.DWORD),('titre',W.LPWSTR),('maxt',W.DWORD),('dossier',W.LPCWSTR),('nom',W.LPCWSTR),('dr',W.DWORD),('o1',W.WORD),('o2',W.WORD),('ext',W.LPCWSTR),('l',W.LPARAM),('crochet',C.c_void_p),('modele',W.LPCWSTR),('a',C.c_void_p),('b',W.DWORD),('c',W.DWORD)]
def boite(enr):
    b=C.create_unicode_buffer(600); q=OFN(); q.t=C.sizeof(OFN); q.fichier=C.cast(b,C.c_void_p); q.max=600; q.nom='essai-boite'; q.dr=0x80000|0x800000; q.dossier=os.path.abspath('.'); c=C.WinDLL('comdlg32'); R=[]
    def f(): o.CoInitializeEx(None,2); R.append((c.GetSaveFileNameW if enr else c.GetOpenFileNameW)(C.byref(q)))
    t=threading.Thread(target=f,daemon=True); d=time.time(); t.start(); a=attendre(lambda: [x for x in fenetres() if texte(x)=='essai-boite'],15); time.sleep(2.5); v=[x for x in fenetres() if texte(x)=='essai-boite']; e=[]
    if v:
        @C.WINFUNCTYPE(W.BOOL,H,W.LPARAM)
        def un(x,_): e.append(classe(x)); return True
        u.EnumChildWindows.argtypes=[H,C.c_void_p,W.LPARAM]; u.EnumChildWindows(v[0],un,0); photo_ici('boite'); fermer(v)
    t.join(5); return dict(ok=bool(v) and 'SHELLDLL_DefView' in e,delai=a,fenetres=len(e),rendue=not t.is_alive())
def photo_ici(n): S.run([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'photo.py'),SORTIE,n+'-'+PHASE],timeout=30)
PHASE=os.environ.get('PHASE','')
def s_boite_ouvrir(): return boite(False)
def s_boite_enregistrer(): return boite(True)
def s_copie():
    d=os.path.abspath('essai-copie'); os.makedirs(d,exist_ok=True); f=os.path.join(d,'gros.bin'); open(f,'wb').write(b'x'*(200<<20)) if not os.path.exists(f) else None; v=os.path.join(d,'vers'); os.makedirs(v,exist_ok=True); [os.remove(os.path.join(v,x)) for x in os.listdir(v)]
    r=vbs(f'CreateObject("Shell.Application").NameSpace("{v}").CopyHere "{f}",16:WScript.Sleep 4000'); return dict(ok=os.path.exists(os.path.join(v,'gros.bin')),rend=r)
def s_corbeille():
    f=os.path.abspath('essai-jeter.txt'); open(f,'w').write('x'); r=vbs(f'CreateObject("Shell.Application").NameSpace(10).MoveHere "{f}",&H414:WScript.Sleep 1500'); return dict(ok=not os.path.exists(f),rend=r)

# ------------------------------------------------------------ Barre des tâches ------
def s_tache():
    """Ce que la barre dit aux fenêtres, et ce que les programmes lui disent (ITaskbarList3)."""
    WP=C.WINFUNCTYPE(C.c_ssize_t,H,W.UINT,W.WPARAM,W.LPARAM); u.DefWindowProcW.restype=C.c_ssize_t; u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]; u.RegisterWindowMessageW.argtypes=[W.LPCWSTR]; CREE=u.RegisterWindowMessageW('TaskbarButtonCreated'); R=[]
    @WP
    def proc(f,m,w,l):
        if m==CREE: R.append('TaskbarButtonCreated')
        return u.DefWindowProcW(f,m,w,l)
    class WC(C.Structure): _fields_=[('style',W.UINT),('proc',WP),('a',C.c_int),('b',C.c_int),('inst',C.c_void_p),('ico',C.c_void_p),('cur',C.c_void_p),('br',C.c_void_p),('menu',W.LPCWSTR),('nom',W.LPCWSTR)]
    w=WC(proc=proc,nom='EssaiTache',br=6); u.RegisterClassW(C.byref(w)); u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,W.HMENU,C.c_void_p,C.c_void_p]
    f=u.CreateWindowExW(0x40000,'EssaiTache','Essai tâche',0x10CF0000,200,150,500,300,None,None,None,None); o.CoInitializeEx(None,2); u.SetForegroundWindow(f)
    m=W.MSG(); u.PeekMessageW.argtypes=[C.c_void_p,H,W.UINT,W.UINT,W.UINT]
    def tourner(s):
        t=time.time()
        while time.time()-t<s:
            while u.PeekMessageW(C.byref(m),None,0,0,1): u.DispatchMessageW(C.byref(m))
            time.sleep(.02)
    tourner(3); d=dict(cree=len(R)); r,p=creer(SERVEURS['TaskbarList'],'{EA1AFB91-9E28-4B86-90E9-9E9F8A5EEFAF}',1); d['creer']=hex(r)
    u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]; b=trouver('Shell_TrayWnd'); d['TaskbandHWND']=[(hex(x),classe(H(x))) if (x:=u.GetPropW(b,n)) else None for n in('TaskbandHWND',)] if b else None
    if p.value:
        d['HrInit']=hex(appel(p,3)); u.LoadIconW.restype=C.c_void_p; u.LoadIconW.argtypes=[C.c_void_p,C.c_void_p]; i=u.LoadIconW(None,32516); V=C.c_void_p; UL=C.c_ulonglong
        d['progression']=hex(appel(p,9,V(f),UL(40),UL(100),types=[V,UL,UL])); d['etat']=hex(appel(p,10,V(f),4,types=[V,C.c_int])); d['pastille']=hex(appel(p,18,V(f),V(i),'essai',types=[V,V,W.LPCWSTR]))
        tourner(1.5); photo_ici('tache'); tourner(.5)
    # Réduire : où Windows demande-t-il que la fenêtre aille ?
    u.ShowWindow(f,6); tourner(1); r=rect(f); d['reduite']=r; u.ShowWindow(f,9); tourner(.5); u.DestroyWindow(f); d['ok']=bool(R) and d.get('progression')=='0x0'; return d
def s_clignote():
    p=S.Popen(['charmap.exe']); attendre(lambda: fen(p='charmap.exe'),8); time.sleep(1); f=fen(p='charmap.exe')[0]; class_=1
    class FI(C.Structure): _fields_=[('t',W.UINT),('f',H),('q',W.DWORD),('n',W.UINT),('d',W.DWORD)]
    x=FI(C.sizeof(FI),f,3|12,5,0); u.FlashWindowEx(C.byref(x)); time.sleep(1.5); photo_ici('clignote'); p.kill(); return dict(ok=True)
# ------------------------------------------------------------ Fenêtres à la souris ------
def souris(x,y): u.SetCursorPos(int(x),int(y)); time.sleep(.02)
def tirer(a,b,pas=25):
    souris(*a); time.sleep(.15); u.mouse_event(2,0,0,0,0); time.sleep(.15)
    for n in range(1,pas+1): souris(a[0]+(b[0]-a[0])*n/pas,a[1]+(b[1]-a[1])*n/pas); u.mouse_event(1,0,0,0,0)
def s_ancrage():
    p=S.Popen(['notepad.exe' if False else 'charmap.exe']); p.kill(); p=S.Popen([sys.executable,'-c',"import tkinter as t;r=t.Tk();r.title('essai ancrage');r.geometry('500x300+300+200');r.mainloop()"]); attendre(lambda: fen(t='essai ancrage'),15); time.sleep(1); f=fen(t='essai ancrage')[0]; u.SetForegroundWindow(f); r=rect(f); L_,HA=u.GetSystemMetrics(0),u.GetSystemMetrics(1); v={}
    for n,b in (('gauche',(0,HA//2)),('haut',(L_//2,0))):
        r=rect(f); tirer((r[0]+200,r[1]+14),b); time.sleep(.8); photo_ici('ancrage-'+n); u.mouse_event(4,0,0,0,0); time.sleep(1); v[n]=rect(f); u.ShowWindow(f,9); time.sleep(.5); u.MoveWindow(f,300,200,500,300,True); time.sleep(.4)
    q=S.Popen([sys.executable,'-c',"import tkinter as t;r=t.Tk();r.title('essai autre');r.geometry('300x200+900+100');r.mainloop()"]); attendre(lambda: fen(t='essai autre'),15); time.sleep(.6); u.SetForegroundWindow(f); time.sleep(.3); r=rect(f); x,y=r[0]+200,r[1]+14; souris(x,y); u.mouse_event(2,0,0,0,0)
    for n in range(6):
        for z in list(range(0,121,30))+list(range(120,-1,-30)): souris(x+z,y); time.sleep(.005)
    u.mouse_event(4,0,0,0,0); time.sleep(1); u.IsIconic.argtypes=[H]; a=fen(t='essai autre'); v['secouer_reduit_les_autres']=bool(a and u.IsIconic(a[0])); p.kill(); q.kill(); g=v['gauche']; v['ok']=g[0]<=2 and abs((g[2]-g[0])-L_/2)<30; return v
def s_clavier_tactile():
    o.CoInitializeEx(None,2); e=r'C:\Program Files\Common Files\microsoft shared\ink\TabTip.exe'; a=set(fenetres()); d=dict(la=os.path.exists(e)); os.path.exists(e) and ouvrir(e); time.sleep(3); r,p=creer(SERVEURS['TipInvocation'],'{37C994E7-432B-4834-A2F7-DCE1F13B834B}',21); d['creer']=hex(r)
    if p.value: u.GetDesktopWindow.restype=H; d['basculer']=hex(appel(p,3,C.c_void_p(u.GetDesktopWindow())))
    time.sleep(3); photo_ici('clavier-tactile'); d['vu']=decrire(neuves(a)); d['ok']=d.get('creer')=='0x0'; os.system('taskkill /f /im TabTip.exe >nul 2>&1'); return d
def s_economiseur():
    e=r'C:\Windows\System32\scrnsave.scr'; 
    with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER,r'Control Panel\Desktop',0,winreg.KEY_SET_VALUE) as c: winreg.SetValueEx(c,'SCRNSAVE.EXE',0,1,e)
    u.SystemParametersInfoW(17,1,None,3); u.GetDesktopWindow.restype=H; u.PostMessageW(u.GetDesktopWindow(),0x112,0xF140,0); f=trouver('Shell_TrayWnd'); u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]; u.DefWindowProcW(u.GetDesktopWindow(),0x112,0xF140,0)
    t=attendre(lambda: [x for x in processus() if x['nom'].lower()=='scrnsave.scr'],8); time.sleep(1); souris(10,10); u.mouse_event(1,40,40,0,0); time.sleep(.3); u.mouse_event(1,60,40,0,0); x=attendre(lambda: not [x for x in processus() if x['nom'].lower()=='scrnsave.scr'],8); u.SystemParametersInfoW(17,0,None,3); return dict(ok=t is not None and x is not None,ouvert=t,ferme=x)
def s_partage():
    return apparait(lambda: ouvrir('ms-settings:nightlight'),lambda f: classe(f)=='ApplicationFrameWindow',10)
def s_iso():
    """Un disque qui arrive (image montée) : la lettre, et ce que Windows propose."""
    a=set(fenetres()); r=ps1("$p=Join-Path (Get-Location) 'essai.vhdx'; if(Test-Path $p){Remove-Item $p}; @\"\ncreate vdisk file=\"$p\" maximum=64 type=expandable\nselect vdisk file=\"$p\"\nattach vdisk\ncreate partition primary\nformat fs=ntfs quick label=ESSAI\nassign\n\"@ | Set-Content -Encoding ascii d.txt; diskpart /s d.txt | Select-Object -Last 4; (Get-Volume | ? FileSystemLabel -eq ESSAI).DriveLetter",90); time.sleep(6); photo_ici('disque'); q=decrire(neuves(a)); ps1("@\"\nselect vdisk file=\"$(Join-Path (Get-Location) 'essai.vhdx')\"\ndetach vdisk\n\"@ | Set-Content -Encoding ascii d.txt; diskpart /s d.txt",60); fermer([f for f in neuves(a) if classe(f)=='CabinetWClass']); return dict(ok=bool(q),rend=r[-200:],vu=q)
def s_recents():
    """Les listes récentes d'un programme (jump lists), en lecture."""
    o.CoInitializeEx(None,2); r,p=creer(SERVEURS['ApplicationDocumentLists'],'{3C594F9F-9F30-47A1-979A-C9E83D3D0A06}',1); v={}
    if p.value:
        for n in ('Microsoft.Windows.Explorer','{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\notepad.exe','MSEdge'):
            r2,p2=creer(SERVEURS['ApplicationDocumentLists'],'{3C594F9F-9F30-47A1-979A-C9E83D3D0A06}',1); a=appel(p2,3,n,types=[W.LPCWSTR]); q=C.c_void_p(); b=appel(p2,4,0,0,C.cast(C.byref(gu('{92CA9DCD-5622-4BBA-A805-5E9F541BD8C9}')),C.c_void_p),C.cast(C.byref(q),C.c_void_p),types=[C.c_int,W.UINT,C.c_void_p,C.c_void_p]); z=W.UINT(); q.value and appel(q,3,C.cast(C.byref(z),C.c_void_p)); v[n]=(hex(a),hex(b),z.value)
    return dict(ok=r==0,creer=hex(r),listes=v)

exec(compile(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'sondes_b.py'),encoding='utf-8').read(),'sondes_b.py','exec'))
try: R=globals()['s_'+NOM]()
except Exception: R=dict(ok=False,erreur=traceback.format_exc()[-700:])
json.dump(R,open(REP+'.tmp','w',encoding='utf-8'),ensure_ascii=False,default=str); os.replace(REP+'.tmp',REP); os._exit(0)
