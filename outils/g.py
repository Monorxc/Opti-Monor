"""Le Gestionnaire des tâches, essayé pour de vrai. Machines de GitHub seulement."""
import sys; LOT=sys.argv[3]
from commun import *
import shutil, statistics, threading, zipfile, hashlib, faulthandler
faulthandler.dump_traceback_later(float(sys.argv[4]),exit=True)
R=os.getcwd(); PROG=os.path.join(R,'sortie-g'); os.makedirs(PROG,exist_ok=True); Z_=zipfile.ZipFile('prog/paquet.zip')
for n_ in('Taches.exe','Taches-relais.exe'): open(os.path.join(PROG,n_),'wb').write(Z_.read('Opti Monor Rust/Application/Lanceur/'+n_))
PROG_=PROG; PROG=os.path.join(PROG_,'')[:-1]; T=os.path.join(PROG,'Taches.exe'); PF=r'C:\Program Files\Opti Monor\Gestionnaire'
CLE=r'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe'
RATES=[]
VUS_=[]
def verifier(quoi,ok,plus=''):
    VUS_.append(bool(ok)); dire('OK    ' if ok else 'ECHEC ',quoi,plus if plus!='' else '')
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

def csc(ou,corps):
    f='p.cs'; open(f,'w').write('using System;using System.Threading;using System.Runtime.InteropServices;class P{static int Main(string[] a){'+corps+'}}'); c=[os.path.join(os.environ['SystemRoot'],'Microsoft.NET',r,'v4.0.30319','csc.exe') for r in('Framework64','FrameworkArm64','Framework')]; dire(lancer([x for x in c if os.path.exists(x)][0],'/nologo','/target:winexe','/out:'+ou,f)); return ou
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
        if src=='muet.exe': shutil.copy(csc('muet0.exe','Thread.Sleep(600000);return 0;'),src)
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


ESS=r'C:\essai\Lanceur'; VX=r'C:\vieux\Lanceur'
def sha(f): return hashlib.sha256(open(f,'rb').read()).hexdigest()[:16]
def poses(): return {x:sha(os.path.join(PF,x)) for x in sorted(os.listdir(PF))} if os.path.isdir(PF) else {}
def neufs(d=ESS):
    os.makedirs(d,exist_ok=True); [copier(os.path.join(PROG,n),os.path.join(d,n)) for n in('Taches.exe','Taches-relais.exe')]; return os.path.join(d,'Taches.exe')
def copier(a,b):
    for _ in range(40):
        try: return shutil.copy(a,b)
        except OSError as e: time.sleep(.3)
    dire('pas pu copier',b,e)
def attente_reboot(): return ps1("(Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager').PendingFileRenameOperations | Select-String 'Opti Monor'").split('\n')
def suspendre(pid,oui=True):
    h=k.OpenProcess(0x800,False,pid); f=nt.NtSuspendProcess if oui else nt.NtResumeProcess; f.argtypes=[C.c_void_p]; r=f(h); k.CloseHandle(h); return r
