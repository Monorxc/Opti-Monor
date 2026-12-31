"""Quand l'hôte est-il vraiment prêt ? Et que dit Windows quand un autre programme demande une application sans lui ?"""
from base import *
import datetime
silence('reg','add',r'HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE','/v','DisablePrivacyExperience','/t','REG_DWORD','/d','1','/f')
R32=r'C:\Windows\System32\ShellAppRuntime.exe'; T0=time.time(); o=C.windll.ole32; o.CoInitializeEx(None,2)
class G(C.Structure): _fields_=[('a',C.c_uint32),('b',C.c_uint16),('c',C.c_uint16),('d',C.c_ubyte*8)]
def g(s): x=G(); o.CLSIDFromString(C.c_wchar_p(s),C.byref(x)); return x
IMM,IU=g('{C2F03A33-21F5-47FA-B4BB-156362A2F239}'),g('{00000000-0000-0000-C000-000000000046}')
def immersif():
    p=C.c_void_p(); h=o.CoCreateInstance(C.byref(IMM),None,4,C.byref(IU),C.byref(p))
    if p.value: C.WINFUNCTYPE(C.c_ulong,C.c_void_p)(C.cast(C.cast(p,C.POINTER(C.c_void_p))[0],C.POINTER(C.c_void_p))[2])(p)
    return h==0
SIGNES={'place':lambda p: u.GetShellWindow() and pid_de(u.GetShellWindow())==p,'gestionnaire':lambda p: trouver('ApplicationManager_DesktopShellWindow'),'touche':lambda p: trouver('TaskmanWndClass'),'immersif':lambda p: immersif(),'bord':lambda p: trouver('EdgeUiInputTopWndClass'),'jeux':lambda p: trouver('GamingFallbackWindow'),'postures':lambda p: trouver('Postures Broadcast Listener Class'),'menu':lambda p: des('StartMenuExperienceHost.exe'),'experience':lambda p: des('ShellExperienceHost.exe')}
def hote(jusqu,s=12):
    p=S.Popen([R32],**RIEN); d=time.time(); vus={}
    while time.time()-d<s:
        for n,q in SIGNES.items():
            if n not in vus and q(p.pid): vus[n]=round(time.time()-d,2)
        if all(j in vus for j in jusqu): break
        time.sleep(.01)
    return p,vus
titre('L\'Explorateur part'); dire(quitter_explorateur())
p,v=hote(SIGNES,10); dire('chronologie complète',v); tuer('ShellAppRuntime.exe'); time.sleep(1)
A=[('Paramètres','ms-settings:','SystemSettings.exe'),('Calculatrice','calculator:','CalculatorApp.exe'),('Horloge','ms-clock:','Time.exe')]
if not [x for x in ps1('(Get-AppxPackage *WindowsCalculator*).Name').split()]: A=A[:1]
MODES=[('tout de suite',['place'],0,0),('immersif',['place','immersif'],0,0),('gestionnaire',['place','gestionnaire'],0,0),('une seconde de plus',['place','immersif'],1,0),('cadres neufs',['place','immersif'],0,1),('cadres neufs, une seconde',['place','immersif'],1,1)]
BIL={}
for tour in range(int(sys.argv[2]) if len(sys.argv)>2 else 8):
    for nom,sig,de_plus,neufs in MODES:
        if time.time()-T0>560: break
        n,q,exe=A[tour%len(A)]
        if neufs: tuer('ApplicationFrameHost.exe')
        p,v=hote(sig); time.sleep(de_plus); r=lancer('execute',q,7); redo=None
        if not r['ok']:
            N=noms(); dire('  raté :',nom,n,'réponse',r['reponse'],'programme',len(des(exe)),'cachées',r['cachees'],'hôte',p.poll()); r2=lancer('execute',q,7); redo=r2['delai']
            if not redo: silence('taskkill','/f','/im',exe); redo=('programme arrêté, puis',lancer('execute',q,7)['delai'])
        BIL.setdefault(nom,[]).append(r['delai']); dire(tour,nom,n,v,'fenêtre',r['delai'],'' if redo is None else ('redemandée',redo)); time.sleep(1); tuer('ShellAppRuntime.exe'); time.sleep(.6)
titre('Résultat'); [print('  ',n,sum(x is not None for x in v),'sur',len(v),v) for n,v in BIL.items()]
titre('Ce que Windows écrit quand un autre programme demande sans hôte')
C_=['Microsoft-Windows-TWinUI/Operational','Microsoft-Windows-Immersive-Shell/Operational','Microsoft-Windows-AppModel-Runtime/Admin','Microsoft-Windows-Apps/Microsoft-Windows-TWinUI/Operational','Application']
print(ps1("Get-WinEvent -ListLog *TWinUI*,*Immersive*,*AppModel*,*ShellCore*,*AppReadiness* -ErrorAction SilentlyContinue | % { \"$($_.LogName) actif=$($_.IsEnabled) $($_.RecordCount)\" }"))
for n,q,exe in A[:2]:
    silence('taskkill','/f','/im',exe); d=datetime.datetime.now(); r=lancer('execute',q,62); dire(n,court(r)); e=ps1("$d=[datetime]'"+d.isoformat()+"'; Get-WinEvent -ListLog *TWinUI*,*Immersive-Shell*,*AppModel-Runtime*,*Shell-Core* -ErrorAction SilentlyContinue | ? RecordCount | % { Get-WinEvent -FilterHashtable @{LogName=$_.LogName;StartTime=$d} -ErrorAction SilentlyContinue } | sort TimeCreated | % { \"$([math]::Round(($_.TimeCreated-$d).TotalSeconds,1))s pid=$($_.ProcessId) $($_.LogName) $($_.Id) $($_.Message -replace '\\s+',' ')\" }"); print('\n'.join(l[:330] for l in e.splitlines()[:45]))
titre('Retour'); S.Popen([r'C:\Windows\explorer.exe'],**RIEN); dire(attendre(explorateur_la,40))
