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
    ecrire_ini(Remplacer=1); lancer(); t=prise(); verifier(f'{quoi} : la place est prise',t,f'{t} s'); return t
# Celui qui remet les icônes attend l'Explorateur, puis s'en va.
def remet(p): return '--icones' in ps1(f"(Get-CimInstance Win32_Process -Filter 'ProcessId={p}').CommandLine")
def remise():
    """Après une panne non rattrapée : plus aucun des nôtres, un Explorateur neuf. Sinon l'essai suivant serait faussé."""
    if explorateur_la() and not nos() and not fen('CabinetWClass') and u.SendMessageTimeoutW(barre_windows(),0,0,0,2,3000,None): return
    dire('REMISE par l\'essai',explorateur_la(),[(x,remet(x[0])) for x in nos()],len(fen('CabinetWClass'))); silence('taskkill /im Barre.exe /f'); time.sleep(1); silence('taskkill /im explorer.exe /f'); time.sleep(2)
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

remise(); verifier('machine propre',explorateur_la()); fond(); time.sleep(2)
ps1("Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force",20)
avant_registre=reglages_windows(); depart_travail=travail(); photo(ETAPE+'-0-avant'); resume('départ'); explorateurs()
if ETAPE=='relance':
    def suivre(quoi,s):
        d=time.time(); vus=set(); t=attendre(lambda: u.GetShellWindow() and barre_windows(),20); dire(quoi,': revenu en',t)
        while time.time()-d<s:
            e=(tuple(sorted(x['pid'] for x in des('explorer.exe'))),tuple(sorted(classe(f)+'/'+texte(f) for f in fenetres() if nom_de(pid_de(f)).lower()=='explorer.exe')),pid_de(u.GetShellWindow()) if u.GetShellWindow() else 0)
            if e not in vus: vus.add(e); dire('   ',round(time.time()-d,1),e)
            time.sleep(.5)
        photo('relance-'+quoi); explorateurs()
    X=os.path.join(os.environ['SystemRoot'],'explorer.exe')
    neuf=lambda: dict(l.split('=',1) for l in ps1("foreach($p in 'Machine','User'){[Environment]::GetEnvironmentVariables($p).GetEnumerator()|%{\"$($_.Key)=$($_.Value)\"}}").splitlines() if '=' in l)
    for quoi,f in [('simple',lambda: S.Popen([X],**RIEN)),('barre',None)]:
        titre('Relance : '+quoi)
        if f is None: ecrire_ini(Remplacer=1); lancer(); verifier('prise',prise(60)); commande('--quitter'); dire('rendu',explorateur_la())
        else: dire('départ',quitter_explorateur()); time.sleep(3); f()
        suivre(quoi,12); [u.PostMessageW(w,0x10,0,0) for w in fen('CabinetWClass')]; time.sleep(2)
