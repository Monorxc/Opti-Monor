"""La barre d'Opti Monor à la place de l'Explorateur : prise, usage, pannes, mémoire. Machines de GitHub seulement."""
from commun import *
import atexit, faulthandler, shutil, struct, zlib
# Argument 3 : l'étape, 4 : son délai. Passé ce délai, l'essai dit où il était et s'arrête ; le script du workflow remet alors l'Explorateur.
ETAPE=sys.argv[3].split('-')[0]; faulthandler.dump_traceback_later(int(sys.argv[4]),exit=True,file=sys.stderr)
RIEN=dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL)
def silence(c,t=20,**k):
    """Une commande, sans jamais lire sa sortie : un Explorateur lancé par elle garderait le tuyau ouvert."""
    try: return S.run(c,timeout=t,**RIEN,**k).returncode
    except S.TimeoutExpired: dire('TROP LONG',c); return None
g=C.WinDLL('gdi32')
for n in 'CreateCompatibleDC CreateCompatibleBitmap SelectObject'.split(): getattr(g,n).restype=C.c_void_p
u.GetDC.restype=C.c_void_p; u.GetDC.argtypes=[H]
def png(l,h,px):
    b=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    return b'\x89PNG\r\n\x1a\n'+b(b'IHDR',struct.pack('>IIBBBBB',l,h,8,2,0,0,0))+b(b'IDAT',zlib.compress(px,6))+b(b'IEND',b'')
def photo(n):
    l,h=u.GetSystemMetrics(78),u.GetSystemMetrics(79); d=u.GetDC(None); V=C.c_void_p; m=V(g.CreateCompatibleDC(V(d))); b=V(g.CreateCompatibleBitmap(V(d),l,h)); g.SelectObject(m,b)
    g.BitBlt(m,0,0,l,h,V(d),u.GetSystemMetrics(76),u.GetSystemMetrics(77),0x40CC0020)
    i=struct.pack('<IiiHHIIiiII',40,l,-h,1,32,0,0,0,0,0,0); o=C.create_string_buffer(l*h*4); g.GetDIBits(m,b,0,h,o,i,0); a=bytearray(o.raw); r=bytearray(l*h*3); r[0::3]=a[2::4]; r[1::3]=a[1::4]; r[2::3]=a[0::4]
    open(os.path.join(SORTIE,n+'.png'),'wb').write(png(l,h,b''.join(b'\0'+bytes(r[y*l*3:(y+1)*l*3]) for y in range(h)))); g.DeleteObject(b); g.DeleteDC(m); u.ReleaseDC(None,V(d)); dire('photo',n)
def explorateurs():
    """Qui les a lancés, et leurs fenêtres."""
    P=processus(); N={x['pid']:x['nom'] for x in P}
    dire('   explorateurs :',[(x['pid'],'de',N.get(x['pere'],'parti'),x['pere']) for x in P if x['nom'].lower()=='explorer.exe'],'| fenêtres',[(classe(f),texte(f)) for f in fenetres() if N.get(pid_de(f),'').lower()=='explorer.exe' and not classe(f).startswith('Dummy')])
def reglages_windows():
    """L'interface choisie dans Windows, et le réglage de sa barre."""
    r=[]
    for h,c,n in [(winreg.HKEY_LOCAL_MACHINE,r'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon','Shell'),(winreg.HKEY_CURRENT_USER,r'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon','Shell'),(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3','Settings')]:
        try:
            with winreg.OpenKey(h,c,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY) as k_: v=winreg.QueryValueEx(k_,n)[0]; r.append(v.hex() if isinstance(v,bytes) else v)
        except OSError: r.append(None)
    return r
BARRE=os.path.abspath(sys.argv[2]); D=os.path.abspath('donnees-barre'); os.makedirs(D,exist_ok=True)
u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]; u.GetWindowRgnBox.argtypes=[H,C.POINTER(W.RECT)]
u.SendMessageTimeoutW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM,W.UINT,W.UINT,C.c_void_p]
nt.NtSuspendProcess.argtypes=[C.c_void_p]; nt.NtResumeProcess.argtypes=[C.c_void_p]
BILAN=[]
def verifier(quoi,ok,detail=''):
    ok=ok is not None and ok is not False and ok!=[] and ok!=0 or isinstance(ok,float); BILAN.append((ok,quoi)); dire('OK    ' if ok else 'ECHEC ',quoi,detail); return ok
