"""Ce que l'Explorateur fait en coulisses : mesuré avec lui, puis sans lui, notre barre à sa place. Machines de GitHub seulement."""
from base import *
import json
ICI=os.path.dirname(os.path.abspath(__file__))
class US(C.Structure): _fields_=[('l',C.c_ushort),('m',C.c_ushort),('b',C.c_void_p)]
class OA(C.Structure): _fields_=[('l',C.c_ulong),('r',C.c_void_p),('n',C.c_void_p),('a',C.c_ulong),('s',C.c_void_p),('q',C.c_void_p)]
def objets(chemin):
    b=C.create_unicode_buffer(chemin); s=US(len(chemin)*2,len(chemin)*2+2,C.cast(b,C.c_void_p)); a=OA(C.sizeof(OA),None,C.addressof(s),0x40,None,None); h=C.c_void_p()
    if nt.NtOpenDirectoryObject(C.byref(h),1,C.byref(a)): return {}
    v={}; i=C.c_ulong(0); t=C.create_string_buffer(1<<16); z=C.c_ulong(); nt.NtQueryDirectoryObject.argtypes=[C.c_void_p,C.c_void_p,C.c_ulong,C.c_ubyte,C.c_ubyte,C.c_void_p,C.c_void_p]; premier=1
    while nt.NtQueryDirectoryObject(h,t,1<<16,1,premier,C.byref(i),C.byref(z)) in(0,0x105):
        premier=0; e=C.cast(t,C.POINTER(US)); v[C.wstring_at(e[0].b,e[0].l//2)]=C.wstring_at(e[1].b,e[1].l//2)
    k.CloseHandle(h); return v
import re
def net_nom(n): return re.sub(r'\{?[0-9a-fA-F]{8}-[0-9a-fA-F-]{20,}\}?','{…}',re.sub(r'(?<![A-Za-z])(0x)?[0-9a-fA-F]{3,}(?![A-Za-z])','#',n))
def instant():
    P=processus(); N={x['pid']:x['nom'] for x in P}; s=next(x['ses'] for x in P if x['pid']==os.getpid()); F=[]
    v=fenetres(False); f=None
    while True:
        f=u.FindWindowExW(H(-3),f,None,None)
        if not f or len(v)>6000: break
        v.append(f)
    for f in v: F.append((N.get(pid_de(f),'?'),classe(f),texte(f)[:40]))
    pr={}
    for x in P:
        if x['ses']==s: pr[x['nom']]=pr.get(x['nom'],0)+1
    obj={net_nom(n)+' : '+t for c in (rf'\Sessions\{s}\BaseNamedObjects',r'\RPC Control',rf'\Sessions\{s}\AppContainerNamedObjects') for n,t in objets(c).items()}
    return dict(programmes=pr,fenetres=F,objets=obj)
def modules():
    p=des('explorer.exe'); return p and ps1(f"(Get-Process -Id {p[0]['pid']}).Modules | % {{$_.ModuleName.ToLower()}} | sort -Unique",60).split()
def comparer(a,b):
    titre('Présent avec l\'Explorateur, absent sans lui')
    dire('programmes partis',{n:c for n,c in a['programmes'].items() if n not in b['programmes']}); dire('programmes venus',{n:c for n,c in b['programmes'].items() if n not in a['programmes']})
    fa={(x[0],net_nom(x[1])) for x in a['fenetres']}; fb={(x[0],net_nom(x[1])) for x in b['fenetres']}; cb={x[1] for x in fb}
    print('   fenêtres parties (celles dont la classe n\'existe plus nulle part) :'); [print('      ',*x) for x in sorted(fa-fb) if x[1] not in cb]
    print('   fenêtres venues :'); [print('      ',*x) for x in sorted(fb-fa)]
    print('   objets nommés partis :',len(a['objets']-b['objets'])); [print('      ',x) for x in sorted(a['objets']-b['objets'])]
def sonde(nom,phase,s=75):
    if nom=='place32': s=280
    r=os.path.abspath(f'rep-{nom}.json'); os.path.exists(r) and os.remove(r); avant={x['pid'] for x in des('explorer.exe')}; d=time.time()
    p=S.Popen([sys.executable,'-u',os.path.join(ICI,'sondes.py'),SORTIE,nom,r],env={**os.environ,'PHASE':phase},**RIEN)
    try: p.wait(s)
    except S.TimeoutExpired: silence(f'taskkill /f /t /pid {p.pid}'); return dict(ok=False,erreur='figé'),round(time.time()-d,1)
    try: q=json.load(open(r,encoding='utf-8'))
    except OSError: q=dict(ok=False,erreur='sans réponse')
    n=[x['pid'] for x in des('explorer.exe') if x['pid'] not in avant]
    if n: q['explorateurs_venus']=len(n)
    return q,round(time.time()-d,1)
SONDES='''lien_nous lien_cmd lien_explorer lien_rundll mailto reglages dossier_execute dossier_explorer dossier_select dossier_shell dossier_montrer fichier_associe ouvrir_avec ouvrir_avec_rundll proprietes magasin panneau executer sans_droits fenetres_shell shell_tout_reduire dde virtuels fond_ecran serveurs changements boite_ouvrir boite_enregistrer copie corbeille tache clignote ancrage clavier_tactile economiseur iso recents'''.split()
def en_attente(s=80): t=attendre(lambda: bureau_a_nous() and not barre_windows(),s); time.sleep(2); return t
def tour(phase,noms):
    titre('Sondes, '+phase); R={}
    for n in noms:
        if phase=='sans' and not bureau_a_nous(): dire('   la place nous revient en',en_attente())
        q,t=sonde(n,phase); R[n]=q; dire(f'{"oui" if q.pop("ok",False) else "NON":4}{n:22}{t:6} s',json.dumps(q,ensure_ascii=False)[:1200]); q['ok']=None
        if phase=='sans' and not bureau_a_nous(): dire('   L\'EXPLORATEUR EST REVENU'); 
        silence('taskkill /im SystemSettings.exe /f'); fermer(fen('CabinetWClass')); time.sleep(.5)
    return R
def place(**k_): fermer(fen('CabinetWClass')); attendre(lambda: not fen('CabinetWClass'),10); time.sleep(1); dire('dossiers encore ouverts',[(texte(f),rect(f)) for f in fen('CabinetWClass')]) if fen('CabinetWClass') else None; ecrire_ini(Remplacer=1,**k_); S.Popen([BARRE,'--langue','fr','--donnees',D],creationflags=0x8,**RIEN); t=prise(60); verifier('la place est prise',t,t); time.sleep(5); t or (journal(30),photo('refus')); return t
silence('reg add "HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\OOBE" /v DisablePrivacyExperience /t REG_DWORD /d 1 /f')
silence('reg add "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge" /v HideFirstRunExperience /t REG_DWORD /d 1 /f')
silence('reg add "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement" /v ScoobeSystemSettingEnabled /t REG_DWORD /d 0 /f')
silence('taskkill /im WWAHost.exe /f')
dire(ps1("(Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion') | Select-Object ProductName,DisplayVersion,CurrentBuild,UBR | Format-List")); fond()

if ETAPE=='instantanes':
    time.sleep(5); a=instant(); m=modules(); print('   modules de l\'Explorateur :',' '.join(m or [])); place(); time.sleep(10); b=instant(); comparer(a,b); json.dump([{k_:sorted(map(str,v)) for k_,v in x.items()} for x in (a,b)],open(os.path.join(SORTIE,'instantanes.json'),'w',encoding='utf-8'),ensure_ascii=False,indent=0)
    for n in ('classes',): q,t=sonde(n,'sans',120); sans={c:x for c,x in q.get('donnees',[])}; dire('classes sans',q.get('essayees'),q.get('erreur'))
    commande('--rendre'); commande('--quitter'); attendre(explorateur_la,30); time.sleep(8); q,t=sonde('classes','avec',120); avec={c:x for c,x in q.get('donnees',[])}; dire('classes avec',q.get('essayees'),q.get('erreur'))
    print('   serveurs COM perdus :'); [print('      ',c,x) for c,x in sorted(avec.items()) if c not in sans]; print('   serveurs COM neufs :'); [print('      ',c,x) for c,x in sorted(sans.items()) if c not in avec]
if ETAPE.startswith('sondes'):
    n=int(ETAPE[6:] or 0); noms=SONDES[n::3]; a=tour('avec',noms); place(); photo('place'); b=tour('sans',noms); journal(30)
if ETAPE=='services':
    def etat():
        P=processus(); return sum(x['privee'] for x in P)//1024
    C_=[l.split('|') for l in '''35CEC8A3-2BE6-11D2-8773-92E220524153|stobject (icônes système)
68ddbb56-9d1d-4fd9-89c5-c0da2a625392|stobject arrêt inattendu
3BF043EF-A974-49B3-8322-B853CF1E5EC5|SndVolSSO
F08C5AC2-E722-4116-ADB7-CE41B527994B|bthprops
AAA288BA-9A4C-45B0-95D7-94D524869DB5|wpdshserviceobj
900c0763-5cad-4a34-bc1f-40cd513679d5|hcproviders UAC
F56F6FDD-AA9D-4618-A949-C1B91AF43B1A|Actioncenter
F20487CC-FC04-4B1E-863F-D9801796130B|SyncCenter
566296fe-e0e8-475f-ba9c-a31ad31620b1|dxp
DA67B8AD-E81B-4c70-9B91-B417B5E33527|srchadmin
C51F0A6B-2A63-4cf4-8938-24404EAEF422|cscui
EF4D1E1A-1C87-4AA8-8934-E68E4367468D|shdocvw
7849596a-48ea-486e-8937-a2a3009f31a9|PostBootReminder
fbeb8a05-beee-4442-804e-409d6c4515e9|gravure CD
003e0278-eca8-4bb8-a256-3689ca1c2600|Published Items
578480AA-1B1C-4343-AABD-62C0A273DCB5|CloudStore
78DE489B-7931-4f14-83B4-C56D38AC9FFA|FileExplorer.Common
811F592B-CDE7-4ca4-A6D4-7BB3F60AD8FB|windows.storage
4DC9C264-730E-4CF6-8374-70F079E4F82B|pwsso
ff363bfe-4941-4179-a81c-f3f1ca72d820|hgcpl'''.split('\n')]
    dire(ps1(r"Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\ShellServiceObjects' | % PSChildName; '---'; Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\ImmersiveShell' -Recurse -Depth 1 | % PSPath | select -First 60"))
    place(); avant=set()
    for c,n in C_:
        a=fenetres(False); P0={x['pid'] for x in processus()}; f=os.path.abspath('service.txt'); p=S.Popen([sys.executable,'-u',os.path.join(ICI,'service.py'),SORTIE,'{'+c+'}','9'],stdin=S.DEVNULL,stdout=open(f,'w'),stderr=S.STDOUT); time.sleep(7)
        Q=processus(); mien=[x for x in Q if x['pid']==p.pid]; L=[(classe(f_),texte(f_)[:40],rect(f_) if u.IsWindowVisible(f_) else '') for f_ in fenetres(False) if f_ not in a and pid_de(f_)==p.pid and classe(f_) not in('IME','MSCTFIME UI')]; ne=sorted({x['nom'] for x in Q if x['pid'] not in P0}-{'python.exe','conhost.exe'}); photo('service-'+n.split()[0]) if n.startswith(('stob','SndV','hcp','Act','bth')) else None
        try: code=p.wait(8)
        except S.TimeoutExpired: p.kill(); code='figé'
        dire(f'{n:28}',' / '.join(open(f).read().split('\n'))[:200],'| code',code,'| mémoire Ko',[(x['privee'],x['fils']) for x in mien],'| fenêtres',L,'| programmes',ne)
    dire('icônes connues de la barre'); journal(30)
if ETAPE=='run':
    R=r'HKCU\Software\Microsoft\Windows\CurrentVersion\Run'; T=os.path.abspath('departs.txt'); I=os.path.abspath('marque.py'); open(I,'w').write(f'import time,sys;open(r"{T}","a").write(sys.argv[1]+" %.1f\\n"%time.time())')
    for i in range(6): silence(f'reg add {R} /v essai{i} /d "\\"{sys.executable}\\" \\"{I}\\" run{i}" /f')
    ST=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Start Menu\Programs\Startup'); os.makedirs(ST,exist_ok=True); open(os.path.join(ST,'essai.cmd'),'w').write(f'@"{sys.executable}" "{I}" dossier\n')
    dire(ps1(r"Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo' -Recurse | % { $_.Name; $_ | Get-ItemProperty | Out-String }"))
    for cas in ('normal','une marque'):
        os.path.exists(T) and os.remove(T); silence('taskkill /im explorer.exe /f'); time.sleep(2); [silence(f'taskkill /pid {x["pid"]} /f') for x in des('explorer.exe')]
        ps1(r"Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo' -Recurse -Force" if cas!='normal' else "1"); d=time.time(); S.Popen([r'C:\Windows\explorer.exe'],**RIEN); attendre(explorateur_la,30); dire(cas,'Explorateur là en',round(time.time()-d,1)); time.sleep(75)
        dire(cas,[(a,round(float(b)-d,1)) for a,b in (l.split() for l in open(T))] if os.path.exists(T) else 'aucun départ'); dire(ps1(r"Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo' -Recurse | % { $_.Name; $_.Property }"))
def poser(noms,phase): return tour(phase,noms)
if ETAPE=='mesures':
    N_='annonces dossier_ouvert transferts'.split()
    poser(N_,'avec'); place(); photo('place'); poser(['tache']+N_,'sans'); journal(30)
    titre('Le retour de l\'Explorateur'); commande('--rendre'); dire('revenu en',attendre(explorateur_la,40)); time.sleep(8); dire('programmes',{x['nom']:x['pid'] for x in processus() if x['nom'] in('explorer.exe','Barre.exe')}); poser(['annonces','dossier_ouvert'],'après'); commande('--quitter')
if ETAPE=='marques':
    R=r'HKCU\Software\Microsoft\Windows\CurrentVersion\Run'; T=os.path.abspath('departs.txt'); I=os.path.abspath('marque.py'); open(I,'w').write(f'import time,sys;open(r"{T}","a").write(sys.argv[1]+" %.1f\\n"%time.time())')
    silence(f'reg add {R} /v essai /d "\\"{sys.executable}\\" \\"{I}\\" run" /f'); ST=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Start Menu\Programs\Startup'); os.makedirs(ST,exist_ok=True); open(os.path.join(ST,'essai.cmd'),'w').write(f'@"{sys.executable}" "{I}" dossier\n')
    M=r"Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo' -Recurse | % { $_.PSChildName } | sort -unique"; lire=lambda: open(T).read().split('\n') if os.path.exists(T) else []
    for cas in('marques là','marques absentes'):
        os.path.exists(T) and os.remove(T)
        if cas=='marques absentes': ps1(r"Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo' -Recurse | ? { $_.PSChildName -like '*HasBeenRun' } | Remove-Item -Force")
        dire(cas,ps1(M).split()); place(); dire('à la prise',lire()); commande('--rendre'); dire('revenu en',attendre(explorateur_la,40)); time.sleep(45); dire('après le retour',lire(),ps1(M).split()); commande('--quitter'); time.sleep(3); journal(12)
if ETAPE=='runtime':
    E=r'C:\Windows\System32\ShellAppRuntime.exe'; dire('présent',os.path.exists(E),ps1(f"(Get-Item '{E}' -ErrorAction SilentlyContinue).VersionInfo.FileVersion"))
    a=instant(); mem=lambda: sum(x['privee'] for x in processus())//1024//1024
    place(); time.sleep(5); poser(['serveurs','reglages'],'sans'); u.GetTaskmanWindow.restype=H
    qui_=lambda f: (classe(f),nom_de(pid_de(f))) if f else None
    if os.path.exists(E) and bureau_a_nous():
        m0=mem(); dire('mémoire de tout (Mo)',m0,'bureau',qui_(u.GetShellWindow()),'touche Windows',qui_(u.GetTaskmanWindow())); d=time.time(); p=S.Popen([E],**RIEN)
        for s in(3,10,20):
            time.sleep(max(0,s-(time.time()-d))); dire(f'après {s} s : vit',p.poll() is None,'code',p.poll(),'| mémoire de tout',mem(),'| les siens',[(x['nom'],x['privee']//1024//1024) for x in processus() if x['pid']==p.pid],'| bureau',qui_(u.GetShellWindow()),'| touche',qui_(u.GetTaskmanWindow()),'| devant',qui_(u.GetForegroundWindow()))
        photo('runtime'); 
        for n in('reglages','magasin','serveurs','changements','virtuels'): q,t=sonde(n,'runtime'); dire(n,t,json.dumps(q,ensure_ascii=False)[:900])
        photo('runtime-apres'); b=instant(); dire('programmes venus',{n:c for n,c in b['programmes'].items() if n not in a['programmes']}); dire('mémoire de tout',mem()); p.kill(); time.sleep(3); dire('arrêté : bureau',qui_(u.GetShellWindow()),'touche',qui_(u.GetTaskmanWindow()),'mémoire',mem()); poser(['reglages'],'sans')
    commande('--rendre'); dire('revenu en',attendre(explorateur_la,40)); time.sleep(5); poser(['reglages'],'avec'); commande('--quitter'); journal(30)
if ETAPE=='moment':
    # À la première ouverture de session : quand les marques arrivent-elles, par rapport aux programmes du démarrage ?
    R=r'HKCU\Software\Microsoft\Windows\CurrentVersion\Run'; T=os.path.abspath('departs.txt'); I=os.path.abspath('marque.py'); open(I,'w').write(f'import time,sys;open(r"{T}","a").write(sys.argv[1]+" %.2f\\n"%time.time())')
    for i in range(12): silence(f'reg add {R} /v essai{i:02} /d "\\"{sys.executable}\\" \\"{I}\\" run{i}" /f')
    ST=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Start Menu\Programs\Startup'); os.makedirs(ST,exist_ok=True); [open(os.path.join(ST,f'essai{n}.cmd'),'w').write(f'@"{sys.executable}" "{I}" dossier{n}\n') for n in range(3)]
    import winreg
    def marques():
        v=[]; b=r'Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo'
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER,b) as c:
                for n in range(20):
                    try: s_=winreg.EnumKey(c,n)
                    except OSError: break
                    with winreg.OpenKey(c,s_) as d:
                        for m in range(60):
                            try: v.append(winreg.EnumKey(d,m))
                            except OSError: break
        except OSError: pass
        return set(v)
    for cas in('laissé finir','fermé à la marque RunStuff','fermé au milieu'):
        silence('taskkill /im explorer.exe /f'); time.sleep(2); [silence(f'taskkill /pid {x["pid"]} /f') for x in des('explorer.exe')]; os.path.exists(T) and os.remove(T)
        ps1(r"Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo' -Recurse -Force"); d=time.time(); S.Popen([r'C:\Windows\explorer.exe'],**RIEN); vues={}; ferme=None
        while time.time()-d<45:
            for m in marques(): vues.setdefault(m,round(time.time()-d,2))
            lus=[l.split() for l in open(T)] if os.path.exists(T) else []
            if not ferme and (cas=='fermé à la marque RunStuff' and 'RunStuffHasBeenRun' in vues or cas=='fermé au milieu' and len(lus)>=4): ferme=round(time.time()-d,2); silence('taskkill /im explorer.exe /f')
            time.sleep(.04)
        lire=lambda: [(a,round(float(b)-d,2)) for a,b in (l.split() for l in open(T))] if os.path.exists(T) else []
        dire(cas,'| fermé à',ferme,'| marques',{m:t for m,t in vues.items() if 'Has' in m or 'Tasks' in m},'| partis',lire())
        if ferme: explorateur_la() or S.Popen([r'C:\Windows\explorer.exe'],**RIEN); time.sleep(40); dire('   après le retour',lire())
if ETAPE=='refus':
    # Un dossier ouvert puis fermé avec l'Explorateur : pourquoi garde-t-il ensuite sa place ?
    def tout():
        N={x['pid']:x['nom'] for x in processus()}
        for f in fenetres():
            if N.get(pid_de(f),'').lower()=='explorer.exe': print('     ',classe(f),repr(texte(f)[:40]),rect(f),'masquée' if masquee(f) else '',pid_de(f))
    poser(['dossier_ouvert'],'avec'); time.sleep(3); tout(); place(); tout(); photo('refus')
    if not bureau_a_nous(): time.sleep(60); dire('après une minute',bureau_a_nous()); tout(); journal(30)
    commande('--rendre'); commande('--quitter')
if ETAPE=='poids':
    AVANT=os.path.abspath('prog/avant.exe'); APRES=BARRE; V={}
    def releve_nos():
        P=processus(); n=[x for x in P if x['nom'] in('Barre.exe','avant.exe')]; r=[x for x in P if x['nom'].lower()=='rundll32.exe']
        return sum(x['privee'] for x in n)/1024,sum(x['privee'] for x in r)/1024,len(n)
    def temps():
        s_=0; k.GetProcessTimes.argtypes=[C.c_void_p]+[C.c_void_p]*4
        for x in processus():
            if x['nom'] in('Barre.exe','avant.exe'):
                h=k.OpenProcess(0x1000,False,x['pid']); t=[C.c_ulonglong() for _ in range(4)]; k.GetProcessTimes(h,*[C.byref(y) for y in t]); k.CloseHandle(h); s_+=(t[2].value+t[3].value)/1e7
        return s_
    time.sleep(100)
    for tour_ in range(3):
        for nom,exe in (('avant',AVANT),('après',APRES)):
            BARRE=exe; fermer(fen('CabinetWClass')); place(); time.sleep(45); a=temps(); m=[]
            for _ in range(6): time.sleep(10); m.append(releve_nos())
            c=(temps()-a)/60*100; m.sort(); V.setdefault(nom,[]).append((round(m[3][0],1),round(m[3][1],1),round(c,2))); dire(nom,'privée Mo, rundll32 Mo, processeur % :',V[nom][-1],m[3][2],'programmes'); commande('--rendre'); attendre(explorateur_la,40); commande('--quitter'); time.sleep(8)
    dire('RESUME',{n:[sorted(x[i_] for x in v)[1] for i_ in range(3)] for n,v in V.items()})
titre('BILAN '+ETAPE); print(sum(x[0] for x in BILAN),'réussis,',sum(not x[0] for x in BILAN),'ratés'); [print('   raté :',x[1]) for x in BILAN if not x[0]]
os._exit(1 if ETAPE=='controle' and any(not x[0] for x in BILAN) else 0)
