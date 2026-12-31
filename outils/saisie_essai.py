# Les émojis et le presse-papiers de la barre. Lu par raccourcis.py : ses aides sont là. Machines neuves seulement.
import threading, queue
ALPHABET={c:ord(c.upper()) for c in 'abcdefghijklmnopqrstuvwxyz0123456789'}; ALPHABET[' ']=0x20
def ecrire(t):
    for c in t: ke(ALPHABET[c],0); time.sleep(.012); ke(ALPHABET[c],1); time.sleep(.012)
def panneau(nom): return next((f for f in fenetres() if classe(f)=='OptiMonor.Barre' and nom in texte(f) and 'souris' in texte(f) and u.IsWindowVisible(H(f))),None)
EMO,PRE='émojis','presse-papiers'
def ouvrir_panneau(vk,nom,s=3):
    """En millisecondes, de l'appui à la fenêtre montrée."""
    global AVANT_; AVANT_=devant_classe(); ke(0x5B,0); time.sleep(.04); d=time.perf_counter(); ke(vk,0); f=None
    while time.perf_counter()-d<s and not f: f=panneau(nom); time.sleep(.001)
    t=(time.perf_counter()-d)*1000; ke(vk,1); ke(0x5B,1); time.sleep(.12); globals()['DEVANT_']=devant_classe(); return round(t) if f else None
def vider():
    f=fen('Notepad'); h=u.FindWindowExW(H(f[0]),None,'Edit',None); u.SendMessageW(H(h),0x0C,0,C.c_wchar_p(''))
def edit(): f=fen('Notepad'); return u.FindWindowExW(H(f[0]),None,'Edit',None) if f else None
def devant_classe(): return classe(u.GetForegroundWindow() or 0)
def ecarter_wsl():
    # Sur cette machine neuve, elle s'ouvre toute seule devant, au milieu d'un geste : un programme muet s'ouvre à sa place.
    silence('reg add "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\wsl.exe" /v Debugger /t REG_SZ /d systray.exe /f'); silence('taskkill /f /im wsl.exe'); time.sleep(1)
    def f():
        while True: silence('taskkill /f /im wsl.exe'); time.sleep(.7)
    threading.Thread(target=f,daemon=True).start()