def ecrire_ini(**k):
    k={'Fenetres':1,**k} # sauf dans le lot « place », les fenêtres s'arrêtent à la barre
    t=''.join(f'{a}={b}\n' for a,b in k.items()); open(os.path.join(D,'barre.ini'),'w',encoding='utf-8').write(t)
def ini(k):
    for l in open(os.path.join(D,'barre.ini'),encoding='utf-8'):
        if l.startswith(k+'='): return l.strip().split('=',1)[1]
def journal(n=12):
    try: l=open(os.path.join(D,'barre.log'),encoding='utf-8').read().splitlines()
    except OSError: return
    print('   journal de la barre :'); [print('      ',x) for x in l[-n:]]
def notes():
    r=[]
    for f in os.listdir(D):
        if f.startswith('secours-'): r+=open(os.path.join(D,f),encoding='utf-8').read().split('\n')
    return [x for x in r if x]
def commande(*a,t=40):
    d=time.time()
    try: r=S.run([BARRE,*a,'--donnees',D],timeout=t,**RIEN).returncode
    except S.TimeoutExpired: r='trop long'
    return r,round(time.time()-d,2)
def lancer(): S.Popen([BARRE,'--donnees',D],creationflags=0x8,**RIEN)
def faux_dossiers(ou):
    """Un programme qui note comment on l'appelle, puis reste ouvert un moment."""
    c="class P{static void Main(string[] a){System.IO.File.AppendAllText(System.Reflection.Assembly.GetExecutingAssembly().Location+\".txt\",\"[\"+string.Join(\"|\",a)+\"]\");System.Threading.Thread.Sleep(20000);}}"
    f=ou+'.cs'; open(f,'w').write(c); r=os.path.join(os.environ['SystemRoot'],'Microsoft.NET')
    k=[os.path.join(r,a,'v4.0.30319','csc.exe') for a in('Framework64','FrameworkArm64','Framework')]; k=[x for x in k if os.path.exists(x)]
    return k and S.run([k[0],'/nologo','/target:winexe','/out:'+ou,f],stdout=S.PIPE,timeout=60).returncode==0 and os.path.exists(ou)
def appels(ou):
    try: return open(ou+'.txt').read()
    except OSError: return ''
def notre_bureau(): return bureau_a_nous() and pid_de(u.GetShellWindow())
def bureau_a_nous(): f=u.GetShellWindow(); return bool(f and u.GetPropW(f,'OptiMonor.Bureau'))
def barre_windows():
    f=None
    while True:
        f=u.FindWindowExW(None,f,'Shell_TrayWnd',None)
        if not f: return None
        if not u.GetPropW(f,'OptiMonor.Plateau'): return f
def explorateur_la():
    """L'Explorateur tient l'interface, et sa barre se voit vraiment."""
    f=u.GetShellWindow(); b=barre_windows()
    if not f or not b or u.GetPropW(f,'OptiMonor.Bureau') or nom_de(pid_de(f)).lower()!='explorer.exe': return False
    r=W.RECT(); return bool(u.IsWindowVisible(b)) and u.GetWindowRgnBox(b,C.byref(r))!=1
