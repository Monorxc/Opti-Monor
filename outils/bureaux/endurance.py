"""Les bureaux de la barre avec le vrai remplacement : endurance.py sortie Barre.exe changements|arrets [nombre]. Machines de GitHub seulement."""
from commun import *
import random
ICI=os.path.dirname(os.path.abspath(__file__)); BARRE=os.path.abspath(sys.argv[2]); LOT=sys.argv[3]; N=int(sys.argv[4]); D=os.path.abspath('donnees-barre'); os.makedirs(D,exist_ok=True)
FIN=time.time()+float(os.environ.get('BUDGET','720')); RIEN=dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); V=C.c_void_p
for n,a in [('ShowWindowAsync',[H,C.c_int]),('IsIconic',[H]),('IsZoomed',[H]),('SetForegroundWindow',[H]),('GetWindow',[H,W.UINT])]: getattr(u,n).argtypes=a
u.GetPropW.restype=V; u.GetPropW.argtypes=[H,W.LPCWSTR]; u.GetWindow.restype=H; u.GetWindowLongPtrW.argtypes=[H,C.c_int]; u.GetWindowLongPtrW.restype=C.c_ssize_t
BILAN=[]; RATES=[]; JOURNAUX=[]
def note(q,r=''): BILAN.append(f'{q} : {r}'); dire(q,':',r)
def rate(q,r=''): RATES.append(f'{q} : {r}'); dire('ECHEC',q,':',r)
class KI(C.Structure): _fields_=[('t',W.DWORD),('z',W.DWORD),('vk',W.WORD),('sc',W.WORD),('fl',W.DWORD),('tm',W.DWORD),('ex',V),('pad',C.c_byte*8)]
def touches(*v):
    # Windows refuse mes touches simulées si un programme au-dessus de moi est devant ; un vrai clavier n'a pas cette limite.
    if texte(u.GetForegroundWindow())=='Témoin s1':
        u.SetForegroundWindow(next((f for f in temoins().values() if vu(f) and not u.IsIconic(f) and texte(f)!='Témoin s1'),None) or u.GetShellWindow()); time.sleep(.15)
        if texte(u.GetForegroundWindow())=='Témoin s1': BILAN.append('banc : le programme protégé est resté devant')
    l=[(x,0) for x in v]+[(x,2) for x in reversed(v)]; t=(KI*len(l))(*[KI(1,0,x,0,f|(1 if x in (0x5b,0x25,0x27) else 0),0,None) for x,f in l]); n=u.SendInput(len(l),t,C.sizeof(KI))
    if n!=len(l): raise SystemError(f'le banc est faux : {n} touches acceptées sur {len(l)}')
CTRL,WIN,MAJ=0x11,0x5b,0x10
GAUCHE,DROITE=(CTRL,WIN,0x25),(CTRL,WIN,0x27)
def commande(*a,s=60):
    try: return S.run([BARRE,*a,'--donnees',D],timeout=s,**RIEN).returncode
    except S.TimeoutExpired: dire(a,'trop long')
def bureau_a_nous(): f=u.GetShellWindow(); return bool(f and u.GetPropW(f,'OptiMonor.Bureau'))
def expl():
    f=None
    while f:=u.FindWindowExW(None,f,'Shell_TrayWnd',None):
        if not u.GetPropW(f,'OptiMonor.Plateau'): return f
def journal(n=30,grave=False):
    try:
        l=open(os.path.join(D,'barre.log'),encoding='utf-8').read().splitlines()[-n:]; print('   journal :',*l,sep='\n       ',flush=True)
        if grave:
            ex=[(x['pid'],x['pere']) for x in des('explorer.exe')]; ba=[x['pid'] for x in des('Barre.exe')]; fe=[(classe(f),texte(f)[:24],nom_de(pid_de(f))) for f in fenetres() if classe(f)!='Temoin'][:12]
            se=[open(os.path.join(D,x),encoding='utf-8').read().replace('\n',' ; ') for x in os.listdir(D) if x.startswith('secours')]
            JOURNAUX.insert(0,'GRAVE '+f'explorateurs {ex}, barres {ba}, bureau à nous {bureau_a_nous()}, fenêtres {fe}, secours {se} / '+' / '.join(x[6:] for x in l[-14:])[:1800])
        elif len(JOURNAUX)<3: JOURNAUX.append('JOURNAL '+' / '.join(x[6:] for x in l[-14:])[:1500])
    except OSError: pass
def dossiers_ouverts():
    """Un Explorateur relancé alors qu'un autre tient déjà la place n'ouvre qu'un dossier : il retient la barre. Compté, puis fermé, comme par la personne."""
    v=[f for f in fenetres() if classe(f)=='CabinetWClass']; [u.PostMessageW(f,0x10,0,0) for f in v]; v and time.sleep(1); return len(v)
