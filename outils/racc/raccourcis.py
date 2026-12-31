"""Les raccourcis de Windows : qui les tient, et ce qui en reste sans l'Explorateur. Machines de GitHub seulement."""
from base import *
import struct
WIN,CT,AL,MA=8,2,1,4
NOMS={0x5B:'Win',0x11:'Ctrl',0x12:'Alt',0x10:'Maj'}
ETENDUES={0x5B,0x25,0x27,0x26,0x28,0x24,0x2C,0x2E,0x23,0x21,0x22}
# nom, touches tenues, touche, à presser ou non
def K(nom,m,vk,presser=True): return (nom,m,vk,presser)
L=[]
for c in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ': L.append(K('Win+'+c,WIN,ord(c),c not in 'L'))
L+=[K('Win+1',WIN,0x31),K('Win+0',WIN,0x30),K('Win+Maj+1',WIN|MA,0x31),K('Win+Ctrl+1',WIN|CT,0x31),K('Win+Alt+1',WIN|AL,0x31),K('Win+Ctrl+Maj+1',WIN|CT|MA,0x31,False)]
L+=[K('Win+.',WIN,0xBE),K('Win+;',WIN,0xBA),K('Win+,',WIN,0xBC),K('Win+/',WIN,0xBF),K('Win+plus',WIN,0xBB),K('Win+plus pavé',WIN,0x6B),K('Win+moins',WIN,0xBD),K('Win+moins pavé',WIN,0x6D),K('Win+Échap',WIN,0x1B),K('Win+²',WIN,0xDE)]
L+=[K('Win+Tab',WIN,9),K('Win+Maj+Tab',WIN|MA,9),K('Win+Espace',WIN,0x20),K('Win+Maj+Espace',WIN|MA,0x20),K('Win+Ctrl+Espace',WIN|CT,0x20),K('Win+Pause',WIN,0x13),K('Win+Origine',WIN,0x24),K('Win+Entrée',WIN,0xD),K('Win+F1',WIN,0x70),K('Win+Impr',WIN,0x2C)]
L+=[K('Win+gauche',WIN,0x25),K('Win+droite',WIN,0x27),K('Win+haut',WIN,0x26),K('Win+bas',WIN,0x28)]
L+=[K('Win+Maj+gauche',WIN|MA,0x25),K('Win+Maj+droite',WIN|MA,0x27),K('Win+Maj+haut',WIN|MA,0x26),K('Win+Maj+bas',WIN|MA,0x28),K('Win+Alt+haut',WIN|AL,0x26),K('Win+Alt+bas',WIN|AL,0x28),K('Win+Alt+gauche',WIN|AL,0x25),K('Win+Alt+droite',WIN|AL,0x27)]
L+=[K('Win+Ctrl+D',WIN|CT,0x44),K('Win+Ctrl+gauche',WIN|CT,0x25),K('Win+Ctrl+droite',WIN|CT,0x27),K('Win+Ctrl+F4',WIN|CT,0x73)]
L+=[K('Win+Maj+'+c,WIN|MA,ord(c)) for c in 'ACMRSTVN']
L+=[K('Win+Ctrl+'+c,WIN|CT,ord(c)) for c in 'CFNOQSVT']
L+=[K('Win+Alt+'+c,WIN|AL,ord(c),c not in 'B') for c in 'BDGHKRTM']
L+=[K('Win+Alt+Impr',WIN|AL,0x2C),K('Win+Alt+Entrée',WIN|AL,0xD),K('Win+Ctrl+Entrée',WIN|CT,0xD),K('Win+Maj+Entrée',WIN|MA,0xD),K('Win+Ctrl+Maj+B',WIN|CT|MA,0x42),K('Win+Maj+F23 (Copilot)',WIN|MA,0x86),K('Win+Ctrl+Alt+Maj (Office)',WIN|CT|AL|MA,0x5D)]
L+=[K('Impr',0,0x2C),K('Alt+Impr',AL,0x2C),K('Ctrl+Impr',CT,0x2C),K('Ctrl+Maj+Échap',CT|MA,0x1B),K('Alt+Échap',AL,0x1B),K('Alt+Maj+Échap',AL|MA,0x1B),K('Alt+Tab',AL,9),K('Ctrl+Alt+Tab',CT|AL,9),K('Alt+Espace',AL,0x20),K('Ctrl+Échap',CT,0x1B)]
L+=[K('Touche Calculatrice',0,0xB7),K('Touche Ce PC',0,0xB6),K('Touche Courrier',0,0xB4),K('Touche Navigateur',0,0xAC),K('Touche Recherche',0,0xAA),K('Touche Musique',0,0xB5),K('Touche Favoris',0,0xAB),K('Touche Menu',0,0x5D,False)]
def ke(v,h): u.keybd_event(v,u.MapVirtualKeyW(v,0)&0xff,(1 if v in ETENDUES or 0xA6<=v<=0xB7 else 0)|(2 if h else 0),0)
def presser(m,vk):
    t=[x for b,x in ((WIN,0x5B),(CT,0x11),(AL,0x12),(MA,0x10)) if m&b]
    for x in t+[vk]: ke(x,0); time.sleep(.04)
    for x in reversed(t+[vk]): ke(x,1); time.sleep(.04)
u.RegisterHotKey.argtypes=[H,C.c_int,W.UINT,W.UINT]; u.UnregisterHotKey.argtypes=[H,C.c_int]
def prenable(m,vk):
    C.set_last_error(0)
    if u.RegisterHotKey(None,77,m|0x4000,vk): u.UnregisterHotKey(None,77); return 'libre'
    e=C.get_last_error(); return 'prise' if e==1409 else f'refus {e}'
def formats():
    if not u.OpenClipboard(None): return ['occupé']
    r=[];f=0
    while True:
        f=u.EnumClipboardFormats(f)
        if not f: break
        r.append(f)
    u.CloseClipboard(); return r
def bureaux():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops') as c: ids=winreg.QueryValueEx(c,'VirtualDesktopIDs')[0]; cur=winreg.QueryValueEx(c,'CurrentVirtualDesktop')[0]; return len(ids)//16,cur.hex()[:6]
    except OSError: return None
IMAGES=os.path.join(os.environ['USERPROFILE'],'Pictures','Screenshots')
def captures(): return len(os.listdir(IMAGES)) if os.path.isdir(IMAGES) else 0
u.IsZoomed.argtypes=u.IsIconic.argtypes=[H]
def vue():
    N={x['pid']:x['nom'] for x in processus()}
    v={}
    for f in fenetres():
        r=rect(f)
        if r[2]-r[0]>3 and r[3]-r[1]>3 and not masquee(f): v[f]=(classe(f),texte(f)[:40],N.get(pid_de(f)),r)
    return dict(f=v,p=N,c=u.GetClipboardSequenceNumber(),d=u.GetForegroundWindow(),b=bureaux(),i=captures(),k=u.GetKeyboardLayout(u.GetWindowThreadProcessId(u.GetForegroundWindow(),None)))
BRUIT={'conhost.exe','svchost.exe','powershell.exe','python.exe','backgroundTaskHost.exe','dllhost.exe','WmiPrvSE.exe','RuntimeBroker.exe','taskhostw.exe','git.exe','bash.exe','MsMpEng.exe','smartscreen.exe','consent.exe','SearchProtocolHost.exe','SearchFilterHost.exe','WerFault.exe','sppsvc.exe','MoUsoCoreWorker.exe','TiWorker.exe','TrustedInstaller.exe','wuaucltcore.exe'}
def diff(a,b):
    r=[]
    n=[x for f,x in b['f'].items() if f not in a['f']]; p=[x for f,x in a['f'].items() if f not in b['f']]; q=[(x[0],x[3],b['f'][f][3]) for f,x in a['f'].items() if f in b['f'] and x[3]!=b['f'][f][3]]
    if n: r.append(('fenêtres',n[:4]))
    if p: r.append(('parties',[x[:3] for x in p][:4]))
    if q: r.append(('bougées',q[:3]))
    m=sorted({x for i,x in b['p'].items() if i not in a['p']}-BRUIT)
    if m: r.append(('programmes',m))
    if b['c']!=a['c']: r.append(('presse-papiers',formats()))
    if b['d']!=a['d']: r.append(('devant',classe(b['d']) if b['d'] else None,texte(b['d'])[:40] if b['d'] else None))
    for c,t in ('b','bureaux'),('i','fichiers capture'),('k','clavier'):
        if a[c]!=b[c]: r.append((t,a[c],b[c]))
    return r
