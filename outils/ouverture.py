"""De vraies ouvertures de session, sur un compte neuf d'une machine de GitHub : session à distance vers la machine elle-même.
ouverture.py <sortie> <prog> <étape> <délai>"""
from commun import *
import faulthandler,json,secrets,shutil,glob
ETAPE=sys.argv[3]; faulthandler.dump_traceback_later(int(sys.argv[4]),exit=True,file=sys.stderr)
RIEN=dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); T=r'C:\essai-session'; Q=T+r'\demandes'; F=T+r'\photos'; MQ=T+r'\marques'; O=T+r'\outils'; QUI='essai'; ICI=os.path.dirname(os.path.abspath(__file__))
BILAN=[]
def verifier(quoi,ok,detail=''): ok=bool(ok) or isinstance(ok,float); BILAN.append((ok,quoi)); dire('OK    ' if ok else 'ECHEC ',quoi,detail); return ok
def cmd(*c,t=60):
    try: r=S.run(list(c),stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=t); return r.returncode,r.stdout.decode('utf-8','replace').strip()[:300]
    except S.TimeoutExpired: return 'trop long',''
def cle(h,c,n,v,ty=winreg.REG_DWORD):
    with winreg.CreateKeyEx(h,c,0,winreg.KEY_SET_VALUE|winreg.KEY_WOW64_64KEY) as x: winreg.SetValueEx(x,n,0,ty,v)
LM=winreg.HKEY_LOCAL_MACHINE; CU=winreg.HKEY_CURRENT_USER
class SES(C.Structure): _fields_=[('id',W.DWORD),('nom',W.LPWSTR),('etat',C.c_int)]
ts=C.WinDLL('wtsapi32'); ts.WTSQuerySessionInformationW.argtypes=[C.c_void_p,W.DWORD,C.c_int,C.POINTER(W.LPWSTR),C.POINTER(W.DWORD)]
def sessions():
    v=C.POINTER(SES)(); n=W.DWORD(); ts.WTSEnumerateSessionsW(None,0,1,C.byref(v),C.byref(n)); r=[]
    for x in v[:n.value]: s=W.LPWSTR(); m=W.DWORD(); ts.WTSQuerySessionInformationW(None,x.id,5,C.byref(s),C.byref(m)); r.append((x.id,s.value or '',x.etat))
    return r
def la_session(): return next((x[0] for x in sessions() if x[1].lower()==QUI),None)
NO=[0]
def demander(commande,s=None,attente=10,**p):
    NO[0]+=1; f=os.path.join(Q,f'{NO[0]:04}'); json.dump(dict(session=s if s is not None else la_session(),commande=commande,**p),open(f+'.tmp0','w')); os.replace(f+'.tmp0',f+'.json')
    if attendre(lambda: os.path.exists(f+'.reponse'),attente) is None: return dict(erreur='SYSTEM muet')
    time.sleep(.05); return json.load(open(f+'.reponse'))
def dedans(ordre,*a,attente=25,**p):
    """Un ordre exécuté dans la session d'essai."""
    NO[0]+=1; f=os.path.join(Q,f'r{NO[0]:04}'); r=demander(S.list2cmdline([sys.executable,os.path.join(O,'dedans.py'),F,f,ordre,*map(str,a)]),**p)
    if 'erreur' in r: return r
    if attendre(lambda: os.path.exists(f),attente) is None: return dict(erreur='pas de réponse')
    return json.load(open(f,encoding='utf-8'))
def photo_session(n,**p): r=dedans('photo',n,**p); dire('photo',n,r); [shutil.copy(x,SORTIE) for x in glob.glob(os.path.join(F,n+'.png'))]
def montrer(quoi):
    e=dedans('etat'); dire('ÉTAT',quoi)
    if 'erreur' in e: dire('  ',e); return e
    print('   interface',e['interface'],'| barre',e['barre'],'| devant',e['devant']); print('   programmes',' '.join(f'{a}<{b}:{c}' for a,b,c in e['programmes'])); [print('   fenêtre',x) for x in e['fenetres'][:14]]; return e
