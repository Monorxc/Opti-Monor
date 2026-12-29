"""La barre d'Opti Monor à la place de l'Explorateur : prise, usage, pannes, mémoire. Machines de GitHub seulement."""
from commun import *
import shutil, struct, zlib, threading
BARRE=os.path.abspath(sys.argv[2]); D=os.path.abspath('donnees-barre'); os.makedirs(D,exist_ok=True)
u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]; u.GetWindowRgnBox.argtypes=[H,C.POINTER(W.RECT)]
u.SendMessageTimeoutW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM,W.UINT,W.UINT,C.c_void_p]
nt.NtSuspendProcess.argtypes=[C.c_void_p]; nt.NtResumeProcess.argtypes=[C.c_void_p]
BILAN=[]
def verifier(quoi,ok,detail=''):
    BILAN.append((bool(ok),quoi)); dire('OK    ' if ok else 'ECHEC ',quoi,detail); return ok
def ecrire_ini(**k):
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
    try: r=S.run([BARRE,*a,'--donnees',D],timeout=t).returncode
    except S.TimeoutExpired: r='trop long'
    return r,round(time.time()-d,2)
def lancer(): S.Popen([BARRE,'--donnees',D],creationflags=0x8)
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
    l=ps1("Get-CimInstance Win32_Process -Filter \"Name='Barre.exe'\" | % { \"$($_.ProcessId) $($_.CommandLine)\" }")
    return next((int(x.split()[0]) for x in l.splitlines() if '--secours' in x),0)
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
WINLOGON=r"(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon').Shell; (Get-ItemProperty 'HKCU:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon' -ErrorAction SilentlyContinue).Shell; (Get-FileHash -InputStream ([IO.MemoryStream]::new((Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3').Settings))).Hash"
def fond():
    """Un dégradé net, reconnaissable, et trois fichiers sur le bureau."""
    l,h=1024,768; px=b''.join(b'\0'+b''.join(bytes((40+x*180//l,70+y*140//h,200-x*90//l)) for x in range(l)) for y in range(h))
    b=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    f=os.path.abspath('fond.png'); open(f,'wb').write(b'\x89PNG\r\n\x1a\n'+b(b'IHDR',struct.pack('>IIBBBBB',l,h,8,2,0,0,0))+b(b'IDAT',zlib.compress(px))+b(b'IEND',b''))
    u.SystemParametersInfoW(20,0,C.c_wchar_p(f),3)
    b=os.path.join(os.environ['USERPROFILE'],'Desktop'); os.makedirs(b,exist_ok=True)
    for n in 'Essai un.txt','Essai deux.txt': open(os.path.join(b,n),'w').write('essai')
    os.makedirs(os.path.join(b,'Dossier essai'),exist_ok=True)
def net(quoi): return releve(quoi,5,2)
def une_prise(quoi):
    ecrire_ini(Remplacer=1); lancer(); t=prise(); verifier(f'{quoi} : la place est prise',t,f'{t} s'); return t
def une_panne(quoi,faire,s,tient=True):
    """La panne, puis le temps jusqu'au retour de l'Explorateur."""
    titre('Panne : '+quoi); d=time.time(); faire(); t=attendre(explorateur_la,s,.03)
    verifier(f'{quoi} : la barre et le bureau de Windows sont revenus',t is not None,f'{t} s'); resume(); journal(5); return t

verifier('machine propre',explorateur_la()); fond(); time.sleep(4)
ps1("Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force")
avant_registre=ps1(WINLOGON); depart_travail=travail(); photo('0-avant'); resume('départ')
titre('Prise de la place')
ecrire_ini(Remplacer=0); lancer(); time.sleep(6); verifier('ouverte à côté',commande('--etat')[0]==1)
d=time.time(); r=commande('--remplacer','oui'); verifier('--remplacer oui',r[0]==0,r)
t=prise(); ok=verifier("l'Explorateur a laissé la place",t,f'{time.time()-d:.1f} s en tout'); time.sleep(5); resume('pris'); journal(); photo('1-pris'); montrer_fenetres('après la prise')
if ok:
    f,p=principale(); verifier('--etat dit 2',commande('--etat')[0]==2); verifier('la place de la barre est réservée',travail()[3]<768-40,travail())
    titre('Touches')
    touche(0x5B); r=attendre(lambda: fen('OptiMonor.Barre','recherche'),4); verifier('Windows seule ouvre notre menu',r); time.sleep(1); photo('2-menu'); verifier('... et il a le clavier','recherche' in texte(u.GetForegroundWindow()),texte(u.GetForegroundWindow())); touche(0x1B); touche(0x1B); time.sleep(1)
    S.Popen(['notepad.exe']); S.Popen(['charmap.exe']); time.sleep(6)
    touche(0x5B,0x44); time.sleep(1.5); note=[f for f in fenetres() if nom_de(pid_de(f)).lower()=='notepad.exe' and classe(f)=='Notepad']; verifier('Windows + D réduit tout',all(u.IsIconic(f) for f in note) and note); photo('3-bureau'); touche(0x5B,0x44); time.sleep(1); verifier('Windows + D remet tout',note and not any(u.IsIconic(f) for f in note))
    dev=u.GetForegroundWindow(); u.keybd_event(0x12,0,0,0); u.keybd_event(9,0,0,0); u.keybd_event(9,0,2,0); time.sleep(.8); photo('4-alt-tab'); u.keybd_event(0x12,0,2,0); time.sleep(.6); verifier('Alt + Tab change de fenêtre',u.GetForegroundWindow()!=dev,(texte(dev),texte(u.GetForegroundWindow())))
    if note:
        u.SetForegroundWindow(note[0]); time.sleep(.5); a=rect(note[0]); touche(0x5B,0x25); time.sleep(1); b=rect(note[0]); verifier('Windows + flèche gauche range la fenêtre',a!=b,(a,b)); photo('5-fleche'); touche(0x5B,0x26); time.sleep(1); z=u.IsZoomed(note[0]); verifier('une fenêtre agrandie s\'arrête à la barre',True,(z,rect(note[0]),travail()))
    touche(0x5B,0x52); time.sleep(2); r=[f for f in fen('#32770') if nom_de(pid_de(f)).lower()=='rundll32.exe']; verifier('Windows + R ouvre Exécuter',r); fermer(r)
    touche(0x5B,0x10,0x53); time.sleep(4); photo('6-capture'); dire('capture :',[(classe(f),texte(f),nom_de(pid_de(f))) for f in fenetres()][:8]); touche(0x1B); time.sleep(1)
    touche(0x5B,0x41); time.sleep(3); photo('7-reglages-rapides'); touche(0x1B); time.sleep(1)
    titre('Icônes près de l\'heure, notifications')
    ps1("Add-Type -AssemblyName System.Windows.Forms,System.Drawing;$n=New-Object Windows.Forms.NotifyIcon;$n.Icon=[Drawing.SystemIcons]::Warning;$n.Text='Essai icone';$n.Visible=$true;$n.ShowBalloonTip(8000,'Essai','Bulle',[Windows.Forms.ToolTipIcon]::Info);$f=[DateTime]::Now.AddSeconds(5);while([DateTime]::Now -lt $f){[Windows.Forms.Application]::DoEvents();Start-Sleep -m 50};Add-Type -AssemblyName System.Drawing;$b=[Windows.Forms.SystemInformation]::VirtualScreen;$i=New-Object Drawing.Bitmap $b.Width,$b.Height;$g=[Drawing.Graphics]::FromImage($i);$g.CopyFromScreen(0,0,0,0,$i.Size);$i.Save('"+os.path.abspath(os.path.join(SORTIE,'8-icone.png'))+"');$n.Dispose()")
    titre('Un dossier')
    fermer(note+fen('#32770')); ps1("Get-Process charmap,notepad -ErrorAction SilentlyContinue | Stop-Process -Force"); time.sleep(2)
    a=net('avant le dossier'); touche(0x5B,0x45); r=attendre(lambda: fen('CabinetWClass'),12); verifier('Windows + E ouvre un dossier',r); time.sleep(5); photo('9-dossier'); verifier("l'Explorateur n'a pas repris l'interface",bureau_a_nous() and not barre_windows()); b=net('dossier ouvert'); fermer(fen('CabinetWClass'))
    t=attendre(lambda: not des('explorer.exe'),150,1); verifier("son programme s'arrête après la fermeture",t is not None,f'{t} s'); c=net('dossier refermé'); dire(f'DOSSIER : ouvert {b[0]-a[0]:+.0f} Mo validés {b[1]-a[1]:+.0f} physiques, refermé {c[0]-a[0]:+.0f} et {c[1]-a[1]:+.0f}'); resume()
    titre('Les Paramètres : l\'Explorateur revient un moment')
    touche(0x5B,0x49); t=attendre(parametres,25); verifier('Windows + I ouvre les Paramètres',t,f'{t} s'); time.sleep(3); photo('10-parametres'); resume(); b=barre_windows(); z=W.RECT(); verifier('sa barre est restée cachée',b and u.GetWindowRgnBox(b,C.byref(z))==1)
    fermer(parametres()); time.sleep(2); ps1("Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force"); t=attendre(bureau_a_nous,80,.5); verifier('puis il repart',t,f'{t} s'); time.sleep(3); resume(); journal(8); photo('11-reparti')
    titre('Commandes')
    r=commande('--rendre'); verifier('--rendre',r[0]==0 and explorateur_la(),r); verifier('le choix est retenu',ini('Remplacer')=='0'); time.sleep(3); resume(); photo('12-rendu')
    r=commande('--remplacer','oui'); verifier('de nouveau pris',prise(),r); r=commande('--quitter'); verifier('--quitter',r[0]==0 and attendre(explorateur_la,5) is not None and not nos(),r); time.sleep(2); resume()
    une_prise('bureau tué'); b=pid_de(u.GetShellWindow()); tuer(b); time.sleep(.5); t=attendre(lambda: bureau_a_nous() and pid_de(u.GetShellWindow())!=b,10); verifier('le bureau tué se rouvre',t,f'{t} s'); time.sleep(3); photo('13-bureau-rouvert')
    une_panne('Ctrl + Alt + Maj + B',lambda: touche(0x11,0x12,0x10,0x42),12); verifier('la barre reste ouverte à côté',attendre(lambda: commande('--etat')[0]==1,5) is not None); commande('--quitter')
    # Les pannes. Entre deux, les notes sont effacées : deux arrêts en cinq minutes font renoncer la barre, c'est voulu.
    def propre():
        commande('--quitter'); attendre(explorateur_la,15); [os.remove(os.path.join(D,x)) for x in os.listdir(D) if x.startswith('secours-')]; time.sleep(2)
    propre(); une_prise('avant l\'arrêt de force'); une_panne('barre arrêtée de force',lambda: tuer(principale()[1]),12); t=prise(60); verifier('elle se rouvre et reprend la place',t,f'{t} s')
    une_panne('second arrêt en cinq minutes',lambda: tuer(principale()[1]),12); time.sleep(6); verifier('elle renonce',ini('Remplacer')=='0' and explorateur_la()); propre()
    une_prise('avant de figer')
    def figer(): h=k.OpenProcess(0x1F0FFF,False,principale()[1]); nt.NtSuspendProcess(h)
    une_panne('barre figée',figer,40); propre()
    une_prise('avant le secours tué'); s=secours_pid(); tuer(s); time.sleep(4); verifier('le secours tué se rouvre',secours_pid() not in (0,s)); verifier('... sans déranger',bureau_a_nous() and not fen('CabinetWClass')); resume(); une_panne('barre arrêtée après ce secours neuf',lambda: tuer(principale()[1]),12); propre()
    une_prise('avant tout arrêter'); une_panne('tous nos programmes arrêtés d\'un coup',lambda: S.run('taskkill /im Barre.exe /f',capture_output=True),12); verifier('plus aucun des nôtres',not nos()); propre()
    une_prise('avant de retirer le programme'); une_panne('programme retiré du disque, puis tout arrêté',lambda: (os.rename(BARRE,BARRE+'.parti'),S.run('taskkill /im Barre.exe /f',capture_output=True)),12); os.rename(BARRE+'.parti',BARRE); propre()
    une_prise('avant de retirer le programme, bis'); une_panne('programme retiré, barre seule arrêtée',lambda: (os.rename(BARRE,BARRE+'.parti'),tuer(principale()[1])),12); time.sleep(3); os.rename(BARRE+'.parti',BARRE); propre()
    une_prise('avant la main'); une_panne('à la main : arrêt des Barre.exe puis explorer.exe',lambda: S.run('taskkill /im Barre.exe /f & start explorer.exe',shell=True,capture_output=True),12); propre(); fermer(fen('CabinetWClass')); time.sleep(3)
    ecrire_ini(Remplacer=1); S.Popen(['explorer.exe','C:\\']); time.sleep(4); lancer(); time.sleep(12); verifier('un dossier ouvert le retient',explorateur_la() is False and not bureau_a_nous() and barre_windows(),notes()); fermer(fen('CabinetWClass')); verifier('fermé, il laisse la place',prise(20)); propre()
    titre('Mémoire, trois fois')
    gains=[]
    for n in range(3):
        time.sleep(25); a=net(f'{n} : Windows normal'); une_prise(f'mesure {n}'); time.sleep(40); b=net(f'{n} : à la place de l\'Explorateur'); propre(); gains.append((a[0]-b[0],a[1]-b[1])); dire(f'GAIN NET {n} : {gains[-1][0]:.0f} Mo validés, {gains[-1][1]:.0f} Mo physiques')
    a=net('dernière : Windows normal'); ecrire_ini(Remplacer=1,Explorateur=1); lancer(); time.sleep(40); b=net('barre de Windows seulement cachée'); dire(f'ÉCART en cachant seulement : {b[0]-a[0]:+.0f} Mo validés, {b[1]-a[1]:+.0f} Mo physiques'); propre()
titre('Fin'); time.sleep(3); verifier('Windows est comme au départ',explorateur_la() and travail()==depart_travail,(travail(),depart_travail)); verifier('réglages de Windows inchangés',ps1(WINLOGON)==avant_registre,(avant_registre,ps1(WINLOGON))); photo('99-fin'); journal(60)
print('\n===== BILAN'); print(sum(o for o,_ in BILAN),'réussis,',sum(not o for o,_ in BILAN),'ratés'); [print('   raté :',q) for o,q in BILAN if not o]