A_TUER='SnippingTool.exe ScreenClippingHost.exe SystemSettings.exe Narrator.exe Magnify.exe GameBar.exe QuickAssist.exe PickerHost.exe msedge.exe Taskmgr.exe HelpPane.exe CalculatorApp.exe Copilot.exe WWAHost.exe FeedbackHub.exe PilotshubApp.exe olk.exe Microsoft.Media.Player.exe firefox.exe chrome.exe DisplaySwitch.exe rundll32.exe'.split()
def nettoyer(a):
    ke(0x1B,0); ke(0x1B,1); time.sleep(.2); ke(0x1B,0); ke(0x1B,1); time.sleep(.2)
    b=vue()
    for f,x in b['f'].items():
        if f not in a['f'] and x[2] not in ('explorer.exe','Barre.exe') or f not in a['f'] and x[0]=='CabinetWClass': u.PostMessageW(f,0x10,0,0)
    time.sleep(.3)
    for i,n in vue()['p'].items():
        if i not in a['p'] and n in A_TUER: tuer(i)
    for f in a['f']:
        if u.IsIconic(H(f)): u.ShowWindow(H(f),9)
    time.sleep(.4)
def devant_note():
    global NOTE
    v=[f for f in fen('Notepad')]
    if not v: S.Popen(['notepad.exe'],**RIEN); attendre(lambda: fen('Notepad'),8); time.sleep(.6); v=fen('Notepad')
    if v: ke(0xE8,0); ke(0xE8,1); u.SetForegroundWindow(H(v[0])); u.SwitchToThisWindow(H(v[0]),True); time.sleep(.3)
def tour(quoi,liste):
    titre('Appuyer : '+quoi)
    for nom,m,vk,oui in liste:
        if not oui: dire(f'{nom:26} pas essayé'); continue
        try:
            devant_note(); a=vue(); presser(m,vk); time.sleep(2.2); b=vue(); d=diff(a,b); dire(f'{nom:26}',d or 'rien')
            if d and nom in PHOTOS: photo(f'{quoi}-'+''.join(c if c.isalnum() else '_' for c in nom))
            nettoyer(a)
        except Exception as e: dire(nom,'ERREUR',e)
PHOTOS={'Win+X','Win+A','Win+N','Win+V','Win+.','Win+K','Win+P','Win+Z','Win+Tab','Win+Maj+S','Impr','Win+B','Win+T','Win+Alt+1','Win+H','Win+Ctrl+V','Win+G','Ctrl+Alt+Tab','Win+Espace'}
def table(quoi):
    r={nom:prenable(m,vk) for nom,m,vk,_ in L}; dire(quoi,': prises',[n for n,x in r.items() if x=='prise']); dire(quoi,': refus',[(n,x) for n,x in r.items() if x not in('prise','libre')]); return r
def ouvrir(q,p=None,verbe=None):
    sh.ShellExecuteW.restype=C.c_void_p; return sh.ShellExecuteW(None,verbe,q,p,None,1)

silence('reg add "HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\OOBE" /v DisablePrivacyExperience /t REG_DWORD /d 1 /f')
silence('reg add "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\OOBE" /v PrivacyConsentStatus /t REG_DWORD /d 1 /f')
silence('reg add "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement" /v ScoobeSystemSettingEnabled /t REG_DWORD /d 0 /f')
ps1("Get-Process SystemSettings,WWAHost -ErrorAction SilentlyContinue | Stop-Process -Force",20)
dire(ps1("(Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion') | Select-Object ProductName,DisplayVersion,CurrentBuild,UBR | Format-List; Get-AppxPackage *ScreenSketch* | Select-Object Version,PackageFullName | Format-List; Get-Command SnippingTool,wt,ms-screenclip* -ErrorAction SilentlyContinue | Format-Table Name,Source"))
silence('reg add "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\graphicsCaptureWithoutBorder\\Microsoft.ScreenSketch_8wekyb3d8bbwe" /v Value /d Allow /f')
silence('reg add "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\graphicsCaptureProgrammatic\\Microsoft.ScreenSketch_8wekyb3d8bbwe" /v Value /d Allow /f')
silence('reg add "HKCU\\Software\\Microsoft\\Clipboard" /v EnableClipboardHistory /t REG_DWORD /d 1 /f')
fond()
if ETAPE=='inventaire':
    avec=table('avec l\'Explorateur'); tour('avec',L)
    r=quitter_explorateur(); verifier("l'Explorateur est parti",r[0],r); time.sleep(4); dire('explorateurs',des('explorer.exe'))
    if des('explorer.exe'): dire('PAS CONCLUANT : un Explorateur est là'); [tuer(x['pid']) for x in des('explorer.exe')]; time.sleep(3)
    sans=table('sans l\'Explorateur'); tour('sans',L); dire('explorateurs à la fin',len(des('explorer.exe')))
    titre('Qui tient quoi'); [print(f'   {n:26} avec : {avec[n]:9} sans : {sans[n]}') for n in avec]
if ETAPE=='ouvertures':
    r=quitter_explorateur(); verifier("l'Explorateur est parti",r[0],r); time.sleep(4)
    X=['ms-screenclip:','ms-screenclip:?type=recording','ms-screenclip:?source=PrintScreen','ms-screenclip:///?clippingMode=Window','ms-screensketch:','shell:AppsFolder\\Microsoft.ScreenSketch_8wekyb3d8bbwe!App','SnippingTool.exe','wt.exe','taskmgr.exe','eventvwr.exe','eventvwr.msc','devmgmt.msc','diskmgmt.msc','compmgmt.msc','ncpa.cpl','ms-settings:','ms-settings:about','control.exe','ms-availablenetworks:','ms-actioncenter:','ms-actioncenter:controlcenter/&showFooter=true','ms-gamebar:','ms-gamebar://launch/','DisplaySwitch.exe','ms-settings-displays-topology:projection','ms-settings-connectabledevices:devicediscovery','ms-quick-assist:','quickassist.exe','feedback-hub:','ms-widgets:','ms-copilot:','ms-recall:','ms-people:','ms-inputapp:','ms-clicktodo:','magnify.exe','narrator.exe','osk.exe','utilman.exe','calc.exe','calculator:','mailto:','http://localhost/','ms-search:','ms-emojiandmore:','ms-taskswitcher:']
    for q in X:
        try:
            devant_note(); a=vue(); r=ouvrir(q); time.sleep(4 if not q.startswith('ms-screen') else 6); b=vue(); dire(f'{q:50} rend {r}',diff(a,b) or 'rien')
            if q.startswith(('ms-screen','shell:','Snipp','Display','ms-act','ms-game')): photo('ouvre-'+''.join(c if c.isalnum() else '_' for c in q)[:30])
            nettoyer(a)
        except Exception as e: dire(q,'ERREUR',e)
        for x in des('explorer.exe'): dire('   un Explorateur est revenu',x['pid'],classe(u.GetShellWindow()) if u.GetShellWindow() else None); tuer(x['pid'])
    for n,c in ('Exécuter','shell32.dll,#61'),('Fermer Windows','shell32.dll,#60'),('Rechercher des PC','shell32.dll,SHFindComputer'):
        devant_note(); a=vue(); S.Popen(['rundll32.exe',c],**RIEN); time.sleep(3); dire(n,diff(a,vue()) or 'rien'); photo('ouvre-'+c[-4:].replace('#','')); nettoyer(a)

# ------------------------------------------------------------ La barre à la place ------
MIENS='SnippingTool.exe ms-teams.exe'.split()
def lancer_fr(): S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN)
def place(**k):
    ecrire_ini(Remplacer=1,**k); lancer_fr(); t=prise(60); verifier('la place est prise',t,t); time.sleep(4); return t