def travail(): r=W.RECT(); u.SystemParametersInfoW(0x30,0,C.byref(r),0); return r.left,r.top,r.right,r.bottom
def nos(): return [(x['pid'],x['privee']//1024,x['pere']) for x in processus() if x['nom']=='Barre.exe']
def principale():
    f=u.FindWindowExW(None,None,'OptiMonor.Barre','Barre Opti Monor'); return f,pid_de(f) if f else 0
def secours_pid():
    """Le seul des nôtres lancé par cmd.exe."""
    P=processus(); c={x['pid'] for x in P if x['nom'].lower()=='cmd.exe'}; return next((x['pid'] for x in P if x['nom']=='Barre.exe' and x['pere'] in c),0)
def tuer(pid):
    h=k.OpenProcess(1,False,pid); r=k.TerminateProcess(h,1) if h else 0; h and k.CloseHandle(h); return r
def resume(quoi=''):
    f=u.GetShellWindow(); dire('   ',quoi,'bureau',classe(f) if f else None,nom_de(pid_de(f)) if f else None,'| barre de Windows',bool(barre_windows()),'| travail',travail(),'| explorateurs',[(x['pid'],x['privee']//1024) for x in des('explorer.exe')],'| nos programmes',nos(),'| notes',notes())
def prise(s=40):
    t=attendre(bureau_a_nous,s); time.sleep(1); return t
def touche(*v):
    for x in v: u.keybd_event(x,0,1 if x in(0x5B,0x25,0x27,0x26,0x28) else 0,0); time.sleep(.03)
    for x in reversed(v): u.keybd_event(x,0,3 if x in(0x5B,0x25,0x27,0x26,0x28) else 2,0); time.sleep(.03)
    time.sleep(.3)
def fen(c=None,t=None,p=None): return [f for f in fenetres() if (not c or classe(f)==c) and (not t or t.lower() in texte(f).lower()) and (not p or nom_de(pid_de(f)).lower()==p.lower())]
def fermer(v): [u.PostMessageW(f,0x10,0,0) for f in v]
def masquee(f): m=C.c_int(); C.windll.dwmapi.DwmGetWindowAttribute(C.c_void_p(f),14,C.byref(m),4); return m.value
def parametres(): return [f for f in fen('ApplicationFrameWindow') if not masquee(f)]
def fond():
    """Un dégradé net, reconnaissable, et trois fichiers sur le bureau."""
    l,h=1024,768; px=b''.join(b'\0'+b''.join(bytes((40+x*180//l,70+y*140//h,200-x*90//l)) for x in range(l)) for y in range(h))
    b=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    f=os.path.abspath('fond.png'); open(f,'wb').write(b'\x89PNG\r\n\x1a\n'+b(b'IHDR',struct.pack('>IIBBBBB',l,h,8,2,0,0,0))+b(b'IDAT',zlib.compress(px))+b(b'IEND',b''))
    u.SystemParametersInfoW(20,0,C.c_wchar_p(f),3)
    b=os.path.join(os.environ['USERPROFILE'],'Desktop'); os.makedirs(b,exist_ok=True)
    for n in 'Essai un.txt','Essai deux.txt': open(os.path.join(b,n),'w').write('essai')
    os.makedirs(os.path.join(b,'Dossier essai'),exist_ok=True)
import commun
# WWAHost : l'écran « Compte Microsoft » d'une machine neuve, absent d'un PC normal.
def net(quoi): silence('taskkill /im WWAHost.exe /f'); time.sleep(3); r=releve(quoi,5,2); return r+(commun.TOUS,)
def une_prise(quoi):
    ecrire_ini(Remplacer=1); lancer(); t=prise(); verifier(f'{quoi} : la place est prise',t,f'{t} s')
    if not t:
        try: photo('place-pas-prise')
        except Exception as e: dire('   photo',repr(e))
        dire('   programmes',[(p.get('nom'),p.get('pid')) for p in processus() if any(x in str(p.get('nom')).lower() for x in('explorer','barre','shell','werfault','sihost','winlogon'))]); dire('   fenêtre du bureau',u.GetShellWindow(),classe(u.GetShellWindow()) if u.GetShellWindow() else None,'barre de Windows',barre_windows()); journal(80)
    return t
def remise():
    """Après une panne non rattrapée : plus aucun des nôtres, un Explorateur neuf. Sinon l'essai suivant serait faussé."""
    if explorateur_la() and not nos() and not fen('CabinetWClass') and u.SendMessageTimeoutW(barre_windows(),0,0,0,2,3000,None): return
    dire('REMISE par l\'essai'); silence('taskkill /im Barre.exe /f'); time.sleep(1); silence('taskkill /im explorer.exe /f'); time.sleep(2)
    if not attendre(explorateur_la,6): S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN); attendre(explorateur_la,20)
    time.sleep(3); fermer(fen('CabinetWClass')); time.sleep(1)
def propre():
    commande('--quitter'); attendre(explorateur_la,8); remise(); [os.remove(os.path.join(D,x)) for x in os.listdir(D) if x.startswith('secours-')]; time.sleep(2)
def une_panne(quoi,faire,s,tient=True):
    """La panne, puis le temps jusqu'au retour de l'Explorateur."""
    titre('Panne : '+quoi)
    # Sans la prise, la panne ne prouverait rien, et viserait le vrai Explorateur.
    if not bureau_a_nous(): verifier(f'{quoi} : pas essayé, la place n\'était pas prise',False); return None
    resume('avant'); d=time.strftime('%H:%M:%S'); faire(); dire('panne faite, demandée à',d); t=attendre(explorateur_la,s,.03)
    verifier(f'{quoi} : la barre et le bureau de Windows sont revenus',t is not None,f'{t} s'); resume(); journal(14); return t

