"""L'Explorateur rappelé un moment (Paramètres) : que remontre-t-il, et le remontre-t-il à chaque fois ? Puis l'âge."""
from notif import *
reg(r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1,racine=winreg.HKEY_LOCAL_MACHINE); silence('taskkill /im WWAHost.exe /f'); remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); inscrire('Essai.Deux','Deuxième programme')
CARTE='Barre Opti Monor - notification'
def carte(): f=u.FindWindowExW(None,None,None,CARTE); return f if f and u.IsWindowVisible(f) else None
def bannieres():
    r=[]; f=None
    while True:
        f=u.FindWindowExW(None,f,'Windows.UI.Core.CoreWindow',None)
        if not f: return r
        x=rect(f)
        if u.IsWindowVisible(f) and not masquee(f) and x[3]-x[1]>40 and x[2]-x[0]>150 and nom_de(pid_de(f))=='ShellExperienceHost.exe': r.append(x)
MONTREES=[]
def envoyer(nom,aid=AID,**k):
    """Une notification dont la fin est notée avec son nom."""
    d=XmlDocument(); d.load_xml(xml(nom)); t=ToastNotification(d); t0=time.time()
    for a,v in k.items(): setattr(t,a,v)
    t.add_dismissed(lambda s,e: (MONTREES.append(nom),dire(f'      finie pour Windows : {nom}, {time.time()-t0:.0f} s après son envoi, raison',int(e.reason))))
    n=TM.create_toast_notifier_with_id(aid); n.show(t); VIVANTES.append((n,t))
def voir(quoi,s,jusqu=None):
    t=time.time(); avant=[]; vues=0; h=[]
    while time.time()-t<s and not (jusqu and time.time()-t>3 and jusqu()):
        b=bannieres()
        if bool(b)!=bool(avant): h.append(('+' if b else '-')+f'{time.time()-t:.1f}'); vues+=bool(b)
        if b and b!=avant: photo(f'{quoi}-{len(h)}-{time.time()-t:.0f}'.replace(' ','-'))
        avant=b; time.sleep(.1)
    dire(f'   {quoi} : une bannière de Windows à l\'écran {vues} fois',h); return vues
def rappeler(quoi,reste=25):
    titre(quoi); MONTREES.clear(); t=time.time(); toast(xml('Pour les Paramètres',racine='activationType="protocol" launch="ms-settings:about"')); attendre(carte,4); time.sleep(.6); f=carte()
    if not f: verifier(quoi+' : la carte',False); return
    x=rect(f); u.PostMessageW(f,0x202,0,((x[2]-x[0])-200)&0xffff|((x[3]-x[1])-90)<<16); dire('   Paramètres ouverts après',attendre(parametres,20)); voir(quoi,reste); fermer(parametres()); photo(quoi.replace(' ','-')+'-fin')
    dire('   repris après',attendre(bureau_a_nous,60)); time.sleep(3); dire('   finies pendant ce temps',list(MONTREES))
Calme().mettre('Unrestricted'); time.sleep(2); une_prise('départ'); time.sleep(4)
[ (envoyer(f'A{i+1}',(AID,'Essai.Deux')[i%2],tag=f'a{i}'),time.sleep(6)) for i in range(6)]
rappeler('premier rappel'); rappeler('deuxième rappel, rien de neuf'); envoyer('B1'); time.sleep(8); rappeler('troisième, une neuve'); 
titre('vieilles de cinq minutes et de neuf minutes'); envoyer('C1 vieille'); time.sleep(240); envoyer('C2'); time.sleep(290); envoyer('C3 récente'); time.sleep(8); rappeler('après neuf minutes',35)
titre('le retour pour de bon'); [envoyer(f'D{i}') for i in range(8)]; time.sleep(6); MONTREES.clear(); commande('--quitter'); voir('retour',75); dire('   finies',list(MONTREES)); journal(30)