u.SendMessageW.restype=C.c_void_p; u.GetMenuItemCount.argtypes=[H]; u.GetMenuStringW.argtypes=[H,W.UINT,W.LPWSTR,C.c_int,W.UINT]; u.GetSubMenu.argtypes=[H,C.c_int]; u.GetSubMenu.restype=H
def menus(): return [f for f in fenetres() if classe(f)=='#32768' and u.IsWindowVisible(H(f))]
def lire_menu(f):
    r=C.c_void_p(); u.SendMessageTimeoutW(f,0x1E1,0,0,2,3000,C.byref(r)); v=[]
    def une(m,p):
        for n in range(max(0,u.GetMenuItemCount(H(m)))):
            t=C.create_unicode_buffer(200); u.GetMenuStringW(H(m),n,t,200,0x400); v.append(p+(t.value or '---')); q=u.GetSubMenu(H(m),n)
            if q: une(q,p+'   > ')
    if r.value: une(r.value,'')
    return v
def souris(x,y): u.SetCursorPos(int(x),int(y)); time.sleep(.12)
def bouton(b): u.mouse_event(b,0,0,0,0); time.sleep(.08)
def clic_droit(x,y): souris(x,y); bouton(8); bouton(16)
def theme(sombre):
    for n in 'AppsUseLightTheme','SystemUsesLightTheme': silence(f'reg add "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize" /v {n} /t REG_DWORD /d {0 if sombre else 1} /f')
    u.SendMessageTimeoutW(0xffff,0x1A,0,C.cast(C.c_wchar_p('ImmersiveColorSet'),C.c_void_p).value,2,3000,None); time.sleep(4)
def en_attente(s=70):
    """L'Explorateur est reparti, la place est de nouveau à nous."""
    t=attendre(lambda: bureau_a_nous() and not barre_windows(),s); time.sleep(2); return t
def memoire(quoi):
    f,p=principale(); x=[y for y in processus() if y['pid']==p]; dire('mémoire',quoi,[(y['privee'],y['presente'],y['fils']) for y in x],'nos programmes',nos()); return x and x[0]['privee']
def essai_menu():
    place(); memoire('avant'); devant_note(); presser(WIN,0x58); t=attendre(menus,4); verifier('Windows + X ouvre le menu',t,t); v=lire_menu(menus()[0]) if menus() else []; [print('      ',x) for x in v]
    verifier('ses 18 lignes, traits compris',len([x for x in v if not x.startswith('   >')])>=17,len(v)); photo('menu-x-clair'); presser(0,0x44); time.sleep(.6); photo('menu-x-clair-arreter'); verifier('la lettre D ouvre « Arrêter ou se déconnecter »',len(menus())>1,len(menus()))
    presser(0,0x1B); presser(0,0x1B); time.sleep(.4); verifier('Échap le referme',not menus()); verifier('le clavier revient à la fenêtre',classe(u.GetForegroundWindow() or 0)=='Notepad',classe(u.GetForegroundWindow() or 0))
    presser(WIN,0x58); attendre(menus,3); presser(WIN,0x58); time.sleep(.6); verifier('un second appui le referme',not menus())
    for _ in range(20): presser(WIN,0x58); attendre(menus,3); presser(0,0x1B); time.sleep(.15)
    time.sleep(8); memoire('après 23 ouvertures du menu seul')
    for _ in range(80): presser(WIN,0x58); attendre(menus,3); presser(0,0x1B); time.sleep(.1)
    time.sleep(8); memoire('après 103 ouvertures du menu seul')
    for lettre,nom,la in [('C','Gestionnaire des tâches',lambda:fen('TaskManagerWindow')),('V',"Observateur d'événements",lambda:fen('MMCMainFrame')),('G','Gestionnaire de périphériques',lambda:fen('MMCMainFrame')),('T','Gestion des disques',lambda:fen('MMCMainFrame')),('S',"Gestion de l'ordinateur",lambda:fen('MMCMainFrame')),('I','Terminal',lambda:fen('CASCADIA_HOSTING_WINDOW_CLASS') or des('powershell.exe') or des('pwsh.exe')),('A','Terminal administrateur',lambda:[x for x in processus() if x['nom'] in('consent.exe','WindowsTerminal.exe','powershell.exe')]),('E','Dossiers',lambda:fen('CabinetWClass')),('R','Rechercher',lambda:u.FindWindowW('OptiMonor.Barre',None)),('É','Exécuter',lambda:[f for f in fen('#32770')]),('B','Bureau',lambda:u.IsIconic(H((fen('Notepad') or [0])[0])))]:
        devant_note(); a=vue(); presser(WIN,0x58); attendre(menus,3); time.sleep(.3)
        if lettre=='É': k_=[x for x in menus()]; [u.PostMessageW(H(x),0x102,0xE9,0) for x in k_]
        else: presser(0,ord(lettre))
        t=attendre(la,12); time.sleep(1); verifier(f'menu, {lettre} : {nom}',t,(t,diff(a,vue())[:3])); nettoyer(a); [u.PostMessageW(f,0x10,0,0) for f in fen('MMCMainFrame')+fen('CabinetWClass')]
        if not bureau_a_nous(): dire('la place nous revient en',en_attente())
    f,_=principale(); r=rect(f); L_=[x for x in fenetres() if classe(x)=='OptiMonor.Barre']; dire('nos fenêtres',[(texte(x),rect(x)) for x in L_])
    # Le logo : le premier endroit de la barre où le clic droit montre « Applications installées ».
    ouvert=None
    y=u.GetSystemMetrics(1)-30
    for x in range(20,u.GetSystemMetrics(0)-20,16):
        clic_droit(x,y); time.sleep(.35); m=menus()
        if m:
            v=lire_menu(m[0]); presser(0,0x1B); presser(0,0x1B); time.sleep(.25)
            if any('installées' in l.replace('&','') for l in v): ouvert=x; break
    verifier('clic droit sur le logo : le même menu',ouvert,ouvert)
    if ouvert: clic_droit(ouvert,y); time.sleep(.6); photo('menu-x-clic-droit'); presser(0,0x1B); time.sleep(.3)
    presser(WIN,0x44); time.sleep(1); f=u.GetShellWindow(); u.SetForegroundWindow(f); r=rect(f); souris(r[2]-60,300); bouton(2); bouton(4); time.sleep(.3); dire('devant',classe(u.GetForegroundWindow() or 0)); presser(AL,0x73); t=attendre(menus,4); verifier('Alt + F4 sur le bureau : le menu pour éteindre',t and lire_menu(menus()[0]),menus() and lire_menu(menus()[0])); photo('alt-f4-bureau'); presser(0,0x1B); time.sleep(.5); verifier('Échap referme ce menu aussi',not menus()); presser(WIN,0x44); verifier('et le bureau est toujours là',bureau_a_nous())
    theme(True); dire('AppsUseLightTheme',ps1('(Get-ItemProperty HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize) | Select-Object AppsUseLightTheme,SystemUsesLightTheme | Format-List')); [u.PostMessageW(f,0x10,0,0) for f in fen('Notepad')]; time.sleep(2); en_attente(20); devant_note(); presser(WIN,0x58); t=attendre(menus,4); time.sleep(.6); verifier('le menu s\'ouvre en thème sombre',t); photo('menu-x-sombre'); dire('barre de titre du Bloc-notes, pour voir que le thème est passé',classe(u.GetForegroundWindow() or 0)); presser(0,0x44); time.sleep(.6); photo('menu-x-sombre-arreter'); presser(0,0x1B); presser(0,0x1B); theme(False)
    time.sleep(8); memoire('après'); journal(20)
