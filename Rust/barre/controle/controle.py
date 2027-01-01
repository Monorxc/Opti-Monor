"""Sans l'Explorateur, rien ne se perd : chaque fonction que la barre a reprise est essayée pour de vrai, notre barre à sa place.
Une seule perdue, et l'essai échoue. Machines de GitHub seulement : ce programme ferme l'Explorateur et prend la souris.
    controle.py <dossier de sortie> <Barre.exe> [seulement ces lignes…]"""
from commun import *
import json, faulthandler
faulthandler.dump_traceback_later(2400,exit=True,file=sys.stderr)
ICI=os.path.dirname(os.path.abspath(__file__)); BARRE=os.path.abspath(sys.argv[2]); D=os.path.abspath('donnees-barre'); os.makedirs(D,exist_ok=True); os.makedirs(SORTIE,exist_ok=True)
RIEN=dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); BILAN=[]
u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]; u.GetWindowRgnBox.argtypes=[H,C.POINTER(W.RECT)]
def silence(*c):
    try: S.run(c,timeout=20,**RIEN)
    except S.TimeoutExpired: dire('trop long',c)
def commande(a):
    try: S.run([BARRE,a,'--donnees',D],timeout=60,**RIEN)
    except S.TimeoutExpired: dire(a,'trop long')
def bureau_a_nous(): f=u.GetShellWindow(); return bool(f and u.GetPropW(f,'OptiMonor.Bureau'))
def sans_lui():
    """Notre bureau fait le travail. La place peut être prêtée au programme de Windows qui montre les applications du Store."""
    f=None; s=u.GetShellWindow()
    if s and nom_de(pid_de(s)).lower()=='explorer.exe': return False
    while f:=u.FindWindowExW(None,f,'Progman',None):
        if u.GetPropW(f,'OptiMonor.Bureau'): return True
    return False
def barre_windows():
    f=None
    while f:=u.FindWindowExW(None,f,'Shell_TrayWnd',None):
        if not u.GetPropW(f,'OptiMonor.Plateau'): return f
def explorateur_la():
    f=u.GetShellWindow(); b=barre_windows(); r=W.RECT()
    return bool(f and b and not u.GetPropW(f,'OptiMonor.Bureau') and nom_de(pid_de(f)).lower()=='explorer.exe' and u.IsWindowVisible(b) and u.GetWindowRgnBox(b,C.byref(r))!=1)
def journal(n=40):
    try: print('   journal de la barre :',*open(os.path.join(D,'barre.log'),encoding='utf-8').read().splitlines()[-n:],sep='\n       ')
    except OSError: pass
def verifier(quoi,ok,detail=''): BILAN.append((bool(ok),quoi,str(detail))); dire('OK    ' if ok else 'ECHEC ',quoi,detail); return ok
def sonde(nom,s=150):
    """Dans un programme à part, qui a le droit de se figer."""
    r=os.path.abspath(f'rep-{nom}.json'); os.path.exists(r) and os.remove(r); p=S.Popen([sys.executable,'-u',os.path.join(ICI,'sondes.py'),SORTIE,nom,r],**RIEN)
    try: p.wait(s)
    except S.TimeoutExpired: silence('taskkill','/f','/t','/pid',str(p.pid)); return dict(ok=False,erreur='figé')
    try: return json.load(open(r,encoding='utf-8'))
    except OSError: return dict(ok=False,erreur='sans réponse')
def essayer(nom,quoi):
    q=sonde(nom)
    if not q.get('ok'): time.sleep(3); q=sonde(nom) # une machine neuve a parfois un moment d'absence
    verifier(quoi,q.pop('ok',False),json.dumps(q,ensure_ascii=False)[:500])
    if not verifier('   sans rappeler l\'Explorateur',sans_lui()): attendre(sans_lui,90)
    [u.PostMessageW(f,0x10,0,0) for f in fenetres() if classe(f)=='CabinetWClass']; time.sleep(.5)