def etapes():
    E=neufs(); titre('1. Une mise à jour qui ne s\'ouvre pas'); c,s=lancer(E,'--installer'); a=poses(); d=cle(); verifier('posé',c==0 and lancer(E,'--etat')[0]==0,(c,s,a,d))
    copier(r'C:\Windows\System32\where.exe',E); c,s=lancer(os.path.join(PF,'Taches.exe'),'--chez',ESS,'--installer'); verifier('refusée, code 13',c==13,(c,s)); verifier('rien de changé, rien laissé',poses()==a and cle()==d,(poses(),cle())); verifier('et toujours à nous',lancer(os.path.join(PF,'Taches.exe'),'--chez',ESS,'--etat')[0]==0); n,t=sorte(ouvre('taskmgr.exe')); verifier('il s\'ouvre toujours',n=='Taches.exe',(n,t)); vider()
    E=neufs(); c,s=lancer(E,'--installer'); verifier('les vrais fichiers remis : posé',c==0,(c,s))
    titre('2. Une version plus ancienne à côté'); os.makedirs(VX,exist_ok=True); [shutil.copy(os.path.join('prog','ancien',n),VX) for n in('Taches.exe','Taches-relais.exe')]; a=poses(); N=os.path.join(PF,'Taches.exe')
    c,s=lancer(N,'--chez',VX,'--etat','--langue','fr'); verifier("elle n'est pas dite plus récente",'plus récente' not in s,(c,s)); c,s=lancer(N,'--chez',VX,'--installer','--langue','fr'); verifier('déplacé vers elle : code 0, mêmes fichiers, bonne adresse',c==0 and poses()==a and f'--chez "{VX}"' in cle()['Debugger'],(c,s,poses()==a,cle()))
    lancer(N,'--chez',VX,'--retirer'); vider(); c,s=lancer(os.path.join(VX,'Taches.exe'),'--installer','--langue','fr'); dire('0.1.0 posée',c,s,poses()); c,s=lancer(E,'--etat','--langue','fr'); verifier('la nouvelle se propose','plus récente' in s,(c,s)); c,s=lancer(E,'--installer'); verifier('mise à jour de la 0.1.0 vers la 0.2.0',c==0 and poses().get('Taches.exe')==sha(E),(c,s,poses()))
    titre('3. Un autre a pris la place'); poser(r'C:\Windows\System32\cmd.exe'); c,s=lancer(E,'--retirer','--langue','fr'); verifier("sa valeur reste, nos notes et nos fichiers partent",c==0 and cle()=={'Debugger':r'C:\Windows\System32\cmd.exe'} and not os.path.exists(r'C:\Program Files\Opti Monor'),(c,s,cle(),os.path.exists(r'C:\Program Files\Opti Monor')))
    oter(); lancer(E,'--installer'); poser(r'C:\Windows\System32\cmd.exe'); c,s=lancer(os.path.join(PF,'Taches.exe'),'--retirer','--langue','fr'); x=attente_reboot(); verifier('pareil par le fichier qui s\'efface lui-même',c==0 and cle()=={'Debugger':r'C:\Windows\System32\cmd.exe'} and (not os.path.exists(PF) or any('Gestionnaire' in l for l in x)),(c,s,cle(),x)); oter(); dire('le dossier',os.path.exists(PF) and os.listdir(PF))
def ordinaire(ligne,sortie=None):
    """Sans droits, dans cette session : « runas /trustlevel », comme le propose Windows."""
    f=os.path.join(r'C:\essai','ord.cmd'); open(f,'w',encoding='utf-8').write('@echo off\n'+ligne+(f' > {sortie} 2>&1' if sortie else '')+'\n> C:\\essai\\code.txt echo %errorlevel%\n'); os.path.exists(r'C:\essai\code.txt') and os.remove(r'C:\essai\code.txt'); c,s=lancer('runas','/trustlevel:0x20000',f); t=attendre(lambda: os.path.exists(r'C:\essai\code.txt'),25); time.sleep(.3); return open(r'C:\essai\code.txt').read().strip() if t is not None else ('rien',c,s)
