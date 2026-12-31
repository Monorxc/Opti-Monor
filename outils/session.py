"""De vraies ouvertures de session, sur un compte neuf d'une machine jetable de GitHub : bureau à distance de la machine vers elle-même (127.0.0.2),
le pare-feu reste fermé. Le mot de passe est tiré au hasard et n'est jamais écrit dans le journal."""
from commun import *
import json,secrets,shutil,glob,re
RIEN=dict(stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); T=r'C:\essai-session'; Q=T+r'\demandes'; F=T+r'\photos'; MQ=T+r'\marques'; O=T+r'\outils'; X=T+r'\prog'; QUI='essai'; ICI=os.path.dirname(os.path.abspath(__file__))
WL=r'Software\Microsoft\Windows NT\CurrentVersion\Winlogon'; R_=r'Software\Microsoft\Windows\CurrentVersion'
BILAN=[]
def verifier(quoi,ok,detail=''): ok=bool(ok) or isinstance(ok,float); BILAN.append((ok,quoi)); dire('OK    ' if ok else 'ECHEC ',quoi,detail); return ok
def bilan(): titre('BILAN'); print(sum(x[0] for x in BILAN),'réussis,',sum(not x[0] for x in BILAN),'ratés'); [print('   raté :',x[1]) for x in BILAN if not x[0]]
def cmd(*c,t=60,long=300):
    try: r=S.run(list(c),stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=t); return r.returncode,r.stdout.decode('utf-8','replace').strip()[:long]
    except S.TimeoutExpired: return 'trop long',''
def cle(h,c,n,v,ty=winreg.REG_DWORD):
    with winreg.CreateKeyEx(h,c,0,winreg.KEY_SET_VALUE|winreg.KEY_WOW64_64KEY) as x: winreg.SetValueEx(x,n,0,ty,v)
LM=winreg.HKEY_LOCAL_MACHINE; CU=winreg.HKEY_CURRENT_USER
class SES(C.Structure): _fields_=[('id',W.DWORD),('nom',W.LPWSTR),('etat',C.c_int)]
ts=C.WinDLL('wtsapi32'); ts.WTSQuerySessionInformationW.argtypes=[C.c_void_p,W.DWORD,C.c_int,C.POINTER(W.LPWSTR),C.POINTER(W.DWORD)]
def sessions():
    v=C.POINTER(SES)(); n=W.DWORD(); ts.WTSEnumerateSessionsW(None,0,1,C.byref(v),C.byref(n)); r=[]
    for x in v[:n.value]: s=W.LPWSTR(); m=W.DWORD(); ts.WTSQuerySessionInformationW(None,x.id,5,C.byref(s),C.byref(m)); r.append((x.id,s.value or '',x.nom,x.etat))
    return r
def la_session(): return next((x[0] for x in sessions() if x[1].lower()==QUI),None)
NO=[0]
def demander(commande,s=None,attente=10,**p):
    s=s if s is not None else la_session()
    if s is None: return dict(erreur='pas de session')
    NO[0]+=1; f=os.path.join(Q,f'{NO[0]:04}'); json.dump(dict(session=s,commande=commande,**p),open(f+'.tmp0','w')); os.replace(f+'.tmp0',f+'.json')
    if attendre(lambda: os.path.exists(f+'.reponse'),attente) is None: return dict(erreur='SYSTEM muet')
    time.sleep(.05); return json.load(open(f+'.reponse'))
def dedans(ordre,*a,attente=25,suivre=False,**p):
    """Un ordre exécuté dans la session d'essai, avec les seuls droits de ce compte."""
    NO[0]+=1; f=os.path.join(Q,f'r{NO[0]:04}'); r=demander(S.list2cmdline([sys.executable,os.path.join(O,'dedans.py'),F,f,ordre,*map(str,a)]),**p)
    if 'erreur' in r: return r
    def lire(t):
        if attendre(lambda: os.path.exists(f),t) is None: return dict(erreur='pas de réponse')
        for n in range(40): # un autre programme le regarde parfois juste à cet instant
            try: return json.load(open(f,encoding='utf-8'))
            except PermissionError: time.sleep(.1)
        return dict(erreur='réponse tenue')
    return lire if suivre else lire(attente)
