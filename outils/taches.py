"""Le Gestionnaire des tâches, essayé pour de vrai. Machines de GitHub seulement."""
import sys; LOT=sys.argv[2]
from commun import *
import shutil, statistics, threading
R=os.getcwd(); PROG=os.path.join(R,'prog'); T=os.path.join(PROG,'Taches.exe'); PF=r'C:\Program Files\Opti Monor\Gestionnaire'
CLE=r'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe'
RATES=[]
def verifier(quoi,ok,plus=''):
    dire('OK   ' if ok else 'ECHEC',quoi,plus if plus!='' else '')
    if not ok: RATES.append(quoi)
def lancer(*a,t=60):
    f=os.path.join(SORTIE,'dit.txt')
    with open(f,'wb') as g: p=S.Popen(list(a),stdin=S.DEVNULL,stdout=g,stderr=g)
    try: c=p.wait(t)
    except S.TimeoutExpired: p.kill(); c='trop long'
    return c,open(f,encoding='utf-8',errors='replace').read().strip()
def cle():
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,CLE) as c:
            d={}
            for i in range(99):
                try: n,v,_=winreg.EnumValue(c,i); d[n]=v
                except OSError: return d
    except OSError: return None
def poser(v):
    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE,CLE) as c: winreg.SetValueEx(c,'Debugger',0,1,v)
def oter():
    try: winreg.DeleteKey(winreg.HKEY_LOCAL_MACHINE,CLE)
    except OSError: pass
def vider():
    # Le relais d'abord : il ouvrirait celui de Windows en voyant le nôtre tomber.
    for n in ('Taches-relais.exe','Taches.exe','Taskmgr.exe'): S.run(['taskkill','/im',n,'/f'],stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL)
    attendre(lambda:not des('Taskmgr.exe') and not des('Taches.exe') and not des('Taches-relais.exe'),8)
def visible(nom):
    p={x['pid'] for x in des(nom)}
    return [f for f in fenetres() if pid_de(f) in p and rect(f)[2]-rect(f)[0]>200 and classe(f) not in('MSCTFIME UI','IME')]
def sorte(quoi,s=14):
    """Qui s'ouvre : le nôtre, celui de Windows, ou personne ; et en combien de temps."""
    d=time.time(); quoi()
    while time.time()-d<s:
        for n in ('Taches.exe','Taskmgr.exe'):
            if visible(n): return n,round(time.time()-d,2)
        time.sleep(.02)
    return None,s
def ouvre(f,mots=''): return lambda: C.windll.shell32.ShellExecuteW(None,None,f,mots or None,None,1)
def options():
    r=[]
    for n in ('Taches.exe','Taches-relais.exe'):
        try:
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,CLE[:-11]+n) as c: r.append(n)
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,CLE[:-11]+n+'\\PerfOptions') as c: r.append(winreg.QueryValueEx(c,'CpuPriorityClass')[0])
        except OSError: pass
    return r
def ligne_de(nom):
    return ps1(f"(Get-CimInstance Win32_Process -Filter \"Name='{nom}'\").CommandLine")
def touches(*v):
    for x in v: u.keybd_event(x,0,0,0); time.sleep(.03)
    for x in reversed(v): u.keybd_event(x,0,2,0); time.sleep(.03)