def images(): return sorted((x for x in os.listdir(IMAGES) if x.endswith('.png')),key=lambda x: os.path.getmtime(os.path.join(IMAGES,x))) if os.path.isdir(IMAGES) else []
def formats_la(): u.OpenClipboard(None); u.EmptyClipboard(); u.CloseClipboard()
def essai_capture():
    place(); memoire('avant'); dire('images',images())
    def la(): return fen('OptiMonor.Capture')
    for nom,m,vk in ('Windows + Maj + S',WIN|MA,0x53),('Impr. écran',0,0x2C):
        devant_note(); formats_la(); n=len(images()); presser(m,vk); t=attendre(la,5); verifier(f'{nom} : le choix s\'ouvre',t,t); time.sleep(.5); photo('capture-choix-'+str(vk))
        r=rect(fen('Notepad')[0]); souris(r[0]+150,r[1]+150); time.sleep(.2); photo('capture-fenetre-'+str(vk))
        souris(120,120); bouton(2); souris(300,260); souris(520,380); time.sleep(.2); photo('capture-zone-'+str(vk)); bouton(4)
        t=attendre(lambda: len(images())>n,6); verifier(f'{nom} : une zone est gardée',t,(t,images()[-1:])); time.sleep(.4); photo('capture-mot-'+str(vk)); verifier(f'{nom} : et copiée',8 in formats() or 17 in formats(),formats())
        if images():
            b=open(os.path.join(IMAGES,images()[-1]),'rb').read(); dire('taille',struct.unpack('>II',b[16:24]),len(b)); open(os.path.join(SORTIE,f'resultat-zone-{vk}.png'),'wb').write(b)
        time.sleep(2.5); verifier('plus rien ne reste ouvert',not la() and len(nos())<=4,nos())
    n=len(images()); presser(WIN|MA,0x53); attendre(la,5); time.sleep(.3); presser(0,0x1B); time.sleep(.7); verifier('Échap renonce',not la() and len(images())==n)
    devant_note(); presser(WIN|MA,0x53); attendre(la,5); time.sleep(.3); r=rect(fen('Notepad')[0]); souris(r[0]+150,r[1]+150); bouton(2); bouton(4); t=attendre(lambda: len(images())>n,6); verifier('un clic prend la fenêtre',t,t)
    if t: b=open(os.path.join(IMAGES,images()[-1]),'rb').read(); dire('taille',struct.unpack('>II',b[16:24]),'fenêtre',(r[2]-r[0],r[3]-r[1])); open(os.path.join(SORTIE,'resultat-fenetre.png'),'wb').write(b)
    n=len(images()); time.sleep(2.5); presser(WIN|MA,0x53); attendre(la,5); time.sleep(.3); presser(0,0xD); t=attendre(lambda: len(images())>n,6); verifier("Entrée prend l'écran",t,t); time.sleep(2.5)
    for nom,m in ('Windows + Impr. écran',WIN),('Windows + Alt + Impr. écran',WIN|AL):
        devant_note(); formats_la(); n=len(images()); presser(m,0x2C); t=attendre(lambda: len(images())>n,6); time.sleep(.5); verifier(nom,t and formats(),(t,images()[-1:],formats()))
        if t: b=open(os.path.join(IMAGES,images()[-1]),'rb').read(); dire('taille',struct.unpack('>II',b[16:24]))
    devant_note(); formats_la(); n=len(images()); presser(AL,0x2C); time.sleep(1); verifier('Alt + Impr. écran : copiée par Windows',formats(),formats())
    des('explorer.exe') and dire('explorateurs :',S.run(['powershell','-NoProfile','-Command',"Get-CimInstance Win32_Process -Filter \"Name='explorer.exe'\" | ForEach-Object { $_.ProcessId.ToString()+' '+$_.CreationDate+' '+$_.CommandLine }"],stdin=S.DEVNULL,stdout=S.PIPE,text=True).stdout.strip())
    verifier("l'Explorateur n'est jamais revenu",bureau_a_nous() and not des('explorer.exe'),des('explorer.exe')); time.sleep(8); memoire('après'); journal(20)
    # Le réglage de Windows est respecté.
    commande('--quitter'); attendre(explorateur_la,15); silence('reg add "HKCU\\Control Panel\\Keyboard" /v PrintScreenKeyForSnippingEnabled /t REG_DWORD /d 0 /f'); place(); devant_note(); formats_la(); presser(0,0x2C); time.sleep(1.5); verifier('réglage éteint : Windows copie lui-même',not la() and formats(),formats()); silence('reg delete "HKCU\\Control Panel\\Keyboard" /v PrintScreenKeyForSnippingEnabled /f')
REVIENNENT={'Win+V','Win+.','Win+;','Win+H','Win+W','Win+F','Win+F1','Win+G','Win+Alt+G','Win+Alt+R','Win+Alt+M','Win+Alt+T','Win+Alt+K','Win+Maj+R','Win+Maj+T','Win+Ctrl+C','Win+Ctrl+F','Win+I','Win+Pause','Win+Ctrl+N','Touche Calculatrice','Touche Musique'}
def essai_autres():
    place(); memoire('avant'); dire('prises',[n for n,x in table('avec la barre').items() if x=='prise'])
    PHOTOS.update({'Win+Ctrl+S','Win+N','Win+B','Win+T','Win+Z','Win+Tab','Ctrl+Alt+Tab','Win+Alt+1','Win+Ctrl+D','Win+,','Win+Origine','Win+Alt+haut','Win+U','Win+Alt+D'})
    tour('barre',[x for x in L if x[0] not in REVIENNENT and x[0] not in('Win+E','Win+Maj+S','Win+Ctrl+F4')])
    ps1("$l=New-WinUserLanguageList fr-FR; $l.Add('en-US'); Set-WinUserLanguageList $l -Force"); time.sleep(3); devant_note(); f=u.GetForegroundWindow(); q=lambda: hex(u.GetKeyboardLayout(u.GetWindowThreadProcessId(f,None))); u1=q(); presser(WIN,0x20); time.sleep(.9); u2=q(); photo('barre-langue'); time.sleep(2.5); presser(WIN|MA,0x20); time.sleep(1); verifier('Windows + Espace change la langue du clavier, puis revient',u1!=u2 and q()==u1,(u1,u2,q()))
    for nom,m,vk in ('Win+Ctrl+L',WIN|CT,0x4C),: devant_note(); a=vue(); presser(m,vk); time.sleep(5); dire(nom,diff(a,vue()) or 'rien'); photo('barre-sous-titres'); nettoyer(a); [tuer(x['pid']) for x in des('LiveCaptions.exe')+des('VoiceAccess.exe')]
    devant_note(); presser(WIN|CT,0x44); time.sleep(.9); photo('barre-bureaux-virtuels')
    devant_note(); n=fen('Notepad')[0]; ke(0x5B,0); time.sleep(.05); ke(0xBC,0); time.sleep(.05); ke(0xBC,1); time.sleep(.8); a=bool(u.IsIconic(H(n))); photo('barre-virgule'); ke(0x5B,1); time.sleep(.8); verifier('Windows + virgule : le bureau tant que la touche est tenue',a and not u.IsIconic(H(n)),(a,bool(u.IsIconic(H(n))))); verifier('et le menu ne s\'ouvre pas en relâchant',not [f for f in fenetres() if 'recherche' in texte(f) and classe(f)=='OptiMonor.Barre'])
    verifier("l'Explorateur n'est jamais revenu",bureau_a_nous(),des('explorer.exe')); time.sleep(8); memoire('après'); journal(20)
def texte_note():
    f=fen('Notepad'); h=u.FindWindowExW(H(f[0]),None,'Edit',None) if f else None
    t=C.create_unicode_buffer(500)
    if h: u.SendMessageW(H(h),0x0D,500,t)
    return t.value
