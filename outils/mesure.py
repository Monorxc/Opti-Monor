"""Qui s'ouvre sans l'Explorateur, par quelle voie, et que sait faire ShellAppRuntime à sa place."""
from base import *
import winreg
silence('reg','add',r'HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE','/v','DisablePrivacyExperience','/t','REG_DWORD','/d','1','/f')
R32=r'C:\Windows\System32\ShellAppRuntime.exe'
def lire(cle,nom,ou=winreg.HKEY_LOCAL_MACHINE):
    try:
        with winreg.OpenKey(ou,cle) as c: return winreg.QueryValueEx(c,nom)[0]
    except OSError: return None
def marques():
    v=[]
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo') as c:
            for n in range(20):
                try: s=winreg.EnumKey(c,n)
                except OSError: break
                with winreg.OpenKey(c,s) as d:
                    for m in range(80):
                        try: v.append(s+'/'+winreg.EnumKey(d,m))
                        except OSError: break
    except OSError: pass
    return [x for x in v if 'Has' in x]
V=r'SOFTWARE\Microsoft\Windows NT\CurrentVersion'
titre('Machine'); dire(lire(V,'ProductName'),lire(V,'CurrentBuild'),lire(V,'UBR'),'EnableLUA',lire(r'SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System','EnableLUA'),'administrateur',bool(sh.IsUserAnAdmin()),'ShellAppRuntime',os.path.exists(R32),'marques',marques(),'relance automatique',lire(V+r'\Winlogon','AutoRestartShell'))
A=ps1(open(os.path.join(ICI,'apps.ps1'),encoding='utf-8').read())
try: A=json.loads(A[A.index('['):])
except ValueError: dire('liste illisible',A[:800]); A=[]
for a in A: print('   ',a['id'],'|',a['nom'],'| hôte',a['hote'],'| entrée',a['entree'],a['comportement'],a['confiance'],'|',a['exe'],'| alias',a['alias'],'| protocoles',(a['protocoles'] or [])[:4],'|',a['version'],flush=True)
VOULUES=['immersivecontrolpanel','WindowsCalculator','WindowsNotepad','Paint','WindowsTerminal','ScreenSketch','WindowsAlarms','Photos','WindowsStore_','WindowsCamera','ZuneMusic','StickyNotes']
ici=[next((a for a in A if v in a['id']),None) for v in VOULUES]; ici=[a for a in ici if a]
PROTO={'immersivecontrolpanel':'ms-settings:','WindowsCalculator':'calculator:','WindowsStore_':'ms-windows-store:','WindowsAlarms':'ms-clock:','ScreenSketch':'ms-screensketch:','WindowsCamera':'microsoft.windows.camera:'}
def tableau(phase,s,voies=('execute','active','alias','proto'),liste=None):
    titre('Tableau, '+phase)
    for a in liste or ici:
        for v in voies:
            q='shell:AppsFolder\\'+a['id'] if v=='execute' else a['id']
            if v=='alias':
                q=(a['alias'] or [None])[0]
                if not q: continue
            if v=='proto':
                q=next((p for n,p in PROTO.items() if n in a['id']),None)
                if not q: continue
            r=lancer('execute' if v=='proto' else v,q,s); dire(f"{phase:11}|{'oui' if r['ok'] else 'NON'}|{a['nom'][:22]:22}|{v:8}|",court(r))
        silence('taskkill','/f','/im',os.path.basename((a['exe'] or 'x').replace('/','\\')))
tableau('avec',14); photo('avec')
titre('Il part'); dire('parti en',quitter_explorateur(),'bureau',qui(u.GetShellWindow()),'touche Windows',qui(u.GetTaskmanWindow()))
if explorateur_la(): dire('il n\'est pas parti'); tuer('explorer.exe'); time.sleep(3)
tableau('sans',7)
# Combien de temps Windows attend avant d'abandonner, et ce qui bouge pendant ce temps.
r=lancer('execute','ms-settings:',75); dire('Paramètres, jusqu\'au bout',court(r)); r=lancer('active',next((a['id'] for a in A if 'Calculator' in a['id']),'x!x'),75); dire('Calculatrice, jusqu\'au bout',court(r)); photo('sans')
titre('Les anciens panneaux de Windows, sans l\'Explorateur')
for q in('mmsys.cpl','ncpa.cpl','desk.cpl','powercfg.cpl','appwiz.cpl','sysdm.cpl','main.cpl','timedate.cpl','fsquirt.exe'): r=lancer('execute',q,7); dire(q,'|','oui' if r['ok'] else 'NON','|',court(r)); tuer('explorer.exe')
titre('ShellAppRuntime, personne à la place')
def etat(q): dire(q,'| bureau',qui(u.GetShellWindow()),'| touche',qui(u.GetTaskmanWindow()),'| barre',[(classe(f),nom_de(pid_de(f))) for f in [trouver('Shell_TrayWnd')] if f],'| mémoire',memoire('ShellAppRuntime.exe','ShellExperienceHost.exe','StartMenuExperienceHost.exe','ApplicationFrameHost.exe','TextInputHost.exe','SearchHost.exe','RuntimeBroker.exe','ShellHost.exe'))
def hote(s=12):
    P0={x['pid'] for x in processus()}; d=time.time(); p=S.Popen([R32],**RIEN); t=attendre(lambda: p.poll() is not None or u.GetShellWindow() and pid_de(u.GetShellWindow())==p.pid,s,.01); return p,t