DOSSIERS=[]
def prendre(garder=False,*args):
    """La barre à la place de l'Explorateur, sans souvenir des arrêts d'avant ; `garder` : comme après une coupure, tout ce qu'elle avait noté est là."""
    if garder:
        d=time.time(); p=S.Popen([BARRE,'--langue','fr','--donnees',D,*args],creationflags=0x8,**RIEN); revenues=attendre(lambda: not ecarts({},0),20,.05); r=attendre(lambda: bureau_a_nous() and not expl(),160,.2)
        if r is None: note('LA BARRE N\'A PAS REPRIS : code de sortie, fenêtres revenues en, Explorateur, barres, dossiers',(args,p.poll(),revenues,len(des('explorer.exe')),len(des('Barre.exe')),dossiers_ouverts())); journal()
        time.sleep(2.5); return r
    commande('--quitter',s=30); DOSSIERS.append(dossiers_ouverts())
    for x in os.listdir(D):
        if x.startswith('secours') or x=='barre.ini':
            try: os.remove(os.path.join(D,x))
            except OSError: pass
    open(os.path.join(D,'barre.ini'),'w',encoding='utf-8').write('Remplacer=1\n'); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN)
    r=attendre(lambda: bureau_a_nous() and not expl(),180,.2); time.sleep(2.5); return r
# ---- témoins
def temoins(): return {texte(f).split(' ')[1]:f for f in fenetres(False) if classe(f)=='Temoin' and texte(f).startswith('Témoin')}
def dialogues(): return {texte(f).split(' ')[1]:f for f in fenetres(False) if classe(f)=='Temoin' and texte(f).startswith('Dialogue')}
PROCS={}
def ouvrir(nom,sorte,systeme=False):
    c=[sys.executable,os.path.join(ICI,'temoin.py'),nom,sorte]
    if systeme: en_systeme(c)
    else: PROCS[nom]=S.Popen(c)
    if attendre(lambda: nom in temoins(),20) is None: rate('témoin absent',nom)
    time.sleep(.5); return temoins().get(nom)
def en_systeme(c):
    """Un témoin au-dessus de la barre, comme un programme administrateur chez une personne : la barre n'a pas le droit d'y toucher."""
    ad=C.WinDLL('advapi32',use_last_error=True); k.GetCurrentProcess.restype=V
    class LU(C.Structure): _fields_=[('n',W.DWORD),('b',W.DWORD),('h',C.c_long),('a',W.DWORD)]
    class SI(C.Structure): _fields_=[('cb',W.DWORD),('r',W.LPWSTR),('bureau',W.LPWSTR),('t',W.LPWSTR)]+[(x,W.DWORD) for x in 'abcdefgh']+[('w',W.WORD),('z',W.WORD),('y',V),('i',V),('o',V),('e',V)]
    class PI(C.Structure): _fields_=[('p',V),('f',V),('pid',W.DWORD),('tid',W.DWORD)]
    ad.OpenProcessToken.argtypes=[V,W.DWORD,V]; ad.AdjustTokenPrivileges.argtypes=[V,W.BOOL,V,W.DWORD,V,V]; ad.DuplicateTokenEx.argtypes=[V,W.DWORD,V,C.c_int,C.c_int,V]; ad.CreateProcessWithTokenW.argtypes=[V,W.DWORD,W.LPCWSTR,W.LPWSTR,W.DWORD,V,W.LPCWSTR,V,V]
    j=V(); ad.OpenProcessToken(k.GetCurrentProcess(),0x28,C.byref(j)); l=LU(1,0,0,2); ad.LookupPrivilegeValueW(None,'SeDebugPrivilege',C.byref(l,4)); ad.AdjustTokenPrivileges(j,False,C.byref(l),0,None,None)
    ici=next(x['ses'] for x in processus() if x['pid']==os.getpid()); w=next(x['pid'] for x in des('winlogon.exe') if x['ses']==ici)
    p=k.OpenProcess(0x400,False,w); t,d=V(),V(); ad.OpenProcessToken(p,0xE,C.byref(t)); ad.DuplicateTokenEx(t,0x2000000,None,2,1,C.byref(d))
    si=SI(); si.cb=C.sizeof(si); si.bureau='winsta0\\default'; pi=PI(); env=C.create_unicode_buffer(''.join(f'{a}={b}\0' for a,b in os.environ.items())+'\0')
    ok=ad.CreateProcessWithTokenW(d,0,None,C.create_unicode_buffer(S.list2cmdline(c)),0x08000400,env,os.getcwd(),C.byref(si),C.byref(pi)); note('témoin au-dessus de la barre',(bool(ok),C.get_last_error() if not ok else 0))
