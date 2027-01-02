"""La future version entière, sur de vraies ouvertures de session : v1.py <sortie> <prog> <lot> <délai>"""
import sys
class Sans:
    """Le mot de passe au hasard du compte jetable ne s'écrit nulle part."""
    def __init__(s,f): s.f=f
    def write(s,t):
        for x in SECRET_(): t=t.replace(x,'***')
        return s.f.write(t)
    def __getattr__(s,n): return getattr(s.f,n)
SECRET_=lambda: globals().get('SECRET') or []
sys.stdout=Sans(sys.stdout); sys.stderr=Sans(sys.stderr)
from session import *
import base64,zipfile,hashlib
import faulthandler; PROG=os.path.abspath(sys.argv[2]); LOT=sys.argv[3]; ADMIN=LOT.endswith('-admin'); LOT=LOT.replace('-admin',''); faulthandler.dump_traceback_later(int(sys.argv[4]),exit=True,file=sys.__stderr__); LIMITE=time.time()+int(sys.argv[4])-50
APP=T+r'\Opti Monor\Application'; W32=r'Software\WOW6432Node\Microsoft\Windows\CurrentVersion'; LAN=APP+r'\Lanceur'; DON=APP+r'\Donnees\barre'; DEP=LAN+r'\Depart.exe'; BAR=LAN+r'\Barre.exe'; NOTES=r'Software\Opti Monor\Depart'
ATT={'U-Run','U-RunOnce','U-RunOnce-point','M-Run','M-Run32','U-Demarrage','M-Demarrage','U-Demarrage-lnk','M-Demarrage-lnk'}  # attendus d'un compte ordinaire ; M-RunOnce : comme Windows, comparé au témoin
UNE=('U-RunOnce','U-RunOnce-point'); POSE=[False]; DEBUT=[time.time()]
def poser_une_fois():
    # « Une seule fois » se consomme à chaque ouverture : remis avant la suivante, si une session est là pour l'écrire.
    POSE[0]=la_session() is not None and all(dedans('ecrire',R_+r'\RunOnce',n,f'cmd.exe /d /c cd>>{MQ}\\{f}.txt')=='écrit' for n,f in(('em',UNE[0]),('!em2',UNE[1])))
def reste(): return LIMITE-time.time()
RACINE=T+r'\Opti Monor'; EXE=RACINE+r'\OptiMonorRust.exe'; VERSION=open(os.path.join(PROG,'version.txt')).read().strip(); TELE=T+r'\recus'
def installer():
    """L'ancienne version, déballée à la main, avec des réglages à garder."""
    zipfile.ZipFile(os.path.join(PROG,'vieux.zip')).extractall(T); attendre(lambda: os.path.exists(T+r'\Opti Monor Rust'),5); os.rename(T+r'\Opti Monor Rust',RACINE); os.makedirs(DON,exist_ok=True)
    open(DON+r'\barre.ini','w').write('Version=9\nRemplacer=1\nExplorateur=0\nHauteur=52\n'); open(APP+r'\Donnees\langue.txt','w').write('fr'); open(APP+r'\Donnees\temoin.json','w').write('{"a":1}')
    dire('droits',cmd('icacls',RACINE,'/grant','*S-1-5-32-545:(OI)(CI)M','/T',t=120)[0])
def recevoir():
    os.makedirs(TELE,exist_ok=True); [shutil.copy(os.path.join(PROG,x),TELE) for x in('installer.exe','mauvais.exe')]; cmd('icacls',TELE,'/grant','*S-1-5-32-545:(OI)(CI)RX','/T')
def journal(n=12):
    for f in ('depart.log','barre.log'):
        x=os.path.join(DON,f)
        if os.path.exists(x): print('  ',f,*open(x,encoding='utf-8',errors='replace').read().splitlines()[-n:],sep='\n      ')
def depart(*a): r=dedans('commande',DEP,*a); return r[0] if isinstance(r,list) else r
def valeur(): return dedans('lire',WL,'Shell')
def notes(): return {n:dedans('lire',NOTES,n) for n in('Voulu','Rates','Raison')}
def a_nous(e): return bool(e['notre'] and e['notre'][0] and e['interface'] and e['interface'][2]=='le nôtre' and not any(x[0].lower()=='explorer.exe' for x in e['programmes']))
def a_windows(e): return bool(e['barre'] and e['barre'][0].lower()=='explorer.exe' and e['barre'][1] and e['interface'] and e['interface'][1].lower()=='explorer.exe' and not(e['notre'] and e['notre'][0]))
def attendre_etat(f,t):
    d=time.time(); e=None
    while time.time()-d<t:
        e=dedans('etat')
        if 'erreur' not in e and f(e): return round(time.time()-d,1)
        time.sleep(.7)
    return None
def une_fois(nom,m):
    att=ATT if POSE[0] else ATT-set(UNE); d=time.time()
    # Sous Windows 11, à la première ouverture, l'Explorateur met plus d'une minute à tous les ouvrir.
    while att-set(m) and time.time()-d<min(170,max(20,reste()-60)): time.sleep(2); m={**m,**marques(False)}
    time.sleep(2); m={**m,**marques()}
    v={k:len(x.split('C:\\'))-1 if 'C:\\' in x else x for k,x in m.items()}; manque=att-set(v); double={k:n for k,n in v.items() if n!=1}; trop={k for k in v if 'COUPE' in k}
    # Deux témoins : la trace écrite par le programme, et le journal de Windows (4688), qui dit l'heure et par qui il a été ouvert.
    l={}
    for q,n,c,p,_,_ in evenements(DEBUT[0]):
        k=re.search(r'marques\\([\w-]+)\.txt|Startup\\([\w-]+)\.cmd',c) if n=='cmd.exe' else None
        if k: l.setdefault(k[1] or k[2],[]).append((round(q-DEBUT[0],1),p))
    sans={k for k in manque if len(l.get(k,()))==1}; plus={k:x for k,x in l.items() if len(x)>1 and v.get(k)!=1}; trop|={k for k in l if 'COUPE' in k}
    if sans: dire('   ouverts une fois selon Windows, mais sans trace :',sorted(sans))
    dire('   selon Windows',l,'attente',round(time.time()-d))
    verifier(nom+' : chaque programme du démarrage une seule fois',not manque-sans and not double and not plus and not trop,dict(manque=sorted(manque-sans),sans_trace=sorted(sans),double=double or plus,éteints=sorted(trop),vus=sorted(v)))
def tenir_d_abord():
    """La barre remplace l'Explorateur comme aujourd'hui, puis la personne allume le réglage."""
    verifier('refus tant que la barre ne tient pas la place',(c:=depart('--activer'))==6,c)
    dedans('lancer',BAR); t=attendre_etat(a_nous,240); verifier("la barre remplace l'Explorateur, comme aujourd'hui",t is not None,t)
    if t is None: journal(40); montrer('raté'); photo_session('raté'); return False
    c=depart('--activer'); verifier('activer',c==0 and valeur() and '--ouvrir-la-session' in valeur(),(c,valeur(),depart('--etat'))); return True
def ouverture(nom,cond,t=60,guet=40,calme=0):
    if reste()<90: dire('plus le temps :',nom); return None,None,0
    titre(nom); poser_une_fois(); fermer_session(); marques(); d=DEBUT[0]=time.time(); h,g_=ouvrir_session(guet=guet)
    if not h: verifier(nom+' : session ouverte',False); return None,None,d
    r=attendre_etat(cond,t); time.sleep(calme); e=montrer(nom); return e if r is not None else None,(g_(guet+15) if g_ else None),d
def nous(nom,n=0,calme=20,photo_=True):
    e,g,d=ouverture(nom,a_nous,calme=calme); verifier(nom+" : la barre tient la place, sans l'Explorateur",e,g)
    z,v=arbre(d); verifier(nom+" : explorer.exe n'a jamais été ouvert",not any(x[1]=='explorer.exe' for x in v),[x[2] for x in v if x[1]=='explorer.exe'])
    if photo_: photo_session(nom.split()[0])
    une_fois(nom,marques(False)); verifier(nom+' : prêt pour la prochaine fois',valeur() and '--ouvrir-la-session' in valeur() and notes()['Rates'] is None,notes()); 
    if not e: journal(40)
    return z,g
def windows(nom,arme=None,t=100,calme=25,demarrages=True):
    e,g,d=ouverture(nom,a_windows,t=t,guet=0,calme=calme); verifier(nom+" : l'Explorateur est là, bureau et barre",e); arbre(d,25); photo_session(nom.split()[0])
    if demarrages: une_fois(nom,marques(False))
    b=[x for x in (e or dict(fenetres=[]))['fenetres'] if x[0]=='Shell_TrayWnd' and x[3]=='explorer.exe']; verifier(nom+' : sa barre est entière, pas cachée au bord',b and b[0][2][3]<=max([x[2][3] for x in e['fenetres'] if x[0]=='Progman'] or [0]),b)
    v=valeur(); n=notes(); verifier(nom+' : valeur '+('remise' if arme else 'retirée'),bool(v)==bool(arme),(v and v[:60],n)); journal(6); return e
preparer(ADMIN); h,_=ouvrir_session(150); verifier("une vraie session s'ouvre",h)
if not h: bilan(); fin(); os._exit(0)
time.sleep(25); recevoir(); LOT=='livre' or installer(); poser_marques(); [cmd('reg','delete','HKLM\\'+c,'/v',n,'/f') for c,n in ((R_+r'\RunOnce','em'),(W32+r'\RunOnce','em32'))]; base=dict(attendu=None)
if LOT.startswith('temoin'):
    # Aucun de nos programmes, à aucun moment, et rien dans Shell : ce que Windows fait tout seul. « b » : l'Explorateur a été fermé pendant la première session, par sa voie officielle, comme avant nos ouvertures.
    if LOT=='temoin-b': dire("l'Explorateur se ferme",dedans('quitter',attente=40)); time.sleep(30)
    else: time.sleep(60)
    for i in range(1,5):
        if reste()<200: dire('plus le temps'); break
        nom=f'{i}-Windows seul'; e,g,d=ouverture(nom,a_windows,t=100,calme=14); verifier(nom+" : l'Explorateur est là",e); une_fois(nom,marques(False)); z,v=arbre(d,45); verifier(nom+' : aucun de nos programmes, rien dans Shell',not any(x[1] in('barre.exe','depart.exe') for x in v) and valeur() is None)
    bilan(); fermer_session(); fin(); os._exit(0)
if LOT not in('livre','taches') and not tenir_d_abord(): bilan(); fin(); os._exit(0)
if LOT=='ouvre':
    for i in range(1,5): nous(f'{i}-ouverture',i)
    titre("Fermer la barre : l'Explorateur revient alors que la valeur nomme un autre programme"); marques(); dire(dedans('commande',BAR,'--quitter'),'valeur',valeur()); r=attendre_etat(a_windows,60); time.sleep(20); montrer('fermée'); verifier("l'Explorateur tient la place",r is not None,r); m=marques(); verifier('rien relancé',not m,m); dedans('lancer',BAR); r=attendre_etat(a_nous,200); verifier('la barre reprend la place',r is not None,r)
    titre("L'Explorateur rappelé pour de bon"); marques(); dire('rendre',depart('--etat'),dedans('commande',BAR,'--remplacer','non')); r=attendre_etat(lambda e: a_windows({**e,'notre':None}),60); time.sleep(25); montrer('rappelé'); verifier("l'Explorateur rappelé tient la place",r is not None,r); m=marques(); verifier('rien relancé au retour',not m,m)
    verifier('ne plus remplacer rend aussi l\'ouverture à Windows',valeur() is None and notes()['Voulu'] is None,(valeur(),notes())); journal(20); windows('5-normale',False)
if LOT=='temps':
    import statistics
    R={'sans':[], 'avec':[]}
    L=valeur()[1:-1].replace('\\\\','\\')
    for i in range(8):
        for q in('sans','avec'):
            if reste()<110: break
            dedans('shell',L if q=='sans' else '-'); fermer_session(); marques(); d=DEBUT[0]=time.time(); h,g_=ouvrir_session(guet=60); w=g_(80) if g_ else None
            if not w or not h: dire(q,'rien',w); continue
            ev=evenements(d); z=next((x[0] for x in ev if x[1]=='userinit.exe'),None); b=w.get('notre barre répond' if q=='sans' else 'barre de Windows répond')
            if z and b and w.get('interface'): R[q].append(max(b,w['interface'])-z); dire(q,round(R[q][-1],2),{k:round(x-z,2) for k,x in w.items()})
            else: dire(q,'incomplet',z,w)
            time.sleep(5)
    for q,v in R.items(): v and verifier(f'{q} explorer.exe : bureau et barre qui répondent',True,f'médiane {statistics.median(v):.2f} s sur {len(v)}, de {min(v):.2f} à {max(v):.2f}')
