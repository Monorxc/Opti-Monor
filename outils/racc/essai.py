"""Deuxième regard : l'Explorateur part-il vraiment ? Ouvrir un dossier, Paramètres, les touches, les notifications, sans lui puis avec la partie immersive."""
from commun import *
ICI=os.path.dirname(os.path.abspath(__file__)); etapes=sys.argv[2:]
def etat(t=''): f=u.GetShellWindow(); dire('état',t,': bureau',f and (classe(f),nom_de(pid_de(f))),'barre',bool(trouver('Shell_TrayWnd')),'explorateurs',[(x['pid'],x['fils'],x['privee']//1024) for x in des('explorer.exe')])
def lancer(q,p=None): sh.ShellExecuteW.restype=C.c_void_p; return sh.ShellExecuteW(None,None,q,p,None,1)
b=C.c_int()
dwm=C.WinDLL('dwmapi'); dwm.DwmGetWindowAttribute.argtypes=[H,W.DWORD,C.c_void_p,W.DWORD]
def masquee(f): b=C.c_int(); dwm.DwmGetWindowAttribute(f,14,C.byref(b),4); return b.value
def voir(a): return [f for f in set(fenetres())-a if rect(f)[2]-rect(f)[0]>50 and not masquee(f)]
class KI(C.Structure): _fields_=[('vk',W.WORD),('sc',W.WORD),('fl',W.DWORD),('t',W.DWORD),('x',C.c_size_t),('p',W.DWORD*2)]
class IN(C.Structure): _fields_=[('type',W.DWORD),('ki',KI)]
def touche(v,bas): i=IN(1,KI(v,u.MapVirtualKeyW(v,0),(0 if bas else 2)|(1 if v in(0x5B,0x25,0x26,0x27,0x28) else 0),0,0)); return u.SendInput(1,C.byref(i),C.sizeof(IN))
def frapper(*v):
    for x in v: touche(x,1); time.sleep(.03)
    for x in reversed(v): touche(x,0); time.sleep(.03)
def partir():
    r=quitter_explorateur(30); dire('Explorateur parti en',r); etat('après le départ')
    if r[0] is None:
        for x in des('explorer.exe'): dire('fenêtres restantes',[(classe(f),texte(f),masquee(f)) for f in fenetres(False) if pid_de(f)==x['pid']][:30])
    return r[0] is not None
def revenir():
    d=time.time(); S.Popen(['explorer.exe']); dire('barre revenue en',attendre(lambda:trouver('Shell_TrayWnd'),60),'s, bureau en',attendre(lambda:trouver('Progman') and u.GetShellWindow()==trouver('Progman'),30)); time.sleep(12); etat('revenu')
def dossier(t):
    a=set(fenetres()); m=releve(f'{t} : avant un dossier',5,1); r=lancer('C:\\Windows\\Web'); d=attendre(lambda:voir(a),15); time.sleep(6); dire(t,': dossier ouvert en',d,[(classe(f),texte(f),nom_de(pid_de(f))) for f in voir(a)]); etat('dossier ouvert'); o_=releve(f'{t} : dossier ouvert',5,1)
    for f in voir(a): u.PostMessageW(f,0x10,0,0)
    for s in(3,10,30,30): time.sleep(s); etat(f'fermé, {s} s de plus')
    z=releve(f'{t} : dossier refermé',5,1); dire('DOSSIER',t,f': ouvert {o_[0]-m[0]:+.0f} Mo validés {o_[1]-m[1]:+.0f} physiques, refermé {z[0]-m[0]:+.0f} et {z[1]-m[1]:+.0f}')
def interface(nom,*o_):
    j=os.path.join(SORTIE,f'interface-{nom}.txt'); p=S.Popen([sys.executable,os.path.join(ICI,'interface.py'),j,*o_]); time.sleep(6); etat(f'interface {nom}, code {p.poll()}'); print(open(j,encoding='utf-8').read()); return p,j
def essayer(nom,j):
    for q in('ms-settings:sound','ms-settings:'):
        a=set(fenetres()); r=lancer(q); d=attendre(lambda:voir(a),12); time.sleep(2); dire(nom,q,'rend',r,'visible en',d,[(classe(f),texte(f),nom_de(pid_de(f)),rect(f)) for f in voir(a)])
    photo(nom+'-parametres'); [u.PostMessageW(f,0x10,0,0) for f in voir(a)]; time.sleep(2)
    # Notification
    print(ps1("[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]>$null;$x=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent(1);$x.GetElementsByTagName('text').Item(0).AppendChild($x.CreateTextNode('Essai de notification'))>$null;[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($x));'envoyée'")); time.sleep(1.5); photo(nom+'-notification')
    # Touches
    n1=S.Popen(['notepad.exe']); time.sleep(3); n2=S.Popen(['mspaint.exe'] if os.path.exists('C:/Windows/System32/mspaint.exe') else ['charmap.exe']); time.sleep(3); d1=texte(u.GetForegroundWindow()); touche(0x12,1); touche(9,1); time.sleep(.05); touche(9,0); time.sleep(.8); photo(nom+'-alt-tab'); touche(0x12,0); time.sleep(1); dire(nom,'Alt + Tab : de',d1,'à',texte(u.GetForegroundWindow()))
    for t,v in(('Windows',(0x5B,)),('Ctrl+Echap',(0x11,0x1B)),('Win+E',(0x5B,0x45)),('Win+Maj+S',(0x5B,0x10,0x53)),('Win+I',(0x5B,0x49)),('Win+gauche',(0x5B,0x25)),('Win+Tab',(0x5B,9)),('Win+V',(0x5B,0x56)),('Win+A',(0x5B,0x41)),('Win+R',(0x5B,0x52))):
        a=set(fenetres()); n=len(open(j,encoding='utf-8').read()) if j else 0; r0=rect(u.GetForegroundWindow()); frapper(*v); time.sleep(2.5); dire(nom,t,'->',[(classe(f),texte(f)[:30],nom_de(pid_de(f))) for f in voir(a)],'devant',texte(u.GetForegroundWindow())[:30],'déplacée' if rect(u.GetForegroundWindow())!=r0 else '',repr(open(j,encoding='utf-8').read()[n:]) if j else ''); 
        if t in('Win+Maj+S','Win+A','Windows'): photo(nom+'-'+t.replace('+','-'))
        frapper(0x1B); time.sleep(.7)
    for x in(n1,n2): x.kill()
etat('au début'); time.sleep(30)
titre('Explorateur là'); av=releve('avec Explorateur, au repos',8); essayer('avec',None); dossier('avec Explorateur')
titre('Départ, rien d\'ouvert depuis sa relance'); 
if not partir(): 
    revenir(); time.sleep(20); titre('Deuxième demande, à un Explorateur tout neuf'); partir()
time.sleep(25); etat('25 s après'); sa=releve('sans Explorateur',8); dire(f'GAIN brut {av[0]-sa[0]:.0f} Mo validés, {av[1]-sa[1]:.0f} Mo physiques')
for nom,o_ in(('simple',()),('immersif',('immersif',))):
    titre('Interface '+nom); p,j=interface(nom,*o_); time.sleep(10); releve('interface '+nom,5)
    if p.poll() is None: essayer(nom,j); dossier('interface '+nom)
    print(open(j,encoding='utf-8').read()[-1500:]); p.kill(); time.sleep(3)
titre('Retour'); revenir(); time.sleep(40); releve('Explorateur revenu',8)
titre('Trois tours de plus, rien d\'ouvert')
for i in range(3): a=releve(f'tour {i} avec',5,1); ok=partir(); time.sleep(20); b=releve(f'tour {i} sans',5,1); dire(f'TOUR {i} parti {ok} : {a[0]-b[0]:.0f} Mo validés, {a[1]-b[1]:.0f} Mo physiques'); revenir(); time.sleep(40)
