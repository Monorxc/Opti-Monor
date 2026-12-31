"""La vraie fenêtre, au vrai clavier : vider seulement ce qui a été compté."""
from actions import *
from actions import _s,_v
ETENDUES=(0x2E,0x25,0x26,0x27,0x28,0x24,0x23)
def devant():
    """Une machine neuve ouvre d'elle-même le menu Démarrer, puis Edge : le clavier n'est donné qu'à notre fenêtre."""
    for i in range(60):
        f=notre()
        if not f or u.GetForegroundWindow()==f[0]: return
        for x in('msedge.exe','WWAHost.exe','StartMenuExperienceHost.exe','SearchHost.exe'): S.run(['taskkill','/f','/im',x],capture_output=True)
        u.keybd_event(0x12,0,0,0); u.keybd_event(0x12,0,2,0); u.SetForegroundWindow(f[0]); time.sleep(.4)
    dire('    PAS DEVANT')
def appuie(*v):
    devant()
    for x in v: u.keybd_event(x,0,1 if x in ETENDUES else 0,0); time.sleep(.04)
    for x in reversed(v): u.keybd_event(x,0,(1 if x in ETENDUES else 0)|2,0); time.sleep(.04)
def notre(): return [f for f in fenetres() if classe(f)=='OptiMonorDossiers']
def ouvrir(arg='corbeille'):
    lance(EXE,arg); t=attendre(notre,10); time.sleep(1.5); u.SetForegroundWindow(notre()[0]); time.sleep(.4); return t
def fermer(): S.run([EXE,'--quitter'],capture_output=True); attendre(lambda:not notre(),6)
def sans_annonce(t):
    """Des fichiers posés sans passer par Windows, donc sans aucune annonce, la fenêtre étant déjà ouverte. Seul un vrai rafraîchissement permet de les choisir."""
    au_depart(); a=fichier(R+'\\annonce.txt',b'a'); e=empreinte(a); j=windows_jette([a]); attendre(lambda:ou([a]),5); dire('    jeté :',j,ou([a]),'encore à sa place :',os.path.exists(a),dedans()); r=ou([a])[0]; d,n=os.path.split(r); fi=d+'\\$I'+n[2:]; cote=r'C:\Essai Cote'; nettoyer(cote); os.rename(fi,cote+'\\I'); os.rename(r,cote+'\\R')
    ouvrir(); dire('    page vide au départ :',not dedans()); os.rename(cote+'\\I',fi); os.rename(cote+'\\R',r); time.sleep(2.5); photo(t+'-sans-annonce'); u.SetForegroundWindow(notre()[0]); appuie(0x11,0x41); time.sleep(.3); appuie(0x0D); time.sleep(1); appuie(0x0D)
    ok(t+' : la page Corbeille se rafraîchit sans annonce',attendre(lambda:os.path.exists(a),6) is not None and empreinte(a)==e); fermer()
    nettoyer(); ouvrir(R); time.sleep(.5); x=fichier(R+'\\venu sans annonce.txt'); time.sleep(2); photo(t+'-dossier-sans-annonce'); u.SetForegroundWindow(notre()[0]); appuie(0x11,0x41); time.sleep(.3); appuie(0x2E)
    ok(t+' : un dossier ouvert se rafraîchit sans annonce',attendre(lambda:len(ou([x]))==1,8) is not None,len(ou([x])),os.path.exists(x)); fermer()
def degager():
    """L'écran de bienvenue d'une machine neuve couvre tout."""
    S.run(['reg','add',r'HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE','/v','DisablePrivacyExperience','/t','REG_DWORD','/d','1','/f'],capture_output=True)
    for x in('WWAHost.exe','CloudExperienceHostBroker.exe','UserOOBEBroker.exe'): S.run(['taskkill','/f','/im',x],capture_output=True)
def scene(t):
    degager(); au_depart(); v=[fichier(R+f'\\fichier {i}.txt') for i in range(6)]+[arbre(R+'\\dossier')]; windows_jette(v[:4]); jeter(v[4:])
    dire('fenêtre :',ouvrir(),'s'); photo(t+'-1-pleine')
    # Un élément arrive pendant la question.
    appuie(0x11,0x10,0x2E); time.sleep(1); photo(t+'-2-question'); tard=fichier(R+'\\arrivé pendant la question.txt'); windows_jette([tard]); time.sleep(1.5); photo(t+'-3-pendant')
    ok(t+' : rien d’effacé avant la réponse',len(dedans())==8,len(dedans())); appuie(0x0D); time.sleep(1.5); ok(t+' : Entrée seule n’efface rien',len(dedans())==8,len(dedans()))
    appuie(0x11,0x10,0x2E); time.sleep(1); tard2=fichier(R+'\\encore un.txt'); e2=empreinte(tard2); windows_jette([tard2]); time.sleep(1); appuie(0x09); time.sleep(.3); appuie(0x0D); attendre(lambda:len(dedans())==1,15); time.sleep(1); photo(t+'-4-apres')
    ok(t+' : vider n’efface que les huit comptés',[x[1] for x in dedans()]==[tard2] and not orphelines(),[x[1] for x in dedans()],orphelines()); ok(t+' : icône encore pleine',icone()=='pleine',icone())
    # Celui-là revient, au clavier : tout choisir, Entrée, oui.
    u.SetForegroundWindow(notre()[0]); appuie(0x11,0x41); time.sleep(.3); appuie(0x0D); time.sleep(1); photo(t+'-5-restaurer'); appuie(0x0D); attendre(lambda:os.path.exists(tard2),10); time.sleep(1); ok(t+' : restauré au clavier, identique',os.path.exists(tard2) and empreinte(tard2)==e2 and not dedans()); photo(t+'-6-vide'); ok(t+' : icône vide',icone()=='vide',icone())
    # Suppr n'efface que le choisi.
    v=[fichier(R+f'\\b{i}.txt') for i in range(5)]; windows_jette(v); time.sleep(2.5); photo(t+'-7-suivi'); u.SetForegroundWindow(notre()[0]); appuie(0x24); time.sleep(.3); appuie(0x2E); time.sleep(1); photo(t+'-8-un-seul'); appuie(0x09); time.sleep(.3); appuie(0x0D); attendre(lambda:len(dedans())==4,10); ok(t+' : Suppr, un seul effacé',len(dedans())==4 and not orphelines(),len(dedans()))
    windows_vide(); time.sleep(2.5); photo(t+'-9-videe-par-Windows'); fermer(); sans_annonce(t); pas_revenu(t+', fenêtre')
def essaie(n,f):
    try: f()
    except Exception: import traceback; dire(traceback.format_exc()[-900:]); RATES.append(n)
def tout():
    essaie('avec',lambda:scene('avec')); r=quitter_explorateur(); time.sleep(3); SANS[0]=True; dire('Explorateur quitté :',r,'reste',len(des('explorer.exe'))); essaie('sans',lambda:scene('sans'))
    ouvrir('shell:RecycleBinFolder'); ok('shell:RecycleBinFolder ouvre la nôtre','Recycle Bin' in ''.join(texte(f) for f in notre()),[texte(f) for f in notre()]); fermer(); ouvrir('::{645FF040-5081-101B-9F08-00AA002F954E}'); ok('la marque ouvre la nôtre','Recycle Bin' in ''.join(texte(f) for f in notre()),[texte(f) for f in notre()]); fermer(); pas_revenu('ouvertures'); bilan()