def refuser(f,oui): dire('refus',oui,cmd('icacls',f,'/deny',QUI+':(X)') if oui else cmd('icacls',f,'/remove:d',QUI))
def bouchon(corps): os.replace(BAR,BAR+'.vrai'); dire('bouchon',programme(BAR,corps))
def remettre(): cmd('taskkill','/im','Barre.exe','/f'); time.sleep(1.5); [os.path.exists(BAR+'.vrai') and os.replace(BAR+'.vrai',BAR)]
def deux(nom,casser,reparer):
    """Deux ouvertures ratées de suite : la première laisse sa chance, la seconde rend tout, et la troisième est celle de Windows même réparée."""
    if reste()<260: dire('plus le temps :',nom); return
    fermer_session(); casser(); windows(nom+' (1re fois)',True); windows(nom+' (2e fois)',False); n=notes(); verifier(nom+' : éteint pour de bon, avec la raison',n['Voulu'] is None and n['Raison'],n); reparer(); rallumer()
def rallumer():
    dedans('lancer',BAR); t=attendre_etat(a_nous,200); c=depart('--activer'); verifier('rallumé',t is not None and c==0,(t,c))
if LOT=='barre1':
    deux('1-barre absente',lambda: os.replace(BAR,BAR+'.vrai'),remettre)
    deux('2-barre qui plante',lambda: bouchon('return 3;'),remettre)
if LOT=='barre2':
    deux('3-barre qui ne répond jamais',lambda: bouchon('Thread.Sleep(600000);return 0;'),remettre)
    deux('4-barre refusée',lambda: refuser(BAR,True),lambda: refuser(BAR,False))
def remettre_ligne(L): dedans('shell',L); dedans('ecrire',NOTES,'Rates','-')
def ligne(): return valeur()[1:-1].replace('\\\\','\\')
if LOT=='lanceur':
    # Windows ouvre lui-même l'Explorateur : la valeur reste, sans mal.
    for i,(nom,casser,reparer) in enumerate([('lanceur absent',lambda: os.replace(DEP,DEP+'.vrai'),lambda: os.replace(DEP+'.vrai',DEP)),('lanceur refusé',lambda: refuser(DEP,True),lambda: refuser(DEP,False)),('lanceur abîmé',lambda: (os.replace(DEP,DEP+'.vrai'),open(DEP,'wb').write(b'MZ abime')),lambda: os.replace(DEP+'.vrai',DEP)),('dossier déplacé',lambda: os.replace(T+r'\Opti Monor',T+r'\Ailleurs'),lambda: os.replace(T+r'\Ailleurs',T+r'\Opti Monor'))]):
        if reste()<130: dire('plus le temps :',nom); break
        fermer_session(); casser(); windows(f'{i}-{nom}',True,calme=14); reparer()
FACONS=[('se replie',3,0),('reste devant',0,0),('arrête la fenêtre',0,1),('passe derrière',0,2),("s'efface",2,0),('toujours cachée',1,0)]
def facon(c_,f_):
    i=(open(DON+r'\barre.ini',encoding='utf-8').read()).splitlines(); i=[l for l in i if not l.startswith(('Cacher','Fenetres'))]+[f'Cacher={c_}',f'Fenetres={f_}']; open(DON+r'\barre.ini','w',encoding='utf-8').write('\n'.join(i)+'\n')
if LOT in('facons1','facons2'):
    for i,(nom,c_,f_) in list(enumerate(FACONS,1))[slice(0,3) if LOT=='facons1' else slice(3,6)]:
        if reste()<200: dire('plus le temps :',nom); break
        fermer_session(); facon(c_,f_); nous(f'{i}-{nom}',calme=8); dire([l for l in open(DON+r'\barre.ini',encoding='utf-8').read().splitlines() if l.startswith(('Cacher','Fenetres'))]); dire('éteint',depart('--revenir')); c=depart('--activer'); verifier(f"{i}-{nom} : le réglage s'allume",c==0 and '--ouvrir-la-session' in (valeur() or ''),(c,valeur(),notes()))
        if c: rallumer()
if LOT=='cmdbloque':
    SID=ps1(f"(Get-LocalUser {QUI}).SID.Value").strip()
    for v_ in(1,2):
        nom=f'{v_}-cmd bloqué (DisableCMD={v_})'; cmd('reg','add',rf'HKU\{SID}\Software\Policies\Microsoft\Windows\System','/v','DisableCMD','/t','REG_DWORD','/d',str(v_),'/f')
        for n_ in(1,2):
            e,g,d=ouverture(f'{nom}, ouverture {n_}',lambda e: a_nous(e) or a_windows(e),t=100,guet=0,calme=10); verifier(f'{nom}, ouverture {n_} : un bureau et une barre',e); z,v=arbre(d); photo_session(f'{v_}-{n_}'); dire('valeur',valeur(),notes()); journal(10)
        cmd('reg','delete',rf'HKU\{SID}\Software\Policies\Microsoft\Windows\System','/v','DisableCMD','/f'); verifier(f'{nom} : ensuite la barre et le réglage se rallument à la main',dedans('commande',BAR,'--remplacer','oui') is not None and allumer_())
def pendant(nom,geste,arme,bouche='Thread.Sleep(600000);return 0;'):
    """Une vraie ouverture où la barre ne répond pas, et un accident au milieu."""
    if reste()<150: dire('plus le temps :',nom); return
    titre(nom); L=ligne(); poser_une_fois(); fermer_session(); bouche and bouchon(bouche); marques(); d=DEBUT[0]=time.time(); h,_=ouvrir_session()
    if not h: verifier(nom+' : session ouverte',False)
    else:
        attendre(lambda: any(x['nom'].lower()=='depart.exe' for x in processus()),15); time.sleep(4); dire('valeur pendant ce temps',valeur()); geste(); r=attendre_etat(a_windows,100); time.sleep(14); montrer(nom); verifier(nom+" : l'Explorateur est là",r is not None,r); une_fois(nom,marques(False)); arbre(d,20); v=valeur(); verifier(nom+' : valeur',bool(v)==bool(arme),(v,notes())); journal(6)
    remettre(); return L
if LOT=='accident':
    for i in range(2):
        L=pendant(f'{i}-lanceur arrêté net',lambda: dire('arrêt',dedans('tuer','Depart.exe','1')),False); L and remettre_ligne(L)
        L=pendant(f'{i}-tout arrêté net',lambda: dire('arrêt',dedans('tuer','Depart.exe','1'),dedans('tuer','Barre.exe','1')),False); L and remettre_ligne(L)
        if reste()>200:
            titre(f'{i}-coupure au milieu'); fermer_session(); bouchon('Thread.Sleep(600000);return 0;'); ouvrir_session(); attendre(lambda: any(x['nom'].lower()=='depart.exe' for x in processus()),15); time.sleep(3); v=valeur(); verifier('la valeur est déjà retirée au milieu',v is None,v); fermer_session(); remettre(); windows(f'{i}-après la coupure',False,calme=14); remettre_ligne(L)
if LOT=='divers':
    nous('1-ouverture')
    titre('La barre entière arrêtée net en pleine session (code 5)'); marques(); dire(dedans('tuer','Barre.exe','5')); r=attendre_etat(a_windows,60); time.sleep(10); montrer('après'); verifier("l'Explorateur revient",r is not None,r); m=marques(); verifier('rien relancé',not m,m); dire('valeur',valeur()); journal()
    titre('Maj tenue'); L=ligne() if valeur() else None
    if L:
        fermer_session(); d=time.time(); MAJ[0]=True; ouvrir_session(); r=attendre_etat(a_windows,60); time.sleep(5); montrer('Maj'); verifier("Maj tenue : l'Explorateur",r is not None,r); verifier('Maj tenue : la prochaine fois reste la nôtre',valeur()); journal(5)
        nous('3-après Maj')
    titre("Le bureau arrêté net : Windows redemande un shell"); f=dedans('tuer_bureau'); dire(f); time.sleep(25); e=montrer('après'); verifier('un bureau est là',a_nous(e) or a_windows(e),(e['notre'],e['barre'],e['interface'])); journal(25); dire('valeur',valeur(),notes())
    if valeur():
        titre('Une installation attend Windows (RunOnce du PC)'); cle(LM,R_+r'\RunOnce','essai-installation','cmd.exe /d /c exit',1); windows('4-installation',True); nous('5-la fois suivante')
if LOT.startswith('traces'):
    # Beaucoup d'ouvertures à la suite : chaque programme du démarrage est-il ouvert, et va-t-il au bout ?
    nous_=LOT.startswith('traces-nous'); redem=vus=perdus=muets=n=0; codes={}
    if not nous_: dire('rendu à Windows',depart('--revenir'),dedans('commande',BAR,'--remplacer','non',attente=70)); attendre_etat(lambda e: a_windows({**e,'notre':None}),60); dedans('commande',BAR,'--quitter',attente=70)
    while reste()>(150 if n else 200):
        n+=1; e,g,d=ouverture(f'{n}-traces',a_nous if nous_ else a_windows,t=100,guet=0,calme=8); att=ATT if POSE[0] else ATT-set(UNE)
        if not e: verifier(f'{n} : ouverte',False); continue
        f=time.time()+min(150,max(15,reste()-60)); m={}
        while time.time()<f and att-set(m): time.sleep(2); m=marques(False)
        time.sleep(1.5); m=marques(False); v=vies(d)
        for k_ in sorted(att):
            x=[y for y in v if y['nom']=='cmd.exe' and re.search(r'(marques\\'+k_+r'\.txt|Startup\\'+k_+r'\.cmd)',y['commande'])]; vus+=1
            if len(x)>1 and m.get(k_,'').count('C:\\')==1 and all(y['code'] in ('0xc0000142',None) for y in x[:-1]): redem+=1; dire('   REDEMANDÉ, et ouvert une fois',k_,[(round(y['ne']-d,1),y['code']) for y in x]); x=x[-1:]
            if len(x)!=1: perdus+=1; dire('   PAS OUVERT UNE FOIS',k_,len(x))
            for y in x: codes[y['code']]=codes.get(y['code'],0)+1
            if len(x)==1 and k_ not in m:
                y=x[0]; muets+=1; dire('   SANS TRACE',k_,'né à',round(y['ne']-d,2),'fini en',y['fin'] and round(y['fin']-y['ne'],3),'code',y['code'],y['commande'][:120])
                for z in v:
                    if z['pere']==y['pid'] or z['fin'] and y['fin'] and abs(z['fin']-y['fin'])<.4 or abs(z['ne']-y['ne'])<.4: print('        ',round(z['ne']-y['ne'],3),z['nom'],'<',z['de'],'fini',z['fin'] and round(z['fin']-y['ne'],3),z['code'],z['commande'][:110])
    dire(LOT,n,'ouvertures,',vus,'programmes ouverts,',perdus,'pas ouverts une fois,',muets,'sans trace,',redem,'redemandés ; codes de fin',codes)
    x=open(os.path.join(DON,'depart.log'),encoding='utf-8',errors='replace').read().splitlines(); print(*[l for l in x if 'redemandé' in l or 'non ouvert' in l],sep='\n      ')
    verifier('chacun ouvert une fois',not perdus,(vus,perdus)); verifier('chacun va au bout',not muets,(vus,muets))
def d1(act,limite_=60,**p): return dedans('python',os.path.join(O,'v1d.py'),act,base64.b64encode(json.dumps(p).encode()).decode(),attente=limite_)
def situer(r):
    global RACINE,EXE,APP,LAN,DON,DEP,BAR
    RACINE=r; EXE=r+r'\OptiMonorRust.exe'; APP=r+r'\Application'; LAN=APP+r'\Lanceur'; DON=APP+r'\Donnees\barre'; DEP=LAN+r'\Depart.exe'; BAR=LAN+r'\Barre.exe'
sha=lambda o: hashlib.sha256(o).hexdigest()
def paquet_(f): z=zipfile.ZipFile(os.path.join(PROG,f)); return {n.split('/',1)[1]:sha(z.read(n)) for n in z.namelist() if not n.endswith('/')}
NEUF=paquet_('paquet.zip'); VIEUX=paquet_('vieux.zip')
def lu_(f):
    for _ in range(20):
        try: return open(f,'rb').read()
        except FileNotFoundError: return None
        except OSError: time.sleep(.2)
def ecarts_(ref): return [n+(' absent' if o is None else ' différent') for n,e in ref.items() if (o:=lu_(os.path.join(RACINE,n.replace('/','\\')))) is None or sha(o)!=e]
def tout_entier(nom,*refs):
    e={q:ecarts_(r) for q,r in refs}; bon=next((q for q,x in e.items() if not x),None); verifier(nom+' : les fichiers sont tous de la même version ('+' ou '.join(e)+')',bon,bon or {q:(len(x),x[:5]) for q,x in e.items()}); return bon