def photo_session(n,**p): r=dedans('photo',n,**p); dire('photo',n,r); [shutil.copy(x,SORTIE) for x in glob.glob(os.path.join(F,n+'.png'))]; return r
def montrer(quoi):
    e=dedans('etat'); dire('ÉTAT',quoi)
    if 'erreur' in e: dire('  ',e); return {**dict(interface=None,barre=None,notre=None,programmes=[],fenetres=[]),**e}
    print('   interface',e['interface'],'| barre de Windows',e['barre'],'| la nôtre',e['notre'],'| devant',e['devant']); print('   programmes',' '.join(f'{a}<{b}:{c}' for a,b,c in e['programmes'])); [print('   fenêtre',x) for x in e['fenetres'][:14]]; return e
a_=C.WinDLL('netapi32')
class U1(C.Structure): _fields_=[('nom',W.LPWSTR),('mdp',W.LPWSTR),('age',W.DWORD),('priv',W.DWORD),('dossier',W.LPWSTR),('mot',W.LPWSTR),('drapeaux',W.DWORD),('script',W.LPWSTR)]
class M3(C.Structure): _fields_=[('nom',W.LPWSTR)]
def groupe(sid):
    b=C.create_unicode_buffer(256); d=C.create_unicode_buffer(256); n=W.DWORD(256); m=W.DWORD(256); x=W.DWORD(); q=C.c_void_p(); av=C.WinDLL('advapi32'); av.ConvertStringSidToSidW(sid,C.byref(q)); av.LookupAccountSidW(None,q,b,C.byref(n),d,C.byref(m),C.byref(x)); return b.value
def preparer(admin=False):
    titre('Préparer la machine'); [os.makedirs(x,exist_ok=True) for x in (Q,F,MQ,O,X)]; [shutil.copy(x,O) for x in glob.glob(os.path.join(ICI,'*.py'))]
    cmd('icacls',T,'/grant','*S-1-5-32-545:(OI)(CI)M','/T'); cmd('icacls',os.path.dirname(sys.executable),'/grant','*S-1-5-32-545:(OI)(CI)RX','/T',t=120)
    dire('déjà ouvertes',sessions(),'moi',os.environ['USERNAME'],'admin',sh.IsUserAnAdmin()); mdp='Aa1!'+secrets.token_hex(12); SECRET.append(mdp)
    x=W.DWORD(); r=a_.NetUserAdd(None,1,C.byref(U1(QUI,mdp,0,1,None,None,0x10201,None)),C.byref(x)); m=M3(os.environ['COMPUTERNAME']+'\\'+QUI)
    dire('compte',r,x.value,[(n,a_.NetLocalGroupAddMembers(None,n,3,C.byref(m),1)) for n in [groupe('S-1-5-32-545'),groupe('S-1-5-32-555')]+([groupe('S-1-5-32-544')] if admin else [])],cmd('setx','/M','GITHUB_ACTIONS','true')[0])
    cle(LM,r'SYSTEM\CurrentControlSet\Control\Terminal Server','fDenyTSConnections',0)
    cle(LM,r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1); cle(LM,R_+r'\Policies\System','EnableFirstLogonAnimation',0); cle(LM,R_+r'\Policies\System','SoftwareSASGeneration',1)
    # Le journal de Windows note chaque programme ouvert, avec sa commande et son père : rien n'échappe, même ce qui ne dure qu'un instant.
    cle(LM,R_+r'\Policies\System\Audit','ProcessCreationIncludeCmdLine_Enabled',1); dire('audit',cmd('auditpol','/set','/subcategory:{0CCE922B-69AE-11D9-BED3-505054503030}','/success:enable'),cmd('auditpol','/set','/subcategory:{0CCE922C-69AE-11D9-BED3-505054503030}','/success:enable'),cmd('wevtutil','sl','Security','/ms:134217728'))
    cle(CU,r'Software\Microsoft\Terminal Server Client','AuthenticationLevelOverride',0); cle(CU,r'Software\Microsoft\Terminal Server Client\LocalDevices','127.0.0.2',0x4c)
    dire('service',cmd('powershell','-NoProfile','-Command','Set-Service TermService -StartupType Manual; Start-Service TermService; (Get-Service TermService).Status'),'identité',cmd('cmdkey','/generic:TERMSRV/127.0.0.2','/user:'+os.environ['COMPUTERNAME']+'\\'+QUI,'/pass:'+mdp)[0])
    dire('SYSTEM',cmd('schtasks','/create','/f','/tn','essai-systeme','/ru','SYSTEM','/sc','once','/st','00:00','/tr',f'"{sys.executable}" {O}\\systeme.py {Q}')[0],cmd('schtasks','/run','/tn','essai-systeme')[0])
