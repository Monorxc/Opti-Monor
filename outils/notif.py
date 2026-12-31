"""Envoyer de vraies notifications, lire la base de Windows, voir qui les dessine. Machines de GitHub seulement."""
from base import *
import asyncio, sqlite3, threading, traceback
AID='Essai.OptiMonor'; CLE_SON=r'AppEvents\Schemes\Apps\.Default\Notification.Default\.Current'
BASE=os.path.join(os.environ['LOCALAPPDATA'],r'Microsoft\Windows\Notifications\wpndatabase.db')
def reg(cle,nom,val,type_=None,racine=winreg.HKEY_CURRENT_USER):
    with winreg.CreateKeyEx(racine,cle,0,winreg.KEY_SET_VALUE|winreg.KEY_WOW64_64KEY) as c:
        if val is None:
            try: winreg.DeleteValue(c,nom)
            except FileNotFoundError: pass
        else: winreg.SetValueEx(c,nom,0,type_ if type_ is not None else winreg.REG_DWORD if isinstance(val,int) else winreg.REG_SZ,val)
def cles(cle,racine=winreg.HKEY_CURRENT_USER):
    r={}
    try:
        with winreg.OpenKey(racine,cle) as c:
            i=0
            while True:
                try: n,v,_=winreg.EnumValue(c,i); r[n]=v if not isinstance(v,bytes) else v.hex()[:80]
                except OSError: break
                i+=1
            i=0
            while True:
                try: s=winreg.EnumKey(c,i)
                except OSError: break
                r['\\'+s]=cles(cle+'\\'+s,racine); i+=1
    except OSError as e: return repr(e)
    return r
from winrt.windows.ui.notifications import ToastNotificationManager as TM, ToastNotification, NotificationKinds
from winrt.windows.data.xml.dom import XmlDocument
def essai(quoi,f):
    try: r=f(); dire('  ',quoi,':',r); return r
    except Exception as e: dire('  ',quoi,': ERREUR',type(e).__name__,str(e)[:300]); return None
VIVANTES=[]
def xml(titre='Un titre',texte='Un texte',racine='',visuel='',apres=''): return f'<toast {racine}><visual><binding template="ToastGeneric"><text>{titre}</text><text>{texte}</text>{visuel}</binding></visual>{apres}</toast>'
def toast(x,aid=AID,**k):
    d=XmlDocument(); d.load_xml(x); t=ToastNotification(d); t0=time.time()
    for a,v in k.items(): setattr(t,a,v)
    t.add_failed(lambda s,e: dire(f'      évènement Failed +{time.time()-t0:.2f}',getattr(e,'error_code',None)))
    t.add_dismissed(lambda s,e: dire(f'      évènement Dismissed +{time.time()-t0:.2f}',e.reason))
    t.add_activated(lambda s,e: dire(f'      évènement Activated +{time.time()-t0:.2f}'))
    n=TM.create_toast_notifier_with_id(aid); n.show(t); VIVANTES.append((n,t)); return t0
def lire(q,*a):
    c=sqlite3.connect('file:'+BASE.replace('\\','/')+'?mode=ro',uri=True,timeout=2)
    try: c.row_factory=sqlite3.Row; return [dict(x) for x in c.execute(q,a)]
    finally: c.close()