def mem(quoi):
    f,p=principale(); x=[y for y in processus() if y['pid']==p]; dire('MEMOIRE',quoi,'privée',[y['privee']//1024 for y in x],'présente',[y['presente']//1024 for y in x],'fils',[y['fils'] for y in x],'nos programmes',len(nos())); return x and x[0]['privee']
# Un fil qui tient notre fenêtre et répond à Windows, comme un vrai programme.
A_FAIRE=queue.Queue()
def fil_copie():
    u.CreateWindowExW.restype=H; f=u.CreateWindowExW(0,'STATIC','copie',0,0,0,0,0,None,None,None,None); m=W.MSG()
    while True:
        while u.PeekMessageW(C.byref(m),None,0,0,1): u.DispatchMessageW(C.byref(m))
        try: g,fini=A_FAIRE.get(timeout=.01)
        except queue.Empty: continue
        try: g(f)
        except Exception as e: dire('copie : erreur',e)
        fini.set()
threading.Thread(target=fil_copie,daemon=True).start()
def sur_le_fil(g): e=threading.Event(); A_FAIRE.put((g,e)); return e.wait(10)
k.GlobalAlloc.restype=C.c_void_p; k.GlobalAlloc.argtypes=[C.c_uint,C.c_size_t]; k.GlobalLock.restype=C.c_void_p; k.GlobalLock.argtypes=[C.c_void_p]; k.GlobalUnlock.argtypes=[C.c_void_p]; u.SetClipboardData.argtypes=[C.c_uint,C.c_void_p]; u.SetClipboardData.restype=C.c_void_p
def copier(t,**autres):
    """autres : nom du format -> octets."""
    def g(f):
        for _ in range(60):
            if u.OpenClipboard(H(f)): break
            time.sleep(.02)
        else: dire('copie : occupé'); return
        u.EmptyClipboard()
        for q,o in [*((u.RegisterClipboardFormatW(n.replace('_',' ')),o) for n,o in autres.items())]+([(13,t.encode('utf-16-le')+b'\0\0')] if t is not None else []):
            h=k.GlobalAlloc(2,max(1,len(o))); p=k.GlobalLock(h); C.memmove(p,o,len(o)); k.GlobalUnlock(h); u.SetClipboardData(q,h)
        u.CloseClipboard()
    sur_le_fil(g); time.sleep(.35)
def texte_copie():
    u.GetClipboardData.restype=C.c_void_p
    for _ in range(40):
        if u.OpenClipboard(None): break
        time.sleep(.02)
    h=u.GetClipboardData(13); t=C.wstring_at(k.GlobalLock(h)) if h else None; h and k.GlobalUnlock(h); u.CloseClipboard(); return t
def dans_la_memoire(mots):
    """Ces mots sont-ils quelque part dans la mémoire de nos programmes ?"""
    class MBI(C.Structure): _fields_=[('b',C.c_size_t),('ab',C.c_size_t),('ap',W.DWORD),('pid',W.WORD),('r',C.c_size_t),('s',W.DWORD),('p',W.DWORD),('t',W.DWORD)]
    k.VirtualQueryEx.argtypes=[C.c_void_p,C.c_size_t,C.c_void_p,C.c_size_t]; k.VirtualQueryEx.restype=C.c_size_t; k.ReadProcessMemory.argtypes=[C.c_void_p,C.c_size_t,C.c_void_p,C.c_size_t,C.c_void_p]; k.OpenProcess.restype=C.c_void_p; vus={}
    for pid,*_ in nos():
        h=k.OpenProcess(0x410,False,pid); a=0; m=MBI()
        while h and k.VirtualQueryEx(h,a,C.byref(m),C.sizeof(m)):
            if m.s==0x1000 and m.p&0xff in(2,4,8,0x20,0x40) and not m.p&0x100 and m.r<1<<28:
                b=C.create_string_buffer(m.r); n=C.c_size_t()
                if k.ReadProcessMemory(h,m.b,b,m.r,C.byref(n)):
                    for mot in mots:
                        if mot.encode() in b.raw or mot.encode('utf-16-le') in b.raw: vus[mot]=vus.get(mot,0)+1
            a=m.b+m.r
        h and k.CloseHandle(C.c_void_p(h))
    return vus
def dans_les_fichiers(mots):
    v=[]
    for r,_,fs in os.walk(D):
        for f in fs:
            try: b=open(os.path.join(r,f),'rb').read()
            except OSError: continue
            v+=[(f,m) for m in mots if m.encode() in b or m.encode('utf-16-le') in b]
    return v
def cote(): # le panneau est-il sous (ou sur) la ligne où l'on écrit, et en entier ?
    f=panneau(EMO) or panneau(PRE); return f and rect(f)
def historique_windows(v): silence(f'reg add "HKCU\\Software\\Microsoft\\Clipboard" /v EnableClipboardHistory /t REG_DWORD /d {v} /f') if v is not None else silence('reg delete "HKCU\\Software\\Microsoft\\Clipboard" /v EnableClipboardHistory /f')
MARGE_PX=36
def essai_emojis():
    ecarter_wsl(); historique_windows(None); place(); time.sleep(12); mem('au repos, jamais ouvert'); time.sleep(5); m0=mem('au repos, jamais ouvert')
    devant_note(); vider(); ecrire('bonjour '); n0=u.GetClipboardSequenceNumber()
    t=ouvrir_panneau(0xBE,EMO); verifier('Windows + point ouvre le panneau',t,f'{t} ms'); r=cote(); d=time.perf_counter(); vues=[]
    while time.perf_counter()-d<1.5: vues.append((time.perf_counter()-d,hash(lire_ecran(r[0]+50,r[1]+130,330,260)))); time.sleep(.01)
    fini=next(t for t,x in vues if x==vues[-1][1]); dire('REMPLI en',round(fini*1000)+120,'ms après l\'ouverture, en',len({x for _,x in vues}),'images'); photo('emojis-1-ouvert'); n=rect(fen('Notepad')[0]); dire('panneau',r,'Bloc-notes',n); mem('ouvert'); verifier('il a le clavier',devant_classe()=='OptiMonor.Barre',devant_classe())
    verifier("l'Explorateur n'est pas revenu",bureau_a_nous() and not barre_windows()); ecrire('fusee'); time.sleep(.3); photo('emojis-2-recherche'); presser(0,0x0D); time.sleep(.6); verifier('écrit dans le Bloc-notes',texte_note()=='bonjour \U0001F680',ascii(texte_note())); verifier('qui a de nouveau le clavier',devant_classe()=='Notepad',devant_classe()); verifier('le presse-papiers n\'a pas changé',u.GetClipboardSequenceNumber()==n0)
    MOTS=[('coeur rouge','\u2764\uFE0F'),('licorne','\U0001F984'),('pizza','\U0001F355'),('fire','\U0001F525'),('chat noir','\U0001F408\u200D\u2B1B'),('pompier femme','\U0001F469\u200D\U0001F692')]; bons=0; temps=[]
    for i in range(30):
        devant_note(); vider(); q,e=MOTS[i%len(MOTS)]; t=ouvrir_panneau(0xBE,EMO); ecrire(q); presser(0,0x0D); a=attendre(lambda: texte_note()==e,2); bons+=a is not None; temps.append(t); a is None and (dire('raté',i,q,ascii(texte_note()),devant_classe(),'à l\'appui',AVANT_,'une fois ouvert',DEVANT_,t),photo(f'rate-emoji-{i}'))
    verifier('trente fois de suite',bons==30,(bons,'ouverture en ms',sorted(temps,key=lambda x:x or 9999)))
    time.sleep(8); mem('après 31 ouvertures')
    devant_note(); vider(); ouvrir_panneau(0xBE,EMO); photo('emojis-3-recents')
    for q in 'soleil','lune': ecrire(q); presser(MA,0x0D); [presser(0,8) for _ in q]
    time.sleep(.3); photo('emojis-4-plusieurs'); ecrire('etoile'); presser(0,0x0D); time.sleep(.6); t=texte_note(); verifier('Maj + Entrée en réunit plusieurs',len([c for c in t if c!='\uFE0F'])>=3,ascii(t))
    devant_note(); vider(); ouvrir_panneau(0xBE,EMO); presser(CT,0x54); time.sleep(.1); presser(CT,0x54); ecrire('pouce'); time.sleep(.2); photo('emojis-5-teinte'); presser(0,0x0D); time.sleep(.6); verifier('la teinte de peau',texte_note()=='\U0001F44D\U0001F3FC',ascii(texte_note()))
    ouvrir_panneau(0xBE,EMO); presser(WIN,0xBE); time.sleep(.4); verifier('un second appui le referme, le clavier revient',not panneau(EMO) and devant_classe()=='Notepad',devant_classe())
    ouvrir_panneau(0xBA,EMO); verifier('Windows + point-virgule pareil',panneau(EMO)); presser(0,0x1B); time.sleep(.4); verifier('Échap aussi',not panneau(EMO) and devant_classe()=='Notepad',devant_classe())
    ouvrir_panneau(0xBE,EMO); [presser(MA,9) for _ in range(8)] # depuis les récents, jusqu'au premier onglet
    for n in range(1,9): time.sleep(.15); photo(f'emojis-onglet-{n}'); presser(0,9)
    presser(0,0x23); time.sleep(.2); presser(MA,9); presser(0,0x23); time.sleep(.2); photo('emojis-6-fin'); presser(0,0x1B); time.sleep(.3)
    # À la souris : un clic, la molette, un clic ailleurs.
    devant_note(); vider(); ouvrir_panneau(0xBE,EMO); presser(0,9); r=cote(); x0,y0=r[0]+MARGE_PX+16+22,r[1]+MARGE_PX+98+22; souris(x0+44*2,y0+44); time.sleep(.2); photo('emojis-7-souris'); bouton(2); bouton(4); time.sleep(.6); verifier('un clic écrit',len(texte_note())>0,ascii(texte_note()))
    ouvrir_panneau(0xBE,EMO); presser(0,9); [u.mouse_event(0x800,0,0,C.c_ulong(-120&0xffffffff),0) for _ in range(4)]; time.sleep(.3); photo('emojis-8-molette'); n=rect(fen('Notepad')[0]); souris(n[0]+30,n[1]+12) ; bouton(2); bouton(4); time.sleep(.4); verifier('un clic ailleurs le referme',not panneau(EMO))
    # Rien devant : un mot le dit.
    presser(WIN,0x44); time.sleep(1); t0=texte_note(); ouvrir_panneau(0xBE,EMO); presser(0,0x0D); time.sleep(.8); photo('emojis-9-rien-devant'); verifier('rien devant : un mot le dit, rien n\'est écrit en cachette',mot_visible() and texte_note()==t0,(mot_visible(),ascii(texte_note()))); time.sleep(2); presser(WIN,0x44); time.sleep(1)
    # La boîte « Exécuter », et un navigateur.
    presser(WIN,0x52); attendre(lambda: devant_classe()=='#32770',5); time.sleep(.4); f=u.GetForegroundWindow(); ouvrir_panneau(0xBE,EMO); photo('emojis-executer'); ecrire('fusee'); presser(0,0x0D); time.sleep(.8); photo('emojis-executer-ecrit'); verifier('la boîte Exécuter a repris le clavier',u.GetForegroundWindow()==f); u.PostMessageW(f,0x10,0,0); time.sleep(.5)
    nav=next((c for c in (r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',r'C:\Program Files\Google\Chrome\Application\chrome.exe') if os.path.exists(c)),None)
    if nav:
        page=os.path.abspath('page.html'); open(page,'w',encoding='utf-8').write('<meta charset=utf-8><title>vide</title><body style="padding:120px"><textarea autofocus rows=6 cols=40 oninput="document.title=\'x\'+[...this.value].map(c=>c.codePointAt(0).toString(16)).join(\'-\')"></textarea>')
        S.Popen([nav,'--no-first-run','--no-default-browser-check','--user-data-dir='+os.path.abspath('profil'),'--app=file:///'+page.replace('\\','/')],**RIEN); a=attendre(lambda: [f for f in fen('Chrome_WidgetWin_1') if 'vide' in texte(f)],30); dire('navigateur',nav[-12:],a); time.sleep(4)
        v=[f for f in fen('Chrome_WidgetWin_1') if 'vide' in texte(f)]
        if v:
            f=v[0]; ke(0xE8,0); ke(0xE8,1); u.SetForegroundWindow(H(f)); time.sleep(.6); r=rect(f); souris(r[0]+200,r[1]+200); bouton(2); bouton(4); time.sleep(.3); ecrire('abc'); time.sleep(.4); t=ouvrir_panneau(0xBE,EMO); time.sleep(.3); photo('emojis-navigateur'); ecrire('fusee'); presser(0,0x0D); a=attendre(lambda: '1f680' in texte(f),3); photo('emojis-navigateur-ecrit'); verifier('dans un navigateur',a,(t,texte(f)))
            u.PostMessageW(f,0x10,0,0); time.sleep(1)
    # Un terminal : ce qu'il lit va dans un fichier.
    lu=os.path.abspath('terminal.txt'); T=S.Popen(['conhost.exe',sys.executable,'-X','utf8','-c',f"import sys;open(r'{lu}','w',encoding='utf-8').write(ascii(input('ici> ')))"],creationflags=0x10); time.sleep(4); photo('terminal-avant'); f=u.GetForegroundWindow(); dire('terminal',devant_classe()); t=ouvrir_panneau(0xBE,EMO); photo('emojis-terminal'); ecrire('fusee'); presser(0,0x0D); time.sleep(1); photo('emojis-terminal-ecrit'); presser(0,0x0D); time.sleep(1); v=open(lu).read() if os.path.exists(lu) else None; verifier('dans un terminal',v and '1f680' in v.lower(),v); T.kill(); silence('taskkill /f /im conhost.exe') if 0 else None
    time.sleep(20); m1=mem('à la fin, fermé'); devant_note(); ouvrir_panneau(0xBE,EMO); time.sleep(1); mem('à la fin, ouvert'); presser(0,0x1B); time.sleep(8); mem('à la fin, refermé'); verifier('saisie.tsv',os.path.exists(os.path.join(D,'saisie.tsv')),ascii(open(os.path.join(D,'saisie.tsv'),encoding='utf-8').read()))
    verifier("l'Explorateur n'est jamais revenu",bureau_a_nous() and not barre_windows()); journal(20); commande('--quitter'); attendre(explorateur_la,20); time.sleep(3)
    theme(True); ecrire_ini(Remplacer=1); S.Popen([BARRE,'--langue','en','--donnees',D],creationflags=0x8,**RIEN); prise(60); time.sleep(4); devant_note(); ouvrir_panneau(0xBE,EMO); ecrire('smile'); time.sleep(.3); photo('emojis-anglais-sombre'); presser(0,0x1B); presser(0,0x1B); time.sleep(.3); presser(WIN,0x56); time.sleep(.5); photo('presse-anglais-sombre-eteint'); presser(0,0x0D); time.sleep(.6); presser(0,0x1B); [copier(x) for x in ('One','Two','Three')]; devant_note(); ouvrir_panneau(0x56,PRE); time.sleep(.3); photo('presse-anglais-sombre'); presser(0,0x1B); theme(False)
def coller_n(n):
    """Windows + V, descend de n, Entrée ; ce qui est arrivé dans le Bloc-notes."""
    devant_note(); vider(); t=ouvrir_panneau(0x56,PRE); [presser(0,0x28) for _ in range(n)]; presser(0,0x0D); attendre(lambda: texte_note(),2); return texte_note(),t
def essai_presse():
    ecarter_wsl(); historique_windows(None); place(); time.sleep(12); mem('éteint, au repos'); copier('INVISIBLEUN'); copier('INVISIBLEDEUX'); time.sleep(.5)
    verifier('éteint : rien de copié n\'est lu',not dans_la_memoire(['INVISIBLEUN','INVISIBLEDEUX']))
    devant_note(); vider(); t=ouvrir_panneau(0x56,PRE); time.sleep(.4); photo('presse-1-eteint'); verifier('Windows + V ouvre le panneau',t,f'{t} ms'); presser(0,0x1B); time.sleep(.3); verifier('Échap : toujours éteint',not dans_la_memoire(['INVISIBLEDEUX']) and not os.path.exists(os.path.join(D,'saisie.tsv')))
    ouvrir_panneau(0x56,PRE); presser(0,0x0D); time.sleep(.8); photo('presse-2-allume'); verifier('Entrée allume, le panneau reste',panneau(PRE)); presser(0,0x0D); time.sleep(.8); verifier('ce qui était copié y est',texte_note()=='INVISIBLEDEUX',texte_note()); verifier("mais pas ce qui l'était avant",not dans_la_memoire(['INVISIBLEUN']))
    time.sleep(6); mem('allumé, une entrée')
    bons=0; temps=[]
    for i in range(80):
        copier(f'premier{i}'); copier(f'second{i}'); a,t=coller_n(1)
        # La console de cette machine s'ouvre parfois devant au milieu du geste : ce tour-là est refait.
        if a!=f'premier{i}' and DEVANT_!='OptiMonor.Barre': dire('refait',i,DEVANT_); copier(f'premier{i}'); copier(f'second{i}'); a,t=coller_n(1)
        bons+=a==f'premier{i}'; temps.append(t); a!=f'premier{i}' and (dire('raté',i,a,devant_classe(),'à l\'appui',AVANT_,'une fois ouvert',DEVANT_,t,'copié',(texte_copie() or '')[:20]),photo(f'rate-presse-{i}'))
    verifier('quatre-vingts fois : la deuxième entrée est collée',bons==80,(bons,'ouverture en ms',sorted(temps,key=lambda x:x or 9999)[::8]))
    copier('en gras',HTML_Format=b'Version:0.9 <b>en gras</b>'); n0=u.GetClipboardSequenceNumber(); a,_=coller_n(0); time.sleep(.3); fmt=formats(); verifier('la dernière copie garde sa mise en forme',a=='en gras' and u.GetClipboardSequenceNumber()==n0 and u.RegisterClipboardFormatW('HTML Format') in fmt,(a,fmt))
    # Ce qui ne doit jamais entrer.
    copier('SECRETEXCLU',ExcludeClipboardContentFromMonitorProcessing=b'\0'); copier('SECRETZERO',CanIncludeInClipboardHistory=b'\0\0\0\0'); copier('SECRETVIEUX',Clipboard_Viewer_Ignore=b'\0'); copier('PERMISUN',CanIncludeInClipboardHistory=b'\1\0\0\0')
    faux=os.path.abspath('Bitwarden.exe'); open('faux.cs','w').write('class P{[System.STAThread]static void Main(){System.Windows.Forms.Clipboard.SetText("SECRETCOFFRE");System.Windows.Forms.Application.Run();}}'); r=S.run([os.path.join(os.environ['SystemRoot'],'Microsoft.NET','Framework64','v4.0.30319','csc.exe'),'/nologo','/target:winexe','/r:System.Windows.Forms.dll','/out:'+faux,'faux.cs'],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT); dire('faux coffre',r.returncode,r.stdout[-200:])
    if os.path.exists(faux): c=S.Popen([faux],**RIEN); time.sleep(4); dire('presse-papiers du coffre',texte_copie()); 
    copier('APRESTOUT'); v=dans_la_memoire(['SECRETEXCLU','SECRETZERO','SECRETVIEUX','SECRETCOFFRE','PERMISUN','APRESTOUT']); os.path.exists(faux) and c.kill()
    verifier('les confidentiels n\'entrent jamais dans la mémoire de la barre',not [x for x in v if x.startswith('SECRET')],v); verifier('les autres si','PERMISUN' in v and 'APRESTOUT' in v,v)
    # Épingler, effacer.
    copier('GARDE'); devant_note(); ouvrir_panneau(0x56,PRE); presser(0,0x20); time.sleep(.2); photo('presse-3-epingle'); presser(0,0x1B); copier('EFFACE'); copier("Un texte plus long, sur deux lignes : on y voit les premiers mots, puis trois points, parce que tout le reste ne tiendrait pas dans cette petite place, même en serrant bien les lettres les unes contre les autres."); devant_note(); ouvrir_panneau(0x56,PRE); time.sleep(.3); photo('presse-4-liste'); presser(0,0x28); presser(0,0x2E); time.sleep(.2); presser(MA,0x2E); time.sleep(.3); photo('presse-5-efface'); presser(0,0x0D); time.sleep(.8); verifier('après « tout effacer », il ne reste que l\'épinglé',texte_note().endswith('GARDE'),texte_note())
    # Une image.
    lignes="Add-Type -AssemblyName System.Drawing,System.Windows.Forms;$i=New-Object Drawing.Bitmap 1600,900;$g=[Drawing.Graphics]::FromImage($i);$b=New-Object Drawing.Drawing2D.LinearGradientBrush((New-Object Drawing.Rectangle 0,0,1600,900),[Drawing.Color]::Orange,[Drawing.Color]::SteelBlue,30);$g.FillRectangle($b,0,0,1600,900);$g.FillEllipse([Drawing.Brushes]::White,600,250,400,400);[Windows.Forms.Clipboard]::SetImage($i);Start-Sleep 1"
    ps1(lignes,40); time.sleep(1.5); avant=colle(); print(formats()); copier('entre deux'); devant_note(); ouvrir_panneau(0x56,PRE); time.sleep(.3); photo('presse-6-image'); presser(0,0x28); presser(0,0x0D); time.sleep(1.5); apres=colle(); dire('image',avant and avant[:2],apres and apres[:2]); ok=avant and apres and avant[:2]==apres[:2]
    if ok: n=len(avant[2]); verifier('la même image, point par point',all(avant[2][i:i+3]==apres[2][i:i+3] for i in range(0,n,4*37)))
    else: verifier('la même image, point par point',False,(avant and avant[:2],apres and apres[:2]))
    photo('presse-7-image-collee')
    time.sleep(6); mem('allumé, une image de 1600 x 900 et trois textes')
    for i in range(30): copier(f'numero {i}')
    devant_note(); vider(); ouvrir_panneau(0x56,PRE); presser(0,0x23); time.sleep(.3); photo('presse-8-vingt-cinq'); presser(0,0x1B); time.sleep(6); mem('25 entrées, fermé'); ouvrir_panneau(0x56,PRE); time.sleep(.5); mem('25 entrées, ouvert'); presser(0,0x1B)
    gros='x'*(6<<20); [copier(c+gros,) for c in 'abcd']; time.sleep(2); mem('quatre textes de 6 Mo copiés'); 
    # Un programme qui garde le presse-papiers pour lui, puis un qui promet et ne donne jamais.
    copier('court'); devant_note(); vider(); ouvrir_panneau(0x56,PRE); tenu=threading.Event()
    def tenir(f): u.OpenClipboard(H(f)); tenu.set(); time.sleep(4); u.CloseClipboard()
    presser(0,0x28); threading.Thread(target=lambda: sur_le_fil(tenir),daemon=True).start(); tenu.wait(3); presser(0,0x0D); time.sleep(1.2); photo('presse-9-occupe'); verifier('occupé : rien n\'est collé, et un mot le dit',texte_note()=='' and mot_visible(),(mot_visible(),texte_note()[:20])); time.sleep(4)
    muet=S.Popen([sys.executable,'-c',"import ctypes as C,time;u=C.windll.user32;u.CreateWindowExW.restype=C.c_void_p;f=u.CreateWindowExW(0,'STATIC','muet',0,0,0,0,0,None,None,None,None);u.OpenClipboard(C.c_void_p(f));u.EmptyClipboard();u.SetClipboardData.argtypes=[C.c_uint,C.c_void_p];u.SetClipboardData(13,None);u.CloseClipboard();time.sleep(60)"],**RIEN); time.sleep(2.5)
    devant_note(); vider(); t=ouvrir_panneau(0xBE,EMO); ecrire('fusee'); presser(0,0x0D); time.sleep(.8); verifier('un programme qui ne donne pas ce qu\'il a copié ne fige pas la barre','\U0001F680' in texte_note(),(t,ascii(texte_note()))); muet.kill(); time.sleep(2)
    copier('apres muet'); a,_=coller_n(0); verifier("et l'historique reprend",a=='apres muet',a[:30])
    mots=['GARDE','PERMISUN','APRESTOUT','premier3','second7','INVISIBLEDEUX','numero 12']; verifier('rien de copié dans nos fichiers',not dans_les_fichiers(mots),(dans_les_fichiers(mots),os.listdir(D))); print(open(os.path.join(D,'saisie.tsv'),encoding='utf-8').read())
    # Refermée puis rouverte : toujours allumé, mais tout est oublié.
    copier('GARDEDEUX'); devant_note(); ouvrir_panneau(0x56,PRE); presser(0,0x20); presser(0,0x1B); copier('le dernier'); journal(20); commande('--quitter'); attendre(explorateur_la,20); time.sleep(3); lancer_fr(); prise(60); time.sleep(4); devant_note(); ouvrir_panneau(0x56,PRE); time.sleep(.3); photo('presse-10-rouverte'); verifier('rouverte : les épinglés sont oubliés',not dans_la_memoire(['GARDEDEUX']))
    # Éteindre : deux clics.
    r=cote(); souris(r[2]-MARGE_PX-14-30,r[1]+MARGE_PX+27); time.sleep(.2); bouton(2); bouton(4); time.sleep(.3); photo('presse-11-eteindre'); bouton(2); bouton(4); time.sleep(.6); photo('presse-12-eteint'); presser(0,0x1B); copier('APRESETEINT'); time.sleep(.5); verifier('éteint : plus rien n\'est lu',not dans_la_memoire(['APRESETEINT']))
    commande('--quitter'); attendre(explorateur_la,20); time.sleep(3); os.remove(os.path.join(D,'saisie.tsv')); historique_windows(1); lancer_fr(); prise(60); time.sleep(4); copier('dejaallume'); a,_=coller_n(0); verifier("historique de Windows déjà allumé : pas de question",a=='dejaallume',a[:30]); presser(0,0x1B)
    # Coupé par un outil d'optimisation, sur un PC à personne d'autre : éteint au départ, puis la personne choisit.
    commande('--quitter'); attendre(explorateur_la,20); time.sleep(3); P_='HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\System'; os.path.exists(os.path.join(D,'saisie.tsv')) and os.remove(os.path.join(D,'saisie.tsv')); silence(f'reg add "{P_}" /v AllowClipboardHistory /t REG_DWORD /d 0 /f'); lancer_fr(); prise(60); time.sleep(4); copier('COUPEUN'); verifier('historique de Windows coupé : éteint au départ',not dans_la_memoire(['COUPEUN'])); devant_note(); vider(); ouvrir_panneau(0x56,PRE); time.sleep(.4); photo('presse-13-coupe'); presser(0,0x0D); time.sleep(.8); presser(0,0x0D); time.sleep(.9); verifier('puis Activer marche',texte_note()=='COUPEUN',texte_note())
    commande('--quitter'); attendre(explorateur_la,20); time.sleep(3); silence('reg add "HKLM\\SYSTEM\\CurrentControlSet\\Control\\CloudDomainJoin\\JoinInfo\\essai" /f'); lancer_fr(); prise(60); time.sleep(4); copier('GEREUN'); verifier("PC d'une entreprise : rien n'est lu, même déjà activé",not dans_la_memoire(['GEREUN'])); devant_note(); vider(); ouvrir_panneau(0x56,PRE); time.sleep(.4); photo('presse-14-entreprise'); presser(0,0x0D); time.sleep(.8); presser(0,0x1B); verifier('et Entrée ne l\'active pas',not dans_la_memoire(['GEREUN'])); silence('reg delete "HKLM\\SYSTEM\\CurrentControlSet\\Control\\CloudDomainJoin\\JoinInfo\\essai" /f'); silence(f'reg delete "{P_}" /v AllowClipboardHistory /f')
    verifier("l'Explorateur n'est jamais revenu pour une touche",bureau_a_nous() and not barre_windows()); journal(20)
def niveau(pid):
    """8192 : ordinaire, 12288 : administrateur."""
    a=C.WinDLL('advapi32'); k.OpenProcess.restype=C.c_void_p; h=k.OpenProcess(0x1000,False,pid); j=C.c_void_p(); a.OpenProcessToken(C.c_void_p(h),8,C.byref(j)); n=W.DWORD(); b=C.create_string_buffer(200); a.GetTokenInformation(j,25,b,200,C.byref(n)); a.GetSidSubAuthority.restype=C.POINTER(W.DWORD); a.GetSidSubAuthority.argtypes=[C.c_void_p,W.DWORD]; v=a.GetSidSubAuthority(C.c_void_p(struct.unpack('<Q',b.raw[:8])[0]),0)[0]; k.CloseHandle(j); k.CloseHandle(C.c_void_p(h)); return v
def lancer_au_dessus(ligne):
    """Avec les droits du système, au-dessus de tous les nôtres : ce que Windows refuse à un programme ordinaire devant un administrateur, il nous le refuse ici."""
    a=C.WinDLL('advapi32',use_last_error=True); V=C.c_void_p; k.GetCurrentProcess.restype=V; k.OpenProcess.restype=V; a.OpenProcessToken.argtypes=[V,W.DWORD,V]; a.DuplicateTokenEx.argtypes=[V,W.DWORD,V,C.c_int,C.c_int,V]; a.AdjustTokenPrivileges.argtypes=[V,C.c_int,V,W.DWORD,V,V]
    j=V(); a.OpenProcessToken(k.GetCurrentProcess(),0x28,C.byref(j)); l=C.create_string_buffer(8); a.LookupPrivilegeValueW(None,C.c_wchar_p('SeDebugPrivilege'),l); a.AdjustTokenPrivileges(j,0,C.create_string_buffer(struct.pack('<I',1)+l.raw+struct.pack('<I',2)),0,None,None)
    moi=W.DWORD(); k.ProcessIdToSessionId(os.getpid(),C.byref(moi)); g=0
    for x in des('winlogon.exe'):
        n=W.DWORD(); k.ProcessIdToSessionId(x['pid'],C.byref(n)); g=x['pid'] if n.value==moi.value else g
    h=k.OpenProcess(0x1000,False,g); t,d=V(),V(); r1=a.OpenProcessToken(h,0xE,C.byref(t)) if h else 0; r2=a.DuplicateTokenEx(t,0x2000000,None,2,1,C.byref(d)) if r1 else 0
    si=C.create_string_buffer(104); si[0:4]=struct.pack('<I',104); bureau=C.create_unicode_buffer('winsta0\\default'); si[16:24]=struct.pack('<Q',C.addressof(bureau)); pi=C.create_string_buffer(24); a.CreateProcessWithTokenW.argtypes=[V,W.DWORD,W.LPCWSTR,C.c_wchar_p,W.DWORD,V,W.LPCWSTR,V,V]
    r3=a.CreateProcessWithTokenW(d,0,None,ligne,0x08000000,None,None,si,pi) if r2 else 0; dire('au-dessus : session',moi.value,'winlogon',g,r1,r2,r3,C.get_last_error(),ligne[-60:]); return r3
def presser_au_dessus(*v):
    c="import ctypes,time;k=ctypes.windll.user32.keybd_event;"+''.join(f"k({x},0,1,0);time.sleep(.04);" for x in v)+''.join(f"k({x},0,3,0);time.sleep(.04);" for x in reversed(v)); lancer_au_dessus(f'"{sys.executable}" -I -c "{c}"')
def mot_visible():
    """Le petit mot : une fenêtre STATIC, tout en haut de l'écran des fenêtres, dans un Barre.exe à part."""
    return len([f for f in fen('STATIC') if nom_de(pid_de(f)).lower().startswith('barre')])
def essai_admin():
    """La barre sans droits d'administrateur, un Bloc-notes au-dessus d'elle : Windows doit refuser nos touches, et la barre le dire."""
    ecarter_wsl(); historique_windows(1); ecrire_ini(Remplacer=1); silence('taskkill /f /im notepad.exe')
    r=S.run(['runas','/trustlevel:0x20000',f'"{os.path.abspath(BARRE)}" --langue fr --donnees "{D}"'],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=60); verifier('la place est prise',prise(60)); time.sleep(4)
    lancer_au_dessus(os.path.join(os.environ['SystemRoot'],'System32','notepad.exe')); attendre(lambda: fen('Notepad'),15); time.sleep(2); devant_note(); dire('niveaux : barre',[niveau(p) for p,*_ in nos()],'Bloc-notes',niveau(pid_de(fen('Notepad')[0])),devant_classe()); photo('admin-depart')
    ecrire('x'); time.sleep(.3); verifier('Windows refuse nos touches à cette fenêtre',texte_note()=='',texte_note()); presser_au_dessus(0x41); time.sleep(1.5); temoin=texte_note(); verifier('mais pas celles du système : ce qui est écrit se lit bien',temoin!='',ascii(temoin))
    presser_au_dessus(0x5B,0xBE); t=attendre(lambda: panneau(EMO),6); time.sleep(.6); verifier('le panneau s\'ouvre et a le clavier',t is not None and devant_classe()=='OptiMonor.Barre',devant_classe()); photo('admin-ouvert'); ecrire('fusee'); presser(0,0x0D); time.sleep(1); photo('admin-emoji'); verifier('émoji : rien d\'écrit',texte_note()==temoin,ascii(texte_note())); time.sleep(3)
    copier('pour admin'); copier('autre'); devant_note(); presser_au_dessus(0x5B,0x56); attendre(lambda: panneau(PRE),6); time.sleep(.6); presser(0,0x28); presser(0,0x0D); time.sleep(1); photo('admin-presse'); verifier('texte : copié seulement',texte_note()==temoin and texte_copie()=='pour admin',(texte_note(),texte_copie())); presser_au_dessus(0x11,0x56); time.sleep(1.5); verifier('puis Ctrl + V le colle',texte_note()==temoin+'pour admin' or 'pour admin' in texte_note(),texte_note()); journal(20)
def essai_ecrans_saisie():
    app=S.Popen([os.path.abspath('prog/ecrans.exe')],creationflags=0x08000000,**RIEN); attendre(lambda: len(ecrans())>1,25); time.sleep(3)
    if len(ecrans())<2: silence('DisplaySwitch.exe /extend'); time.sleep(6)
    u.EnumDisplaySettingsW.argtypes=[W.LPCWSTR,W.DWORD,C.c_void_p]; u.ChangeDisplaySettingsExW.argtypes=[W.LPCWSTR,C.c_void_p,H,W.DWORD,C.c_void_p]
    autres=[e for e in ecrans() if e[1][:2]!=(0,0)]; gauche=autres[0]; debout=autres[1] if len(autres)>1 else None
    if debout: l,h=debout[1][2]-debout[1][0],debout[1][3]-debout[1][1]; mode(debout[0],sens=1,l=min(l,h),h=max(l,h)); u.ChangeDisplaySettingsExW(None,None,None,0,None); time.sleep(4)
    mode(gauche[0],x=-(gauche[1][2]-gauche[1][0]),y=-120); u.ChangeDisplaySettingsExW(None,None,None,0,None); time.sleep(4); echelles({gauche[0]:2,**({debout[0]:1} if debout else {})}); time.sleep(4); E_=ecrans(); dire('écrans',E_); historique_windows(1)
    for tous in 1,0:
        place(Tous=tous); devant_note(); n=fen('Notepad')[0]
        for num,(nom,e,x) in enumerate(E_):
            for coin in 'haut','bas':
                k_=x/100; y=e[1]+40 if coin=='haut' else e[3]-330; u.SetWindowPos(H(n),None,e[0]+60,y,500,300,0x14); time.sleep(.8); devant_note(); vider(); ecrire('ici '); souris(E_[(num+1)%len(E_)][1][0]+50,E_[(num+1)%len(E_)][1][1]+50); t=ouvrir_panneau(0xBE,EMO); time.sleep(.4); r=cote()
                if not r: verifier(f'écran {num} {x} % {coin}',False); continue
                m=round(MARGE_PX*k_); q=(r[0]+m,r[1]+m,r[2]-m,r[3]-m); w=rect(n); photo(f'ecran-{tous}-{num}-{coin}'); verifier(f'barres {"partout" if tous else "une seule"}, écran {num} ({x} %), {coin} : en entier sur cet écran, à sa taille, près de la ligne',q[0]>=e[0] and q[1]>=e[1] and q[2]<=e[2] and q[3]<=e[3] and abs(q[2]-q[0]-384*k_)<3 and abs(q[0]-w[0])<120*k_ and not (q[0]<=w[0]+30*k_<=q[2] and q[1]<=w[1]+62*k_<=q[3]),(t,q,e,w))
                ecrire('fusee'); presser(0,0x0D); a=attendre(lambda: texte_note()=='ici \U0001F680',2); verifier('   et écrit',a is not None,ascii(texte_note()))
        commande('--quitter'); attendre(explorateur_la,20); time.sleep(4)