SORTES=[('a1','normale'),('a2','normale'),('a3','normale'),('a4','normale'),('b1','agrandie'),('c1','reduite'),('d1','mere'),('e1','dessus'),('f1','outil'),('g1','cachee'),('a5','normale'),('b2','agrandie')]
def placer(): return {n:0 for n,s in SORTES if s in ('normale','agrandie','mere','dessus')} # les autres : partout, ou jamais
def permettre(f):
    """Le droit de passer devant, comme après un clic de la personne dans une notification."""
    t=(KI*1)(KI(0,0,0,0,0,0,None)); C.cast(t,C.POINTER(W.DWORD))[5]=1; u.SendInput(1,t,C.sizeof(KI)); u.AllowSetForegroundWindow(pid_de(f))
def vu(f): return bool(u.IsWindowVisible(f))
AVANT={}
def souvenir():
    for n,f in temoins().items(): AVANT[n]=(f,bool(u.IsZoomed(f)),bool(u.IsIconic(f)),bool(u.GetWindowLongPtrW(f,-20)&8),rect(f))
def ecarts(ou,ici):
    """Ce qui n'est pas à sa place : (nom, visible)."""
    t=temoins(); d=dialogues(); v=[]
    for n,s in SORTES:
        f=t.get(n)
        if not f: v.append((n,'disparue')); continue
        attendu=False if s=='cachee' else ou.get(n,ici)==ici
        if vu(f)!=attendu: v.append((n,'montrée à tort' if vu(f) else 'pas revenue'))
        if s=='mere' and n in d and vu(d[n])!=attendu: v.append((n+' boîte',vu(d[n])))
    if 's1' in t and not vu(t['s1']): v.append(('s1','administrateur caché'))
    return v
def juste(ou,ici,s=4): attendre(lambda: not ecarts(ou,ici),s,.02); return ecarts(ou,ici)
def etats_gardes(quoi):
    t=temoins(); v=[(n,a[1:],) for n,a in AVANT.items() if n in t and (bool(u.IsZoomed(t[n])),bool(u.IsIconic(t[n])),bool(u.GetWindowLongPtrW(t[n],-20)&8),a[4] if a[1] else rect(t[n]))!=a[1:]] # la place d'une agrandie dépend de la barre du moment
    (rate if v else note)(f'{quoi} : agrandies, réduites, au-dessus et places gardées',v or 'oui')
def tout_visible(s=40):
    r=attendre(lambda: not ecarts({},0),s,.05); return r,ecarts({},0)
u.SetPropW.argtypes=[H,W.LPCWSTR,V]; note('délai de mise en avant retiré',bool(u.SystemParametersInfoW(0x2001,0,None,0)))
r=random.Random(20261231)
if LOT not in('prises','magasin','vu-magasin'): note('la barre prend la place, secondes',prendre())
if LOT not in('prises','magasin','vu-magasin') and not bureau_a_nous(): rate('la barre n\'a pas pris la place'); journal()
[ouvrir(*x) for x in SORTES]; souvenir(); OU=placer(); ici=0; nb=1

def aller(n):
    """Au clavier, un pas à la fois."""
    global ici
    while ici!=n:
        touches(*(DROITE if n>ici else GAUCHE)); ici+=1 if n>ici else -1
        if e:=juste(OU,ici): return e
