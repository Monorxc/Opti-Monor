"""Que remontre l'Explorateur en revenant, et comment l'éviter sans rien effacer ?"""
from notif import *
from winrt.windows.ui.notifications.management import UserNotificationListener as L
reg(r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1,racine=winreg.HKEY_LOCAL_MACHINE); silence('taskkill /im WWAHost.exe /f'); remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); inscrire('Essai.Deux','Deuxième programme')
def bannieres():
    r=[]; f=None
    while True:
        f=u.FindWindowExW(None,f,'Windows.UI.Core.CoreWindow',None)
        if not f: return r
        x=rect(f)
        if u.IsWindowVisible(f) and not masquee(f) and x[3]-x[1]>40 and x[2]-x[0]>150 and nom_de(pid_de(f))=='ShellExperienceHost.exe': r.append(x)
q=Calme()
def oobe(): return [(classe(f),texte(f),rect(f)) for f in fen('Shell_OOBEProxy')+fen('ApplicationFrameWindow') if not masquee(f)]
def voir(quoi,s,fin=None):
    """Compte ce que Windows montre, changement par changement."""
    t=time.time(); avant=None; vues=0; n=0; premier=None
    while time.time()-t<s:
        b=bannieres()
        if b!=avant:
            if b and not avant: vues+=1; premier=premier or round(time.time()-t,1)
            avant=b
        if n<4 and time.time()-t>(2.5,8,16,24)[n]: n+=1; photo(f'{quoi}-{n}'.replace(' ','-'))
        time.sleep(.1)
    dire(f'   {quoi} : bannières vues',vues,'première',premier,'à la fin',bannieres(),'oobe',oobe())
q.mettre('Unrestricted'); time.sleep(3); titre('témoin'); toast(xml('Témoin')); voir('témoin',9)
def tour(nom,avant=None,apres=None,n=8,ecart=12):
    titre('### '+nom); une_prise('départ'); time.sleep(3); t0=time.time(); d=max([r['Id'] for r in lire('select Id from Notification')]+[0])
    for i in range(n): toast(xml(f'{nom} {i+1}/{n}'),('Essai.OptiMonor','Essai.Deux')[i%2],tag=f't{i}'); time.sleep(ecart)
    if avant: avant(d)
    dire('   retour, la plus vieille a',round(time.time()-t0),'s'); commande('--quitter')
    if apres: apres()
    voir(nom,45); dire('   encore dans la liste de Windows :',len([r for r in lire('select Id from Notification where Id>?',d)])); dire('   calme',q.lire(),calme_wnf()[1])
tour('sans rien faire')
def calmer(d): dire('   calme mis',q.mettre('PriorityOnly'),q.lire())
def rendre(): attendre(explorateur_la,20); time.sleep(6); photo('pendant-le-calme'); dire('   calme rendu',q.mettre('Unrestricted'),q.lire())
essai('avec le calme',lambda: tour('calme un moment',calmer,rendre,5,6))
def retirer(d):
    l=L.current; v=[r['Id'] for r in lire('select Id from Notification where Id>?',d)]
    async def f(): await l.request_access_async(); w=list(await l.get_notifications_async(NotificationKinds.TOAST)); dire('   écouteur : numéros',[x.id for x in w][:9],'base',v); [l.remove_notification(x.id) for x in w]
    asyncio.run(f())
essai('retirées',lambda: tour('retirées par la voie officielle',retirer,None,4,4))
titre('une neuve après'); toast(xml('Neuve')); voir('neuve',9); journal(20)
