"""Notre barre à la place de l'Explorateur, et des applications ouvertes par elle, comme le ferait une personne : touches du clavier et programmes épinglés.
    preuve.py <sortie> <Barre.exe> <partie>"""
from base import *
BARRE=os.path.abspath(sys.argv[2]); PARTIE=sys.argv[3]; D=os.path.abspath('donnees-barre'); os.makedirs(D,exist_ok=True); FIN=time.time()+float(sys.argv[4])
u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]; u.keybd_event.argtypes=[C.c_ubyte,C.c_ubyte,W.DWORD,C.c_void_p]; u.GetForegroundWindow.restype=H
silence('reg','add',r'HKLM\SOFTWARE\Policies\Microsoft\Windows\OOBE','/v','DisablePrivacyExperience','/t','REG_DWORD','/d','1','/f')
silence('reg','add',r'HKLM\SOFTWARE\Policies\Microsoft\Edge','/v','HideFirstRunExperience','/t','REG_DWORD','/d','1','/f')
def ecarter():
    for f in fenetres():
        if 'hosted-compute-agent' in texte(f) and not u.IsIconic(f): u.ShowWindow(f,6)
        if classe(f).startswith('Chrome_WidgetWin') or 'wsl.exe' in texte(f) or texte(f)=='System Properties': u.PostMessageW(f,0x10,0,0)
def touches(*v):
    for x in v: u.keybd_event(x,0,1 if x in(0x5B,0xB7,0x25,0x27) else 0,None); time.sleep(.02)
    for x in v[::-1]: u.keybd_event(x,0,3 if x in(0x5B,0xB7,0x25,0x27) else 2,None); time.sleep(.02)
def tout_fermer():
    """Comme une personne : l'application du Store, et le dossier qu'un second Explorateur a pu ouvrir."""
    d=[f for f in fenetres() if classe(f)=='CabinetWClass']; d and dire('DOSSIER ouvert tout seul',decrire(d)); fermer(d+[f for f in fenetres() if classe(f)=='ApplicationFrameWindow' and texte(f)])
def notre(f): return bool(f and u.GetPropW(f,'OptiMonor.Bureau'))
def bureaux():
    v=[]; f=None
    while f:=u.FindWindowExW(None,f,'Progman',None): v.append(('nous' if notre(f) else nom_de(pid_de(f)),'visible' if u.IsWindowVisible(f) else 'cachée',rect(f)))
    return v
def noirs():
    """La part de points noirs de l'écran, barre comprise : un bureau vide se voit tout de suite."""
    g=C.windll.gdi32; g.CreateCompatibleDC.restype=g.CreateCompatibleBitmap.restype=g.SelectObject.restype=C.c_void_p; u.GetDC.restype=C.c_void_p; g.GetPixel.argtypes=[C.c_void_p,C.c_int,C.c_int]; g.StretchBlt.argtypes=[C.c_void_p]+[C.c_int]*4+[C.c_void_p]+[C.c_int]*4+[W.DWORD]
    d=u.GetDC(None); L,T=u.GetSystemMetrics(0),u.GetSystemMetrics(1); m=g.CreateCompatibleDC(C.c_void_p(d)); b=g.CreateCompatibleBitmap(C.c_void_p(d),40,30); g.SelectObject(C.c_void_p(m),C.c_void_p(b)); g.SetStretchBltMode(C.c_void_p(m),3); g.StretchBlt(m,0,0,40,30,d,0,0,L,T,0x40CC0020)
    n=sum(g.GetPixel(m,x,y)<0x040404 and g.GetPixel(m,x,y)&0xff<4 and g.GetPixel(m,x,y)>>8&0xff<4 for x in range(40) for y in range(30)); g.DeleteObject(C.c_void_p(b)); g.DeleteDC(C.c_void_p(m)); u.ReleaseDC(None,C.c_void_p(d)); return round(n/1200,2)
def etat(): f=u.GetShellWindow(); return dict(place='nous' if notre(f) else nom_de(pid_de(f)) if f else None,explorer=len(des('explorer.exe')),barres=len([f for f in fenetres() if classe(f)=='OptiMonor.Barre']),hote=len(des('ShellAppRuntime.exe')),noir=noirs())
def journal(n=60):
    try: print('   journal :',*open(os.path.join(D,'barre.log'),encoding='utf-8').read().splitlines()[-n:],sep='\n       ')
    except OSError: pass
