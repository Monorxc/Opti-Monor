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

# Ramener ici les fenêtres d'un autre bureau de Windows AVANT le départ de l'Explorateur.
def qui(): f=u.GetForegroundWindow(); return classe(f),texte(f)[:50],nom_de(pid_de(f))
note('devant au départ',qui()); note('fenêtres au départ',[(classe(f),texte(f)[:30],masque(f)) for f in fenetres() if texte(f)][:14])
for n,x in [('1 normale','normale'),('2 agrandie','agrandie')]: ouvrir(n,x)
def nouveau():
    for i in range(6):
        a=bureaux() or 1; touches(CTRL,WIN,0x44)
        if attendre(lambda: (bureaux() or 1)>a,6): return i+1
        note(f'pas de bureau neuf, essai {i+1}, devant',qui())
        if i==1: touches(0x1b)
        if i==2: touches(WIN,TAB); time.sleep(3); note('Windows+Tab, devant',qui()); touches(0x1b); time.sleep(1)
        if i==3: S.run(['taskkill','/f','/im','explorer.exe'],stdout=S.DEVNULL); time.sleep(3); revenir(); note('Explorateur relancé, devant',qui())
note('bureau neuf au bout de',nouveau()); note('bureaux',bureaux()); time.sleep(1.5)
S_=[('4 normale','normale'),('5 agrandie','agrandie'),('6 mere','mere'),('7 reduite','reduite'),('8 dessus','dessus'),('9 outil','outil'),('10 normale','normale'),('11 cachee','cachee')]
for n,x in S_: ouvrir(n,x)
S.Popen(['explorer.exe',r'C:\Windows\Web']); attendre(dossiers,15); time.sleep(2); touches(CTRL,WIN,0x25); time.sleep(3)
note('du bureau 1',etat()); note('dossier',dossiers())
u.SetWindowPos.argtypes=[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; P=lambda f,q: u.SetWindowPos(f,None,0,0,0,0,0x4000|0x200|0x10|4|2|1|q)
u.IsZoomed.argtypes=[H]; d0=u.GetForegroundWindow()
def ramener(noms,pause,quoi):
    t=temoins(); v=[t[n] for n in noms]; r0={n:(rect(t[n]),bool(u.IsZoomed(t[n])),bool(u.IsIconic(t[n]))) for n in noms}
    for f in v: P(f,0x80)
    time.sleep(pause)
    for f in v: P(f,0x40)
    q=attendre(lambda: all(masque(f)==0 for f in v),4); time.sleep(.5)
    note(quoi,dict(demasquees=q,masques={n:masque(t[n]) for n in noms},visibles=[bool(u.IsWindowVisible(f)) for f in v],etat_garde=all((rect(t[n]),bool(u.IsZoomed(t[n])),bool(u.IsIconic(t[n])))==r0[n] for n in noms)))
ramener(['10 normale'],0,'cacher et montrer aussitôt'); ramener(['4 normale'],.05,'à 50 ms'); ramener(['5 agrandie','6 mere','8 dessus'],.3,'à 300 ms'); ramener(['7 reduite','9 outil'],.3,'réduite et outil, à 300 ms')
note('boîte de la mère',[(texte(f),masque(f)) for f in fenetres(False) if texte(f).startswith('Dialogue')]); note('clavier resté',d0==u.GetForegroundWindow())
f=next((f for f in fenetres(False) if classe(f)=='CabinetWClass'),None)
if f: P(f,0x80); time.sleep(.3); P(f,0x40); time.sleep(1); note('dossier ramené',dossiers())
note('avant le départ',etat()); note('bureaux',bureaux()); note('cachée par son programme, jamais montrée',bool(u.IsWindowVisible(temoins()['11 cachee'])))
if '4 normale' in temoins(): note('bureau 2 vu depuis le bureau 2',(touches(CTRL,WIN,0x27),time.sleep(2.5),etat(),touches(CTRL,WIN,0x25),time.sleep(2.5))[2])
note('départ',partir()); time.sleep(2); note('sans lui',etat()); note('retour',revenir()); note('avec lui',etat())
# L'autre voie : fermer les bureaux de Windows par son raccourci.
touches(CTRL,WIN,0x27); time.sleep(2.5); ouvrir('12 normale','normale'); touches(CTRL,WIN,0x25); time.sleep(2.5); a=masque(temoins()['12 normale']); touches(CTRL,WIN,0x27); time.sleep(2.5); touches(CTRL,WIN,0x73); time.sleep(3); note('Ctrl+Windows+F4 : masque avant, après, bureaux',(a,masque(temoins()['12 normale']),bureaux()))
titre('BILAN'); print('\n'.join(BILAN))
t='%0A'.join(x.replace('%','%25') for x in BILAN)
for n in range(0,len(t),3500): print(f'::notice title=Reprise {n//3500+1}::{t[n:n+3500]}')
sys.stdout.flush(); os._exit(0)