def restes_(nom):
    v=[os.path.join(a,f) for a,_,fs in os.walk(RACINE) for f in fs if f.endswith('.neuf') or f=='maj-en-cours.json' or f.startswith('essai-')]; verifier(nom+' : aucun fichier laissé au milieu',not v,v[:6])
def reglages_(nom):
    i=(lu_(DON+r'\barre.ini') or b'').decode('utf-8','replace'); t=lu_(APP+r'\Donnees\temoin.json'); g=lu_(APP+r'\Donnees\langue.txt'); verifier(nom+' : les réglages sont gardés',t==b'{"a":1}' and g==b'fr' and 'Hauteur=52' in i and 'Remplacer=1' in i,(t,g,[l for l in i.split() if l.startswith(('Haut','Rempl'))]))
def version_de(f): return ps1(f"(Get-Item '{f}').VersionInfo.ProductVersion")
def journaux():
    journal(25)
    for f in glob.glob(RACINE+r'\*.log')+glob.glob(APP+r'\Donnees\*.log'): print('  ',f,(lu_(f) or b'').decode('utf-8','replace')[-900:])
def allume_(): v=valeur(); return bool(v and '--ouvrir-la-session' in v)
def ouvrir_appli():
    a=d1('applis'); 
    if not a: dedans('lancer',EXE); attendre(lambda: d1('applis'),40,.5); a=d1('applis')
    return a
def tenu_(e): return a_nous(e) or bool(e['notre'] and e['notre'][1] and e['interface'] and e['interface'][2]=='le nôtre' and 'Opti Monor' in str(e['devant']) and not any(x[0].lower()=='explorer.exe' for x in e['programmes']))
def revenu(nom,t=250):
    """La barre a repris la place, et Windows s'ouvrira de nouveau avec elle."""
    a=attendre_etat(tenu_,150); verifier(nom+" : la barre tient la place, sans l'Explorateur",a is not None,a); b=attendre(allume_,t,1); time.sleep(2); n=notes(); ok=verifier(nom+' : le réglage est rallumé',b is not None and depart('--etat')==1 and n['Voulu']=='1' and n['Rates'] is None,(b,valeur(),n)); x=tache(); verifier(nom+' : et son veilleur, à sa place',x and BAR.lower() in x['ouvre'][0].lower(),x)
    if a is None or not ok: dire('diagnostic : programmes de la barre',ps1("Get-CimInstance Win32_Process -Filter \"Name='Barre.exe'\" | %{ \"$($_.ProcessId) $($_.ExecutablePath) $($_.CommandLine)\" }"),'| barre --etat',dedans('commande',BAR,'--etat'),'| Depart --etat',depart('--etat'),'| Depart --activer',depart('--activer')); journaux(); montrer(nom); photo_session('raté-'+nom.split()[0]); dire('maj.json',lu_(APP+r'\Donnees\maj.json'))
def une_maj(nom,exe='installer.exe',ref=('neuve',None),appli=True,bon=True,**p):
    titre(nom); verifier(nom+' : le réglage est allumé avant',allume_())
    if appli: dire('application',ouvrir_appli()); time.sleep(4)
    x=d1('installer',260,exe=TELE+'\\'+exe,dossier=RACINE,photo=nom.split()[0]+'-boite',**p); dire('installateur',{k_:v for k_,v in x.items() if k_!='frise'}); [print('     ',y) for y in x.get('frise',[])]; [shutil.copy(f,SORTIE) for f in glob.glob(F+'\\'+nom.split()[0]+'-boite*.png')]
    if 'erreur' in x: verifier(nom+" : l'installateur s'ouvre",False,x); return x
    f=[y for _,y in x['frise'] if isinstance(y,dict)]; verifier(nom+" : il est éteint pendant tout l'échange",not x['fautes'] and any(not y['shell'] for y in f) and any(y['echange'] for y in f),x['fautes'])
    echec=any('Fermer' in b or 'Close' in b for b in x['boites']); verifier(nom+(' : il finit sans rien dire' if bon else " : il dit que ça n'a pas marché"),echec!=bon and x['code'] is not None,x['boites'])
    time.sleep(3); a=attendre(lambda: d1('applis'),30,1); a=d1('applis'); verifier(nom+' : une seule application, à sa place',len(a)==1 and a[0][1].lower()==EXE.lower(),a); v=version_de(EXE); verifier(nom+' : sa version',v==(VERSION if bon else '0.8.31'),v)
    tout_entier(nom,*([('neuve',NEUF)] if bon else [('ancienne',VIEUX)])); restes_(nom); revenu(nom); reglages_(nom); dire('compte rendu restant',lu_(APP+r'\Donnees\maj.json')); verifier(nom+' : plus rien à rallumer',b'Depart' not in (lu_(APP+r'\Donnees\maj.json') or b'')); photo_session(nom.split()[0]); return x
def fermer_appli(): d1('fermer_appli'); return attendre(lambda: not d1('applis'),20,.5)
def redevenir_vieux():
    """Comme avant la mise à jour : l'ancienne version, la barre à sa place, le réglage allumé."""
    dire('appli fermée',fermer_appli(),'barre',dedans('commande',BAR,'--quitter',attente=70)); d1('tuer_tout'); time.sleep(2); z=zipfile.ZipFile(os.path.join(PROG,'vieux.zip'))
    for n in z.namelist():
        if n.endswith('/'): continue
        f=os.path.join(RACINE,n.split('/',1)[1].replace('/','\\'))
        for _ in range(30):
            try: open(f,'wb').write(z.read(n)); break
            except OSError as e: time.sleep(.3)
        else: dire('pas pu remettre',f,e)
    cmd('icacls',RACINE,'/grant','*S-1-5-32-545:(OI)(CI)M','/T',t=120); dedans('commande',BAR,'--remplacer','oui'); dedans('lancer',BAR); t=attendre_etat(a_nous,200); c=depart('--activer'); ok=t is not None and c==0 and not ecarts_(VIEUX); verifier("l'ancienne version est remise, réglage allumé",ok,(t,c,ecarts_(VIEUX)[:4])); return ok
SID=ps1(f"(Get-LocalUser {QUI}).SID.Value").strip(); TACHE='Opti Monor - Ouverture de Windows '+SID; ENV='Environment'; PAN='OPTI_DEPART_PANNE'; SES=NOTES+r'\Session'
def tache():
    """La tâche planifiée, vue par l'administrateur de la machine."""
    t=ps1("$t=Get-ScheduledTask -TaskName '"+TACHE+"' -ErrorAction SilentlyContinue; if($t){$i=$t|Get-ScheduledTaskInfo; @{etat=\"$($t.State)\";resultat=$i.LastTaskResult;passee=\"$($i.LastRunTime.ToString('o'))\";droits=\"$($t.Principal.RunLevel)\";ouvre=@($t.Actions|%{$_.Execute+' '+$_.Arguments});attente=\"$($t.Triggers[0].Delay)\"}|ConvertTo-Json -Compress}else{'null'}")
    try: return json.loads(t[t.index('{'):]) if '{' in t else None
    except ValueError: return dict(erreur=t[-300:])
def toutes_notes(): return {**{n:dedans('lire',NOTES,n) for n in('Voulu','Rates','Raison','Veilleur','Ligne','Avant')},**{n:dedans('lire',SES,n) for n in('Ouverte','Armee')}}
def propre(nom):
    n=toutes_notes(); t=tache(); v=valeur(); verifier(nom+' : ni valeur, ni note, ni tâche',v is None and not any(n[x] for x in('Voulu','Ligne','Avant','Rates','Veilleur')) and t is None,(v,n,t))
def scenario_():
    """Le Depart.exe d'essai, qui sait tomber en panne, à la place du vrai."""
    for _ in range(40):
        try: shutil.copy(os.path.join(PROG,'depart-panne.exe'),DEP); break
        except OSError: time.sleep(.5)
    verifier("le Depart.exe d'essai est en place, et le vrai ne connaît pas ces pannes",PAN.encode() in open(DEP,'rb').read() and PAN.encode() not in zipfile.ZipFile(os.path.join(PROG,'paquet.zip')).read('Opti Monor Rust/Application/Lanceur/Depart.exe'))
def panne_(p): dedans('ecrire',ENV,PAN,p or '-')
bureau_la=lambda e: a_nous(e) or a_windows(e)
def chrono(nom,t=120,cond=bureau_la):
    """Une ouverture ; combien de secondes depuis userinit avant d'avoir un bureau et une barre ?"""
    titre(nom); fermer_session(); marques(); d=DEBUT[0]=time.time(); h,_=ouvrir_session()
    if not h: verifier(nom+' : session ouverte',False); return None,None,d,[]
    la=attendre_etat(cond,t); fin_=time.time(); z,v=arbre(d,40); x=next((round(q-z,1) for q,n,*_ in v if n=='explorer.exe'),None); dire('   BUREAU LÀ',None if la is None else round(fin_-z,1),'s après userinit ; explorer.exe ouvert à',x); return la,(None if la is None else round(fin_-z,1)),d,v
def un_seul_et_dossier(nom,d):
    """Le gardien ouvre l'Explorateur à côté de notre bureau : un dossier au plus, notre bureau et notre barre restent."""
    e=montrer(nom); n=sum(f[0]=='CabinetWClass' for f in e['fenetres']); verifier(nom+' : notre bureau et notre barre restent',bool(e['notre'] and all(e['notre']) and e['interface'] and e['interface'][2]=='le nôtre'),(e['interface'],e['notre'])); verifier(nom+' : un dossier ouvert au plus',n<=1,n); dire('   DOSSIERS OUVERTS',n); return e
def un_seul(nom,d):
    """Une interface, un seul Explorateur s'il est là, pas de dossier ouvert, rien ouvert deux fois."""
    e=montrer(nom); verifier(nom+' : un bureau et une barre, pas deux',en_place(e) and a_nous(e)!=a_windows(e),(e['interface'],e['barre'],e['notre'])); v=vies(d); ex=[x for x in v if x['nom']=='explorer.exe' and not x['fin'] and '/factory' not in x['commande'].lower() and '-embedding' not in x['commande'].lower()]; verifier(nom+' : un seul Explorateur au plus, aucun dossier ouvert',len(ex)<=1 and (len(ex)==0)==bool(a_nous(e)) and not any(f[0]=='CabinetWClass' for f in e['fenetres']),[x['commande'] for x in ex]); m=marques(False); double={k_:c.count('C:\\') for k_,c in m.items() if c.count('C:\\')>1 or 'COUPE' in k_}; verifier(nom+' : aucun programme du démarrage ouvert deux fois',not double,double); return e
def allumer_(): 
    dedans('ecrire',NOTES,'Rates','-'); e=dedans('etat')
    if not a_nous(e):
        dedans('lancer',BAR); t=attendre_etat(a_nous,200)
        if t is None: verifier('la barre reprend la place avant le cas suivant',False); journal(20); return False
    c=depart('--activer'); c and verifier('rallumé avant le cas suivant',False,(c,valeur(),toutes_notes())); return c==0
def log_depuis(n): x=(lu_(DON+r'\depart.log') or b'').decode('utf-8','replace').splitlines(); return x[n:]
def panne_cas(nom,p,veut=None,apres_veut=None,barre=True,barre_abimee=None,calme=45,raison=None,suivante=True,max_noir=45):
    """Une panne à une ouverture. `veut` : 'nous', 'windows' ou rien (l'un ou l'autre) ; `apres_veut` : pareil à l'ouverture suivante, réparée."""
    if reste()<(290 if suivante else 200): dire('plus le temps :',nom); return
    if not allumer_(): return
    n0=len(log_depuis(0)); panne_(p); dire('panne écrite',dedans('lire',ENV,PAN)); fermer_session()
    if not barre: [cmd('taskkill','/im','Barre.exe','/f')]; time.sleep(1); os.replace(BAR,BAR+'.garde')
    la,s,d,v=chrono(nom,150); time.sleep(6); vus=log_depuis(n0); verifier(nom+' : la panne a bien eu lieu',all(any('essai : '+x in l for l in vus) for x in p.split(',') if 'veiller' not in x),vus[:4])
    verifier(nom+f' : un bureau et une barre, en moins de {max_noir} s',s is not None and s<=max_noir,s); time.sleep(max(3,calme-(s or 0))) ; e=(un_seul_et_dossier if nom[:3] in('B10','B12') else un_seul)(nom,d); photo_session(nom.split()[0])
    veut and nom[:3]!='B12' and verifier(nom+f' : tenu par {veut}',(a_nous if veut=="nous" else a_windows)(e)); n=toutes_notes(); t=tache(); dire('   après : valeur',valeur(),n,'tâche',t); print('   depart.log',*log_depuis(n0),sep='\n      ')
    if veut=='windows' and raison: verifier(nom+f' : la raison est notée, et tout est rendu',raison in (n['Raison'] or '') and valeur() is None and t is None,(n,t))
    if not barre: os.replace(BAR+'.garde',BAR)
    panne_(None)
    if suivante:
        q=nom+', ouverture suivante'; la,s,d,v=chrono(q,100); verifier(q+' : un bureau tout de suite',s is not None and s<30,s); time.sleep(3); e=un_seul(q,d); apres_veut and verifier(q+f' : tenue par {apres_veut}',(a_nous if apres_veut=="nous" else a_windows)(e)); dire('   valeur',valeur(),toutes_notes())