def place():
    titre('Avant'); dire('Windows',ps1('(Get-CimInstance Win32_OperatingSystem).Caption + " " + [Environment]::OSVersion.Version')); dire('administrateur',C.windll.shell32.IsUserAnAdmin(),'| clé',cle())
    c,s=lancer(T,'--etat','--langue','fr'); verifier('--etat : celui de Windows',c==1,(c,s))
    n,t=sorte(ouvre('taskmgr.exe')); dire('sans nous',n,t); vider()
    titre('Un autre programme tient la place')
    poser('"C:\\Windows\\System32\\notepad.exe" /x'); c,s=lancer(T,'--installer','--langue','fr'); verifier('refus, valeur intacte',c==10 and cle()=={'Debugger':'"C:\\Windows\\System32\\notepad.exe" /x'} and not os.path.exists(PF),(c,s,cle()))
    verifier('--etat : un autre',lancer(T,'--etat')[0]==2); c,_=lancer(T,'--retirer'); verifier('--retirer ne touche pas celui d\'un autre',cle()=={'Debugger':'"C:\\Windows\\System32\\notepad.exe" /x'},(c,cle())); oter()
    titre('Installer'); os.makedirs('Dossier à moi/Opti Monor/Application/Lanceur'); L=os.path.abspath('Dossier à moi/Opti Monor/Application/Lanceur')
    for f in ('Taches.exe','Taches-relais.exe'): shutil.copy(os.path.join(PROG,f),L)
    E=os.path.join(L,'Taches.exe'); c,s=lancer(E,'--installer','--langue','fr'); verifier('--installer',c==0 and lancer(E,'--etat')[0]==0,(c,s,cle())); dire(os.listdir(PF)); dire(ps1(f"(Get-Acl '{PF}\\Taches.exe').Access | % {{ $_.IdentityReference.Value + ' ' + $_.FileSystemRights }}"))
    for nom,q in [('ouvert comme depuis le menu Démarrer',ouvre('taskmgr.exe')),('par LaunchTM, comme Ctrl + Alt + Suppr',ouvre('LaunchTM.exe')),('Ctrl + Maj + Échap',lambda:touches(0x11,0x10,0x1B)),('par une ligne de commande',lambda:S.Popen('cmd /c start taskmgr',stdin=S.DEVNULL))]:
        n,t=sorte(q); time.sleep(1.2); verifier(nom,n=='Taches.exe' and not des('Taskmgr.exe'),(n,f'{t} s')); 
        if 'Échap' in nom: photo('ctrl-maj-echap'); dire(ligne_de('Taches.exe'))
        verifier('   le relais s\'en va',attendre(lambda:not des('Taches-relais.exe'),9) is not None)
        if nom.startswith('par une'):
            a=des('Taches.exe')[0]['pid']; ouvre('taskmgr.exe')(); time.sleep(3); verifier('une seule fenêtre à la fois',[x['pid'] for x in des('Taches.exe')]==[a] and len(visible('Taches.exe'))==1)
            f=visible('Taches.exe')[0]; u.ShowWindow(f,6); time.sleep(.5); ouvre('taskmgr.exe')(); time.sleep(1.5); verifier('elle revient devant',not u.IsIconic(f) and u.GetForegroundWindow()==f)
        c,_=lancer(E,'--quitter'); verifier('   --quitter',c==0 and not des('Taches.exe'),c); vider()
    n,t=sorte(ouvre('taskmgr.exe','/7 /startup')); verifier('/startup mène à la page Démarrage','--page demarrage' in ligne_de('Taches.exe').replace('"',''),ligne_de('Taches.exe')); time.sleep(1); photo('demarrage'); vider()
    verifier('réglages chez Opti Monor',os.path.isdir(os.path.join(L,'..','Donnees','taches')),os.listdir(os.path.join(L,'..')))
    titre('Filet')
    bon=os.path.join(PF,'Taches.exe'); garde=os.path.join(R,'bon.exe'); shutil.copy(bon,garde)
    def remplace(src):
        for _ in range(30):
            try:
                if os.path.exists(bon): os.remove(bon)
                if src: shutil.copy(src,bon)
                return
            except OSError: time.sleep(.3)
        dire('remplacement impossible')
    for nom,src in [('le nôtre a été effacé',None),('le nôtre ne s\'ouvre pas (fichier abîmé)','abime.exe'),('le nôtre plante tout de suite','plante.exe'),('le nôtre reste sans rien montrer','muet.exe')]:
        if src=='abime.exe': open(src,'wb').write(b'MZ'+b'\0'*4000)
        if src=='plante.exe': shutil.copy(r'C:\Windows\System32\where.exe',src)
        if src=='muet.exe': shutil.copy(os.path.join(PROG,'temoin.exe'),src)
        remplace(src); n,t=sorte(ouvre('taskmgr.exe'),20)
        if n!='Taskmgr.exe': d=time.time(); n,t=('Taskmgr.exe',round(t+time.time()-d,2)) if attendre(lambda:visible('Taskmgr.exe'),14) else (n,t)
        photo('filet-'+(src or 'efface').split('.')[0]); verifier('celui de Windows s\'ouvre quand '+nom,n=='Taskmgr.exe',(n,f'{t} s')); vider(); S.run(['taskkill','/im','where.exe','/f'],stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL)
    remplace(None); verifier('--etat : abîmé',lancer(E,'--etat')[0]==3); c,_=lancer(E,'--installer'); verifier('--installer répare',c==0 and lancer(E,'--etat')[0]==0 and open(bon,'rb').read()==open(garde,'rb').read())
    # Il s'est ouvert, puis tombe dans les premières secondes.
    n,t=sorte(ouvre('taskmgr.exe')); time.sleep(.6); p=des('Taches.exe')[0]['pid']; h=k.OpenProcess(1,False,p); k.TerminateProcess(h,3); verifier('il tombe juste après s\'être ouvert : celui de Windows s\'ouvre',attendre(lambda:visible('Taskmgr.exe'),10) is not None); vider()
    os.rename(os.path.join(PF,'Taches-relais.exe'),os.path.join(PF,'x')); n,t=sorte(ouvre('taskmgr.exe'),6); dire('LIMITE : sans le relais, il s\'ouvre',n); photo('sans-relais'); vider(); os.rename(os.path.join(PF,'x'),os.path.join(PF,'Taches-relais.exe'))
    titre('Celui de Windows, demandé'); c,_=lancer(E,'--celui-de-windows'); verifier('il s\'ouvre malgré le remplacement',c==0 and attendre(lambda:visible('Taskmgr.exe'),10) is not None); time.sleep(5); verifier('il vit sa vie',bool(visible('Taskmgr.exe'))); vider()
    titre('Compte ordinaire, sans droits'); sans_droits(E)
    titre('Rendre, le programme ouvert'); sorte(ouvre('taskmgr.exe')); time.sleep(5); dire('mémoire du nôtre',des('Taches.exe'))
    c,s=lancer(E,'--retirer','--langue','fr'); verifier('--retirer',c==0 and cle() is None and options()==[] and lancer(E,'--etat')[0]==1,(c,s,cle())); reste=os.listdir(PF) if os.path.exists(PF) else []; dire('restes',reste); verifier('aucun fichier à son vrai nom',not any(x.endswith('.exe') for x in reste))
    c,_=lancer(E,'--installer'); verifier('remis avant tout redémarrage',c==0)
    att=ps1("(Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager').PendingFileRenameOperations | Select-String 'Gestionnaire'"); dire('à effacer au redémarrage :',att); verifier('le redémarrage n\'effacera pas les nouveaux',not any(l.strip().lower().endswith(('taches.exe','relais.exe')) for l in att.splitlines()))
    vider(); c,_=lancer(E,'--retirer'); n,t=sorte(ouvre('taskmgr.exe')); verifier('celui de Windows est revenu',c==0 and n=='Taskmgr.exe' and cle() is None,(n,t)); vider()
    titre('L\'ancien tenant est revenu'); poser('"C:\\Perdu\\ancien.exe"'); c,_=lancer(E,'--installer'); verifier('un tenant effacé laisse la place',c==0 and cle().get('OptiMonorAvant')=='"C:\\Perdu\\ancien.exe"',cle())
    os.makedirs('C:/Perdu',exist_ok=True); shutil.copy(r'C:\Windows\System32\where.exe','C:/Perdu/ancien.exe'); c,_=lancer(E,'--retirer'); verifier('sa valeur est remise',c==0 and cle()=={'Debugger':'"C:\\Perdu\\ancien.exe"'},cle()); oter()
    antivirus()
