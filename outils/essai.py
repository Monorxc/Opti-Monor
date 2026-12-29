"""Premier regard : y a-t-il un vrai bureau ici, et que se passe-t-il quand l'Explorateur s'en va ?"""
from commun import *
import threading
titre('La machine')
b=C.create_unicode_buffer(64); u.GetUserObjectInformationW(u.GetThreadDesktop(k.GetCurrentThreadId()),2,b,128,None); s=W.DWORD(); k.ProcessIdToSessionId(os.getpid(),C.byref(s))
dire('bureau',b.value,'session',s.value,'Windows',sys.getwindowsversion().build,os.environ.get('PROCESSOR_ARCHITECTURE'),'administrateur',sh.IsUserAnAdmin(),'écran',u.GetSystemMetrics(0),u.GetSystemMetrics(1))
print(ps1("(Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion') | Select ProductName,EditionID,DisplayVersion,UBR | Format-List; (Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon') | Select Shell,AutoRestartShell | Format-List; query session; Test-Path C:\\Windows\\System32\\CustomShellHost.exe"))
def etat(t=''): f=u.GetShellWindow(); dire('état',t,': bureau',f and (classe(f),nom_de(pid_de(f))),'barre',bool(trouver('Shell_TrayWnd')),'explorateurs',[(x['pid'],x['ses'],x['fils']) for x in des('explorer.exe')])
etat()
if not trouver('Shell_TrayWnd'):
    dire("pas d'Explorateur : on l'ouvre"); S.Popen(['explorer.exe']); dire('barre après',attendre(lambda:trouver('Shell_TrayWnd'),60)); time.sleep(20); etat()
if not trouver('Shell_TrayWnd'): montrer_fenetres(); photo('sans-barre'); raise SystemExit('aucun vrai bureau ici')
time.sleep(30); photo('1-avant'); montrer_fenetres('avant')
ESSAIS=[('Paramètres','ms-settings:sound','SystemSettings.exe'),('Calculatrice','shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App',None),('Bloc-notes','notepad.exe',None),('Dossier (ShellExecute)','C:\\Windows\\Fonts\\..\\Web',None),('Réglages rapides','ms-actioncenter:controlcenter/&showFooter=true',None)]
def lancer(q): sh.ShellExecuteW.restype=C.c_void_p; return sh.ShellExecuteW(None,None,q,None,None,1)
def ouvertures(t):
    titre('Ouvrir des choses, '+t)
    for n,q,_ in ESSAIS:
        a=set(fenetres()); av={x['pid'] for x in processus()}; r=lancer(q); d=attendre(lambda:[f for f in set(fenetres())-a if rect(f)[2]-rect(f)[0]>100],15); time.sleep(2)
        nv=[(classe(f),texte(f)[:40],nom_de(pid_de(f))) for f in set(fenetres())-a if rect(f)[2]-rect(f)[0]>50]; dire(n,': rend',r,'fenêtre en',d,'s',nv,'| nouveaux',sorted({x['nom'] for x in processus() if x['pid'] not in av})); etat()
        photo(t.replace(' ','-')+'-'+n.split()[0])
        for f in set(fenetres())-a: 
            if classe(f) in('ApplicationFrameWindow','CabinetWClass','Notepad'): u.PostMessageW(f,0x10,0,0)
        time.sleep(3)
ouvertures('avec Explorateur')
time.sleep(20); avant=releve('avec Explorateur, au repos',8)
titre("Demander à l'Explorateur de partir"); dire('parti en',quitter_explorateur())
for i in range(6): etat(f'{i*5} s'); time.sleep(5)
montrer_fenetres('sans Explorateur'); photo('2-sans'); time.sleep(20); sans=releve('sans Explorateur ni remplaçant',8)
# Un remplaçant minuscule : une fenêtre de bureau
u.SetShellWindow.argtypes=[H]; u.SetTaskmanWindow.argtypes=[H]; u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,W.HMENU,W.HINSTANCE,C.c_void_p]
pret=threading.Event()
def bureau():
    f=u.CreateWindowExW(0x80,'Static','bureau',0x90000000,0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1),None,None,None,None); u.SetWindowPos.argtypes=[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; u.SetWindowPos(f,1,0,0,0,0,0x13); dire('SetShellWindow',u.SetShellWindow(f),C.get_last_error(),'SetTaskmanWindow',u.SetTaskmanWindow(f)); pret.set(); m=W.MSG()
    while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
ouvertures('sans rien')
if trouver('Shell_TrayWnd'): dire("l'Explorateur est redevenu l'interface tout seul : on le referme",quitter_explorateur()); time.sleep(5)
threading.Thread(target=bureau,daemon=True).start(); pret.wait(5); etat('notre fenêtre de bureau')
ouvertures('avec notre bureau')
etat('après'); montrer_fenetres()
titre('Relancer l\'Explorateur')
for x in des('explorer.exe'): dire('encore là',x)
S.Popen(['explorer.exe']); dire('barre revenue en',attendre(lambda:trouver('Shell_TrayWnd'),40)); time.sleep(5); etat(); photo('3-relance-notre-bureau-encore-la')
time.sleep(60); releve('Explorateur relancé',5)
