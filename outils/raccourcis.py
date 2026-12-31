"""Les raccourcis de Windows : qui les tient, et ce qui en reste sans l'Explorateur. Machines de GitHub seulement."""
from base import *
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
            if any('installées' in l for l in v): ouvert=x; break
    verifier('clic droit sur le logo : le même menu',ouvert,ouvert)
    if ouvert: clic_droit(ouvert,y); time.sleep(.6); photo('menu-x-clic-droit'); presser(0,0x1B); time.sleep(.3)
    theme(True); en_attente(20); devant_note(); presser(WIN,0x58); time.sleep(1); photo('menu-x-sombre'); presser(0,0x44); time.sleep(.6); photo('menu-x-sombre-arreter'); presser(0,0x1B); presser(0,0x1B); theme(False)
    time.sleep(8); memoire('après'); journal(20)
def images(): return sorted(os.listdir(IMAGES)) if os.path.isdir(IMAGES) else []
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
    verifier("l'Explorateur n'est jamais revenu",bureau_a_nous() and not des('explorer.exe'),des('explorer.exe')); time.sleep(8); memoire('après'); journal(20)
    # Le réglage de Windows est respecté.
    commande('--quitter'); attendre(explorateur_la,15); silence('reg add "HKCU\\Control Panel\\Keyboard" /v PrintScreenKeyForSnippingEnabled /t REG_DWORD /d 0 /f'); place(); devant_note(); formats_la(); presser(0,0x2C); time.sleep(1.5); verifier('réglage éteint : Windows copie lui-même',not la() and formats(),formats()); silence('reg delete "HKCU\\Control Panel\\Keyboard" /v PrintScreenKeyForSnippingEnabled /f')
REVIENNENT={'Win+V','Win+.','Win+;','Win+H','Win+W','Win+F','Win+F1','Win+G','Win+Alt+G','Win+Alt+R','Win+Alt+M','Win+Alt+T','Win+Alt+K','Win+Maj+R','Win+Maj+T','Win+Ctrl+S','Win+Ctrl+C','Win+Ctrl+F','Win+I','Win+Pause','Win+Ctrl+N','Touche Calculatrice','Touche Musique'}
def essai_autres():
    place(); memoire('avant'); dire('prises',[n for n,x in table('avec la barre').items() if x=='prise'])
    PHOTOS.update({'Win+N','Win+B','Win+T','Win+Z','Win+Tab','Ctrl+Alt+Tab','Win+Alt+1','Win+Ctrl+D','Win+,','Win+Origine','Win+Alt+haut','Win+U','Win+Alt+D'})
    tour('barre',[x for x in L if x[0] not in REVIENNENT and x[0] not in('Win+E','Win+Maj+S','Win+Ctrl+F4')])
    verifier("l'Explorateur n'est jamais revenu",bureau_a_nous(),des('explorer.exe')); time.sleep(8); memoire('après'); journal(20)
def essai_revient():
    place(); choisis=[x for x in L if x[0] in('Win+V','Win+.','Win+H','Win+G','Win+I','Win+W','Win+Maj+R','Win+Pause','Win+Ctrl+S','Touche Calculatrice')]
    for nom,m,vk,_ in choisis:
        devant_note(); a=vue(); d=time.time(); presser(m,vk); t=attendre(barre_windows,25); time.sleep(9); b=vue(); dire(f'{nom:22} l\'Explorateur revient en {t} s ;',diff(a,b)); photo('revient-'+''.join(c if c.isalnum() else '_' for c in nom)); nettoyer(a); t=en_attente(90); dire('      reparti',t)
    commande('--quitter'); t=attendre(explorateur_la,15); time.sleep(8); r=table('barre fermée'); verifier('toutes les touches sont rendues à Windows',[n for n in('Win+X','Win+D','Win+E','Win+Tab','Win+R') if r[n]=='prise']==['Win+X','Win+D','Win+E','Win+Tab','Win+R'],{n:r[n] for n in('Win+X','Win+D','Win+E','Win+Tab','Win+R','Impr')}); journal(30)
def essai_ouvertures2():
    dire(ps1("$l=New-WinUserLanguageList fr-FR; $l.Add('en-US'); Set-WinUserLanguageList $l -Force; (Get-WinUserLanguageList).InputMethodTips"))
    r=quitter_explorateur(); verifier("l'Explorateur est parti",r[0],r); time.sleep(4)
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
f_={'menu':essai_menu,'capture':essai_capture,'autres':essai_autres,'revient':essai_revient,'ouvertures2':essai_ouvertures2}.get(ETAPE)
if f_:
    try: f_()
    except Exception:
        import traceback; traceback.print_exc(file=sys.stdout); verifier(f'{ETAPE} est allé au bout',False); photo('erreur'); journal(30)
    if nos(): commande('--quitter')
if not des('explorer.exe'): S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN); time.sleep(3)
print(f'\n===== BILAN {ETAPE}\n{sum(1 for o,_ in BILAN if o)} réussis, {sum(1 for o,_ in BILAN if not o)} ratés',[q for o,q in BILAN if not o])