def preparer():
    titre('Préparer la machine'); [os.makedirs(x,exist_ok=True) for x in (Q,F,MQ,O)]; [shutil.copy(x,O) for x in glob.glob(os.path.join(ICI,'*.py'))]
    cmd('icacls',T,'/grant','*S-1-5-32-545:(OI)(CI)M','/T'); cmd('icacls',os.path.dirname(sys.executable),'/grant','*S-1-5-32-545:(OI)(CI)RX','/T',t=120)
    dire('déjà ouvertes',sessions(),'compte',os.environ['USERNAME'],'admin',sh.IsUserAnAdmin()); mdp='Aa1!'+secrets.token_hex(4)
    dire('compte',cmd('net','user',QUI,mdp,'/add','/y')[0],cmd('net','localgroup','Remote Desktop Users',QUI,'/add'),cmd('setx','/M','GITHUB_ACTIONS','true')[0])
    cle(LM,r'SYSTEM\CurrentControlSet\Control\Terminal Server','fDenyTSConnections',0); cle(LM,r'SYSTEM\CurrentControlSet\Control\Terminal Server\WinStations\RDP-Tcp','UserAuthentication',0)
    cle(LM,r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1); cle(LM,r'SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System','EnableFirstLogonAnimation',0); cle(LM,r'SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System','SoftwareSASGeneration',1)
    cle(CU,r'Software\Microsoft\Terminal Server Client','AuthenticationLevelOverride',0); cle(CU,r'Software\Microsoft\Terminal Server Client\LocalDevices','127.0.0.2',0x4c)
    dire('service',cmd('powershell','-NoProfile','-Command','Set-Service TermService -StartupType Manual; Start-Service TermService; (Get-Service TermService).Status'),'identité',cmd('cmdkey','/generic:TERMSRV/127.0.0.2','/user:'+os.environ['COMPUTERNAME']+'\\'+QUI,'/pass:'+mdp)[0])
    open(T+r'\s.rdp','w').write('\n'.join(['full address:s:127.0.0.2','screen mode id:i:1','desktopwidth:i:1024','desktopheight:i:700','session bpp:i:32','prompt for credentials:i:0','authentication level:i:0','enablecredsspsupport:i:1','redirectclipboard:i:0','redirectprinters:i:0','redirectsmartcards:i:0','drivestoredirect:s:','audiomode:i:2','autoreconnection enabled:i:0','keyboardhook:i:1','username:s:'+os.environ['COMPUTERNAME']+'\\'+QUI]))
    dire('SYSTEM',cmd('schtasks','/create','/f','/tn','essai-systeme','/ru','SYSTEM','/sc','once','/st','00:00','/tr',f'"{sys.executable}" {O}\\systeme.py {Q}'),cmd('schtasks','/run','/tn','essai-systeme'))
def ouvrir_session(t=90):
    S.Popen(['mstsc.exe',T+r'\s.rdp'],**RIEN); d=time.time(); vu=set()
    while time.time()-d<t:
        s=la_session()
        if s is not None and any(x['ses']==s and x['nom'].lower()=='userinit.exe' for x in processus()): break
        if s is not None and any(x['ses']==s and x['nom'].lower() in('explorer.exe','cmd.exe','depart.exe','taskmgr.exe') for x in processus()): break
        for f in fenetres():
            if nom_de(pid_de(f)).lower()=='mstsc.exe':
                c=(classe(f),texte(f))
                if c not in vu:
                    vu.add(c); dits=[]; h=None
                    while True:
                        h=u.FindWindowExW(f,h,None,None)
                        if not h: break
                        dits.append((classe(h),texte(h)[:160]))
                    dire('   mstsc :',c,dits); photo(f'mstsc-{len(vu)}')
                if classe(f)=='#32770':
                    for b in ('&Yes','Co&nnect','&Connect'):
                        h=u.FindWindowExW(f,None,'Button',b); h and u.PostMessageW(h,0xF5,0,0)
        time.sleep(.25)
    s=la_session(); dire('session ouverte' if s is not None else 'PAS DE SESSION',s,f'{time.time()-d:.1f} s',sessions()); return time.time() if s is not None else None
