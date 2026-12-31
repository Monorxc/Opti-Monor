"""Le témoin : l'Explorateur de cette machine sait-il montrer une notification ? Puis la même chose sans lui, et à son retour."""
from notif import *
import subprocess, sys
remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); preparer_le_son(); image=os.path.abspath('fond.png')
def mode_neuf():
    r=subprocess.run([sys.executable,'-c','from winrt.windows.ui.notifications import ToastNotificationManager as T;print(int(T.get_default().notification_mode))'],capture_output=True,text=True); return (r.stdout or r.stderr[-200:]).strip()
def etat(q): dire('  ',q,'| shell',etat_shell(),'| calme',calme_wnf(),'| officiel',mode_neuf(),'| dessinateur',modules('NotificationController'))
def relancer():
    ps1("Stop-Process -Name explorer -Force"); time.sleep(8)
    if not [p for p in processus() if p['nom'].lower()=='explorer.exe']: subprocess.Popen('explorer.exe'); time.sleep(6)
    time.sleep(4)
def simple(q,s=7,**k):
    t=time.time(); v,_=regarder(q,xml(q,**k),s); dire('   SON lu par :',lectures_du_son(t)); return bool(v)
etat('au départ'); ok=simple('départ',4)
if not ok: relancer(); etat('Explorateur relancé'); ok=simple('relancé')
if not ok:
    q=None
    for m in 'Unrestricted','PriorityOnly','Unrestricted':
        try: q=Calme(); dire('   mis',m,q.mettre(m))
        except Exception as e: dire('   calme',e)
        time.sleep(3); etat('calme '+m)
        if m=='Unrestricted' and simple('calme '+m,5): ok=True; break
if not ok:
    reg(r'Software\Policies\Microsoft\Windows\CurrentVersion\QuietHours','Enable',0); relancer(); etat('sans heures calmes'); ok=simple('sans heures calmes')
if not ok:
    b=(C.c_ubyte*4)(); f=nt.NtUpdateWnfStateData; dire('   WNF écrit',hex(f(C.byref(WNF),b,4,None,None,0,0)&0xffffffff)); time.sleep(1); etat('WNF à zéro'); ok=simple('WNF à zéro')
if not ok:
    reg(r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings','NOC_GLOBAL_SETTING_TOASTS_ENABLED',1); reg(r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\\'[:-1]+AID,'Rank',99); reg(r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\\'[:-1]+AID,'AllowUrgentNotifications',1)
    ok=simple('urgente',racine='scenario="urgent"')
if not ok:
    ps1("Set-Date (Get-Date).AddHours(5)"); relancer(); etat('cinq heures plus tard'); ok=simple('plus tard'); ps1("Set-Date (Get-Date).AddHours(-5)")
dire('LE TÉMOIN MONTRE UNE BANNIÈRE :',ok)
rappel=dict(racine='scenario="reminder" launch="r=1"',visuel=f'<text placement="attribution">par essai</text><image placement="appLogoOverride" hint-crop="circle" src="file:///{image}"/>',apres='<actions><action content="Fermer" arguments="dismiss" activationType="system"/></actions>')
simple('rappel avec',4,**rappel); etat('avant le départ')
titre('### LA PLACE EST PRISE'); une_prise('départ'); time.sleep(4); resume(); etat('sans')
simple('sans, simple'); simple('sans, muette',4,apres='<audio silent="true"/>'); simple('sans, rappel',5,**rappel); simple('sans, urgente',5,racine='scenario="urgent"')
titre('### LE RETOUR'); avant=visibles(); t0=time.time(); commande('--quitter'); vus={}
while time.time()-t0<25:
    for w in visibles()-avant:
        if w not in vus: vus[w]=round(time.time()-t0,1)
    time.sleep(.2)
[dire('   APPARU',t,w) for w,t in vus.items()]; photo('retour'); etat('au retour'); dire('   SON lu par :',lectures_du_son(t0)); simple('après le retour')
titre('réglages : lesquels empêchent une notification d\'entrer dans la base ?'); S_=r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\\'[:-1]+AID
for n,v in ('ShowBanner',0),('ShowInActionCenter',0),('SoundFile',''),('Enabled',0):
    reg(S_,n,v); regarder(f'{n}={v!r}',xml(n),4); reg(S_,n,None)
regarder('tout remis',xml('Tout remis'),4); journal(40)