def verifier(q,ok,detail=''): BILAN.append((bool(ok),q)); dire('OK    ' if ok else 'ECHEC ',q,detail); return ok
BILAN=[]
A=json.loads((lambda t: t[t.index('['):])(ps1(open(os.path.join(ICI,'apps.ps1'),encoding='utf-8').read())))
def de(n): return next((a for a in A if n in a['id']),None)
V=[(n,a) for n,a in(('Calculatrice',de('WindowsCalculator')),('Horloge',de('WindowsAlarms')),('Store',de('WindowsStore_')),('Photos',de('Photos')),('Bloc-notes',de('WindowsNotepad')),('Terminal',de('WindowsTerminal')),('Paint',de('.Paint'))) if a]
if 'RunStuffHasBeenRun' not in ps1("(Get-ChildItem 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\SessionInfo' -Recurse).PSChildName -join ' '"): dire('marque absente : l\'Explorateur est relancé une fois',quitter_explorateur()); S.Popen([r'C:\Windows\explorer.exe'],**RIEN); dire(attendre(explorateur_la,40)); time.sleep(12); fermer([f for f in fenetres() if classe(f)=='CabinetWClass'])
ecarter(); OUVERTE=PARTIE=='cas'
# ---- témoins, pour le croisement avec les bureaux de la barre
BRUIT.add('Temoin'); CROISE=PARTIE=='croise'; OU={}; ICI_=[0]; RECT={}
def tem(): return {texte(f).split(' ')[1]:f for f in fenetres(False) if classe(f)=='Temoin' and texte(f).startswith('Témoin')}
def temoin(n,sorte):
    S.Popen([sys.executable,os.path.join(ICI,'temoin.py'),n,sorte],**RIEN); f=attendre(lambda: tem().get(n),20); time.sleep(.6); OU[n]=ICI_[0]; RECT[n]=rect(tem()[n]); return f
def cadre_ouvert(): return [f for f in fenetres(False) if classe(f)=='ApplicationFrameWindow' and texte(f) and u.IsWindowVisible(f) and not masquee(f)]
def ou_en_sont(): return {n:('visible' if u.IsWindowVisible(f) else 'cachée')+(' masquée %d'%masquee(f) if masquee(f) else '')+(' marquée' if u.GetPropW(f,'OptiMonor.Bureaux') else '') for n,f in sorted(tem().items())}
def bien_rangees(q):
    def ok():
        t=tem(); return len(t)==len(OU) and all((bool(u.IsWindowVisible(f)) and not masquee(f) and not u.GetPropW(f,'OptiMonor.Bureaux')) if OU[n]==ICI_[0] else (not u.IsWindowVisible(f) and bool(u.GetPropW(f,'OptiMonor.Bureaux'))) for n,f in t.items())
    t=attendre(ok,4); return verifier(q,t is not None,'' if t is not None else (ICI_[0],OU,ou_en_sont()))
def meme_place(n,f): return rect(f)==RECT[n] or n=='t2' # agrandie : elle suit la barre de Windows
def toutes_la(q):
    def ok(): t=tem(); return len(t)==len(OU) and all(u.IsWindowVisible(f) and not masquee(f) and not u.GetPropW(f,'OptiMonor.Bureaux') for f in t.values())
    t=attendre(ok,10); return verifier(q,t is not None and all(meme_place(n,f) for n,f in tem().items()),(t,ou_en_sont(),{n:(RECT[n],rect(f)) for n,f in tem().items() if rect(f)!=RECT[n]}))
def aller(d): touches(0x11,0x5B,0x27 if d else 0x25); ICI_[0]+=1 if d else -1; time.sleep(.6)
def bureau_neuf(): touches(0x11,0x5B,0x44); ICI_[0]=max([ICI_[0],*OU.values()])+1; time.sleep(.8)
if CROISE:
    temoin('t1','normale'); temoin('t2','agrandie'); touches(0x11,0x5B,0x44); time.sleep(2); ICI_[0]=1; temoin('t3','normale'); r=lancer('execute','ms-settings:',20,garder=True); OUV=r['f']; dire('Paramètres sur le second bureau de Windows',r['delai']); time.sleep(1); touches(0x11,0x5B,0x25); time.sleep(2); ICI_[0]=0; OU={n:1 if masquee(f) else 0 for n,f in tem().items()}; dire('avant le départ',ou_en_sont(),'attendu ensuite',OU,'Paramètres masquée',OUV and masquee(OUV)); photo('croise-avant')
if OUVERTE: r=lancer('execute','ms-settings:',20,garder=True); OUV=r['f']; dire('Paramètres ouverts avec l\'Explorateur',r['delai'],'marques','RunStuffHasBeenRun' in ps1("(Get-ChildItem 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\SessionInfo' -Recurse).PSChildName -join ' '"))
open(os.path.join(D,'barre.ini'),'w',encoding='utf-8').write('Remplacer=1\nNoms=0\nProgrammesEpingles='+'|'.join(a['id'] for _,a in V)+'\n')
dire('épinglées',[n for n,_ in V])
S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN)
if CROISE:
    time.sleep(30); dire('trente secondes après',ou_en_sont(),etat()); verifier('application du Store sur un autre bureau de Windows : l\'Explorateur reste, rien ne bouge',explorateur_la() and masquee(tem()['t3'])==2 and OUV and masquee(OUV)==2,(OUV and masquee(OUV),)); journal(8); fermer([OUV]); dire('fermée')
if OUVERTE:
    time.sleep(25); verifier('application déjà ouverte : l\'Explorateur attend, elle reste',explorateur_la() and OUV and u.IsWindow(OUV) and not masquee(OUV),(OUV and u.IsWindow(OUV),etat())); fermer([OUV]); time.sleep(3); dire('encore là après la fermeture',decrire(cadre_ouvert())); tout_fermer()
if attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),200) is None: dire('la barre n\'a pas pris la place',etat()); journal(); sys.exit(1)
time.sleep(5); ecarter(); time.sleep(1); NOIR=noirs(); dire('la barre tient la place',etat(),bureaux()); photo(PARTIE+'-debut')
if CROISE:
    time.sleep(3); photo('croise-depart'); bien_rangees('elle fermée, la barre prend la place : bureaux repris de Windows'); aller(True); bien_rangees('le second'); aller(False); bien_rangees('et retour'); journal(8)
def ouvrir(nom,geste,s=25,garder=False):
    """Une vraie touche, et le temps jusqu'à la fenêtre. Pendant ce temps : l'Explorateur est-il venu, l'écran a-t-il noirci ?"""
    avant=montrees(); d=time.time(); geste(); t=dev=None; ex=0; noir=0; sans=0
    while time.time()-d<s:
        v=[f for f in montrees()-avant if classe(f) not in BRUIT and not classe(f).startswith('OptiMonor')]
        ex=max(ex,len(des('explorer.exe'))); noir=max(noir,noirs()); sans+=not [f for f in fenetres() if classe(f)=='OptiMonor.Barre']
        if v: t=round(time.time()-d,2); break
        time.sleep(.03)
    time.sleep(.5); ecarter(); v=[f for f in montrees()-avant if classe(f) not in BRUIT and not classe(f).startswith('OptiMonor')]; dev=u.GetForegroundWindow() in v
    r=dict(nom=nom,t=t,devant=dev,explorer=ex,noir=noir,sans_barre=sans,vu=[(classe(f)[:26],texte(f)[:24]) for f in v])
    if not garder: fermer(v); attendre(lambda: not [f for f in v if u.IsWindow(f) and u.IsWindowVisible(f) and not masquee(f)],5)
    r['f']=v; return r
def epingle(n): i=[x for x,_ in V].index(n); return lambda: touches(0x5B,0x31+i)
GESTES={'Paramètres':lambda: touches(0x5B,0x49),**{n:epingle(n) for n,_ in V}}; UWP=[n for n in GESTES if n not in('Bloc-notes','Terminal','Paint')]
def resume(R):
    for n in GESTES:
        x=[r for r in R if r['nom']==n]; t=sorted(r['t'] for r in x if r['t'])
        if x: verifier(f"{n} : {len(t)} sur {len(x)}",len(t)==len(x),f"temps {t[0] if t else '-'} / {t[len(t)//2] if t else '-'} / {t[-1] if t else '-'} s, devant {sum(r['devant'] for r in x)}, Explorateur vu {sum(r['explorer']>0 for r in x)}, noir au plus {max(r['noir'] for r in x)}, sans barre {sum(r['sans_barre'] for r in x)}")