CLIENT=sys.getwindowsversion().product_type==1
# Windows 11 n'accepte qu'une personne à la fois, et demande à celle de la console. Là, la session s'ouvre donc sur la console elle-même, par
# l'ouverture automatique de Windows ; la personne de la machine de GitHub laisse l'écran, ses programmes continuent.
SECRET=[]
def ouverture_auto(oui):
    for n,v in (('AutoAdminLogon','1' if oui else '0'),('ForceAutoLogon','1' if oui else '0'),('DefaultUserName',QUI),('DefaultDomainName',os.environ['COMPUTERNAME']),('DefaultPassword',SECRET[0])): cle(LM,r'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon',n,v,1)
    cmd('reg','delete',r'HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon','/v','AutoLogonCount','/f')
def console(): k.WTSGetActiveConsoleSessionId.restype=W.DWORD; return k.WTSGetActiveConsoleSessionId()
def ouvrir_console(t,guet):
    ouverture_auto(True); d=time.time(); g_=None; essais=0; dernier=0
    while time.time()-d<t:
        s=la_session()
        if s is not None:
            if MAJ[0]: MAJ[0]=False; dedans('maj','20',suivre=True)
            if guet and g_ is None:
                x=dedans('guetter',guet,suivre=True)
                if callable(x): g_=x
            if any(x['ses']==s and x['nom'].lower() in('userinit.exe','explorer.exe','cmd.exe','depart.exe','barre.exe') for x in processus()): break
        elif time.time()-dernier>20 and essais<6: essais+=1; c=console(); r=cmd('tsdiscon',str(c)); dernier=time.time(); dire('   console laissée',c,r,sessions()) if essais>1 or len(MSTSC)<2 else 0; MSTSC.append(1)
        time.sleep(.1)
    s=la_session(); ouverture_auto(False)
    if s is None: dire('PAS DE SESSION',f'{time.time()-d:.1f} s',sessions()); return None,None
    dire('session',s,f'sur la console, en {time.time()-d:.1f} s'); return time.time(),g_
def ouvrir_session(t=75,guet=0):
    """Ouvre la session ; rend l'heure où elle a commencé et ce qu'a vu le guetteur."""
    if CLIENT: return ouvrir_console(t,guet)
    p=S.Popen(['mstsc.exe','/v:127.0.0.2','/w:1024','/h:700'],**RIEN); d=time.time(); vu=set(); g_=None
    while time.time()-d<t:
        s=la_session()
        if s is not None:
            if MAJ[0]: MAJ[0]=False; dedans('maj','20',suivre=True)
            if guet and g_ is None:
                x=dedans('guetter',guet,suivre=True)
                if callable(x): g_=x
            if any(x['ses']==s and x['nom'].lower() in('userinit.exe','explorer.exe','cmd.exe','depart.exe','barre.exe') for x in processus()): break
        for f in fenetres():
            if nom_de(pid_de(f)).lower()=='mstsc.exe':
                c=(classe(f),texte(f))
                if c not in vu:
                    vu.add(c); dits=[]; h=None
                    while True:
                        h=u.FindWindowExW(f,h,None,None)
                        if not h: break
                        dits.append((classe(h),texte(h)[:160]))
                    if len(MSTSC)<6: MSTSC.append(1); dire('   mstsc :',c,dits); photo(f'mstsc-{len(MSTSC)}')
                if classe(f)=='#32770':
                    for b in ('&Yes','Co&nnect','&Connect'):
                        h=u.FindWindowExW(f,None,'Button',b); h and u.PostMessageW(h,0xF5,0,0)
        time.sleep(.1)
    s=la_session()
    if s is None: dire('PAS DE SESSION',f'{time.time()-d:.1f} s',sessions()); photo('sans-session'); return None,None
    dire('session',s,f'en {time.time()-d:.1f} s'); return time.time(),g_