def sans_droits(E):
    import secrets; m='A1!'+secrets.token_hex(10)
    dire(ps1(f"New-LocalUser temoin -Password (ConvertTo-SecureString '{m}' -AsPlainText -Force) | Select -Expand Name; icacls '{R}' /grant 'temoin:(OI)(CI)M' /T /Q | Out-Null; $?")[-80:])
    d=os.path.join(R,'temoin'); os.makedirs(d,exist_ok=True)
    def comme(ligne):
        f=os.path.join(R,'comme.ps1'); open(f,'w',encoding='utf-8-sig').write(f"$c=New-Object Management.Automation.PSCredential('temoin',(ConvertTo-SecureString '{m}' -AsPlainText -Force))\n$p=Start-Process -Credential $c -WorkingDirectory '{d}' -PassThru {ligne}\n$h=$p.Handle; if($p.WaitForExit(40000)){{$p.ExitCode}}else{{'trop long'}}")
        r=lancer('powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',f,t=80)[1]; dire(r[:300]) if len(r)>12 else 0; return r.splitlines()[-1:]
    r=comme(f"-FilePath '{E}' -ArgumentList '--celui-de-windows'"); time.sleep(3); q=ps1("Get-CimInstance Win32_Process -Filter \"Name='Taskmgr.exe'\" | % { (Invoke-CimMethod -InputObject $_ -MethodName GetOwner).User }"); verifier('sans droits, celui de Windows s\'ouvre aussi','temoin' in q,(r,q)); vider()
    r=comme(f"-FilePath '{E}' -ArgumentList '--admin','service','arreter','{'Spooler'.encode('utf-8').hex()}'"); dire('arrêter le spouleur sans droits rend',r,ps1('(Get-Service Spooler).Status'))
    if os.path.exists('prog/essai/Taches.exe'):
        open(os.path.join(d,'ordres.txt'),'w',encoding='utf-8').write('calme\nattendre 2500\ntout sans droits\nchoisir taches\nmesures nous\nfin\n'); r=comme(f"-FilePath '{PROG}\\essai\\Taches.exe' -ArgumentList '--scenario','{d}\\ordres.txt','--donnees','{d}\\donnees','--langue','fr'"); n=os.path.join(d,'notes.txt'); dire(r,open(n,encoding='utf-8').read() if os.path.exists(n) else 'pas de notes')
def antivirus():
    titre('Defender'); m=ps1("(Get-ChildItem \"$env:ProgramData\\Microsoft\\Windows Defender\\Platform\\*\\MpCmdRun.exe\",\"$env:ProgramFiles\\Windows Defender\\MpCmdRun.exe\" -ErrorAction SilentlyContinue | Select -Last 1).FullName").strip()
    dire(m,'| signatures',ps1('$s=Get-MpComputerStatus; $s.AntivirusSignatureVersion + " temps réel " + $s.RealTimeProtectionEnabled')[-200:])
    if m: lancer(m,'-SignatureUpdate',t=180)
    for f in ('Taches.exe','Taches-relais.exe'):
        c,s=lancer(m,'-Scan','-ScanType','3','-File',os.path.join(PROG,f),'-DisableRemediation',t=120) if m else ('absent','')
        verifier(f'Defender ne dit rien de {f}',c==0,(c,s[-300:]))

def scenario(nom,ordres,*plus,t=120):
    d=os.path.join(R,'jeu',nom); os.makedirs(d); open(os.path.join(d,'ordres.txt'),'w',encoding='utf-8').write('\n'.join(ordres)+'\nfin\n')
    c,_=lancer(os.path.join(PROG,'essai','Taches.exe'),'--scenario',os.path.join(d,'ordres.txt'),'--donnees',os.path.join(d,'donnees'),'--langue','fr',*plus,t=t); n=os.path.join(d,'notes.txt'); s=open(n,encoding='utf-8').read() if os.path.exists(n) else ''
    dire(nom,'code',c); print(s); return s