def essai_revient():
    place(); choisis=[x for x in L if x[0] in('Win+V','Win+.','Win+H','Win+G','Win+I','Win+W','Win+Maj+R','Win+Pause','Win+F1','Touche Calculatrice')]
    choisis.sort(key=lambda x: ['Win+I','Win+Pause','Win+V','Win+.','Win+H','Win+G'].index(x[0]) if x[0] in('Win+I','Win+Pause','Win+V','Win+.','Win+H','Win+G') else 9)
    # Une fenêtre à part de cette machine, que l'Explorateur rouvre à chaque retour.
    def ecarter():
        while True: silence('taskkill /f /im wsl.exe'); time.sleep(.7)
    import threading; threading.Thread(target=ecarter,daemon=True).start()
    point=[x for x in choisis if x[0]=='Win+.']; choisis=choisis[:4]+point+choisis[4:]
    for nom,m,vk,_ in choisis:
        devant_note(); a=vue(); d=time.time(); presser(m,vk); t=attendre(barre_windows,25); time.sleep(9); b=vue(); dire(f'{nom:22} l\'Explorateur revient en {t} s ;',diff(a,b)); photo('revient-'+''.join(c if c.isalnum() else '_' for c in nom))
        if nom=='Win+H': verifier(nom+' : la fenêtre où on écrit a gardé le clavier',classe(u.GetForegroundWindow() or 0)=='Notepad',classe(u.GetForegroundWindow() or 0))
        if nom in('Win+V','Win+.'): verifier(nom+' : notre panneau a le clavier',classe(u.GetForegroundWindow() or 0)=='OptiMonor.Barre',classe(u.GetForegroundWindow() or 0))
        if nom in('Win+F1','Win+W','Win+I','Win+Pause'): verifier(nom+' : ce qui s\'ouvre est devant',classe(u.GetForegroundWindow() or 0) not in('Notepad','Progman'),classe(u.GetForegroundWindow() or 0))
        if nom=='Win+.': [presser(0,k) for k in (0x53,0x4D,0x49,0x4C,0x45)]; time.sleep(2); photo('revient-emoji-cherche'); presser(0,0x0D); time.sleep(1.5); presser(0,0x1B); time.sleep(.5); verifier('un émoji arrive dans le Bloc-notes',any(ord(c)>0x2000 for c in texte_note()),ascii(texte_note())); photo('revient-emoji-mis')
        nettoyer(a); t=en_attente(90); dire('      reparti',t)
    commande('--quitter'); t=attendre(explorateur_la,15); time.sleep(8); r=table('barre fermée'); verifier('toutes les touches sont rendues à Windows',[n for n in('Win+X','Win+D','Win+E','Win+Tab','Win+R') if r[n]=='prise']==['Win+X','Win+D','Win+E','Win+Tab','Win+R'],{n:r[n] for n in('Win+X','Win+D','Win+E','Win+Tab','Win+R','Impr')})
    devant_note(); presser(WIN,0xBE); time.sleep(5); photo('avec-explorateur-point'); [presser(0,k) for k in (0x53,0x4D,0x49,0x4C,0x45)]; time.sleep(2); presser(0,0x0D); time.sleep(1.5); dire('avec l\'Explorateur, le Bloc-notes reçoit',ascii(texte_note())); presser(0,0x1B); journal(30)