def changements():
    global ici,nb
    ouvrir('s1','normale',True); faits=0; rates=0; temps=[]; m={k_:0 for k_ in ('aller','emporter','créer','fermer','rappel','remontrée','figée','clavier')}; t=temoins()
    touches(CTRL,WIN,0x44); nb=2; ici=1
    if e:=juste(OU,ici): rate('premier bureau de plus',e); journal()
    while faits<N and time.time()<FIN:
        x=r.random(); quoi='aller'; dernier=(ici,nb,dict(OU))
        if x<.06 and nb<5: touches(CTRL,WIN,0x44); ici=nb; nb+=1; quoi='créer'
        elif x<.10 and nb>3:
            quoi='fermer'; touches(CTRL,WIN,0x73); g=max(ici-1,0) if ici else 0
            for n,b in OU.items(): OU[n]=(b-1 if b>ici or (b==ici and ici>0) else b)
            nb-=1; ici=g
        elif x<.22 and nb>1 and (d:=next((n for n in OU if t.get(n)==u.GetForegroundWindow()),None)):
            s=1 if ici==0 or (ici<nb-1 and r.random()<.5) else -1; touches(CTRL,WIN,MAJ,0x27 if s>0 else 0x25); ici+=s; OU[d]=ici; quoi='emporter'
        elif x<.32 and (l:=[n for n in OU if OU[n]!=ici]):
            n=r.choice(l); time.sleep(1.7); quoi='rappel' if x<.27 else 'clavier'; u.SetPropW(t[n],'Temoin.Devant',0); permettre(t[n]); u.PostMessageW(t[n],0x8001 if x<.27 else 0x8002,0,0)
        elif x<.35 and (l:=[n for n in OU if OU[n]!=ici]):
            n=r.choice(l); time.sleep(1.7); quoi='remontrée'; u.PostMessageW(t[n],0x8003,0,0); OU[n]=ici; time.sleep(.8) # adoptée ici, sans passer devant
        elif x<.37 and OU['a3']==ici:
            # Figée au moment du changement : visible partout tant qu'elle dort, à sa place ensuite.
            quoi='figée'; u.PostMessageW(t['a3'],0x8005,6,0); time.sleep(5.3); s=1 if ici<nb-1 else -1; touches(*(DROITE if s>0 else GAUCHE)); ici+=s; time.sleep(2.5); touches(*(GAUCHE if s>0 else DROITE)); ici-=s
        else:
            s=1 if ici==0 or (ici<nb-1 and r.random()<.5) else -1; touches(*(DROITE if s>0 else GAUCHE)); ici+=s
        if quoi in('rappel','clavier'):
            film=[]; d=time.time()
            while time.time()-d<1.5:
                x_=(texte(u.GetForegroundWindow()),vu(t[n]),sum(vu(f) for f in t.values()))
                if not film or film[-1][1]!=x_: film.append((round((time.time()-d)*1000),x_))
                time.sleep(.004)
            # Windows refuse parfois à un programme de passer devant : montré sans être devant, il est adopté ici ; caché, rien ne bouge.
            if u.GetPropW(t[n],'Temoin.Devant')==1: ici=OU[n]
            else:
                m['refusés par Windows']=m.get('refusés par Windows',0)+1
                if quoi=='rappel': OU[n]=ici
        d=time.time(); e=juste(OU,ici); temps.append(time.time()-d); faits+=1; m[quoi]+=1
        if e:
            rates+=1; rate(f'geste {faits} {quoi}',(e[:6],'avant',dernier[:2],'après',(ici,nb),'devant',texte(u.GetForegroundWindow()),*((n,film[:9]) if quoi in('rappel','clavier') else ())))
            if rates==1: journal()
            # Repartir d'un état connu.
            prendre(); OU.update(placer()); ici=0; nb=1; touches(CTRL,WIN,0x44); nb=2; ici=1; juste(OU,ici)
            if rates>8: break
    temps.sort(); note('gestes réussis',f'{faits-rates} / {faits} {m}'); note('délai médian et 95 %, ms',(round(temps[len(temps)//2]*1000),round(temps[len(temps)*95//100]*1000)))
    # Rapide : vingt pas sans attendre.
    juste(OU,ici); cible=ici
    for _ in range(20): s=1 if cible==0 or (cible<nb-1 and r.random()<.5) else -1; touches(*(DROITE if s>0 else GAUCHE)); cible+=s; time.sleep(.03)
    ici=cible; e=juste(OU,ici,8); (rate if e else note)('vingt changements en une seconde',e or 'juste')
    # Un plein écran devant : rien ne bouge.
    time.sleep(1); ouvrir('p1','plein'); u.PostMessageW(temoins()['p1'],0x8001,0,0); time.sleep(1.5); touches(*(GAUCHE if ici else DROITE)); time.sleep(1.5); e=ecarts(OU,ici); (rate if e or u.GetForegroundWindow()!=temoins()['p1'] else note)('plein écran devant : raccourci sans effet',e or 'oui'); PROCS['p1'].kill(); time.sleep(1)
    # Un programme caché meurt ; un neuf arrive.
    aller(0); n=next((n for n in OU if OU[n]!=0),None)
    note('mémoire de la barre, Ko',[x['privee'] for x in des('Barre.exe')]); journal(12)
    # Mise à jour ou fermeture depuis un bureau vide : tout revient.
    touches(CTRL,WIN,0x44); time.sleep(2); a=time.time(); c=commande('--quitter',s=40); q,e=tout_visible(); (rate if e else note)('fermée comme pour une mise à jour : tout revient',e or f'{time.time()-a:.1f} s, code {c}'); attendre(expl,40); time.sleep(3)
    e=ecarts({},0); (rate if e else note)('et avec l\'Explorateur revenu',e or 'juste'); etats_gardes('À la fin')
    prendre(); touches(CTRL,WIN,0x44); time.sleep(2); v=len(ecarts({},0)); a=time.time(); commande('--rendre'); q,e=tout_visible(); (rate if e or not v else note)('place rendue : tout revient',e or f'{v} cachées, {time.time()-a:.1f} s')
    attendre(expl,40); prendre(); touches(CTRL,WIN,0x44); time.sleep(2); v=len(ecarts({},0))
    [u.PostMessageW(f,0x11,0,0) for f in fenetres(False) if classe(f)=='OptiMonor.Barre']; q,e=tout_visible(10); (rate if e or not v else note)('fin de session demandée : tout revient',e or f'{v} cachées, {q} s')
dw=C.WinDLL('dwmapi'); dw.DwmGetWindowAttribute.argtypes=[H,W.DWORD,V,W.DWORD]
def masque(f): m=W.DWORD(); dw.DwmGetWindowAttribute(f,14,C.byref(m),4); return m.value
def masquees(): return sorted(n for n,f in temoins().items() if masque(f))
def prises():
    """Des fenêtres sur un autre bureau de Windows au moment où la barre prend la place : aucune ne doit rester masquée."""
    LA=['b1','c1','d1','e1','a3']; bons=0; faits=0; durees=[]
    def installer():
        """Trois bureaux au plus dans Windows ; ces témoins sur le dernier, la personne sur le premier."""
        if natifs()<2: note('second bureau de Windows obtenu par',second_bureau(lambda: touches(CTRL,WIN,0x44)))
        if natifs()<2: raise SystemError('Windows n\'a pas créé de second bureau : ce lot ne prouve rien ici')
        for _ in range(3): touches(*GAUCHE); time.sleep(.8)
        for n in LA:
            if n in PROCS: PROCS[n].kill()
        attendre(lambda: not set(LA)&set(temoins()),8); [ouvrir(n,dict(SORTES)[n]) for n in LA]; t=temoins(); souvenir()
        for n in LA: u.PostMessageW(t[n],0x800b,1,0)
        attendre(lambda: masquees()==sorted(LA),8); m=masquees()
        if m!=sorted(LA): note('déménagements (1 : fait)',{n:hex(u.GetPropW(t[n],'Temoin.Demenage') or 0) for n in LA})
        if m!=sorted(LA): raise SystemError(f'mise en place : masquées {m}')
    for i in range(N):
        if time.time()>FIN: break
        commande('--quitter',s=40); attendre(expl,40); time.sleep(3); DOSSIERS.append(dossiers_ouverts()); installer(); tue=i%3!=0; faits+=1
        open(os.path.join(D,'barre.ini'),'w',encoding='utf-8').write('Remplacer=1\n'); [os.remove(os.path.join(D,x)) for x in os.listdir(D) if x.startswith('secours')]
        a=time.time(); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN)
        if tue:
            # Au plus délicat : dès que la première fenêtre bouge, puis un peu plus tard à chaque fois.
            attendre(lambda: any(not vu(f) or not masque(f) for n,f in temoins().items() if n in LA),60,.001); time.sleep(r.choice([0,.02,.06,.1,.3,.8,1.5])); tuer([x['pid'] for x in des('Barre.exe')] if i%3==2 else [pid_de(f) for f in fenetres(False) if classe(f)=='OptiMonor.Barre'][:1]); time.sleep(1)
            if i%3==2: commande('--rendre') # tout est mort : la réouverture rattrape
            ok=attendre(lambda: expl() or bureau_a_nous(),60); time.sleep(4); commande('--rendre'); attendre(expl,40); time.sleep(2)
            # Avec l'Explorateur : visible, ou encore sur son bureau de Windows, où la personne la retrouve.
            e=[x for x in ecarts({},0)]; d='arrêt pendant la prise'
        else:
            q=attendre(lambda: bureau_a_nous() and not expl(),120,.1); time.sleep(3); d='prise'; durees.append(round(time.time()-a-3,1)); OU={**placer(),**{n:1 for n in LA if n!='c1'}}
            e=juste(OU,0); m=masquees(); e+=[('masquées par Windows',m)] if m else []
            touches(*DROITE); e+=juste(OU,1); time.sleep(.3); m=masquees(); e+=[('masquées sur le second',m)] if m else []
            touches(*GAUCHE); e+=juste(OU,0); commande('--rendre'); attendre(expl,40); q,x=tout_visible(); e+=x; m=masquees(); e+=[('masquées après',m)] if m else []
        if e: rate(f'{d} {i+1}',e[:8]); journal(25)
        else: bons+=1
        etats_gardes(f'{d} {i+1}')
    note('prises de place avec deux bureaux de Windows',f'{bons} / {faits}'); note('secondes pour prendre la place',durees); note('dossiers ouverts pour rien avant chaque prise',DOSSIERS)
    # Un programme au-dessus de la barre sur l'autre bureau : l'Explorateur doit rester, rien ne doit bouger.
    commande('--quitter',s=40); attendre(expl,40); time.sleep(3); installer(); touches(*DROITE); time.sleep(1.5); ouvrir('s1','normale',True); touches(*GAUCHE); time.sleep(1.5); m=masquees(); note('le protégé est bien sur l\'autre bureau','s1' in m); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN); time.sleep(45)
    x=(bool(expl()),bureau_a_nous(),masquees()==m); (note if x==(True,False,True) else rate)('programme protégé sur l\'autre bureau : l\'Explorateur reste, rien n\'a bougé',x); journal(8)
def sans_compte():
    """L'écran « compte Microsoft » de ces machines neuves avale les raccourcis : il est fermé."""
    [S.run(['taskkill','/f','/im',x],**RIEN) for x in ('WWAHost.exe','UserOOBEBroker.exe')]; time.sleep(1)
def notre_place(): return not expl() and any(u.GetPropW(f,'OptiMonor.Bureau') for f in fenetres(False) if classe(f)=='Progman')
def magasin():
    """Une application du Store ouverte et des fenêtres sur un autre bureau de Windows, au moment où la barre prend la place : l'hôte s'ouvre juste après la reprise des bureaux."""
    LA=['b1','d1','e1','a3']; hote=lambda: des('ShellAppRuntime.exe'); store=lambda: [f for f in fenetres() if classe(f)=='ApplicationFrameWindow' and not masque(f)]
    def installer():
        commande('--quitter',s=40); attendre(expl,60); time.sleep(3); dossiers_ouverts()
        if natifs()<2: note('second bureau de Windows obtenu par',second_bureau(lambda: touches(CTRL,WIN,0x44)))
        for _ in range(3): touches(*GAUCHE); time.sleep(.8)
        t=temoins(); [u.PostMessageW(t[n],0x800b,1,0) for n in LA]; attendre(lambda: masquees()==sorted(LA),8); m=masquees()
        if m!=sorted(LA): raise SystemError(f'mise en place : masquées {m}')
        if not store(): S.run(['cmd','/c','start','','ms-settings:about'],**RIEN)
        if attendre(store,40) is None: raise SystemError('Paramètres ne s\'ouvre pas, même avec l\'Explorateur')
        time.sleep(3); [os.remove(os.path.join(D,x)) for x in os.listdir(D) if x.startswith('secours')]; open(os.path.join(D,'barre.ini'),'w',encoding='utf-8').write('Remplacer=1\n')
        S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN); time.sleep(12); x=(bool(expl()),len(store())); (note if x[0] and x[1] else rate)('Paramètres déjà ouvert : l\'Explorateur attend, la fenêtre reste',x)
        [u.PostMessageW(f,0x10,0,0) for f in store()]; r=attendre(notre_place,150,.1); time.sleep(3); q=None
        for _ in range(2):
            touches(WIN,0x49); q=attendre(lambda: hote() and store(),40,.1)
            if q is not None: break
        note('Paramètres fermé : place prise ; Windows+I : hôte et fenêtre, secondes',(r,q)); sans_compte(); time.sleep(3); note('devant',(texte(u.GetForegroundWindow()),[texte(f)[:20] for f in store()]))
        if r is None or q is None: rate('place ou hôte absents',(r,q)); journal(grave=True)
        return {**placer(),**{n:1 for n in LA}}
    for tour in range(3):
        if time.time()>FIN: break
        OU=installer(); ici=0; e=juste(OU,0); m=masquees(); (rate if e or m else note)(f'magasin {tour+1} : bureaux repris, hôte ouvert',e or m or 'juste'); bons=0; faux=[]
        for i in range(20):
            touches(*(DROITE if ici==0 else GAUCHE)); ici=1-ici; e=juste(OU,ici); s=store()
            if e or not s: faux.append((i,e[:3],len(s),texte(u.GetForegroundWindow())[:20])); sans_compte()
            else: bons+=1
        (rate if faux else note)(f'magasin {tour+1} : changements avec Paramètres à l\'écran',f'{bons} / 20 {faux[:3]}')
        if ici==0: touches(*DROITE); juste(OU,1)
        if tour==2:
            # Fermée : trente secondes plus tard, notre bureau reprend la place, et les bureaux de la barre n'ont pas bougé.
            [u.PostMessageW(f,0x10,0,0) for f in store()]; r=attendre(lambda: bureau_a_nous() and not hote(),90); time.sleep(3); e=juste(OU,1); (rate if r is None or e else note)('hôte parti, notre bureau reprend la place',(r,e or 'juste')); touches(*GAUCHE); e=juste(OU,0); (rate if e else note)('puis un changement',e or 'juste')
        else:
            tous=[x['pid'] for x in des('Barre.exe')]; a=time.time(); tuer([pid_de(f) for f in fenetres(False) if classe(f)=='OptiMonor.Barre'][:1] if tour==0 else tous); q,e=tout_visible(60); r=attendre(lambda: expl() or notre_place(),90); (rate if e or r is None else note)(f'magasin {tour+1} : arrêt forcé ({"barre" if tour==0 else "barre et secours"}), hôte ouvert',e or f'tout revient en {q} s, barre et bureau {r} s plus tard'); r is None and journal(grave=True); time.sleep(6)
def vu_magasin():
    """Ce que devient une fenêtre du Store pendant les changements : qui la masque, et quand. Avec un seul bureau de Windows, puis deux."""
    def courant():
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER,VD) as c: return winreg.QueryValueEx(c,'CurrentVirtualDesktop')[0][:2].hex()
        except OSError: return '-'
    def store(): return [(texte(f)[:12],int(vu(f)),masque(f),int(u.IsIconic(f))) for f in fenetres(False) if classe(f)=='ApplicationFrameWindow' and texte(f)]
    def etat(): t=temoins(); return dict(store=store(),nu=[(texte(f)[:12],masque(f)) for f in fenetres() if classe(f)=='Windows.UI.Core.CoreWindow'][:4],hote=len(des('ShellAppRuntime.exe')),bureaux=natifs(),courant=courant(),caches=[n for n in ('a1','a2','a3','b1','e1') if not vu(t[n])],masques=masquees(),devant=(classe(u.GetForegroundWindow())[:24],texte(u.GetForegroundWindow())[:16]))
    def film(quoi,s):
        d=time.time(); av=None; v=[]
        while time.time()-d<s:
            x=etat()
            if x!=av: v.append((round(time.time()-d,2),{k_:y for k_,y in x.items() if av is None or av[k_]!=y})); av=x
            time.sleep(.05)
        note(quoi,v[:9])
    for deux in (False,True):
        commande('--quitter',s=40); attendre(expl,60); time.sleep(3); dossiers_ouverts(); n='deux' if deux else 'un seul'
        if deux:
            second_bureau(lambda: touches(CTRL,WIN,0x44)); [(touches(*GAUCHE),time.sleep(.8)) for _ in range(3)]; t=temoins(); [u.PostMessageW(t[x],0x800b,1,0) for x in ('b1','e1','a3')]; time.sleep(3)
        elif natifs()<2: S.run(['taskkill','/f','/im','WWAHost.exe'],**RIEN); time.sleep(2)
        S.run(['cmd','/c','start','','ms-settings:about'],**RIEN); attendre(store,40); time.sleep(4); note(f'{n} : avant',etat())
        [os.remove(os.path.join(D,x)) for x in os.listdir(D) if x.startswith('secours')]; open(os.path.join(D,'barre.ini'),'w',encoding='utf-8').write('Remplacer=1\n'); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN); attendre(notre_place,150,.02); film(f'{n} : dès la place prise',9)
        if not deux: touches(CTRL,WIN,0x44); film(f'{n} : Ctrl+Windows+D',3)
        for q,x in [('gauche',GAUCHE),('droite',DROITE),('gauche',GAUCHE)]: touches(*x); film(f'{n} : {q}',2.5)
        S.run(['cmd','/c','start','','ms-settings:display'],**RIEN); film(f'{n} : Paramètres redemandé',6); touches(*DROITE); film(f'{n} : droite encore',2.5); journal(14)
    commande('--quitter',s=40); attendre(expl,60); time.sleep(5); note('avec l\'Explorateur revenu',etat())