def fermer_session():
    s=la_session()
    if s is not None: cmd('logoff',str(s),t=60)
    r=attendre(lambda: la_session() is None,60); dire('session fermée',r); cmd('taskkill','/im','mstsc.exe','/f'); time.sleep(3)
def marques():
    """Quels programmes de démarrage ont tourné, combien de fois."""
    r={os.path.basename(x)[:-4]:len(open(x).read().split()) for x in glob.glob(MQ+r'\*.txt')}; [os.remove(x) for x in glob.glob(MQ+r'\*.txt')]; return r
def poser_marques():
    m=lambda n: f'cmd.exe /d /c echo x>>{MQ}\\{n}.txt'
    R=r'Software\Microsoft\Windows\CurrentVersion'; dire('marques',dedans('ecrire',R+r'\Run','em',m('HKCU-Run')),dedans('ecrire',R+r'\RunOnce','em',m('HKCU-RunOnce')),dedans('ecrire',R+r'\RunOnce','!em2',m('HKCU-RunOnce-point')))
    cle(LM,R+r'\Run','em',m('HKLM-Run'),1); cle(LM,R+r'\RunOnce','em',m('HKLM-RunOnce'),1); cle(LM,r'Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run','em',m('HKLM-Run32'),1)
    cle(LM,R+r'\Run','coupe',m('HKLM-Run-COUPE'),1); cle(LM,R+r'\Explorer\StartupApproved\Run','coupe',bytes([3]+[0]*11),3)
    for d,n in ((os.environ['ProgramData']+r'\Microsoft\Windows\Start Menu\Programs\Startup','Demarrage-tous'),(rf'C:\Users\{QUI}\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup','Demarrage-sien')):
        os.makedirs(d,exist_ok=True); open(d+f'\\{n}.cmd','w').write('@'+m(n)+'\n')
def programme(ou,corps):
    f=T+r'\p.cs'; open(f,'w').write('using System;using System.Threading;using System.IO;using System.Diagnostics;class P{static int Main(string[] a){'+corps+'}}'); r=os.path.join(os.environ['SystemRoot'],'Microsoft.NET')
    c=[os.path.join(r,a,'v4.0.30319','csc.exe') for a in('Framework64','FrameworkArm64','Framework')]; return cmd([x for x in c if os.path.exists(x)][0],'/nologo','/target:winexe','/out:'+ou,f)
def cas(nom,shell,attente=20,suite=None):
    """Écrit la valeur (depuis la session, avec ses seuls droits), ferme, rouvre, regarde."""
    titre(nom); dire('Shell =',shell,'->',dedans('shell',shell)); fermer_session(); marques()
    if not ouvrir_session(): verifier(nom+' : session ouverte',False); return
    d=time.time(); s=la_session(); q=lambda n: any(x['ses']==s and x['nom'].lower()==n for x in processus()); vus={}
    while time.time()-d<attente:
        for x in processus():
            if x['ses']==s and x['nom'] not in vus: vus[x['nom']]=round(time.time()-d,1)
        time.sleep(.2)
    dire('apparus',vus); e=montrer(nom); photo_session(ETAPE+'-'+nom.split()[0]); dire('démarrages',marques()); suite and suite(e); return e
def reparer():
    """Quoi qu'il soit arrivé : la valeur d'origine, et la session refermée."""
    dire('réparer',dedans('shell','-')); fermer_session()
def sas(): return demander(S.list2cmdline([sys.executable,'-c',"import ctypes;ctypes.WinDLL('sas').SendSAS(0)"]),systeme=True)