if LOT=='maj':
    une_maj('1-mise à jour, tout ouvert'); nous('2-ouverture après la mise à jour'); fermer_appli(); une_maj('3-réinstallation, application fermée',appli=False); nous('4-ouverture après la réinstallation')
if LOT=='retour':
    une_maj("1-la nouvelle ne s'ouvre pas",exe='mauvais.exe',bon=False); nous('2-ouverture après le retour en arrière')
    fermer_appli(); une_maj("3-pareil, application fermée avant",exe='mauvais.exe',bon=False,appli=False)
    une_maj('4-un antivirus retire Depart.exe pendant la mise à jour',bon=False,voleur=True); une_maj('5-puis la bonne version passe')
def coupure(nom,quand):
    if reste()<330: dire('plus le temps :',nom); return
    titre(nom); dedans('ecrire',R_+r'\Run','Opti Monor Barre',f'"{BAR}"'); dire('application',ouvrir_appli()); time.sleep(3)
    x=d1('installer',150,exe=TELE+r'\installer.exe',dossier=RACINE,couper=quand,temps=100); dire({k_:v for k_,v in x.items() if k_!='frise'}); [print('     ',y) for y in x.get('frise',[])]
    if not verifier(nom+' : coupée au bon moment',x.get('coupe') and x['coupe'][0][2]['shell'] is None,x.get('coupe')): journaux()
    fermer_session(); marques(); d=DEBUT[0]=time.time(); h,_=ouvrir_session()
    if not verifier(nom+' : la session suivante s\'ouvre',h): return
    la=lambda e: a_windows(e) or a_nous(e); r=attendre_etat(la,100); verifier(nom+' : un bureau et une barre sont là',r is not None,r); z,v=arbre(d,16); verifier(nom+" : c'est l'Explorateur que Windows a ouvert",any(y[1]=='explorer.exe' for y in v) and not any(y[1]=='depart.exe' and 'ouvrir-la-session' in y[2] for y in v)); time.sleep(25); e=montrer(nom); verifier(nom+' : et le restent',en_place(e),(e['interface'],e['barre'],e['notre'])); photo_session(nom.split()[0])
    dire('fichiers',os.path.exists(EXE),os.path.exists(BAR),os.path.exists(DEP),'note',lu_(APP+r'\Donnees\maj.json')); 
    if os.path.exists(EXE): dire("la personne ouvre Opti Monor"); dedans('lancer',EXE)
    else: dire("plus d'application : la personne relance l'installateur"); x=d1('installer',260,exe=TELE+r'\installer.exe',dossier=RACINE); dire({k_:v for k_,v in x.items() if k_!='frise'})
    a=attendre(lambda: d1('applis'),40,1); time.sleep(5); a=d1('applis'); verifier(nom+" : l'application s'ouvre, une seule fois",len(a)==1,a); photo_session(nom.split()[0]+'-appli'); tout_entier(nom,('ancienne',VIEUX),('neuve',NEUF)); restes_(nom)
    e=dedans('etat'); 
    if not a_nous(e): dire("la barre n'est pas revenue d'elle-même : la personne l'ouvre",e.get('notre')); dedans('lancer',BAR)
    revenu(nom); reglages_(nom); nous(nom+', ouverture suivante',calme=8)
def en_place(e): return bool(e['interface'] and (e['notre'] and all(e['notre']) or e['barre'] and e['barre'][0].lower()=='explorer.exe' and e['barre'][1] and e['barre'][2]))
for l_,(c1,c2) in dict(coupe1=(('1-coupée juste après avoir éteint','eteint'),('2-coupée, Barre.exe absent','barre')),coupe2=(('3-coupée, application absente','programme'),('4-coupée dès la nouvelle ouverte','ouverte'))).items():
    if LOT==l_: coupure(*c1); redevenir_vieux() and coupure(*c2)
MIENS=('opti monor','optimonor')
def retirer(nom,avant,sans_depart=False):
    """« Retirer Opti Monor », par ses vrais boutons."""
    if reste()<150: dire('plus le temps :',nom); return
    titre(nom); dire('éteint',depart('--revenir')); dire('avant',avant,dedans('shell',*(avant or ('-',))) if avant else dedans('shell','-')); dire('allumé',depart('--activer'),valeur()); verifier(nom+' : le réglage est allumé',allume_()); dedans('ecrire',R_+r'\Run','Opti Monor Barre',f'"{BAR}"')
    if sans_depart: os.replace(DEP,T+r'\Depart.garde')
    dire(ouvrir_appli()); time.sleep(5); VU[0] or print(d1('clics',90,noms=['Opti Monor',3,'*'])); VU[0]=True
    x=d1('clics',200,noms=['Opti Monor',3,'Commencer',6,'photo '+nom.split()[0]+'-fiche','Remettre comme avant',20,'photo '+nom.split()[0]+'-fini','*'],attente=25); dire(x if not isinstance(x,list) else [y for y in x if y[0]!='tout'])
    fin_=[y[1] for y in x if y[0]=='tout'] if isinstance(x,list) else []; t=fin_[-1] if fin_ else ''; dit="C'est fait" in t or "Il n'y a rien à remettre" in t; verifier(nom+" : elle dit que c'est fait, et de supprimer le dossier",dit and "supprime le dossier" in t,t[-1500:] if not dit else ''); [shutil.copy(f,SORTIE) for f in glob.glob(F+'\\'+nom.split()[0]+'-f*.png')]
    r=d1('registre'); veut=[avant[0],int(avant[1])] if avant else None; verifier(nom+" : la valeur d'avant est revenue exactement",r['shell']==veut,(r['shell'],veut)); verifier(nom+' : rien ne reste dans le registre',not r['opti'] and not any(m in str(r['run']).lower() for m in MIENS),(r['opti'],r['run'])); verifier(nom+' : ni dans le menu, ni ouvert',not any('opti monor' in m.lower() for m in r['menu']) and set(r['ouverts'])<={'OptiMonorRust.exe'},(r['menu'],r['ouverts'])); a=attendre_etat(a_windows,60); verifier(nom+" : l'Explorateur a repris sa place",a is not None,a); verifier(nom+' : plus de tâche planifiée',tache() is None,tache())
    sans_depart and os.replace(T+r'\Depart.garde',DEP)
VU=[False]
def remettre_barre(): fermer_appli(); dedans('lancer',BAR); time.sleep(4); dedans('commande',BAR,'--remplacer','oui'); t=attendre_etat(a_nous,200); verifier('la barre reprend la place pour la suite',t is not None,t); return t is not None
def dossier_supprime(nom):
    fermer_appli(); d1('tuer_tout'); time.sleep(2); S.run(['cmd','/c','rmdir','/s','/q',RACINE],stdin=S.DEVNULL); verifier(nom+' : le dossier se supprime entièrement',not os.path.exists(RACINE),[os.path.join(a,f) for a,_,fs in os.walk(RACINE) for f in fs][:5])
if LOT=='retirer':
    retirer('1-rien avant',None); remettre_barre() and retirer('2-explorer.exe avant',('explorer.exe','1')); remettre_barre() and retirer('3-Depart.exe retiré par un antivirus',None,True); remettre_barre() and retirer('4-valeur étendue avant',(r'%SystemRoot%\explorer.exe','2'))
    dossier_supprime('5-suppression'); e,g,d=ouverture('5-ouverture sans Opti Monor',a_windows,t=100,guet=0,calme=10); verifier("5-ouverture sans Opti Monor : l'Explorateur, comme sur un PC neuf",e); z,v=arbre(d,12); verifier('5-ouverture sans Opti Monor : rien de nous ne tourne',not any(x[1] in('barre.exe','depart.exe','optimonorrust.exe') for x in v)); x=d1('brut',cle=WL,nom='Shell'); verifier('5-ouverture sans Opti Monor : la valeur est restée celle d\'avant',x==[r'%SystemRoot%\explorer.exe',2],x); photo_session('5-fin')
if LOT=='store':
    nous('1-ouverture'); P=d1('protocoles',noms=['ms-settings','calculator','ms-clock','ms-windows-store','windowsdefender','ms-photos']); P=[x for x in P if x!='calculator' or 'Server' not in ps1('(Get-CimInstance Win32_OperatingSystem).Caption')]; dire('sur cette machine',P); adresses={'ms-settings':'ms-settings:display','calculator':'calculator:','ms-clock':'ms-clock:','ms-windows-store':'ms-windows-store:','windowsdefender':'windowsdefender:','ms-photos':'ms-photos:'}
    for tour in(1,2):
        for p in P:
            if reste()<120: break
            x=d1('store',100,quoi=adresses[p],photo=f'{tour}-{p}'); dire(p,x); [shutil.copy(f,SORTIE) for f in glob.glob(F+f'\\{tour}-{p}.png')]; verifier(f'{tour}-{p} : demandé par un autre programme, il se voit',x.get('delai') is not None and x['fenetres'] and x['fenetres'][0][1][2]-x['fenetres'][0][1][0]>200,(x.get('delai'),x.get('fenetres'))); verifier(f"{tour}-{p} : sans que l'Explorateur revienne",x.get('explorer')==0,x.get('explorer'))
    r=attendre_etat(a_nous,100); verifier('le bureau est de nouveau à nous',r is not None,r); verifier('le réglage est toujours allumé',allume_()); journal(30)
PFG=r'C:\Program Files\Opti Monor\Gestionnaire'; IFEO=r'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe'
def ifeo():
    try:
        with winreg.OpenKey(LM,IFEO) as c: return winreg.QueryValueEx(c,'Debugger')[0]
    except OSError: return None
def qui(nom,veut):
    x=d1('gestionnaire',120,photo=nom.split()[0]); dire(nom,x); [shutil.copy(f,SORTIE) for f in glob.glob(F+'\\'+nom.split()[0]+'.png')]
    for g_ in('ctrl+maj+échap','taskmgr.exe','start taskmgr'): verifier(f'{nom} : {g_} ouvre {veut or "rien"}',isinstance(x.get(g_),list) and x[g_][0]==veut and 'aussi Taskmgr' not in x[g_],x.get(g_,x))
def taches(*a): c,s=cmd(LAN+r'\Taches.exe',*a,'--chez',LAN,t=60); dire('Taches.exe',a,c,s,ifeo()); return c
if LOT=='taches':
    dire('droits',d1('droits')); W_,N_='Taskmgr.exe','Taches.exe'; qui("1-avec l'Explorateur, avant",W_); verifier('mis à la place',taches('--installer')==0 and ifeo()); qui("2-avec l'Explorateur",N_)
    if tenir_d_abord():
        qui("3-sans l'Explorateur",N_); nous('4-ouverture',calme=8); qui("4-sans l'Explorateur, session rouverte",N_)
        une_maj('5-mise à jour'); qui('5-après la mise à jour',N_); fermer_appli()
        os.remove(PFG+r'\Taches.exe') if os.path.exists(PFG+r'\Taches.exe') else dire('déjà absent'); qui("6-notre fichier supprimé, sans l'Explorateur",W_)
        os.remove(PFG+r'\Taches-relais.exe'); x=d1('gestionnaire',120,temps=8); dire('7-les deux fichiers supprimés : ',x); verifier('7-les deux supprimés : --retirer, depuis le dossier, suffit',taches('--retirer')==0 and ifeo() is None,ifeo()); qui('7-après --retirer',W_)
        verifier('remis',taches('--installer')==0); qui('8-remis',N_); verifier('retiré',taches('--retirer')==0 and ifeo() is None,(ifeo(),os.listdir(PFG) if os.path.exists(PFG) else None)); qui("9-retiré, sans l'Explorateur",W_)
        dire(dedans('commande',BAR,'--quitter',attente=70)); dire(attendre_etat(a_windows,60)); qui("10-retiré, avec l'Explorateur",W_)