ACHOISIR=[a for a in ici if any(n in a['id'] for n in('controlpanel','Calculator','WindowsStore_','Alarms','Notepad'))]
if os.path.exists(R32):
    a0=set(fenetres(False)); p,t=hote(); dire('en',t,'code',p.poll()); etat('tout de suite')
    r=lancer('execute','ms-settings:',20); dire('Paramètres aussitôt',court(r)); time.sleep(3); etat('après'); N=noms(); print('   ses fenêtres :'); [print('      ',classe(f),repr(texte(f)[:30]),rect(f),'visible' if u.IsWindowVisible(f) else '','masquée' if masquee(f) else '',N.get(pid_de(f))) for f in set(fenetres(False))-a0 if N.get(pid_de(f))=='ShellAppRuntime.exe']
    tableau('hôte',14,liste=ACHOISIR); photo('hote'); etat('après le tableau')
    titre('L\'hôte s\'en va, une application ouverte'); r=lancer('execute','ms-settings:',20,garder=True); f=r['f']; dire(court(r)); tuer('ShellAppRuntime.exe'); time.sleep(1); dire('Paramètres :','vit' if f and u.IsWindow(f) else 'fermée','visible' if f and u.IsWindowVisible(f) and not masquee(f) else 'invisible',f and rect(f)); time.sleep(4); photo('hote-parti'); dire('5 s après','vit' if f and u.IsWindow(f) else 'fermée','masquée' if f and masquee(f) else 'montrée','explorer',len(des('explorer.exe'))); etat('5 s après')
    p,t=hote(); dire('l\'hôte revient en',t); time.sleep(1.5); dire('la même fenêtre','vit' if f and u.IsWindow(f) else 'fermée','masquée' if f and masquee(f) else 'montrée'); photo('hote-revenu'); f and fermer([f]); r=lancer('execute','ms-settings:',20); dire('Paramètres après son retour',court(r))
    tuer('ShellAppRuntime.exe'); time.sleep(1); etat('reste')
    titre('Demandées avant que l\'hôte soit là')
    silence('taskkill','/f','/im','SystemSettings.exe')
    for n,q in(('Paramètres','ms-settings:'),('Calculatrice','calculator:')):
        E=[]; EV=C.WINFUNCTYPE(None,C.c_void_p,W.DWORD,H,W.LONG,W.LONG,W.DWORD,W.DWORD); d0=time.time()
        @EV
        def ev(_,e,f,ob,en,th,ms):
            if ob==0 and en==0 and f and len(E)<4000:
                c=classe(f)
                if c in('ApplicationFrameWindow','Windows.UI.Core.CoreWindow','ApplicationFrameTitleBarWindow') : E.append((round(time.time()-d0,2),hex(e),c,texte(f)[:20],pid_de(f)))
        fil_fini=[]
        def ecouter():
            u.SetWinEventHook.restype=C.c_void_p; h=u.SetWinEventHook(0x8000,0x8018,None,ev,0,0,0); m=W.MSG()
            while not fil_fini:
                while u.PeekMessageW(C.byref(m),None,0,0,1): u.DispatchMessageW(C.byref(m))
                time.sleep(.01)
            u.UnhookWinEvent(C.c_void_p(h))
        T=threading.Thread(target=ecouter,daemon=True); T.start(); avant=montrees(); x=S.Popen([sys.executable,'-S',LANCEUR,'execute',q,os.path.abspath('rep-avant.txt')],**RIEN); d=time.time(); time.sleep(5); N=noms(); print('   événements en 5 s :',[(*e[:4],N.get(e[4])) for e in E][:24]); p,t=hote(); v=attendre(lambda: [f for f in montrees()-avant if classe(f)=='ApplicationFrameWindow'],50); dire(n,'demandée, puis l\'hôte 5 s après, prêt en',t,'| fenêtre après encore',v,'| réponse',x.poll(),'à',round(time.time()-d,1)); fil_fini.append(1); T.join(2)
        photo('avant-'+n[:4]); fermer([f for f in montrees()-avant if classe(f)=='ApplicationFrameWindow']); time.sleep(1); tuer('ShellAppRuntime.exe'); silence('taskkill','/f','/im','SystemSettings.exe'); silence('taskkill','/f','/im','CalculatorApp.exe'); time.sleep(1)
    titre('Dix fois de suite, l\'hôte ouvert et refermé à chaque fois')
    for i in range(10):
        p,t=hote(); d=time.time(); r=lancer('execute','ms-settings:' if i%2 else 'calculator:',25); tuer('ShellAppRuntime.exe'); time.sleep(.5); dire(i,'hôte en',t,'ouverte' if r['ok'] else 'RATÉE',r['delai'],r['reponse'],'| explorer',len(des('explorer.exe')),'| reste',memoire('ShellExperienceHost.exe','StartMenuExperienceHost.exe','ApplicationFrameHost.exe','TextInputHost.exe'))
    titre('Un bureau à nous tient déjà la place'); W0=u.CreateWindowExW; W0.restype=H; W0.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,C.c_void_p,C.c_void_p,C.c_void_p]; f=W0(0x80,'STATIC','x',0x90000000,0,0,800,600,None,None,None,None); dire('prise',u.SetShellWindow(f)); p,t=hote(6); dire('code',p.poll(),'en',t); u.DestroyWindow(f); p,t=hote(6); dire('lâchée : code',p.poll(),'en',t); tuer('ShellAppRuntime.exe')
titre('Retour'); time.sleep(1); explorateur_la() or S.Popen([r'C:\Windows\explorer.exe'],**RIEN); dire('revenu en',attendre(explorateur_la,40)); time.sleep(4); r=lancer('execute','ms-settings:',20); dire('Paramètres',court(r)); etat('fin'); photo('fin')