class DM(C.Structure): _fields_=[('nom',W.WCHAR*32),('v',W.WORD),('dv',W.WORD),('taille',W.WORD),('plus',W.WORD),('champs',W.DWORD),('x',W.LONG),('y',W.LONG),('sens',W.DWORD),('fixe',W.DWORD),('c',C.c_short),('d',C.c_short),('yr',C.c_short),('tt',C.c_short),('co',C.c_short),('f',W.WCHAR*32),('lp',W.WORD),('bits',W.DWORD),('l',W.DWORD),('h',W.DWORD),('drap',W.DWORD),('hz',W.DWORD),('reste',W.DWORD*8)]
class MIX(C.Structure): _fields_=[('n',W.DWORD),('e',W.RECT),('t',W.RECT),('f',W.DWORD),('nom',W.WCHAR*32)]
sc=C.WinDLL('shcore'); g32=C.WinDLL('gdi32')
def ecrans():
    v=[]
    @C.WINFUNCTYPE(C.c_int,C.c_void_p,C.c_void_p,C.POINTER(W.RECT),C.c_ssize_t)
    def un(m,d,r_,x):
        i=MIX(); i.n=C.sizeof(MIX); u.GetMonitorInfoW(C.c_void_p(m),C.byref(i)); a=C.c_uint(); b=C.c_uint(); sc.GetDpiForMonitor(C.c_void_p(m),0,C.byref(a),C.byref(b)); v.append((i.nom,(i.e.left,i.e.top,i.e.right,i.e.bottom),a.value*100//96)); return 1
    u.EnumDisplayMonitors(None,None,un,0); return sorted(v,key=lambda e:e[1])
def mode(nom,**ch):
    m=DM(); m.taille=C.sizeof(DM); u.EnumDisplaySettingsW(nom,-1,C.byref(m)); m.champs=0
    for a,b in ch.items(): setattr(m,a,b)
    if 'x' in ch: m.champs|=0x20
    if 'sens' in ch: m.champs|=0x80
    if 'l' in ch: m.champs|=0x180000
    return u.ChangeDisplaySettingsExW(nom,C.byref(m),None,0x10000001,None)
def echelles(voulu):
    """nom -> pas d'échelle, par l'appel que fait la page Affichage de Windows."""
    n,m=C.c_uint(),C.c_uint(); u.GetDisplayConfigBufferSizes(2,C.byref(n),C.byref(m)); P=C.create_string_buffer(72*n.value); M=C.create_string_buffer(64*m.value); u.QueryDisplayConfig(2,C.byref(n),P,C.byref(m),M,None)
    for i in range(n.value):
        luid=P.raw[72*i:72*i+8]; idn=P.raw[72*i+8:72*i+12]; q=C.create_string_buffer(struct.pack('<iI',1,84)+luid+idn+bytes(64),84); u.DisplayConfigGetDeviceInfo(q); nom=q.raw[20:84].decode('utf-16-le').split('\0')[0]
        if nom in voulu: d=C.create_string_buffer(struct.pack('<iI',-4,24)+luid+idn+struct.pack('<i',voulu[nom]),24); dire('échelle',nom,voulu[nom],u.DisplayConfigSetDeviceInfo(d))
def lire_ecran(x,y,l,h):
    """Les points de l'écran, de bas en haut comme dans le presse-papiers."""
    u.GetDC.restype=C.c_void_p; g32.CreateCompatibleDC.restype=C.c_void_p; g32.CreateCompatibleBitmap.restype=C.c_void_p; g32.SelectObject.argtypes=[C.c_void_p]*2; g32.BitBlt.argtypes=[C.c_void_p]+[C.c_int]*4+[C.c_void_p,C.c_int,C.c_int,W.DWORD]; g32.CreateCompatibleDC.argtypes=[C.c_void_p]; g32.CreateCompatibleBitmap.argtypes=[C.c_void_p,C.c_int,C.c_int]; g32.GetDIBits.argtypes=[C.c_void_p,C.c_void_p,C.c_uint,C.c_uint,C.c_void_p,C.c_void_p,C.c_uint]
    e=u.GetDC(None); d=g32.CreateCompatibleDC(e); b=g32.CreateCompatibleBitmap(e,l,h); g32.SelectObject(d,b); g32.BitBlt(d,0,0,l,h,e,x,y,0xCC0020); t=C.create_string_buffer(struct.pack('<IiiHHIIiiII',40,l,h,1,32,0,0,0,0,0,0)); v=C.create_string_buffer(l*h*4); g32.GetDIBits(d,b,0,h,v,t,0); return v.raw
def colle():
    u.GetClipboardData.restype=C.c_void_p; k.GlobalLock.restype=C.c_void_p; k.GlobalLock.argtypes=[C.c_void_p]; k.GlobalSize.restype=C.c_size_t; k.GlobalSize.argtypes=[C.c_void_p]; k.GlobalUnlock.argtypes=[C.c_void_p]
    for _ in range(20):
        if u.OpenClipboard(None): break
        time.sleep(.05)
    q=u.GetClipboardData(8); 
    if not q: u.CloseClipboard(); return None
    b=C.string_at(k.GlobalLock(q),k.GlobalSize(q)); k.GlobalUnlock(q); u.CloseClipboard(); l,h=struct.unpack('<ii',b[4:12]); m=struct.unpack('<HHI',b[12:20]); dire('tête',l,h,m); d=struct.unpack('<I',b[:4])[0]+(12 if m[2]==3 else 0); v=b[d:d+l*abs(h)*4]; return l,h,v
def pareil(quoi,r,avant):
    c=colle(); l,h=r[2]-r[0],r[3]-r[1]
    if not c or c[:2]!=(l,h): return verifier(quoi+' : la bonne taille',False,(c and c[:2],(l,h)))
    # Le curseur du Bloc-notes clignote : quelques points peuvent changer.
    a=memoryview(avant).cast('I'); b=memoryview(c[2]).cast('I'); n=sum((x^y)&0xffffff!=0 for x,y in zip(a,b)); verifier(quoi+' : la même image, point par point',n<l*h/200,f'{l} x {h}, {n} points différents')
def essai_ecrans():
    app=S.Popen([os.path.abspath('prog/ecrans.exe')],creationflags=0x08000000,**RIEN); attendre(lambda: len(ecrans())>1,25); time.sleep(3)
    if len(ecrans())<2: silence('DisplaySwitch.exe /extend'); time.sleep(6)
    dire('écrans',ecrans()); u.EnumDisplaySettingsW.argtypes=[W.LPCWSTR,W.DWORD,C.c_void_p]; u.ChangeDisplaySettingsExW.argtypes=[W.LPCWSTR,C.c_void_p,H,W.DWORD,C.c_void_p]
    autres=[e for e in ecrans() if e[1][:2]!=(0,0)]; gauche=autres[0]; debout=autres[1] if len(autres)>1 else None
    if debout: l,h=debout[1][2]-debout[1][0],debout[1][3]-debout[1][1]; dire('debout',mode(debout[0],sens=1,l=min(l,h),h=max(l,h))); u.ChangeDisplaySettingsExW(None,None,None,0,None); time.sleep(4)
    dire('à gauche',mode(gauche[0],x=-(gauche[1][2]-gauche[1][0]),y=-120)); u.ChangeDisplaySettingsExW(None,None,None,0,None); time.sleep(4)
    echelles({gauche[0]:2,**({debout[0]:1} if debout else {})}); time.sleep(4); E_=ecrans(); dire('écrans',E_)
    verifier('un écran à gauche du principal',E_[0][1][0]<0); verifier('un écran debout',any(e[3]-e[1]>e[2]-e[0] for _,e,_ in E_)); verifier('des échelles différentes',len({x for *_,x in E_})>1,[x for *_,x in E_]); photo('ecrans-depart')
    S.Popen([os.path.abspath('prog/essais.exe'),'hdr::essais::comme_la_copie_ordinaire','--ignored','--nocapture'],stdout=open(os.path.join(SORTIE,'deux-facons.txt'),'wb'),stderr=S.STDOUT,stdin=S.DEVNULL).wait(60); print(open(os.path.join(SORTIE,'deux-facons.txt'),encoding='utf-8',errors='replace').read())
    place(); devant_note(); n=fen('Notepad')[0]; memoire('avant')
    def la(): return fen('OptiMonor.Capture')
    for num,(nom,e,x) in enumerate(E_):
        quoi=f'écran {num+1} {e} à {x} %'; k_=x/100; u.SetWindowPos(H(n),None,e[0]+int(60*k_),e[1]+int(110*k_),int(600*k_),int(420*k_),0x14); time.sleep(1.2); u.SetForegroundWindow(H(n)); time.sleep(.3); W_=rect(n)
        z=(e[0]+int(40*k_),e[1]+int(90*k_),e[0]+int(40*k_)+401,e[1]+int(90*k_)+301); souris(z[0]-5,z[1]-5); avant=lire_ecran(z[0],z[1],401,301); presser(WIN|MA,0x53); t=attendre(la,8); time.sleep(.8)
        if not t: verifier(quoi+" : le choix s'ouvre",False); continue
        V=(u.GetSystemMetrics(76),u.GetSystemMetrics(77)); V+=(V[0]+u.GetSystemMetrics(78),V[1]+u.GetSystemMetrics(79)); verifier(quoi+' : le choix couvre tous les écrans',rect(la()[0])==V,(rect(la()[0]),V)); souris(z[0],z[1]); bouton(2); souris(z[0]+100,z[1]+50); souris(z[2]-1,z[3]-1); time.sleep(.2); photo(f'ecrans-{num+1}-zone'); i=len(images()); bouton(4); attendre(lambda: len(images())>i,8); time.sleep(.6); photo(f'ecrans-{num+1}-mot'); pareil(quoi+', une zone',z,avant); time.sleep(2)
        avant=lire_ecran(e[0],e[1],e[2]-e[0],e[3]-e[1]); souris((e[0]+e[2])//2,(e[1]+e[3])//2); i=len(images()); presser(WIN|MA,0x53); attendre(la,8); time.sleep(.6); presser(0,0xD); attendre(lambda: len(images())>i,8); time.sleep(.3); pareil(quoi+", Entrée, l'écran entier",e,avant); time.sleep(2.5)
        b=W.RECT(); C.WinDLL('dwmapi').DwmGetWindowAttribute(H(n),9,C.byref(b),16); b=(b.left,b.top,b.right,b.bottom); avant=lire_ecran(b[0],b[1],b[2]-b[0],b[3]-b[1]); souris((b[0]+b[2])//2,(b[1]+b[3])//2); i=len(images()); presser(WIN|MA,0x53); attendre(la,8); time.sleep(.6); bouton(2); bouton(4); attendre(lambda: len(images())>i,8); time.sleep(.3); pareil(quoi+', un clic, la fenêtre',b,avant); time.sleep(2.5)
    avant=lire_ecran(V[0],V[1],V[2]-V[0],V[3]-V[1]); i=len(images()); presser(WIN,0x2C); attendre(lambda: len(images())>i,10); time.sleep(.5); pareil('Windows + Impr. écran, tous les écrans',V,avant); photo('ecrans-fin')
    devant_note(); presser(WIN,0x58); time.sleep(1); photo('ecrans-menu-x'); presser(0,0x1B); time.sleep(5); memoire('après'); journal(20); commande('--quitter'); attendre(explorateur_la,15); app.kill()
def essai_ouvertures2():
    dire(ps1("$l=New-WinUserLanguageList fr-FR; $l.Add('en-US'); Set-WinUserLanguageList $l -Force; (Get-WinUserLanguageList).InputMethodTips"))
    def langues(quand):
        for nom,m,vk in ('Win+Espace',WIN,0x20),('Win+Maj+Espace',WIN|MA,0x20),('Alt+Maj',AL,0x10):
            devant_note(); f=u.GetForegroundWindow(); un=u.GetKeyboardLayout(u.GetWindowThreadProcessId(f,None)); presser(m,vk); time.sleep(1.5); dire(quand,nom,hex(un),'->',hex(u.GetKeyboardLayout(u.GetWindowThreadProcessId(f,None))),classe(u.GetForegroundWindow() or 0))
    langues('avec'); r=quitter_explorateur(); verifier("l'Explorateur est parti",r[0],r); time.sleep(4); langues('sans')
    n=(H*8)(); dire('claviers',u.GetKeyboardLayoutList(8,n),[hex(x or 0) for x in n])
    for q in 'Win+Espace','Win+Maj+Espace','Win+Ctrl+Espace':
        x=[y for y in L if y[0]==q][0]; devant_note(); a=vue(); presser(x[1],x[2]); time.sleep(1.5); dire(q,diff(a,vue()) or 'rien')
    for n_,c in ('Exécuter','shell32.dll,#61'),('Fermer Windows','shell32.dll,#60'):
        devant_note(); a=vue(); S.Popen(['rundll32.exe',c],**RIEN); time.sleep(4); dire(n_,diff(a,vue()) or 'rien'); photo('ouvre-'+c[-2:]); nettoyer(a)
    for q in 'ms-screensketch:','calculator:','calc.exe','mswindowsmusic:','ms-voiceaccess:','voiceaccess.exe','LiveCaptions.exe','ms-widgets:':
        devant_note(); a=vue(); r=ouvrir(q); time.sleep(6); dire(q,r,diff(a,vue()) or 'rien'); photo('ouvre2-'+q.split('.')[0].strip(':'))
        if q=='ms-screensketch:': presser(CT,0x4E); time.sleep(4); dire('   Nouveau :',diff(a,vue())); photo('ouvre2-nouveau')
        nettoyer(a)
    dire('explorateurs à la fin',len(des('explorer.exe')))
def essai_balayage():
    """Toutes les touches, avec tous les modificateurs : ce que l'Explorateur tient et que personne ne tient plus sans lui."""
    X=[(WIN,'Win'),(CT,'Ctrl'),(AL,'Alt'),(MA,'Maj')]; M_=[(sum(b for i,(b,_) in enumerate(X) if n>>i&1),' + '.join(t for i,(_,t) in enumerate(X) if n>>i&1)) for n in range(16)]
    def tout(): return {(t,vk) for m,t in M_ for vk in range(3,255) if vk not in(4,5,6,0x10,0x11,0x12,0x5B,0x5C) and not 0xA0<=vk<=0xA5 and prenable(m,vk)=='prise'}
    def dit(v): return [f'{t} + {vk:#x}'+(f' ({chr(vk)})' if 0x30<=vk<=0x5A else '') for t,vk in sorted(v)]
    ouvrir('explorer.exe'); time.sleep(8); avant=tout(); dire('avec',len(avant)); r=quitter_explorateur(); verifier("l'Explorateur est parti",r[0],r); time.sleep(5)
    if des('explorer.exe'): dire('un autre Explorateur est resté : arrêté'); [tuer(x['pid']) for x in des('explorer.exe')]; time.sleep(3)
    apres=tout(); dire('sans',len(apres),'explorateurs',len(des('explorer.exe'))); print('MORTES'); [print('   ',x) for x in dit(avant-apres)]; print('TENUES SANS LUI'); [print('   ',x) for x in dit(apres)]
INCONNUES=[('Win+Retour',WIN,8),('Win+Ctrl+Retour',WIN|CT,8),('Win+Alt+Tab',WIN|AL,9),('Win+Alt+F',WIN|AL,0x46),('Win+Alt+Y',WIN|AL,0x59),('Win+Alt+W',WIN|AL,0x57),('Win+Ctrl+E',WIN|CT,0x45),('Win+Ctrl+L',WIN|CT,0x4C),('Win+Ctrl+M',WIN|CT,0x4D),('Win+Ctrl+T',WIN|CT,0x54),('Win+Maj+A',WIN|MA,0x41),('Win+Maj+C',WIN|MA,0x43),('Win+Maj+V',WIN|MA,0x56),('Win+Maj+W',WIN|MA,0x57),('Win+Maj+Entrée',WIN|MA,0xD),('Win+Ctrl+Maj+T',WIN|CT|MA,0x54),('Win+Maj+P',WIN|MA,0x50),('Win+Ctrl+P',WIN|CT,0x50),('Win+Ctrl+Maj+L',WIN|CT|MA,0x4C),('Win+Ctrl+Maj+X',WIN|CT|MA,0x58)]+[(f'Office+{c}',15,ord(c)) for c in 'DLNOPTWXY']
MUETTES=[('Win+Espace',WIN,0x20),('Win+Maj+Espace',WIN|MA,0x20),('Win+Ctrl+Espace',WIN|CT,0x20),('Win+gauche',WIN,0x25),('Win+haut',WIN,0x26),('Win+Maj+gauche',WIN|MA,0x25),('Win+U',WIN,0x55),('Win+C',WIN,0x43),('Win+O',WIN,0x4F),('Win+Entrée',WIN,0xD),('Win+Maj+F23',WIN|MA,0x86)]
def essai_messages():
    """Ce que faisaient les touches inconnues avec l'Explorateur, puis ce que Windows dit à une fenêtre qui prend la place du bureau."""
    ps1("$l=New-WinUserLanguageList fr-FR; $l.Add('en-US'); Set-WinUserLanguageList $l -Force"); time.sleep(3)
    for n,m,vk in INCONNUES: devant_note(); a=vue(); presser(m,vk); time.sleep(3); dire('avec',n,diff(a,vue()) or 'rien'); photo('avec-'+n.replace('+','_')); nettoyer(a)
    r=quitter_explorateur(); verifier("l'Explorateur est parti",r[0],r); time.sleep(4); [tuer(x['pid']) for x in des('explorer.exe')]; time.sleep(2)
    import threading
    vus=[]; PROC=C.WINFUNCTYPE(C.c_ssize_t,H,W.UINT,C.c_size_t,C.c_ssize_t); u.DefWindowProcW.argtypes=[H,W.UINT,C.c_size_t,C.c_ssize_t]; u.DefWindowProcW.restype=C.c_ssize_t; crochet=u.RegisterWindowMessageW('SHELLHOOK')
    def proc(f,m,w,l): vus.append((classe(f),hex(m) if m!=crochet else 'SHELLHOOK',hex(w),hex(l&0xffffffffffffffff))); return u.DefWindowProcW(f,m,w,l) if m!=0x112 else 0
    P=PROC(proc)
    class WC(C.Structure): _fields_=[('s',W.UINT),('p',PROC),('a',C.c_int),('b',C.c_int),('i',C.c_void_p),('ic',C.c_void_p),('cu',C.c_void_p),('br',C.c_void_p),('m',W.LPCWSTR),('n',W.LPCWSTR)]
    def fil():
        u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD]+[C.c_int]*4+[H,C.c_void_p,C.c_void_p,C.c_void_p]; F=[]
        for n in 'Progman','Shell_TrayWnd': c=WC(); c.p=P; c.n=n; u.RegisterClassW(C.byref(c)); F.append(u.CreateWindowExW(0x80,n,'Program Manager' if n=='Progman' else '',0x90000000,0,0 if n=='Progman' else 700,1024,768 if n=='Progman' else 68,None,None,None,None))
        u.SetShellWindow.argtypes=u.SetTaskmanWindow.argtypes=u.RegisterShellHookWindow.argtypes=[H]; dire('bureau',u.SetShellWindow(F[0]),'tâches',u.SetTaskmanWindow(F[1]),'crochet',u.RegisterShellHookWindow(F[1])); m=W.MSG()
        while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
    threading.Thread(target=fil,daemon=True).start(); time.sleep(3); BRUITM={'0x84','0x20','0x200','0xa0','0x2a3','0x2a2','0xf','0x85','0x14','0xd','0xe'}
    for n,m,vk in MUETTES+[('Win seule',0,0x5B)]:
        devant_note(); time.sleep(.5); vus.clear(); presser(m,vk); time.sleep(1.5); dire('message',n,[x for x in vus if x[1] not in BRUITM][:14] or 'aucun')
def essai_memoire():
    # Au repos, la version d'avant et celle-ci, chacune trois fois.
    global BARRE
    ici=BARRE
    for tour_ in range(3):
        for nom,quoi in ('avant',os.path.abspath('prog/avant.exe')),('maintenant',ici):
            BARRE=quoi; ecrire_ini(Remplacer=1); S.Popen([quoi,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN); t=prise(60); time.sleep(25); v=[x for x in processus() if x['nom'].lower() in('barre.exe','avant.exe')]; dire('MEMOIRE',nom,'privée',sum(x['privee'] for x in v),'présente',sum(x['presente'] for x in v),[(x['privee'],x['presente']) for x in v]); S.run([quoi,'--quitter','--donnees',D],timeout=40,**RIEN); attendre(explorateur_la,20); time.sleep(5)
    BARRE=ici
def essai_panneau():
    # Combien de fois sur dix le panneau des émojis s'ouvre et écrit dans le Bloc-notes : rejoué par la barre, puis avec l'Explorateur seul.
    def ecarter():
        while True: silence('taskkill /f /im wsl.exe'); time.sleep(.7)
    import threading; threading.Thread(target=ecarter,daemon=True).start()
    def vider():
        f=fen('Notepad'); h=u.FindWindowExW(H(f[0]),None,'Edit',None) if f else None
        if h: u.SendMessageW(H(h),0x0C,0,C.c_wchar_p(''))
    def ecrit():
        [presser(0,k) for k in (0x53,0x4D,0x49,0x4C,0x45)]; time.sleep(2); presser(0,0x0D); time.sleep(1.2); presser(0,0x1B); time.sleep(.4); t=texte_note(); return any(ord(c)>0x2000 for c in t),ascii(t)
    place(); bons=0
    for n in range(10):
        devant_note(); vider(); a=vue(); presser(WIN,0xBE); attendre(barre_windows,25); time.sleep(7); photo(f'panneau-{n}'); ok,t=ecrit(); bons+=ok; dire('rejouée',n,ok,t); presser(0,0x1B); en_attente(90)
    dire('PANNEAU rejoué par la barre',bons,'sur 10'); commande('--quitter'); attendre(explorateur_la,15); time.sleep(8); bons=0
    for n in range(10):
        devant_note(); vider(); presser(WIN,0xBE); time.sleep(5); ok,t=ecrit(); bons+=ok; dire('Explorateur',n,ok,t); presser(0,0x1B); time.sleep(2)
    dire('PANNEAU avec l\'Explorateur seul',bons,'sur 10'); bons=0
    for n in range(5):
        silence('taskkill /f /im TextInputHost.exe'); time.sleep(2); devant_note(); vider(); presser(WIN,0xBE); time.sleep(5); ok,t=ecrit(); bons+=ok; dire('Explorateur, panneau à froid',n,ok,t); presser(0,0x1B); time.sleep(2)
    dire('PANNEAU Explorateur seul, à froid',bons,'sur 5')
def essai_variantes():
    def ecarter():
        while True: silence('taskkill /f /im wsl.exe'); time.sleep(.7)
    import threading; threading.Thread(target=ecarter,daemon=True).start()
    V={'variantesA':[(1,0,1),(1,0,0)],'variantesB':[(1,1500,1),(1,1500,0)],'variantesC':[(0,0,0),(0,0,1)]}[ETAPE]
    for rendre,repos,faux in V:
        os.environ.update(OM_RENDRE=str(rendre),OM_REPOS=str(repos),OM_FAUX=str(faux)); nom=f'rendre{rendre}-repos{repos}-faux{faux}'; place(); bons=0
        for n in range(6):
            devant_note(); f=fen('Notepad'); h=u.FindWindowExW(H(f[0]),None,'Edit',None); u.SendMessageW(H(h),0x0C,0,C.c_wchar_p(''))
            presser(WIN,0xBE); attendre(barre_windows,25); d=time.time(); suite=[]
            for k in range(1,13):
                while time.time()<d+k:
                    c=classe(u.GetForegroundWindow() or 0)
                    if not suite or suite[-1][1]!=c: suite.append((round(time.time()-d,1),c))
                    time.sleep(.05)
                if n in(1,2): photo(f'{nom}-{n}-{k:02}')
            [presser(0,k) for k in (0x53,0x4D,0x49,0x4C,0x45)]; time.sleep(2); presser(0,0x0D); time.sleep(1.2); presser(0,0x1B); time.sleep(.4); t=texte_note(); ok=any(ord(c)>0x2000 for c in t); bons+=ok
            dire(nom,n,ok,ascii(t),suite); presser(0,0x1B); en_attente(90)
        dire('VARIANTE',nom,bons,'sur 6'); commande('--quitter'); attendre(explorateur_la,15); time.sleep(6)
    journal(30)
def essai_remedes():
    # Le panneau ne s'ouvre qu'une fois : est-ce son programme, resté de l'Explorateur d'avant ?
    def ecarter():
        while True: silence('taskkill /f /im wsl.exe'); time.sleep(.7)
    import threading; threading.Thread(target=ecarter,daemon=True).start()
    def hote(): return [(i,n) for i,n in vue()['p'].items() if n=='TextInputHost.exe']
    def essayer():
        [presser(0,k) for k in (0x53,0x4D,0x49,0x4C,0x45)]; time.sleep(2); presser(0,0x0D); time.sleep(1.2); presser(0,0x1B); time.sleep(.4); t=texte_note(); return any(ord(c)>0x2000 for c in t),ascii(t)
    place()
    commande('--quitter'); attendre(explorateur_la,15); time.sleep(6)
    for remede in {'remedesA':[(1,700),(1,1500)],'remedesB':[(1,3000),(5000,0)],'remedesC':[(1500,1500),(2500,3000)]}[ETAPE]:
        os.environ.update(OM_REPOS=str(remede[0]),OM_DEUX=str(remede[1])); place(); bons=0
        for n in range(6):
            devant_note(); f=fen('Notepad'); h=u.FindWindowExW(H(f[0]),None,'Edit',None); u.SendMessageW(H(h),0x0C,0,C.c_wchar_p('')); a=hote()
            if remede=='fermer': silence('taskkill /f /im TextInputHost.exe'); time.sleep(1)
            presser(WIN,0xBE); attendre(barre_windows,25)
            if remede=='fermer-pendant': time.sleep(1); silence('taskkill /f /im TextInputHost.exe')
            time.sleep(12); b=hote()
            if remede=='deux': presser(WIN,0xBE); time.sleep(3)
            ok,t=essayer(); bons+=ok; dire('REMEDE',remede,n,ok,t,'avant',a,'ensuite',b); presser(0,0x1B); en_attente(90); dire('   parti',hote())
        dire('PANNEAU remède',remede,bons,'sur 6'); commande('--quitter'); attendre(explorateur_la,15); time.sleep(6)
def essai_final():
    def ecarter():
        while True: silence('taskkill /f /im wsl.exe'); time.sleep(.7)
    import threading; threading.Thread(target=ecarter,daemon=True).start()
    silence('reg add "HKCU\\Software\\Microsoft\\Clipboard" /v EnableClipboardHistory /t REG_DWORD /d 1 /f')
    def vider():
        f=fen('Notepad'); h=u.FindWindowExW(H(f[0]),None,'Edit',None); u.SendMessageW(H(h),0x0C,0,C.c_wchar_p(''))
    def copier(t):
        S.run(['powershell','-NoProfile','-Command',f"Set-Clipboard '{t}'"],timeout=30,creationflags=0x08000000,**RIEN); time.sleep(1)
    place()
    for nom,vk in ('point',0xBE),('V',0x56),('H',0x48):
        bons=0; fois=2 if nom=='H' else 8
        for n in range(fois):
            devant_note(); vider(); mot=f'colle{n}'
            if nom=='V': copier(mot); copier('autre'); devant_note()
            presser(WIN,vk); attendre(barre_windows,25); time.sleep(9); photo(f'final-{nom}-{n}')
            if nom=='point': [presser(0,k) for k in (0x53,0x4D,0x49,0x4C,0x45)]; time.sleep(2)
            if nom=='V': presser(0,0x28); time.sleep(.4)
            if nom!='H': presser(0,0x0D); time.sleep(1.5)
            presser(0,0x1B); time.sleep(.4); t=texte_note(); ok=any(ord(c)>0x2000 for c in t) if nom=='point' else mot in t or 'autre' in t; bons+=ok; dire('FINAL',nom,n,ok,ascii(t),classe(u.GetForegroundWindow() or 0)); en_attente(90)
        if nom!='H': verifier(f'PANNEAU {nom} : écrit dans le Bloc-notes, {fois} fois',bons>=fois-1,bons)
    journal(30)
exec(compile(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'saisie_essai.py'),encoding='utf-8').read(),'saisie_essai.py','exec'))
f_={'emojis':essai_emojis,'presse':essai_presse,'admin':essai_admin,'ecransS':essai_ecrans_saisie,'final':essai_final,'remedesC':essai_remedes,'remedesA':essai_remedes,'remedesB':essai_remedes,'variantesA':essai_variantes,'variantesB':essai_variantes,'variantesC':essai_variantes,'memoire':essai_memoire,'messages':essai_messages,'ecrans':essai_ecrans,'balayage':essai_balayage,'menu':essai_menu,'capture':essai_capture,'autres':essai_autres,'revient':essai_revient,'ouvertures2':essai_ouvertures2}.get(ETAPE)
if f_:
    try: f_()
    except Exception:
        import traceback; traceback.print_exc(file=sys.stdout); verifier(f'{ETAPE} est allé au bout',False); photo('erreur'); journal(30)
    if nos(): commande('--quitter')
if not des('explorer.exe'): S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN); time.sleep(3)
print(f'\n===== BILAN {ETAPE}\n{sum(1 for o,_ in BILAN if o)} réussis, {sum(1 for o,_ in BILAN if not o)} ratés',[q for o,q in BILAN if not o])
