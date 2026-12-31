"""Une notification « sans bannière » : où Windows le note-t-il ? Avec et sans l'Explorateur."""
from notif import *
reg(r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1,racine=winreg.HKEY_LOCAL_MACHINE); silence('taskkill /im WWAHost.exe /f'); remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); Calme().mettre('Unrestricted')
def tout(nom,**k):
    titre(nom); toast(xml(nom),**k); time.sleep(1.5); r=rangs()[-1]; n=r['Id']
    for t in [x['name'] for x in lire("select name from sqlite_master where type='table'")]:
        cols=[x['name'] for x in lire(f'pragma table_info([{t}])')]
        if t=='Notification': l=[r]
        elif 'NotificationId' in cols: l=lire(f'select * from [{t}] where NotificationId in (?,?)',n,r['Order'])
        elif t in('NotificationHandler','HandlerSettings','Metadata','TimedNotification'): l=lire(f'select * from [{t}] order by rowid desc limit 3')
        else: l=lire(f'select * from [{t}] order by rowid desc limit 2')
        dire('   ',t,[{a:(b if not isinstance(b,bytes) else b[-60:]) for a,b in x.items()} for x in l])
    def histoire():
        h=TM.get_default().history.get_history(AID); dire('    histoire',[(x.tag,x.suppress_popup,getattr(x,'priority',None)) for x in h])
    essai('histoire',histoire)
for ou in 'avec','sans':
    if ou=='sans': une_prise('départ'); time.sleep(4)
    tout(ou+' normale',tag='n'); tout(ou+' discrète',tag='d',suppress_popup=True); tout(ou+' prioritaire',tag='p',priority=1)
commande('--quitter')