def droits_():
    E=neufs(); ps1("icacls C:\\essai /grant '*S-1-5-32-545:(OI)(CI)M' /T /Q"); titre('Un lanceur sans droits'); dire(ordinaire(r'C:\Windows\System32\whoami.exe /groups',r'C:\essai\qui.txt')); q=open(r'C:\essai\qui.txt',errors='replace').read() if os.path.exists(r'C:\essai\qui.txt') else ''; moyen='S-1-16-8192' in q; dire('qui',q[-900:]); dire('contrôle de compte (EnableLUA)',ps1("(Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System').EnableLUA")); verifier('le lanceur est bien sans droits',moyen,re_(q))
    for nom,exe,veut in(('0.1.0, témoin',os.path.join(R,'prog','ancien','Taches.exe'),None),('0.2.0',E,True)):
        titre('4. --quitter sans droits vers un exemplaire administrateur, '+nom); d=r'C:\essai\donnees-'+nom[:5]; S.Popen([exe,'--donnees',d],stdin=S.DEVNULL); attendre(lambda:visible('Taches.exe'),15); time.sleep(4); t0=time.time(); r=ordinaire(f'"{exe}" --quitter'); t=attendre(lambda:not des('Taches.exe'),6); dire(nom,'code',r,'fermé',t is not None,round(time.time()-t0,1),'s, réglages',os.path.exists(d+r'\taches.ini')); veut and verifier('il se ferme, réglages écrits',t is not None and os.path.exists(d+r'\taches.ini'),(r,os.listdir(d) if os.path.isdir(d) else None)); vider()
    titre('5. Élevé, jamais à travers une jonction'); os.makedirs(r'C:\essai\cible',exist_ok=True); dire('jonction faite sans droits',ordinaire(r'mklink /J C:\essai\lien C:\essai\cible')); dire(ps1('(Get-Item C:\\essai\\lien).LinkType; (Get-Acl C:\\essai\\lien).Owner'))
    S.Popen([E,'--donnees',r'C:\essai\lien'],stdin=S.DEVNULL); ouv=attendre(lambda:visible('Taches.exe'),15); time.sleep(4); c,_=lancer(E,'--quitter'); verifier('rien écrit de l\'autre côté du lien',os.path.isjunction(r'C:\essai\lien') and os.listdir(r'C:\essai\cible')==[],(ouv is not None,c,os.listdir(r'C:\essai\cible'))); vider()