def repos(s=60): return attendre(lambda: not des('ShellAppRuntime.exe') and notre(u.GetShellWindow()),s,.2)
import struct,zlib
g=C.WinDLL('gdi32'); g.CreateCompatibleDC.restype=g.CreateDIBSection.restype=g.SelectObject.restype=C.c_void_p; g.CreateDIBSection.argtypes=[C.c_void_p,C.c_void_p,W.UINT,C.POINTER(C.c_void_p),C.c_void_p,W.DWORD]; g.StretchBlt.argtypes=[C.c_void_p]+[C.c_int]*4+[C.c_void_p]+[C.c_int]*4+[W.DWORD]; u.GetDC.restype=C.c_void_p; g.SelectObject.argtypes=[C.c_void_p]*2; g.CreateCompatibleDC.argtypes=[C.c_void_p]; g.SetStretchBltMode.argtypes=[C.c_void_p,C.c_int]
LL,HH=256,192; ED=u.GetDC(None); MD=g.CreateCompatibleDC(ED); PX=C.c_void_p(); BM=g.CreateDIBSection(MD,struct.pack('<IiiHHIIiiII',40,LL,-HH,1,32,0,0,0,0,0,0),0,C.byref(PX),None,0); g.SelectObject(MD,BM); g.SetStretchBltMode(MD,3)
def image(): g.StretchBlt(MD,0,0,LL,HH,ED,0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1),0x40CC0020); return C.string_at(PX,LL*HH*4)
def png(n,v):
    """Les images l'une sous l'autre, six par ligne."""
    l=min(6,len(v)); h=-(-len(v)//6); o_=bytearray(l*LL*h*HH*3)
    for i,a in enumerate(v):
        for y in range(HH):
            r=bytearray(LL*3); q=a[y*LL*4:(y+1)*LL*4]; r[0::3]=q[2::4]; r[1::3]=q[1::4]; r[2::3]=q[0::4]; p=((i//6*HH+y)*l*LL+i%6*LL)*3; o_[p:p+LL*3]=r
    c=lambda t,x: struct.pack('>I',len(x))+t+x+struct.pack('>I',zlib.crc32(t+x)); w=l*LL
    open(os.path.join(SORTIE,n+'.png'),'wb').write(b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',w,h*HH,8,2,0,0,0))+c(b'IDAT',zlib.compress(b''.join(b'\0'+bytes(o_[y*w*3:(y+1)*w*3]) for y in range(h*HH)),6))+c(b'IEND',b''))
NOMS={}; u.WindowFromPoint.restype=H; u.WindowFromPoint.argtypes=[W.POINT]; u.GetAncestor.restype=H; u.GetAncestor.argtypes=[H,W.UINT]
def court_nom(f):
    if not f: return None
    p=pid_de(f); NOMS.get(p) or NOMS.__setitem__(p,nom_de(p)); return f'{classe(f)[:16]}/{NOMS[p][:9]}{p}'+('*' if f==u.GetShellWindow() else '')+(f'~{masquee(f)}' if masquee(f) else '')
def dessous():
    """Sous un point vide de l'écran, et toutes les fenêtres qui le couvrent, de haut en bas : * tient la place, ~ masquée."""
    L,T=u.GetSystemMetrics(0),u.GetSystemMetrics(1); f=u.WindowFromPoint(W.POINT(L-60,T-140)); return court_nom(u.GetAncestor(f,2)),[court_nom(x) for x in fenetres() if rect(x)[0]<=0 and rect(x)[1]<=0 and rect(x)[2]>=L and rect(x)[3]>=T]
def fondu(nom,geste,s=4):
    """Tout ce qui change à l'écran, image par image : la part de points différents, et la part de noir."""
    base=image(); d=time.time(); geste(); vus=[(0,base)]; n=0; t=[]; pire=0; q=[]; der=dessous(); q.append((0,'',der))
    while time.time()-d<s:
        a=image(); n+=1
        if a!=vus[-1][1]:
            e=sum(a[i:i+3]!=vus[-1][1][i:i+3] for i in range(0,len(a),64))/(len(a)/64); noir=sum(a[i]<4 and a[i+1]<4 and a[i+2]<4 for i in range(0,len(a),64))/(len(a)/64); pire=max(pire,noir)
            if e>.03: t.append((round(time.time()-d,3),round(e,2),round(noir,2))); vus.append((time.time()-d,a))
        if s<10:
            z=dessous()
            if z!=der: der=z; q.append((round(time.time()-d,3),z))
        time.sleep(.004)
    dire('fondu',nom,n,'regards ; menu de Windows devant',nom_de(pid_de(u.GetForegroundWindow() or 0)) in('StartMenuExperienceHost.exe','SearchHost.exe'),'; changements (seconde, part changée, part noire)',t[:40],'noir au départ',round(sum(base[i]<4 and base[i+1]<4 and base[i+2]<4 for i in range(0,len(base),64))/(len(base)/64),2),'au pire',round(pire,2)); [print('       ',x,flush=True) for x in q[:40]]; png('film-'+nom,[a for _,a in vus[:18]])
if PARTIE=='fondu':
    for i in range(4):
        fondu(f'aller{i}',GESTES['Paramètres']); fermer([f for f in montrees() if classe(f)=='ApplicationFrameWindow']); fondu(f'retour{i}',lambda:None,34)
if PARTIE=='chaud':
    R=[]; i=0
    while time.time()<FIN and i<31:
        for n,g in GESTES.items():
            r=ouvrir(n,g); R.append(r); f=r.pop('f')
            if not r['t'] or not r['devant'] or r['explorer'] or i<2: dire(i,json.dumps(r,ensure_ascii=False),etat()); r['t'] or photo(f'rate-{i}-{n[:4]}')
        i+=1
        if i in(1,15,30): dire(i,'tours',etat(),memoire('Barre.exe','ShellAppRuntime.exe','ShellExperienceHost.exe','StartMenuExperienceHost.exe','ApplicationFrameHost.exe','TextInputHost.exe','RuntimeBroker.exe'),bureaux()); photo(f'chaud-{i}')
    resume(R); dire('l\'hôte s\'en va en',repos()); e=etat(); verifier('à la fin : notre bureau, pas d\'Explorateur, rien de noir',e['place']=='nous' and not e['explorer'] and e['noir']<=NOIR+.1 and e['barres'],(e,bureaux())); time.sleep(5); dire('mémoire après',{x['nom']:x['privee']//1024 for x in processus() if x['nom'] in('Barre.exe','ShellExperienceHost.exe','StartMenuExperienceHost.exe','ApplicationFrameHost.exe','TextInputHost.exe')})
if PARTIE=='froid':
    R=[]; i=0
    while time.time()<FIN-70 and i<40:
        n=UWP[i%len(UWP)]; r=ouvrir(n,GESTES[n]); r.pop('f'); R.append(r); t=repos(); e=etat(); dire(i,json.dumps(r,ensure_ascii=False),'| repos en',t,e); i+=1
        if i<3 or not r['t']: photo(f'froid-{i}')
        if t is None or e['place']!='nous' or e['explorer']: verifier(f'{i} : état propre après',False,(e,bureaux())); attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),90)
        time.sleep(1)
    resume(R)
if CROISE:
    temoin('t4','mere'); i=0
    while time.time()<FIN-430 and i<6:
        titre(f'Tour {i+1}'); aller(True); bien_rangees('bureau 2'); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); deja=[f for f in cadre_ouvert() if u.GetForegroundWindow()==f]; verifier('Paramètres sur le bureau 2, sans l\'Explorateur'+('' if r['t'] else ' (fenêtre déjà là, repassée devant)'),(r['t'] or deja) and not r['explorer'],(r['t'],bool(deja),r['explorer'])); bien_rangees('les autres restent cachées'); aller(False); bien_rangees('bureau 1, le programme de Windows ouvert'); verifier('Paramètres s\'y voient aussi',cadre_ouvert()); aller(True); bien_rangees('bureau 2 de nouveau'); i==0 and photo('croise-tour')
        if i==1: tuer('ShellAppRuntime.exe',1); verifier('arrêté d\'un coup : notre bureau revient',attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),20) is not None,etat()); time.sleep(1); bien_rangees('rien de perdu ni de remontré'); aller(False); bien_rangees('bureau 1 après'); aller(True); bien_rangees('bureau 2 après'); v=cadre_ouvert(); fermer(v); dire('APRÈS UN ARRÊT, la fenêtre se ferme-t-elle seule ?',attendre(lambda: not [f for f in v if u.IsWindow(f) and u.IsWindowVisible(f)],15),decrire(v)); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); w=cadre_ouvert(); dire('redemandée',r['t'],'même fenêtre',bool(set(v)&set(w))); photo('croise-redemandee'); fermer(w); verifier('redemandée, elle se ferme',attendre(lambda: not cadre_ouvert(),15) is not None,decrire(cadre_ouvert())); dire('repos',repos())
        else: fermer(cadre_ouvert()); dire('repos',repos()); bien_rangees('après son départ')
        aller(False); i+=1
    def atteignables(q):
        """Chaque fenêtre se voit sur l'un des bureaux de la barre, et une seule fois."""
        vues={}; [touches(0x11,0x5B,0x25) or time.sleep(.5) for _ in range(4)]
        for b in range(4):
            time.sleep(1)
            for n,f in tem().items():
                if u.IsWindowVisible(f) and not masquee(f): vues.setdefault(n,b)
            touches(0x11,0x5B,0x27)
        [touches(0x11,0x5B,0x25) or time.sleep(.5) for _ in range(4)]; time.sleep(1); ICI_[0]=0; ok=set(vues)==set(OU); OU.update(vues); verifier(q,ok,(vues,ou_en_sont()))
    prise=lambda: attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),150,.3)
    titre('Il plante, l\'application reste ouverte : l\'Explorateur revient et reste'); aller(True); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); tuer('ShellAppRuntime.exe',5); e=attendre(explorateur_la,30); dire('Explorateur là en',e,ou_en_sont()); t=attendre(lambda: not [f for f in tem().values() if u.GetPropW(f,'OptiMonor.Bureaux') or not u.IsWindowVisible(f)],60,.3); verifier('les fenêtres de tous les bureaux de la barre reviennent',t is not None and explorateur_la(),(t,ou_en_sont())); photo('croise-plante'); tout_fermer(); t=prise(); verifier('application fermée, notre bureau revient',t is not None,(t,etat())); time.sleep(4); atteignables('après le plantage, aucune fenêtre perdue'); journal(12)
    titre('Troisième arrêt : l\'Explorateur fait le travail'); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); tuer('ShellAppRuntime.exe',1); prise(); time.sleep(1); tout_fermer(); time.sleep(2)
    r=ouvrir('Paramètres',GESTES['Paramètres'],s=60,garder=True); verifier('montrés par l\'Explorateur',cadre_ouvert() and explorateur_la(),(r['t'],decrire(cadre_ouvert()),etat())); time.sleep(45); dire('quarante-cinq secondes après',ou_en_sont()); verifier('il reste : aucune fenêtre cachée par la barre',not [f for f in tem().values() if u.GetPropW(f,'OptiMonor.Bureaux') or not u.IsWindowVisible(f)],etat()); tout_fermer(); t=prise(); verifier('notre bureau revient encore',t is not None,(t,etat())); time.sleep(4); atteignables('après le troisième arrêt, aucune fenêtre perdue'); journal(12)
    S.run([BARRE,'--quitter','--donnees',D],timeout=60,**RIEN); attendre(explorateur_la,30); time.sleep(3); toutes_la('la barre fermée : toutes les fenêtres'); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN); prise(); time.sleep(4); atteignables('la barre rouverte')
    def barres_(): return [x['pid'] for x in des('Barre.exe')]
    def tuer_pids(v):
        h=[k.OpenProcess(1,False,p) for p in v]; [k.TerminateProcess(x,9) for x in h if x]; [k.CloseHandle(x) for x in h if x]
    def remise(q):
        t=attendre(explorateur_la,60); time.sleep(3); toutes_la(q+' : toutes les fenêtres sont remontrées'); verifier(q+(' : un Explorateur, plus de ShellAppRuntime, aucun dossier' if q=='garde' else ' : l\'Explorateur est revenu, aucun dossier'),t is not None and (q!='garde' or len(des('explorer.exe'))==1 and not des('ShellAppRuntime.exe')) and not [f for f in fenetres() if classe(f)=='CabinetWClass'],(t,etat())); photo('croise-'+q.split()[0])
        verifier(q+' : la liste des fenêtres cachées est vide',not [x for x in os.listdir(D) if x.startswith('bureaux-')],os.listdir(D))
    titre('La barre seule est tuée'); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); b=[f for f in fenetres(False) if classe(f)=='OptiMonor.Barre']; dire(ou_en_sont(),etat()); tuer_pids([pid_de(b[0])]); remise('secours'); tout_fermer(); dire('la barre reprend en',prise()); time.sleep(4); atteignables('la barre rouverte seule, tout est là')
    titre('Tous nos programmes sont tués d\'un coup : le gardien de Windows'); bureau_neuf(); bien_rangees('tout est caché'); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); dire('avant',ou_en_sont(),etat(),[open(os.path.join(D,x),encoding='utf-8').read().replace('\n',' ; ') for x in os.listdir(D) if x.startswith('secours')]); os.path.exists(os.path.join(D,'garde.txt')) and os.remove(os.path.join(D,'garde.txt')); tuer_pids(barres_()); tuer_pids(barres_()); dire('restent',barres_()); remise('garde'); dire('garde.txt',open(os.path.join(D,'garde.txt'),'rb').read() if os.path.exists(os.path.join(D,'garde.txt')) else None); verifier('la barre n\'est pas revenue à moitié',not barres_(),barres_()); tout_fermer()
    S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN); verifier('rouverte ensuite',attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),180) is not None,etat()); time.sleep(4); atteignables('rien de perdu'); bureau_neuf(); bien_rangees('un bureau neuf, tout caché')