def rangs(aid=AID): return lire("select n.* from Notification n join NotificationHandler h on h.RecordId=n.HandlerId where h.PrimaryId=? order by n.Id",aid)
class Veille:
    """Ce qui prévient : le dossier de la base, le registre, et le numéro de version de la base."""
    def __init__(s):
        s.fin=False; s.v=[]; s.t=[threading.Thread(target=s.dossier,args=(n,x),daemon=True) for n,x in(('écriture',0x10),('taille',8),('nom',1))]+[threading.Thread(target=s.registre,args=(c,),daemon=True) for c in(r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings',r'Software\Microsoft\Windows\CurrentVersion\PushNotifications')]+[threading.Thread(target=s.version,daemon=True)]; [x.start() for x in s.t]; time.sleep(.5)
    def dossier(s,n,x):
        k.FindFirstChangeNotificationW.restype=C.c_void_p; k.FindFirstChangeNotificationW.argtypes=[W.LPCWSTR,W.BOOL,W.DWORD]; k.FindNextChangeNotification.argtypes=[C.c_void_p]
        h=k.FindFirstChangeNotificationW(os.path.dirname(BASE),False,x)
        while not s.fin:
            if k.WaitForSingleObject(h,500)==0: s.v.append((time.time(),'dossier '+n)); k.FindNextChangeNotification(h)
    def registre(s,c):
        a=C.WinDLL('advapi32'); a.RegNotifyChangeKeyValue.argtypes=[C.c_void_p,W.BOOL,W.DWORD,C.c_void_p,W.BOOL]; k.CreateEventW.restype=C.c_void_p; e=k.CreateEventW(None,0,0,None)
        try: h=winreg.OpenKey(winreg.HKEY_CURRENT_USER,c,0,winreg.KEY_NOTIFY)
        except OSError: return
        a.RegNotifyChangeKeyValue(h.handle,True,5,e,True)
        while not s.fin:
            if k.WaitForSingleObject(e,500)==0: s.v.append((time.time(),'registre '+c.rsplit('\\',1)[1])); a.RegNotifyChangeKeyValue(h.handle,True,5,e,True)
    def version(s):
        c=sqlite3.connect('file:'+BASE.replace('\\','/')+'?mode=ro',uri=True); d=None; m=None
        while not s.fin:
            try:
                x=c.execute('pragma data_version').fetchone()[0]
                if x!=d:
                    y=c.execute('select max(Id),count(*) from Notification').fetchone()
                    if d is not None: s.v.append((time.time(),f'base {y}' if y!=m else 'base changée ailleurs'))
                    d,m=x,y
            except sqlite3.Error as e: s.v.append((time.time(),'base '+str(e)))
            time.sleep(.02)
    def depuis(s,t0):
        r={}
        for t,q in s.v:
            if t>=t0-.01: r.setdefault(q,[]).append(round(t-t0,2))
        return {q:(v if len(v)<8 else v[:6]+['… '+str(len(v))]) for q,v in r.items()}
def visibles():
    c={x['pid']:x['nom'] for x in processus()}; r=set()
    for f in fenetres():
        x=rect(f)
        if x[2]-x[0]>4 and x[3]-x[1]>4 and not masquee(f): r.add((classe(f),texte(f)[:50],x,c.get(pid_de(f))))
    return r
def regarder(quoi,x,s=8,**k):
    """Envoie, puis note ce qui apparaît à l'écran, dans la base et ce qui prévient."""
    avant=visibles(); ids={r['Id'] for r in rangs()}; v=Veille(); titre(quoi); t0=toast(x,**k); vus={}; prise_=False
    while time.time()-t0<s:
        for w in visibles()-avant:
            if w not in vus: vus[w]=round(time.time()-t0,2)
        if not prise_ and time.time()-t0>2: photo(quoi.replace(' ','-')[:40]); prise_=True
        time.sleep(.15)
    for w,t in vus.items(): dire('   APPARU',t,w)
    if not vus: dire('   RIEN DE NOUVEAU à l\'écran')
    n=[r for r in rangs() if r['Id'] not in ids]; dire('   dans la base :',len(n)); [print('      ',{a:(b if not isinstance(b,bytes) else b.decode('utf-8','replace')[:700]) for a,b in r.items()}) for r in n]
    v.fin=True; print('      prévenus :',v.depuis(t0),flush=True); time.sleep(.6); return vus,n
def version_windows():
    c=cles(r'SOFTWARE\Microsoft\Windows NT\CurrentVersion',winreg.HKEY_LOCAL_MACHINE) if False else {}
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,r'SOFTWARE\Microsoft\Windows NT\CurrentVersion') as c: return {n:winreg.QueryValueEx(c,n)[0] for n in('ProductName','DisplayVersion','CurrentBuild','UBR','EditionID')}
class GUID(C.Structure): _fields_=[('a',C.c_uint32),('b',C.c_uint16),('c',C.c_uint16),('d',C.c_ubyte*8)]
def gu(s): x=GUID(); o.CLSIDFromString(C.c_wchar_p(s),C.byref(x)); return x
def etat_shell(): e=C.c_int(-1); r=sh.SHQueryUserNotificationState(C.byref(e)); f=u.FindWindowExW(None,None,'Shell_TrayWnd',None); x=C.c_size_t(99); u.SendMessageTimeoutW(f,0x4EF,0,0,2,1000,C.byref(x)); return hex(r&0xffffffff),e.value,'0x4EF ->',x.value
WNF=C.c_uint64(0xd83063ea3bf1c75)
def calme_wnf():
    b=(C.c_ubyte*64)(); t=C.c_ulong(64); s=C.c_ulong(); r=nt.NtQueryWnfStateData(C.byref(WNF),None,None,C.byref(s),b,C.byref(t)); return hex(r&0xffffffff),bytes(b[:t.value]).hex(),s.value
class Calme:
    """Le réglage « Ne pas déranger », pour l'essai seulement."""
    def __init__(s):
        o.CoInitializeEx(None,0); s.p=C.c_void_p(); r=o.CoCreateInstance(C.byref(gu('{f53321fa-34f8-4b7f-b9a3-361877cb94cf}')),None,4,C.byref(gu('{6bff4732-81ec-4ffb-ae67-b6c1bc29631f}')),C.byref(s.p)); dire('   réglage du calme :',hex(r&0xffffffff))
    def appel(s,n,*a): vt=C.cast(C.cast(s.p,C.POINTER(C.c_void_p))[0],C.POINTER(C.c_void_p)); return C.WINFUNCTYPE(C.c_long,C.c_void_p,*[C.c_void_p]*len(a))(vt[n])(s.p,*a)&0xffffffff
    def lire(s): x=C.c_wchar_p(); r=s.appel(3,C.cast(C.byref(x),C.c_void_p)); return hex(r),x.value
    def mettre(s,q): return hex(s.appel(4,C.cast(C.c_wchar_p('Microsoft.QuietHoursProfile.'+q),C.c_void_p)))
def modules(m): return ps1(f"Get-Process | Where-Object {{ $_.Modules.ModuleName -match '{m}' }} | ForEach-Object {{ $_.Name+' '+$_.Id }}",60).replace('\r\n',', ')
def ecouter():
    from winrt.windows.ui.notifications.management import UserNotificationListener as L
    l=L.current; dire('   écouteur officiel, accès :',l.get_access_status())
    async def f():
        a=await l.request_access_async(); dire('   écouteur officiel, demandé :',a); v=await l.get_notifications_async(NotificationKinds.TOAST); dire('   écouteur officiel, lues :',len(list(v)))
        for n in list(v)[-3:]:
            try: b=n.notification.visual.get_binding('ToastGeneric'); print('       ',n.id,n.app_info.display_info.display_name if n.app_info else None,[t.text for t in b.get_text_elements()] if b else None)
            except Exception as e: print('       ',n.id,repr(e)[:200])
        return True
    essai('écouteur',lambda: asyncio.run(asyncio.wait_for(f(),20)))
    essai('écouteur, évènement',lambda: l.add_notification_changed(lambda s,e: dire('      ÉCOUTEUR prévenu',e.change_kind,e.user_notification_id)))
SONS=[]
def preparer_le_son():
    """Un son à nous, dont chaque lecture est notée par Windows avec le nom du programme."""
    f=r'C:\essai\son.wav'; os.makedirs(r'C:\essai',exist_ok=True); shutil.copy(os.path.join(os.environ['SystemRoot'],r'Media\Windows Notify System Generic.wav'),f); reg(CLE_SON,'',f)
    dire('son :',ps1(r"""net start Audiosrv 2>&1|Out-Null;auditpol /set /subcategory:"{0CCE921D-69AE-11D9-BED3-505054503030}" /success:enable;$a=Get-Acl C:\essai\son.wav -Audit;$a.AddAuditRule((New-Object Security.AccessControl.FileSystemAuditRule('Everyone','ReadData','Success')));Set-Acl C:\essai\son.wav $a;(Get-Acl C:\essai\son.wav -Audit).Audit.Count;(Get-Service Audiosrv).Status""",180)); 
def lectures_du_son(depuis):
    r=ps1(f"Get-WinEvent -FilterHashtable @{{LogName='Security';Id=4663;StartTime=[DateTimeOffset]::FromUnixTimeMilliseconds({int(depuis*1000)}).LocalDateTime}} -ErrorAction SilentlyContinue | Where-Object {{$_.Properties[6].Value -like '*son.wav'}} | ForEach-Object {{ $_.TimeCreated.ToString('HH:mm:ss')+' '+$_.Properties[11].Value }}",60); return r or 'personne'
def inscrire(aid=AID,nom='Essai de notification',**k):
    reg(r'Software\Classes\AppUserModelId\\'[:-1]+aid,'DisplayName',nom)
    for a,b in k.items(): reg(r'Software\Classes\AppUserModelId\\'[:-1]+aid,a,b)