def re_(q): import re; return re.findall(r'S-1-16-\d+',q)
u.WindowFromPoint.restype=H; u.WindowFromPoint.argtypes=[W.POINT]; u.GetAncestor.restype=H; u.GetAncestor.argtypes=[H,W.UINT]
def part_visible(f):
    """La part de cette fenêtre que la souris peut toucher, et celle de sa barre de titre."""
    a,b,c,d=rect(f); v=lambda pts: round(sum(u.GetAncestor(u.WindowFromPoint(W.POINT(x,y)),2)==f for x,y in pts)/len(pts),2)
    return v([(a+(c-a)*i//11,b+(d-b)*j//11) for i in range(1,11) for j in range(1,11)]),v([(a+(c-a)*i//21,b+14) for i in range(1,21)])
def sans_accueil():
    """Windows 11 ARM couvre tout l'écran avec ses questions sur la vie privée, à la première ouverture du compte du coureur."""
    with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE,r'SOFTWARE\Policies\Microsoft\Windows\OOBE') as c: winreg.SetValueEx(c,'DisablePrivacyExperience',0,4,1)
    for n in('WWAHost.exe','UserOOBEBroker.exe','CloudExperienceHostBroker.exe'): dire('accueil',n,S.run(['taskkill','/f','/im',n],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT).stdout.decode('utf-8','replace').strip()[:120])
    time.sleep(3); dire('devant',classe(u.GetForegroundWindow()),[(classe(f),rect(f)) for f in fenetres()][:10])
def fige():
    """Il s'affiche, dit « prêt », puis se fige. Une fois ; puis à chaque ouverture ; puis « toujours au premier plan »."""
    sans_accueil(); E=neufs(); c,s=lancer(E,'--installer'); verifier('posé',c==0,(c,s)); INI=r'C:\essai\Donnees\taches\taches.ini'
    G=[('Ctrl + Maj + Échap',lambda:touches(0x11,0x10,0x1B)),('taskmgr.exe',ouvre('taskmgr.exe')),('LaunchTM, comme Ctrl + Alt + Suppr',ouvre('LaunchTM.exe'))]; pris=set(); oui=[True]; quand=[]; pause=[1.2]
    def guet():
        while True:
            if oui[0]:
                for f in visible('Taches.exe'):
                    p=pid_de(f)
                    # Après « prêt » : le relais l'a déjà entendu.
                    if p not in pris: time.sleep(pause[0]); pris.add(p); suspendre(p); quand.append(time.time())
            time.sleep(.01)
    threading.Thread(target=guet,daemon=True).start()
    def voir(nom,w):
        time.sleep(2); m=visible('Taskmgr.exe'); n=visible('Taches.exe'); q=part_visible(m[0]) if m else None; dire(nom,'| celui de Windows : part visible, titre',q,m and rect(m[0]),'devant',bool(m) and u.GetForegroundWindow()==m[0],'| le nôtre',[(rect(f),bool(u.GetWindowLongW(f,-20)&8)) for f in n]); photo(nom); return q
    for devant in(0,1):
        t_=' (« toujours au premier plan »)' if devant else ''
        if devant:
            oui[0]=False; sorte(ouvre('taskmgr.exe')); time.sleep(3); lancer(E,'--quitter'); vider(); x=open(INI,encoding='utf-8').read() if os.path.exists(INI) else None; dire('réglages',INI,x and x[:80]); 
            if x is None: dire([os.path.join(a,f) for a,_,z in os.walk(r'C:\essai') for f in z][:12]); verifier('taches.ini trouvé',False); return
            open(INI,'w',encoding='utf-8',newline='').write(x.replace('devant=0','devant=1')); oui[0]=True
        for essai in(1,2,3): # le premier est plus lent à s'ouvrir
            vider(); oui[0]=True; n,t=sorte(G[0][1]); d=time.time(); w=attendre(lambda:visible('Taskmgr.exe'),16); oui[0]=False; verifier(f'figé une seule fois, essai {essai}{t_} : celui de Windows vient tout seul',w is not None,(n,w)); q=voir(f'fige-{devant}-{essai}',w); w is not None and verifier(f"   et se voit en entier, essai {essai}{t_}",q and q[0]>=.95 and q[1]>=.9,q)
            if w is None or devant: continue
            # Celui de Windows fermé, le nôtre toujours figé : la demande suivante, cette fois sans panne.
            S.run(['taskkill','/im','Taskmgr.exe','/f'],**dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL)); un=set(x['pid'] for x in des('Taches.exe')); G[0][1](); t=attendre(lambda:[f for f in visible('Taches.exe') if pid_de(f) not in un] or visible('Taskmgr.exe'),16); verifier(f'   la demande suivante, sans panne, ouvre un Gestionnaire qui marche, essai {essai}',t is not None,(t,len(visible('Taches.exe')),len(visible('Taskmgr.exe'))))
    titre('Figé à chaque ouverture')
    for nom,g in G:
        vider(); oui[0]=True; r=[]
        for essai in(1,2,3):
            g(); w=attendre(lambda:visible('Taskmgr.exe'),16); r.append(w); dire(nom,'demande',essai,': celui de Windows après',w,'| fenêtres à nous',len(visible('Taches.exe')))
            if w is not None: break
        voir('fige-toujours-'+nom.split()[0].strip(','),w); verifier(f"figé à chaque fois, {nom} : celui de Windows s'ouvre dès la première demande",r[0] is not None,r)
    titre('Sans panne : rien ne change'); vider(); oui[0]=False
    for essai in(1,2,3): n,t=sorte(ouvre('taskmgr.exe')); time.sleep(7); verifier(f'le nôtre reste seul, essai {essai}',n=='Taches.exe' and not visible('Taskmgr.exe') and len(visible('Taches.exe'))==1 and not des('Taches-relais.exe'),(n,t)); vider()
    titre('Les autres sorties'); oui[0]=True; G[0][1](); time.sleep(8); oui[0]=False; S.run(['taskkill','/im','Taskmgr.exe','/f'],stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); c,s=lancer(E,'--celui-de-windows'); verifier("« --celui-de-windows » l'ouvre",attendre(lambda:visible('Taskmgr.exe'),10) is not None,c); vider(); c,s=lancer(E,'--retirer'); n,t=sorte(ouvre('taskmgr.exe')); verifier('retiré : celui de Windows',c==0 and n=='Taskmgr.exe',(c,n)); vider()
dire('Windows',ps1('(Get-CimInstance Win32_OperatingSystem).Caption')); dict(g_place=place,g_etapes=etapes,g_droits=droits_,g_fige=fige)[LOT]()
titre('BILAN'); print(sum(VUS_),'réussis,',VUS_.count(False),'ratés'); sys.stdout.flush(); os._exit(0)
