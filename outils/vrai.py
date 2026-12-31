"""La vraie barre et le vrai Depart.exe, de vraies ouvertures de session : vrai.py <sortie> <prog> <lot> <délai>"""
from session import *
import faulthandler; PROG=os.path.abspath(sys.argv[2]); LOT=sys.argv[3]; ADMIN=LOT.endswith('-admin'); LOT=LOT.replace('-admin',''); faulthandler.dump_traceback_later(int(sys.argv[4]),exit=True,file=sys.stderr); LIMITE=time.time()+int(sys.argv[4])-50
APP=T+r'\Opti Monor\Application'; W32=r'Software\WOW6432Node\Microsoft\Windows\CurrentVersion'; LAN=APP+r'\Lanceur'; DON=APP+r'\Donnees\barre'; DEP=LAN+r'\Depart.exe'; BAR=LAN+r'\Barre.exe'; NOTES=r'Software\Opti Monor\Depart'
ATT={'U-Run','U-RunOnce','U-RunOnce-point','M-Run','M-Run32','U-Demarrage','M-Demarrage','U-Demarrage-lnk','M-Demarrage-lnk'}  # attendus d'un compte ordinaire ; M-RunOnce : comme Windows, comparé au témoin
UNE=('U-RunOnce','U-RunOnce-point'); POSE=[False]; DEBUT=[time.time()]
def poser_une_fois():
    # « Une seule fois » se consomme à chaque ouverture : remis avant la suivante, si une session est là pour l'écrire.
    POSE[0]=la_session() is not None and all(dedans('ecrire',R_+r'\RunOnce',n,f'cmd.exe /d /c cd>>{MQ}\\{f}.txt')=='écrit' for n,f in(('em',UNE[0]),('!em2',UNE[1])))
def reste(): return LIMITE-time.time()
def installer():
    os.makedirs(LAN,exist_ok=True); os.makedirs(DON,exist_ok=True)
    for x in ('Barre.exe','Depart.exe'): shutil.copy(os.path.join(PROG,x),LAN)
    open(DON+r'\barre.ini','w').write('Version=9\nRemplacer=1\nExplorateur=0\n'); dire('droits',cmd('icacls',T+r'\Opti Monor','/grant','*S-1-5-32-545:(OI)(CI)M','/T')[0])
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
time.sleep(25); LOT.startswith('temoin') or installer(); poser_marques(); [cmd('reg','delete','HKLM\\'+c,'/v',n,'/f') for c,n in ((R_+r'\RunOnce','em'),(W32+r'\RunOnce','em32'))]; base=dict(attendu=None)
if LOT.startswith('temoin'):
    # Aucun de nos programmes, à aucun moment, et rien dans Shell : ce que Windows fait tout seul. « b » : l'Explorateur a été fermé pendant la première session, par sa voie officielle, comme avant nos ouvertures.
    if LOT=='temoin-b': dire("l'Explorateur se ferme",dedans('quitter',attente=40)); time.sleep(30)
    else: time.sleep(60)
    for i in range(1,5):
        if reste()<200: dire('plus le temps'); break
        nom=f'{i}-Windows seul'; e,g,d=ouverture(nom,a_windows,t=100,calme=14); verifier(nom+" : l'Explorateur est là",e); une_fois(nom,marques(False)); z,v=arbre(d,45); verifier(nom+' : aucun de nos programmes, rien dans Shell',not any(x[1] in('barre.exe','depart.exe') for x in v) and valeur() is None)
    bilan(); fermer_session(); fin(); os._exit(0)
if not tenir_d_abord(): bilan(); fin(); os._exit(0)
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
    for i,(nom,casser,reparer) in enumerate([('lanceur absent',lambda: os.replace(DEP,DEP+'.vrai'),lambda: os.replace(DEP+'.vrai',DEP)),('lanceur refusé',lambda: refuser(DEP,True),lambda: refuser(DEP,False)),('lanceur abîmé',lambda: (os.replace(DEP,DEP+'.vrai'),open(DEP,'wb').write(b'MZ abime')),lambda: os.replace(DEP+'.vrai',DEP)),('dossier déplacé',lambda: os.replace(T+r'\Opti Monor',T+r'\Ailleurs'),lambda: os.replace(T+r'\Ailleurs',T+r'\Opti Monor'))]*2):
        if reste()<130: dire('plus le temps :',nom); break
        fermer_session(); casser(); windows(f'{i}-{nom}',True,calme=14); reparer()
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
CR=os.path.join(O,'croise.py')
def cr(*a,attente=120): return dedans('python',CR,*a,attente=attente)
def lignes_de_fin():
    r={}
    for x in glob.glob(T+r'\temoins\*.txt'): r[os.path.basename(x)[:-4]]=[json.loads(l) for l in open(x,encoding='utf-8')]
    return r
