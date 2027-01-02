"""L'incident du 01/01/2027 devant un vrai Explorateur. Machines de GitHub seulement (commun.py s'arrête ailleurs).
    incident.py <dossier de sortie> <Barre.exe> <nom : avant ou apres>      à lancer à côté de controle/commun.py"""
import os,sys
sys.path.insert(0,os.path.join(os.path.dirname(os.path.abspath(__file__)),'controle'))
from commun import *
BARRE=os.path.abspath(sys.argv[2]); NOM=sys.argv[3]; D=os.path.abspath('donnees-'+NOM); os.makedirs(D,exist_ok=True); INI=os.path.join(D,'barre.ini')
RIEN=dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); BILAN=[]
u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]; u.GetWindowRgnBox.argtypes=[H,C.POINTER(W.RECT)]; u.GetLayeredWindowAttributes.argtypes=[H,C.c_void_p,C.c_void_p,C.c_void_p]; u.SetForegroundWindow.argtypes=[H]
def verifier(quoi,ok,detail=''): BILAN.append((bool(ok),quoi,str(detail))); dire('OK    ' if ok else 'ECHEC ',NOM,quoi,detail)
def bureau_a_nous(): f=u.GetShellWindow(); return bool(f and u.GetPropW(f,'OptiMonor.Bureau'))
def barres_windows():
    v=[]
    for c in('Shell_TrayWnd','Shell_SecondaryTrayWnd'):
        f=None
        while f:=u.FindWindowExW(None,f,c,None):
            if not u.GetPropW(f,'OptiMonor.Plateau'): v.append(f)
    return v
def se_voit(f):
    r=W.RECT(); a,q,m=C.c_ubyte(255),W.DWORD(0),C.c_int()
    if not u.IsWindowVisible(f) or u.GetWindowRgnBox(f,C.byref(r))==1: return False
    if u.GetLayeredWindowAttributes(f,None,C.byref(a),C.byref(q)) and q.value&2 and a.value==0: return False
    C.windll.dwmapi.DwmGetWindowAttribute(C.c_void_p(f),14,C.byref(m),4); return not m.value
def touche(*v):
    for x in v: u.keybd_event(x,0,0,0); time.sleep(.03)
    for x in reversed(v): u.keybd_event(x,0,2,0); time.sleep(.03)
def sans_lui(): return bureau_a_nous() and not barres_windows()
def journal():
    try: return open(os.path.join(D,'barre.log'),encoding='utf-8').read().splitlines()
    except OSError: return []
open(INI,'w',encoding='utf-8').write('Remplacer=1\n'); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN)
titre(NOM+' : la barre prend la place'); verifier("l'Explorateur a laissé sa place",attendre(sans_lui,200) is not None); time.sleep(6)

titre("Il revient un moment (Windows + Alt + B) : combien de temps sa barre se voit-elle ?")
for n in range(4):
    touche(0x5b,0x12,0x42); d=time.perf_counter(); av=d; vu=0; coups=0; ne=None; avant=False
    while (t:=time.perf_counter())-d<14:
        v=barres_windows(); ne=ne or (round(t-d,2) if v else None); la=any(map(se_voit,v))
        if la: vu+=(t-av)*1000; coups+=not avant
        av,avant=t,la; time.sleep(.001)
    verifier(f'retour {n+1} : sa barre ne se voit pas',ne is not None and vu<60,dict(ms_visible=round(vu),apparitions=coups,nee_apres_s=ne))
    verifier('   il est revenu entier, puis il repart',attendre(sans_lui,120) is not None); time.sleep(3)

titre('Alt + Tab vers un programme qui ne répond pas pendant trois secondes')
FENETRE="""import tkinter as t,os,sys,time
r=t.Tk(); r.title(sys.argv[1]); r.geometry('500x300+%s+200'%sys.argv[2])
def voir():
    if os.path.exists(sys.argv[3]): os.remove(sys.argv[3]); time.sleep(3)
    r.after(20,voir)
voir(); r.mainloop()"""
def ouvrir(nom,x): return S.Popen([sys.executable,'-c',FENETRE,nom,str(x),os.path.join(D,nom+'.fige')])
def la(nom): return next((f for f in fenetres() if texte(f)==nom),None)
ps=[ouvrir('essai-cible',100)]; attendre(lambda: la('essai-cible'),20); time.sleep(1); ps.append(ouvrir('essai-ici',700)); attendre(lambda: la('essai-ici'),20); time.sleep(1.5)
cible,ici=la('essai-cible'),la('essai-ici')
for n in range(3):
    for f in(cible,ici): u.keybd_event(0x87,0,0,0); u.keybd_event(0x87,0,2,0); u.SetForegroundWindow(f); time.sleep(.7)
    dire('devant au départ',texte(u.GetForegroundWindow())); open(os.path.join(D,'essai-cible.fige'),'w').close(); time.sleep(.1); avant=len(journal())
    u.keybd_event(0x12,0,0,0); time.sleep(.05); u.keybd_event(9,0,0,0); time.sleep(.05); u.keybd_event(9,0,2,0); time.sleep(.35); u.keybd_event(0x12,0,2,0)
    d=time.time(); suite=[]
    while time.time()-d<8:
        f=u.GetForegroundWindow(); q='aucune' if not f else 'cible' if f==cible else 'ici' if f==ici else classe(f)
        if not suite or suite[-1][1]!=q: suite.append((round(time.time()-d,2),q))
        time.sleep(.005)
    verifier(f'passage {n+1} : elle finit devant',suite[-1][1]=='cible',suite); dire('   journal :',[l for l in journal()[avant:] if 'Alt + Tab' in l])
    verifier("   et la barre n'a pas crié à l'échec",not [l for l in journal()[avant:] if "pas passée devant" in l])
[p.kill() for p in ps]

titre('Son retour'); S.run([BARRE,'--rendre','--donnees',D],timeout=60,**RIEN); verifier('la barre de Windows est rendue',attendre(lambda: any(map(se_voit,barres_windows())),40) is not None); S.run([BARRE,'--quitter','--donnees',D],timeout=60,**RIEN)
print('journal :',*journal(),sep='\n   '); titre('BILAN '+NOM); print(sum(x[0] for x in BILAN),'réussis,',sum(not x[0] for x in BILAN),'ratés')
[print(f"::{'notice' if x[0] else 'error'} title={NOM} {x[1].strip()}::{x[2][:600]}") for x in BILAN]
sys.stdout.flush(); os._exit(0 if NOM=='avant' else int(any(not x[0] for x in BILAN)))
