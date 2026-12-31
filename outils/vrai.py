"""La vraie barre, sans l'Explorateur, devant de vraies notifications d'essai."""
from notif import *
reg(r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1,racine=winreg.HKEY_LOCAL_MACHINE); silence('taskkill /im WWAHost.exe /f'); remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); preparer_le_son()
MARGE_BAS=96; CARTE,LISTE='Barre Opti Monor - notification','Barre Opti Monor - liste des notifications'; S_=r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
def la(t): f=u.FindWindowExW(None,None,None,t); return f if f and u.IsWindowVisible(f) else None
def bannieres():
    r=[]; f=None
    while True:
        f=u.FindWindowExW(None,f,'Windows.UI.Core.CoreWindow',None)
        if not f: return r
        x=rect(f)
        if u.IsWindowVisible(f) and not masquee(f) and x[3]-x[1]>40 and x[2]-x[0]>150 and nom_de(pid_de(f))=='ShellExperienceHost.exe': r.append(x)
# Un programme témoin : il note ce que Windows lui rend au clic.
APPEL='{6E0F6B52-4E55-4B0B-9B1E-0C7A1D5F2A11}'; REC=r'C:\essai\recu.txt'
def temoin():
    shutil.copy('prog/temoin.exe',r'C:\essai\temoin.exe'); reg('Software\\Classes\\CLSID\\'+APPEL+'\\LocalServer32','',r'"C:\essai\temoin.exe" -ToastActivated'); inscrire('Essai.Clic','Programme à cliquer',CustomActivator=APPEL)
def recu():
    try: r=open(REC).read(); os.remove(REC); return r
    except OSError: return ''
def ou(x,y): return int(x)&0xffff|int(y)<<16
def ecart():
    """Du bas de la fenêtre des cartes à la carte du bas : 66 au-dessus de la barre, 12 quand elle est repliée."""
    g=C.windll.gdi32; g.CreateRectRgn.restype=C.c_void_p; g.GetRgnBox.argtypes=[C.c_void_p,C.c_void_p]; g.DeleteObject.argtypes=[C.c_void_p]; u.GetWindowRgn.argtypes=[C.c_void_p,C.c_void_p]; f=u.FindWindowExW(None,None,None,CARTE+' - souris')
    if not f: return 66
    h=g.CreateRectRgn(0,0,0,0); n=u.GetWindowRgn(f,h); b=W.RECT(); g.GetRgnBox(h,C.byref(b)); g.DeleteObject(h); x=rect(f); return (x[3]-x[1])-b.bottom if n else 66
def cliquer(m=0x202):
    f=la(CARTE)
    if not f: return False
    r=rect(f); u.PostMessageW(f,m,0,ou((r[2]-r[0])-200,(r[3]-r[1])-ecart()-54)); return True
def une(quoi,x,attendue,s=2.2,aid=AID,son=None,garder=False,**k):
    titre(quoi); t=time.time(); toast(x,aid,**k); d=attendre(lambda:la(CARTE),s,.02); verifier(f'{quoi} : '+('la carte arrive' if attendue else 'pas de carte'),bool(d)==attendue,f'{d} s'); time.sleep(.9)
    photo(quoi.replace(' ','-').replace(',','')[:40]); b=bannieres(); verifier(f'{quoi} : pas de bannière de Windows',not b,b)
    if son is not None: time.sleep(.5); v=lectures_du_son(t); verifier(f'{quoi} : son '+('une fois, par la barre' if son else 'coupé'),(v.count('Barre.exe')==1 and v.count('\n')==0) if son else v=='personne',v)
    if not garder: cliquer(0x208); attendre(lambda:not la(CARTE),3)
