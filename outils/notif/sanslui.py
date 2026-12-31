"""ShellExperienceHost est vivant et a déjà montré une bannière : continue-t-il sans l'Explorateur ? Et le son ? Et le retour ?"""
from notif import *
import subprocess, sys
remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); preparer_le_son()
def noyau():
    """Les fenêtres « CoreWindow », que EnumWindows ne montre pas."""
    r=[]; f=None; c={x['pid']:x['nom'] for x in processus()}
    u.FindWindowExW.restype=C.c_void_p; u.FindWindowExW.argtypes=[C.c_void_p,C.c_void_p,W.LPCWSTR,W.LPCWSTR]
    while True:
        f=u.FindWindowExW(None,f,'Windows.UI.Core.CoreWindow',None)
        if not f: return r
        r.append((texte(f)[:40],rect(f),'visible' if u.IsWindowVisible(C.c_void_p(f)) else 'cachée','masquée %d'%masquee(f),c.get(pid_de(f))))
def suivre(q,s=8,x=None):
    titre(q); avant=noyau(); t=time.time()
    if x!='': toast(x or xml(q))
    vu=avant; n=0
    while time.time()-t<s:
        la=noyau()
        if la!=vu: [dire('   +%.2f'%(time.time()-t),w) for w in la if w not in vu]; vu=la
        if time.time()-t>(1.2,3)[min(n,1)] and n<2: n+=1; photo(q.replace(' ','-')+f'-{n}')
        time.sleep(.1)
    dire('   au bout',[w for w in noyau() if w[2]=='visible' and w[3]=='masquée 0']); dire('   SON lu par :',lectures_du_son(t)); dire('   hôte',[(p['nom'],p['pid']) for p in processus() if p['nom'] in('ShellExperienceHost.exe','ShellHost.exe')])
titre('l\'instrument du son'); t=time.time(); r=C.windll.winmm.PlaySoundW('Notification.Default',None,0x10000|2); dire('PlaySound',r,'cartes son',C.windll.winmm.waveOutGetNumDevs()); time.sleep(2); dire('   lu par :',lectures_du_son(t))
q=Calme(); dire('calme',q.mettre('Unrestricted'),q.lire()); time.sleep(4)
suivre('témoin un'); suivre('témoin deux')
bulle="Add-Type -AssemblyName System.Windows.Forms,System.Drawing;$n=New-Object Windows.Forms.NotifyIcon;$n.Icon=[Drawing.SystemIcons]::Information;$n.Visible=$true;$n.Text='bulle';$n.ShowBalloonTip(5000,'Titre de bulle','Texte de bulle','Info');$t=Get-Date;while(((Get-Date)-$t).TotalSeconds -lt 9){[Windows.Forms.Application]::DoEvents();Start-Sleep -m 50};$n.Dispose()"
p=subprocess.Popen(['powershell','-NoProfile','-Command',bulle]); suivre('bulle témoin',10,''); print('   icônes connues',cles(r'Control Panel\NotifyIconSettings')); print('   réglages',list(cles(r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings')))
print('   son programme',[ (r['PrimaryId']) for r in lire('select PrimaryId from NotificationHandler') if 'NotifyIcon' in r['PrimaryId']])
titre('### LA PLACE EST PRISE'); une_prise('départ'); time.sleep(3); resume(); dire(etat_shell())
suivre('sans un'); suivre('sans deux'); suivre('sans trois',8,xml('sans trois',racine='scenario="urgent"')); dire('   hôte',[(p['nom'],p['pid']) for p in processus() if p['nom'] in('ShellExperienceHost.exe','ShellHost.exe')])
titre('### LE RETOUR'); commande('--quitter'); suivre('le retour',14,''); suivre('après le retour'); journal(40)
