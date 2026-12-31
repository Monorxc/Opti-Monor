"""Ce que devient chaque chose sans l'Explorateur : fenêtres des autres bureaux, touches, gestes de base."""
from commun import *
ICI=os.path.dirname(os.path.abspath(__file__)); dw=C.WinDLL('dwmapi')
dw.DwmGetWindowAttribute.argtypes=[H,W.DWORD,C.c_void_p,W.DWORD]; dw.DwmSetWindowAttribute.argtypes=[H,W.DWORD,C.c_void_p,W.DWORD]
for n,a in [('ShowWindowAsync',[H,C.c_int]),('IsIconic',[H]),('IsHungAppWindow',[H]),('SetForegroundWindow',[H]),('RegisterHotKey',[H,C.c_int,W.UINT,W.UINT]),('UnregisterHotKey',[H,C.c_int])]: getattr(u,n).argtypes=a
u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]; u.SetPropW.argtypes=[H,W.LPCWSTR,C.c_void_p]
if len(sys.argv)>3:
    f=int(sys.argv[2]); C.set_last_error(0); a=(u.SetPropW(f,'OptiMonor.Refus',1),C.get_last_error()); C.set_last_error(0); b=(u.ShowWindowAsync(f,0),C.get_last_error()); C.set_last_error(0); u.SetWindowPos.argtypes=[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; c=(u.SetWindowPos(f,None,0,0,0,0,0x4097),C.get_last_error())
    k.GetProcessTimes.argtypes=[C.c_void_p]*5; p=k.OpenProcess(0x1000,False,pid_de(f)); x=[C.c_ulonglong() for _ in range(4)]; d=bool(p and k.GetProcessTimes(p,*[C.byref(y) for y in x])); open(sys.argv[3]+'.t','w').write(f'marque {a}, ShowWindowAsync {b}, SetWindowPos {c}, naissance lue {d}'); os.replace(sys.argv[3]+'.t',sys.argv[3]); os._exit(0)
def moyen(r,f):
    ad=C.WinDLL('advapi32',use_last_error=True); V=C.c_void_p; k.GetCurrentProcess.restype=V; j,n=V(),V()
    class SA_(C.Structure): _fields_=[('sid',V),('a',W.DWORD)]
    class SI_(C.Structure): _fields_=[('cb',W.DWORD),('r',W.LPWSTR),('bureau',W.LPWSTR),('t',W.LPWSTR)]+[(x,W.DWORD) for x in 'abcdefgh']+[('w',W.WORD),('z',W.WORD),('y',V),('i',V),('o',V),('e',V)]
    class PI_(C.Structure): _fields_=[('p',V),('f',V),('pid',W.DWORD),('tid',W.DWORD)]
    ad.OpenProcessToken.argtypes=[V,W.DWORD,V]; ad.DuplicateTokenEx.argtypes=[V,W.DWORD,V,C.c_int,C.c_int,V]; ad.SetTokenInformation.argtypes=[V,C.c_int,V,W.DWORD]; ad.CreateProcessAsUserW.argtypes=[V,W.LPCWSTR,W.LPWSTR,V,V,W.BOOL,W.DWORD,V,W.LPCWSTR,V,V]
    ad.OpenProcessToken(k.GetCurrentProcess(),0xF01FF,C.byref(j)); ad.DuplicateTokenEx(j,0xF01FF,None,2,1,C.byref(n)); sid=V(); ad.ConvertStringSidToSidW(C.c_wchar_p('S-1-16-8192'),C.byref(sid)); e=SA_(sid,0x20); ad.SetTokenInformation(n,25,C.byref(e),C.sizeof(e)+12)
    si=SI_(); si.cb=C.sizeof(si); pi=PI_(); l=C.create_unicode_buffer(S.list2cmdline([sys.executable,os.path.abspath(__file__),SORTIE,str(f),r])); return ad.CreateProcessAsUserW(n,None,l,None,None,False,0x08000000,None,None,C.byref(si),C.byref(pi))
BILAN=[]
def note(q,r): BILAN.append(f'{q} : {r}'); dire(q,':',r)
class KI(C.Structure): _fields_=[('t',W.DWORD),('z',W.DWORD),('vk',W.WORD),('sc',W.WORD),('fl',W.DWORD),('tm',W.DWORD),('ex',C.c_void_p),('pad',C.c_byte*8)]
def touches(*v):
    e=(0x5b,0x25,0x26,0x27,0x28)
    l=[(x,0) for x in v]+[(x,2) for x in reversed(v)]
    t=(KI*len(l))(*[KI(1,0,x,0,f|(1 if x in e else 0),0,None) for x,f in l]); n=u.SendInput(len(l),t,C.sizeof(KI))
    if n!=len(l): note('BANC FAUX : touches acceptées',(n,len(l),C.sizeof(KI)))
CTRL,WIN,ALT,MAJ,TAB=0x11,0x5b,0x12,0x10,9
def masque(f): m=W.DWORD(); r=dw.DwmGetWindowAttribute(f,14,C.byref(m),4); return m.value if r==0 else 'mort'
def temoins(): return {texte(f).split(' ',1)[1]:f for f in fenetres(False) if classe(f)=='Temoin' and texte(f).startswith('Témoin')}
def ouvrir(nom,sorte):
    S.Popen([sys.executable,os.path.join(ICI,'temoin.py'),nom,sorte]); attendre(lambda: nom in temoins(),20); time.sleep(.6); return temoins().get(nom)
def etat(): return {n:('visible' if u.IsWindowVisible(f) else 'cachée')+('/réduite' if u.IsIconic(f) else '')+f'/masque {masque(f)}' for n,f in sorted(temoins().items())}
def dossiers(): return [(texte(f),bool(u.IsWindowVisible(f)),masque(f)) for f in fenetres(False) if classe(f)=='CabinetWClass']
def ordre(): return [texte(f).split(' ')[1] for f in fenetres(False) if classe(f)=='Temoin' and texte(f).startswith('Témoin')]
def expl():
    f=None
    while f:=u.FindWindowExW(None,f,'Shell_TrayWnd',None):
        if nom_de(pid_de(f)).lower()=='explorer.exe': return f
def bureaux():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops') as c: return len(winreg.QueryValueEx(c,'VirtualDesktopIDs')[0])//16
    except OSError: return None
def partir(force=False):
    p=pid_de(expl())
    if force: S.run(['taskkill','/f','/pid',str(p)],stdout=S.DEVNULL)
    else: u.PostMessageW(expl(),0x400+436,0,0)
    return attendre(lambda: not any(x['pid']==p for x in processus()),20)
def revenir():
    if not expl(): S.Popen(['explorer.exe'])
    r=attendre(lambda: expl() and u.GetShellWindow(),40); time.sleep(6); return r
u.SystemParametersInfoW(0x2001,0,None,0) # un programme peut passer devant
titre('Bureaux de Windows')
note('bureaux au départ',bureaux())
for n,s in [('1 normale','normale'),('2 agrandie','agrandie'),('3 reduite','reduite')]: ouvrir(n,s)
touches(CTRL,WIN,0x44); time.sleep(3); note('bureaux après Ctrl+Windows+D',bureaux())
for n,s in [('4 normale','normale'),('5 agrandie','agrandie'),('6 mere','mere'),('7 reduite','reduite'),('8 dessus','dessus')]: ouvrir(n,s)
S.Popen(['explorer.exe',r'C:\Windows\Web']); attendre(dossiers,15); time.sleep(2); note('dossier ouvert sur le bureau 2',dossiers())
note('sur le bureau 2',etat()); touches(CTRL,WIN,0x25); time.sleep(3); note('sur le bureau 1',etat())
f=temoins()['5 agrandie']; z=W.DWORD(0)
note('retirer le masque d\'une autre, avec l\'Explorateur',hex(dw.DwmSetWindowAttribute(f,13,C.byref(z),4)&0xffffffff))
note('départ propre, secondes',partir()); [ (time.sleep(s),note(f'sans l\'Explorateur, +{s} s',etat())) for s in (1,4)]
note('dossiers après le départ',dossiers()); note('retirer le masque, sans lui',hex(dw.DwmSetWindowAttribute(f,13,C.byref(z),4)&0xffffffff)); time.sleep(.5); note('masque après',masque(f))
u.ShowWindowAsync(f,0); time.sleep(.5); u.ShowWindowAsync(f,8); time.sleep(.7); note('masque après cacher puis montrer',masque(f))
titre('Touches sans l\'Explorateur')
MOD={'Ctrl':2,'Alt':1,'Maj':4,'Win':8}; VK={'Ctrl':CTRL,'Alt':ALT,'Maj':MAJ,'Win':WIN}
for m,nt_,v in [(('Ctrl','Win'),'gauche',0x25),(('Ctrl','Win'),'droite',0x27),(('Ctrl','Win'),'D',0x44),(('Ctrl','Win'),'F4',0x73),(('Win',),'Tab',9),(('Ctrl','Win','Maj'),'gauche',0x25),(('Ctrl','Win','Maj'),'droite',0x27),(('Ctrl','Win'),'haut',0x26),(('Ctrl','Win','Alt'),'gauche',0x25),(('Ctrl','Win','Alt'),'droite',0x27),(('Win','Alt'),'gauche',0x25),(('Win',),'gauche',0x25),(('Ctrl','Win','Alt'),'D',0x44),(('Ctrl','Win'),'page suivante',0x22),(('Ctrl','Win'),'page précédente',0x21),(('Ctrl','Win','Maj'),'D',0x44)]:
    C.set_last_error(0); ok=u.RegisterHotKey(None,7,sum(MOD[x] for x in m)|0x4000,v); e=C.get_last_error(); recu=None
    if ok:
        touches(*[VK[x] for x in m],v); time.sleep(.4); q=W.MSG(); recu=False
        while u.PeekMessageW(C.byref(q),None,0,0,1): recu|=q.message==0x312
        u.UnregisterHotKey(None,7)
    note('touche '+'+'.join(m)+'+'+nt_,f'donnée, reçue {recu}' if ok else f'refusée, erreur {e}')
titre('Gestes')
g=temoins()['1 normale']; u.SetForegroundWindow(temoins()['2 agrandie']); time.sleep(.5)
note('cacher',u.ShowWindowAsync(g,0)); time.sleep(.5); note('cachée',not u.IsWindowVisible(g))
u.PostMessageW(g,0x8002,0,0); time.sleep(.7); note('fenêtre cachée qui prend le clavier : devant ?',(u.GetForegroundWindow()==g,'visible' if u.IsWindowVisible(g) else 'toujours cachée'))
u.ShowWindowAsync(g,8); time.sleep(.5); note('montrée',bool(u.IsWindowVisible(g)))
u.PostMessageW(g,0x8005,9,0); time.sleep(.3); u.ShowWindowAsync(g,0); u.ShowWindowAsync(g,8); u.ShowWindowAsync(g,0); time.sleep(6.5)
note('figée : ouverte pendant ce temps',(bool(u.IsWindowVisible(g)),'dite figée',bool(u.IsHungAppWindow(g)),'fantômes',[texte(x) for x in fenetres() if classe(x)=='Ghost'])); time.sleep(5); note('réveillée, trois ordres : cachée ?',not u.IsWindowVisible(g))
u.ShowWindowAsync(g,8); time.sleep(.5)
u.SetWindowPos.argtypes=[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; P=lambda f,q: u.SetWindowPos(f,None,0,0,0,0,0x4000|0x200|0x10|4|2|1|q); u.PostMessageW(g,0x8005,9,0); time.sleep(6); d0=time.time(); [P(g,q) for q in (0x80,0x40,0x80)]; d1=round((time.time()-d0)*1000); v=bool(u.IsWindowVisible(g)); time.sleep(5); note('figée, SetWindowPos : ms, visible pendant, cachée au réveil',(d1,v,not u.IsWindowVisible(g))); P(g,0x40); time.sleep(.5); note('puis montrée',bool(u.IsWindowVisible(g)))
a=temoins()['2 agrandie']; u.ShowWindowAsync(a,0); time.sleep(.5); u.ShowWindowAsync(a,8); time.sleep(.5); u.IsZoomed.argtypes=[H]; note('agrandie, cachée puis montrée : toujours agrandie',bool(u.IsZoomed(a)))
un=W.DWORD(1); note('masquer la fenêtre d\'un autre programme (DWMWA_CLOAK)',hex(dw.DwmSetWindowAttribute(g,13,C.byref(un),4)&0xffffffff))
titre('Ordre des fenêtres')
u.SetWindowPos.argtypes=[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; T=lambda: [f for f in fenetres(False) if classe(f)=='Temoin' and u.IsWindowVisible(f)]; POSER=0x4000|0x10|4|2|1
note('ordre au départ',ordre())
for nom,cacher,montrer in [('ShowWindowAsync',lambda f:u.ShowWindowAsync(f,0),lambda f:u.ShowWindowAsync(f,8)),('SetWindowPos',lambda f:u.SetWindowPos(f,None,0,0,0,0,POSER|0x80),lambda f:u.SetWindowPos(f,None,0,0,0,0,POSER|0x40))]:
    for sens in (1,-1):
        v=T(); a=ordre(); d=u.GetForegroundWindow(); vues={f:u.GetPropW(f,'Temoin.Vues') for f in v}; [cacher(f) for f in v]; time.sleep(.6); c=[f for f in v if u.IsWindowVisible(f)]; [montrer(f) for f in v[::sens]]; time.sleep(.6)
        note(f'{nom}, montrées '+('du haut vers le bas' if sens==1 else 'du bas vers le haut'),dict(meme_ordre=ordre()==a,ordre=ordre(),restees=len(c),pas_revenues=len([f for f in v if not u.IsWindowVisible(f)]),dites=[(u.GetPropW(f,'Temoin.Vues') or 0)-(vues[f] or 0) for f in v],devant_avant_apres=(classe(d),classe(u.GetForegroundWindow()))))
note('marque sur la fenêtre d\'un autre',(bool(u.SetPropW(g,'OptiMonor.Essai',3)),u.GetPropW(g,'OptiMonor.Essai')))
titre('Avec moins de droits'); r=os.path.abspath('refus.txt'); note('programme de niveau moyen contre une fenêtre plus haute',(moyen(r,g),attendre(lambda: os.path.exists(r),15),open(r).read() if os.path.exists(r) else None,'visible après' if u.IsWindowVisible(g) else 'cachée après'))
titre('Retour'); note('retour',revenir()); note('avec lui',etat()); note('bureaux',bureaux()); note('dossiers',dossiers())
touches(CTRL,WIN,0x27); time.sleep(3); note('après Ctrl+Windows+droite',etat()); touches(CTRL,WIN,0x25); time.sleep(3); note('puis gauche',etat())
titre('Arrêt net depuis le bureau 1'); note('parti',partir(True)); time.sleep(1.5); note('juste après',(etat(),'relancé seul',bool(expl()))); note('retour',revenir()); note('avec lui',etat())
titre('BILAN'); print('\n'.join(BILAN))
t='%0A'.join(x.replace('%','%25') for x in BILAN)
for n in range(0,len(t),3500): print(f'::notice title=Mesures {n//3500+1}::{t[n:n+3500]}')
sys.stdout.flush(); os._exit(0)