if LOT=='livre':
    d=rf'C:\Users\{QUI}\AppData\Local\Programs\Opti Monor'; titre('Première installation, avec le fichier livré'); i=open(TELE+r'\installer.exe','rb').read(); dire('installateur',len(i),sha(i)); x=d1('installer',260,exe=TELE+r'\installer.exe',dossier=d,photo='1-boite'); dire({k_:v for k_,v in x.items() if k_!='frise'}); [shutil.copy(f,SORTIE) for f in glob.glob(F+r'\1-boite*.png')]
    situer(d); time.sleep(4); a=d1('applis'); verifier("installée et ouverte, une seule fois",isinstance(a,list) and len(a)==1 and a[0][1].lower()==EXE.lower(),a); verifier('chaque fichier est celui du paquet',not ecarts_(NEUF),ecarts_(NEUF)[:6]); verifier('sa version',version_de(EXE)==VERSION); r=d1('registre'); verifier('un raccourci, son dossier noté, rien qui parte avec Windows',sum('opti monor' in m.lower() for m in r['menu'])==1 and 'Dossier' in (r['opti'] or {}) and r['shell'] is None and not any(m in str(r['run']).lower() for m in MIENS),r); photo_session('1-installee')
    fermer_appli(); os.makedirs(DON,exist_ok=True); open(APP+r'\Donnees\langue.txt','w').write('fr'); open(APP+r'\Donnees\temoin.json','w').write('{"a":1}'); cmd('icacls',APP+r'\Donnees','/grant','*S-1-5-32-545:(OI)(CI)M','/T')
    dedans('lancer',BAR); time.sleep(6); e=dedans('etat'); verifier('la barre livrée s\'ouvre',e.get('notre') and all(e['notre']),e.get('notre')); dire('hauteur'); verifier('refus tant que la barre ne tient pas la place',depart('--activer')==6); dedans('commande',BAR,'--remplacer','oui'); r=attendre_etat(a_nous,200); verifier("elle remplace l'Explorateur",r is not None,r); c=depart('--activer'); verifier('le réglage s\'allume',c==0 and allume_(),(c,valeur()))
    nous('2-ouverture'); i=(lu_(DON+r'\barre.ini') or b'').decode('utf-8','replace'); open(DON+r'\barre.ini','a').write('') ; une_maj_livre=d1('installer',260,exe=TELE+r'\installer.exe',dossier=RACINE); dire({k_:v for k_,v in une_maj_livre.items() if k_!='frise'}); verifier('3-réinstallée : il est éteint pendant ce temps',not une_maj_livre.get('fautes')); verifier('3-réinstallée : fichiers entiers',not ecarts_(NEUF),ecarts_(NEUF)[:5]); revenu('3-réinstallée')
    retirer('4-retirée',None); dossier_supprime('5-supprimée'); e,g,d=ouverture('5-après',a_windows,t=100,guet=0,calme=10); verifier("5-après : l'Explorateur, comme sur un PC neuf",e); r=d1('registre'); verifier('5-après : plus aucune trace',r['shell'] is None and not r['opti'] and not any('opti monor' in m.lower() for m in r['menu']),r)
OUB='Depart.exe n'
if LOT=='garde0':
    t=tache(); n=toutes_notes(); dire(t,n); verifier('A1 compte ordinaire : la tâche est posée, sans droits de plus',t and t.get('droits')=='Limited' and len(t.get('ouvre',[]))==2 and 'Barre.exe' in t['ouvre'][0] and 'Depart.exe' in t['ouvre'][1],t); verifier('A1 notée',str(n['Veilleur'])=='1' and n['Armee'],n); dire('groupes',cmd('net','user',QUI)[1][-420:])
    la,s,d,v=chrono('A2-ouverture ordinaire'); verifier('A2 notre bureau',s is not None and a_nous(dedans('etat')),s); time.sleep(max(1,45-(s or 0))); t=tache(); z,v=arbre(d,60); w=[(round(q-z,1),n_,c[:140]) for q,n_,c,*_ in v if '--veiller-l-ouverture' in c]; verifier("A2 la tâche passe vers 25 s, ses deux actions, et finit avec 0",t and t['resultat']==0 and len(w)==2,(t,w)); e=un_seul('A2-après le passage du veilleur',d); verifier('A2 rien ne change',a_nous(e) and allume_() and str(toutes_notes()['Voulu'])=='1'); photo_session('A2')
    cmd('schtasks','/delete','/tn',TACHE,'/f'); verifier('A3 la tâche est supprimée à la main',tache() is None); la,s,d,v=chrono('A3-ouverture sans la tâche'); time.sleep(4); t=tache(); verifier('A3 elle est reposée',t and a_nous(dedans('etat')),(t,log_depuis(0)[-3:]))
    c=depart('--revenir'); verifier('A4 --revenir : code 0',c==0,c); propre('A4')
    c=depart('--activer'); x=ps1("$s=New-Object -ComObject Schedule.Service;$s.Connect();$f=$s.GetFolder('\\');$x=$f.GetTask('"+TACHE+"').Xml;$f.DeleteTask('"+TACHE+"',0);$t=$f.RegisterTask('"+TACHE+"',$x,6,$null,$null,3,'D:(A;;FA;;;"+SID+")(A;;FA;;;SY)(A;;FA;;;BA)');$t.Name"); dire('reposée par un administrateur',c,x[-300:],tache()); c=depart('--revenir'); verifier("A5 posée par un administrateur, retirée par la personne",c==0 and tache() is None,(c,tache()))
    x=ps1("$s=New-Object -ComObject Schedule.Service;$s.Connect();$f=$s.GetFolder('\\');$d=$f.GetSecurityDescriptor(4);$d;$f.SetSecurityDescriptor(($d -replace '^(D:[A-Z]*)','$1(D;;FA;;;"+SID+")'),0);$f.GetSecurityDescriptor(4)"); sd=x.strip().splitlines()[0] if x.strip() else ''; dire('planificateur refusé',x[-300:]); c=depart('--activer'); verifier('A6 planificateur refusé : pas allumé, rien écrit',c in(5,7),c); n=toutes_notes(); verifier('A6 : ni valeur, ni réglage voulu',valeur() is None and not any(n[x] for x in('Voulu','Ligne','Avant','Rates')),n); dire(ps1("$s=New-Object -ComObject Schedule.Service;$s.Connect();$s.GetFolder('\\').SetSecurityDescriptor('"+sd+"',0)")); dire('ensuite',depart('--activer'),depart('--revenir')); propre('A6 planificateur rendu')
    scenario_(); panne_cas("A7-Barre.exe absente et Depart.exe qui plante aussitôt",'plante@avant',barre=False,veut='windows',apres_veut='windows',raison=OUB)
if LOT=='garde1':
    scenario_(); panne_cas('B1-plante avant tout','plante@avant',veut='windows',apres_veut='windows',raison=OUB); panne_cas('B2-se fige avant tout','fige@avant',veut='windows',apres_veut='windows',raison=OUB); panne_cas('B3-panique au début','panique@debut',veut='windows',suivante=False); panne_cas('B4-se fige au début','fige@debut',veut='windows')
if LOT=='garde2':
    scenario_(); panne_cas('B5-plante une fois la valeur retirée','plante@retire',veut='windows',suivante=False); panne_cas('B6-plante une fois compté','plante@compte',veut='windows',suivante=False); panne_cas('B7-plante au travail','plante@travail',veut='windows',max_noir=15,suivante=False); panne_cas('B8-se fige au travail','fige@travail',veut='nous',max_noir=25,suivante=False); panne_cas('B9-se fige après le signe','fige@signe',veut='windows')
if LOT=='garde3':
    scenario_(); panne_cas('B10-plante après la preuve','plante@preuve'); panne_cas('B11-se fige après la preuve','fige@preuve',max_noir=25,suivante=False); panne_cas('B12-plante une fois la barre là','plante@tenue',veut='nous',apres_veut=None); panne_cas('B13-Depart.exe ne sait plus rien faire, Barre.exe entière','plante@avant,plante@veiller',veut='windows',apres_veut='windows')
def faux(corps): os.replace(DEP,DEP+'.vrai'); dire('faux lanceur',programme(DEP,corps))
def vrai_(): cmd('taskkill','/im','Depart.exe','/f'); time.sleep(1); os.path.exists(DEP+'.vrai') and os.replace(DEP+'.vrai',DEP)
def sortie_noire(nom):
    """L'écran est noir : ce que la personne peut faire. Ctrl + Maj + Échap, puis explorer.exe."""
    photo_session(nom.split()[0]+'-noir'); dedans('touches','0x11','0x10','0x1B'); time.sleep(8); e=montrer(nom+', Ctrl + Maj + Échap'); dire('gestionnaire',[x for x in e['programmes'] if x[0].lower() in('taskmgr.exe','taches.exe')]); photo_session(nom.split()[0]+'-gestionnaire'); verifier(nom+" : Ctrl + Maj + Échap ouvre le Gestionnaire des tâches",any(x[0].lower() in('taskmgr.exe','taches.exe') for x in e['programmes'])); dedans('lancer',r'C:\Windows\explorer.exe'); t=attendre_etat(a_windows,60); verifier(nom+" : explorer.exe ouvert de là rend le bureau",t is not None,t)
if LOT in('vrai1','vrai2'):
    # Un vrai fichier en panne, sans l'aide de notre Depart.exe d'essai.
    for i,(nom,corps) in enumerate([('qui plante aussitôt','unsafe_();return 0;}static void unsafe_(){Marshal.WriteInt32(IntPtr.Zero,1);'),('figé','Thread.Sleep(600000);return 0;'),('qui finit aussitôt avec 0','return 0;'),('qui finit aussitôt avec 3','return 3;')] if LOT=='vrai1' else [],1):
        if reste()<230: dire('plus le temps :',nom); break
        if not allumer_(): break
        q=f'V{i}-Depart.exe {nom}'; fermer_session(); faux(corps); la,s,d,v=chrono(q,150); verifier(q+' : un bureau et une barre, en moins de 45 s',s is not None and s<=45,s); time.sleep(max(3,45-(s or 0))); e=un_seul(q,d); photo_session(f'V{i}'); verifier(q+' : tout est rendu à Windows',valeur() is None and tache() is None,(valeur(),toutes_notes(),tache())); q+=', ouverture suivante, pas réparé'; la,s,d,v=chrono(q,100); verifier(q+' : Windows, sans attente',s is not None and s<30,s); vrai_()
    if LOT=='vrai2':
        # Le pire : ni l'un ni l'autre ne marche. Une ouverture, la suivante, puis les sorties.
        q='V5-Depart.exe plante et Barre.exe abîmée'; allumer_(); fermer_session(); cmd('taskkill','/im','Barre.exe','/f'); time.sleep(1); faux('unsafe_();return 0;}static void unsafe_(){Marshal.WriteInt32(IntPtr.Zero,1);'); os.replace(BAR,BAR+'.garde'); open(BAR,'wb').write(b'MZ abime'*500); noir=[]
        for n_ in(1,2):
            qn=f'{q}, ouverture {n_}'; la,s,d,v=chrono(qn,110); dire(qn,'=> bureau après',s,'valeur',valeur(),toutes_notes(),'tâche',tache()); noir.append(s); montrer(qn); photo_session(f'V5-{n_}')
            if s is None: sortie_noire(qn); dire('valeur ensuite',valeur())
        dire('V5 bilan, secondes avant un bureau à chaque ouverture :',noir); verifier(q+' : au moins à la seconde ouverture, un bureau',noir[1] is not None,noir)
        vrai_(); os.replace(BAR+'.garde',BAR); q='V6-réparés'; la,s,d,v=chrono(q,120); verifier(q+' : un bureau, le nôtre ou celui de Windows',s is not None,s); time.sleep(40); un_seul(q,d); dire('valeur',valeur(),toutes_notes(),tache())
        # Avec notre Depart.exe d'essai, qui plante aussi quand la tâche l'ouvre, et sans Barre.exe.
        vrai_(); scenario_(); allumer_(); q='V7-plante@avant,plante@veiller sans Barre.exe'; panne_('plante@avant,plante@veiller'); fermer_session(); cmd('taskkill','/im','Barre.exe','/f'); time.sleep(1); os.replace(BAR,BAR+'.garde'); la,s,d,v=chrono(q,100); dire(q,'=> bureau après',s,tache()); s is None and sortie_noire(q); os.replace(BAR+'.garde',BAR); panne_(None); q+=', réparés'; la,s,d,v=chrono(q,100); verifier(q+' : un bureau',s is not None,s)
if LOT=='lanceur2':
    # Un Depart.exe que Windows ne peut pas ouvrir : il ouvre l'Explorateur lui-même, et le veilleur rend la valeur.
    for i,(nom,casser,reparer,reste_) in enumerate([('absent',lambda: os.replace(DEP,DEP+'.vrai'),vrai_,False),('refusé',lambda: refuser(DEP,True),lambda: refuser(DEP,False),False),('abîmé',lambda: (os.replace(DEP,DEP+'.vrai'),open(DEP,'wb').write(b'MZ abime')),vrai_,False),('dossier déplacé',lambda: os.replace(RACINE,T+r'\Ailleurs'),lambda: os.replace(T+r'\Ailleurs',RACINE),True)],1):
        if reste()<200: dire('plus le temps :',nom); break
        if not allumer_(): break
        q=f'L{i}-Depart.exe {nom}'; fermer_session(); cmd('taskkill','/im','Barre.exe','/f'); time.sleep(1); casser(); la,s,d,v=chrono(q,100,a_windows); verifier(q+" : l'Explorateur, sans attente",s is not None and s<30,s); time.sleep(max(3,50-(s or 0))); un_seul(q,d); verifier(q+(' : la valeur reste, sans mal' if reste_ else ' : la valeur est rendue'),bool(valeur())==reste_ and (reste_ or tache() is None),(valeur(),toutes_notes(),tache())); reparer()