def croiser(nom,fin_):
    """Ouverte par Depart.exe, une application du Store, deux bureaux, puis une fin au milieu."""
    if reste()<230: dire('plus le temps :',nom); return
    e,g,d=ouverture(nom,a_nous,t=60,guet=0,calme=8)
    if not verifier(nom+" : ouverte par nous, sans l'Explorateur",e): arbre(d); journal(40); return
    r=cr('preparer'); [print('  ',k,x) for k,x in r.items()]; photo_session(nom.split()[0])
    if 'erreur' in r: verifier(nom+' : préparée',False); journal(40); return
    N='cachée'; V_='visible'; B_='cachée par la barre'
    verifier(nom+" : l'application du Store se montre, sans l'Explorateur",r['app en'] is not None and not r['avec app']['explorer'],(r['app en'],r['avec app']))
    verifier(nom+' : deux bureaux, chaque fenêtre au sien',r['bureau 2']==r['bureau 2 encore']==dict(a1=B_,a2=B_,b1=V_,g1=N,r1=B_) and r['bureau 1']==dict(a1=V_,a2=V_,b1=B_,g1=N,r1=V_))
    une_fois(nom,marques(False)); d=DEBUT[0]=time.time(); fin_(nom); journal(25)
def revenues(nom,t,s=90): r=cr('visibles',s,attente=s+20); verifier(nom+' : toutes les fenêtres cachées sont revenues',isinstance(r,list) and r[0] is not None,r); return r
def rien_relance(nom): time.sleep(20); m=marques(); verifier(nom+' : aucun programme du démarrage relancé',not m,m)
def en_place(e):
    """Un bureau, de nous, de Windows ou de son programme des applications du Store, et une barre qui répond."""
    return bool(e['interface'] and (e['notre'] and all(e['notre']) or e['barre'] and e['barre'][0].lower()=='explorer.exe' and e['barre'][1] and e['barre'][2]))
def f_windows(nom): # comme le menu Démarrer : Windows demande à chaque programme
    s=la_session(); dire(cr('fermer_windows')); t=attendre(lambda: la_session()!=s,60); dire('session fermée en',t); questions(nom); verifier(nom+' : la session se ferme',t is not None,t); t is None and fermer_session()
def questions(nom):
    time.sleep(2); q=lignes_de_fin(); z=min([x[0][0] for x in q.values() if x] or [0]); [print('  ',n,[(round(a-z,2),b,c) for a,b,c in x]) for n,x in q.items()]
    r=q.get('r1') or []; t=next((x[0]-r[0][0] for x in r if x[1].startswith('elle est')),None)
    verifier(nom+" : le programme qui demande d'enregistrer a sa fenêtre à l'écran, une seconde et demie avant la fin",any(x[1].endswith('après') and x[2].get('r1') for x in r),('en secondes',t and round(t,3)))
def f_logoff(nom): r=fermer_session(); questions(nom); verifier(nom+' : la session se ferme',r is not None,r)
def f_tout_tuer(nom): dire(dedans('tuer','Barre.exe','1')); r=attendre_etat(a_windows,90); verifier(nom+" : l'Explorateur revient",r is not None,r); x=revenues(nom,r); verifier(nom+' : le programme des applications du Store est parti',isinstance(x,list) and not x[1]['hote'],x); rien_relance(nom); verifier(nom+' : la prochaine ouverture reste la nôtre',valeur())
def f_quitter(nom): dire(dedans('commande',BAR,'--quitter',attente=70)); r=attendre_etat(a_windows,60); verifier(nom+" : l'Explorateur revient",r is not None,r); revenues(nom,r); rien_relance(nom)
def f_hote(nom):
    dire(dedans('tuer','ShellAppRuntime.exe','5')); time.sleep(35); e=montrer('après'); verifier(nom+' : un bureau et une barre sont là',en_place(e),(e['interface'],e['barre'],e['notre'])); dire(cr('gauche')); f_quitter(nom)
def f_barre(nom):
    p=[x for x in processus() if x['nom'].lower()=='barre.exe']; pp={x['pid'] for x in p}; dire('barres',[(x['pid'],x['pere']) for x in p]); dire(dedans('tuer_barre')); revenues(nom,None); r=attendre_etat(en_place,60); verifier(nom+' : un bureau et une barre sont là',r is not None,r); rien_relance(nom); time.sleep(20); montrer('après'); r=cr('visibles',5); verifier(nom+' : et le restent',isinstance(r,list) and r[0] is not None,r)
CROISE={'croise1':[('1-fermée par le menu',f_windows),('2-tout arrêté net',f_tout_tuer),('3-barre quittée',f_quitter)],'croise2':[('4-fermée de force',f_logoff),('5-application du Store arrêtée net',f_hote),('6-barre seule arrêtée net',f_barre)]}
for n in range(2):
    for nom,f in CROISE.get(LOT,[]): croiser(nom.replace('-',f'{"ab"[n]}-',1),f)
bilan(); fermer_session(); fin(); os._exit(0)