def tuer(pids):
    for p in pids: h=k.OpenProcess(1,False,p); h and k.TerminateProcess(h,9)
def arrets():
    global OU,ici,nb
    faits=0; bons=0; temps={}; perdues=0; tort=0; cachees_=[]; retours=[]; reouv=[]
    for i in range(N):
        if time.time()>FIN: break
        sorte='tout' if i%5==4 or LOT=='coupures' else 'barre et secours' if i%5==2 else 'barre'
        if i and prendre() is None: rate(f'arrêt {i+1} : la barre n\'a pas repris la place'); journal(grave=True); continue
        OU=placer(); touches(CTRL,WIN,0x44); time.sleep(.6); touches(CTRL,WIN,0x44); time.sleep(.6); ici=2; nb=3
        for n in ('a2','b1','d1'): # trois rappels et trois emports les répartissent
            time.sleep(1.7); f=temoins()[n]; b=OU[n]; permettre(f); u.PostMessageW(f,0x8001,0,0); attendre(lambda: vu(f),4); time.sleep(.3); permettre(f); u.SetForegroundWindow(f); attendre(lambda: u.GetForegroundWindow()==f,2); touches(CTRL,WIN,MAJ,0x27); time.sleep(.3); OU[n]=b+1; ici=b+1
        if e:=juste(OU,ici): rate(f'arrêt {i+1} : mise en place',e); journal(12)
        touches(*(GAUCHE if r.random()<.5 else DROITE)); time.sleep(r.choice([0,.002,.005,.01,.02,.03,.05,.08,.4])); caches=[n for n,f in temoins().items() if not vu(f)]; cachees_.append(len(caches)-1)
        chef=[pid_de(f) for f in fenetres(False) if classe(f)=='OptiMonor.Barre']; tous=[x['pid'] for x in des('Barre.exe')]
        a=time.time(); tuer(chef[:1] if sorte=='barre' else tous)
        if sorte=='tout': [S.run(['taskkill','/f','/pid',str(x['pid'])],**RIEN) for x in des('cmd.exe') if x['pere'] in tous] # le gardien aussi : comme une coupure, seule la réouverture peut rattraper
        if sorte=='tout':
            # La réouverture rattrape : à la main, ou par `Depart.exe` quand Windows s'ouvre sans l'Explorateur.
            sans=i%2==1 if LOT=='coupures' else i%10==9; sans or time.sleep(1); encore=len(ecarts({},0)); vide=not expl(); prendre(True,*(['--sans-explorateur'] if sans else [])); reouv.append((('par --sans-explorateur, place '+('vide' if vide else 'déjà reprise')) if sans else 'ordinaire',encore,len(ecarts({},0))))
        q,e=tout_visible(60); faits+=1; temps.setdefault(sorte,[]).append(round(time.time()-a,1))
        if e: perdues+=sum('revenue' in str(x[1]) for x in e); tort+=sum('tort' in str(x[1]) for x in e); rate(f'arrêt {i+1} ({sorte})',e); journal()
        else: bons+=1
        # Avant de recommencer : une barre et un bureau, ceux de l'Explorateur ou les nôtres, doivent être revenus seuls.
        if (x:=attendre(lambda: expl() or bureau_a_nous(),90,.1)) is None: rate(f'arrêt {i+1} ({sorte}) : ni l\'Explorateur ni la barre'); journal(grave=True)
        else: retours.append(round(x,1))
        time.sleep(3); dire('arrêt',i+1,sorte,len(caches)-1,'cachées',e or 'tout est revenu',temps[sorte][-1],'s')
    try: LG=open(os.path.join(D,'barre.log'),encoding='utf-8').read()
    except OSError: LG=''
    note('journal : place déjà prise / Explorateur à moitié ouvert / le bureau ne tient pas',(LG.count('déjà prise'),LG.count('en même temps que notre'),LG.count('ne tient pas'))); [print('   ',x) for x in LG.splitlines() if 'déjà prise' in x or 'en même temps que notre' in x]
    note('arrêts forcés réussis',f'{bons} / {faits}'); note('fenêtres perdues, montrées à tort',(perdues,tort)); note('cachées au moment de l\'arrêt',cachees_); note('secondes avant que tout soit revenu',temps); note('puis barre et bureau revenus en',retours); note('réouvertures après une coupure de tout : sorte, écarts avant, écarts après',reouv); note('dossiers ouverts pour rien avant chaque prise',DOSSIERS); etats_gardes('Après les arrêts')
try: {'changements':changements,'arrets':arrets,'coupures':arrets,'prises':prises,'magasin':magasin,'vu-magasin':vu_magasin}[LOT]()
except Exception as e:
    import traceback; traceback.print_exc(); rate('le banc s\'est arrêté',traceback.format_exc()[-600:]); journal()
c1=temoins().get('g1'); note('la fenêtre cachée par son programme : fois où elle a été montrée',u.GetPropW(c1,'Temoin.Vues') or 0 if c1 else 'disparue')
commande('--quitter',s=30); titre('BILAN'); print('\n'.join(BILAN)); print('\n'.join('RATE '+x for x in RATES))
t='%0A'.join(x.replace('%','%25') for x in BILAN+['RATE '+x for x in RATES]+JOURNAUX)
for n in range(0,min(len(t),17500),3500): print(f'::notice title=Bureaux {LOT} {n//3500+1}::{t[n:n+3500]}')
sys.stdout.flush(); os._exit(bool(RATES))
