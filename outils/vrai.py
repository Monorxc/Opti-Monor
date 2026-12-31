"""La vraie barre et le vrai Depart.exe, de vraies ouvertures de session : vrai.py <sortie> <prog> <lot> <délai>"""
from session import *
import faulthandler; PROG=os.path.abspath(sys.argv[2]); LOT=sys.argv[3]; faulthandler.dump_traceback_later(int(sys.argv[4]),exit=True,file=sys.stderr); LIMITE=time.time()+int(sys.argv[4])-50
APP=T+r'\Opti Monor\Application'; LAN=APP+r'\Lanceur'; DON=APP+r'\Donnees\barre'; DEP=LAN+r'\Depart.exe'; BAR=LAN+r'\Barre.exe'; NOTES=r'Software\Opti Monor\Depart'
ATT={'U-Run','U-RunOnce','U-RunOnce-point','M-Run','M-Run32','U-Demarrage','M-Demarrage','U-Demarrage-lnk','M-Demarrage-lnk'}  # attendus d'un compte ordinaire ; M-RunOnce : comme Windows, comparé au témoin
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
def une_fois(nom,m,att=ATT):
    v={k:len(x.split('C:\\'))-1 if 'C:\\' in x else x for k,x in m.items()}; manque=att-set(v); double={k:n for k,n in v.items() if n!=1}; trop={k for k in v if 'COUPE' in k}
    verifier(nom+' : chaque programme du démarrage une seule fois',not manque and not double and not trop,dict(manque=sorted(manque),double=double,éteints=sorted(trop),vus=sorted(v)))
def tenir_d_abord():
    """La barre remplace l'Explorateur comme aujourd'hui, puis la personne allume le réglage."""
    verifier('refus tant que la barre ne tient pas la place',(c:=depart('--activer'))==6,c)
    dedans('lancer',BAR); t=attendre_etat(a_nous,240); verifier("la barre remplace l'Explorateur, comme aujourd'hui",t is not None,t)
    if t is None: journal(40); montrer('raté'); photo_session('raté'); return False
    c=depart('--activer'); verifier('activer',c==0 and valeur() and '--ouvrir-la-session' in valeur(),(c,valeur(),depart('--etat'))); return True
def ouverture(nom,cond,t=60,guet=40,calme=0):
    if reste()<90: dire('plus le temps :',nom); return None,None,0
    titre(nom); fermer_session(); marques(); d=time.time(); h,g_=ouvrir_session(guet=guet)
    if not h: verifier(nom+' : session ouverte',False); return None,None,d
    r=attendre_etat(cond,t); time.sleep(calme); e=montrer(nom); return e if r is not None else None,(g_(guet+15) if g_ else None),d
def nous(nom,n=0,calme=20,photo_=True):
    e,g,d=ouverture(nom,a_nous,calme=calme); verifier(nom+" : la barre tient la place, sans l'Explorateur",e,g)
    z,v=arbre(d); verifier(nom+" : explorer.exe n'a jamais été ouvert",not any(x[1]=='explorer.exe' for x in v),[x[2] for x in v if x[1]=='explorer.exe'])
    if photo_: photo_session(nom.split()[0])
    une_fois(nom,marques()); verifier(nom+' : prêt pour la prochaine fois',valeur() and '--ouvrir-la-session' in valeur() and notes()['Rates'] is None,notes()); 
    if not e: journal(40)
    return z,g
def windows(nom,arme=None,t=100,calme=25,demarrages=True):
    e,g,d=ouverture(nom,a_windows,t=t,guet=0,calme=calme); verifier(nom+" : l'Explorateur est là, bureau et barre",e); arbre(d,25); photo_session(nom.split()[0])
    if demarrages: une_fois(nom,marques())
    v=valeur(); n=notes(); verifier(nom+' : valeur '+('remise' if arme else 'retirée'),bool(v)==bool(arme),(v and v[:60],n)); journal(6); return e