if PARTIE=='tiers':
    ps1("$null")
    def lignes(): 
        try: return {x['ProcessId']:x['CommandLine'] for x in json.loads(ps1("ConvertTo-Json @(Get-CimInstance Win32_Process | select ProcessId,CommandLine)",40))}
        except Exception as e: return {}
    import threading; ANN=[]
    def ecouter():
        T=C.WINFUNCTYPE(None,C.c_void_p,W.DWORD,H,W.LONG,W.LONG,W.DWORD,W.DWORD); u.SetWinEventHook.argtypes=[W.UINT,W.UINT,C.c_void_p,T,W.DWORD,W.DWORD,W.UINT]; u.SetWinEventHook.restype=C.c_void_p
        def un(h,e,f,o_,en,fil,t): f and o_==0 and ANN.append((time.time(),e,f,classe(f),pid_de(f),masquee(f)))
        global GARDE; GARDE=T(un); [u.SetWinEventHook(a,b,None,GARDE,0,0,0) for a,b in((3,3),(0x8000,0x8003),(0x8017,0x8018))]; m=W.MSG()
        while u.GetMessageW(C.byref(m),None,0,0)>0: u.DispatchMessageW(C.byref(m))
    threading.Thread(target=ecouter,daemon=True).start()
    def noyaux():
        v=[]; f=None
        while (f:=u.FindWindowExW(None,f,'Windows.UI.Core.CoreWindow',None)) and len(v)<60: v.append(f)
        return v
    def montrer(q,voie,s=6,apres=None,garder=False):
        titre(f'{q} ({voie})'); P0={x['pid'] for x in processus()}; F0={f:(bool(u.IsWindowVisible(f)),masquee(f),texte(f)) for f in fenetres(False)}; rep=os.path.abspath('rep-tiers.txt'); os.path.exists(rep) and os.remove(rep)
        d=time.time(); p=S.Popen([sys.executable,'-S',LANCEUR,voie,q,rep],**RIEN); VP=set(); VF=dict(F0); fait=False; ANN.clear(); VN={f:(bool(u.IsWindowVisible(f)),masquee(f),texte(f)) for f in noyaux()}
        while time.time()-d<s:
            for x in processus():
                if x['pid'] not in P0 and x['pid'] not in VP and x['nom'] not in('python.exe','conhost.exe'): VP.add(x['pid']); dire(f'{time.time()-d:.2f} programme',x['nom'],x['pid'],'père',nom_de(x['pere']))
            for f in fenetres(False):
                e=(bool(u.IsWindowVisible(f)),masquee(f),texte(f))
                if VF.get(f)!=e: VF[f]=e; dire(f'{time.time()-d:.2f} fenêtre',f,classe(f),e,nom_de(pid_de(f)),pid_de(f))
            for f in noyaux():
                e=(bool(u.IsWindowVisible(f)),masquee(f),texte(f))
                if VN.get(f)!=e: VN[f]=e; dire(f'{time.time()-d:.2f} CŒUR',f,e,nom_de(pid_de(f)),pid_de(f))
            while ANN:
                x=ANN.pop(0)
                if nom_de(x[4]) in('SystemSettings.exe','CalculatorApp.exe') or x[3].startswith(('Windows.UI.Core','ApplicationFrame')): dire(f'{x[0]-d:.2f} annonce {x[1]:#x}',*x[2:])
            if not fait and p.poll() is not None: fait=True; dire(f'{time.time()-d:.2f} réponse',open(rep).read() if os.path.exists(rep) else None)
            time.sleep(.02)
        if apres:
            dire('puis',apres); r=ouvrir(apres,GESTES[apres],garder=True); time.sleep(4); dire({x:y for x,y in r.items() if x!='f'},'à l\'écran',decrire(cadre_ouvert())); photo('tiers-'+re.sub('[^a-z]','',q)[:12]); tout_fermer(); dire('repos',repos())
        verifier(f'un autre programme demande {q[:30]} ({voie}) : elle se montre',bool(decrire(cadre_ouvert())),decrire(cadre_ouvert())); dire('À LA FIN',decrire(cadre_ouvert()),'programmes',[x['nom'] for x in processus() if x['nom'] in('SystemSettings.exe','CalculatorApp.exe')],'cadres visibles',len([f for f in fenetres(False) if classe(f)=='ApplicationFrameWindow' and u.IsWindowVisible(f) and not masquee(f)]),etat(),'réponse',open(rep).read() if os.path.exists(rep) else None); photo('fin-'+re.sub('[^a-z]','',q)[:12]+voie); tout_fermer(); time.sleep(1); dire('fermées, reste',decrire(cadre_ouvert())); dire('repos',repos(70)); time.sleep(12); dire('douze secondes après',etat(),decrire(cadre_ouvert())); journal(6)
        if not garder: silence('taskkill','/f','/im','SystemSettings.exe'); time.sleep(1); dire(etat())
    c=de('WindowsCalculator')
    for _ in range(2):
        montrer('ms-settings:display','execute',12,garder=True); montrer('ms-settings:sound','execute',12); montrer('ms-settings:about','alias',12)
        if c: montrer('calculator:','execute',12); montrer(c['id'],'active',12)