essai('témoin',temoin); q=Calme(); q.mettre('Unrestricted'); time.sleep(2)
titre('avec l\'Explorateur, notre barre à côté'); ecrire_ini(Remplacer=0); lancer(); time.sleep(6); toast(xml('Avec Explorateur')); time.sleep(2.5); photo('avec'); verifier('avec : aucune carte à nous',not la(CARTE)); dire('   celle de Windows',bannieres()); [toast(xml(f'Vieille {i}')) for i in range(3)]; time.sleep(6); commande('--quitter'); time.sleep(2)
titre('### LA PLACE EST PRISE'); une_prise('départ'); time.sleep(5); photo('départ'); verifier('les anciennes ne reviennent pas',not la(CARTE)); dire('   SHQueryUserNotificationState',etat_shell())
une('simple',xml('Simple'),True,son=True); une('muette',xml('Muette',apres='<audio silent="true"/>'),True,son=False)
titre('le clic'); recu(); toast(xml('À cliquer',racine='launch="ouvrir=42&amp;x=é"'),'Essai.Clic'); attendre(lambda:la(CARTE),3); time.sleep(1); cliquer(); time.sleep(5); r=recu(); verifier('le programme reçoit le clic',"[Essai.Clic|ouvrir=42&x=" in r,r); verifier('la carte est partie',not la(CARTE))
titre('un bouton'); recu(); toast(xml('Un choix',apres='<actions><action content="Oui" arguments="oui=1"/><action content="Fermer" arguments="dismiss" activationType="system"/></actions>'),'Essai.Clic'); attendre(lambda:la(CARTE),3); time.sleep(1); photo('boutons'); f=la(CARTE); x=rect(f) if f else (0,0,0,0); f and u.PostMessageW(f,0x202,0,ou((x[2]-x[0])-290,(x[3]-x[1])-MARGE_BAS)); time.sleep(5); r=recu(); verifier('le programme reçoit le bouton','[Essai.Clic|oui=1|0]' in r,r)
titre('les mêmes boutons, sans programme pour les entendre'); toast(xml('Un choix',apres='<actions><action content="Oui" arguments="oui=1"/></actions>')); attendre(lambda:la(CARTE),3); time.sleep(1); photo('sans-boutons'); cliquer(0x208); time.sleep(.6)
titre('un programme qui n\'écoute pas'); n=S.Popen(['notepad.exe']); time.sleep(4); dire('   fenêtres',[(classe(f),texte(f)) for f in fen(p='notepad.exe')])
q.mettre('PriorityOnly'); time.sleep(1.5); une('ne pas déranger',xml('Calme'),False,son=False); dire('   état',etat_shell()); q.mettre('Unrestricted'); time.sleep(1.5); verifier('et rien après coup',not la(CARTE))
reg(S_+'\\'+AID,'ShowBanner',0); une('bannière coupée',xml('Bannière coupée'),False); reg(S_+'\\'+AID,'ShowBanner',None); reg(S_+'\\'+AID,'SoundFile',''); une('son coupé',xml('Son coupé'),True,son=False); reg(S_+'\\'+AID,'SoundFile',None)
# Ce que la base en dit, et quand.
def suivre_discrete():
    t=time.time(); vu=None
    while time.time()-t<4:
        try: x=lire('select n.Id,n.Payload is not null as p,t.SuppressPopup as s,typeof(t.SuppressPopup) as y,t.Priority as r,t.NotificationId as i from Notification n left join TransientTable t on t.NotificationId=n.Id order by n.Id desc limit 1')
        except Exception as e: x=str(e)
        if x!=vu: dire(f'      +{time.time()-t:.3f} table',x); vu=x
        time.sleep(.002)