MSTSC=[]; MAJ=[False] # tenir Maj dès que la session existe
def fermer_session(t=60):
    s=la_session()
    if s is not None: cmd('logoff',str(s),t=t)
    r=attendre(lambda: la_session() is None,t); dire('session fermée',r); cmd('taskkill','/im','mstsc.exe','/f'); time.sleep(2); return r
def marques(vider=True):
    """Quels programmes de démarrage ont tourné, combien de fois."""
    v=sorted(glob.glob(MQ+r'\*.txt'),key=os.path.getmtime); r={os.path.basename(x)[:-4]:' '.join(open(x,errors='replace').read().split()) for x in v}; vider and [os.remove(x) for x in v]; return r
def evenements(depuis,combien=70):
    """Les programmes ouverts depuis cette heure, d'après le journal de Windows : (secondes, nom, commande, père)."""
    ms=int((time.time()-depuis)*1000); c,b=cmd('wevtutil','qe','Security',f'/q:*[System[(EventID=4688) and TimeCreated[timediff(@SystemTime) <= {ms}]]]','/f:xml',long=1<<26); r=[]
    for e in re.findall(r'<Event .*?</Event>',b,re.S):
        g=lambda n: (re.search(f"Name='{n}'>([^<]*)<",e) or ['',''])[1].replace('&quot;','"').replace('&amp;','&').replace('&gt;','>').replace('&lt;','<'); h=re.search(r"SystemTime='([^']+)'",e)[1]
        import datetime; q=datetime.datetime.strptime(h[:26].rstrip('Z'),'%Y-%m-%dT%H:%M:%S.%f').replace(tzinfo=datetime.timezone.utc).timestamp()
        r.append((q,os.path.basename(g('NewProcessName')).lower(),g('CommandLine'),os.path.basename(g('ParentProcessName')).lower(),g('SubjectUserName').lower(),g('TargetUserName').lower()))
    return r
def vies(depuis):
    """Chaque programme ouvert depuis cette heure : né, nom, commande, numéro, père, puis fini à, avec quel code."""
    import datetime; ms=int((time.time()-depuis)*1000); c,b=cmd('wevtutil','qe','Security',f'/q:*[System[(EventID=4688 or EventID=4689) and TimeCreated[timediff(@SystemTime) <= {ms}]]]','/f:xml',long=1<<27); r=[]; ici={}
    for e in re.findall(r'<Event .*?</Event>',b,re.S):
        g=lambda n: (re.search(f"Name='{n}'>([^<]*)<",e) or ['',''])[1].replace('&quot;','"').replace('&amp;','&').replace('&gt;','>').replace('&lt;','<')
        q=datetime.datetime.strptime(re.search(r"SystemTime='([^']+)'",e)[1][:26].rstrip('Z'),'%Y-%m-%dT%H:%M:%S.%f').replace(tzinfo=datetime.timezone.utc).timestamp()
        if '>4688<' in e: v=dict(ne=q,nom=os.path.basename(g('NewProcessName')).lower(),commande=g('CommandLine'),pid=g('NewProcessId'),pere=g('ProcessId'),de=os.path.basename(g('ParentProcessName')).lower(),fin=None,code=None); r.append(v); ici[v['pid']]=v
        elif g('ProcessId') in ici: ici[g('ProcessId')].update(fin=q,code=g('Status'))
    return r