if PARTIE=='cas':
    titre('Deux d\'un coup, rien d\'ouvert avant'); avant=montrees(); touches(0x5B,0x49); time.sleep(.15); GESTES['Calculatrice' if 'Calculatrice' in GESTES else 'Terminal'](); d=time.time(); q=lambda: [f for f in montrees()-avant if classe(f) not in BRUIT and not classe(f).startswith('OptiMonor')]; attendre(lambda: len(q())>1,30); verifier('les deux sont là',len(q())>1,(round(time.time()-d,2),decrire(q()),etat())); photo('deux'); fermer(q()); repos()
    titre('Une grosse copie vers le Bureau, faite par notre bureau')
    B=os.path.join(os.path.expanduser('~'),'Desktop'); src=os.path.abspath('gros.bin'); N=6<<30; silence('fsutil','file','createnew',src,str(N),s=60); g=os.path.join(B,'gros.bin'); ps1(f"Set-Clipboard -Path '{src}'")
    f=u.GetShellWindow(); vieux=pid_de(f); u.SetForegroundWindow(f); touches(0x11,0x56); dire('collé : fichier visible en',attendre(lambda: os.path.exists(g),20),'fenêtre de copie',decrire([x for x in fenetres() if classe(x)=='OperationStatusWindow'])); time.sleep(1); ecrit=lambda: next((x for x in [disque()]),0)
    def disque():
        class IO(C.Structure): _fields_=[(n,C.c_ulonglong) for n in 'abcdef']
        h=k.OpenProcess(0x1000,False,vieux); i=IO(); ok=h and k.GetProcessIoCounters(C.c_void_p(h),C.byref(i)); h and k.CloseHandle(h); return i.e>>20 if ok else None
    BRUIT.add('OperationStatusWindow'); a=ecrit(); r=ouvrir('Paramètres',GESTES['Paramètres'],s=100,garder=True); b=ecrit(); dire('pendant la copie',json.dumps({x:y for x,y in r.items() if x!='f'},ensure_ascii=False),'écrits (Mo)',a,'puis',b,'ancien bureau',nom_de(vieux),[decrire([x for x in fenetres() if classe(x)=='OperationStatusWindow'])],etat()); photo('copie')
    dire('la copie finit en',attendre(lambda: nom_de(vieux)=='?' or not [x for x in fenetres() if classe(x)=='OperationStatusWindow'],180)); time.sleep(2); fin=ecrit(); verifier('la copie est entière',os.path.exists(g) and os.path.getsize(g)==N and a is not None and a<N>>20 and (fin is None or fin>=N>>20),('commencée à',a,'finie à',fin,'ancien bureau encore là',nom_de(vieux))); verifier('Paramètres ouverts, copie en cours ou juste après',r['t'] and not r['explorer'],r['t']); fermer(r['f']); repos(); os.path.exists(g) and os.remove(g)
    titre('Un autre programme demande les Paramètres lui-même')
    for q in('ms-settings:','calculator:'):
        avant=montrees(); P=S.Popen([sys.executable,'-S',LANCEUR,'execute',q,os.path.abspath('rep-tiers.txt')],**RIEN); d=time.time(); t=attendre(lambda: [f for f in montrees()-avant if classe(f) in('ApplicationFrameWindow','CalcFrame')],60); verifier(f'{q} demandé par un autre',t is not None,(t,etat())); time.sleep(1); photo('tiers'); fermer([f for f in montrees()-avant if classe(f) in('ApplicationFrameWindow','CalcFrame')]); dire('repos',repos())
    titre('La touche Windows seule, le programme de Windows ouvert'); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); a=set(fenetres()); t0=nom_de(pid_de(u.GetTaskmanWindow() or 0)); touches(0x5B); time.sleep(1.5); n=[(classe(f),nom_de(pid_de(f)),masquee(f)) for f in fenetres() if f not in a or nom_de(pid_de(f)).startswith(('StartMenu','SearchHost'))]; time.sleep(1); verifier('un seul menu, celui de Windows ou le nôtre',nom_de(pid_de(u.GetForegroundWindow() or 0)) in('Barre.exe','StartMenuExperienceHost.exe','SearchHost.exe') and len([f for f in fenetres() if classe(f)=='OptiMonor.Barre'])==len([f for f in a if classe(f)=='OptiMonor.Barre']),('touche à',t0,'devant',nom_de(pid_de(u.GetForegroundWindow() or 0)),n)); photo('touche-windows'); touches(0x1B); time.sleep(.5); fermer(r['f']); repos()
    titre('L\'application reste ouverte, réduite, deux minutes'); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); f=(r['f'] or [None])[0]; f and u.ShowWindow(f,6); time.sleep(45); dire('réduite',etat(),'vit' if f and u.IsWindow(f) else 'fermée'); f and u.ShowWindow(f,9); time.sleep(1); verifier('elle revient',f and not masquee(f) and u.IsWindowVisible(f),etat()); photo('reduite')
    titre('Le programme de Windows est arrêté pendant ce temps'); tuer('ShellAppRuntime.exe',1); time.sleep(4); dire(etat(),bureaux()); photo('hote-tue'); r2=ouvrir('Paramètres',GESTES['Paramètres']); f=u.GetForegroundWindow(); verifier('Paramètres se rouvre après',r2['t'] or (f and classe(f)=='ApplicationFrameWindow' and not masquee(f)),{x:y for x,y in r2.items() if x!='f'}); repos()
    r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); tuer('ShellAppRuntime.exe',5); dire('avec un code de plantage'); dire('Explorateur là en',attendre(explorateur_la,30)); time.sleep(3); tout_fermer(); t=attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),150,.3); verifier('tout se remet en place',t is not None,(t,etat())); fermer(r['f'] or []); time.sleep(2)
    titre('La barre est tuée, une application du Store ouverte'); attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),100); r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); dire(etat()); chef=[x for x in des('Barre.exe')]; b=[f for f in fenetres(False) if classe(f)=='OptiMonor.Barre']; h=b and k.OpenProcess(1,False,pid_de(b[0])); h and k.TerminateProcess(h,9); t=attendre(explorateur_la,60); verifier('l\'Explorateur revient',t is not None,(t,'hôte',len(des('ShellAppRuntime.exe')),'dossiers',len([f for f in fenetres() if classe(f)=='CabinetWClass']))); time.sleep(3); photo('barre-tuee'); tout_fermer()
    t=attendre(lambda: notre(u.GetShellWindow()) and not des('explorer.exe'),150,.3); dire('la barre a repris en',t,etat())
if PARTIE!='cas':
    r=ouvrir('Paramètres',GESTES['Paramètres'],garder=True); dire('avant de rendre',etat())
S.run([BARRE,'--rendre','--donnees',D],timeout=90,**RIEN); OUV=(r['f'] or [None])[0] if PARTIE!='cas' else None; verifier('« Rendre », une application ouverte : l\'Explorateur revient',attendre(explorateur_la,45) is not None,etat()); time.sleep(3); CROISE and toutes_la('« Rendre » : toutes les fenêtres sont là'); verifier('pas d\'hôte ni de dossier de trop',not des('ShellAppRuntime.exe') and not [f for f in fenetres() if classe(f)=='CabinetWClass']); photo(PARTIE+'-rendu'); OUV and (verifier('l\'application vit encore',u.IsWindow(OUV) and not masquee(OUV)),fermer([OUV])); S.run([BARRE,'--quitter','--donnees',D],timeout=60,**RIEN); journal(120)
titre('BILAN '+PARTIE); print(sum(x[0] for x in BILAN),'réussis,',sum(not x[0] for x in BILAN),'ratés'); [print('  ','ok  ' if x[0] else 'RATÉ',x[1]) for x in BILAN]