threading.Thread(target=suivre_discrete,daemon=True).start(); time.sleep(.3)
une('sans bannière demandée',xml('Discrète'),False,suppress_popup=True)
titre('la même, mise à jour'); toast(xml('Version 1'),tag='a',group='g'); attendre(lambda:la(CARTE),3); time.sleep(.6); toast(xml('Version 2'),tag='a',group='g'); time.sleep(1); photo('mise-à-jour'); cliquer(0x208); time.sleep(.6); verifier('une seule carte',not la(CARTE))
titre('retirée par son programme'); toast(xml('Retirée',racine='scenario="reminder"',apres='<actions><action content="Ok" arguments="a"/></actions>'),tag='r',group='g'); attendre(lambda:la(CARTE),3); time.sleep(.8); photo('rappel'); essai('retrait',lambda: TM.get_default().history.remove_grouped_tag_with_id('r','g',AID)); d=attendre(lambda:not la(CARTE),6); verifier('elle s\'en va aussi',d,d); cliquer(0x208)
titre('une bulle'); bulle="Add-Type -AssemblyName System.Windows.Forms,System.Drawing;$n=New-Object Windows.Forms.NotifyIcon;$n.Icon=[Drawing.SystemIcons]::Information;$n.Visible=$true;$n.Text='bulle';$n.add_BalloonTipShown({Add-Content C:\\essai\\recu.txt 'montree'});$n.add_BalloonTipClicked({Add-Content C:\\essai\\recu.txt 'cliquee'});$n.add_BalloonTipClosed({Add-Content C:\\essai\\recu.txt 'fermee'});$n.ShowBalloonTip(5000,'Titre de bulle','Texte de bulle','Info');$t=Get-Date;while(((Get-Date)-$t).TotalSeconds -lt 12){[Windows.Forms.Application]::DoEvents();Start-Sleep -m 50};$n.Dispose()"
t=time.time(); p=S.Popen(['powershell','-NoProfile','-Command',bulle],**RIEN); d=attendre(lambda:la(CARTE),25); verifier('la bulle a sa carte',d,d); time.sleep(.8); photo('bulle'); cliquer(); time.sleep(1.5); r=recu(); verifier('le programme le sait','montree' in r and 'cliquee' in r,r); dire('   son',lectures_du_son(t)); p.wait()
titre('plein écran'); T="import tkinter as t;r=t.Tk();r.attributes('-fullscreen',True,'-topmost',True);r.configure(bg='black');r.after(9000,r.destroy);r.focus_force();r.mainloop()"; p=S.Popen([sys.executable,'-c',T]); attendre(lambda:any(rect(f)[2:]==(u.GetSystemMetrics(0),u.GetSystemMetrics(1)) and classe(f)=='TkTopLevel' for f in fenetres()),12); time.sleep(1.5); f=u.GetForegroundWindow(); dire('   devant',classe(f),rect(f),'état',etat_shell()); une('en plein écran',xml('Pendant le jeu'),False,son=False); p.wait(); time.sleep(1.5); verifier('rien après coup',not la(CARTE)); dire('   état après',etat_shell())
titre('la liste'); touche(0x5B,0x4E); d=attendre(lambda:la(LISTE),3); verifier('Windows + N l\'ouvre',d,d); time.sleep(1); photo('liste'); dire('   devant',texte(u.GetForegroundWindow())); touche(0x1B); verifier('Échap la ferme',attendre(lambda:not la(LISTE),3)); touche(0x5B,0x4E); attendre(lambda:la(LISTE),3); time.sleep(.8); u.SetCursorPos(200,200); u.mouse_event(2,0,0,0,0); u.mouse_event(4,0,0,0,0); verifier('un clic ailleurs la ferme',attendre(lambda:not la(LISTE),3))
titre('dix d\'un coup'); [toast(xml(f'Numéro {i}')) for i in range(10)]; time.sleep(1.5); photo('dix'); time.sleep(8); verifier('elles partent',not la(CARTE)); dire('   base intacte',len(rangs()))
titre('une adresse'); toast(xml('Une page',racine='activationType="protocol" launch="ms-settings:about"')); attendre(lambda:la(CARTE),3); time.sleep(.8); cliquer(); d=attendre(parametres,15); verifier('l\'adresse s\'ouvre',d,d); photo('adresse'); fermer(parametres())
dire('   repris après',attendre(bureau_a_nous,70)); time.sleep(3)
titre('### LE RETOUR'); toast(xml('Au moment du retour')); time.sleep(1); commande('--quitter'); t=time.time(); v=[]
while time.time()-t<40:
    b=bannieres()
    if not v or v[-1][1]!=b: v.append((round(time.time()-t,1),b))
    time.sleep(.15)
dire('   bannières de Windows au retour',v); photo('retour'); journal(40)
dire('RÉSUMÉ',sum(x[0] for x in BILAN),'bons sur',len(BILAN),'ratés :',[x[1] for x in BILAN if not x[0]])