if LOT=='regles':
    allumer_(); INI=DON+r'\barre.ini'; k.CreateFileW.restype=C.c_void_p; k.CreateFileW.argtypes=[W.LPCWSTR,W.DWORD,W.DWORD,C.c_void_p,W.DWORD,W.DWORD,C.c_void_p]; k.CloseHandle.argtypes=[C.c_void_p]; import threading
    def tenir_ini(sec):
        h=k.CreateFileW(INI,0x80000000,0,None,3,0,None); ok=h and h!=C.c_void_p(-1).value
        def lacher():
            attendre(lambda: any(x['nom'].lower()=='barre.exe' for x in processus()),60,.05); time.sleep(sec); k.CloseHandle(h)
        threading.Thread(target=lacher,daemon=True).start(); return ok
    fermer_session(); time.sleep(2); verifier('R1 barre.ini tenu',tenir_ini(4)); la,s,d,v=chrono('R1-barre.ini tenu 4 s'); verifier('R1 la barre attend puis tient la place',s is not None and a_nous(dedans('etat')),s); time.sleep(3); verifier('R1 toujours allumé',allume_(),toutes_notes()); print(*log_depuis(0)[-3:],sep='\n      ')
    fermer_session(); time.sleep(2); verifier('R2 barre.ini tenu',tenir_ini(14)); la,s,d,v=chrono('R2-barre.ini tenu 14 s'); verifier("R2 un bureau, et le réglage reste voulu",s is not None and str(toutes_notes()['Voulu'])=='1',(s,toutes_notes())); time.sleep(20); un_seul('R2-ensuite',d); verifier('R2 un autre essai la prochaine fois',allume_(),valeur()); print(*log_depuis(0)[-4:],sep='\n      ')
    la,s,d,v=chrono('R3-ouverture suivante'); verifier('R3 notre bureau',s is not None and a_nous(dedans('etat')),s); time.sleep(10)
    P_RUN=r'Software\Microsoft\Windows\CurrentVersion\Policies\Explorer\Run'; cmd('reg','add','HKLM\\'+P_RUN,'/v','essaim','/t','REG_SZ','/d',rf'cmd.exe /d /c cd>>{MQ}\REGLE-PC.txt','/f'); cmd('reg','add',rf'HKU\{SID}\{P_RUN}','/v','essaiu','/t','REG_SZ','/d',rf'cmd.exe /d /c cd>>{MQ}\REGLE-PERSONNE.txt','/f'); la,s,d,v=chrono('R4-programmes imposés par une règle'); time.sleep(20); m=marques(False); verifier('R4 chacun une fois',all(m.get(x,'').count('C:\\')==1 for x in('REGLE-PC','REGLE-PERSONNE')),m); cmd('reg','delete','HKLM\\'+P_RUN,'/f'); cmd('reg','delete',rf'HKU\{SID}\{P_RUN}','/f')
    allumer_(); q='R5-un jeu en plein écran dès l\'ouverture'; dedans('ecrire',R_+r'\Run','essai-plein',f'"{sys.executable}" -c "import tkinter as t;r=t.Tk();r.attributes(\'-fullscreen\',1,\'-topmost\',1);r.after(60000,r.destroy);r.mainloop()"'); la,s,d,v=chrono(q,60,lambda e: a_nous(e) or bool(e['interface'] and e['interface'][2]=='le nôtre')); time.sleep(35); verifier(q+' : pas comptée ratée, toujours allumé',allume_() and not toutes_notes()['Rates'],(s,toutes_notes())); photo_session('R5'); dedans('ecrire',R_+r'\Run','essai-plein','-')
    # Remplacer=0, écrit à la main pendant que la session est fermée.
    fermer_session(); t=open(INI,encoding='utf-8').read(); open(INI,'w',encoding='utf-8').write(re.sub(r'(?m)^Remplacer=1','Remplacer=0',t)); la,s,d,v=chrono('R6-Remplacer=0 écrit à la main',cond=a_windows); verifier("R6 l'Explorateur, et réglage éteint avec sa raison",s is not None and valeur() is None and 'ne rempla' in (toutes_notes()['Raison'] or ''),(s,valeur(),toutes_notes())); time.sleep(3); un_seul('R6',d); propre('R6')
    dedans('commande',BAR,'--remplacer','oui'); allumer_(); cmd('taskkill','/im','Barre.exe','/f'); fermer_session(); time.sleep(2); os.replace(RACINE,T+r'\Supprime'); la,s,d,v=chrono('R7-dossier supprimé à la main',cond=a_windows); verifier("R7 l'Explorateur sans attente",s is not None and s<30,s); time.sleep(max(3,40-(s or 0))); un_seul('R7',d); photo_session('R7'); dire('ce qui reste, sans effet :',valeur(),tache()); os.replace(T+r'\Supprime',RACINE)
if LOT=='veilleur':
    # Les Paramètres, puis une application du Store, ouverts au moment où le veilleur regarde. Il ne doit rien toucher.
    for i,(nom,quoi) in enumerate([('Paramètres','ms-settings:display'),('Store','ms-windows-store:'),('rien','')],1):
        if reste()<200: dire('plus le temps :',nom); break
        if not allumer_(): break
        q=f'W{i}-veilleur pendant que {nom} est ouvert'; la,s,d,v=chrono(q); n0=len(log_depuis(0))
        quoi and dire('ouvert',d1('ouvrir',60,quoi=quoi),'à',round(time.time()-d)); attendre(lambda: time.time()-d>20,30); dire('avant le veilleur',dedans('etat')['interface']); vus=[]
        while time.time()-d<70: e=dedans('etat'); vus.append((round(time.time()-d),'nous' if a_nous(e) else 'windows' if a_windows(e) else 'bureau prêté, notre barre là' if e.get('notre') and e['notre'][0] else 'NI BARRE NI BUREAU',(e.get('interface') or [0,'?'])[1])); time.sleep(2)
        dire(vus); photo_session(f'W{i}'); ex=[x for x in vies(d) if x['nom']=='explorer.exe']; verifier(q+" : la barre reste, l'Explorateur n'est pas ouvert",not ex and bool(dedans('etat')['notre']) and allume_(),([(round(x['ne']-d),x['de'],x['commande']) for x in ex],log_depuis(n0)[-3:],valeur(),toutes_notes()['Raison'])); t=tache(); verifier(q+' : la tâche a bien tourné, et rendu 0',t and t['resultat']==0,t)
if LOT=='longue':
    # L'Explorateur ouvert par la tâche planifiée vit-il encore après la limite de celle-ci (15 minutes) ?
    scenario_(); allumer_(); panne_('plante@avant'); la,s,d,v=chrono('T1-ouvert par la tâche',150); panne_(None); verifier('T1 un bureau',s is not None,s); time.sleep(15); p0=[x for x in vies(d) if x['nom']=='explorer.exe' and not x['fin']]; dire([(x['pid'],x['de'],x['commande']) for x in p0]); att_=min(16.5*60,reste()-60); dire('attente',round(att_)); time.sleep(max(1,att_)); v=vies(d); q_=[x for x in v if x['nom']=='explorer.exe']; dire([(x['pid'],x['fin'] and round(x['fin']-d),x['code']) for x in q_]); e=un_seul('T1-seize minutes après',d); verifier("T1 le même Explorateur est toujours là",p0 and any(x['pid']==p0[0]['pid'] and not x['fin'] for x in q_)); dire(tache())