IGNORES={'python.exe','conhost.exe','svchost.exe','csrss.exe','fontdrvhost.exe','dwm.exe','logonui.exe','mstsc.exe','wevtutil.exe','logoff.exe','taskkill.exe','tasklist.exe','wmiprvse.exe','powershell.exe','dllhost.exe'}
def arbre(depuis,combien=45,ignorer=IGNORES):
    v=[x for x in evenements(depuis) if QUI in(x[4],x[5]) or x[3] in('winlogon.exe','userinit.exe')]; z=next((x[0] for x in v if x[1]=='userinit.exe'),depuis)
    print('   programmes ouverts, en secondes après userinit :'); [print(f'      {q-z:7.2f} {n:28} < {p:18} {c[:230]}') for q,n,c,p,_,_ in v if n not in ignorer][:combien]; return z,v
def poser_marques(mien=True):
    """Un petit programme dans chaque endroit que l'Explorateur lit à l'ouverture. « COUPE » : éteint dans le Gestionnaire des tâches."""
    m=lambda n: f'cmd.exe /d /c cd>>{MQ}\\{n}.txt'; non=bytes([3]+[0]*11); W32=r'Software\WOW6432Node\Microsoft\Windows\CurrentVersion'
    if mien: dire('marques',[dedans('ecrire',R_+c,n,m(f)) for c,n,f in ((r'\Run','em','U-Run'),(r'\Run','coupe','U-Run-COUPE'),(r'\RunOnce','em','U-RunOnce'),(r'\RunOnce','!em2','U-RunOnce-point'))],dedans('ecrire',R_+r'\Explorer\StartupApproved\Run','coupe',non.hex(),'3'),dedans('ecrire',R_+r'\Explorer\StartupApproved\StartupFolder','U-Demarrage-COUPE.cmd',non.hex(),'3'))
    cle(LM,R_+r'\Run','em',m('M-Run'),1); cle(LM,R_+r'\RunOnce','em',m('M-RunOnce'),1); cle(LM,W32+r'\Run','em32',m('M-Run32'),1); cle(LM,W32+r'\RunOnce','em32',m('M-RunOnce32'),1)
    cle(LM,R_+r'\Run','coupe',m('M-Run-COUPE'),1); cle(LM,R_+r'\Explorer\StartupApproved\Run','coupe',non,3); cle(LM,W32+r'\Run','coupe32',m('M-Run32-COUPE'),1); cle(LM,R_+r'\Explorer\StartupApproved\Run32','coupe32',non,3); cle(LM,R_+r'\Explorer\StartupApproved\StartupFolder','M-Demarrage-COUPE.cmd',non,3)
    D={'M':os.environ['ProgramData']+r'\Microsoft\Windows\Start Menu\Programs\Startup','U':rf'C:\Users\{QUI}\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup'}
    for q,d in D.items():
        os.makedirs(d,exist_ok=True)
        for n in ('Demarrage','Demarrage-COUPE'): open(rf'{d}\{q}-{n}.cmd','w').write('@'+m(f'{q}-{n}')+'\n')
        ps1(f"$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{d}\\{q}-raccourci.lnk');$s.TargetPath='cmd.exe';$s.Arguments='/d /c cd>>{MQ}\\{q}-Demarrage-lnk.txt';$s.Save()")
def programme(ou,corps):
    f=T+r'\p.cs'; open(f,'w').write('using System;using System.Threading;using System.IO;using System.Diagnostics;using System.Runtime.InteropServices;class P{[DllImport("user32.dll")]static extern bool SetShellWindow(IntPtr f);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr CreateWindowExW(int e,string c,string t,int s,int x,int y,int l,int h,IntPtr p,IntPtr m,IntPtr i,IntPtr z);static int Main(string[] a){'+corps+'}}'); r=os.path.join(os.environ['SystemRoot'],'Microsoft.NET')
    c=[os.path.join(r,a,'v4.0.30319','csc.exe') for a in('Framework64','FrameworkArm64','Framework')]; return cmd([x for x in c if os.path.exists(x)][0],'/nologo','/target:winexe','/out:'+ou,f)
def fin(): open(Q+r'\fin','w').close()