def service(n): return ps1(f"(Get-Service {n}).Status")
def gestes():
    W_=os.path.join(PROG,'temoins'); os.makedirs(W_)
    for n in ('normal','tetu','fige','cache','arbre'): shutil.copy(os.path.join(PROG,'temoin.exe'),os.path.join(W_,f't-{n}.exe'))
    titre('Services, pour de vrai'); H=lambda s:s.encode('utf-8').hex()
    dire('avant',service('Spooler'))
    for o,v in [('arreter','Stopped'),('demarrer','Running'),('redemarrer','Running')]:
        c,_=lancer(T,'--admin','service',o,H('Spooler')); verifier(f'{o} le spouleur',c==0 and service('Spooler')==v,(c,service('Spooler')))
    c,_=lancer(T,'--admin','service','arreter',H('RpcSs')); verifier('un vital est refusé',c not in(0,87) and service('RpcSs')=='Running',c)
    # Un service dont un autre a besoin : LanmanWorkstation est tenu par d'autres.
    dep=ps1("Get-Service | ? {$_.Status -eq 'Running' -and $_.CanStop -and ($_.DependentServices | ? Status -eq 'Running')} | Select -First 8 -Expand Name"); dire('avec des dépendants',dep.split())
    for n in dep.split():
        if n.lower() in ('lanmanworkstation','http','winmgmt','netprofm','nsi','dhcp','w32time','cryptsvc'):
            pass
    ps1("sc.exe create OptiA binPath= 'C:\\rien\\a.exe' start= disabled"); c,_=lancer(T,'--admin','service','demarrer',H('OptiA')); verifier('un service désactivé ne démarre pas',c not in(0,87),c); ps1('sc.exe delete OptiA')
    titre('Démarrage, pour de vrai')
    A=r'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
    for nom,rac,s in [('compte',winreg.HKEY_CURRENT_USER,'CU'),('PC',winreg.HKEY_LOCAL_MACHINE,'LM')]:
        with winreg.CreateKeyEx(rac,r'Software\Microsoft\Windows\CurrentVersion\Run') as c: winreg.SetValueEx(c,'Témoin d\'essai',0,1,'"C:\\Windows\\System32\\notepad.exe" /essai')
        def lu():
            try:
                with winreg.OpenKey(rac,A) as c: return winreg.QueryValueEx(c,'Témoin d\'essai')[0].hex()
            except OSError: return None
        r=[]
        for v in '010':
            c,_=lancer(T,'--admin','demarrage',s,H('Témoin d\'essai'),v); r.append((c,lu()))
        w=ps1("(Get-CimInstance Win32_StartupCommand | ? Name -like '*moin*').Command"); verifier(f'éteindre, rallumer, éteindre ({nom})',[x[0] for x in r]==[0,0,0] and r[0][1][:2]=='03' and r[1][1][:2]=='02' and r[2][1][:2]=='03',r); dire('la commande est toujours là :',w)
    titre('Programmes, pour de vrai')
    p={n:S.Popen([os.path.join(W_,f't-{n}.exe'),*a],stdin=S.DEVNULL) for n,a in [('normal',['fenetre']),('tetu',['tetu']),('fige',['fige']),('cache',['cache']),('arbre',['fenetre','4'])]}; time.sleep(1.5); arbre=len(des('t-arbre.exe'))
    s=scenario('programmes',['calme','tout debut','choisir t-normal','mesures normal','faire basse','attendre 500','faire fin','attendre 1500','noter normal','choisir t-tetu','faire fin','attendre 7500','noter tetu','repondre oui','attendre 1500','choisir t-fige','faire fin','attendre 300','noter fige','repondre oui','attendre 1200','choisir t-cache','touche maj+suppr','attendre 1200','noter cache','choisir t-arbre','faire arbre','attendre 500','noter arbre','repondre oui','attendre 2500','noter fini'],'--essai',W_)
    verifier('fermé proprement : code 0',p['normal'].poll()==0,p['normal'].poll()); verifier('les autres arrêtés de force',all(p[n].poll()==1 for n in('tetu','fige','cache','arbre')),{n:x.poll() for n,x in p.items()}); verifier(f'tout l\'arbre ({arbre}) est parti',arbre>4 and not des('t-arbre.exe'))
    titre('Vital'); s=scenario('vital',['page details','calme','choisir lsass','faire fin','attendre 300','noter lsass','choisir csrss','faire force','attendre 300','noter csrss'],'--essai','C:\\'); verifier('refusés',s.count("arrêterait")>=2 and des('lsass.exe'))
    titre('Vraie souris'); d=os.path.join(R,'jeu','souris'); os.makedirs(d); open(os.path.join(d,'ordres.txt'),'w').write('calme\nattendre 2500\nnoter dessus\nattendre 4000\nnoter partie\nfin\n')
    q=S.Popen([os.path.join(PROG,'essai','Taches.exe'),'--scenario',os.path.join(d,'ordres.txt'),'--donnees',d,'--langue','fr'],stdin=S.DEVNULL); attendre(lambda:visible('Taches.exe'),10); r=rect(visible('Taches.exe')[0]); u.SetCursorPos((r[0]+r[2])//2+60,(r[1]+r[3])//2); u.mouse_event(1,2,2,0,0); time.sleep(3.6); u.SetCursorPos(5,5); u.mouse_event(1,1,1,0,0); q.wait(30)
    s=open(os.path.join(d,'notes.txt'),encoding='utf-8').read(); print(s); verifier('l\'ordre tient sous la souris, puis repart','dessus |' in s and 'figée true' in s.split('partie |')[0] and 'figée false' in s.split('partie |')[1])
    titre('Réseau et processeur')
    shutil.copy(r'C:\Windows\System32\curl.exe',os.path.join(W_,'t-curl.exe')); f=os.path.join(R,'gros'); 
    def tirer():
        for _ in range(4): R_=S.run([os.path.join(W_,'t-curl.exe'),'-sL','--limit-rate','8M','-o',f,'https://nodejs.org/dist/v20.11.0/node-v20.11.0-linux-x64.tar.gz'],stdin=S.DEVNULL); dire('curl',R_.returncode)
    th=threading.Thread(target=tirer,daemon=True); th.start(); br=os.path.join(os.path.dirname(sys.executable),'t-brule.exe'); shutil.copy(sys.executable,br); b=S.Popen([br,'-c','while 1: pass'],stdin=S.DEVNULL)
    s=scenario('mesures',['page details','calme','attendre 3000','choisir t-curl','mesures curl, limité à 8 Mo/s','attendre 1000','mesures curl','choisir t-brule','mesures un cœur entier','tout pendant'],'--essai',W_); b.kill(); dire('cœurs',os.cpu_count(),'soit',round(100/os.cpu_count(),1),'% pour un cœur entier')
    sans_droits(T)
    titre('Explorateur'); s=scenario('explorateur',['calme','faire explorateur','attendre 500','noter question','repondre non'])
class FT(C.Structure): _fields_=[('b',W.DWORD),('h',W.DWORD)]
class PM(C.Structure): _fields_=[('cb',W.DWORD),('d',W.DWORD)]+[(n,C.c_size_t) for n in('pic','present','a','b','c','e','page','picpage','privee','partage')]
k.GetProcessTimes.argtypes=[C.c_void_p]+[C.POINTER(FT)]*4; k.QueryProcessCycleTime.argtypes=[C.c_void_p,C.c_void_p]; ps.GetProcessMemoryInfo.argtypes=[C.c_void_p,C.c_void_p,W.DWORD]
def etat(pid):
    h=k.OpenProcess(0x1400,False,pid); a=[FT() for _ in range(4)]; k.GetProcessTimes(h,*map(C.byref,a)); m=PM(); m.cb=C.sizeof(m); ps.GetProcessMemoryInfo(h,C.byref(m),m.cb); y=C.c_ulonglong(); k.QueryProcessCycleTime(h,C.byref(y)); k.CloseHandle(h)
    x=next((x for x in processus() if x['pid']==pid),{}); return dict(temps=sum((q.h<<32|q.b) for q in a[2:])/1e4,cycles=y.value,validee=m.privee/2**20,present=m.present/2**20,privee=x.get('presente',0)/1024,fils=x.get('fils'))
def un(nom,exe,charge=False):
    vider(); time.sleep(2); d=time.time(); q=S.Popen([exe],stdin=S.DEVNULL) if nom=='Taches.exe' else ouvre(exe)()
    t=attendre(lambda:visible(nom),40,.005)
    if t is None: dire(nom,'ne s\'est pas ouvert'); return None
    f=visible(nom)[0]; pid=pid_de(f)
    if charge: return dict(ouverture=t*1000 if t else None)
    u.SetWindowPos(f,None,60,40,1100,700,4); time.sleep(12); a=etat(pid); time.sleep(20); b=etat(pid)
    if nom not in VUS: VUS.add(nom); photo('mesure-'+nom)
    u.ShowWindow(f,6); time.sleep(5); c=etat(pid); time.sleep(15); e=etat(pid)
    return dict(ouverture=t*1000,processeur_ms_par_s=(b['temps']-a['temps'])/20,privee=b['privee'],validee=b['validee'],present=b['present'],fils=b['fils'],reduite_ms_par_s=(e['temps']-c['temps'])/15,reduite_privee=e['privee'],reduite_present=e['present'])
VUS=set()
def tableau(v):
    for n in v: 
        l=[x for x in v[n] if x]
        for c in l[0]: print(f"   {n:13} {c:22} {statistics.median(x[c] for x in l):9.1f}   ({' '.join(f'{x[c]:.1f}' for x in l)})")
W_=r'C:\Windows\System32\Taskmgr.exe'
def mesures():
    dire(os.cpu_count(),'cœurs',len(processus()),'programmes'); v={'Taches.exe':[],'Taskmgr.exe':[]}
    un('Taches.exe',T,True); un('Taskmgr.exe',W_,True) # le disque est chaud pour les deux
    titre('Au calme, tour à tour : page des programmes, un relevé par seconde')
    for i in range(4):
        for n,e in ([('Taches.exe',T),('Taskmgr.exe',W_)] if i%2==0 else [('Taskmgr.exe',W_),('Taches.exe',T)]): v[n].append(un(n,e))
    tableau(v); vider()
def priorite(pid):
    k.GetPriorityClass.argtypes=[C.c_void_p]; h=k.OpenProcess(0x1000,False,pid); p=k.GetPriorityClass(h); k.CloseHandle(h); return {0x20:'normale',0x80:'haute',0x8000:'au-dessus'}.get(p,p)
def charge():
    """Un faux jeu prend tous les cœurs ; il s'arrête seul au bout de 16 s. Trois façons d'ouvrir : le raccourci avec le remplacement, le raccourci sans, et le nôtre lancé directement en haute priorité, qui note ses étapes."""
    k.GetCurrentProcess.restype=C.c_void_p; k.SetPriorityClass.argtypes=[C.c_void_p,W.DWORD]; un('Taches.exe',T,True); un('Taskmgr.exe',W_,True); vider(); E=os.path.join(PROG,'essai','Taches.exe')
    for prio,nom in [(0x20,'normale'),(0x8000,'au-dessus de la normale'),(0x80,'haute')]:
        for fois in (1,):
            titre(f'Faux jeu : {fois} fil(s) par cœur, priorité {nom}'); v={}
            for i in range(3):
                for n in ('raccourci, le nôtre','raccourci, celui de Windows'):
                    lancer(T,'--installer' if 'nôtre' in n else '--retirer'); time.sleep(.5); et=os.path.join(R,'etapes.txt')
                    if os.path.exists(et): os.remove(et)
                    k.SetPriorityClass(k.GetCurrentProcess(),0x100) # celui qui chronomètre passe devant tout
                    b=[S.Popen([sys.executable,'-c','import time\nd=time.time()\nwhile time.time()-d<16: pass'],stdin=S.DEVNULL,creationflags=prio) for _ in range(os.cpu_count()*fois)]; time.sleep(2.5)
                    if visible('Taches.exe') or visible('Taskmgr.exe'): dire('déjà ouvert, essai annulé'); [x.kill() for x in b]; vider(); continue
                    d=time.time()
                    if 'directement' in n: S.Popen([E,'--etapes',et,'--langue','fr']+(['--sans-ime'] if 'IME' in n else []),stdin=S.DEVNULL,creationflags=0x80)
                    else: touches(0x11,0x10,0x1B)
                    attendre(lambda:visible('Taches.exe') or visible('Taskmgr.exe'),12,.02); t=time.time()-d; vu=[x for x in('Taches.exe','Taskmgr.exe') if visible(x)]
                    v.setdefault(n,[]).append(round(t,2) if vu else None); qui=[(x['nom'],priorite(x['pid'])) for x in processus() if x['nom'] in('Taches.exe','Taches-relais.exe','Taskmgr.exe')]
                    dire(n,f'{t:.2f} s' if vu else 'pas ouvert en 12 s',vu,qui,open(et,encoding='utf-8').read().split('\n') if os.path.exists(et) else '')
                    for x in b: x.kill()
                    k.SetPriorityClass(k.GetCurrentProcess(),0x20); time.sleep(4); vider(); time.sleep(1)
            for n in v: dire('BILAN',nom,fois,n,v[n])
    lancer(T,'--retirer')
def reseau():
    """Le compteur de Windows par programme : suit-il vraiment un téléchargement régulier ?"""
    nt.NtQueryInformationProcess.argtypes=[C.c_void_p,C.c_ulong,C.c_void_p,C.c_ulong,C.c_void_p]; f=os.path.join(R,'gros')
    U='https://nodejs.org/dist/v20.11.0/node-v20.11.0-win-x64.zip'
    for nom,ligne in [('curl à 4 Mo/s, une connexion',['--limit-rate','4M','-o',f,U]),('curl à fond, dix fois de suite',sum([['-o',f,U] for _ in range(10)],[])),('curl, une connexion par mégaoctet',sum([['-r',f'{i}000000-{i}999999','--no-keepalive','-H','Connection: close','-o',f,U] for i in range(1,24)],[]))]:
        titre(nom); q=S.Popen(['curl.exe','-sL',*ligne],stdin=S.DEVNULL); h=k.OpenProcess(0x1000,False,q.pid); d=time.time(); v=[]
        while q.poll() is None and time.time()-d<16:
            b=(C.c_ulonglong*2)(); r=nt.NtQueryInformationProcess(h,114,b,16,None); io=(C.c_ulonglong*6)(); k.GetProcessIoCounters(C.c_void_p(h),io); v.append((round(time.time()-d,2),r&0xffffffff,b[0],b[1],io[4])); time.sleep(.25)
        q.kill(); av=0
        for i,x in enumerate(v):
            if i%2==0: print(f'{x[0]:6} s | code {x[1]:x} | compteur {x[2]/1e6:9.3f} + {x[3]/1e6:9.3f} Mo | écrit {x[4]/1e6:9.3f} Mo')
def appli():
    """L'application elle-même : ses boutons, une mise à jour, « Retirer Opti Monor ». Après chaque étape, Ctrl + Maj + Échap doit ouvrir quelque chose."""
    M=os.path.abspath('Dossier à moi'); A=os.path.join(M,'Opti Monor'); L=os.path.join(A,'Application','Lanceur'); X=os.path.join(A,'OptiMonorRust.exe')
    shutil.copytree('Appli',A); [shutil.copy(os.path.join(PROG,f),L) for f in ('Taches.exe','Taches-relais.exe')]; shutil.copy(os.path.join(PROG,'essai','OptiMonorRust.exe'),X)
    if not os.path.exists(os.path.join(A,'Opti Monor.exe')): open(os.path.join(A,'Opti Monor.exe'),'w').write('témoin')
    MENU=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Start Menu\Programs',"Gestionnaire des tâches d'Opti Monor.lnk")
    def joue(nom,*ordres,refus=False,taille='1180x1000'):
        d=os.path.join(R,'jeu',nom); os.makedirs(d); open(os.path.join(d,'ordres.txt'),'w',encoding='utf-8').write('\n'.join(('attendre 2500',)+ordres)+'\n')
        if refus: os.environ['OPTI_ESSAI_REFUS']='1'
        c,_=lancer(X,'--scenario',os.path.join(d,'ordres.txt'),'--dossier',A,'--taille',taille,t=120); os.environ.pop('OPTI_ESSAI_REFUS',None)
        n=os.path.join(d,'notes.txt'); s=open(n,encoding='utf-8').read() if os.path.exists(n) else 'pas de notes'
        if os.path.exists(os.path.join(d,'lu.txt')): s+=open(os.path.join(d,'lu.txt'),encoding='utf-8').read().replace('\xa0',' ')
        for b in os.listdir(d):
            if b.endswith('.bmp'): ps1(f"Add-Type -AssemblyName System.Drawing;$i=[Drawing.Image]::FromFile('{d}\\{b}');$i.Save('{os.path.abspath(SORTIE)}\\{b[:-4]}.png')")
        dire('application',nom,'code',c); print('\n'.join(l for l in s.splitlines() if l.startswith('message'))); return s
    def echap(quoi,veut):
        vider(); n,t=sorte(lambda:touches(0x11,0x10,0x1B),20); verifier(f'Ctrl + Maj + Échap, {quoi} : {veut}',n==veut,(n,f'{t} s')); q=des(n)[0]['pid'] if n else 0
        if n=='Taches.exe': dire('   ouvert depuis',ps1(f"(Get-CimInstance Win32_Process -Filter 'ProcessId={q}').ExecutablePath"))
        vider()
    lu=lambda *p: open(os.path.join(*p),'rb').read(); pareil=lambda: all(lu(L,f)==lu(PF,f) for f in ('Taches.exe','Taches-relais.exe'))
    langue=os.path.join(A,'Application','Donnees'); os.makedirs(langue,exist_ok=True); open(os.path.join(langue,'langue.txt'),'w').write('fr')
    titre('L\'onglet, sans rien toucher'); joue('voir','aller NosProgrammes','attendre 2500','photo onglet','defiler 620','attendre 1500','photo onglet-bas','faire NosProgrammes voir-compagnon-Taches null','attendre 1500','photo fiche','theme Clair','attendre 1500','photo fiche-claire'); verifier('regarder ne change rien',cle() is None and not os.path.exists(PF),cle()); echap('avant','Taskmgr.exe')
    titre('Remplacer, la personne dit non'); s=joue('refus','aller NosProgrammes','attendre 1500','faire NosProgrammes compagnon-remplacer-Taches true','attendre 1500','message','photo refus',refus=True); verifier('rien n\'a changé, et c\'est dit','rien n\'a changé' in s and cle() is None and not os.path.exists(PF),cle()); echap('après un refus','Taskmgr.exe')
    titre('Remplacer'); s=joue('remplacer','aller NosProgrammes','attendre 1500','faire NosProgrammes compagnon-menu-Taches true','attendre 1500','message','faire NosProgrammes compagnon-remplacer-Taches true',*['attendre 1200','message']*5,'photo a-nous'); verifier('c\'est dit','ouvre maintenant celui d\'Opti Monor' in s); verifier('dans le menu Démarrer',os.path.exists(MENU),os.listdir(os.path.dirname(MENU))); verifier('les deux fichiers sont copiés',os.path.exists(PF) and pareil()); echap('après « Remplacer »','Taches.exe')
    titre('Mise à jour, le gestionnaire ouvert'); neuf=os.path.join(R,'neuf','Opti Monor Rust'); shutil.copytree('Appli',neuf); nl=os.path.join(neuf,'Application','Lanceur')
    for src,dst in [(os.path.join(PROG,'Taches.exe'),nl),(os.path.join(PROG,'Taches-relais.exe'),nl),(X,neuf)]:
        f=shutil.copy(src,dst); open(f,'ab').write(b'version suivante')
    open(os.path.join(neuf,'Opti Monor.exe'),'w').write('suivante')
    os.makedirs(os.path.join(langue,'maj'),exist_ok=True); shutil.make_archive(os.path.join(langue,'maj','Opti-Monor-Rust-0.8.4'),'zip',os.path.join(R,'neuf'),'Opti Monor Rust')
    bon=lu(X); shutil.copy(os.path.join(PROG,'essai','unites.exe'),X); S.Popen([os.path.join(L,'Taches.exe')],stdin=S.DEVNULL,cwd=L); attendre(lambda:visible('Taches.exe'),10); a=des('Taches.exe')[0]['pid']
    os.environ['OPTI_ESSAI_DOSSIER']=A; c,s=lancer(X,'remplacer::essais::pour_de_vrai','--exact','--ignored','--nocapture',t=150); print(s[-900:]); time.sleep(4)
    verifier('mise à jour faite',c==0 and lu(X)==bon+b'version suivante' and lu(L,'Taches.exe').endswith(b'suivante') and lu(L,'Taches-relais.exe').endswith(b'suivante'),c)
    b=[x['pid'] for x in des('Taches.exe')]; verifier('l\'ancien fermé, le nouveau rouvert',len(b)==1 and b[0]!=a,(a,b)); verifier('la copie de Program Files n\'a pas bougé',not pareil() and lancer(os.path.join(PF,'Taches.exe'),'--etat')[0]==0); verifier('la nouvelle application s\'est ouverte',bool(visible('OptiMonorRust.exe'))); photo('apres-maj')
    S.run(['taskkill','/im','OptiMonorRust.exe','/f'],stdin=S.DEVNULL,stdout=S.DEVNULL); time.sleep(1); echap('juste après la mise à jour','Taches.exe')
    s=joue('ancienne','aller NosProgrammes','attendre 2500','textes lu','defiler 620','attendre 1500','photo ancienne'); verifier('l\'onglet dit qu\'une version plus récente est prête','version plus récente est prête' in s); verifier('ouvrir l\'application ne force rien',not pareil())
    s=joue('mettre-a-jour','aller NosProgrammes','attendre 1500','faire NosProgrammes compagnon-remplacer-Taches true',*['attendre 1200','message']*5); verifier('« Le mettre à jour » copie les nouveaux',pareil()); echap('après « Le mettre à jour »','Taches.exe')
    titre('Le dossier d\'Opti Monor disparaît sans prévenir'); os.rename(A,A+' parti'); echap('sans le dossier','Taches.exe'); os.rename(A+' parti',A)
    titre('Retirer Opti Monor, la personne dit non'); av=cle(); s=joue('retirer-refus','aller OptiMonor','attendre 1500','faire OptiMonor retirer true','attendre 9000','photo retirer','faire OptiMonor remettre null','attendre 6000','textes lu','photo retirer-refus',refus=True)
    verifier('arrêté, et dit','Opti Monor n\'est pas retiré' in s,s[-300:]); verifier('rien d\'autre n\'a bougé',cle()==av and pareil() and os.path.exists(MENU)); echap('après ce refus','Taches.exe')
    titre('Retirer Opti Monor'); s=joue('retirer','aller OptiMonor','attendre 1500','faire OptiMonor retirer true','attendre 9000','faire OptiMonor remettre null','attendre 9000','textes lu','photo retire'); reste=os.listdir(PF) if os.path.exists(PF) else []
    verifier('plus rien à nous',cle() is None and not any(x.endswith('.exe') for x in reste) and not os.path.exists(MENU),(cle(),reste)); verifier('plus aucun des nôtres ouvert',not des('Taches.exe')); os.rename(A,A+' supprimé'); echap('après « Retirer », dossier supprimé','Taskmgr.exe'); os.rename(A+' supprimé',A)
    titre('Un antivirus efface tout, puis « Rendre »'); joue('encore','aller NosProgrammes','attendre 1500','faire NosProgrammes compagnon-remplacer-Taches true',*['attendre 1200','message']*5); echap('remis','Taches.exe')
    [os.remove(os.path.join(d,f)) for d in (PF,L) for f in ('Taches.exe','Taches-relais.exe')]; n,t=sorte(lambda:touches(0x11,0x10,0x1B),5); dire('LIMITE : les deux fichiers effacés, il s\'ouvre',n); vider()
    s=joue('casse','attendre 1500','message','aller NosProgrammes','attendre 2500','photo casse-haut','textes lu','faire NosProgrammes compagnon-remplacer-Taches false',*['attendre 1200','message']*5); verifier('l\'application le dit en s\'ouvrant','a perdu un fichier' in s); verifier('rendu sans nos programmes',cle() is None and not os.path.exists(PF) and 'ouvre de nouveau celui de Windows' in s,cle()); echap('après « Rendre »','Taskmgr.exe')
    titre('Un autre programme tient la place'); poser('"C:\\Windows\\System32\\notepad.exe" /x'); [shutil.copy(os.path.join(PROG,f),L) for f in ('Taches.exe','Taches-relais.exe')]; s=joue('autre','aller NosProgrammes','attendre 2500','textes lu','faire OptiMonor retirer true','attendre 9000','faire OptiMonor remettre null','attendre 6000'); verifier('dit, et jamais touché','Un autre programme a déjà cette place : notepad.exe' in s and cle()=={'Debugger':'"C:\\Windows\\System32\\notepad.exe" /x'},cle()); oter()
{'appli':appli,'place':place,'gestes':gestes,'mesures':mesures,'charge':charge,'reseau':reseau}[LOT]()
dire('RATÉS :',RATES or 'aucun')