# ---- Partie E : Paramètres et applications du Store pendant que le veilleur regarde, secours lent, planificateur muet, jeu, Depart.exe en retard.
HOTE='ShellAppRuntime.exe'
def dans(nom): s_=la_session(); return [x for x in processus() if x['nom'].lower()==nom.lower() and x['ses']==s_]
def ligne_de(pid):
    """La ligne de commande d'un programme, lue directement : PowerShell met 20 s sur ARM."""
    k.OpenProcess.restype=C.c_void_p; h=k.OpenProcess(0x1000,False,pid)
    if not h: return '?'
    b=C.create_string_buffer(70000); l=C.c_ulong(); f=nt.NtQueryInformationProcess; f.argtypes=[C.c_void_p,C.c_int,C.c_void_p,C.c_ulong,C.c_void_p]; s=f(h,60,b,70000,C.byref(l)); k.CloseHandle.argtypes=[C.c_void_p]; k.CloseHandle(h)
    if s: return '?'
    n=C.c_ushort.from_buffer(b,0).value; return C.wstring_at(C.c_size_t.from_buffer(b,8).value,n//2)
nt.RtlAdjustPrivilege(20,1,0,C.byref(C.c_ubyte()))
def barres_():
    """Le numéro de la barre elle-même, celui de son gardien et de tous ses aides."""
    b=dans('Barre.exe'); q={x['pid']:ligne_de(x['pid']) for x in b+dans('cmd.exe')}
    return dict(la_barre=[x['pid'] for x in b if not any(m in q[x['pid']] for m in('--aide','--garde','--secours','--bureau','--veiller'))],toutes=[x['pid'] for x in b],gardien=[x['pid'] for x in dans('cmd.exe') if 'OM_BARRE' in q[x['pid']]],hote=[x['pid'] for x in dans(HOTE)])
def notes_secours(): return {os.path.basename(f):(lu_(f) or b'').decode('utf-8','replace').splitlines() for f in glob.glob(DON+r'\secours-*.tsv')}
def parametres(par_la_barre=True,quoi='ms-settings:display'):
    """Ouverts par la barre (Windows + I), comme la personne ; sinon par un autre programme."""
    if par_la_barre: dedans('touches','0x5B','0x49'); return d1('cadres',60)
    return d1('ouvrir',60,quoi=quoi)
def la_barre_(): 
    """Le numéro de la barre, sans passer par PowerShell (20 s sur ARM)."""
    f=os.path.join(F,'pid-barre.py'); open(f,'w',encoding='utf-8').write("r=pid_de(u.FindWindowW(None,'Barre Opti Monor'))"); return dedans('python',f)
def prete_(nom,vite=False):
    e=dedans('etat'); b=dict(la_barre=[la_barre_()],hote=[x['pid'] for x in dans(HOTE)]) if vite else barres_(); ok=bool(b['hote']) and bool(e.get('interface')) and e['interface'][2]!='le nôtre' and bool(e['notre'] and e['notre'][0]); verifier(nom+" : la place du bureau est bien prêtée, sinon l'essai ne prouve rien",ok,(e.get('interface'),b)); return ok,b
def e1_cas(nom,a,ouvrir,jusqu=62):
    if reste()<170: dire('plus le temps :',nom); return
    if not allumer_(): return
    n0=len(log_depuis(0)); la,s,d,v=chrono(nom); b0=dict(la_barre=[la_barre_()]); z=next((q for q,n,*_ in v if n=='userinit.exe'),d)
    attendre(lambda: time.time()-z>=a,40,.05); dire('ouvert',ouvrir(),'demandé à',a,'s, là à',round(time.time()-z,1),'s après userinit'); prete_(nom,True); dire('place prêtée vue à',round(time.time()-z,1)); vus=[]
    while time.time()-z<jusqu: e=dedans('etat'); vus.append((round(time.time()-z),'nous' if a_nous(e) else 'windows' if a_windows(e) else 'prêté, barre là' if e.get('notre') and e['notre'][0] else 'NI BARRE NI BUREAU')); time.sleep(1.5)
    b1=dict(la_barre=[la_barre_()]); dire(vus); photo_session(nom.split('-')[0]); w=vies(d); ex=[(round(x['ne']-z,1),x['de'],x['commande']) for x in w if x['nom']=='explorer.exe']; t=tache(); v_=[(round(x['ne']-z,1),x['nom'],x['fin'] and round(x['fin']-z,1),x['code']) for x in w if '--veiller-l-ouverture' in x['commande']]; l=log_depuis(n0); dire('veilleur',v_,'barre',b0,b1); print('   depart.log',*l,sep='\n      ')
    verifier(nom+' : la tâche est passée, et a fini avec 0',t and t['resultat']==0 and len(v_)>=2 and all(x[2] and x[3] in('0x0','0') for x in v_),(t and t['resultat'],v_)); verifier(nom+' : la même barre, toujours là',b0['la_barre'] and b0['la_barre']==b1['la_barre'],(b0['la_barre'],b1['la_barre'])); verifier(nom+" : aucun Explorateur, rien du veilleur dans le journal",not ex and not any('veilleur' in x for x in l),(ex,[x for x in l if 'veilleur' in x])); c=d1('cadres',30); verifier(nom+" : l'application est toujours ouverte",bool(c),c); verifier(nom+' : le réglage est toujours allumé',allume_() and not toutes_notes()['Rates'],valeur())
    d1('fermer_cadres'); time.sleep(2); r=attendre_etat(a_nous,40); verifier(nom+" : l'application fermée, le bureau est de nouveau à nous",r is not None,r)
if LOT=='e1a':
    calc=d1('protocoles',noms=['ms-windows-store']); store='ms-windows-store:' if calc else 'windowsdefender:'; dire('application du Store :',store)
    e1_cas('E1a-Paramètres tôt, par la barre',6,lambda: parametres()); e1_cas("E1b-application du Store tôt, par un autre programme",6,lambda: parametres(False,store)); e1_cas('E1c-Paramètres à 23,5 s, par la barre',23.5,lambda: parametres()); e1_cas('E1d-Paramètres à 24,5 s, par un autre programme',24.5,lambda: parametres(False))
def tout_couper(nom):
    """Toutes nos barres et leur gardien, d'un coup."""
    b=barres_(); c=cmd('taskkill','/f',*[y for x in b['gardien']+b['toutes'] for y in('/pid',str(x))]); time.sleep(1.5); a=barres_(); n=notes_secours(); dire('coupé',b,'reste',a,n); ok=not a['toutes'] and not a['gardien'] and a['hote']==b['hote'] and bool(b['hote']); verifier(nom+' : plus aucune barre à nous, et le programme prêté vit encore',ok,(a,n)); return b['hote'],n
def vers_prete(nom):
    """Tout fermer pour de vrai, notre bureau revenu, puis Paramètres neufs et la place prêtée."""
    d1('fermer_cadres'); cmd('taskkill','/f','/im','SystemSettings.exe'); r=attendre_etat(a_nous,45); dire('notre bureau revenu après',r)
    if r is None: dire("remise en place : on repart d'une session neuve"); cmd('taskkill','/f','/im',HOTE); cmd('taskkill','/f','/im','Barre.exe'); time.sleep(1); allumer_(); r=attendre_etat(a_nous,90)
    verifier(nom+' : notre barre au départ',r is not None,r); parametres(False); attendre(lambda: dans(HOTE),20); time.sleep(8); return prete_(nom)
def explorateur_entier(nom,d):
    e=montrer(nom); v=[x for x in vies(d) if x['nom']=='explorer.exe' and not x['fin'] and '/factory' not in x['commande'].lower()]; verifier(nom+" : l'Explorateur tient le bureau et la barre, un seul, aucun dossier ouvert",a_windows(e) and len(v)==1 and not any(f[0]=='CabinetWClass' for f in e['fenetres']),(e['interface'],e['barre'],[x['commande'] for x in v],[f[:2] for f in e['fenetres'] if f[0]=='CabinetWClass']))
def prevue(nom): cmd('schtasks','/change','/tn',TACHE,'/disable'); ok,b=vers_prete(nom); h,n=tout_couper(nom); verifier(nom+" : la ligne « hote » est notée",any(l.startswith('hote\t') for v in n.values() for l in v),n); return h
def ancien_parti(nom,h): b=barres_(); n=notes_secours(); verifier(nom+" : l'ancien programme prêté est parti, sa ligne aussi",h and not set(h)&set(b['hote']) and not any(l.startswith('hote\t'+str(h[0])+'\t') for v in n.values() for l in v),(h,b['hote'],n))
def explorateurs(d): return [(round(x['ne']-d,1),x['commande']) for x in vies(d) if x['nom']=='explorer.exe']
if LOT=='e1b':
    nous('0-ouverture',calme=32,photo_=False)
    for i in(1,2):
        q=f'E1e{i}-plus aucune barre, Paramètres ouverts, la tâche passe'; cmd('schtasks','/change','/tn',TACHE,'/enable'); ok,b=vers_prete(q); h,n=tout_couper(q); d=time.time(); cmd('schtasks','/run','/tn',TACHE); r=attendre_etat(a_windows,90); dire('bureau de Windows après',r); time.sleep(8); explorateur_entier(q,d); verifier(q+' : le programme prêté est parti',h and not set(h)&set(barres_()['hote']),(h,barres_()['hote'])); photo_session(f'E1e{i}'); print(*log_depuis(0)[-4:],sep='\n      '); cmd('taskkill','/f','/im','SystemSettings.exe'); dedans('lancer',BAR); dire('notre barre rouverte à la main, place reprise après',attendre_etat(a_nous,100))
    for i in(1,2):
        if reste()<150: dire('plus le temps'); break
        q=f'E1f{i}-barre neuve, --sans-explorateur'; h=prevue(q); d=time.time(); dedans('lancer',BAR,'--sans-explorateur','--donnees',DON); r=attendre_etat(a_nous,45); dt=round(time.time()-d,1); verifier(q+' : notre bureau et notre barre en moins de 15 s',r is not None and dt<=15,dt); time.sleep(3); ancien_parti(q,h); ex=explorateurs(d); verifier(q+' : aucun explorer.exe',not ex,ex); photo_session(f'E1f{i}'); dire('fenêtre de Paramètres encore là',d1('cadres',30)); d1('ouvrir',60,quoi='ms-settings:about'); time.sleep(6); dire('Paramètres redemandés ensuite : ',dedans('etat').get('interface'),barres_()); photo_session(f'E1f{i}-redemandé'); journal(8)
    cmd('schtasks','/change','/tn',TACHE,'/enable')
if LOT=='e1c':
    nous('0-ouverture',calme=32,photo_=False)
    for i in(1,2):
        if reste()<200: dire('plus le temps'); break
        q=f'E1g{i}-barre neuve, sans rien'; h=prevue(q); d=time.time(); dedans('lancer',BAR); w=attendre_etat(a_windows,20); r=attendre_etat(a_nous,30); dire("l'Explorateur complet après",w,'; notre bureau, Paramètres toujours ouverts, après',r)
        if r is None: e=dedans('etat'); verifier(q+" : pendant ce temps, le bureau de Windows et une barre",en_place(e) and e['interface'][1].lower()=='explorer.exe',(e['interface'],e['barre'],e['notre'])); photo_session(f'E1g{i}-attente'); cmd('taskkill','/f','/im','SystemSettings.exe'); x=time.time(); r=attendre_etat(a_nous,60); dire('Paramètres fermés : notre bureau après',round(time.time()-x,1))
        dt=round(time.time()-d,1); verifier(q+' : notre bureau et notre barre ensuite',r is not None,dt); time.sleep(3); ancien_parti(q,h); ex=explorateurs(d); verifier(q+" : l'Explorateur ouvert une seule fois, sans dossier",len([x for x in ex if '/factory' not in x[1]])==1 and not any(f[0]=='CabinetWClass' for f in dedans('etat')['fenetres']),ex); photo_session(f'E1g{i}'); journal(8)
    q="E1h-programme prêté sans sa ligne : pas à nous"; h=prevue(q)
    for f in glob.glob(DON+r'\secours-*.tsv'): x=(lu_(f) or b'').decode('utf-8','replace'); open(f,'w',encoding='utf-8',newline='').write(''.join(l for l in x.splitlines(True) if not l.startswith('hote\t')))
    d=time.time(); dedans('lancer',BAR,'--sans-explorateur','--donnees',DON); time.sleep(50); b=barres_(); verifier(q+" : il n'est pas arrêté",h and set(h)<=set(b['hote']),(h,b['hote'])); montrer(q); photo_session('E1h'); dire('Explorateur ouvert',explorateurs(d)); journal(12); dire('barre.ini',[l for l in (lu_(DON+r'\barre.ini') or b'').decode('utf-8','replace').splitlines() if l.startswith('Remplacer')],toutes_notes(),valeur()); cmd('schtasks','/change','/tn',TACHE,'/enable')
    la,s,d,v=chrono('E1h-ouverture suivante',60); dire(s); montrer('E1h-ouverture suivante'); verifier('E1h-ouverture suivante : un bureau complet, à nous ou à Windows',en_place(dedans('etat'))); photo_session('E1h-suivante')
if LOT=='e2':
    for q,sec,gagne in(('E2a-Barre.exe refusée 2,5 s juste après son ouverture',2.5,True),('E2b-refusée 20 s',20,False)):
        allumer_(); i0=lu_(DON+r'\barre.ini').decode('utf-8','replace'); dire(dedans('commande',BAR,'--quitter',attente=70)); dire("l'Explorateur",attendre_etat(a_windows,60)); dedans('lancer',BAR); attendre(lambda: dans('Barre.exe'),10,.01); refuser(BAR,True); time.sleep(sec); refuser(BAR,False); r=attendre_etat(a_nous,200 if gagne else 25); i1=lu_(DON+r'\barre.ini').decode('utf-8','replace'); g=lambda i: [l for l in i.splitlines() if l.startswith(('Remplacer','Tous'))]; l=(lu_(DON+r'\barre.log') or b'').decode('utf-8','replace').splitlines()[-25:]; dire('place',r,g(i0),g(i1),valeur(),toutes_notes()); print(*l,sep='\n      '); vu=[x for x in l if "ne s'ouvre pas" in x]; verifier(q+' : le secours a bien tardé',bool(vu),vu)
        if gagne: verifier(q+' : la place est prise ensuite, rien de changé',r is not None and g(i0)==g(i1) and allume_() and toutes_notes()['Voulu']=='1',(r,g(i1)))
        else: n=toutes_notes(); verifier(q+" : elle renonce pour cette fois, bureau de Windows là",r is None and en_place({**dedans('etat'),'notre':None}),r); verifier(q+' : réglages gardés (Remplacer, Voulu, Shell)','Remplacer=1' in g(i1) and g(i0)==g(i1) and n['Voulu']=='1' and allume_(),(g(i1),n,valeur())); dire('raison au journal',l[-6:]); montrer(q); photo_session('E2b'); dire(dedans('commande',BAR,'--quitter',attente=70)); time.sleep(3); dedans('lancer',BAR); r=attendre_etat(a_nous,200); verifier(q+' : barre rouverte ensuite, elle reprend la place toute seule',r is not None,r)
def planificateur(fige):
    p=int(re.search(r'PID\s*:\s*(\d+)',cmd('sc','queryex','Schedule',long=3000)[1])[1]); k.OpenProcess.restype=C.c_void_p; h=k.OpenProcess(0x800,False,p); f=nt.NtSuspendProcess if fige else nt.NtResumeProcess; f.argtypes=[C.c_void_p]; r=f(h); dire('planificateur','figé' if fige else 'rendu',p,hex(r&0xffffffff)); k.CloseHandle(h); return r==0
if LOT=='e3':
    dedans('commande',BAR,'--remplacer','oui'); dire(depart('--revenir')); propre('E3 au départ')
    try:
        verifier('E3a planificateur figé',planificateur(True)); d=time.time(); c=dedans('commande',DEP,'--activer',attente=90); dt=round(time.time()-d,1); d=time.time(); x=dedans('commande',BAR,'--etat'); dx=round(time.time()-d,2); planificateur(False); verifier('E3a --activer : code 7',isinstance(c,list) and c[0]==7,(c,dt)); verifier('E3a la barre répond pendant ce temps',isinstance(x,list) and x[0]==2 and dx<3,(x,dx)); propre('E3a rien écrit')
        verifier('E3b allumé',depart('--activer')==0); planificateur(True); d=time.time(); c=dedans('commande',DEP,'--revenir',attente=90); dt=round(time.time()-d,1); v=valeur(); n=toutes_notes(); planificateur(False); verifier('E3b éteint pendant le blocage : valeur et réglage partis',v is None and n['Voulu'] is None,(c,dt,v,n)); t=attendre(lambda: tache() is None,80,3); dire('tâche partie après',t,tache())
        if tache(): la,s,d,v=chrono('E3b-ouverture suivante'); time.sleep(40); verifier('E3b la tâche part au plus tard à l\'ouverture suivante',tache() is None,tache()); allumer_(); depart('--revenir')
        c=[(depart('--activer'),depart('--revenir')) for _ in range(10)]; verifier('E3c dix fois de suite',all(x==(0,0) for x in c),c); propre('E3c')
        depart('--activer'); ouvrir_appli(); planificateur(True); x=d1('installer',260,exe=TELE+r'\installer.exe',dossier=RACINE); dire({k_:v for k_,v in x.items() if k_!='frise'}); time.sleep(50); u_=d1('clics',60,noms=['*']); mots=' '.join(str(y) for y in u_); planificateur(False); dire('textes de l\'application',[l for l in mots.split('\n') if 'Text' in l][:40]); photo_session('E3d'); verifier("E3d le message parle des tâches planifiées, jamais d'un antivirus",('tâches planifiées' in mots or 'planificateur' in mots) and 'antivirus' not in mots); fermer_appli(); ouvrir_appli(); b=attendre(allume_,260,2); verifier('E3d service rendu et Opti Monor rouvert : rallumé',b is not None and tache(),(b,toutes_notes(),tache()))
    finally: planificateur(False)
if LOT=='e4':
    nous('0-ouverture',photo_=False)
    for essai in(1,2,3): x=d1('jeu',60); dire(x); verifier(f'E4 essai {essai} : le jeu revient devant dès qu\'il répond',x.get('fin')=='jeu',x)
    print(*[l for l in (lu_(DON+r'\barre.log') or b'').decode('utf-8','replace').splitlines()[-20:]],sep='\n      '); photo_session('E4')
if LOT=='e5':
    scenario_(); n0=len(log_depuis(0)); panne_cas('E5a-Depart.exe en retard au travail','lent@travail',veut='nous',max_noir=25,suivante=False); l=log_depuis(n0); verifier('E5a le retardataire s\'en va, réglage remis',any('trop tard' in x for x in l) and allume_() and not toutes_notes()['Rates'],(l[-5:],toutes_notes()))
    panne_cas('E5b-en retard, et Barre.exe absente','lent@travail',barre=False,max_noir=40,suivante=False); dire(toutes_notes())
if LOT=='appli':
    # L'écran reste noir (tâche supprimée à la main) : la personne ouvre Opti Monor par le Gestionnaire des tâches.
    scenario_(); allumer_(); panne_('plante@avant'); cmd('schtasks','/delete','/tn',TACHE,'/f'); q='D1-Opti Monor ouvert sur un écran noir'; la,s,d,v=chrono(q,45); dire('bureau',s); panne_(None); verifier(q+" : l'écran était bien noir",s is None,s); dedans('lancer',EXE); mots=''; fin_=time.time()+40
    while time.time()<fin_ and "pas marché à cette ouverture" not in mots: mots=' '.join(str(y) for y in d1('clics',60,noms=['*']))
    dire([l for l in mots.split('\n') if 'Explorateur' in l or 'Windows' in l][:12]); photo_session('D1'); n=toutes_notes(); verifier(q+' : la valeur est rendue, raison notée, plus de tâche',valeur() is None and OUB in (n['Raison'] or '') and tache() is None,(valeur(),n)); verifier(q+" : et c'est dit","pas marché à cette ouverture" in mots)
if LOT=='accident2':
    for i in range(2):
        for nom,geste in((f'{i}a-lanceur arrêté net',lambda: dire(dedans('tuer','Depart.exe','1'))),(f'{i}b-tout arrêté net',lambda: dire(dedans('tuer','Depart.exe','1'),dedans('tuer','Barre.exe','1')))):
            if reste()<230: dire('plus le temps :',nom); break
            if not allumer_(): break
            titre(nom); fermer_session(); bouchon('Thread.Sleep(600000);return 0;'); marques(); d=DEBUT[0]=time.time(); ouvrir_session(); attendre(lambda: any(x['nom'].lower()=='depart.exe' for x in processus()),15); time.sleep(4); verifier(nom+' : la valeur est déjà retirée',valeur() is None,valeur()); geste(); r=attendre_etat(a_windows,100); verifier(nom+" : l'Explorateur est là",r is not None,r); time.sleep(40); un_seul(nom,d); dire(valeur(),toutes_notes()); remettre()
# ---- Partie F : les notes du secours perdues, tenues par un autre, ou coupées.
def lignes_notes(): return [l for v in notes_secours().values() for l in v]
def perdre_hote():
    for f in glob.glob(DON+r'\secours-*.tsv'): x=(lu_(f) or b'').decode('utf-8','replace'); open(f,'w',encoding='utf-8',newline='').write(''.join(l for l in x.splitlines(True) if not l.startswith('hote\t')))
    dire('ligne effacée, il reste',lignes_notes())
def blog(): return (lu_(DON+r'\barre.log') or b'').decode('utf-8','replace').splitlines()
def dossiers(e): return sum(f[0]=='CabinetWClass' for f in e.get('fenetres') or [])
def f1_cas(nom,geste,combien=180):
    """La ligne perdue, le geste, puis trois minutes à regarder."""
    cmd('schtasks','/change','/tn',TACHE,'/disable'); ok,b=vers_prete(nom); h=b['hote']; perdre_hote(); n0=len(blog()); n1=len(log_depuis(0)); d=time.time(); geste(b); vus=[]; maxi=0; essaye=set()
    while time.time()-d<combien:
        e=dedans('etat'); maxi=max(maxi,dossiers(e)); q=(e['interface'] and e['interface'][1],bool(e['notre'] and all(e['notre'])),dossiers(e)); essaye|={l for l in lignes_notes() if l.startswith('hote_essaye')}
        if not vus or vus[-1][1:]!=q: vus.append((round(time.time()-d),)+q)
        time.sleep(2)
    dire('suite (secondes, bureau tenu par, notre barre visible, dossiers)',vus); e=montrer(nom); photo_session(nom.split('-')[0]); ex=[x for x in explorateurs(d) if '/factory' not in x[1].lower() and '-embedding' not in x[1].lower()]; l=blog()[n0:]; l2=log_depuis(n1); print(*(l[-14:]+['-- depart.log']+l2[-5:]),sep='\n      '); dit=[x for x in l+l2 if "rien ne dit qu'il est à nous" in x]
    verifier(nom+' : explorer.exe ouvert une fois au plus',len(ex)<=1,ex); verifier(nom+' : une fenêtre de dossier au plus',maxi<=1,maxi); verifier(nom+' : la ligne « hote_essaye »',bool(essaye),(essaye,lignes_notes())); verifier(nom+' : « rien ne dit » une seule fois par journal',dit and len([x for x in l if "rien ne dit qu'il est à nous" in x])<=1,dit); verifier(nom+' : notre barre vit et se voit',bool(e['notre'] and all(e['notre'])),e['notre']); verifier(nom+" : le programme de Windows n'est pas arrêté",h and set(h)<=set(barres_()['hote']),(h,barres_()['hote']))
    d=time.time(); cmd('taskkill','/f','/im',HOTE); w=attendre_etat(lambda e: a_windows(e) or a_nous(e),90); dire('programme arrêté à la main : un bureau complet après',w); cmd('taskkill','/f','/im','SystemSettings.exe'); verifier(nom+' : arrêté à la main, un bureau et une barre reviennent',w is not None,w); d1('fermer_dossiers',30); r=attendre_etat(a_nous,100); verifier(nom+' : puis notre bureau, Paramètres et dossiers fermés',r is not None,(r,round(time.time()-d))); dire('Remplacer',[l for l in (lu_(DON+r'\barre.ini') or b'').decode('utf-8','replace').splitlines() if l.startswith('Remplacer')],lignes_notes()); photo_session(nom.split('-')[0]+'-fin')
    if r is None: dedans('commande',BAR,'--remplacer','oui'); dire('remise à la main',attendre_etat(a_nous,120))
def tuer_(v): dire('arrêtés',v,cmd('taskkill','/f',*[y for x in v for y in('/pid',str(x))]))
if LOT=='f1a':
    nous('0-ouverture',calme=32,photo_=False); f1_cas('F1a-la barre seule arrêtée',lambda b: tuer_(b['la_barre']))
    def tout_puis_barre(b): tuer_(b['gardien']+barres_()['toutes']); time.sleep(1.5); dire('reste',barres_()); dedans('lancer',BAR)
    f1_cas('F1b-tout arrêté, barre rouverte',tout_puis_barre)
if LOT=='f1b':
    nous('0-ouverture',calme=32,photo_=False)
    def tout_puis_tache(b): tuer_(b['gardien']+barres_()['toutes']); time.sleep(1.5); dedans('lancer',BAR); time.sleep(3); cmd('schtasks','/change','/tn',TACHE,'/enable'); dire('tâche',cmd('schtasks','/run','/tn',TACHE))
    f1_cas('F1c-tout arrêté, barre rouverte, puis la tâche',tout_puis_tache)
    def tache_seule(b): tuer_(b['gardien']+barres_()['toutes']); time.sleep(1.5); cmd('schtasks','/change','/tn',TACHE,'/enable'); dire('tâche',cmd('schtasks','/run','/tn',TACHE))
    allumer_(); nous('1-ouverture suivante',calme=32,photo_=False); f1_cas('F1d-tout arrêté, la tâche seule, sans rouvrir la barre',tache_seule,90)
if LOT=='f2':
    nous('0-ouverture',calme=32,photo_=False); k.CreateFileW.restype=C.c_void_p; k.CreateFileW.argtypes=[C.c_wchar_p,W.DWORD,W.DWORD,C.c_void_p,W.DWORD,W.DWORD,C.c_void_p]; k.CloseHandle.argtypes=[C.c_void_p]
    for i,par in((1,False),(2,True)):
        q=f'F2{i}-notes tenues, Paramètres demandés '+('par la barre' if par else 'par un autre programme'); f=max(glob.glob(DON+r'\secours-*.tsv'),key=os.path.getmtime); avant=lu_(f); n0=len(blog()); h=k.CreateFileW(f,0x80000000,0,None,3,0,None); verifier(q+' : fichier tenu',h not in(None,C.c_void_p(-1).value),(f,avant)); parametres(par); time.sleep(30); e=montrer(q); b=barres_(); photo_session(f'F2{i}'); k.CloseHandle(h); apres=lu_(f); l=blog()[n0:]; print(*l[-12:],sep='\n      ')
        verifier(q+' : le programme prêté ne reste pas ouvert',not b['hote'],b); verifier(q+" : un bureau et une barre, et Paramètres s'ouvre",en_place(e) and any(x[0]=='ApplicationFrameWindow' and x[1] for x in e['fenetres']),e['interface']); verifier(q+' : « ne peut pas être noté » est dit',any('ne peut pas être noté' in x for x in l)); verifier(q+" : ses lignes d'avant sont toutes là",avant==apres or set((avant or b'').split())<=set((apres or b'').split()),(avant,apres)); cmd('taskkill','/f','/im','SystemSettings.exe'); r=attendre_etat(a_nous,120); verifier(q+' : puis notre bureau',r is not None,r)
if LOT=='f3':
    nous('0-ouverture',calme=32,photo_=False); cmd('schtasks','/change','/tn',TACHE,'/disable'); S_=[]
    for i in range(20):
        if reste()<130: dire('plus le temps, essais faits :',i); break
        ms=i*1500//19; f=os.path.join(F,'demande.py'); open(f,'w',encoding='utf-8').write("os.startfile('ms-settings:about'); r=1"); dedans('python',f); time.sleep(ms/1000); v=barres_(); cmd('taskkill','/f',*[y for x in v['gardien']+v['toutes'] for y in('/pid',str(x))]); time.sleep(.4); v=barres_(); v['toutes'] and cmd('taskkill','/f',*[y for x in v['gardien']+v['toutes'] for y in('/pid',str(x))]); brut_=notes_secours(); hote=barres_()['hote']; dedans('lancer',BAR); t=attendre_etat(en_place,90); e=dedans('etat'); neufs=[os.path.basename(x) for x in glob.glob(DON+r'\secours-*.neuf*')]; cmd('taskkill','/f','/im','SystemSettings.exe'); cmd('taskkill','/f','/im','ApplicationFrameHost.exe'); r=attendre_etat(a_nous,90); mauvais=[n for n,l in brut_.items() if not l or any(not re.match(r'(coupe|etat\t\d+|interface\t\d+|hote\t\d+\t\d+|hote_essaye\t.*|place\t-?\d+|ancien\t\d+\t\d+|occupe\t\d+\t\d+|relance\t\d+|arret\t\d+)$',x) for x in l)]; reste_=[os.path.basename(x) for x in glob.glob(DON+r'\secours-*.neuf*')]
        S_.append((ms,t,r)); verifier(f'F3 {i+1}/20 à {ms} ms : bureau et barre, notes entières, rien qui traîne',t is not None and not mauvais and not reste_ and dossiers(e)<=1,dict(prete=hote,bureau_apres=t,a_nous_apres=r,notes=brut_,neuf_au_milieu=neufs,neuf_ensuite=reste_,dossiers=dossiers(e)))
        if r is None: dire('remise à la main'); photo_session(f'F3-{i+1}'); d1('fermer_dossiers',30); dedans('commande',BAR,'--remplacer','oui'); dire(attendre_etat(a_nous,60))
    dire(S_); print(*blog()[-15:],sep='\n      '); cmd('schtasks','/change','/tn',TACHE,'/enable')
bilan(); fermer_session(); fin(); os._exit(0)