if ETAPE=='filet':
    preparer(); verifier('une session s\'ouvre',ouvrir_session()); time.sleep(45); e=montrer('première ouverture, Windows normal'); photo_session('filet-0-normal'); poser_marques()
    WL=r'Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
    dire('droits HKCU Winlogon',dedans('ecrire',WL,'Essai','x'),dedans('ecrire',WL,'Essai','-'),'| HKCU Policies\\System',dedans('ecrire',r'Software\Microsoft\Windows\CurrentVersion\Policies\System','Essai','x'))
    cas('1-normal avec marques','-',45)
    def absent(e):
        verifier('programme absent : aucun Explorateur',not any(x[0]=='explorer.exe' for x in e['programmes']))
        dire('Ctrl+Maj+Échap',dedans('touches','11','10','1B')); time.sleep(6); e=montrer('après Ctrl+Maj+Échap'); photo_session('filet-2b-gestionnaire'); verifier('Ctrl + Maj + Échap ouvre le Gestionnaire',any(x[0].lower()=='taskmgr.exe' for x in e['programmes']))
        dire('Ctrl+Alt+Suppr',sas()); time.sleep(4); dire(dedans('photo','filet-2c-suppr',systeme=True,bureau='winsta0\\winlogon')); [shutil.copy(x,SORTIE) for x in glob.glob(F+r'\filet-2c*')]; dedans('touches','1B',systeme=True,bureau='winsta0\\winlogon'); time.sleep(3)
        dedans('lancer','explorer.exe'); time.sleep(12); montrer('Explorateur ouvert à la main, valeur encore changée'); photo_session('filet-2d-explorateur'); dedans('tuer','explorer.exe'); time.sleep(3); montrer('explorateur arrêté')
        dire('valeur retirée',dedans('shell','-')); dedans('lancer','explorer.exe'); time.sleep(12); e=montrer('Explorateur ouvert à la main, valeur retirée'); photo_session('filet-2e-revenu'); verifier('valeur retirée puis explorer.exe : Windows est revenu',e.get('barre')); dire('démarrages',marques())
    cas('2-absent',r'C:\absent\Depart.exe',20,absent)
    X=T+r'\prog'; os.makedirs(X,exist_ok=True); L=lambda exe: f'cmd.exe /d /c "{exe}" || (reg.exe delete "HKCU\\{WL}" /v Shell /f & start explorer.exe)'
    revenu=lambda e: verifier('Windows est revenu tout seul',e.get('barre'))
    cas('3-ligne-de-secours, absent',L(X+r'\Absent.exe'),30,revenu)
    dire('programme',programme(X+r'\Depart.exe',r'File.AppendAllText(@"C:\essai-session\marques\Depart.txt","x ");Thread.Sleep(600000);return 0;'))
    cas('4-ligne-de-secours, présent',L(X+r'\Depart.exe'),15,lambda e: verifier('Depart tourne, sans Explorateur',any(x[0]=='Depart.exe' for x in e['programmes']) and not e['barre']))
    dire('arrêt de force',dedans('tuer','Depart.exe')); time.sleep(12); revenu(montrer('Depart arrêté'))
    dire('interdit',cmd('icacls',X+r'\Depart.exe','/deny',QUI+':(X)')); cas('5-ligne-de-secours, refusé',L(X+r'\Depart.exe'),30,revenu); cmd('icacls',X+r'\Depart.exe','/remove:d',QUI)
    open(X+r'\Depart.exe','wb').write(b'MZ abime'); cas('6-ligne-de-secours, abîmé',L(X+r'\Depart.exe'),30,revenu)
    cas('7-sans-fenêtre, absent','conhost.exe --headless '+L(X+r'\Absent.exe'),30,revenu)
    reparer(); open(Q+r'\fin','w').close()
titre('BILAN '+ETAPE); print(sum(x[0] for x in BILAN),'réussis,',sum(not x[0] for x in BILAN),'ratés'); [print('   raté :',x[1]) for x in BILAN if not x[0]]
os._exit(0)