if ETAPE=='usage':
    ecrire_ini(Remplacer=0,Dossiers='Opti Monor'); lancer(); time.sleep(6); verifier('ouverte à côté',commande('--etat')[0]==1)
    d=time.time(); r=commande('--remplacer','oui'); verifier('--remplacer oui',r[0]==0,r)
    t=prise(); ok=verifier("l'Explorateur a laissé la place",t,f'{time.time()-d:.1f} s en tout'); time.sleep(5); resume('pris'); journal(); photo('1-pris'); montrer_fenetres('après la prise')
    if ok:
        f,p=principale(); verifier('--etat dit 2',commande('--etat')[0]==2); verifier('la place de la barre est réservée',travail()[3]<768-40,travail())
        titre('Touches')
        u.GetTaskmanWindow.restype=H; dire('fenêtre de la touche Windows :',u.GetTaskmanWindow(),'la barre :',f); touche(0x11,0x1B); time.sleep(1); dire('après Ctrl + Échap :',[texte(x) for x in fen('OptiMonor.Barre')]); touche(0x1B); time.sleep(1); u.PostMessageW(f,0x112,0xF130,0); time.sleep(1); dire('après le message posté :',[texte(x) for x in fen('OptiMonor.Barre')],texte(u.GetForegroundWindow())); touche(0x1B); touche(0x1B); time.sleep(1)
        touche(0x5B); r=attendre(lambda: fen('OptiMonor.Barre','recherche'),4); verifier('Windows seule ouvre notre menu',r); time.sleep(1); photo('2-menu'); verifier('... et il a le clavier','recherche' in texte(u.GetForegroundWindow()),texte(u.GetForegroundWindow())); touche(0x1B); touche(0x1B); time.sleep(1)
        S.Popen(['notepad.exe'],**RIEN); S.Popen(['charmap.exe'],**RIEN); time.sleep(6)
        touche(0x5B,0x44); time.sleep(1.5); note=[f for f in fenetres() if nom_de(pid_de(f)).lower()=='notepad.exe' and classe(f)=='Notepad']; verifier('Windows + D réduit tout',all(u.IsIconic(f) for f in note) and note); photo('3-bureau'); touche(0x5B,0x44); time.sleep(1); verifier('Windows + D remet tout',note and not any(u.IsIconic(f) for f in note))
        dev=u.GetForegroundWindow(); u.keybd_event(0x12,0,0,0); u.keybd_event(9,0,0,0); u.keybd_event(9,0,2,0); time.sleep(.8); photo('4-alt-tab'); u.keybd_event(0x12,0,2,0); time.sleep(.6); verifier('Alt + Tab change de fenêtre',u.GetForegroundWindow()!=dev,(texte(dev),texte(u.GetForegroundWindow())))
        if note:
            u.SwitchToThisWindow(H(note[0]),True); time.sleep(.7); dire('devant :',texte(u.GetForegroundWindow())); a=rect(note[0]); touche(0x11,0x12,0x5B,0x25); time.sleep(1); b=rect(note[0]); verifier('Ctrl + Alt + Windows + flèche gauche range la fenêtre',a!=b,(a,b)); photo('5-fleche'); T=travail(); moitie=lambda x: abs(x[0]-T[0])<=12 and abs(x[2]-(T[0]+T[2])//2)<=12 and abs(x[3]-T[3])<=12; verifier('... sur toute la moitié gauche',moitie(b),(b,T)); touche(0x11,0x12,0x5B,0x27); time.sleep(1); verifier('Ctrl + Alt + Windows + flèche droite la remet où elle était',rect(note[0])==a,(rect(note[0]),a)); touche(0x11,0x12,0x5B,0x26); time.sleep(1); z=u.IsZoomed(note[0]); verifier('Ctrl + Alt + Windows + flèche haut l\'agrandit, jusqu\'à la barre',z and abs(rect(note[0])[3]-T[3])<=12,(z,rect(note[0]),T)); touche(0x11,0x12,0x5B,0x28); time.sleep(1); verifier('Ctrl + Alt + Windows + flèche bas la remet',not u.IsZoomed(note[0]) and rect(note[0])==a,rect(note[0]))
        touche(0x5B,0x52); time.sleep(2); r=[f for f in fen('#32770') if nom_de(pid_de(f)).lower()=='rundll32.exe']; verifier('Windows + R ouvre Exécuter',r); fermer(r)
        touche(0x5B,0x41); time.sleep(3); photo('7-reglages-rapides'); touche(0x1B); time.sleep(1)
        titre('Icônes près de l\'heure, notifications')
        ps1("Add-Type -AssemblyName System.Windows.Forms,System.Drawing;$n=New-Object Windows.Forms.NotifyIcon;$n.Icon=[Drawing.SystemIcons]::Warning;$n.Text='Essai icone';$n.Visible=$true;$n.ShowBalloonTip(8000,'Essai','Bulle',[Windows.Forms.ToolTipIcon]::Info);$f=[DateTime]::Now.AddSeconds(5);while([DateTime]::Now -lt $f){[Windows.Forms.Application]::DoEvents();Start-Sleep -m 50};Add-Type -AssemblyName System.Drawing;$b=[Windows.Forms.SystemInformation]::VirtualScreen;$i=New-Object Drawing.Bitmap $b.Width,$b.Height;$g=[Drawing.Graphics]::FromImage($i);$g.CopyFromScreen(0,0,0,0,$i.Size);$i.Save('"+os.path.abspath(os.path.join(SORTIE,'8-icone.png'))+"');$n.Dispose()")
        titre('Un dossier')
        fermer(note+fen('#32770')); ps1("Get-Process charmap,notepad -ErrorAction SilentlyContinue | Stop-Process -Force"); time.sleep(2)
        a=net('avant le dossier'); touche(0x5B,0x45); r=attendre(lambda: fen('CabinetWClass'),12); verifier('Windows + E ouvre un dossier',r); time.sleep(5); photo('9-dossier'); verifier("l'Explorateur n'a pas repris l'interface",bureau_a_nous() and not barre_windows()); b=net('dossier ouvert'); fermer(fen('CabinetWClass'))
        t=attendre(lambda: not des('explorer.exe'),150,1); verifier("son programme s'arrête après la fermeture",t is not None,f'{t} s'); c=net('dossier refermé'); dire(f'DOSSIER : ouvert {b[0]-a[0]:+.0f} Mo validés {b[1]-a[1]:+.0f} physiques, refermé {c[0]-a[0]:+.0f} et {c[1]-a[1]:+.0f}'); resume()
        # Le programme de dossier resté ouvert : le même resservira-t-il, ou s'en ajoute-t-il un à chaque dossier ?
        if des('explorer.exe'):
            q=[x['pid'] for x in des('explorer.exe')]; dire('RESTE :',q,ps1("Get-CimInstance Win32_Process -Filter \"Name='explorer.exe'\" | ForEach-Object { $_.CommandLine }")); dire('ses fenêtres :',[(classe(f),texte(f)) for f in fenetres() if pid_de(f) in q][:12])
            for _ in range(3): touche(0x5B,0x45); attendre(lambda: fen('CabinetWClass'),12); time.sleep(2); fermer(fen('CabinetWClass')); time.sleep(3)
            z=des('explorer.exe'); verifier("trois dossiers de plus : aucun programme de plus",len(z)<=len(q),[(x['pid'],x['privee']//1024) for x in z]); r=attendre(lambda: not des('explorer.exe'),1,1)
        # Un programme quelconque à la place de Dossiers, posé à côté de la barre : `Dossiers=Opti Monor` le trouve tout seul.
        titre('Dossiers à la place de l\'Explorateur'); faux=os.path.join(os.path.dirname(BARRE),'Dossiers.exe'); dire('faux Dossiers',faux_dossiers(faux)); n=len(des('explorer.exe'))
        touche(0x5B,0x45); r=attendre(lambda: des('Dossiers.exe'),12); time.sleep(2); verifier('Windows + E ouvre Dossiers',r); verifier("... sans ouvrir l'Explorateur",not fen('CabinetWClass') and len(des('explorer.exe'))<=n); photo('9-dossiers'); dire('appelé avec',appels(faux)); silence('taskkill /im Dossiers.exe /f'); time.sleep(1); os.remove(faux)
        touche(0x5B,0x45); r=attendre(lambda: fen('CabinetWClass'),12); verifier('Dossiers enlevé : Windows + E ouvre celui de Windows',r); fermer(fen('CabinetWClass')); time.sleep(3)
        titre('La Corbeille'); q=des('explorer.exe'); ps1("Start-Process 'shell:RecycleBinFolder'"); r=attendre(lambda: fen('CabinetWClass'),15); verifier("la Corbeille s'ouvre",r); time.sleep(6); photo('9-corbeille'); verifier("... sans que l'Explorateur reprenne l'interface",bureau_a_nous() and not barre_windows()); verifier('... et la barre garde sa place',travail()[3]<768-40,travail()); dire('CORBEILLE ouverte :',[(x['pid'],x['privee']//1024) for x in des('explorer.exe')])
        fermer(fen('CabinetWClass')); t=attendre(lambda: len(des('explorer.exe'))<=len(q) and not des('explorer.exe'),150,1); dire('CORBEILLE refermée : son programme',f's\'arrête après {t:.0f} s' if t is not None else 'reste ouvert',[(x['pid'],x['privee']//1024) for x in des('explorer.exe')]); verifier("... la barre tient toujours la place",bureau_a_nous() and not barre_windows()); resume()
        d=S.run([BARRE,'--etat','--donnees',D],stdout=S.PIPE,timeout=20); print(d.stdout.decode('utf-8','replace')); verifier('--etat montre la mémoire',d.returncode==2 and b'Mo' in d.stdout or b'MB' in d.stdout)
        titre('Les Paramètres : l\'Explorateur revient un moment')
        touche(0x5B,0x49); t=attendre(parametres,25); verifier('Windows + I ouvre les Paramètres',t,f'{t} s'); time.sleep(3); photo('10-parametres'); resume(); b=barre_windows(); z=W.RECT(); verifier('sa barre est restée cachée',b and u.GetWindowRgnBox(b,C.byref(z))==1)
        fermer(parametres()); time.sleep(2); ps1("Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force"); t=attendre(bureau_a_nous,80,.5); verifier('puis il repart',t,f'{t} s'); time.sleep(3); resume(); journal(8); photo('11-reparti')
        titre('Capture, à la fin : son avertissement couvre tout')
        prise(60); touche(0x5B,0x10,0x53); time.sleep(6); photo('6-capture'); dire('capture :',[(classe(f),texte(f),nom_de(pid_de(f))) for f in fenetres()][:8]); touche(0x1B); ps1('Get-Process SnippingTool,PickerHost,ScreenClippingHost -ErrorAction SilentlyContinue | Stop-Process -Force')
if ETAPE=='commandes':
    def icones():
        f=os.path.join(D,'icones.tsv')
        if not os.path.exists(f): dire('pas de relevé'); journal(); return {}
        l=open(f,encoding='utf-8').read().split('\necrans\t')[0].splitlines()[2:]; l=l[:next((i for i,x in enumerate(l) if x.startswith('vue')),len(l))]; return {x.split('\t',2)[2].upper():tuple(x.split('\t')[:2]) for x in l if x.count('\t')>1}
    une_prise('avant --rendre'); time.sleep(5); avant=icones(); photo('11-bureau')
    r=commande('--rendre'); verifier('--rendre',r[0]==0 and explorateur_la(),r); verifier('le choix est retenu',ini('Remplacer')=='0'); apres=icones(); verifier('les mêmes icônes que chez l\'Explorateur',avant and set(avant)==set(apres),(len(avant),len(apres),sorted(set(avant)^set(apres))[:6])); verifier('... à la même place, à quatre points près',avant and all(n in apres and all(abs(int(x)-int(y))<=4 for x,y in zip(avant[n],apres[n])) for n in avant),[(n[-40:],avant[n],apres.get(n)) for n in avant if avant[n]!=apres.get(n)]); time.sleep(3); resume(); photo('12-rendu')
    r=commande('--remplacer','oui'); verifier('de nouveau pris',prise(),r); r=commande('--quitter'); verifier('--quitter',r[0]==0 and attendre(explorateur_la,5) is not None and not nos(),r); time.sleep(2); resume()
    une_prise('bureau tué'); b=notre_bureau(); b and tuer(b); time.sleep(.5); t=attendre(lambda: notre_bureau() not in (False,b),10) if b else None; verifier('le bureau tué se rouvre',t,f'{t} s'); time.sleep(3); photo('13-bureau-rouvert')
    une_panne('Ctrl + Alt + Maj + B',lambda: touche(0x11,0x12,0x10,0x42),12); verifier('la barre reste ouverte à côté',attendre(lambda: commande('--etat')[0]==1,5) is not None); commande('--quitter')
    # Les pannes. Entre deux, les notes sont effacées : deux arrêts en cinq minutes font renoncer la barre, c'est voulu.
    propre(); une_prise('avant l\'arrêt de force'); une_panne('barre arrêtée de force',lambda: tuer(principale()[1]),12); t=prise(60); verifier('elle se rouvre et reprend la place',t,f'{t} s')
    une_panne('second arrêt en cinq minutes',lambda: tuer(principale()[1]),12); time.sleep(6); verifier('elle renonce',ini('Remplacer')=='0' and explorateur_la()); propre()
    titre('Le relais de Dossiers, vérifié à l\'ouverture'); K=r'HKCU\Software\Classes\Directory\shell'; ailleurs=os.path.join(D,'essai-relais'); os.makedirs(ailleurs,exist_ok=True); faux=os.path.join(ailleurs,'Dossiers.exe'); dire('faux Dossiers',faux_dossiers(faux))
    lancer(); time.sleep(5); verifier('pas choisi : Dossiers n\'est pas appelé',appels(faux)=='',appels(faux)); commande('--quitter')
    silence(['reg','add',K,'/ve','/d','OptiMonorDossiers','/f']); silence(['reg','add',K+r'\OptiMonorDossiers','/v','Programme','/d',faux,'/f']); lancer(); attendre(lambda: appels(faux),10); time.sleep(2); verifier('choisi : appelé une fois, comme prévu',appels(faux)=='[--par-defaut|etat]',appels(faux)); verifier('... et la barre est là',commande('--etat')[0]==1); commande('--quitter')
    silence(['reg','delete',K+r'\OptiMonorDossiers','/f']); silence(['reg','delete',K,'/ve','/f']); silence('taskkill /im Dossiers.exe /f'); journal(6)
# La vraie souris, sur la vraie barre.
def souris(x,y,pas=1,d=.02):
    p=W.POINT(); u.GetCursorPos(C.byref(p))
    for n in range(1,pas+1): u.SetCursorPos(int(p.x+(x-p.x)*n/pas),int(p.y+(y-p.y)*n/pas)); u.mouse_event(1,0,0,0,0); time.sleep(d)
def bouton(f): u.mouse_event(f,0,0,0,0); time.sleep(.15)
def visible(t): return [f for f in fen('OptiMonor.Barre') if texte(f)=='Barre Opti Monor - '+t]
def cadre(m=0):
    class I(C.Structure): _fields_=[('n',W.DWORD),('e',W.RECT),('t',W.RECT),('f',W.DWORD)]
    v=[]; P=C.WINFUNCTYPE(C.c_int,C.c_void_p,C.c_void_p,C.POINTER(W.RECT),C.c_ssize_t)
    def un(h,d,r,x): i=I(); i.n=C.sizeof(I); u.GetMonitorInfoW(C.c_void_p(h),C.byref(i)); v.append((not i.f&1,i.e.left,i.e.top,i.e.right,i.e.bottom,i.t.bottom)); return 1
    u.EnumDisplayMonitors(None,None,P(un),0); return [x[1:] for x in sorted(v)][m]
def milieu_barre(e): return (e[4]+e[3])//2 if e[4]<e[3]-20 else e[3]-34
def ini_lignes(): return [l.strip() for l in open(os.path.join(D,'barre.ini'),encoding='utf-8') if l.startswith('Ilots') or l.startswith('Pareil')]
def cherche(l):
    import re; m=re.search(r'(-?)\+?[gmd]:Recherche',l); return bool(m and not m.group(1))
def modifier(e):
    """Clic droit sur la recherche, puis « Déplacer… » au clavier : le vrai chemin de la personne."""
    # Sous une fenêtre agrandie, elle se replie : la souris au bord de l'écran la rouvre d'abord.
    def haute():
        s_=visible('souris'); r_=W.RECT(); s_ and u.GetWindowRgnBox(C.c_void_p(s_[0]),C.byref(r_)); return r_.bottom-r_.top
    if haute()<30: souris((e[0]+e[2])//2,e[3]-1,12); t=attendre(lambda: haute()>=30,4,.05); time.sleep(.6); dire('   repliée, rouverte en',t,haute())
    souris(e[0]+34,milieu_barre(e),8); bouton(8); bouton(16); m=attendre(lambda: fen('#32768'),4); time.sleep(.5); photo('g-menu'); verifier('clic droit sur un élément : son menu',m)
    touche(0x28); touche(0x28); touche(0x0D); r=attendre(lambda: visible('détail'),4); time.sleep(.8); return verifier('« Déplacer » ouvre « Modifier la barre »',r)
def tirer(a,b,quoi,photo_en_route=None):
    souris(*a,6); time.sleep(.3); bouton(2); souris(*b,40); time.sleep(.6); r=visible('élément'); photo_en_route and photo(photo_en_route); bouton(4); time.sleep(1.2); verifier(f'{quoi} : le nom suit la souris, puis disparaît',r and not visible('élément'),(len(r),len(visible('élément'))))
def refermer(e):
    souris((e[0]+e[2])//2,e[1]+(e[3]-e[1])//3,6); d=u.GetForegroundWindow(); bouton(2); bouton(4); f=u.GetForegroundWindow(); dire('devant avant et après le clic :',classe(d),nom_de(pid_de(d)),'puis',classe(f),nom_de(pid_de(f))); verifier('un clic ailleurs referme « Modifier la barre »',attendre(lambda: not visible('détail'),4) is not None)
if ETAPE=='coupure':
    # Au plus près d'une coupure de courant, sans pouvoir redémarrer la machine : tout s'arrête d'un coup, rien n'est rendu, puis l'Explorateur s'ouvre seul, comme à l'ouverture de session.
    SEC=lambda: [os.path.join(D,x) for x in os.listdir(D) if x.startswith('secours-')]
    def couper():
        n=nos(); h=[k.OpenProcess(1,False,x[0]) for x in n]; e=[k.OpenProcess(1,False,x['pid']) for x in des('explorer.exe')]
        for x in h+e: k.TerminateProcess(x,1)
        time.sleep(1.5); dire('coupé :',len(h),'des nôtres,',len(e),'explorateurs ; restent',nos(),'| notes',notes()); return bool(h) and not nos()
    def session():
        if not des('explorer.exe'): S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN)
        t=attendre(explorateur_la,30); time.sleep(5); fermer(fen('CabinetWClass')); return t
    def normal(quoi):
        r=reglages_windows(); verifier(f'{quoi} : la barre et le bureau de Windows sont là, sans rien de nous',explorateur_la() and not nos()); verifier(f'{quoi} : toute la place est rendue',travail()==depart_travail,(travail(),depart_travail)); verifier(f'{quoi} : réglages de Windows inchangés',r==avant_registre,(r,avant_registre))
    une_prise('avant la coupure'); time.sleep(5); verifier("tout est arrêté d'un coup, sans rien rendre",couper() and notes(),notes()); t=session(); dire('session ouverte en',t); normal('après la coupure'); photo('1-apres')
    titre('Notre barre rouverte avec les notes de la coupure'); lancer(); t=prise(); verifier('elle reprend la place, comme choisi',t,f'{t} s'); time.sleep(3); photo('2-reprise'); r=commande('--quitter'); verifier('fermée : tout est rendu',r[0]==0 and attendre(explorateur_la,10) is not None and not notes(),(r,notes())); time.sleep(3); normal('après la fermeture')
    titre('Rouverte pour rester à côté'); une_prise('encore'); time.sleep(4); verifier('coupé encore',couper()); session(); ecrire_ini(Remplacer=0); lancer(); time.sleep(8); verifier('à côté : la barre de Windows reste',commande('--etat')[0]==1 and explorateur_la() and travail()==depart_travail,(travail(),notes())); verifier('plus aucune note de la coupure',not [x for x in notes() if not x.startswith(('arret','ancien','occupe'))],notes()); commande('--quitter')
    titre('Fichiers abîmés par la coupure : pleins de zéros')
    une_prise('avant les fichiers abîmés'); time.sleep(4); couper(); f=[os.path.join(D,'barre.ini')]+SEC(); [open(x,'r+b').write(b'\0'*max(os.path.getsize(x),64)) for x in f]; dire('abîmés :',[os.path.basename(x) for x in f]); session(); lancer(); time.sleep(8); verifier("elle s'ouvre quand même, à côté de celle de Windows",commande('--etat')[0]==1 and explorateur_la()); photo('3-abimes'); r=commande('--remplacer','oui'); verifier('et peut prendre la place',r[0]==0 and prise() is not None,r); commande('--quitter'); attendre(explorateur_la,10); time.sleep(3); normal('à la fin'); journal(30)
if ETAPE=='place':
    # Les trois façons de vivre avec les fenêtres agrandies : au départ, elles passent sous la barre.
    e=(0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1)); depart=travail(); ordre=lambda f,g_: next((x for x in fenetres_z() if x in(f,g_)),None)
    def fenetres_z():
        v=[]; f=u.GetTopWindow(None)
        while f: v.append(f); f=u.GetWindow(C.c_void_p(f),2)
        return v
    ecrire_ini(Remplacer=1,Fenetres=0); S.Popen(['notepad.exe'],**RIEN); time.sleep(4); w=fen('Notepad')[0]; u.SetWindowPos(H(w),None,60,60,500,300,0x14); u.ShowWindow(w,3); time.sleep(1); dire('avant : agrandie',rect(w),'travail',depart); avant=rect(w)
    lancer(); verifier('la place est prise',prise()); time.sleep(4); barre=principale()[0]; pleine=lambda: rect(w)[3]>=e[3] and rect(w)[1]<=0
    verifier('au départ, aucune place réservée',travail()==e,travail()); verifier("la fenêtre déjà agrandie descend jusqu'en bas",pleine(),rect(w)); photo('1-flotte')
    u.SwitchToThisWindow(H(w),True); time.sleep(1.5); verifier('devant, elle ne passe pas pour un jeu : la barre reste visible',u.IsWindowVisible(H(barre)) and ordre(barre,w)==barre,(classe(u.GetForegroundWindow()),bool(u.IsWindowVisible(H(barre))))); photo('2-devant')
    u.ShowWindow(w,9); time.sleep(.5); u.ShowWindow(w,3); time.sleep(1); verifier('agrandie de nouveau, pareil',pleine(),rect(w))
    B=cadre(); y=milieu_barre(B); libre=None
    for x in range(e[2]*30//100,e[2]*40//100,6):
        f=u.WindowFromPoint(W.POINT(x,y)); 
        if pid_de(u.GetAncestor(C.c_void_p(f),2))==pid_de(w): libre=x; break
    verifier("entre les îlots, le clic va à la fenêtre dessous",libre,libre)
    if libre: souris(libre,y,4); bouton(2); bouton(4); time.sleep(.5); verifier('... pour de bon',u.GetForegroundWindow()==w,classe(u.GetForegroundWindow()))
    def verre():
        s_=visible('détail - souris'); o=rect(s_[0]); r=W.RECT(); u.GetWindowRgnBox(C.c_void_p(s_[0]),C.byref(r)); return o[0]+r.left,o[1]+r.top,o[0]+r.right,o[1]+r.bottom
    clic=lambda x,y: (souris(x,y,4),time.sleep(.3),bouton(2),bouton(4),time.sleep(1.2))
    def carte(n,note): p=verre(); cx,cy={1:(356,235),2:(83,143),0:(220,235)}[n]; cy-=0 if p[3]-p[1]>545 else 40; dire('   carte',n,p,(p[0]+cx,p[3]-cy)); clic(p[0]+cx,p[3]-cy); time.sleep(2)
    if modifier(B):
        p=verre(); dire('panneau',p); clic(p[2]-100,p[3]-76); p=verre(); clic(p[2]-97,p[1]+31); photo('3-ecrans')
        carte(1,True); t=travail(); photo('4-arretee'); verifier('« Arrêtées à la barre » : la place est réservée tout de suite',ini('Fenetres')=='1' and t[3]<e[3]-30,(ini('Fenetres'),t)); verifier('... et la fenêtre déjà agrandie remonte',abs(rect(w)[3]-t[3])<=13,(rect(w),t))
        carte(2,False); photo('5-derriere'); verifier('« Devant la barre » : toute la place est rendue',ini('Fenetres')=='2' and travail()==e and pleine(),(ini('Fenetres'),travail(),rect(w))); verifier('... et la barre est derrière la fenêtre',ordre(barre,w)==w and u.IsWindowVisible(H(barre)))
        refermer(B); u.ShowWindow(w,6); time.sleep(1.5); photo('6-derriere-bureau'); f=u.WindowFromPoint(W.POINT(e[0]+34,y)); verifier('fenêtre réduite : la barre est là, devant le bureau',pid_de(f)==pid_de(barre) and classe(f)=='OptiMonor.Barre',(y,e,rect(barre),len(fenetres_z()),f,classe(f),nom_de(pid_de(f)) if f else None,[(classe(x),texte(x),rect(x)) for x in fenetres_z() if u.IsWindowVisible(H(x)) and rect(x)[0]<=34<rect(x)[2] and rect(x)[1]<=y<rect(x)[3]][:4])); u.ShowWindow(w,3); time.sleep(1.5); f=u.WindowFromPoint(W.POINT(e[0]+34,y)); verifier('fenêtre agrandie : elle passe devant',pid_de(f)==pid_de(w),classe(f))
        u.ShowWindow(w,6); time.sleep(1.5)
        if modifier(B):
            p=verre(); clic(p[2]-100,p[3]-76); p=verre(); clic(p[2]-97,p[1]+31); carte(0,False); refermer(B); u.ShowWindow(w,3); time.sleep(1.5); photo('7-retour-flotte'); verifier('« Sous la barre » : elle repasse devant',ini('Fenetres')=='0' and ordre(barre,w)==barre and pleine(),(ini('Fenetres'),rect(w)))
    journal(8); commande('--rendre'); attendre(explorateur_la,15); time.sleep(5); photo('8-rendu'); verifier('rendue : la place de la barre de Windows est revenue',travail()==depart,(travail(),depart)); verifier('... et la fenêtre agrandie se remet au-dessus',rect(w)==avant,(rect(w),avant))
    titre('En gardant le bureau de Windows'); commande('--quitter'); propre(); u.ShowWindow(w,3); ecrire_ini(Remplacer=1,Explorateur=1,Fenetres=0); lancer(); time.sleep(10); dire(commande('--etat'),travail(),rect(w)); verifier("Explorateur gardé : aucune place réservée, la fenêtre descend jusqu'en bas",travail()[3]>=e[3]-2 and rect(w)[3]>=e[3]-2,(travail(),rect(w))); photo('9-garde')
    commande('--rendre'); time.sleep(4); verifier('... et tout est rendu',travail()==depart and rect(w)==avant,(travail(),rect(w))); commande('--quitter')
# ------------------------------------------------ Les icônes du bureau, lues chez qui le tient, sans passer par notre code.
k.VirtualAllocEx.restype=C.c_void_p; k.VirtualAllocEx.argtypes=[C.c_void_p,C.c_void_p,C.c_size_t,W.DWORD,W.DWORD]; k.VirtualFreeEx.argtypes=[C.c_void_p,C.c_void_p,C.c_size_t,W.DWORD]
k.ReadProcessMemory.argtypes=k.WriteProcessMemory.argtypes=[C.c_void_p,C.c_void_p,C.c_void_p,C.c_size_t,C.c_void_p]
class LVI(C.Structure): _fields_=[('mask',W.UINT),('i',C.c_int),('s',C.c_int),('state',W.UINT),('sm',W.UINT),('t',C.c_void_p),('n',C.c_int),('im',C.c_int),('lp',C.c_ssize_t),('ind',C.c_int),('g',C.c_int),('c',W.UINT),('p1',C.c_void_p),('p2',C.c_void_p),('gi',C.c_int)]
def vue_icones():
    """La liste des icônes : celle de notre bureau s'il tient la place, sinon celle de l'Explorateur."""
    s=u.GetShellWindow(); haut=[s]+[f for f in fenetres(False) if classe(f)=='WorkerW'] if s else []
    for f in haut:
        d=u.FindWindowExW(f,None,'SHELLDLL_DefView',None); l=d and u.FindWindowExW(d,None,'SysListView32',None)
        if l: return l
def msg(f,m,w=0,l=0,t=3000): r=C.c_size_t(); return r.value if u.SendMessageTimeoutW(f,m,w,l,2,t,C.byref(r)) else None
def lire_icones():
    l=vue_icones()
    if not l: return {}
    h=k.OpenProcess(0x38,False,pid_de(l)); z=k.VirtualAllocEx(h,None,4096,0x3000,4); r={}; o_=W.POINT(); u.ClientToScreen(C.c_void_p(l),C.byref(o_))
    for i in range(msg(l,0x1004) or 0):
        v=LVI(mask=1,i=i,t=z+512,n=260); k.WriteProcessMemory(h,z,C.byref(v),C.sizeof(v),None); msg(l,0x1073,i,z); b=C.create_unicode_buffer(300); k.ReadProcessMemory(h,z+512,b,600,None)
        msg(l,0x1010,i,z+256); p=W.POINT(); k.ReadProcessMemory(h,z+256,C.byref(p),8,None); r[b.value]=(p.x+o_.x,p.y+o_.y)
    k.VirtualFreeEx(h,z,0,0x8000); k.CloseHandle(h); return r
def pas_icones(): x=msg(vue_icones(),0x1033) or 0; return x&0xffff,x>>16&0xffff
def poser_icone(nom,x,y):
    """Comme une main : l'icône portant ce nom va là (en pixels de l'écran)."""
    l=vue_icones(); h=k.OpenProcess(0x38,False,pid_de(l)); z=k.VirtualAllocEx(h,None,4096,0x3000,4); o_=W.POINT(); u.ClientToScreen(C.c_void_p(l),C.byref(o_))
    for i in range(msg(l,0x1004) or 0):
        v=LVI(mask=1,i=i,t=z+512,n=260); k.WriteProcessMemory(h,z,C.byref(v),C.sizeof(v),None); msg(l,0x1073,i,z); b=C.create_unicode_buffer(300); k.ReadProcessMemory(h,z+512,b,600,None)
        if b.value==nom: p=W.POINT(x-o_.x,y-o_.y); k.WriteProcessMemory(h,z+256,C.byref(p),8,None); msg(l,0x1031,i,z+256); break
    k.VirtualFreeEx(h,z,0,0x8000); k.CloseHandle(h)
def ecart(quoi,voulu,tolere=2):
    v=lire_icones(); d={n:(v[n][0]-p[0],v[n][1]-p[1]) for n,p in voulu.items() if n in v}; b={n:x for n,x in d.items() if max(map(abs,x))>tolere}; m=[n for n in voulu if n not in v]
    verifier(f'{quoi} : aucune icône n\'a bougé',not b and not m and v,f"{len(b)} sur {len(voulu)} ont bougé, au plus {max([max(map(abs,x)) for x in b.values()] or [0])} px, {len(m)} absentes, {len([n for n in v if n not in voulu])} en plus {list(b.items())[:4]}"); return v
def semer(ecrans_,combien=26):
    """Un désordre voulu, toujours le même : des cases de la grille tirées au sort, sur tous les écrans, jusqu'en bas."""
    import random; h=random.Random(7); b=os.path.join(os.environ['USERPROFILE'],'Desktop')
    for n in range(combien): open(os.path.join(b,f'Icone {n:02}.txt'),'w').write('x')
    time.sleep(5); px,py=pas_icones(); base=lire_icones(); dire('grille',(px,py),len(base),'icônes'); x0=min(p[0] for p in base.values()); y0=min(p[1] for p in base.values()); pe=ecrans_[0]
    libres=[(e[0]-0+(x0-pe[0])+c*px,e[1]+(y0-pe[1])+l*py) for e in ecrans_ for c in range((e[2]-e[0]-20)//px) for l in range((e[3]-e[1]-60)//py)]
    h.shuffle(libres); [poser_icone(n,*libres.pop()) for n in sorted(base)]; time.sleep(3); v=lire_icones(); dire('semées',sorted(v.values())[:6],'… en bas :',max(p[1] for p in v.values())); return v,libres
def annonce():
    """L'Explorateur annonce-t-il son bureau aux programmes ? Pas sur la machine arm, où il tourne avec tous les droits : on le relance avec les droits ordinaires, comme chez tout le monde."""
    def niveau(pid):
        a=C.windll.advapi32; h=k.OpenProcess(0x1000,False,pid); j=C.c_void_p(); a.OpenProcessToken(C.c_void_p(h),8,C.byref(j)); z=C.create_string_buffer(200); n_=W.DWORD(); a.GetTokenInformation(j,25,z,200,C.byref(n_)); s_=C.c_void_p.from_buffer(z).value
        return hex(int.from_bytes(C.string_at(s_+8+4*(C.string_at(s_+1,1)[0]-1),4),'little')) if s_ else None
    dire('niveaux : Explorateur',[(x['pid'],niveau(x['pid'])) for x in processus() if x['nom'].lower()=='explorer.exe'],'nous',niveau(os.getpid()))
    voir=lambda: S.run(['powershell','-NoProfile','-Command','$w=(New-Object -ComObject Shell.Application).Windows(); $h=0; $w.Count; $d=$w.FindWindowSW(0,$null,8,[ref]$h,1); "bureau $h $($d -ne $null)"'],capture_output=True,text=True,timeout=60).stdout.split()
    v=voir(); dire('ShellWindows vu par PowerShell',v)
    if v[-1:]==['True']: return True
    dire('tâche',silence('schtasks /create /tn EssaiExplorateur /tr explorer.exe /sc once /st 00:00 /rl limited /it /f'),silence('taskkill /im explorer.exe /f')); time.sleep(1.5)
    if any(x['nom'].lower()=='explorer.exe' for x in processus()): dire('Windows en a déjà relancé un'); silence('taskkill /im explorer.exe /f')
    silence('schtasks /run /tn EssaiExplorateur'); attendre(explorateur_la,25); time.sleep(8); v=voir(); dire('après :',v,[(x['pid'],niveau(x['pid'])) for x in processus() if x['nom'].lower()=='explorer.exe']); return v[-1:]==['True']
def aides(): return ps1("Get-CimInstance Win32_Process | Where-Object { $_.Name -in 'rundll32.exe','explorer.exe','dllhost.exe' -or $_.Name -eq 'Barre.exe' } | ForEach-Object { '['+$_.Name+' '+$_.ProcessId+' '+$_.CreationDate.ToString('HH:mm:ss')+' '+$_.ThreadCount+' '+(($_.CommandLine -replace '\\s+',' ')+(' '*110)).Substring(0,110).Trim()+']' }")
voir=lambda: S.run(['powershell','-NoProfile','-Command','$w=(New-Object -ComObject Shell.Application).Windows(); $h=0; $w.Count; $d=$w.FindWindowSW(0,$null,8,[ref]$h,1); "bureau $h $($d -ne $null)"'],capture_output=True,text=True,timeout=60).stdout.split()
PILES=[]
def piles(quoi):
    """Où en sont les fils de l'Explorateur : le débogueur de Microsoft, s'il est sur cette machine."""
    if quoi in PILES: return
    PILES.append(quoi); c=[x for x in (rf'C:\Program Files (x86)\Windows Kits\10\Debuggers\{a}\cdb.exe' for a in('x64','arm64')) if os.path.exists(x)]
    if not c: dire('pas de débogueur ici'); return
    n=os.path.join(os.path.abspath(sys.argv[1]),f'piles-{quoi}.txt')
    for x in des('explorer.exe'):
        with open(n,'a') as f_:
            p=S.Popen([c[0],'-pv','-p',str(x['pid']),'-y',r'srv*C:\symboles*https://msdl.microsoft.com/download/symbols','-c','~*k 40;q'],stdin=S.DEVNULL,stdout=f_,stderr=f_)
            try: p.wait(200)
            except S.TimeoutExpired: p.kill(); dire('débogueur trop long')
    dire('piles',quoi,os.path.getsize(n) if os.path.exists(n) else None)
if ETAPE=='iconesplus':
    annonce(); E=[(0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1))]; voulu,libres=semer(E); b=os.path.join(os.environ['USERPROFILE'],'Desktop')
    def defview(): return u.GetParent(vue_icones())
    u.GetParent.restype=C.c_void_p; style=lambda: u.GetWindowLongW(C.c_void_p(vue_icones()),-16); vues=lambda: bool(u.IsWindowVisible(C.c_void_p(vue_icones())))
    def tour(quoi,pendant=lambda: None):
        """La place prise, notre bureau, puis rendue."""
        titre(quoi); ecrire_ini(Remplacer=1,Fenetres=0); lancer(); t=prise(45); verifier(f'{quoi} : la place est prise',t,t); time.sleep(8); r=pendant(); time.sleep(3); commande('--quitter'); attendre(explorateur_la,15); time.sleep(8); return r
    # 1. Une icône arrive, une autre s'en va, pendant que notre bureau est là.
    def change(): open(os.path.join(b,'Neuve.txt'),'w').write('x'); os.remove(os.path.join(b,'Icone 11.txt')); time.sleep(6); x=lire_icones(); dire('chez nous',len(x),'Neuve' in x,'Icone 11' in x); photo('1-chez-nous'); return x
    chez_nous=tour('Une icône ajoutée, une retirée',change); reste={n:p for n,p in voulu.items() if n!='Icone 11'}; v=ecart('ajoutée et retirée, rendue',reste); verifier("la neuve est là, l'autre partie",'Neuve' in v and 'Icone 11' not in v and 'Neuve' in chez_nous and 'Icone 11' not in chez_nous,(v.get('Neuve'),chez_nous.get('Neuve')))
    verifier('la neuve ne couvre personne',min(max(abs(p[0]-v['Neuve'][0]),abs(p[1]-v['Neuve'][1])) for n,p in v.items() if n!='Neuve')>40,v.get('Neuve')); photo('1-neuve'); voulu=v
    # 2. Les icônes cachées.
    import shutil; bon=os.path.abspath('places.tsv'); shutil.copyfile(os.path.join(D,'icones.tsv'),bon); msg(defview(),0x111,0x7402); time.sleep(2); msg(defview(),0x111,0x7402); time.sleep(3); seul_=lire_icones(); dire('sans nous, cachées puis montrées : Windows en déplace',sum(seul_[n]!=voulu[n] for n in voulu)); msg(defview(),0x111,0x7402); time.sleep(2); dire('cachées',not vues()); r=tour('Icônes cachées',vues); verifier('cachées chez nous aussi',r is False,r); verifier('toujours cachées au retour',not vues()); msg(defview(),0x111,0x7402); time.sleep(3); verifier('montrées de nouveau',vues()); ecart('cachées puis montrées, comme Windows seul',seul_); [poser_icone(n,*p) for n,p in voulu.items()]; [poser_icone(n,*p) for n,p in voulu.items()]; time.sleep(3); ecart('remises à la main',voulu)
    # 3. Un fichier de places, avant puis pendant notre bureau.
    def melanger(): w=dict(voulu); noms=sorted(w); [poser_icone(n,*w[m]) for n,m in zip(noms,noms[1:]+noms[:1])]; time.sleep(3); x=lire_icones(); dire('mélangées',sum(x[n]!=w[n] for n in noms),'sur',len(noms))
    titre('Remettre les places d\'un fichier'); melanger(); r=commande('--icones',bon); time.sleep(2); verifier('--icones',r[0]==0,r); ecart('--icones, chez l\'Explorateur',voulu); verifier("celles d'avant sont gardées",os.path.exists(os.path.join(D,'icones-avant.tsv')))
    def pendant(): melanger(); time.sleep(3); r=commande('--icones',bon); time.sleep(6); verifier('--icones, chez nous : fini',r[0]==0,r); ecart('--icones, chez nous',voulu)
    tour('Le même, notre bureau ouvert',pendant); ecart('--icones, puis rendue',voulu)
    # 4. Rangées par Windows.
    for c_ in (0x7071,0x7041,0x7031,0x7051):
        if not style()&0x100: msg(defview(),0x111,c_); time.sleep(3); dire(hex(c_),hex(style()&0xffffffff))
    dire('rangement automatique',bool(style()&0x100)); ranges=lire_icones(); photo('4-rangees'); r=tour('Rangement automatique',lambda: (bool(style()&0x100),lire_icones())); verifier('toujours rangées par Windows',style()&0x100,hex(style()&0xffffffff)); ecart('rangement automatique, rendue',ranges)
    journal(20)
if ETAPE=='icones' or ETAPE=='ecransicones':
    appli=None
    if ETAPE=='ecransicones':
        class MI(C.Structure): _fields_=[('n',W.DWORD),('e',W.RECT),('t',W.RECT),('f',W.DWORD)]
        def moniteurs():
            v=[]; P=C.WINFUNCTYPE(C.c_int,C.c_void_p,C.c_void_p,C.POINTER(W.RECT),C.c_ssize_t)
            def un(m,d,r,x): i=MI(); i.n=C.sizeof(MI); u.GetMonitorInfoW(C.c_void_p(m),C.byref(i)); v.append((i.f&1,(i.e.left,i.e.top,i.e.right,i.e.bottom),(i.t.left,i.t.top,i.t.right,i.t.bottom))); return 1
            u.EnumDisplayMonitors(None,None,P(un),0); return [x[1:] for x in sorted(v,key=lambda x:(-x[0],x[1]))]
        appli=S.Popen([os.path.abspath('prog/ecrans.exe')],creationflags=0x08000000,**RIEN); attendre(lambda: len(moniteurs())>1,25); time.sleep(3)
        if len(moniteurs())<2: silence('DisplaySwitch.exe /extend'); time.sleep(6)
        dire('écrans',moniteurs())
        # Le deuxième passe à gauche, en négatif, comme chez la personne.
        class DM(C.Structure): _fields_=[('nom',C.c_wchar*32),('v1',W.WORD),('v2',W.WORD),('taille',W.WORD),('extra',W.WORD),('champs',W.DWORD),('x',C.c_long),('y',C.c_long),('or_',W.DWORD),('fix',W.DWORD),('r1',C.c_short*5),('form',C.c_wchar*32),('r2',W.WORD),('bpp',W.DWORD),('l',W.DWORD),('h',W.DWORD),('r3',W.DWORD*10)]
        class DD(C.Structure): _fields_=[('cb',W.DWORD),('nom',C.c_wchar*32),('texte',C.c_wchar*128),('etat',W.DWORD),('id',C.c_wchar*128),('cle',C.c_wchar*128)]
        n=0; x=0
        while True:
            d=DD(); d.cb=C.sizeof(d)
            if not u.EnumDisplayDevicesW(None,n,C.byref(d),0): break
            n+=1
            if d.etat&1 and not d.etat&4: m_=DM(); m_.taille=C.sizeof(m_); u.EnumDisplaySettingsW(d.nom,-1,C.byref(m_)); x-=m_.l; m_.x=x; m_.y=0; m_.champs=0x20; dire('à gauche',d.nom,x,u.ChangeDisplaySettingsExW(d.nom,C.byref(m_),None,0x10000001,None))
        u.ChangeDisplaySettingsExW(None,None,None,0,None); time.sleep(5); dire('écrans',moniteurs()); E=[x[0] for x in moniteurs()]
    else: E=[(0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1))]
    annonce()
    voulu,libres=semer(E); photo('icones-0-avant'); tours=10
    def quitter_vite(n):
        r=commande('--quitter'); verifier(f'tour {n+1}, --quitter : plus rien d\'ici ne tourne',r[0]==0 and not nos(),(r,nos())); time.sleep(4); ecart(f'tour {n+1}, fermée',voulu)
    def bouger(quoi):
        n=sorted(x for x in voulu if x.startswith('Icone'))[len(libres)%26]; la=libres.pop(); libres.insert(0,voulu[n]); poser_icone(n,*la); time.sleep(1.5); voulu[n]=lire_icones().get(n,la); dire('la personne déplace',n,quoi,voulu[n])
    for n in range(tours):
        titre(f'Tour {n+1}'); os.startfile(os.environ['SystemDrive']+'\\'); attendre(lambda: fen('CabinetWClass'),10); time.sleep(2); ecrire_ini(Remplacer=1,Fenetres=n%2 and 1 or 0); lancer(); time.sleep(9); dire('Explorateur resté',explorateur_la() or not bureau_a_nous(),'travail',travail())
        ecart(f'tour {n+1}, prise, l\'Explorateur resté',voulu); n<2 and photo(f'icones-{n+1}a')
        voulu=lire_icones() if len(lire_icones())>=len(voulu) and n==99 else voulu
        bouger('chez l\'Explorateur') if n%3==1 else None; time.sleep(2)
        fermer(fen('CabinetWClass')); t=attendre(bureau_a_nous,40); dire('place prise',t); time.sleep(8); ecart(f'tour {n+1}, notre bureau',voulu); n<2 and photo(f'icones-{n+1}b')
        if n%3==1: bouger('chez nous'); time.sleep(2)
        if n%3==2:
            touche(0x5B,0x49); attendre(parametres,25); time.sleep(6); ecart(f'tour {n+1}, Explorateur revenu pour les Paramètres',voulu); silence('taskkill /im SystemSettings.exe /f'); attendre(bureau_a_nous,60); time.sleep(8); ecart(f'tour {n+1}, reparti',voulu)
        n>0 and dire('avant le retour',aides()); r=commande('--rendre'); dire('revenu',attendre(explorateur_la,15)); time.sleep(6); ecart(f'tour {n+1}, rendue',voulu); n<2 and photo(f'icones-{n+1}c'); v_=voir(); dire('INSCRIT' if v_[-1:]==['True'] else 'MAL INSCRIT',v_,reglages_windows()[2][:26],aides()); piles('sain' if v_[-1:]==['True'] else 'malade'); n%2 and quitter_vite(n)
        if n==0: journal(10)
    ecrire_ini(Remplacer=1,Fenetres=0); lancer(); attendre(bureau_a_nous,40); time.sleep(8); ecart('avant de quitter, notre bureau',voulu); quitter_vite(98); time.sleep(8); ecart('fermée d\'un coup, douze secondes après',voulu); journal(20)
    if appli: appli.kill(); time.sleep(4)
if ETAPE=='vite':
    # La barre se ferme pendant que les icônes se remettent encore : rouverte aussitôt, ou pressée par --quitter, l'Explorateur rapide ou non.
    annonce(); voulu,libres=semer([(0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1))])
    une_prise('au départ'); time.sleep(8); ecart('au départ, notre bureau',voulu)
    for n,d_ in enumerate((0,.1,.3,.5,0,1.5,3,7,12)):
        titre(f'Rouverte {d_} s après sa fermeture'); f,p=principale(); u.PostMessageW(H(f),0x10,0,0); t=attendre(lambda: principale()[1]!=p,20,.05); time.sleep(d_); dire('fermée en',t,'encore là :',len(nos())); lancer(); r=attendre(bureau_a_nous,40); verifier(f'rouverte après {d_} s : elle prend la place',r is not None and principale()[1]!=p,f'{r} s'); time.sleep(14); ecart(f'rouverte après {d_} s',voulu); verifier('une seule barre',u.FindWindowExW(None,H(principale()[0]),'OptiMonor.Barre','Barre Opti Monor') in (None,0),nos())
    for n,d_ in enumerate((0,1,2.5,4,5.2,6)):
        titre(f"--quitter, l'Explorateur se fige {d_} s après la fin de la barre"); f,p=principale(); d0=time.time(); q=S.Popen([BARRE,'--quitter','--donnees',D],**RIEN); t=attendre(lambda: not principale()[0],20,.05); time.sleep(d_); x=pid_de(barre_windows() or 0); h=k.OpenProcess(0x1F0FFF,False,x); encore=len(nos()); nt.NtSuspendProcess(h); dire('barre partie en',t,'figé :',x,'encore là :',encore,'réponse déjà donnée :',q.poll())
        try: r=q.wait(25)
        except S.TimeoutExpired: r='trop long'
        t=round(time.time()-d0,2); verifier(f'--quitter, figé {d_} s après : réponse 0, plus rien de nous',r==0 and not nos(),(r,t,nos())); g_=os.path.join(D,'icones.tsv'); dire('relevé',[l for l in open(g_,encoding='utf-8').read().splitlines() if l.startswith('ecrans')]); time.sleep(5); nt.NtResumeProcess(h); attendre(explorateur_la,20); time.sleep(6); v=lire_icones(); dire('Explorateur dégelé :',sum(max(abs(v[i][0]-p[0]),abs(v[i][1]-p[1]))>2 for i,p in voulu.items() if i in v),'icônes déplacées en attendant')
        lancer(); r=attendre(bureau_a_nous,40); verifier('rouverte ensuite : elle prend la place',r is not None,f'{r} s'); time.sleep(12); ecart(f'ensuite, après un Explorateur figé {d_} s',voulu); reprise=ini('Remplacer')
        if reprise=='0': dire('elle a renoncé'); ecrire_ini(Remplacer=1,Fenetres=0)
    r=commande('--quitter'); verifier('--quitter, sans rien de spécial',r[0]==0 and not nos(),(r,nos())); time.sleep(12); ecart('à la fin, douze secondes après',voulu); journal(30)
if ETAPE=='touchewin':
    import threading
    class Oeil(threading.Thread):
        """Regarde sans arrêt si une barre de Windows se voit : là, pas découpée, sur un écran, pas masquée."""
        def __init__(s): super().__init__(daemon=True); s.fini=False; s.vu=0; s.fois=0; s.tours=0; s.plus=0; s.start()
        def run(s):
            avant=time.perf_counter(); la=False; debut=0
            while not s.fini:
                f=barre_windows(); r=rect(f) if f else (0,0,0,0); v=bool(f and u.IsWindowVisible(f) and u.GetWindowRgnBox(f,C.byref(W.RECT()))!=1 and r[1]<u.GetSystemMetrics(1)-3 and not masquee(f)); t=time.perf_counter()
                if v: s.vu+=t-avant
                if v and not la: s.fois+=1; debut=t
                if v: s.plus=max(s.plus,t-debut)
                la=v; avant=t; s.tours+=1; time.sleep(.002)
        def bilan(s): s.fini=True; s.join(); return dict(visible_ms=round(s.vu*1000),fois=s.fois,plus_long_ms=round(s.plus*1000),mesures=s.tours)
    def coup(v=(0x5B,)):
        for x in v: u.keybd_event(x,0,1 if x==0x5B else 0,0)
        for x in reversed(v): u.keybd_event(x,0,3 if x==0x5B else 2,0)
    def mesurer(quoi,faire,calme=4,limite=400):
        c0=cpu(principale()[1]); o_=Oeil(); d=time.time(); faire(); pendant=time.time()-d; time.sleep(calme); b=o_.bilan(); p=Oeil(); time.sleep(1); reste=p.bilan()
        verifier(f'{quoi} : la barre de Windows ne reste pas visible',reste['visible_ms']==0,f'après {calme} s de calme : {reste}'); verifier(f'{quoi} : elle ne se voit presque pas',b['visible_ms']<limite,f"{b} pendant {pendant:.1f} s, processeur {cpu(principale()[1])-c0:.2f} s"); return b
    def cpu(pid):
        h=k.OpenProcess(0x1000,False,pid); a=[C.c_ulonglong() for _ in range(4)]; k.GetProcessTimes(C.c_void_p(h),*[C.byref(x) for x in a]); h and k.CloseHandle(h); return (a[2].value+a[3].value)/1e7
    def rafale(n,s): return lambda: [(coup(),time.sleep(s/n)) for _ in range(n)]
    def remontrer(n,s_):
        # Ce que fait un Explorateur qui refait sa découpe à chaque appui : la barre entière revient, et elle bouge d'un pixel.
        def f():
            for i in range(n):
                coup(); b=barre_windows(); r=rect(b); u.SetWindowRgn(C.c_void_p(b),None,True); u.SetWindowPos(H(b),None,r[0],r[1]+(1 if i%2 else -1),0,0,0x15); time.sleep(s_/n)
        return f
    ESSAIS=[('avant',os.path.abspath('prog/avant.exe')),('après',BARRE)] if os.path.exists('prog/avant.exe') else [('après',BARRE)]
    vraie=verifier
    for quel,exe in ESSAIS:
        titre(f'Sa barre remontrée exprès à chaque appui, {quel}'); propre(); ecrire_ini(Remplacer=1,Explorateur=1,Fenetres=0); S.Popen([exe,'--donnees',D],creationflags=0x8,**RIEN); time.sleep(12)
        verifier=vraie if quel=='après' else (lambda q,ok,d='': dire('AVANT','bon' if ok else 'RATÉ',q,d))
        for n in range(10): mesurer(f'{quel} : trente remontrées en cinq secondes, {n+1}',remontrer(30,5),limite=5100 if quel=='avant' else 700)
        mesurer(f'{quel} : dix par seconde pendant vingt secondes',remontrer(200,20),limite=9000); journal(6); photo(f'remontree-{quel}'); S.run([exe,'--quitter','--donnees',D],timeout=60); time.sleep(4); verifier('la barre de Windows est revenue, visible et opaque',(lambda f: f and u.IsWindowVisible(f) and u.GetWindowRgnBox(f,C.byref(W.RECT()))!=1 and not u.GetWindowLongW(H(f),-20)&0x80000)(barre_windows()))
    verifier=vraie
    for mode in (0,1):
        titre('Explorateur gardé, fenêtres '+('sous la barre' if mode==0 else 'arrêtées à la barre')); propre(); ecrire_ini(Remplacer=1,Explorateur=1,Fenetres=mode); lancer(); time.sleep(9); resume(); photo(f'touche-{mode}-0'); mesurer('au repos',lambda: time.sleep(3),1,50)
        for n in range(3):
            mesurer(f'trente appuis en cinq secondes, {n+1}',rafale(30,5)); n==0 and photo(f'touche-{mode}-1'); coup((0x1B,))
        mesurer('rafale : douze en une demi-seconde, trois fois',lambda: [(rafale(12,.5)(),time.sleep(1)) for _ in range(3)]); coup((0x1B,)); photo(f'touche-{mode}-2'); mesurer('un seul appui',rafale(1,1)); coup((0x1B,)); time.sleep(1)
        mesurer('Windows + B',lambda: coup((0x5B,0x42))); coup((0x1B,)); mesurer('Windows + T',lambda: coup((0x5B,0x54))); coup((0x1B,)); mesurer('Windows + T, dix fois',lambda: [(coup((0x5B,0x54)),time.sleep(.15)) for _ in range(10)]); coup((0x1B,))
        S.Popen(['notepad.exe'],**RIEN); time.sleep(3); w=fen('Notepad'); S.Popen(['charmap.exe'],**RIEN); time.sleep(2)
        class FI(C.Structure): _fields_=[('cb',W.UINT),('f',C.c_void_p),('q',W.DWORD),('n',W.UINT),('t',W.DWORD)]
        def clignoter():
            i=FI(C.sizeof(FI),w[0],15,8,200); w and u.FlashWindowEx(C.byref(i)); time.sleep(6)
        mesurer('un programme demande l\'attention',clignoter)
        toast="[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]>$null;$x=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent(1);$x.GetElementsByTagName('text')[0].AppendChild($x.CreateTextNode('Essai'))>$null;[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($x))"
        mesurer('une notification',lambda: dire('notification',ps1(toast))); photo(f'touche-{mode}-3')
        def plein():
            f=w[0]; st=u.GetWindowLongW(H(f),-16); u.SetWindowLongW(H(f),-16,C.c_long(st&~0xCF0000)); u.SetWindowPos(H(f),None,0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1),0x20); u.SwitchToThisWindow(H(f),True); time.sleep(3); u.SetWindowLongW(H(f),-16,C.c_long(st)); u.SetWindowPos(H(f),None,80,80,500,300,0x20); time.sleep(1)
        w and mesurer('sortie d\'un jeu en plein écran',plein); silence('taskkill /im notepad.exe /f'); silence('taskkill /im charmap.exe /f'); journal(10); touche(0x5B,0x52); t=attendre(lambda: [f for f in fen('#32770') if 'run' in texte(f).lower() or 'cuter' in texte(f).lower()],12); verifier('Windows + R marche toujours',t is not None,(t,texte(u.GetForegroundWindow()))); photo('win-r'); coup((0x1B,))
    commande('--quitter')
if ETAPE=='uac':
    # Une seule demande d'autorisation : combien de fenêtres et de consent.exe, et combien de fois le programme démarre. Le son lui-même ne s'entend pas ici.
    import threading
    P_=r'SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
    def lire_(n):
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,P_) as c_:
            try: return winreg.QueryValueEx(c_,n)[0]
            except OSError: return None
    def poser_(n,v):
        with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE,P_,0,winreg.KEY_SET_VALUE) as c_: winreg.SetValueEx(c_,n,0,winreg.REG_DWORD,v)
    dire('réglages de la machine',{n:lire_(n) for n in ('EnableLUA','ConsentPromptBehaviorAdmin','PromptOnSecureDesktop','FilterAdministratorToken')},'essai élevé',sh.IsUserAnAdmin())
    X=os.path.abspath('uac'); os.makedirs(X,exist_ok=True); silence(['icacls',X,'/grant','*S-1-5-32-545:(OI)(CI)M','*S-1-5-4:(OI)(CI)M','/T']); prog=os.path.join(X,'Essai-droits.exe')
    open(X+r'\a.cs','w').write('class P{static void Main(){System.IO.File.AppendAllText(System.Reflection.Assembly.GetExecutingAssembly().Location+".txt","x");}}')
    open(X+r'\a.manifest','w').write('<?xml version="1.0" encoding="UTF-8" standalone="yes"?><assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="requireAdministrator" uiAccess="false"/></requestedPrivileges></security></trustInfo></assembly>')
    csc=[x for x in (os.path.join(os.environ['SystemRoot'],'Microsoft.NET',a,'v4.0.30319','csc.exe') for a in('Framework64','FrameworkArm64','Framework')) if os.path.exists(x)][0]
    dire('programme',S.run([csc,'/nologo','/target:winexe','/win32manifest:'+X+r'\a.manifest','/out:'+prog,X+r'\a.cs'],stdout=S.PIPE).stdout[:300])
    menu=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Start Menu\Programs\Essaidroits.lnk'); ps1(f"$l=(New-Object -ComObject WScript.Shell).CreateShortcut('{menu}');$l.TargetPath='{prog}';$l.Save()")
    # Un relais sans droits, lancé par une tâche ordinaire : le même départ que chez une personne.
    open(X+r'\relais.py','w',encoding='utf-8').write("""import sys,subprocess,struct,ctypes,os
q,exe,cible,note=sys.argv[1:5]; f=open(note,'w'); f.write('eleve %s\\n'%ctypes.windll.shell32.IsUserAnAdmin()); f.flush()
if q=='aide':
    p=subprocess.Popen([exe,'--aide'],stdin=subprocess.PIPE,stdout=subprocess.PIPE); p.stdin.write(('ouvrir\\t'+cible+'\\n').encode()); p.stdin.flush(); n=struct.unpack('<I',p.stdout.read(4))[0]; f.write('reponse %s'%p.stdout.read(n).hex())
elif q=='direct':
    try: os.startfile(cible); f.write('reponse ok')
    except OSError as e: f.write('reponse %s'%e.winerror)
elif q=='barre': subprocess.Popen([exe,'--donnees',cible],creationflags=8)
f.close()""")
    def relais(q,cible=prog):
        n=os.path.join(X,'note.txt'); os.path.exists(n) and os.remove(n)
        c=S.list2cmdline([sys.executable.replace('python.exe','pythonw.exe'),X+r'\relais.py',q,BARRE,cible,n])
        if q=='barre': S.Popen(c,**RIEN)
        else: sans_droits(c)
        return n
    def sans_droits(ligne):
        """Un jeton d'administrateur filtré et d'intégrité moyenne, comme celui d'une personne dont le contrôle de compte est allumé."""
        A=C.WinDLL('advapi32',use_last_error=True); V=C.c_void_p; k.GetCurrentProcess.restype=V; a_=V(); b_=V()
        A.OpenProcessToken.argtypes=[V,W.DWORD,C.POINTER(V)]; A.CreateRestrictedToken.argtypes=[V,W.DWORD,W.DWORD,V,W.DWORD,V,W.DWORD,V,C.POINTER(V)]; A.SetTokenInformation.argtypes=[V,C.c_int,V,W.DWORD]; A.ConvertStringSidToSidW.argtypes=[W.LPCWSTR,C.POINTER(V)]; A.GetLengthSid.argtypes=[V]
        A.CreateProcessAsUserW.argtypes=[V,W.LPCWSTR,W.LPWSTR,V,V,W.BOOL,W.DWORD,V,W.LPCWSTR,V,V]
        A.OpenProcessToken(k.GetCurrentProcess(),0xF01FF,C.byref(a_)); ok=A.CreateRestrictedToken(a_,4,0,None,0,None,0,None,C.byref(b_)); e=C.get_last_error(); s=V(); A.ConvertStringSidToSidW('S-1-16-8192',C.byref(s))
        class ET(C.Structure): _fields_=[('s',V),('a',W.DWORD)]
        m=ET(s,0x20); ok2=A.SetTokenInformation(b_,25,C.byref(m),C.sizeof(m)+A.GetLengthSid(s)); si=(C.c_byte*104)(); C.c_ulong.from_buffer(si).value=104; pi=(C.c_byte*24)()
        ok3=A.CreateProcessAsUserW(b_,None,C.create_unicode_buffer(ligne),None,None,False,0,None,None,si,pi); (ok and ok2 and ok3) or dire('jeton filtré',ok,e,ok2,ok3,C.get_last_error())
    class Guet(threading.Thread):
        def __init__(s): super().__init__(daemon=True); s.fini=False; s.c={}; s.f={}; s.d=time.time(); s.start()
        def run(s):
            while not s.fini:
                t=round(time.time()-s.d,2)
                for x in processus():
                    if x['nom'].lower()=='consent.exe': s.c.setdefault(x['pid'],[t,t])[1]=t
                for f in fenetres():
                    if pid_de(f) in s.c: s.f.setdefault((pid_de(f),classe(f),texte(f)),t)
                time.sleep(.01)
    def une(quoi,faire,oui):
        os.path.exists(prog+'.txt') and os.remove(prog+'.txt'); g_=Guet(); n=faire(); vu=attendre(lambda: g_.c,20); time.sleep(3); photo('uac-'+quoi.replace(' ','-').replace(',',''))
        if vu is not None:
            if oui: touche(0x12,0x59)
            else: touche(0x1B)
            if attendre(lambda: not des('consent.exe'),6) is None: dire('pas de réponse prise : arrêt de consent.exe',[tuer(x['pid']) for x in des('consent.exe')])
        time.sleep(12); des('consent.exe') and dire('DEUXIÈME demande encore ouverte',[tuer(x['pid']) for x in des('consent.exe')]); time.sleep(3); g_.fini=True; g_.join()
        fois=len(open(prog+'.txt').read()) if os.path.exists(prog+'.txt') else 0; dit=open(n).read() if n and os.path.exists(n) else ''
        dire('MESURE',quoi,'oui' if oui else 'non','| consent.exe',list(g_.c.values()),'| fenêtres',g_.f,'| démarrages',fois,'|',dit.replace('\n',' ')); return len(g_.c)
    def par_le_menu():
        touche(0x5B); time.sleep(3)
        for c_ in 'ESSAIDROITS': touche(ord(c_))
        time.sleep(4); photo('uac-menu'); touche(0x0D)
    if not lire_('EnableLUA'): dire('IMPOSSIBLE : le contrôle de compte est éteint sur cette machine, il faudrait redémarrer')
    poser_('ConsentPromptBehaviorAdmin',5)
    for bureau in (0,1):
        poser_('PromptOnSecureDesktop',bureau); b_='bureau sécurisé' if bureau else 'bureau ordinaire'; titre('Avec l\'Explorateur, '+b_)
        for oui in ((True,False) if not bureau else (False,)):
            for q in ('direct','aide'): une(f'explorateur {b_} {q} {oui}',lambda: relais(q),oui)
        titre('Sans l\'Explorateur, '+b_); ecrire_ini(Remplacer=1,Fenetres=0); relais('barre',D); verifier('place prise',prise(45)); time.sleep(6); explorateurs()
        for oui in ((True,False) if not bureau else (False,)):
            for q in ('direct','aide'): une(f'barre {b_} {q} {oui}',lambda: relais(q),oui)
            une(f'barre {b_} menu {oui}',par_le_menu,oui)
        journal(12); commande('--quitter'); attendre(explorateur_la,15); time.sleep(5)
if ETAPE=='plateau':
    # Deux programmes avec une icône près de l'heure : l'un écoute l'annonce de la barre, l'autre non.
    V=[S.Popen([sys.executable,os.path.abspath('outils/faux_plateau.py'),x,os.path.abspath(os.path.join(sys.argv[1],f'plateau-{x}.txt'))],creationflags=0x08000000) for x in ('sourd','poli')]; time.sleep(12)
    lire=lambda x: open(os.path.join(sys.argv[1],f'plateau-{x}.txt'),encoding='utf-8').read().split(chr(10))
    dire('chez Windows',lire('sourd')[-2:],lire('poli')[-2:]); photo('plateau-0'); ecrire_ini(Remplacer=1,Fenetres=0); lancer(); verifier('place prise',prise(45)); time.sleep(50); photo('plateau-1'); j=open(os.path.join(D,'barre.log'),encoding='utf-8',errors='replace').read(); journal(10)
    l_=[x for x in j.split(chr(10)) if "près de l'heure" in x]; acceptees=any(x.endswith('ajoutée 1') for x in lire('sourd')); acceptees or dire("Windows a refusé cette icône : rien à comparer sur cette machine"); acceptees and verifier("l'icône du programme qui n'écoute pas est nommée",any('non redonnées' in x and 'python' in x.lower() for x in l_),l_)
    V[0].terminate(); time.sleep(3); V[1].terminate(); time.sleep(5); photo('plateau-2')
if ETAPE=='malade':
    # L'Explorateur relancé par nous s'inscrit-il toujours auprès de Windows ? Sinon, qui était là, et cela passe-t-il ?
    dire('au départ',voir(),aides()); bons=0
    for n in range(18):
        dossier=n%3!=2; titre(f'Tour {n+1}'+(', un dossier ouvert' if dossier else ''))
        if dossier: os.startfile(os.environ['SystemDrive']+'\\'); attendre(lambda: fen('CabinetWClass'),10); time.sleep(1)
        ecrire_ini(Remplacer=1,Fenetres=0); lancer(); time.sleep(5); fermer(fen('CabinetWClass')); dire('place prise',attendre(bureau_a_nous,40)); time.sleep((8,8.5,9,10,12,16)[n%6]); n%2 and dire('avant',aides())
        commande('--quitter'); dire('revenu',attendre(explorateur_la,15)); time.sleep(7); v=voir(); bon=v[-1:]==['True']; bons+=bon; dire('réglages',reglages_windows()[2][:26],aides()); verifier(f'tour {n+1} : inscrit',bon,v)
        if not bon:
            for s in (15,40): time.sleep(s); dire('plus tard',s,voir(),aides())
            dire('réglages enregistrés',reglages_windows()[2][:40]); photo(f'malade-{n+1}')
            silence('taskkill /im rundll32.exe /f'); time.sleep(3); dire('sans rundll32',voir())
    dire('inscrits',bons,'sur 18'); journal(30)
if ETAPE=='epingles':
    import winreg
    sh="$s=New-Object -ComObject WScript.Shell; $d=[Environment]::GetFolderPath('Programs'); foreach($x in @(@('Zebre','notepad.exe',''),@('Abeille','mspaint.exe','%SystemRoot%\\System32\\shell32.dll,43'),@('Milieu','charmap.exe',''))){ $l=$s.CreateShortcut(\"$d\\$($x[0]).lnk\"); $l.TargetPath=\"$env:SystemRoot\\System32\\$($x[1])\"; if($x[2]){$l.IconLocation=$x[2]}; $l.Save() }"
    dire('raccourcis',S.run(['powershell','-NoProfile','-Command',sh],capture_output=True,text=True).stderr[:300])
    # La voie prévue par Microsoft pour choisir les programmes épinglés : LayoutModification.xml, lu quand l'Explorateur s'ouvre.
    x="""<?xml version="1.0" encoding="utf-8"?><LayoutModificationTemplate xmlns="http://schemas.microsoft.com/Start/2014/LayoutModification" xmlns:defaultlayout="http://schemas.microsoft.com/Start/2014/FullDefaultLayout" xmlns:start="http://schemas.microsoft.com/Start/2014/StartLayout" xmlns:taskbar="http://schemas.microsoft.com/Start/2014/TaskbarLayout" Version="1"><CustomTaskbarLayoutCollection PinListPlacement="Replace"><defaultlayout:TaskbarLayout><taskbar:TaskbarPinList><taskbar:DesktopApp DesktopApplicationLinkPath="%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Zebre.lnk"/><taskbar:UWA AppUserModelID="windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"/><taskbar:DesktopApp DesktopApplicationLinkPath="%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Abeille.lnk"/><taskbar:DesktopApp DesktopApplicationLinkPath="%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Milieu.lnk"/></taskbar:TaskbarPinList></defaultlayout:TaskbarLayout></CustomTaskbarLayoutCollection></LayoutModificationTemplate>""".replace('\\\\','\\')
    f=os.path.abspath('barre.xml'); open(f,'w',encoding='utf-8').write(x)
    k_=winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER,r'Software\Policies\Microsoft\Windows\Explorer',0,winreg.KEY_WRITE); winreg.SetValueEx(k_,'StartLayoutFile',0,winreg.REG_EXPAND_SZ,f); winreg.SetValueEx(k_,'LockedStartLayout',0,winreg.REG_DWORD,1)
    silence('taskkill /im explorer.exe /f'); time.sleep(3); explorateur_la() or attendre(explorateur_la,8) or S.Popen(['explorer.exe']); attendre(explorateur_la,20); time.sleep(20); photo('1-windows')
    d=os.path.join(os.environ['APPDATA'],r'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar'); dire('dossier',sorted(os.listdir(d)) if os.path.isdir(d) else None)
    try: v,_=winreg.QueryValueEx(winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband'),'Favorites'); dire('Favorites',len(v),v[:12].hex(),v[-4:].hex())
    except OSError as e: dire('Favorites',e)
    a_=S.Popen([BARRE,'--aide','--donnees',D],stdin=S.PIPE,stdout=S.PIPE)
    def demander(l):
        a_.stdin.write(l.encode()+b'\n'); a_.stdin.flush(); n=struct.unpack('<I',a_.stdout.read(4))[0]; return a_.stdout.read(n)
    r=demander('epingles').decode(); print(r); L=[l.split('\t') for l in r.splitlines()]; noms=[(l[2]+l[1]+l[0]).lower() for l in L]
    rang=lambda m: next((i for i,n in enumerate(noms) if m in n),-1); o=[rang('zebre'),rang('immersivecontrolpanel'),rang('abeille'),rang('milieu')]; verifier("les épinglés de la barre, dans l'ordre de Windows, Store compris",o==sorted(o) and o[0]>=0,o)
    t0=time.time(); r=demander('epingles-menu').decode(); print(r); verifier('les épinglés du menu Démarrer sont lus',len(r.splitlines())>2,(len(r.splitlines()),f'{time.time()-t0:.1f} s'))
    S.run(['powershell','-NoProfile','-Command','Export-StartLayout -Path menu.json; Get-Content menu.json'],**RIEN); dire(open('menu.json',encoding='utf-8-sig',errors='replace').read()[:1500] if os.path.exists('menu.json') else 'pas de menu.json')
    a_.stdin.close(); a_.wait(10); ecrire_ini(Remplacer=1); lancer(); prise(45); time.sleep(8); photo('2-barre'); touche(0x5B); time.sleep(8); photo('3-menu'); commande('--quitter')
if ETAPE=='fondanime':
    import shutil
    def fond_la(): return [f for d in ([x for x in fen('Progman')+fen('WorkerW') if not nom_de(pid_de(x)).lower().startswith('barre')]) for f in dedans(d) if classe(f)=='FauxFond' and u.IsWindowVisible(H(f))]
    def dedans(d):
        v=[]; P_=C.WINFUNCTYPE(C.c_int,C.c_void_p,C.c_ssize_t); u.EnumChildWindows(H(d),P_(lambda f,x: v.append(f) or 1),0); return v
    def ouvrir_fond(): return S.Popen([sys.executable,'outils/faux_fond.py'],stdout=open(os.path.join(D,'fond.txt'),'a'),stderr=S.STDOUT,creationflags=0x08000000)
    ecrire_ini(Remplacer=1); titre('Le fond animé est ouvert avant la barre')
    x=ouvrir_fond(); t=attendre(fond_la,10); verifier('le faux fond est accroché',t is not None,t); photo('1-avant')
    lancer(); attendre(bureau_a_nous,45); verifier("l'Explorateur garde le bureau, le fond reste",not bureau_a_nous() and nom_de(pid_de(u.GetShellWindow())).lower()=='explorer.exe' and fond_la()); verifier('la barre de Windows est cachée',not explorateur_la()); photo('2-barre')
    x.kill(); t=attendre(bureau_a_nous,45); verifier("fermé : l'Explorateur laisse sa place",t is not None,t)
    titre('Le fond animé est ouvert après, sans Explorateur'); x=ouvrir_fond(); t=attendre(fond_la,40); time.sleep(3); verifier("l'Explorateur revient, le fond s'accroche",t is not None and not bureau_a_nous(),t); photo('3-apres')
    time.sleep(75); verifier('il y est encore après une minute',fond_la() and not bureau_a_nous()); verifier('la barre de Windows est cachée',not explorateur_la()); x.kill(); t=attendre(bureau_a_nous,45); verifier("fermé : l'Explorateur repart",t is not None,t)
    titre('Reconnu à son nom, sans fenêtre accrochée'); shutil.copyfile(os.environ['SystemRoot']+'\\System32\\PING.EXE','prog/wallpaper64.exe'); touche(0x5B,0x49); attendre(parametres,25); y=S.Popen([os.path.abspath('prog/wallpaper64.exe'),'-n','60','127.0.0.1'],creationflags=0x08000000,**RIEN); silence('taskkill /im SystemSettings.exe /f'); time.sleep(40); verifier("l'Explorateur reste",not bureau_a_nous()); t=attendre(bureau_a_nous,60); verifier('puis repart',t is not None,t)
    print(open(os.path.join(D,'fond.txt')).read()); journal(20); commande('--quitter')
if ETAPE in ('jeualt','jeutouche','jeumenu'):
    bas=lambda *v: [u.keybd_event(x,0,1 if x==0x5B else 0,0) or time.sleep(.012) for x in v]
    haut=lambda *v: [u.keybd_event(x,0,3 if x==0x5B else 2,0) or time.sleep(.012) for x in v]
    devant=lambda: u.GetForegroundWindow(); liste=lambda: visible('alt-tab') or (lambda f: f and u.IsWindowVisible(f))(u.FindWindowW('#32771',None)); menu=lambda: visible('recherche')
    def barre_visible(): return [f for f in fen('OptiMonor.Barre') if u.IsWindowVisible(f) and texte(f)=='Barre Opti Monor']
    def jeu(mode):
        [u.PostMessageW(f,0x10,0,0) for f in fen('FauxJeu')]; time.sleep(1)
        S.Popen([sys.executable,'outils/faux_jeu.py',mode],creationflags=0x08000000,**RIEN); attendre(lambda: fen('FauxJeu'),10); time.sleep(1); return fen('FauxJeu')[0]
    def aller(f):
        for _ in range(8):
            if u.IsIconic(H(f)): u.ShowWindow(H(f),9)
            u.keybd_event(0xE8,0,0,0); u.keybd_event(0xE8,0,2,0); u.SetForegroundWindow(H(f)); time.sleep(.35)
            if devant()==f: return True
        dire('impossible de mettre devant',texte(f),'|',texte(devant())); return False
    ESSAIS=[('avant',os.path.abspath('prog/avant.exe')),('après',BARRE)] if os.path.exists('prog/avant.exe') else [('après',BARRE)]
    if ETAPE=='jeutouche': ESSAIS=ESSAIS[::-1]
    S.Popen(['notepad.exe'],**RIEN); time.sleep(4); silence('taskkill /im wsl.exe /f'); __import__('threading').Thread(target=lambda: [(silence('taskkill /im wsl.exe /f'),time.sleep(1)) for _ in range(9999)],daemon=True).start(); note=fen('Notepad')[0]; vraie=verifier
    for quel,exe in ESSAIS:
        titre(f'Version : {quel}'); propre(); ecrire_ini(Remplacer=1); S.Popen([exe,'--donnees',D],creationflags=0x8,**RIEN); prise(50); time.sleep(8); dire('place prise',bool(bureau_a_nous()))
        verifier=vraie if quel=='après' else (lambda q,ok,d='': dire('AVANT','bon' if ok else 'RATÉ',q,d))
        for mode in (('lent','bord','exclusif','brut') if ETAPE=='jeualt' else ('bord','exclusif','lent')):
            j=jeu(mode); aller(note); aller(j); time.sleep(1); dire(mode,'jeu devant',devant()==j,'barre visible',bool(barre_visible()))
            if ETAPE=='jeumenu':
                import random; h=random.Random(11); rates=[]; fermes=0
                for n in range(60):
                    aller(j); time.sleep(h.choice((.3,.5,.9))); v=((0x5B,),(0x11,0x1B),(0x5B,0x53))[n%3]; bas(*v); haut(*reversed(v)); t=attendre(menu,2,.02); time.sleep(h.choice((1.0,1.3))); la=bool(menu()); d_='recherche' in texte(devant())
                    if not la: fermes+=1
                    if not(la and d_): rates.append((n,'menu ouvert' if la else 'menu fermé',texte(devant())[:30]))
                    if la: bas(0x1B); haut(0x1B)
                    attendre(lambda: not menu(),2,.02) is None and [u.PostMessageW(f,0x111,0,0) for f in ()]
                    if menu(): aller(note); time.sleep(.6)
                verifier(f'{quel}, {mode} : soixante fois le menu, avec le clavier',not rates,f'{len(rates)} ratées, dont {fermes} où il s\'est refermé ; {rates[:8]}')
            elif ETAPE=='jeualt':
                import random; h=random.Random(3); rates=[]; temps=[]; quelle={}; sorte_d=lambda f: 'depuis le jeu' if f==j else 'depuis le bureau'; combien={'lent':200,'bord':200,'exclusif':200,'brut':12}[mode] if quel=='après' else {'lent':80,'bord':60,'exclusif':60,'brut':12}[mode]; perdus=0; ouvertes=0; longs=0
                for n in range(combien):
                    d0=devant()
                    if d0 not in (j,note): perdus+=1; aller(j); d0=devant()
                    but=note if d0==j else j; sorte=('court','long','double','long')[n%4]; t0=time.time()
                    if sorte=='court': bas(0x12,9); haut(9,0x12)
                    elif sorte=='long':
                        longs+=1; bas(0x12,9); haut(9); time.sleep(h.choice((.25,.6,1.0))); o=liste(); ouvertes+=bool(o); quelle[(sorte_d(d0),'la nôtre' if visible('alt-tab') else 'celle de Windows' if o else 'aucune')]=quelle.get((sorte_d(d0),'la nôtre' if visible('alt-tab') else 'celle de Windows' if o else 'aucune'),0)+1; haut(0x12)
                    else: bas(0x12,9); haut(9,0x12); time.sleep(h.choice((.03,.12,.25)) if mode!='lent' else h.choice((.25,.5))); bas(0x12,9); haut(9,0x12); but=d0
                    t0=time.time(); t=attendre(lambda: devant()==but and not liste(),1.5,.01); time.sleep(.45 if mode!='lent' else .9)
                    if t is None or devant()!=but: rates.append((n,sorte,'vers le jeu' if but==j else 'hors du jeu',texte(devant())[:24]))
                    else: temps.append(t)
                    if n==1: photo(f'{quel}-{mode}')
                verifier(f'{quel}, {mode} : {combien} bascules Alt + Tab, aucune ratée',not rates or mode=='brut',f'{len(rates)} ratées, {perdus} fois ailleurs, liste vue {ouvertes} sur {longs} longues, délai médian {sorted(temps)[len(temps)//2]*1000 if temps else 0:.0f} ms, au plus {max(temps or [0])*1000:.0f} ; {rates[:10]}')
                dire('listes vues',quelle)
                verifier(f'{quel}, {mode} : rien ne reste ouvert',not liste() and u.GetAsyncKeyState(0x12)&0x8000==0)
            else:
                def ouvrir(quoi,*v):
                    aller(j); time.sleep(.5); u.GetClipCursor(C.byref(z:=W.RECT())); enfermee=z.right-z.left<u.GetSystemMetrics(0)-10
                    bas(*v); haut(*reversed(v)); t=attendre(menu,2,.02); time.sleep(1); ok=bool(menu()) and 'recherche' in texte(devant()); u.GetClipCursor(C.byref(z)); verifier(f'{quel}, {mode} : {quoi} ouvre le menu, avec le clavier',ok,(t,texte(devant()))); verifier(f'{quel}, {mode} : {quoi}, la souris est libre et la barre revenue',z.right-z.left>=u.GetSystemMetrics(0)-10 and barre_visible(),(enfermee,z.right-z.left)); return ok
                def referme(quoi,faire):
                    faire(); t=attendre(lambda: not menu(),2,.02); time.sleep(1.2); red=bool(u.IsIconic(H(j))); verifier(f'{quel}, {mode} : {quoi} referme'+(', le jeu reprend le clavier et la barre s\'efface' if mode=='bord' else ''),t is not None and (red or devant()==j and not barre_visible()),(t,'réduit' if red else '',texte(devant()),bool(barre_visible())))
                for quoi,v in (('la touche Windows',(0x5B,)),('Ctrl + Échap',(0x11,0x1B)),('Windows + S',(0x5B,0x53))):
                    ouvrir(quoi,*v); n_=quoi=='la touche Windows' and photo(f'{quel}-{mode}-menu'); referme(quoi+' une deuxième fois',lambda: (bas(*v),haut(*reversed(v)))); ouvrir(quoi+' encore',*v); referme('Échap',lambda: (bas(0x1B),haut(0x1B)))
                if mode=='bord': ouvrir('la touche Windows, puis un clic',0x5B); referme('un clic dans le jeu',lambda: (souris(u.GetSystemMetrics(0)-30,60,4),bouton(2),bouton(4)))
                aller(j); [(bas(0x5B),haut(0x5B),time.sleep(.12)) for _ in range(31)]; time.sleep(2.5); verifier(f'{quel}, {mode} : trente et un appuis, le menu est ouvert ou fermé, jamais la barre seule sur le jeu',bool(menu()) or u.IsIconic(H(j)) or not barre_visible(),(bool(menu()),bool(barre_visible()),texte(devant()))); menu() and (bas(0x1B),haut(0x1B)); time.sleep(1)
                aller(j); time.sleep(.5); bas(0x11,0x10,0x1B); haut(0x1B,0x10,0x11); t=attendre(lambda: fen(p='Taskmgr.exe',c='TaskManagerWindow') or fen(p='taskmgr.exe'),12,.1); time.sleep(1); verifier(f'{quel}, {mode} : Ctrl + Maj + Échap ouvre le Gestionnaire des tâches',t is not None,(t,texte(devant()))); photo(f'{quel}-{mode}-gestionnaire'); silence('taskkill /im taskmgr.exe /f'); time.sleep(1)
                for quoi,v,la in (('Windows + E',(0x5B,0x45),lambda: fen('CabinetWClass')),('Windows + R',(0x5B,0x52),lambda: [f for f in fen('#32770') if nom_de(pid_de(f)).lower()=='rundll32.exe'])):
                    aller(j); bas(*v); haut(*reversed(v)); t=attendre(la,25,.1); time.sleep(1); x=la(); verifier(f'{quel}, {mode} : {quoi}',x and (devant() in x),(t,texte(devant()))); [u.PostMessageW(f,0x10,0,0) for f in x]; time.sleep(1); attendre(bureau_a_nous,60)
                aller(note); aller(j); bas(0x5B,0x44); haut(0x44,0x5B); time.sleep(1.5); verifier(f'{quel}, {mode} : Windows + D montre le bureau et la barre',u.IsIconic(H(j)) and barre_visible(),(bool(u.IsIconic(H(j))),bool(barre_visible())))
            [u.PostMessageW(f,0x10,0,0) for f in fen('FauxJeu')]; time.sleep(1)
        if ETAPE=='jeutouche':
            aller(note)
            for quoi,v in (('la touche Windows',(0x5B,)),('Ctrl + Échap',(0x11,0x1B))):
                bas(*v); haut(*reversed(v)); time.sleep(1); a_=bool(menu()); bas(*v); haut(*reversed(v)); time.sleep(1); verifier(f'{quel}, sur le bureau : {quoi} ouvre puis referme le menu',a_ and not menu(),(a_,bool(menu()),texte(devant())))
            bas(0x11,0x10,0x1B); haut(0x1B,0x10,0x11); t=attendre(lambda: fen(p='taskmgr.exe'),12,.1); verifier(f'{quel}, sur le bureau : Ctrl + Maj + Échap',t is not None,t); silence('taskkill /im taskmgr.exe /f')
        journal(8); S.run([exe,'--quitter','--donnees',D],timeout=60); time.sleep(5)
    verifier=vraie
if ETAPE=='apercus':
    # Les aperçus de Windows 11, mesurés à 100 %.
    dire('résolution',ps1('Set-DisplayResolution -Width 1920 -Height 1080 -Force')); time.sleep(6)
    L,A=u.GetSystemMetrics(0),u.GetSystemMetrics(1); dire('écran principal',L,A,'échelle',u.GetDpiForSystem()); photo('0-depart')
    def bouge(x,y):
        for d in(-4,-2,0): u.mouse_event(0xC001,(x+d-u.GetSystemMetrics(76))*65535//(u.GetSystemMetrics(78)-1),(y-u.GetSystemMetrics(77))*65535//(u.GetSystemMetrics(79)-1),0,0); time.sleep(.03)
    def siennes(): return {(f,classe(f),rect(f)) for f in fenetres() if nom_de(pid_de(f)).lower() in('explorer.exe','shellexperiencehost.exe') and u.IsWindowVisible(f) and not masquee(f)}
    o=[]
    for n,(l,h) in((1,(1600,900)),(2,(1600,900)),(3,(500,900)),(5,(1600,900))):
        while len(fen('Notepad'))<n: S.Popen(['notepad.exe'],**RIEN); time.sleep(2.5)
        w=fen('Notepad')
        [ (u.ShowWindow(f,9),u.SetWindowPos(H(f),None,80+i*30,40+i*30,min(l,L-200),min(h,A-200),0x14)) for i,f in enumerate(w)]; time.sleep(1); bouge(L//2,A//3); time.sleep(1.5); base=siennes(); trouve=None
        for x in(1183,1181,1185):
            bouge(x,A-24); time.sleep(3); t=[z for z in siennes()-base if z[2][3]-z[2][1]>90]; photo(f'windows-{n}'); trouve=x
            dire(n,x,sorted((classe(f),rect(f),bool(u.IsWindowVisible(f)),bool(masquee(f)),nom_de(pid_de(f))) for f in fenetres() if nom_de(pid_de(f)).lower() in('explorer.exe','shellexperiencehost.exe','shellhost.exe') and rect(f)[3]-rect(f)[1]>60))
            if t: break
        dire(n,'fenêtres de',(l,h),'survol',trouve,'|',[(z[1],z[2],(z[2][2]-z[2][0],z[2][3]-z[2][1])) for z in siennes()-base]); verifier(f'{n} : un aperçu de Windows',t)
        if n==1 and t:
            z=max(siennes()-base,key=lambda z:z[2][3]-z[2][1])[2]; bouge((z[0]+z[2])//2,(z[1]+z[3])//2); time.sleep(1.5); photo('windows-1-survol'); bouge(L//2,A//3); time.sleep(1)
if ETAPE=='alttab':
    def tenues(quoi):
        r=[]
        for nom,m,t in [('Alt+Tab',1,9),('Alt+Échap',1,0x1B)]+[(n+f,m,t) for n,m in [('Win+',8),('Win+Alt+',9),('Win+Ctrl+',10),('Win+Ctrl+Alt+',11),('Ctrl+Alt+',3)] for f,t in [('gauche',0x25),('droite',0x27),('haut',0x26),('bas',0x28)]]:
            k.SetLastError(0); x=u.RegisterHotKey(None,77,m,t); e=k.GetLastError(); r.append((nom,'libre' if x else e)); x and u.UnregisterHotKey(None,77)
        dire(quoi,r); return dict(r)
    bas=lambda *v: [u.keybd_event(x,0,0,0) or time.sleep(.03) for x in v]
    haut=lambda *v: [u.keybd_event(x,0,2,0) or time.sleep(.03) for x in v]
    def coup(*v): bas(*v); haut(*reversed(v)); time.sleep(.25)
    liste=lambda: visible('alt-tab'); devant=lambda: u.GetForegroundWindow()
    [S.Popen([x],**RIEN) for x in ('notepad.exe','charmap.exe')]; time.sleep(4); S.Popen(['notepad.exe'],**RIEN); time.sleep(3)
    ecrire_ini(Remplacer=1); lancer(); verifier('la place est prise',prise()); time.sleep(5); t=tenues("sans l'Explorateur, la barre là"); verifier('Alt + Tab est à la barre',t['Alt+Tab']!='libre'); journal()
    note=[f for f in fenetres() if classe(f)=='Notepad']; cm=fen('#32770','Character Map')[0]; m=lambda: sum(x['privee'] for x in des('Barre.exe'))//1024
    silence('taskkill /im wsl.exe /f') # une machine neuve ouvre parfois sa fenêtre d'installation, qui passe devant
    for _ in range(6):
        [(coup(0xE8),u.SetForegroundWindow(H(f)),u.SwitchToThisWindow(H(f),True),time.sleep(.8)) for f in (cm,note[0])] # une touche sans effet : Windows laisse passer devant qui vient d'être touché
        if devant()==note[0]: break
        dire('devant, sans le vouloir :',classe(devant()),texte(devant()),nom_de(pid_de(devant())) if devant() else ''); time.sleep(1)
    a=devant(); m0=m()
    titre('Un coup bref'); bas(0x12,9); haut(9,0x12); time.sleep(.5); verifier("la fenêtre d'avant est devant",devant()==(cm if a!=cm else note[0]) and not liste(),(texte(a),texte(devant()))); bas(0x12,9); haut(9,0x12); time.sleep(.5); verifier('encore : on revient',devant()==a,texte(devant()))
    titre('Alt tenu'); d=time.time(); bas(0x12); u.keybd_event(9,0,0,0); t=attendre(liste,2,.005); dire(f'à l\'écran en {(time.time()-d)*1000:.0f} ms, touches comprises'); haut(9); time.sleep(.5); verifier('la liste est là',t is not None); photo('1-liste'); verifier('... et elle a le clavier','alt-tab' in texte(devant()),texte(devant())); dire('cadre',[rect(x) for x in liste()])
    coup(9); coup(9); photo('2-tab-tab'); coup(0x10,9); photo('3-maj'); u.keybd_event(0x28,0,1,0); u.keybd_event(0x28,0,3,0); time.sleep(.3); photo('4-bas'); dire('mémoire, liste ouverte',m()-m0,'Mo')
    coup(0x1B); verifier('Échap la ferme',not liste()); haut(0x12); time.sleep(.5); verifier('... et rien ne change',devant()==a,texte(devant()))
    titre('Alt relâché après deux Tab'); bas(0x12,9); haut(9); time.sleep(.3); coup(9); haut(0x12); time.sleep(.6); verifier('une autre fenêtre est devant',not liste() and devant()!=a and 'Barre' not in texte(devant()),texte(devant())); b=devant()
    titre('À la souris'); bas(0x12,9); haut(9); time.sleep(.4); r=rect(liste()[0]) if liste() else None
    if r:
        P=W.POINT; vu=None
        c=[(x,y) for y in range(r[1]+80,r[3]-60,40) for x in range(r[0]+60,r[2]-60,40)]; souris(*c[0],4); time.sleep(.3); photo('5-souris'); bouton(2); bouton(4); time.sleep(.6); haut(0x12); time.sleep(.4); verifier('un clic choisit et referme',not liste(),texte(devant()))
    else: haut(0x12)
    titre('Menu et touches'); u.SwitchToThisWindow(H(note[0]),True); time.sleep(.6); bas(0x12,9); haut(9); time.sleep(.3); haut(0x12); time.sleep(.5); bas(0x12,9); haut(9); time.sleep(.3); haut(0x12); time.sleep(.5); verifier('Alt ne reste pas appuyé',u.GetAsyncKeyState(0x12)&0x8000==0); photo('6-apres')
    for _ in range(20): bas(0x12,9); haut(9); time.sleep(.15); haut(0x12); time.sleep(.25)
    time.sleep(6); verifier('vingt fois : rien ne reste ouvert',not liste()); m1=m(); verifier('... ni en mémoire',m1-m0<=4,f'{m0} puis {m1} Mo')
    titre('Le réglage coupé, puis la barre arrêtée net'); tuer(principale()[1]); attendre(explorateur_la,15); time.sleep(5); t=tenues("l'Explorateur revenu"); verifier("Windows a repris son Alt + Tab",t['Alt+Tab']==1409); bas(0x12,9); haut(9); time.sleep(1.2); x=fen('XamlExplorerHostIslandWindow'); photo('7-windows'); haut(0x12); verifier('... et il marche',x)
if ETAPE=='gestes':
    ecrire_ini(Remplacer=1); S.Popen(['notepad.exe'],**RIEN); time.sleep(4); lancer(); verifier('la place est prise',prise()); time.sleep(4); photo('1-depart'); e=cadre(); dire('écran',e)
    titre('Un aperçu, puis la fenêtre en vraie grandeur')
    note=[f for f in fenetres() if nom_de(pid_de(f)).lower()=='notepad.exe' and classe(f)=='Notepad']; note and (u.ShowWindow(note[0],9),u.SetWindowPos(H(note[0]),None,e[0]+140,e[1]+60,620,380,0x14)); time.sleep(1)
    y=milieu_barre(e); vu=vg=None; l=e[2]-e[0]; a=None
    # De droite à gauche : le dernier programme ouvert est au bout de l'îlot.
    for x in range(e[0]+l*66//100,e[0]+l*35//100,-18):
        souris(x,y,2); time.sleep(.9)
        if not visible('aperçu'): continue
        vu=x; a=rect(visible('aperçu')[0]); photo('2-apercu')
        for h in range(40,170,20):
            souris(x,y-h,3); vg=attendre(lambda: visible('vraie grandeur'),1.5)
            if vg: break
        gv=visible('vraie grandeur')
        if gv and note and all(abs(p-q)<=16 for p,q in zip(rect(gv[0]),rect(note[0]))): break
        souris(e[0]+l//2,e[1]+30,4); time.sleep(1)
    verifier("un programme ouvert montre son aperçu",vu,vu)
    if vu:
        time.sleep(.6); photo('3-vraie-grandeur'); w=visible('vraie grandeur'); verifier("sur l'aperçu, la fenêtre se montre en vraie grandeur",vg is not None,(a,[rect(x) for x in w],[rect(x) for x in note]))
        verifier("... à sa place et à sa taille",w and note and all(abs(p-q)<=16 for p,q in zip(rect(w[0]),rect(note[0]))),([rect(x) for x in w],[rect(x) for x in note]))
        souris(e[0]+l//2,e[1]+30,6); t=attendre(lambda: not visible('vraie grandeur') and not visible('aperçu'),4); verifier('la souris partie, tout se referme',t is not None,t); photo('4-apres')
    titre("L'heure, sous la souris"); souris(e[2]-50,y,6); t=attendre(lambda: visible('détail'),3); time.sleep(.6); verifier("l'heure s'ouvre sous la souris",t is not None,t); photo('4-heure'); souris(e[0]+l//2,e[1]+30,6); t=attendre(lambda: not visible('détail'),4); verifier("... et se referme quand elle s'en va",t is not None,t)
    titre('Modifier la barre'); d=ini_lignes()
    if modifier(e):
        photo('5-modifier'); x0=e[0]+34; tirer((x0,y),(e[2]-40,y),"d'un îlot à l'autre",'6-en-route'); n=ini_lignes(); verifier("la recherche est passée à droite, et c'est gardé",n and 'g:Recherche' not in n[0]+n[-1],(d,n)); photo('7-pose')
        tirer((x0,y),(e[0]+l//3,e[1]+200),'hors de la barre','8-dehors'); m=ini_lignes(); verifier('un élément tiré dehors est retiré',m!=n,(n,m)); refermer(e); photo('9-fin')
    journal(20); verifier('aucune erreur notée',not any('erreur' in x.lower() for x in open(os.path.join(D,'barre.log'),encoding='utf-8')) if os.path.exists(os.path.join(D,'barre.log')) else True)
    commande('--rendre'); commande('--quitter')
if ETAPE=='ecrans':
    # De vrais écrans de plus, virtuels, qu'on branche et débranche.
    class MI(C.Structure): _fields_=[('n',W.DWORD),('e',W.RECT),('t',W.RECT),('f',W.DWORD)]
    def ecrans():
        v=[]
        P=C.WINFUNCTYPE(C.c_int,C.c_void_p,C.c_void_p,C.POINTER(W.RECT),C.c_ssize_t)
        def un(m,d,r,x):
            i=MI(); i.n=C.sizeof(MI); u.GetMonitorInfoW(C.c_void_p(m),C.byref(i)); q=lambda r:(r.left,r.top,r.right,r.bottom); v.append((q(i.e),q(i.t))); return 1
        u.EnumDisplayMonitors(None,None,P(un),0); return sorted(v)
    def barres_de(e): return [rect(f) for f in fen('OptiMonor.Barre') if (texte(f)=='Barre Opti Monor' or texte(f)[-3:-1]=='- ' and texte(f)[-1].isdigit()) and u.IsWindowVisible(f) and e[0]<=(rect(f)[0]+rect(f)[2])//2<e[2] and e[1]<=(rect(f)[1]+rect(f)[3])//2<e[3]]
    def windows_de(): return [rect(f) for c in('Shell_TrayWnd','Shell_SecondaryTrayWnd') for f in fen(c) if not u.GetPropW(f,'OptiMonor.Plateau') and u.GetWindowRgnBox(f,C.byref(W.RECT()))!=1]
    APP=os.path.abspath('prog/ecrans.exe'); app=None
    def brancher():
        global app
        app=S.Popen([APP],creationflags=0x08000000,**RIEN); t=attendre(lambda: len(ecrans())>1,25); time.sleep(2)
        if len(ecrans())<2: silence('DisplaySwitch.exe /extend'); time.sleep(6)
        dire('écrans :',ecrans())
    def debrancher(): app.kill(); app.wait(); attendre(lambda: len(ecrans())==1,20); dire('écrans :',ecrans())
    def tout_va(quoi):
        time.sleep(6); v=ecrans(); b=[barres_de(e) for e,_ in v]; f=u.GetShellWindow()
        verifier(f'{quoi} : une barre sur chaque écran',all(len(x)==1 for x in b) and len(b)==len(v),b)
        verifier(f'{quoi} : la place est réservée sur chacun, une seule fois',all(e[3]-60-80<t[3]<e[3] and t[:3]==e[:3] for e,t in v),v)
        verifier(f'{quoi} : notre bureau couvre tous les écrans',bureau_a_nous() and rect(f)==(min(e[0] for e,_ in v),min(e[1] for e,_ in v),max(e[2] for e,_ in v),max(e[3] for e,_ in v)),rect(f))
        verifier(f'{quoi} : pas de barre de Windows, --etat = 2',not barre_windows() and commande('--etat')[0]==2); d=u.GetDC(None); c=[hex(g.GetPixel(C.c_void_p(d),e[0]+(e[2]-e[0])*85//100,e[1]+(e[3]-e[1])*3//10)) for e,_ in v]; u.ReleaseDC(None,C.c_void_p(d)); verifier(f'{quoi} : le fond d\'écran est sur chacun',not any(x in('0x0','-0x1','0xffffffff') for x in c),c); photo(quoi.replace(' ','-'))
    def maximiser(quoi):
        w=fen('Notepad') or fen('ConsoleWindowClass') or fen('CASCADIA_HOSTING_WINDOW_CLASS')
        if not w: return dire('pas de fenêtre à agrandir')
        for e,t in ecrans():
            u.ShowWindow(w[0],9); time.sleep(.5); u.IsZoomed(w[0]) and u.ShowWindow(w[0],9); time.sleep(.5); u.SetWindowPos(w[0],None,e[0]+60,e[1]+60,500,300,0x14); time.sleep(.5); u.ShowWindow(w[0],3); time.sleep(1); r=rect(w[0]); verifier(f'{quoi} : agrandie, une fenêtre s\'arrête à la barre',abs(r[3]-t[3])<=13 and abs(r[2]-t[2])<=13,(r,t))
        u.ShowWindow(w[0],6)
    def choisir(quoi):
        # Comme la personne : le choix est fait, puis la barre s'ouvre.
        dire('--remplacer oui',commande('--remplacer','oui'),ini('Tous')); lancer(); t=prise(); verifier(f'{quoi} : la place est prise',t,f'{t} s')
    def d_un_ecran_a_l_autre(quoi):
        titre("Glisser d'un écran à l'autre : "+quoi); v=[cadre(n) for n in range(len(ecrans()))]; dire(v); a=v[0]; avant=ini_lignes()
        if not modifier(a): return
        for b in v[1:2]: tirer((a[0]+34,milieu_barre(a)),(b[2]-40,milieu_barre(b)),quoi,quoi.replace(' ','-')+'-en-route')
        r=ini_lignes(); i=[l for l in r if l.startswith('Ilots')]; dire(*r); n=[cherche(l) for l in i]; verifier(f"{quoi} : la recherche a quitté le premier écran pour l'autre, et c'est gardé",len(i)==len(v) and sum(n)==len(v)-1 and not n[0] and 'd:Recherche' in i[1],(avant,n))
        verifier(f'{quoi} : une barre sur chaque écran, toujours',all(len(barres_de(e))==1 for e,_ in ecrans())); photo(quoi.replace(' ','-')+'-pose'); refermer(a)
    if os.path.exists(APP):
        ecrire_ini(Remplacer=0); brancher(); verifier('la machine a plusieurs écrans',len(ecrans())>1,len(ecrans())); time.sleep(5); depart=ecrans(); dire('barres de Windows',windows_de()); photo('0-windows')
        S.Popen(['notepad.exe'],**RIEN); choisir('plusieurs écrans'); tout_va('1 plusieurs'); maximiser('plusieurs'); dire(ini('Tous'),notes())
        d_un_ecran_a_l_autre('deux ecrans')
        debrancher(); tout_va('2 debranches'); brancher(); tout_va('3 rebranches'); maximiser('rebranchés')
        silence('DisplaySwitch.exe /external'); time.sleep(8); dire('écran principal éteint :',ecrans()); tout_va('4 principal eteint')
        silence('DisplaySwitch.exe /extend'); time.sleep(8); dire('écran principal revenu :',ecrans()); tout_va('5 principal revenu')
        silence('DisplaySwitch.exe /external'); time.sleep(8); debrancher(); tout_va('6 il ne reste que l autre'); brancher(); silence('DisplaySwitch.exe /extend'); time.sleep(6); tout_va('7 tous revenus')
        une_panne('barre arrêtée, plusieurs écrans',lambda: silence('taskkill /im Barre.exe /f'),15); time.sleep(6); verifier('chaque écran a retrouvé sa barre de Windows',len(windows_de())==len(ecrans()) and [t for _,t in ecrans()]==[t for _,t in depart],(windows_de(),ecrans(),depart)); photo('4-rendu')
        propre(); choisir('avant de tout débrancher'); r=commande('--rendre'); time.sleep(4); verifier('--rendre : chaque écran a sa barre et sa place',len(windows_de())==len(ecrans()) and [t for _,t in ecrans()]==[t for _,t in depart],(r,windows_de(),ecrans())); commande('--quitter'); propre()
        # Comme chez la personne : l'écran principal au milieu, un autre à sa gauche (positions négatives).
        noms=[]
        def nom(m,d,r,x): b=C.create_string_buffer(104); b[0]=104; u.GetMonitorInfoW(C.c_void_p(m),b); noms.append((r.contents.left,r.contents.right-r.contents.left,b.raw[40:104].decode('utf-16-le').split('\0')[0])); return 1
        P=C.WINFUNCTYPE(C.c_int,C.c_void_p,C.c_void_p,C.POINTER(W.RECT),C.c_ssize_t); u.EnumDisplayMonitors(None,None,P(nom),0); x0=next(x for x,l,_ in noms if l==2560)
        for x,l,n_ in sorted(noms,key=lambda n:n[1]!=2560):
            m=C.create_string_buffer(220); m[68:70]=struct.pack('<H',220); u.EnumDisplaySettingsW(C.c_wchar_p(n_),-1,m); m[72:76]=struct.pack('<I',0x20); m[76:84]=struct.pack('<ii',x-x0,0); dire(n_,x-x0,u.ChangeDisplaySettingsExW(C.c_wchar_p(n_),m,None,0x10000001|(0x10 if x==x0 else 0),None))
        u.ChangeDisplaySettingsExW(None,None,None,0,None); time.sleep(8); dire('écrans :',ecrans()); verifier('un écran est à gauche du principal',ecrans()[0][0][0]<0); depart=ecrans(); time.sleep(4); photo('8-windows')
        ecrire_ini(Remplacer=0); choisir('écran à gauche'); tout_va('8 a gauche'); maximiser('à gauche'); time.sleep(1); photo('8-icones')
        d_un_ecran_a_l_autre('ecran a gauche')
        r=commande('--rendre'); time.sleep(5); verifier('écran à gauche, --rendre : chaque écran a sa barre et sa place',len(windows_de())==len(ecrans()) and [t for _,t in ecrans()]==[t for _,t in depart],(r,ecrans())); photo('8-rendu'); commande('--quitter'); debrancher(); time.sleep(3)
    else: verifier('écrans virtuels fabriqués',False)
if ETAPE=='retours':
    IMAGES=r'C:\images'; os.makedirs(IMAGES,exist_ok=True)
    silence(f'reg add "HKLM\\SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\explorer.exe" /v DumpFolder /t REG_EXPAND_SZ /d {IMAGES} /f'); silence('reg add "HKLM\\SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\explorer.exe" /v DumpType /t REG_DWORD /d 1 /f')
    # L'Explorateur revenu reste-t-il le même pendant vingt secondes ?
    def lui(): b=barre_windows(); return pid_de(b) if b else 0
    def stable(quoi):
        vus=[]; d=time.time()
        while time.time()-d<20:
            x=lui()
            if not vus or vus[-1][1]!=x: vus.append((round(time.time()-d,1),x))
            time.sleep(.1)
        verifier(f'{quoi} : un seul Explorateur, qui reste',len({x for _,x in vus if x})==1 and vus[-1][1],vus)
    for n in range(4):
        une_prise(f'tour {n}'); time.sleep(4); r=commande('--rendre'); stable(f'--rendre {n}'); explorateurs(); commande('--quitter'); time.sleep(2)
    for n in range(3):
        une_prise(f'Paramètres {n}'); time.sleep(4); touche(0x5B,0x49); t=attendre(parametres,25); verifier(f'Paramètres {n} ouverts',t,f'{t} s'); stable(f'Paramètres {n}'); explorateurs(); silence('taskkill /im SystemSettings.exe /f'); time.sleep(3); propre()
if ETAPE in('servi','refus','refusb','garde'):
    k.GetCurrentProcess.restype=C.c_void_p; k.SetPriorityClass.argtypes=[C.c_void_p,W.DWORD]; k.SetProcessAffinityMask.argtypes=[C.c_void_p,C.c_size_t]; k.CreateFileW.restype=C.c_void_p; k.CreateFileW.argtypes=[W.LPCWSTR,W.DWORD,W.DWORD,C.c_void_p,W.DWORD,W.DWORD,C.c_void_p]
    def vit(p): return any(x['pid']==p for x in des('explorer.exe'))
    def repond(f,ms=1500): return bool(f and u.SendMessageTimeoutW(f,0,0,0,2,ms,None))
    def revenu(): b=barre_windows(); return explorateur_la() and repond(b)
    def sain(quoi,ancien,s=30):
        d=time.time(); t=attendre(revenu,s,.05); ok=t is not None
        while ok and time.time()-d<(t or 0)+6: ok=repond(barre_windows()); time.sleep(.3)
        return verifier(f'{quoi} : la barre de Windows est revenue, répond, et l\'ancien est parti',ok and not vit(ancien),f'{t} s, ancien vivant {vit(ancien)}, {len(des("explorer.exe"))} explorateurs')
    def ses_fenetres(p):
        r=[]
        for pere in (None,H(-3)):
            f=None
            while True:
                f=u.FindWindowExW(pere,f,None,None)
                if not f: break
                if pid_de(f)==p: r.append((classe(f),texte(f)[:30],bool(u.IsWindowVisible(f)),rect(f),masquee(f)))
        return r
    def image(p,f):
        dbg=C.WinDLL('dbghelp'); dbg.MiniDumpWriteDump.argtypes=[C.c_void_p,W.DWORD,C.c_void_p,C.c_ulong,C.c_void_p,C.c_void_p,C.c_void_p]
        h=k.OpenProcess(0x1F0FFF,False,p); g=k.CreateFileW(f,0x40000000,0,None,2,0x80,None); r=dbg.MiniDumpWriteDump(h,p,g,0x1|0x4|0x20|0x800|0x1000|0x40,None,None,None); k.CloseHandle(g); k.CloseHandle(h); return r
if ETAPE in('refus','refusb','garde'):
    # L'ancien Explorateur est figé juste après avoir rendu sa barre et son bureau : il ne partira plus jamais de lui-même.
    def prendre_et_figer():
        # Ralenti et sur un seul processeur : sur une machine neuve, il s'arrête sinon en moins d'une milliseconde.
        moi=k.GetCurrentProcess(); C.windll.winmm.timeBeginPeriod(1)
        for essai in range(5):
            p=pid_de(barre_windows()); h=k.OpenProcess(0x1F0FFF,False,p); ecrire_ini(Remplacer=1); lancer(); d=time.time(); fige=False; lent=False
            while time.time()-d<45:
                f=u.GetShellWindow(); b=barre_windows()
                if b and not lent and fen('OptiMonor.Barre') and time.time()-d>3: k.SetProcessAffinityMask(h,1); k.SetPriorityClass(h,0x40); k.SetProcessAffinityMask(moi,1); k.SetPriorityClass(moi,0x80); lent=True
                if not b and (not f or pid_de(f)!=p): nt.NtSuspendProcess(h); fige=True; break
                time.sleep(.0005)
            k.SetPriorityClass(moi,0x20); k.SetProcessAffinityMask(moi,3); k.SetProcessAffinityMask(h,3); time.sleep(.2); e=etat(p)
            # Figé après sa propre fin, il n'a plus qu'un fil que rien ne peut arrêter : cela n'arrive que par notre gel, l'essai ne vaudrait rien.
            if fige and vit(p) and 'code 259, disparaît False' in e: k.CloseHandle(h); return p,True
            fige and nt.NtResumeProcess(h); k.CloseHandle(h); dire('   ',e)
            dire('   déjà parti, essai',essai); attendre(bureau_a_nous,20); propre()
        return p,False
    base=0 if ETAPE=='refus' else 10
    # Déjà arrêté ou pas encore : son code de sortie, s'il est en train de disparaître, et où en sont ses fils.
    class Pbi(C.Structure): _fields_=[('t',C.c_size_t),('sortie',C.c_long),('peb',C.c_void_p),('aff',C.c_size_t),('prio',C.c_long),('pid',C.c_size_t),('pere',C.c_size_t),('drapeaux',W.ULONG)]
    class Te(C.Structure): _fields_=[('t',W.DWORD),('u',W.DWORD),('fil',W.DWORD),('pid',W.DWORD),('b',C.c_long),('d',C.c_long),('f',W.DWORD)]
    k.CreateToolhelp32Snapshot.restype=C.c_void_p; k.OpenThread.restype=C.c_void_p
    def etat(p):
        h=k.OpenProcess(0x1000,False,p)
        if not h: return 'absent'
        c=W.DWORD(); k.GetExitCodeProcess(C.c_void_p(h),C.byref(c)); b=Pbi(); b.t=C.sizeof(b); r=nt.NtQueryInformationProcess(C.c_void_p(h),0,C.byref(b),C.sizeof(b),None); k.CloseHandle(C.c_void_p(h))
        s=k.CreateToolhelp32Snapshot(4,0); e=Te(); e.t=C.sizeof(e); ok=k.Thread32First(C.c_void_p(s),C.byref(e)); f=[]
        while ok:
            if e.pid==p:
                x=k.OpenThread(0x40|0x800,False,e.fil); v=W.DWORD(); n=W.DWORD()
                if x: k.GetExitCodeThread(C.c_void_p(x),C.byref(v)); q=nt.NtQueryInformationThread(C.c_void_p(x),35,C.byref(n),4,None); f.append((e.fil,v.value,n.value if not q else hex(q&0xffffffff))); k.CloseHandle(C.c_void_p(x))
                else: f.append((e.fil,'?'))
            ok=k.Thread32Next(C.c_void_p(s),C.byref(e))
        k.CloseHandle(C.c_void_p(s))
        return f"code {c.value}, disparaît {bool(b.drapeaux&4)}, gelé {bool(b.drapeaux&16)} ({r}), {len(f)} fils {f[:6]}"
    # Comment arrêter un programme figé depuis l'interpréteur de commandes de Windows ?
    for a in ('/f /fi "pid eq {0}" /fi "imagename eq notepad.exe"','/f /pid {0} /fi "imagename eq notepad.exe"','/f /pid {0}'):
        q=S.Popen(['notepad.exe'],**RIEN); time.sleep(1.5); h=k.OpenProcess(0x1F0FFF,False,q.pid); nt.NtSuspendProcess(h); r=S.run('taskkill '+a.format(q.pid),stdin=S.DEVNULL,capture_output=True,text=True,errors='replace',timeout=30); time.sleep(.5); dire('taskkill',a,r.returncode,r.stdout.strip(),r.stderr.strip(),'encore là',q.poll() is None); q.kill()
    for n in range(base,base+(16 if ETAPE=='garde' else 10)):
        titre(f'Refus {n}'); p,fige=prendre_et_figer(); t=attendre(bureau_a_nous,20); dire('ancien',p,'figé et vivant',fige,'| place prise',t); time.sleep(.3)
        if not verifier(f'refus {n} : l\'ancien refuse de partir et la place est prise',fige and t is not None): resume(); journal(8); propre(); continue
        comment=2 if ETAPE=='garde' else n%5
        if ETAPE=='garde': dire('notes avant',notes(),etat(p))
        if comment==0: r=commande('--rendre'); verifier(f'refus {n} : --rendre tout de suite',r[0]==0,r); sain(f'refus {n}',p)
        elif comment==1:
            t=attendre(lambda: not vit(p),45,.2); verifier(f'refus {n} : arrêté tout seul, une fois tranquille',t is not None,f'{t} s'); time.sleep(3); verifier(f'refus {n} : aucun autre Explorateur ne revient',not des('explorer.exe') and bureau_a_nous()); r=commande('--rendre'); verifier(f'refus {n} : --rendre',r[0]==0,r); sain(f'refus {n}',p)
        elif comment==2: silence('taskkill /im Barre.exe /f'); sain(f'refus {n}, tous nos programmes arrêtés',p)
        elif comment==3: tuer(principale()[1]); sain(f'refus {n}, barre arrêtée',p)
        else: h=k.OpenProcess(0x1F0FFF,False,principale()[1]); nt.NtSuspendProcess(h); sain(f'refus {n}, barre figée',p,45)
        if ETAPE=='garde':
            explorateurs(); dire('ancien :',etat(p))
            try: dire('garde :',open(os.path.join(D,'garde.txt'),'rb').read()[-300:]); os.remove(os.path.join(D,'garde.txt'))
            except OSError as e: dire('garde :',e)
        journal(9); resume(); propre()
    # Figé seulement tant que l'ancien vit, comme en vrai sur Windows 11. Sur Windows Server il ne se fige pas : on le fige nous-mêmes.
    import threading
    def comme_en_vrai(ancien,neuf):
        h=k.OpenProcess(0x1F0FFF,False,neuf); nt.NtSuspendProcess(h)
        def suivre():
            while vit(ancien): time.sleep(.2)
            nt.NtResumeProcess(h)
        threading.Thread(target=suivre,daemon=True).start()
    # Le cas vu en vrai : un nouvel Explorateur déjà ouvert à côté de l'ancien, sans que rien ne soit noté.
    titre('Nouveau à côté de l\'ancien'); p,fige=prendre_et_figer(); attendre(bureau_a_nous,20); silence('taskkill /im Barre.exe /f /t'); [os.remove(os.path.join(D,x)) for x in os.listdir(D) if x.startswith('secours-')]
    S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN); time.sleep(12); b=barre_windows(); dire('nouveau',b and pid_de(b),'ancien vivant',vit(p),'répond',repond(b,3000)); b and repond(b) and comme_en_vrai(p,pid_de(b)); r=commande('--rendre',t=60); dire('--rendre',r); sain('sans rien de noté',p,60); journal(9); resume(); propre()
if ETAPE=='servi':
    import glob,shutil
    IM=r'C:\images'; os.makedirs(IM,exist_ok=True)
    SRC,DST=r'C:\source',r'C:\cible'; os.makedirs(SRC,exist_ok=True); os.makedirs(DST,exist_ok=True)
    for n in range(60): shutil.copyfile('fond.png',os.path.join(SRC,f'photo {n}.png'))
    def gros(mo,n): [open(os.path.join(SRC,f'gros {i}.bin'),'wb').write(os.urandom(1<<20)*mo) for i in range(n)]
    def coller():
        ps1(f"Set-Clipboard -Path (Get-ChildItem '{SRC}').FullName"); S.Popen(['explorer.exe',DST],**RIEN); time.sleep(4); f=fen('CabinetWClass','cible'); f and u.SetForegroundWindow(f[0]); time.sleep(.6); touche(0x11,0x56); return f
    def user(avec_copie=True):
        vus=0
        if avec_copie:
            coller(); d=time.time()
            while time.time()-d<40:
                o=[f for f in fen('OperationStatusWindow') if u.IsWindowVisible(f)]; vus=max(vus,len(o))
                if vus and not o or not vus and time.time()-d>12: break
                time.sleep(.1)
        dire('   copie, sa fenêtre vue :',bool(vus),'| copiés',len(os.listdir(DST)))
        for c in (SRC,r'C:\Windows',os.path.join(os.environ['USERPROFILE'],'Desktop'),'shell:Downloads','shell:MyComputerFolder'):
            S.Popen(['explorer.exe',c],**RIEN); time.sleep(2.5); f=fen('CabinetWClass')
            if f: u.SetForegroundWindow(f[0]); time.sleep(.4); touche(0x11,0x10,0x31); time.sleep(1); touche(0x28); touche(0x20); touche(0x10,0x79); time.sleep(1.5); touche(0x1B); touche(0x1B)
        dire('   dossiers dans',{nom_de(pid_de(f))+' '+str(pid_de(f)) for f in fen('CabinetWClass')},'barre dans',pid_de(barre_windows())); fermer(fen('CabinetWClass')); time.sleep(2)
        for v in ((0x5B,0x41),(0x5B,0x4E),(0x5B,0x09),(0x5B,0x4B),(0x5B,0x44),(0x5B,0x44),(0x5B,0x5A)): touche(*v); time.sleep(1.8); touche(0x1B); time.sleep(.5)
        ps1("$w=New-Object -ComObject Shell.Application; $w.MinimizeAll(); $w.UndoMinimizeALL()"); time.sleep(1); fermer(fen('CabinetWClass')); silence('taskkill /im SystemSettings.exe /f'); time.sleep(2)
    TC=os.path.join(os.environ['LOCALAPPDATA'],'Programs','TrayCompact'); os.makedirs(TC,exist_ok=True)
    for f in os.listdir('outils/traycompact'): shutil.copyfile('outils/traycompact/'+f,os.path.join(TC,f))
    restes=[]
    for n in range(3):
        titre(f'Servi {n}'); gros(120,6 if n else 14)
        if n==1: S.Popen([os.path.join(TC,'TrayCompact.exe'),'--profil','3'],**RIEN); time.sleep(8)
        p=pid_de(barre_windows()); user(); time.sleep(20); a=net(f'servi {n} : Windows normal'); dire('   Explorateur :',[(x['pid'],x['privee']//1024,x['fils']) for x in des('explorer.exe')])
        une_prise(f'servi {n}'); time.sleep(5); v=vit(p); dire(f'RESTE {n} : ancien encore vivant 6 s après',v)
        if v: [dire('     ',x) for x in ses_fenetres(p)]; restes.append(os.path.join(IM,f'reste{n}.dmp')); dire('image',image(p,restes[-1]))
        t=attendre(lambda: not vit(p),45,.2); verifier(f'servi {n} : l\'ancien est parti',t is not None,f'{t} s'); time.sleep(25); b=net(f'servi {n} : à la place de l\'Explorateur'); dire(f'GAIN SERVI {n} : {a[0]-b[0]:.0f} Mo validés, {a[1]-b[1]:.0f} Mo physiques'); journal(9)
        r=commande('--rendre'); verifier(f'servi {n} : --rendre',r[0]==0,r); sain(f'servi {n}',p); n==1 and silence([os.path.join(TC,'TrayCompact.exe'),'--leave']); propre(); [os.remove(x) for x in glob.glob(DST+r'\*')]
    titre('Copie en cours'); [os.remove(x) for x in glob.glob(SRC+r'\gros*')]; gros(1024,6); ecrire_ini(Remplacer=1); f=coller(); time.sleep(1.5); fermer(f); lancer(); vu=[]; d=time.time()
    while time.time()-d<100 and not bureau_a_nous():
        o=[f for f in fen('OperationStatusWindow') if u.IsWindowVisible(f)]; vu.append((len(o),len(os.listdir(DST)))); time.sleep(.2)
    n=len(os.listdir(SRC)); dire('vu',vu[::10]); verifier('copie en cours : il attend sa fin, rien ne manque',any(o for o,_ in vu) and len(os.listdir(DST))==n and all(os.path.getsize(os.path.join(DST,x))==os.path.getsize(os.path.join(SRC,x)) for x in os.listdir(SRC)),(len(os.listdir(DST)),n)); journal(9); propre()
if ETAPE=='prises':
    # Beaucoup de prises de place : part-il toujours, et la personne a-t-elle toujours un bureau et une barre ?
    J=os.path.join(D,'barre.log'); lignes_j=lambda: open(J,encoding='utf-8',errors='replace').read().splitlines() if os.path.exists(J) else []
    def vue():
        f=u.GetShellWindow(); return ('nôtre' if f and u.GetPropW(f,'OptiMonor.Bureau') else 'Windows' if f else 'aucun','barre' if barre_windows() else '-')
    def suivre(s,fini):
        """Les états successifs, avec leur heure."""
        d=time.time(); v=[]; fin=None
        while time.time()-d<s:
            x=vue()
            if not v or v[-1][1:]!=x: v.append((round(time.time()-d,2),*x))
            if fini(x): fin=round(time.time()-d,2); break
            time.sleep(.03)
        return fin,v
    def dump(p,n):
        dbg=C.WinDLL('dbghelp'); dbg.MiniDumpWriteDump.argtypes=[C.c_void_p,W.DWORD,C.c_void_p,C.c_ulong,C.c_void_p,C.c_void_p,C.c_void_p]; k.CreateFileW.restype=C.c_void_p
        h=k.OpenProcess(0x1F0FFF,False,p); g_=k.CreateFileW(C.c_wchar_p(os.path.join(SORTIE,n)),0x40000000,0,None,2,0x80,None); r=dbg.MiniDumpWriteDump(h,p,g_,0x1000|0x40|0x20,None,None,None); k.CloseHandle(C.c_void_p(g_)); dire('image',n,r)
    dire('machine',sys.getwindowsversion()[:3],os.environ.get('M')); silence('taskkill /im WWAHost.exe /f'); faites=0; restes=[]; noirs=[]; temps=[]; mal=[]; d0=time.time(); limite=int(sys.argv[4])-150
    VITE='-v' in sys.argv[3]; lents=[]
    # « Ne pas déranger », remis à « tout montrer » au départ : plus rien ne doit le changer.
    WNF=C.c_uint64(0xd83063ea3bf1c75); calmes=[]; ou=['au départ']; o_=C.WinDLL('ole32')
    def calme(): b=(C.c_ubyte*64)(); t=C.c_ulong(64); s_=C.c_ulong(); C.windll.ntdll.NtQueryWnfStateData(C.byref(WNF),None,None,C.byref(s_),b,C.byref(t)); return bytes(b[:t.value]).hex()
    class GUID(C.Structure): _fields_=[('a',C.c_uint32),('b',C.c_uint16),('c',C.c_uint16),('d',C.c_ubyte*8)]
    def gu(x): v=GUID(); o_.CLSIDFromString(C.c_wchar_p(x),C.byref(v)); return v
    o_.CoInitializeEx(None,0); q_=C.c_void_p(); rr=o_.CoCreateInstance(C.byref(gu('{f53321fa-34f8-4b7f-b9a3-361877cb94cf}')),None,4,C.byref(gu('{6bff4732-81ec-4ffb-ae67-b6c1bc29631f}')),C.byref(q_)); dire('réglage du calme',hex(rr&0xffffffff),'état',calme())
    if q_: vt=C.cast(C.cast(q_,C.POINTER(C.c_void_p))[0],C.POINTER(C.c_void_p)); dire('mis à tout montrer',hex(C.WINFUNCTYPE(C.c_long,C.c_void_p,C.c_wchar_p)(vt[4])(q_,'Microsoft.QuietHoursProfile.Unrestricted')&0xffffffff)); time.sleep(1.5)
    calme0=calme(); dire('état du calme au départ',calme0)
    def veiller():
        vu=calme0
        while True:
            x=calme()
            if x!=vu: vu=x; dire('      CALME',x,ou[0]); x!=calme0 and calmes.append((ou[0],x))
            time.sleep(.3)
    __import__('threading').Thread(target=veiller,daemon=True).start()
    for n in range(400):
        if time.time()-d0>limite: break
        sorte=('tel quel','fond et icônes changés juste avant','Explorateur tout neuf','au calme depuis trente secondes')[n%2 if VITE else n%4] if n else 'dès le début'
        if 'fond' in sorte or not n: fond()
        elif sorte=='Explorateur tout neuf': tuer(pid_de(barre_windows())); time.sleep(1); attendre(explorateur_la,8) or S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN); attendre(explorateur_la,20)
        elif 'au calme' in sorte: time.sleep(30)
        p=pid_de(barre_windows() or 0); n0=len(lignes_j()); ecrire_ini(Remplacer=1); ou[0]=f'prise {n+1}'; lancer(); faites+=1
        t,v=suivre(75,lambda x: x[0]=='nôtre' or any('ne part pas' in y for y in lignes_j()[n0:]))
        ok=bureau_a_nous(); temps.append(t) if ok else None; dire(n+1,sorte,'| prise' if ok else '| PAS PRISE',t,v[-4:])
        if ok and t and t>6 and 'neuf' not in sorte: lents.append((n+1,t)); [print('      ',x) for x in lignes_j()[n0:]]
        if ok: time.sleep(2)
        else:
            restes.append(n+1); photo(f'reste-{n+1}'); resume('au renoncement'); explorateurs(); b_=barre_windows() or 0; dire('   sa barre : programme',pid_de(b_),nom_de(pid_de(b_)),'visible',u.IsWindowVisible(H(b_)),'figée',u.IsHungAppWindow(H(b_)),'demandé à',p)
            len(restes)<3 and dump(p,f'explorateur-{n+1}.dmp')
            t,v=suivre(60,lambda x: x==('Windows','barre')); time.sleep(1); entier=vue()==('Windows','barre'); dire('   ensuite, sans rien faire :',v,'| bureau et barre de Windows là :',entier,t)
            t2,v2=suivre(12,lambda x: x[0]=='aucun'); photo(f'reste-{n+1}-ensuite'); resume('ensuite')
            if not entier or t is None or t>3 or t2 is not None: noirs.append((n+1,t,t2))
            [print('      ',x) for x in lignes_j()[n0:]]; explorateurs()
        ou[0]=f'retour {n+1}'; r=commande('--quitter'); t,v=suivre(20,lambda x: x==('Windows','barre')); (r[0]!=0 or t is None) and (mal.append((n+1,r,t)),dire('   rendue :',r,t,v))
        nos() and time.sleep(2); remise(); time.sleep(3)
    T=sorted(temps); dire('COMPTE prises',faites,'| pas parti',len(restes),restes,'| sans bureau ou sans barre ensuite',len(noirs),noirs,'| mal rendues',len(mal),mal,'| lentes',lents,'| Ne pas déranger',calmes,'| temps médian',T and T[len(T)//2],'au plus',T and T[-1])
    verifier('la place est toujours prise',not restes,restes); verifier('jamais de bureau noir après un renoncement',not noirs,noirs); verifier('toujours rendue',not mal,mal); verifier('« Ne pas déranger » jamais allumé',not calmes and calme()==calme0,calmes)
if ETAPE=='winr':
    # Windows + R quand l'Explorateur reste : sans nous, avec nous, puis sans nous.
    def essai_r(quoi,compte):
        touche(0x5B,0x52); t=attendre(lambda: [f for f in fen('#32770') if 'run' in texte(f).lower()],10); dire(quoi,'Exécuter',t,'devant',classe(u.GetForegroundWindow()),texte(u.GetForegroundWindow())); photo('r-'+quoi.replace(' ','-')); touche(0x1B); time.sleep(1); return t is not None
    propre(); time.sleep(5); avant=[essai_r(f'sans nous {n}',0) for n in range(3)]
    for tour in range(2):
        ecrire_ini(Remplacer=1,Explorateur=1); lancer(); attendre(lambda: principale()[0],20); time.sleep(12); avec=[essai_r(f'avec nous {tour} {n}',1) for n in range(3)]; commande('--quitter'); time.sleep(5); apres=[essai_r(f'après nous {tour} {n}',0) for n in range(2)]; verifier(f'{tour} : pareil avec nous que sans nous',all(avec) or not all(avant),(avant,avec,apres))
if ETAPE=='jeumoitie':
    # L'Explorateur ferme son bureau et garde sa barre : la personne n'a plus qu'un fond noir. Provoqué : le fil de son bureau est prié de finir, celui de sa barre est figé.
    import shutil
    os.makedirs('prog/vieille',exist_ok=True); os.path.exists('prog/avant.exe') and shutil.copyfile('prog/avant.exe','prog/vieille/Barre.exe'); NEUVE=BARRE; vraie=verifier
    J=os.path.join(D,'barre.log'); lignes_j=lambda: open(J,encoding='utf-8',errors='replace').read().splitlines() if os.path.exists(J) else []
    k.OpenThread.restype=C.c_void_p; k.SuspendThread.argtypes=[C.c_void_p]; fil=lambda f: u.GetWindowThreadProcessId(H(f),None)
    def entier(): f=u.GetShellWindow(); return bool(barre_windows() and f and not u.GetPropW(f,'OptiMonor.Bureau'))
    def couper(figer,bureau=True):
        b_,f=barre_windows(),u.GetShellWindow(); h=k.OpenThread(0x1FFFFF,False,fil(b_)); figer and k.SuspendThread(h)
        if not bureau: dire('barre figée, bureau encore là',bool(f)); return bool(f and b_)
        u.PostThreadMessageW(fil(f),0x12,0,0); t=attendre(lambda: not u.GetShellWindow(),6,.02); dire('bureau de Windows fermé',t,'sa barre encore là',bool(barre_windows())); return t is not None and bool(barre_windows())
    silence('taskkill /im wsl.exe /f'); silence('taskkill /im WWAHost.exe /f')
    for quel,exe in (('avant',os.path.abspath('prog/vieille/Barre.exe')),('après',NEUVE)):
        if not os.path.exists(exe): dire('pas de version',quel); continue
        BARRE=exe; verifier=vraie if quel=='après' else (lambda q,ok,d='': dire('AVANT','bon' if ok else 'RATÉ',q,d))
        for tour in range(3 if quel=='après' else 1):
            for cas in ('au départ','au départ, bureau encore là','plus tard, barre de Windows figée','plus tard','plus tard, puis --quitter'):
                titre(f'{quel}, {tour+1}, {cas}'); propre(); attendre(entier,20); time.sleep(3); n0=len(lignes_j()); p=pid_de(barre_windows())
                if cas[:9]=='au départ':
                    ecrire_ini(Remplacer=1); lancer(); d=time.time()
                    while time.time()-d<45 and not any(x.startswith('interface') for x in notes()): time.sleep(.0005)
                    fait=couper(True,cas=='au départ')
                else: ecrire_ini(Remplacer=1,Explorateur=1); lancer(); attendre(lambda: principale()[0],20); time.sleep(9); fait=couper('figée' in cas)
                if not fait: dire('pas provoqué'); continue
                d=time.time(); '--quitter' in cas and dire('--quitter',commande('--quitter')); t=attendre(lambda: bureau_a_nous() or entier() and (cas!='au départ, bureau encore là' or not u.IsHungAppWindow(H(barre_windows() or 0)) and time.time()-d>8),60,.05); time.sleep(4); verifier(f'{quel}, {tour+1}, {cas} : un bureau et une barre reviennent seuls',t is not None and (bureau_a_nous() or entier()),(t,'notre bureau' if bureau_a_nous() else 'Windows' if entier() else 'rien')); photo(f'{quel}-{tour+1}-{cas[:9]}-{len(BILAN)}'); [print('      ',x) for x in lignes_j()[n0:]]
    BARRE=NEUVE; verifier=vraie; propre()
if ETAPE=='jeutard':
    import shutil,winreg
    os.makedirs('prog/vieille',exist_ok=True); os.path.exists('prog/avant.exe') and shutil.copyfile('prog/avant.exe','prog/vieille/Barre.exe'); NEUVE=BARRE; vraie=verifier
    J=os.path.join(D,'barre.log'); lignes_j=lambda: open(J,encoding='utf-8').read().splitlines() if os.path.exists(J) else []
    relances=lambda n: sum('il est relancé' in x for x in lignes_j()[n:])
    def vit(p): return any(x['pid']==p for x in des('explorer.exe'))
    def lui_la(): f=u.GetShellWindow(); return bool(barre_windows() and f and not u.GetPropW(f,'OptiMonor.Bureau'))
    def empecher(oui):
        c=r'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\explorer.exe'
        if oui: h=winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE,c,0,winreg.KEY_WRITE|winreg.KEY_WOW64_64KEY); winreg.SetValueEx(h,'Debugger',0,winreg.REG_SZ,os.environ['SystemRoot']+r'\System32\where.exe'); winreg.CloseKey(h)
        else: winreg.DeleteKeyEx(winreg.HKEY_LOCAL_MACHINE,c,winreg.KEY_WOW64_64KEY,0)
    for quel,exe in (('avant',os.path.abspath('prog/vieille/Barre.exe')),('après',NEUVE)):
        if not os.path.exists(exe): continue
        BARRE=exe; verifier=vraie if quel=='après' else (lambda q,ok,d='': dire('AVANT','bon' if ok else 'RATÉ',q,d))
        for tour in range(4):
            titre(f"{quel}, tour {tour+1} : l'Explorateur, figé, ne part que bien après"); propre(); fige=False
            for essai in range(6):
                n0=len(lignes_j()); p=pid_de(barre_windows()); h=k.OpenProcess(0x1F0FFF,False,p); ecrire_ini(Remplacer=1); lancer(); d=time.time()
                while time.time()-d<45:
                    if any(x.startswith('interface') for x in notes()): nt.NtSuspendProcess(h); break
                    time.sleep(.0005)
                time.sleep(1)
                if barre_windows(): fige=True; break
                nt.NtResumeProcess(h); dire('déjà parti, essai',essai); attendre(bureau_a_nous,20); propre()
            if not fige: dire('jamais figé à temps',notes()); continue
            t=attendre(lambda: any('ne part pas' in x for x in lignes_j()[n0:]) or bureau_a_nous(),30); dire('renoncé, ou place prise quand même, après',t); time.sleep(3)
            if bureau_a_nous():
                time.sleep(20); verifier(f"{quel}, tour {tour+1} : figé, il est écarté, et notre bureau est là",bureau_a_nous() and not barre_windows() and not vit(p) and t<13,(t,vit(p))); photo(f'{quel}-{tour+1}'); [print('      ',x) for x in lignes_j()[n0:]]; continue
            if tour:
                # Figé une deuxième fois, juste après avoir rendu sa barre et son bureau : son programme garde la place du suivant.
                moi=k.GetCurrentProcess(); C.windll.winmm.timeBeginPeriod(1); k.SetProcessAffinityMask(h,1); k.SetPriorityClass(h,0x40); k.SetProcessAffinityMask(moi,1); k.SetPriorityClass(moi,0x80); d=time.time(); nt.NtResumeProcess(h)
                while time.time()-d<20:
                    f=u.GetShellWindow()
                    if not barre_windows() and (not f or pid_de(f)!=p): nt.NtSuspendProcess(h); break
                    time.sleep(.0005)
                k.SetPriorityClass(moi,0x20); k.SetProcessAffinityMask(moi,3); c_=W.DWORD(); k.GetExitCodeProcess(C.c_void_p(h),C.byref(c_)); dire('parti, puis figé après',round(time.time()-d,2),'son programme vit encore :',vit(p),'code',c_.value)
            else: nt.NtResumeProcess(h); d=time.time(); t=attendre(lambda: not barre_windows(),20,.02); dire('parti pour de bon après',t,'son programme vit encore :',vit(p))
            t=attendre(lui_la,50,.05); verifier(f"{quel}, tour {tour+1} : la barre et le bureau de Windows sont revenus",t is not None,t); time.sleep(15); verifier(f'{quel}, tour {tour+1} : ils y restent, sans dossier ouvert ni relances en trop',lui_la() and not fen('CabinetWClass') and relances(n0)<=2,(lui_la(),len(fen('CabinetWClass')),relances(n0))); photo(f'{quel}-{tour+1}'); [print('      ',x) for x in lignes_j()[n0:]]
        titre(f"{quel} : l'Explorateur ne peut plus s'ouvrir du tout"); propre(); n0=len(lignes_j()); ecrire_ini(Remplacer=1,Explorateur=1); lancer(); attendre(lambda: principale()[0],20); time.sleep(12); dire('barre là',principale(),'Explorateur là',lui_la())
        empecher(True); q=k.OpenProcess(1,False,pid_de(barre_windows())); k.TerminateProcess(q,1); time.sleep(75); r=relances(n0); dire('relances en 75 s',r); photo(f'{quel}-perdu')
        verifier(f'{quel} : elle arrête de le relancer coup sur coup',r<=5,r); verifier(f'{quel} : elle le dit et ne remplace plus',ini('Remplacer')=='0' and any('ne revient pas' in x for x in lignes_j()[n0:])); verifier(f'{quel} : notre barre reste ouverte',principale()[0])
        empecher(False); time.sleep(2); S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN); t=attendre(explorateur_la,40); verifier(f'{quel} : rouvert à la main, tout est rendu',t is not None,t); time.sleep(5); dire('état',commande('--etat')); [print('      ',x) for x in lignes_j()[n0:]]; photo(f'{quel}-rendu')
    propre()
if ETAPE=='pannes':
    une_prise('avant de figer')
    def figer(p=None): h=k.OpenProcess(0x1F0FFF,False,p or principale()[1]); nt.NtSuspendProcess(h)
    une_panne('barre figée',figer,40); propre()
    une_prise('avant de figer le bureau'); time.sleep(3); b=notre_bureau(); figer(b); t=attendre(lambda: notre_bureau() not in (False,b),40); verifier('bureau figé : un neuf le remplace',t,f'{t} s'); time.sleep(3); verifier('... la barre tient toujours la place, sans Explorateur',bureau_a_nous() and not barre_windows() and commande('--etat')[0]==2); resume(); photo('bureau-fige')
    une_panne('barre et bureau figés ensemble',lambda: (figer(notre_bureau()),figer()),60); propre()
    # L'Explorateur qui plante deux fois : un dossier ouvert le retient, le temps de l'essai.
    def planter():
        p=pid_de(barre_windows()); h=k.OpenProcess(1,False,p); k.TerminateProcess(h,0xC0000409); return attendre(lambda: barre_windows() and pid_de(barre_windows())!=p,20)
    ecrire_ini(Remplacer=1); S.Popen(['explorer.exe','C:\\'],**RIEN); time.sleep(12); lancer(); time.sleep(6); dire('retours :',planter()); time.sleep(4); dire('retours :',planter()); t=attendre(lambda: ini('Remplacer')=='0' and commande('--etat')[0]==1 and explorateur_la(),30); verifier('l\'Explorateur plante deux fois : la barre renonce, Windows est là',t is not None,(t,ini('Remplacer'),commande('--etat'))); time.sleep(5); resume(); photo('renonce'); journal(8); fermer(fen('CabinetWClass')); propre()
    une_prise('avant le secours tué'); s=secours_pid(); tuer(s); time.sleep(4); verifier('le secours tué se rouvre',secours_pid() not in (0,s)); verifier('... sans déranger',bureau_a_nous() and not fen('CabinetWClass')); resume(); une_panne('barre arrêtée après ce secours neuf',lambda: tuer(principale()[1]),12); propre()
    une_prise('avant tout arrêter'); une_panne('tous nos programmes arrêtés d\'un coup',lambda: silence('taskkill /im Barre.exe /f'),12); verifier('plus aucun des nôtres',not nos()); propre()
    une_prise('avant de retirer le programme'); une_panne('programme retiré du disque, puis tout arrêté',lambda: (os.rename(BARRE,BARRE+'.parti'),silence('taskkill /im Barre.exe /f')),12); os.path.exists(BARRE+'.parti') and os.rename(BARRE+'.parti',BARRE); propre()
    une_prise('avant de retirer le programme, bis'); une_panne('programme retiré, barre seule arrêtée',lambda: (os.rename(BARRE,BARRE+'.parti'),tuer(principale()[1])),12); time.sleep(3); os.path.exists(BARRE+'.parti') and os.rename(BARRE+'.parti',BARRE); propre()
    une_prise('avant la main'); une_panne('à la main : arrêt des Barre.exe puis explorer.exe',lambda: silence('taskkill /im Barre.exe /f & start explorer.exe',shell=True),12); propre(); fermer(fen('CabinetWClass')); time.sleep(3)
    ecrire_ini(Remplacer=1); S.Popen(['explorer.exe','C:\\'],**RIEN); time.sleep(4); lancer(); time.sleep(12); verifier('un dossier ouvert le retient',explorateur_la() is False and not bureau_a_nous() and barre_windows(),notes()); fermer(fen('CabinetWClass')); verifier('fermé, il laisse la place',prise(20)); propre()
if ETAPE=='memoire':
    gains=[]
    for n in range(3):
        time.sleep(25); a=net(f'{n} : Windows normal'); une_prise(f'mesure {n}'); time.sleep(40); b=net(f'{n} : à la place de l\'Explorateur'); propre(); gains.append((a[0]-b[0],a[1]-b[1])); ecarts(a[3],b[3]); dire(f'GAIN NET {n} : {gains[-1][0]:.0f} Mo validés, {gains[-1][1]:.0f} Mo physiques')
    a=net('dernière : Windows normal'); ecrire_ini(Remplacer=1,Explorateur=1); lancer(); time.sleep(40); b=net('barre de Windows seulement cachée'); dire(f'ÉCART en cachant seulement : {b[0]-a[0]:+.0f} Mo validés, {b[1]-a[1]:+.0f} Mo physiques'); propre()
if ETAPE=='traycompact':
    import shutil
    TC=os.path.join(os.environ['LOCALAPPDATA'],'Programs','TrayCompact'); os.makedirs(TC,exist_ok=True); EXE=os.path.join(TC,'TrayCompact.exe')
    for f in os.listdir('outils/traycompact'): shutil.copyfile('outils/traycompact/'+f,os.path.join(TC,f))
    def tc(*a): S.Popen([EXE,*a],**RIEN)
    def hotes():
        r=[]; f=None
        while True:
            f=u.FindWindowExW(H(-3),f,'TrayCompact.Host',None)
            if not f: return r
            r.append((nom_de(pid_de(f)),texte(f)))
    def tcini():
        try: s=open(os.path.join(TC,'TrayCompact.ini'),'rb').read().decode('utf-16')
        except OSError: return None
        d={}; c=''
        for l in s.splitlines():
            if l.startswith('['): c=l.strip('[]')
            elif '=' in l and c=='TrayCompact': d.__setitem__(*l.split('=',1))
        return {k_:d.get(k_) for k_ in('Barre','Ecart','Icones','Profil','Echecs')}
    def hauteur(): b=barre_windows(); r=rect(b) if b else None; return r and r[3]-r[1]
    def etat_tc(quoi): dire('   ',quoi,'| hôtes',hotes(),'| réglages',tcini(),'| barre de Windows',hauteur(),'| travail',travail(),'| TrayCompact',len(des('TrayCompact.exe')))
    x64=os.environ.get('PROCESSOR_ARCHITECTURE')!='ARM64' and 'arm' not in os.environ.get('M','')
    tc('--profil','3'); attendre(lambda: hotes(),25); time.sleep(3); etat_tc('profil à 40'); 
    if x64: verifier('TrayCompact règle la barre de Windows',hauteur()==40 and hotes(),hauteur())
    d=time.time(); ecrire_ini(Version=5,Remplacer=1,Hauteur=0,Cote=0); lancer(); t=prise(100); verifier('la place est prise',t,f'{t} s'); verifier("l'Explorateur est resté assez longtemps pour TrayCompact",tcini()['Echecs'] in('0',None),tcini())
    vus,exp,d=0,0,time.time(); deja={x['pid'] for x in des('explorer.exe')}
    while time.time()-d<45: P=[x['nom'] for x in processus()]; vus=max(vus,P.count('TrayCompact.exe')); exp=max(exp,len([x for x in des('explorer.exe') if x['pid'] not in deja])); time.sleep(.15)
    etat_tc('pris'); verifier('il ne tente aucun branchement',vus==1,vus); verifier("il ne relance pas l'Explorateur",exp==0,exp); verifier('notre bureau lui répond',[h[0] for h in hotes()]==['Barre.exe'],hotes())
    a=travail()[3]; photo('tc-1-petite'); tc('--profil','4'); time.sleep(5); b=travail()[3]; etat_tc('profil à 56'); photo('tc-2-grande'); verifier('notre barre suit un profil changé',a-b==16,(a,b))
    r=commande('--rendre'); verifier('--rendre',r[0]==0,r); t=attendre(lambda: any(h[0]=='explorer.exe' for h in hotes()),40); time.sleep(4); etat_tc('rendu')
    if x64: verifier('la barre de Windows retrouve sa taille',hauteur()==56,(hauteur(),f'{t} s'))
    commande('--quitter'); ecrire_ini(Version=5,Remplacer=1,Hauteur=0,Cote=0); lancer(); t=prise(100); verifier('la place est reprise',t,f'{t} s')
    for n in 1,2:
        touche(0x5B,0x49); t=attendre(parametres,30); dire('Paramètres',n,t,'s'); time.sleep(2); fermer(parametres()); time.sleep(2); ps1("Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force"); t=attendre(bureau_a_nous,130,.5); etat_tc(f'Paramètres {n}, reparti en {t} s')
    time.sleep(3); verifier('deux visites des Paramètres : tailles gardées',tcini()['Barre']=='56' and tcini()['Echecs'] in('0',None),tcini())
    a=travail()[3]; silence([EXE,'--leave']); time.sleep(3); etat_tc('TrayCompact fermé'); verifier('TrayCompact fermé : même taille',travail()[3]==a and not des('TrayCompact.exe'),travail())
    commande('--quitter'); attendre(explorateur_la,10); shutil.rmtree(TC,ignore_errors=True); dire('retiré :',not os.path.exists(EXE)); ecrire_ini(Version=5,Remplacer=1,Hauteur=0,Cote=0); lancer(); t=prise(100); time.sleep(2); verifier('TrayCompact retiré : même taille',t is not None and travail()[3]==a,(a,travail())); photo('tc-3-sans'); journal(20); propre()
# ------------------------------------------------ Rendre la place au mauvais moment : copie, départ en route, fin de session, bureau malade
def bureaux():
    """Nos fenêtres de bureau, celle qui tient la place ou non."""
    r=[]; f=None
    while True:
        f=u.FindWindowExW(None,f,'Progman',None)
        if not f: return r
        if u.GetPropW(f,'OptiMonor.Bureau'): r.append((f,pid_de(f)))
def ligne(p): return ps1(f"(Get-CimInstance Win32_Process -Filter 'ProcessId={p}').CommandLine",20)
def io_(h):
    a=(C.c_uint64*6)(); k.GetProcessIoCounters(H(h),a); return a[3]+a[4]
def repond_(f): return bool(u.SendMessageTimeoutW(H(f),0,0,0,2,500,None))
def stable(s=4):
    d=time.time()
    while time.time()-d<s:
        if not explorateur_la(): return False
        time.sleep(.1)
    return True
def sans_accueil(echap=True):
    for v_ in (0x1B,0xE8) if echap else (0xE8,): u.keybd_event(v_,0,0,0); u.keybd_event(v_,0,2,0)
    time.sleep(.3)
if ETAPE in('copie','sonde','stagne'):
    # La machine ARM de GitHub ouvre ses questions de premier démarrage en plein écran, qui prennent le clavier et la place.
    silence(r'reg add HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE /v DisablePrivacyExperience /t REG_DWORD /d 1 /f')
    silence(r'reg add HKCU\Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement /v ScoobeSystemSettingEnabled /t REG_DWORD /d 0 /f'); sans_accueil()
if ETAPE=='copie':
    import filecmp
    SRC=r'C:\source'; BUR=os.path.join(os.environ['USERPROFILE'],'Desktop'); os.makedirs(SRC,exist_ok=True); GROS=[f'gros {i}.bin' for i in range(4)]
    for g_ in GROS:
        with open(os.path.join(SRC,g_),'wb') as f:
            for _ in range(20): f.write(os.urandom(1<<20)*64)
    open(os.path.join(SRC,'conflit.txt'),'w').write('le neuf')
    def coller(noms):
        ps1("Set-Clipboard -Path "+','.join("'"+os.path.join(SRC,x)+"'" for x in noms)); f=u.GetShellWindow(); u.SetForegroundWindow(f); time.sleep(.5); touche(0x11,0x56)
    def coller_dossier():
        # Comme une personne : le dossier ouvert, tout choisir, copier, puis coller sur le bureau. Windows copie alors sur un fil à part.
        S.Popen(['explorer.exe',SRC],**RIEN); attendre(lambda: fen('CabinetWClass'),30); time.sleep(3); c=fen('CabinetWClass'); f=u.GetShellWindow()
        if not c: dire('pas de dossier'); return
        sans_accueil(False); u.SetForegroundWindow(H(c[0])); time.sleep(.6); dire('dossier devant',classe(u.GetForegroundWindow())); touche(0x11,0x41); time.sleep(.4); touche(0x11,0x43); time.sleep(1); u.keybd_event(0xE8,0,0,0); u.keybd_event(0xE8,0,2,0); u.SetForegroundWindow(f); time.sleep(.6); touche(0x11,0x56)
    def copies(p): return [(classe(f),texte(f)[:50]) for f in fenetres() if pid_de(f)==p and classe(f) in('OperationStatusWindow','#32770')]
    GESTES=[('Windows + I',lambda: touche(0x5B,0x49)),('Calculatrice',lambda: touche(0xB7)),('--rendre',lambda: dire('   ',commande('--rendre'))),('--quitter',lambda: dire('   ',commande('--quitter'))),('barre fermée',lambda: u.PostMessageW(principale()[0],0x10,0,0)),('barre arrêtée',lambda: tuer(principale()[1]))]
    QUEST=('question','question d\'un dossier','les deux')
    for n,(nom,faire) in enumerate(GESTES):
        if '-' in sys.argv[3] and n!=int(sys.argv[3].split('-')[1]): continue
        for sorte in ('grosse copie','depuis un dossier','question','question d\'un dossier','les deux'):
            if sorte=='les deux' and n not in(0,3): continue
            quoi=f'{nom}, {sorte}'; titre(quoi)
            for x in GROS+['conflit.txt']:
                try: os.remove(os.path.join(BUR,x))
                except OSError: pass
            if sorte in QUEST: open(os.path.join(BUR,'conflit.txt'),'w').write('l\'ancien')
            noms={'grosse copie':GROS,'depuis un dossier':GROS+['conflit.txt'],'question d\'un dossier':GROS+['conflit.txt'],'question':['conflit.txt'],'les deux':GROS+['conflit.txt']}[sorte]
            ecrire_ini(Remplacer=1); lancer(); t=prise(60)
            if not verifier(quoi+' : la place est prise',t): propre(); continue
            time.sleep(3); p=notre_bureau(); d=time.time(); aide_=None; vu=None
            for essai in range(3):
                sans_accueil()
                if 'dossier' in sorte: coller_dossier()
                else: coller(noms)
                dire('devant',classe(u.GetForegroundWindow())); vu=attendre(lambda: copies(p) if sorte=='question' else os.path.exists(os.path.join(BUR,GROS[0])),12,.02)
                if vu is not None: break
            fermer(fen('CabinetWClass')); time.sleep(.5)
            time.sleep(.6); dire('commencée en',vu,copies(p)); n==0 and photo('copie-'+sorte.split()[0]); encore=lambda: any(x['pid']==p for x in processus())
            faire(); t=attendre(explorateur_la if n>1 else (lambda: u.GetShellWindow() and barre_windows() and not bureau_a_nous()),150 if sorte in('grosse copie','les deux') else 40); dire('après',nom,': Explorateur revenu en',t,'| copie en cours',copies(p),'| programme là',encore()); 
            if sorte in QUEST:
                time.sleep(3); q=lambda: [f for f in fenetres() if pid_de(f)==p and classe(f)=='OperationStatusWindow' and 'Replace' in texte(f)]; attendre(q,90,.3); q=q(); photo(f'copie-question-{n}'); verifier(quoi+' : la question est encore là',q,copies(p))
                if q:
                    ps1("Get-Process SystemSettings,CalculatorApp,win32calc,calc -ErrorAction SilentlyContinue | Stop-Process -Force"); sans_accueil(False)
                    for _ in range(5):
                        if u.GetForegroundWindow()==q[-1]: break
                        u.keybd_event(0xE8,0,0,0); u.keybd_event(0xE8,0,2,0); u.SetForegroundWindow(q[-1]); time.sleep(.7)
                    u.keybd_event(0xE8,0,0,0); u.keybd_event(0xE8,0,2,0); u.SetForegroundWindow(q[-1]); time.sleep(.5); dire('devant',classe(u.GetForegroundWindow())); 
                    # Windows 11 n'y met parfois aucun bouton sous la touche Entrée : cliquer, comme une personne.
                    for _ in range(4):
                        if not u.IsWindow(H(q[-1])) or 'Replace' not in texte(q[-1]): break
                        u.SetWindowPos(H(q[-1]),H(-1),0,0,0,0,0x13); r_=W.RECT(); u.GetWindowRect(H(q[-1]),C.byref(r_)); u.SetCursorPos(r_.left+170,r_.top+124); time.sleep(.4); u.mouse_event(2,0,0,0,0); time.sleep(.08); u.mouse_event(4,0,0,0,0); time.sleep(2); dire('cliqué',(r_.left,r_.top),classe(u.GetForegroundWindow()),copies(p))
            fini=attendre(lambda: not encore(),150,.3); dire('son programme parti',fini,'en tout',round(time.time()-d,1))
            tout=[x for x in noms if os.path.exists(os.path.join(BUR,x)) and filecmp.cmp(os.path.join(SRC,x),os.path.join(BUR,x),False)]
            verifier(quoi+' : tout est copié en entier',len(tout)==len(noms),(tout,noms)); verifier(quoi+(' : l\'Explorateur est revenu' if sorte in('grosse copie','les deux') else ' : l\'Explorateur est revenu sans attendre la copie'),t is not None and (t<20 or sorte in('grosse copie','les deux')),f'{t} s'); verifier(quoi+' : notre programme finit par partir',fini is not None,fini); journal(8)
            ps1("Get-Process SystemSettings,CalculatorApp -ErrorAction SilentlyContinue | Stop-Process -Force"); silence('taskkill /im Barre.exe /f') if not fini else None; propre(); aide_ and aide_.kill()
    # Ce qui est copié depuis notre bureau se colle encore après.
    titre('Presse-papiers'); une_prise('presse-papiers'); time.sleep(3); u.SetForegroundWindow(u.GetShellWindow()); time.sleep(.4); touche(0x11,0x41); touche(0x11,0x43); time.sleep(1); a=ps1("(Get-Clipboard -Format FileDropList).Count"); commande('--quitter'); time.sleep(2); b=ps1("(Get-Clipboard -Format FileDropList).Count"); verifier('copié depuis le bureau, il se colle encore après',a and a!=[] and a==b,(a,b)); propre()
if ETAPE=='scenario':
    # Ces situations sont faites pour un écran courant : 1024 x 768 est trop étroit pour certaines.
    m_=C.create_string_buffer(220); m_[68:70]=struct.pack('<H',220); modes=set(); n_=0
    while u.EnumDisplaySettingsW(None,n_,m_): modes.add(struct.unpack_from('<II',m_,172)); n_+=1
    v_=sorted(x for x in modes if x[0]<=2560 and x[0]>x[1]); dire('écran',(u.GetSystemMetrics(0),u.GetSystemMetrics(1)),'possibles',v_)
    if v_: u.EnumDisplaySettingsW(None,-1,m_); m_[72:76]=struct.pack('<I',0x180000); m_[172:180]=struct.pack('<II',*v_[-1]); dire('agrandi',u.ChangeDisplaySettingsW(m_,0)); time.sleep(4); dire('écran',(u.GetSystemMetrics(0),u.GetSystemMetrics(1)))
    for o in ('--repli','--scenario'):
        titre('Version d\'essai '+o); r=S.run([sys.executable,'-u','outils/invisible.py','prog/scenario.exe',o,'110','scn'],stdin=S.DEVNULL,capture_output=True,timeout=150); x=(r.stdout+r.stderr).decode('utf-8','replace'); print(x,flush=True)
        verifier(o+' : tout est OK',x.startswith('fini') and x.count('OK') and 'ECHEC' not in x,(x.count('OK'),x.count('ECHEC')))
if ETAPE in ('rempl','ecransrempl'):
    # Le vrai remplacement, sur le vrai bureau : sa plus grande taille, puis rendue sans passer sur celle de Windows. Avec un écran, puis plusieurs.
    for tour in range(4):
        appli=None
        if ETAPE=='ecransrempl' and tour>1:
            appli=S.Popen([os.path.abspath('prog/ecrans.exe')],creationflags=0x08000000,**RIEN); time.sleep(9)
            if u.GetSystemMetrics(80)<2: silence('DisplaySwitch.exe /extend'); time.sleep(6)
        d_=os.path.abspath(f'donnees-rempl-{tour}'); os.makedirs(d_,exist_ok=True); titre(f'Remplacement {tour}'); u.keybd_event(0x1B,0,0,0); u.keybd_event(0x1B,0,2,0); time.sleep(1); dire('écrans',u.GetSystemMetrics(80)); j=''
        p=S.Popen([os.path.abspath('prog/scenario.exe'),'--remplace','--donnees',d_],**RIEN)
        try: p.wait(70)
        except Exception: dire('trop long, arrêtée'); tuer(p.pid)
        for n_ in ('scenario.txt','barre.log'):
            try: x=open(os.path.join(d_,n_),encoding='utf-8',errors='replace').read()
            except OSError: x='(absent)'
            j+=x if n_=='scenario.txt' else ''; dire('---- '+n_); print(x,flush=True)
        verifier(f'passage {tour} : tout est OK',j.count('OK') and 'ECHEC' not in j,(j.count('OK'),j.count('ECHEC')))
        silence('taskkill /im scenario.exe /f'); attendre(explorateur_la,15); time.sleep(3)
        if appli: tuer(appli.pid); time.sleep(5)
if ETAPE=='film':
    # La barre repliée puis rouverte pour de vrai, d'un bord à l'autre d'un écran sombre : jamais blanche, et toujours de la même couleur.
    l,h=1024,768; f=os.path.abspath('sombre.png'); open(f,'wb').write(png(l,h,b''.join(b'\0'+b'\x10\x14\x20'*l for _ in range(h)))); u.SystemParametersInfoW(20,0,C.c_wchar_p(f),3); time.sleep(2)
    sans_accueil(); ecrire_ini(Remplacer=1,Fenetres=0,Cacher=3,Colle=1,Haut=0); lancer(); verifier('la place est prise',prise(60)); time.sleep(4)
    E=(u.GetSystemMetrics(0),u.GetSystemMetrics(1)); milieu=(E[0]//2,E[1]//3); u.SetCursorPos(*milieu); time.sleep(1.5)
    def haute():
        s_=visible('souris'); r_=W.RECT(); s_ and u.GetWindowRgnBox(H(s_[0]),C.byref(r_)); return r_.bottom-r_.top
    HAUT=haute(); dire('écran',E,'hauteur prise',HAUT); LIGNE=max(8,HAUT//5)
    d_=u.GetDC(None); m_=C.c_void_p(g.CreateCompatibleDC(C.c_void_p(d_))); b_=C.c_void_p(g.CreateCompatibleBitmap(C.c_void_p(d_),E[0],1)); g.SelectObject(m_,b_); i_=struct.pack('<IiiHHIIiiII',40,E[0],-1,1,32,0,0,0,0,0,0); o_=C.create_string_buffer(E[0]*4)
    def ligne():
        """Une rangée de la barre, telle qu'à l'écran : sa couleur la plus courante, et sa clarté moyenne."""
        g.BitBlt(m_,0,0,E[0],1,C.c_void_p(d_),0,E[1]-LIGNE,0x00CC0020); g.GetDIBits(m_,b_,0,1,o_,i_,0); a=o_.raw
        c=tuple(sorted(a[k_::4])[E[0]//2] for k_ in (2,1,0)); return c,round(sum(a[0::4])/E[0]*.11+sum(a[1::4])/E[0]*.59+sum(a[2::4])/E[0]*.3,1)
    def filmer(s,agir=None):
        d=time.time(); v=[]; agir and agir()
        while time.time()-d<s: v.append((round((time.time()-d)*1000),*ligne(),haute())); time.sleep(.004)
        return v
    ecart=lambda a,b: max(abs(x-y) for x,y in zip(a,b))
    bureau_=ligne(); dire('sur le bureau',bureau_); photo('film-0-bureau')
    # Une fenêtre sombre, agrandie : elle passe sous la barre, qui se replie.
    ps="Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='Sombre'; $f.BackColor='#101420'; $f.WindowState='Maximized'; [void]$f.ShowDialog()"
    q=S.Popen(['powershell','-NoProfile','-Command',ps],creationflags=0x08000000,**RIEN); w=attendre(lambda: fen(t='Sombre'),40) is not None and fen(t='Sombre')[0]
    verifier('la fenêtre sombre est agrandie',w and u.IsZoomed(H(w))); verifier('elle se replie',attendre(lambda: haute()<30,8) is not None,haute()); time.sleep(1.2); u.SetForegroundWindow(H(w))
    ouverte=None; pires=[]; temps=[]; ecarts=[]; ratees=[]; blanches=[]; fin=time.time()+int(sys.argv[4])-110; n=0
    while n<24 and time.time()<fin:
        n+=1; quoi=('rien','un programme ouvert pendant le repli','un programme fermé pendant le repli','un programme fermé pendant la réouverture')[n%4]
        if n%4==3 and not fen(t='Character Map'): S.Popen(['charmap.exe'],**RIEN); attendre(lambda: fen(t='Character Map'),10); time.sleep(1)
        if n%4==2 and not fen(t='Character Map'): S.Popen(['charmap.exe'],**RIEN); attendre(lambda: fen(t='Character Map'),10); time.sleep(1); fermer(fen(t='Character Map')); attendre(lambda: not fen(t='Character Map'),5)
        elif n%4==1: S.Popen(['charmap.exe'],**RIEN); attendre(lambda: fen(t='Character Map'),10)
        elif n%4==2: fermer(fen(t='Character Map'))
        time.sleep(.8); nue=ligne()
        def appeler():
            u.SetCursorPos(E[0]//2+150,E[1]-1); u.mouse_event(1,0,0,0,0)
            if n%4==3: fermer(fen(t='Character Map'))
        v=filmer(1.1,appeler); c,cl,ha=v[-1][1:]
        if ha<30: u.SetCursorPos(E[0]//2+150,E[1]-3); time.sleep(.5); c,cl=ligne(); ha=haute()
        n in (1,2,3) and photo(f'film-{n}-rouverte'); time.sleep(.5); c,cl=ligne()
        if ouverte is None: ouverte=c
        la=next((x[0] for x in v if x[3]>=30 and ecart(x[1],c)<=6),None); u.SetCursorPos(*milieu); u.mouse_event(1,0,0,0,0); f_=filmer(1.9); ferme=haute()<30
        pire=max(x[2] for x in v+f_); pires.append(pire); temps.append(la); ecarts.append(ecart(c,ouverte)); ha<30 and ratees.append(n); not ferme and ratees.append((n,'ne se replie pas'))
        # Bien plus clair que la barre ouverte et que la fenêtre nue : une bande blanche.
        if pire>max(cl,nue[1])+45: blanches.append((n,pire))
        dire(n,quoi,'| repliée',nue,'| rouverte',c,cl,'en',la,'ms | au plus clair',pire,'| se replie',ferme)
        if pire>max(cl,nue[1])+45 and len(blanches)<3: print('      ',[x[:3] for x in (v+f_)[::max(1,len(v+f_)//30)]])
    T=sorted(x for x in temps if x is not None); dire('COMPTE réouvertures',n,'| couleur de départ',ouverte,'| écart au plus',max(ecarts or [0]),'| blanches',len(blanches),blanches,'| sans réponse',ratees,'| de sa couleur en, médiane',T and T[len(T)//2],'au plus',T and T[-1])
    verifier('au moins vingt réouvertures',n>=20,n); verifier('toujours rouverte, toujours repliée',not ratees,ratees); verifier('même couleur à chaque réouverture',ecarts and max(ecarts)<=6,ecarts); verifier('jamais blanche en passant',not blanches,blanches)
    fermer([w]+fen(t='Character Map')); u.SetCursorPos(*milieu); verifier('plus rien dessous : elle revient',attendre(lambda: haute()>=30,8) is not None); time.sleep(1.5); c=ligne(); photo('film-9-bureau'); verifier('de la même couleur qu\'au départ',ecart(c[0],bureau_[0])<=6,(bureau_,c))
    r=commande('--quitter'); verifier('fermée, Windows est là',r[0]==0 and attendre(explorateur_la,15) is not None,r); journal(12)
if ETAPE=='lent':
    # Un PC surchargé : la fermeture dit-elle vrai, et qui reste-t-il ?
    v=[]; d0=time.time(); limite=int(sys.argv[4])-120; dire('cœurs',os.cpu_count())
    qui=lambda: ps1("(Get-CimInstance Win32_Process -Filter \"Name='Barre.exe'\" | % { \"$($_.ProcessId) $($_.CommandLine -replace '^.*?Barre.exe\"?','' -replace '--donnees.*','')\" }) -join ' ; '").strip()
    n=0
    while time.time()-d0<limite:
        n+=1; ecrire_ini(Remplacer=1); lancer()
        if prise(60) is None: dire(n,'pas prise'); propre(); continue
        time.sleep(2); c=[S.Popen([sys.executable,'-c','while 1: pass'],**RIEN) for _ in range(os.cpu_count()*(8 if n%2 else 20))]; time.sleep(1)
        r=commande('--quitter'); la=(bool(barre_windows()),bool(u.GetShellWindow()) and not bureau_a_nous()); reste=nos(); [x.kill() for x in c]; q=qui() if reste else ''
        v.append((r[0],r[1],la)); dire(n,'charge 8' if n%2 else 'charge 20','réponse',r,'barre et bureau de Windows là',la,'reste',reste,'|',q)
        if r[0]!=0: journal(8); t=attendre(lambda: not nos(),45); dire('   plus rien de nous après',t)
        remise(); time.sleep(3)
    T=sorted(x[1] for x in v); mal=[x for x in v if x[0]!=0]; sans=[x for x in v if x[2]!=(True,True)]
    dire('COMPTE fermetures',len(v),'| réponse 1 :',len(mal),mal,'| sans barre ou sans bureau de Windows à la réponse :',len(sans),sans,'| médiane',T and T[len(T)//2],'au plus',T and T[-1])
    verifier('la fermeture dit vrai, même surchargé',v and not mal,len(mal)); verifier('Windows est là à la réponse',v and not [x for x in sans if x[0]==0],sans)
if ETAPE=='stagne':
    # Un disque lent : la copie ne lit ni n'écrit plus rien pendant 25 secondes, et le bureau ne répond pas. Elle doit finir quand même.
    import filecmp
    SRC=r'C:\source'; BUR=os.path.join(os.environ['USERPROFILE'],'Desktop'); os.makedirs(SRC,exist_ok=True); GROS=[f'gros {i}.bin' for i in range(3)]
    for x in GROS:
        with open(os.path.join(SRC,x),'wb') as f:
            for _ in range(20): f.write(os.urandom(1<<20)*32)
    for n in range(0 if '-b' in sys.argv[3] else 6):
        nom=('--rendre','barre arrêtée net','rien')[n%3]; titre(f'Stagne {n}, {nom}')
        for x in GROS:
            try: os.remove(os.path.join(BUR,x))
            except OSError: pass
        ecrire_ini(Remplacer=1); lancer()
        if not verifier(f'stagne {n} : la place est prise',prise(60)): propre(); continue
        time.sleep(3); p=notre_bureau(); vu=None; h=k.OpenProcess(0x1F0FFF,False,p); io0=io_(h)
        for _ in range(3):
            sans_accueil(); ps1("Set-Clipboard -Path "+','.join("'"+os.path.join(SRC,x)+"'" for x in GROS)); f=u.GetShellWindow(); u.SetForegroundWindow(f); time.sleep(.5); touche(0x11,0x56); vu=attendre(lambda: os.path.exists(os.path.join(BUR,GROS[0])),10,.005)
            if vu is not None: break
        attendre(lambda: os.path.getsize(os.path.join(BUR,GROS[0]))>0,5,.005); nt.NtSuspendProcess(h); d=time.time(); dire('octets',io_(h)-io0,'arrêtée à',[os.path.exists(os.path.join(BUR,x)) for x in GROS],'fenêtres',[(classe(f),bool(u.IsWindowVisible(H(f)))) for f in fenetres() if pid_de(f)==p and classe(f)=='OperationStatusWindow'])
        if n%3==0: dire(commande('--rendre'))
        if n%3==1: tuer(principale()[1])
        time.sleep(max(0,25-(time.time()-d))); vivant=any(x['pid']==p for x in processus()); nt.NtResumeProcess(h); dire('elle reprend',vivant); fini=attendre(lambda: all(os.path.exists(os.path.join(BUR,x)) for x in GROS) and repond_(f),90,.3) if n%3==2 else attendre(lambda: not any(x['pid']==p for x in processus()),120,.3)
        time.sleep(3); tout=[x for x in GROS if os.path.exists(os.path.join(BUR,x)) and filecmp.cmp(os.path.join(SRC,x),os.path.join(BUR,x),False)]
        verifier(f'stagne {n}, {nom} : la copie est entière',tout==GROS,(vivant,fini,tout)); t=attendre(lambda: u.GetShellWindow() and (barre_windows() or bureau_a_nous()),40); resume('ensuite'); verifier(f'stagne {n}, {nom} : un bureau et une barre',t is not None,t); journal(10); propre()
    # La même chose quand la copie, prise dans un dossier, a son propre fil : tous ses fils arrêtés 3,5 s (6 à 9), puis seulement celui qui copie, 15 s (10 à 13), comme avec un disque lent.
    from ctypes import byref
    class TE(C.Structure): _fields_=[('s',W.DWORD),('u',W.DWORD),('t',W.DWORD),('p',W.DWORD),('b',W.LONG),('d',W.LONG),('f',W.DWORD)]
    def fils_de(p):
        s=k.CreateToolhelp32Snapshot(4,0); x=TE(); x.s=C.sizeof(TE); r=set(); b=k.Thread32First(C.c_void_p(s),byref(x))
        while b:
            if x.p==p: r.add(x.t)
            b=k.Thread32Next(C.c_void_p(s),byref(x))
        k.CloseHandle(C.c_void_p(s)); return r
    k.CreateToolhelp32Snapshot.restype=C.c_void_p; k.OpenThread.restype=C.c_void_p
    for n in range(6,14):
        nom=('--rendre','--quitter')[n%2]; titre(f'Stagne {n}, dossier, {nom}')
        for x in GROS:
            try: os.remove(os.path.join(BUR,x))
            except OSError: pass
        ecrire_ini(Remplacer=1); lancer()
        if not verifier(f'stagne {n} : la place est prise',prise(60)): propre(); continue
        time.sleep(3); p=notre_bureau(); f=u.GetShellWindow(); vu=None
        for _ in range(3):
            fermer(fen('CabinetWClass')); time.sleep(.5); sans_accueil(); S.Popen(['explorer.exe',SRC],**RIEN); attendre(lambda: fen('CabinetWClass'),30); time.sleep(3); c=fen('CabinetWClass')
            if not c: continue
            u.SetForegroundWindow(H(c[0])); time.sleep(.6); touche(0x11,0x41); time.sleep(.4); touche(0x11,0x43); time.sleep(1); u.keybd_event(0xE8,0,0,0); u.keybd_event(0xE8,0,2,0); u.SetForegroundWindow(f); time.sleep(1); avant_=fils_de(p); touche(0x11,0x56); vu=attendre(lambda: os.path.exists(os.path.join(BUR,GROS[0])),10,.002)
            if vu is not None: break
        # Tous ceux nés avec la copie, et ceux d'avant qu'elle a pu réveiller, sauf le fil principal.
        i_=u.GetWindowThreadProcessId(H(f),None); v=[(x,k.OpenThread(0x42,False,x)) for x in fils_de(p) if x!=i_]; v=[(x,h) for x,h in v if x not in avant_ and h]; duree=3.5
        if n>=10:
            def noyau(h):
                a=[W.FILETIME() for _ in range(4)]; k.GetThreadTimes(C.c_void_p(h),*[byref(x) for x in a]); return a[2].dwLowDateTime+(a[2].dwHighDateTime<<32)
            v=sorted(v,key=lambda x:noyau(x[1]))[-1:]; duree=15
        [k.SuspendThread(C.c_void_p(h)) for x,h in v]; poids=lambda: [os.path.getsize(os.path.join(BUR,x)) if os.path.exists(os.path.join(BUR,x)) else -1 for x in GROS]; time.sleep(.1); la_=poids(); dire('fils arrêtés',len(v),'sur',len(fils_de(p)),[os.path.exists(os.path.join(BUR,x)) for x in GROS]); fermer(fen('CabinetWClass'))
        S.Popen([BARRE,nom,'--donnees',D],**RIEN); d=time.time(); t=attendre(lambda: not u.IsWindow(H(f)),7,.02); time.sleep(max(0,duree-(time.time()-d))); vivant=any(x['pid']==p for x in processus()); dire('vraiment à l\'arrêt',poids()==la_,la_,'fenêtres',[classe(x) for x in fenetres() if pid_de(x)==p and u.IsWindowVisible(H(x))]); [k.ResumeThread(C.c_void_p(h)) for x,h in v]; dire('notre bureau fermé en',t,f'encore là après {duree} s',vivant)
        fini=attendre(lambda: not any(x['pid']==p for x in processus()),120,.3); time.sleep(1); tout=[x for x in GROS if os.path.exists(os.path.join(BUR,x)) and filecmp.cmp(os.path.join(SRC,x),os.path.join(BUR,x),False)]
        verifier(f'stagne {n}, dossier, {nom} : la copie est entière',tout==GROS,(vivant,fini,tout)); t=attendre(explorateur_la,30); verifier(f'stagne {n} : l\'Explorateur est là',t is not None,t); journal(8); propre()
    # Sans copie, rien ne le retient.
    v=[]
    for n in range(6):
        ecrire_ini(Remplacer=1); lancer(); prise(60); time.sleep(2); p=notre_bureau(); r=commande('--quitter'); v.append((r,p and any(x['pid']==p for x in processus()))); propre()
    verifier('sans copie, tout se ferme vite',all(r[0]==0 and r[1]<7 and not x for r,x in v),v)
if ETAPE=='rendreb':
    ORDRE=sys.argv[3].split('-')[1]; limite=time.time()+int(sys.argv[4])-90; noirs=[]; faits=0; rates=0; PAS=(0,.03,.08,.15,.25,.4,.6,.9,1.3,1.8,2.4,3); FIGE=(0,.4,0,1.2,0,2.5,0,4)
    def parti():
        try: return any('interface' in x for x in notes())
        except OSError: return False
    for n in range(200):
        if time.time()>limite: break
        delai,gel=PAS[n%12],FIGE[(n//3)%8]; ecrire_ini(Remplacer=1); p=pid_de(barre_windows()); lancer(); t=attendre(parti,45,.004)
        if t is None: rates+=1; dire(n,'pas de départ',notes()); journal(5); propre(); continue
        h=None
        if gel: h=k.OpenProcess(0x1F0FFF,False,p); nt.NtSuspendProcess(h); __import__('threading').Timer(gel,lambda h=h: nt.NtResumeProcess(h)).start()
        time.sleep(delai); d=time.time(); avant=(bool(barre_windows()),classe(u.GetShellWindow()) if u.GetShellWindow() else None,bureau_a_nous())
        if ORDRE=='rendre': r=commande('--rendre')
        elif ORDRE=='quitter': r=commande('--quitter')
        else: u.PostMessageW(principale()[0],0x10,0,0); r=None
        faits+=1; t=attendre(lambda: explorateur_la() and pid_de(barre_windows())!=p or time.time()-d>12 and explorateur_la(),25,.05); bon=t is not None and stable(4)
        dire(n,ORDRE,'à',delai,'gelé',gel,avant,'| rendu',r,'| revenu',t,'| tient',bon,'| même programme',bool(barre_windows()) and pid_de(barre_windows())==p)
        if not bon:
            tard=attendre(explorateur_la,15); noirs.append((n,delai,gel,tard)); photo(f'noir-{n}') if len(noirs)<4 else None; resume('NOIR'); journal(8)
        if fen('CabinetWClass'): noirs.append((n,'un dossier s\'est ouvert'))
        propre()
    dire('COMPTE',ORDRE,faits,'| sans départ',rates,'| sans bureau ni barre',len(noirs),noirs); verifier(f'{ORDRE} pendant le départ : jamais d\'écran noir',faits>=40 and not noirs,(faits,noirs[:12]))
if ETAPE=='finsession':
    for quoi,l,q in (('le Gestionnaire de redémarrage',1,False),('un arrêt annulé',0,True),('une fermeture de session annulée',-0x80000000,True)):
        titre(quoi); ecrire_ini(Remplacer=1); lancer(); t=prise(60)
        if not verifier(quoi+' : la place est prise',t): propre(); continue
        time.sleep(3); f,p=principale(); a=msg(f,0x11,0,l); b=msg(f,0x16,1,l,8000); dire('réponses',a,b); photo('fin-'+quoi.split()[1])
        t=attendre(lambda: explorateur_la() or bureau_a_nous() and principale()[1]==p and commande('--etat')[0]==2,45,.2); time.sleep(6); resume('ensuite'); verifier(quoi+' : un bureau et une barre',explorateur_la() or u.GetShellWindow() and commande('--etat')[0] in(1,2),f'{t} s')
        if q: t=attendre(bureau_a_nous,60); verifier(quoi+' : la place est reprise',t is not None,t); r=commande('--rendre'); verifier(quoi+' : --rendre marche encore',r[0]==0 and explorateur_la(),r)
        else: verifier(quoi+' : la barre s\'est fermée',attendre(lambda: not [x for x in nos() if not remet(x[0])],20) is not None,nos())
        journal(9); propre()
    titre('Le vrai Gestionnaire de redémarrage'); ecrire_ini(Remplacer=1); lancer(); prise(60); time.sleep(3); rm=C.WinDLL('rstrtmgr'); s_=W.DWORD(); cle=C.create_unicode_buffer(64)
    dire('session',rm.RmStartSession(C.byref(s_),0,cle)); fs=(C.c_wchar_p*1)(BARRE); dire('fichier',rm.RmRegisterResources(s_,1,fs,0,None,0,None)); d=time.time(); r=rm.RmShutdown(s_,0,None); dire('sans forcer',r); r and dire('en forçant',rm.RmShutdown(s_,1,None)); dire('fermeture',r,round(time.time()-d,1),'s, restent',nos()); t=attendre(explorateur_la,30); time.sleep(4); resume('ensuite'); verifier('fermée par Windows pour une mise à jour : son bureau et sa barre sont là',t is not None and explorateur_la(),t); rm.RmEndSession(s_); journal(9); propre()
if ETAPE=='chutes':
    ecrire_ini(Remplacer=1); lancer(); n=0; d=time.time(); v=[]; der=time.time()
    while time.time()-d<int(sys.argv[4])-140:
        if bureau_a_nous(): time.sleep(.7); p=notre_bureau(); h=k.OpenProcess(1,False,p) if p else None; h and k.TerminateProcess(h,0xC0000005); n+=1; v.append(round(time.time()-d)); der=time.time(); attendre(lambda: notre_bureau()!=p,5)
        fen('CabinetWClass') and (dire('dossier ouvert tout seul'),fermer(fen('CabinetWClass')))
        if time.time()-der>110: break
        time.sleep(.1)
    dire('COMPTE bureaux arrêtés',n,'à',v); journal(25); resume('à la fin'); verifier('un bureau qui plante toujours : la barre y renonce',3<=n<=5,(n,v)); verifier('... et celui de Windows est là',explorateur_la() or barre_windows() and not bureau_a_nous(),commande('--etat')); propre()
    titre('Bureau arrêté pendant le départ'); ecrire_ini(Remplacer=1); lancer(); attendre(lambda: any('interface' in x for x in notes()),45,.004); b=bureaux(); [tuer(x[1]) for x in b]; dire('arrêtés',b); time.sleep(25); resume('ensuite'); verifier('bureau arrêté pendant le départ : il y en a un',bureau_a_nous() or explorateur_la()); journal(8); propre()
if ETAPE=='orphelin':
    k.OpenThread.restype=C.c_void_p
    for n in range(4) if '-' not in sys.argv[3] else range(4,8):
        titre(f'Orphelin {n}'); ecrire_ini(Remplacer=1); lancer(); attendre(bureaux if n in(2,3) else lambda: any('interface' in x for x in notes()),45,.002); f=u.GetShellWindow(); p=pid_de(f); i=u.GetWindowThreadProcessId(f,None); h=k.OpenThread(2,False,i); dire('son bureau arrêté net',p,i,k.SuspendThread(C.c_void_p(h)))
        # Sa barre disparaît, son bureau reste : Windows refuse alors le nôtre.
        if n>3: b=barre_windows(); j=u.GetWindowThreadProcessId(b,None); fil_=k.OpenThread(1,False,j); dire('sa barre enlevée',j!=i and k.TerminateThread(C.c_void_p(fil_),0),bool(barre_windows()),classe(u.GetShellWindow()))
        vus=set(); dossiers=0; d=time.time(); v=[]
        while time.time()-d<75:
            x=('nôtre' if bureau_a_nous() else 'Windows' if u.GetShellWindow() else 'aucun',bool(barre_windows()),len(bureaux()),len(fen('CabinetWClass')))
            if not v or v[-1][1:]!=x: v.append((round(time.time()-d,1),*x))
            vus|={y['pid'] for y in des('explorer.exe')}; dossiers=max(dossiers,x[3]); time.sleep(.15)
        dire(v); resume('au bout'); b=[x for x in bureaux() if x[0]!=u.GetShellWindow()]; verifier(f'orphelin {n} : un bureau et une barre',bureau_a_nous() or explorateur_la() or n in(2,3) and u.GetShellWindow() and commande('--etat')[0] in(1,2),commande('--etat')); verifier(f'orphelin {n} : aucun dossier ouvert',not dossiers,dossiers); verifier(f'orphelin {n} : pas de second bureau à nous',not b,b); verifier(f'orphelin {n} : pas d\'Explorateurs à la chaîne',len(vus)<=3,len(vus)); journal(14); photo(f'orphelin-{n}'); propre()
if ETAPE=='agrandie':
    titre('Une fenêtre agrandie, réduite puis remise'); une_prise('agrandie'); u.IsZoomed.argtypes=[H]
    S.Popen(['notepad.exe'],**RIEN); S.Popen(['conhost.exe','cmd.exe'],creationflags=16); time.sleep(7)
    v=fen('Notepad')[:1]+fen('ConsoleWindowClass')[:1]; dire('fenêtres',[(hex(f),classe(f)) for f in v]); verifier('deux fenêtres',len(v)==2)
    for f in v: u.ShowWindow(H(f),3)
    time.sleep(1); etat=lambda: [('réduite' if u.IsIconic(H(f)) else '')+('agrandie' if u.IsZoomed(H(f)) else '') for f in v]
    for quoi,va,vient in (('Windows + D',(0x5B,0x44),(0x5B,0x44)),('Windows + M, puis Maj',(0x5B,0x4D),(0x5B,0x10,0x4D)),('Windows + Origine',(0x5B,0x24),(0x5B,0x24))):
        u.keybd_event(0xE8,0,0,0); u.keybd_event(0xE8,0,2,0); u.SetForegroundWindow(H(v[0])); time.sleep(.6); dev=u.GetForegroundWindow(); a=etat(); touche(*va); time.sleep(1.5); b=etat(); touche(*vient); time.sleep(1.5); c=etat()
        verifier(quoi+' : agrandies avant, agrandies après',a==c==['agrandie']*2 and 'réduite' in ''.join(b),(a,b,c)); dire('devant',texte(dev),'->',texte(u.GetForegroundWindow()))
    photo('fin'); [u.PostMessageW(f,0x10,0,0) for f in v]; time.sleep(1); propre()
if ETAPE=='sonde':
    import glob
    os.environ['_NT_SYMBOL_PATH']=r'srv*C:\sym*https://msdl.microsoft.com/download/symbols'
    CDB=[x for a_ in (('arm64','x64') if os.environ.get('PROCESSOR_ARCHITECTURE','').upper()=='ARM64' or 'ARM' in os.environ.get('PROCESSOR_IDENTIFIER','').upper() else ('x64',)) for x in glob.glob(rf'C:\Program Files (x86)\Windows Kits\10\Debuggers\{a_}\cdb.exe')]; dire('cdb',CDB)
    def piles(p,nom):
        if not CDB: return
        r=S.run([CDB[0],'-pv','-p',str(p),'-lines','-c','.lines -d;~*k 40;qd'],capture_output=True,timeout=170); open(os.path.join(SORTIE,'piles-'+nom+'.txt'),'wb').write(r.stdout); dire('piles',nom,len(r.stdout))
    def repond(f,ms=300): return bool(u.SendMessageTimeoutW(H(f),0,0,0,2,ms,None))
    SRC=r'C:\source'; BUR=os.path.join(os.environ['USERPROFILE'],'Desktop'); os.makedirs(SRC,exist_ok=True); GROS=[f'gros {i}.bin' for i in range(4)]
    for g_ in GROS:
        with open(os.path.join(SRC,g_),'wb') as f:
            for _ in range(20): f.write(os.urandom(1<<20)*64)
    open(os.path.join(SRC,'conflit.txt'),'w').write('le neuf')
    def coller(noms): ps1("Set-Clipboard -Path "+','.join("'"+os.path.join(SRC,x)+"'" for x in noms)); f=u.GetShellWindow(); u.SetForegroundWindow(f); time.sleep(.5); touche(0x11,0x56)
    encore=lambda p: any(x['pid']==p for x in processus())
    u.GetWindow.restype=H; u.GetWindow.argtypes=[H,W.UINT]
    def vues(p): return [(hex(f),classe(f),texte(f)[:40],bool(u.IsWindowVisible(H(f))),hex(u.GetWindow(H(f),4) or 0),u.GetWindowThreadProcessId(H(f),None)) for f in fenetres() if pid_de(f)==p]
    titre('Chauffe'); une_prise('chauffe'); time.sleep(3); piles(notre_bureau(),'chauffe'); propre()
    if '-' in sys.argv[3]:
        # Les copies que fait vraiment une personne : depuis notre bureau, depuis un dossier ouvert, avec l'objet de Windows ou une simple liste.
        def suivre(quoi,p,f):
            d=time.time(); v=None; n=0; muet=0
            while time.time()-d<45:
                x=repond(f)
                if not x: muet+=1
                if x!=v: v=x; dire(quoi,round(time.time()-d,2),'répond' if x else 'ne répond pas',len(os.listdir(BUR)),[y[1:3] for y in vues(p) if y[1]=='OperationStatusWindow'])
                if n==0 and time.time()-d>1.5: piles(p,quoi); n=1
                time.sleep(.1)
            dire('COMPTE',quoi,'muet',muet,os.listdir(BUR))
        titre('Depuis notre bureau'); [__import__('shutil').copyfile(os.path.join(SRC,g_),os.path.join(BUR,g_)) for g_ in GROS]; une_prise('bureau'); time.sleep(4); p=notre_bureau(); f=u.GetShellWindow(); u.SetForegroundWindow(f); time.sleep(.5); touche(0x11,0x41); time.sleep(.3); touche(0x11,0x43); time.sleep(1); touche(0x11,0x56); suivre('bureau',p,f); propre()
        for x in os.listdir(BUR):
            if 'gros' in x: os.remove(os.path.join(BUR,x))
        titre('Depuis un dossier ouvert'); une_prise('dossier'); time.sleep(4); p=notre_bureau(); f=u.GetShellWindow(); S.Popen(['explorer.exe',SRC],**RIEN); attendre(lambda: fen('CabinetWClass'),30); time.sleep(3); c=fen('CabinetWClass'); dire('dossier',c)
        if c: u.SetForegroundWindow(H(c[0])); time.sleep(.6); touche(0x11,0x41); time.sleep(.4); touche(0x11,0x43); time.sleep(1); u.SetForegroundWindow(f); time.sleep(.6); dire('devant',classe(u.GetForegroundWindow())); touche(0x11,0x56); suivre('dossier',p,f); fermer(c)
        propre(); raise SystemExit
    titre('Il tarde à partir'); une_prise('tarde'); time.sleep(4); p=notre_bureau(); commande('--rendre'); time.sleep(2); dire('encore là après 2 s',encore(p)); encore(p) and piles(p,'tarde'); dire('parti',attendre(lambda: not encore(p),60)); journal(6); propre()
    titre('Question'); open(os.path.join(BUR,'conflit.txt'),'w').write('l\'ancien'); une_prise('question'); time.sleep(3); p=notre_bureau(); coller(['conflit.txt']); attendre(lambda: any(x[1]=='OperationStatusWindow' and x[3] for x in vues(p)),20); time.sleep(1); dire('bureau',hex(u.GetShellWindow())); [dire('  ',x) for x in vues(p)]; piles(p,'question-avant')
    S.Popen([BARRE,'--rendre','--donnees',D],**RIEN); d=time.time(); v=None; pile=False
    while time.time()-d<6:
        x=[y for y in vues(p) if y[1]!='IME']
        if x!=v: v=x; dire(round(time.time()-d,2),[y[1:5] for y in v][:8])
        if not pile and u.GetShellWindow()==None: pile=True
        time.sleep(.02)
    dire('encore là',encore(p)); encore(p) and piles(p,'question-apres'); journal(8); propre()
    titre('Grosse copie'); os.remove(os.path.join(BUR,'conflit.txt')); une_prise('copie'); time.sleep(3); p=notre_bureau(); f=u.GetShellWindow(); coller(GROS); d=time.time(); v=None; n=0
    while time.time()-d<60:
        x=repond(f)
        if x!=v: v=x; dire(round(time.time()-d,2),'répond' if x else 'ne répond pas',[os.path.getsize(os.path.join(BUR,g_))>>20 for g_ in GROS if os.path.exists(os.path.join(BUR,g_))])
        if not x and n<2: time.sleep(1); (not repond(f)) and (piles(p,f'copie-{n}')); n+=1
        time.sleep(.05)
    journal(8); propre()
titre('Fin'); commande('--quitter'); attendre(explorateur_la,15); time.sleep(3); verifier('Windows est comme au départ',explorateur_la() and travail()==depart_travail,(travail(),depart_travail)); d=time.time(); attendre(lambda: reglages_windows()==avant_registre,25); dire(f'réglages relus après {time.time()-d:.1f} s'); r=reglages_windows(); ETAPE=='ecrans' and [v.__setitem__(2,v[2] and v[2][:48]) for v in (avant_registre,r)]; verifier('réglages de Windows inchangés',r==avant_registre,(avant_registre,r)); photo(ETAPE+'-99-fin'); explorateurs(); journal(80); dire('PLANTAGES',ps1("Get-WinEvent -FilterHashtable @{LogName='Application';ProviderName='Application Error','Windows Error Reporting','Application Hang','Microsoft-Windows-Winlogon'} -MaxEvents 12 -ErrorAction SilentlyContinue | ForEach-Object { $_.TimeCreated.ToString('HH:mm:ss')+' '+$_.Id+' '+(($_.Message -replace '\\s+',' ')+(' '*330)).Substring(0,330).Trim() }"))
print('\n===== BILAN',ETAPE); print(sum(o for o,_ in BILAN),'réussis,',sum(not o for o,_ in BILAN),'ratés'); [print('   raté :',q) for o,q in BILAN if not o]

if ETAPE=='servi':
    c=[x for x in glob.glob(r'C:\Program Files (x86)\Windows Kits\10\Debuggers\*\cdb.exe') if ('\\arm64\\' if 'arm' in os.environ.get('M','') else '\\x64\\') in x]; print('IMAGES',restes,c,flush=True)
    for i,v in enumerate(restes[:2]):
        with open(os.path.join(sys.argv[1],f'pile{i}.txt'),'w') as f:
            try: c and S.run([c[0],'-z',v,'-y',r'srv*C:\symboles*https://msdl.microsoft.com/download/symbols','-c','~*kn 40; q'],stdin=S.DEVNULL,stdout=f,stderr=f,timeout=170)
            except S.TimeoutExpired: print('pile : trop long')
if ETAPE=='retours':
    import glob
    v=sorted(glob.glob(r'C:\images\*.dmp'),key=os.path.getmtime); c=[x for x in glob.glob(r'C:\Program Files (x86)\Windows Kits\10\Debuggers\*\cdb.exe') if ('\\arm64\\' if 'arm' in os.environ.get('M','') else '\\x64\\') in x]
    print('IMAGES',len(v),c,flush=True)
    if v and c:
        with open(os.path.join(sys.argv[1],'pile.txt'),'w') as f:
            try: S.run([c[0],'-z',v[0],'-y',r'srv*C:\symboles*https://msdl.microsoft.com/download/symbols','-c','!analyze -v; .ecxr; kn 60; q'],stdin=S.DEVNULL,stdout=f,stderr=f,timeout=190)
            except S.TimeoutExpired: print('pile : trop long')
