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
S.Popen([os.path.join(os.environ['SystemRoot'],'explorer.exe')],**RIEN); time.sleep(3)
print(f'\n===== BILAN {ETAPE}\n{sum(1 for o,_ in BILAN if o)} réussis, {sum(1 for o,_ in BILAN if not o)} ratés',[q for o,q in BILAN if not o])