preparer(); h,_=ouvrir_session(150); verifier("une vraie session s'ouvre",h)
if not h: bilan(); fin(); os._exit(0)
time.sleep(25); installer(); poser_marques(); base=dict(attendu=None)
if not tenir_d_abord(): bilan(); fin(); os._exit(0)
if LOT=='ouvre':
    for i in range(1,5): nous(f'{i}-ouverture',i)
    titre("L'Explorateur rappelé dans cette session"); marques(); dire('rendre',depart('--etat'),dedans('commande',BAR,'--remplacer','non')); r=attendre_etat(a_windows,60); time.sleep(25); montrer('rappelé'); verifier("l'Explorateur rappelé tient la place",r is not None,r); m=marques(); verifier('rien relancé au retour',not m,m)
    verifier('ne plus remplacer rend aussi l\'ouverture à Windows',valeur() is None and notes()['Voulu'] is None,(valeur(),notes())); journal(20); windows('5-normale',False)
if LOT=='temps':
    import statistics
    R={'sans':[], 'avec':[]}
    L=valeur()[1:-1].replace('\\\\','\\')
    for i in range(6):
        for q in('sans','avec'):
            if reste()<110: break
            dedans('shell',L if q=='sans' else '-'); fermer_session(); marques(); d=time.time(); h,g_=ouvrir_session(guet=60); w=g_(80) if g_ else None
            if not w or not h: dire(q,'rien',w); continue
            ev=evenements(d); z=next((x[0] for x in ev if x[1]=='userinit.exe'),None); b=w.get('notre barre répond' if q=='sans' else 'barre de Windows répond')
            if z and b and w.get('interface'): R[q].append(max(b,w['interface'])-z); dire(q,round(R[q][-1],2),{k:round(x-z,2) for k,x in w.items()})
            else: dire(q,'incomplet',z,w)
            time.sleep(5)
    for q,v in R.items(): v and verifier(f'{q} explorer.exe : bureau et barre qui répondent',True,f'médiane {statistics.median(v):.2f} s sur {len(v)}, de {min(v):.2f} à {max(v):.2f}')
def refuser(f,oui): dire('refus',oui,cmd('icacls',f,'/deny',QUI+':(X)') if oui else cmd('icacls',f,'/remove:d',QUI))
def bouchon(corps): os.replace(BAR,BAR+'.vrai'); dire('bouchon',programme(BAR,corps))
def remettre(): [os.path.exists(BAR+'.vrai') and os.replace(BAR+'.vrai',BAR)]
def deux(nom,casser,reparer):
    """Deux ouvertures ratées de suite : la première laisse sa chance, la seconde rend tout, et la troisième est celle de Windows même réparée."""
    if reste()<260: dire('plus le temps :',nom); return
    fermer_session(); casser(); windows(nom+' (1re fois)',True); windows(nom+' (2e fois)',False); n=notes(); verifier(nom+' : éteint pour de bon, avec la raison',n['Voulu'] is None and n['Raison'],n); reparer(); dedans('ecrire',NOTES,'Voulu','1','4'); rallumer()
def rallumer():
    dedans('lancer',BAR); t=attendre_etat(a_nous,200); c=depart('--activer'); verifier('rallumé',t is not None and c==0,(t,c))
if LOT=='barre1':
    deux('1-barre absente',lambda: os.replace(BAR,BAR+'.vrai'),remettre)
    deux('2-barre qui plante',lambda: bouchon('return 3;'),remettre)
if LOT=='barre2':
    deux('3-barre qui ne répond jamais',lambda: bouchon('Thread.Sleep(600000);return 0;'),remettre)
    deux('4-barre refusée',lambda: refuser(BAR,True),lambda: refuser(BAR,False))
if LOT=='lanceur':
    for i,(nom,casser,reparer) in enumerate([('lanceur absent',lambda: os.replace(DEP,DEP+'.vrai'),lambda: os.replace(DEP+'.vrai',DEP)),('lanceur refusé',lambda: refuser(DEP,True),lambda: refuser(DEP,False)),('lanceur abîmé',lambda: (os.replace(DEP,DEP+'.vrai'),open(DEP,'wb').write(b'MZ abime')),lambda: os.replace(DEP+'.vrai',DEP)),('dossier déplacé',lambda: os.replace(T+r'\Opti Monor',T+r'\Ailleurs'),lambda: os.replace(T+r'\Ailleurs',T+r'\Opti Monor'))]*2):
        if reste()<150: dire('plus le temps :',nom); break
        L=valeur()[1:-1].replace('\\\\','\\'); fermer_session(); casser(); windows(f'{i}-{nom}',False); reparer(); dedans('shell',L)
bilan(); fermer_session(); fin(); os._exit(0)
