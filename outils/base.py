"""Ouvrir une application par chaque voie, et regarder ce qui apparaît vraiment."""
from commun import *
import json,threading,re
RIEN=dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); ICI=os.path.dirname(os.path.abspath(__file__))
u.SetForegroundWindow.argtypes=[H]; u.IsIconic.argtypes=[H]; u.ShowWindow.argtypes=[H,C.c_int]; u.GetTaskmanWindow.restype=H
def silence(*c,s=20):
    try: S.run(c,timeout=s,**RIEN)
    except S.TimeoutExpired: pass
def ps1(t,s=90):
    try: return S.run(['powershell','-NoProfile','-Command',"[Console]::OutputEncoding=[Text.Encoding]::UTF8;"+t],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=s).stdout.decode('utf-8','replace').strip()
    except S.TimeoutExpired: return 'trop long'
def masquee(f): m=C.c_int(); C.windll.dwmapi.DwmGetWindowAttribute(C.c_void_p(f),14,C.byref(m),4); return m.value
def photo(n): silence(sys.executable,os.path.join(ICI,'photo.py'),SORTIE,n)
def noms(): return {x['pid']:x['nom'] for x in processus()}
def montrees(): return {f for f in fenetres() if not masquee(f) and rect(f)[2]>rect(f)[0] and 'wsl.exe' not in texte(f) and not(classe(f)=='#32770' and texte(f)=='System Properties')}
def decrire(v,N=None): N=N or noms(); return [(classe(f),texte(f)[:50],N.get(pid_de(f))) for f in v]
def qui(f): return (classe(f),nom_de(pid_de(f))) if f else None
def fermer(v): [u.PostMessageW(f,0x10,0,0) for f in v]
def barre_windows():
    f=None
    while f:=u.FindWindowExW(None,f,'Shell_TrayWnd',None):
        if nom_de(pid_de(f)).lower()=='explorer.exe': return f
def explorateur_la(): f=u.GetShellWindow(); return bool(f and barre_windows() and nom_de(pid_de(f)).lower()=='explorer.exe')
def tuer(nom,code=1):
    n=0
    for x in des(nom):
        h=k.OpenProcess(0x100001,False,x['pid'])
        if h: n+=bool(k.TerminateProcess(h,code)); k.WaitForSingleObject(h,3000); k.CloseHandle(h)
    return n
LANCEUR=os.path.join(ICI,'lanceur.py')
def lancer(voie,quoi,s=15,garder=False,bon=None,deja=None):
    """Ouvre, attend une fenêtre qui se voit. Rend ce qui s'est passé."""
    avant=deja if deja is not None else montrees(); P0={x['pid'] for x in processus()}; r=os.path.abspath(f'rep-{os.getpid()}.txt'); os.path.exists(r) and os.remove(r)
    d=time.time(); p=S.Popen([sys.executable,'-S',LANCEUR,voie,quoi,r],**RIEN); t=None; v=[]; rendu=None
    while time.time()-d<s:
        if rendu is None and p.poll() is not None: rendu=round(time.time()-d,2)
        v=[f for f in montrees()-avant if classe(f) not in BRUIT and (not bon or bon(f))]
        if v: t=round(time.time()-d,2); break
        time.sleep(.04)
    if v: time.sleep(.6)
    N=noms(); neuves=[f for f in montrees()-avant if classe(f) not in BRUIT]; q=decrire(neuves,N); venus=sorted({x['nom'] for x in processus() if x['pid'] not in P0}-{'python.exe','conhost.exe','svchost.exe'})
    cachees=[(classe(f),texte(f)[:30],masquee(f)) for f in fenetres() if masquee(f) and classe(f)=='ApplicationFrameWindow']
    if rendu is None and p.poll() is not None: rendu=round(time.time()-d,2)
    try: rep=open(r).read()
    except OSError: rep=None
    if not garder:
        fermer(neuves); time.sleep(.3); attendre(lambda: not [f for f in neuves if u.IsWindow(f) and u.IsWindowVisible(f) and not masquee(f)],4)
        if p.poll() is None: silence('taskkill','/f','/pid',str(p.pid))
    return dict(ok=bool(v),delai=t,reponse=rep,rendu=rendu,vu=q,cachees=cachees,venus=venus,f=v[0] if v else None,p=p)
BRUIT={'Shell_TrayWnd','Shell_SecondaryTrayWnd','WorkerW','Progman','tooltips_class32','OptiMonor.Barre','NotifyIconOverflowWindow','TopLevelWindowForOverflowXamlIsland','XamlExplorerHostIslandWindow','Windows.UI.Core.CoreWindow','Shell_InputSwitchTopLevelWindow','ForegroundStaging','MSCTFIME UI','IME'}
def court(q): return json.dumps({n:x for n,x in q.items() if n not in('f','p','ok') and x not in([],None)},ensure_ascii=False)[:420]
def quitter_explorateur():
    b=barre_windows(); p=pid_de(b); u.PostMessageW(b,0x400+436,0,0); t=attendre(lambda: not u.GetShellWindow() and p not in {x['pid'] for x in processus()},20); return t
def memoire(*n): return {x['nom']:x['privee']//1024 for x in processus() if x['nom'] in n}
