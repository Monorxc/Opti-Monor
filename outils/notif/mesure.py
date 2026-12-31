"""Que deviennent les notifications sans l'Explorateur ? Mesure de départ."""
from notif import *
remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); preparer_le_son(); image=os.path.abspath('fond.png')
def tout(ou):
    titre(f'### {ou}'); dire('   état du shell',etat_shell()); dire('   dessinateur chargé par :',modules('NotificationController')); dire('   programmes',sorted({x['nom'] for x in processus() if x['nom'] in SUIVIS}))
    essai('réglage officiel du programme',lambda: TM.create_toast_notifier_with_id(AID).setting); essai('mode officiel',lambda: TM.get_default().notification_mode); dire('   calme WNF',calme_wnf()); ecouter()
    t=time.time(); regarder(f'{ou} simple',xml(racine='launch="x=1"'),9); dire('   SON lu par :',lectures_du_son(t))
    t=time.time(); regarder(f'{ou} muette',xml('Muette',apres='<audio silent="true"/>'),4); dire('   SON lu par :',lectures_du_son(t))
    regarder(f'{ou} sans bannière',xml('Sans bannière'),4,suppress_popup=True)
    regarder(f'{ou} marquée',xml('Marquée 1'),4,tag='a',group='g'); regarder(f'{ou} marquée encore',xml('Marquée 2'),4,tag='a',group='g')
    regarder(f'{ou} rappel',xml('Rappel',racine='scenario="reminder" duration="long"',visuel=f'<text placement="attribution">par essai</text><image placement="appLogoOverride" hint-crop="circle" src="file:///{image}"/><image src="file:///{image}"/>',apres='<actions><input id="t" type="text" placeHolderContent="Répondre"/><action content="Envoyer" arguments="r"/><action content="Fermer" arguments="dismiss" activationType="system"/></actions>'),5)
    ecouter()
tout('avec')
titre('réglages écrits par Windows'); [print('  ',a,b) for a,b in (('Settings',cles(r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings')),('PushNotifications',cles(r'Software\Microsoft\Windows\CurrentVersion\PushNotifications')))]
titre('la base'); [print('  ',r['name'],'|',r['sql']) for r in lire('select name,sql from sqlite_master')]; dire('journal',lire('pragma journal_mode'),{f:os.path.getsize(os.path.join(os.path.dirname(BASE),f)) for f in os.listdir(os.path.dirname(BASE)) if os.path.isfile(os.path.join(os.path.dirname(BASE),f))})
[print('  ',r) for r in lire("select * from NotificationHandler where PrimaryId=?",AID)]; essai('métadonnées',lambda: lire('select * from Metadata')); essai('réglages',lambda: lire("select s.* from HandlerSettings s join NotificationHandler h on h.RecordId=s.HandlerId where h.PrimaryId=?",AID))
q=None
def calmes(ou):
    global q
    titre(f'{ou} : ne pas déranger'); q=q or Calme()
    for m in 'PriorityOnly','Unrestricted':
        dire('   mis',m,q.mettre(m)); time.sleep(1.5); dire('   lu',q.lire(),calme_wnf()); essai('mode officiel',lambda: TM.get_default().notification_mode)
        if m=='PriorityOnly': regarder(f'{ou} calme',xml('Pendant le calme'),4)
essai('calme',lambda: calmes('avec'))
titre('### LA PLACE EST PRISE'); d=max([r['Id'] for r in lire('select Id from Notification')]+[0]); une_prise('départ'); time.sleep(4); resume(); explorateurs(); photo('prise')
tout('sans'); essai('calme',lambda: calmes('sans'))
titre('sans : bannière coupée, puis programme coupé, puis tout coupé'); S_=r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
reg(S_+'\\'+AID,'ShowBanner',0); regarder('sans, bannière coupée',xml('Bannière coupée'),3); reg(S_+'\\'+AID,'ShowBanner',None)
reg(S_+'\\'+AID,'Enabled',0); essai('réglage officiel',lambda: TM.create_toast_notifier_with_id(AID).setting); regarder('sans, programme coupé',xml('Programme coupé'),3); reg(S_+'\\'+AID,'Enabled',None)
reg(r'Software\Microsoft\Windows\CurrentVersion\PushNotifications','ToastEnabled',0); essai('réglage officiel',lambda: TM.create_toast_notifier_with_id(AID).setting); regarder('sans, tout coupé',xml('Tout coupé'),3); reg(r'Software\Microsoft\Windows\CurrentVersion\PushNotifications','ToastEnabled',1)
titre('### LE RETOUR'); avant=visibles(); t0=time.time(); commande('--quitter'); vus={}
while time.time()-t0<25:
    for w in visibles()-avant:
        if w not in vus: vus[w]=round(time.time()-t0,1)
    time.sleep(.2)
[dire('   APPARU',t,w) for w,t in vus.items()]; photo('retour'); dire('   état du shell',etat_shell()); regarder('retour simple',xml('Après le retour'),8); journal(40)