LISTE=[l.split('|') for l in '''annonces|Annonces de fichiers entre programmes
dossier_ouvert|Un dossier ouvert se rafraîchit
tache|Avancement et pastille d'un programme
appel_repliee|Repliée, un programme qui appelle l'ouvre
transferts|Rien ne s'accumule, ni chez nous ni chez les autres
place32|Place de la barre et de l'heure, 32 et 64 bits
ancrage_coins|Fenêtre tirée sur un côté, dans un coin, reprise, Échap
ancrage_contour|La même chose quand Windows ne montre qu'un contour
icone_qui_bouge|Une icône qui change sans arrêt ne prend pas la mémoire
bureau_com|Un installateur passe par le bureau pour lancer un programme
bureau_refus|Un programme qui a moins de droits que la barre n'y a pas accès
shell_tout_reduire|« Tout réduire » demandé par un programme
diaporama|Diaporama du fond d'écran
environnement|Variables d'environnement neuves
executer|Fenêtre « Exécuter »
lien_cmd|Un lien, depuis un autre programme
fichier_associe|Un fichier, avec son programme
dossier_explorer|Un dossier, demandé à explorer.exe
dossier_select|Un fichier montré dans son dossier (/select)
dossier_montrer|Un fichier montré dans son dossier, par un programme
boite_ouvrir|Fenêtre « Ouvrir »
corbeille|Mettre à la Corbeille
parametres|Windows + I ouvre les Paramètres
calculatrice|La touche du clavier ouvre la Calculatrice
place_rendue|Ces applications fermées, notre bureau reprend sa place
bureaux|Bureaux virtuels de la barre, au clavier'''.split('\n')]
LISTE=[x for x in LISTE if x[0] in sys.argv[3:] or not sys.argv[3:]]
silence('reg','add',r'HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE','/v','DisablePrivacyExperience','/t','REG_DWORD','/d','1','/f')
silence('reg','add',r'HKLM\SOFTWARE\Policies\Microsoft\Edge','/v','HideFirstRunExperience','/t','REG_DWORD','/d','1','/f')
titre('Avec l\'Explorateur'); dire('un diaporama est choisi',json.dumps(sonde('diaporama_choisir'),ensure_ascii=False)[:900])
[u.PostMessageW(f,0x10,0,0) for f in fenetres() if classe(f)=='CabinetWClass']; time.sleep(2)
open(os.path.join(D,'barre.ini'),'w',encoding='utf-8').write('Remplacer=1\n'); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN)
titre('Sans lui')
if verifier('La barre prend sa place',attendre(lambda: bureau_a_nous() and not barre_windows(),180) is not None):
    time.sleep(5); [essayer(*x) for x in LISTE]; journal()
# Une fenêtre rangée sur un autre bureau doit revenir quand la place est rendue.
rangee=S.Popen([sys.executable,'-c',"import tkinter as t;r=t.Tk();r.title('essai rangée');r.mainloop()"]); la=lambda: [f for f in fenetres() if texte(f)=='essai rangée']; attendre(la,15); time.sleep(1)
[u.keybd_event(x,0,m,0) for m in (0,2) for x in (0x11,0x5b,0x44)]; cachee=attendre(lambda: not la(),6)
titre('Son retour'); commande('--rendre'); verifier('Une fenêtre d\'un autre bureau revient',cachee is not None and attendre(la,10) is not None,cachee); rangee.kill(); verifier('L\'Explorateur revient',attendre(explorateur_la,40) is not None); time.sleep(8)
q=sonde('annonces'); verifier('Ses annonces de fichiers aussi',q.get('ok') and q.get('tenues_par')=='explorer.exe',json.dumps(q,ensure_ascii=False)[:300]); commande('--quitter')
verifier('Il ne reste rien de nous',not [f for f in fenetres(False) if classe(f).startswith('OptiMonor')] and not des('Barre.exe'))
titre('BILAN'); print(sum(x[0] for x in BILAN),'réussis,',sum(not x[0] for x in BILAN),'ratés'); [print('   raté :',x[1]) for x in BILAN if not x[0]]
[print(f'::error title=Perdu sans l\'Explorateur::{x[1].strip()} {x[2][:600]}') for x in BILAN if not x[0]] # se lit sur la page du contrôle
sys.stdout.flush(); os._exit(int(any(not x[0] for x in BILAN)))
