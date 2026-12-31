"""Ce qui a changé avec la barre qui se replie : plein écran sans le clavier, Échap, trait, place des cartes, « Son des notifications »."""
import re
src=open('outils/vrai.py',encoding='utf-8').read().split("essai('témoin',temoin)")[0]; exec(src)
g=C.windll.gdi32; g.CreateRectRgn.restype=C.c_void_p; g.GetRgnBox.argtypes=[C.c_void_p,C.c_void_p]; u.GetWindowRgn.argtypes=[C.c_void_p,C.c_void_p]; u.SetForegroundWindow.argtypes=[C.c_void_p]
def forme(t):
    f=u.FindWindowExW(None,None,None,t)
    if not f or not u.IsWindowVisible(f): return None
    h=g.CreateRectRgn(0,0,0,0); n=u.GetWindowRgn(f,h); b=W.RECT(); g.GetRgnBox(h,C.byref(b)); g.DeleteObject(C.c_void_p(h)); x=rect(f)
    return (x[0]+b.left,x[1]+b.top,x[0]+b.right,x[1]+b.bottom) if n else x
E_=lambda:(u.GetSystemMetrics(0),u.GetSystemMetrics(1))
def tk(code,s=60): p=S.Popen([sys.executable,'-c','import tkinter as t\nr=t.Tk()\n'+code+f'\nr.after({s*1000},r.destroy)\nr.mainloop()']); time.sleep(3); return p
NOIR="r.title('noir');r.attributes('-fullscreen',True,'-topmost',True);r.configure(bg='black');r.focus_force()"
# Une petite fenêtre qui reprend le clavier sans cesse, et note les touches qu'elle reçoit.
PRENEUR="r.title('preneur');r.geometry('300x120+80+80')\ndef k(e): open(r'C:\\essai\\touches.txt','a').write(e.keysym+' ')\nr.bind('<Key>',k)\ndef f(): r.focus_force();r.after(40,f)\nf()"
def touches():
    try: r=open(r'C:\essai\touches.txt').read(); os.remove(r'C:\essai\touches.txt'); return r
    except OSError: return ''
CARTE_S,LISTE_S,BARRE_S=CARTE+' - souris',LISTE+' - souris','Barre Opti Monor - souris'
rappel=lambda x: xml(x,racine='scenario="reminder"',apres='<actions><action content="Fermer" arguments="dismiss" activationType="system"/></actions>')
CAL=Calme(); dire('   mis à',CAL.mettre('Unrestricted')); time.sleep(1)
# Qui met « Ne pas déranger », et quand : le mode que lit la barre, et l'état brut de Windows.
def surveiller():
    vu=None
    while True:
        try: x=(str(TM.get_default().notification_mode),calme_wnf()[1:])
        except Exception as e: x=repr(e)[:90]
        if x!=vu: dire('      CALME',x,'explorateur',explorateur_la(),'devant',texte(u.GetForegroundWindow())[:40],etat_shell()[:2]); vu=x
        time.sleep(.4)
threading.Thread(target=surveiller,daemon=True).start()
def remettre(quoi):
    m=str(TM.get_default().notification_mode); dire('   calme,',quoi,m)
    if m[-1:]!='0' and 'UNRESTRICTED' not in m: dire('   remis',CAL.mettre('Unrestricted')); time.sleep(1.5); dire('   maintenant',TM.get_default().notification_mode)
une_prise('départ'); time.sleep(5); dire('   écran',E_(),'devant',texte(u.GetForegroundWindow()))

# D'abord comme la machine est : sur Windows 11, sa recherche garde parfois le clavier sans se montrer.
def recherche_devant(): return classe(u.GetForegroundWindow())=='Windows.UI.Core.CoreWindow'
if recherche_devant(): n=tk(NOIR); dire('   devant',texte(u.GetForegroundWindow())); une('la recherche de Windows a le clavier' if recherche_devant() else 'plein écran',xml('Pendant le jeu'),False,son=False); n.kill(); time.sleep(2)
# Puis sans elle, ni les fenêtres de la machine, pour que nos fenêtres puissent prendre le clavier et que rien ne couvre la barre.
[silence(f'taskkill /im {x} /f') for x in('wsl.exe','SearchHost.exe')]; [u.ShowWindow(f,6) for f in fenetres() if texte(f) and not masquee(f) and classe(f) not in('Progman','Shell_TrayWnd') and 'Opti Monor' not in texte(f)]; time.sleep(2); dire('   rangé, devant',texte(u.GetForegroundWindow()))
titre('1. plein écran, le clavier ailleurs'); n=tk(NOIR); p=tk(PRENEUR); f=u.GetForegroundWindow(); dire('   devant',texte(f),classe(f)); verifier('le clavier est bien à une autre fenêtre',texte(f)=='preneur',texte(f)); une('sous un plein écran',xml('Pendant la vidéo'),False,son=False)
p.kill(); time.sleep(1); n.kill(); time.sleep(3); verifier('rien après coup',not la(CARTE))
n=tk(NOIR); q=fen('Windows.UI.Core.CoreWindow'); dire('   fenêtres de Windows',[(texte(f),nom_de(pid_de(f)),rect(f)) for f in q]); q=[f for f in q if nom_de(pid_de(f)).lower().startswith('search')]
if q: u.keybd_event(0x12,0,0,0); u.SetForegroundWindow(q[0]); u.keybd_event(0x12,0,2,0); time.sleep(.6)
f=u.GetForegroundWindow(); dire('   devant',texte(f),classe(f)); une('avec la recherche de Windows au clavier' if q and f==q[0] else 'plein écran devant',xml('Pendant le jeu'),False,son=False); n.kill(); time.sleep(3)
titre('2. le plein écran arrive après la carte'); toast(rappel('Un rappel')); verifier('la carte est là',attendre(lambda:la(CARTE),3)); time.sleep(1); n=tk(NOIR); verifier('elle laisse la place',not la(CARTE)); photo('plein-écran-après'); n.kill(); time.sleep(3); dire('   après',la(CARTE)); cliquer(0x208); time.sleep(1)

titre('3. Échap'); p=tk(PRENEUR); touches(); touche(0x1B); time.sleep(.4); a=touches(); verifier('liste fermée, Échap va au programme','Escape' in a,a)
touche(0x5B,0x4E); d=attendre(lambda:la(LISTE),3); verifier('la liste s\'ouvre, le clavier repris par un autre',True,(d,texte(u.GetForegroundWindow()))); time.sleep(.3); encore=bool(la(LISTE)); touches(); touche(0x1B); time.sleep(.6); a=touches(); verifier('Échap la ferme',not la(LISTE),f'ouverte juste avant : {encore}'); dire('   reçu par l\'autre',a)
time.sleep(.5); touches(); touche(0x1B); time.sleep(.4); a=touches(); verifier('Échap revient au programme','Escape' in a,a); p.kill(); time.sleep(1)
for i in range(3): touche(0x5B,0x4E); d=attendre(lambda:la(LISTE),3); time.sleep(.6); touche(0x1B); verifier(f'liste, Échap, {i+1}',d and attendre(lambda:not la(LISTE),2),d)

titre('4. la barre repliée'); commande('--quitter'); time.sleep(3); ecrire_ini(Remplacer=1,Fenetres=0); lancer(); verifier('la place est prise',prise()); time.sleep(5); remettre('après un aller-retour'); L,H=E_(); ouverte=forme(BARRE_S); dire('   ouverte',ouverte); remettre('après un aller-retour')
toast(rappel('Barre ouverte')); attendre(lambda:la(CARTE),3); time.sleep(1.2); c=forme(CARTE_S); photo('barre-ouverte'); verifier('la carte est au-dessus de la barre',c and ouverte and c[3]<=ouverte[1]+2,(c,ouverte)); cliquer(0x208); time.sleep(1)
silence('taskkill /im wsl.exe /f'); time.sleep(3); z=tk("r.title('grande');r.state('zoomed');r.configure(bg='white');r.focus_force()"); u.SetCursorPos(300,300); time.sleep(5); pliee=forme(BARRE_S); dire('   grande',rect(u.GetForegroundWindow()),'repliée',pliee); photo('repliee'); verifier('elle se replie',pliee!=ouverte,pliee)
toast(rappel('Barre repliée')); d=attendre(lambda:la(CARTE),3,.02); vues=[]
for _ in range(30): vues.append(forme(BARRE_S)); time.sleep(.1)
c=forme(CARTE_S); photo('repliee-carte'); verifier('la carte arrive',d,d); verifier('la barre reste repliée',all(x==pliee for x in vues),[x for x in vues if x!=pliee][:3]); verifier('la carte est au bord de l\'écran',c and 6<=H-c[3]<=20,(c,H))
u.SetCursorPos(L//4,H-1); time.sleep(2.5); c2=forme(CARTE_S); b2=forme(BARRE_S); photo('repliee-puis-ouverte'); verifier('la barre rouverte, la carte se pousse',b2!=pliee and c2 and c2[3]<=(ouverte or (0,H-58))[1]+2,(c2,b2)); u.SetCursorPos(300,300); cliquer(0x208); time.sleep(5)
b3=forme(BARRE_S); touche(0x5B,0x4E); d=attendre(lambda:la(LISTE),3); time.sleep(1.2); l=forme(LISTE_S); photo('repliee-liste'); dire('   barre avant, pendant la liste',b3,forme(BARRE_S)); verifier('la liste ouverte, barre repliée',d and l and l[3]<=H,(l,H)); touche(0x1B); verifier('Échap la ferme',attendre(lambda:not la(LISTE),2)); z.kill(); time.sleep(3)

titre('5. « Son des notifications »')
def lu(depuis):
    r=ps1(f"Get-WinEvent -FilterHashtable @{{LogName='Security';Id=4663;StartTime=[DateTimeOffset]::FromUnixTimeMilliseconds({int(depuis*1000)}).LocalDateTime}} -ErrorAction SilentlyContinue | Where-Object {{$_.Properties[6].Value -like '*son.wav'}} | ForEach-Object {{ ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds().ToString()+' '+(Split-Path $_.Properties[11].Value -Leaf) }}",60) or ''
    return [(round(int(x.split()[0])/1000-depuis,2),x.split()[1]) for x in r.splitlines() if x.strip()]
# Le même fichier demandé deux fois n'est lu qu'une fois par Windows, qui le garde : un fichier neuf à chaque fois, sauf dans le contrôle « le même ».
NEUFS=[rf'C:\essai\{i}-son.wav' for i in range(12)]
for f in NEUFS: shutil.copy(r'C:\essai\son.wav',f)
ps1("Get-ChildItem C:\\essai\\*-son.wav|ForEach-Object{$a=Get-Acl $_.FullName -Audit;$a.AddAuditRule((New-Object Security.AccessControl.FileSystemAuditRule('Everyone','ReadData','Success')));Set-Acl $_.FullName $a}",120)
def neuf(): reg(CLE_SON,'',NEUFS.pop(0))
def son(quoi,x,attendu,meme=False):
    if not meme: neuf()
    time.sleep(.5); t=time.time(); toast(x); d=attendre(lambda:la(CARTE),3,.02); time.sleep(3); v=lu(t)
    if attendu is None: dire('  ',quoi,f'carte {d} s, fichier lu {v}')
    else: verifier(quoi,(len(v)==1 and v[0][1]=='Barre.exe' and v[0][0]<1.5) if attendu else not v,f'carte {d} s, fichier lu {v}')
    cliquer(0x208); attendre(lambda:not la(CARTE),3); time.sleep(.5)
commande('--quitter'); time.sleep(3); ecrire_ini(Remplacer=1); lancer(); verifier('la place est reprise',prise()); time.sleep(5); remettre('après un aller-retour')
son('allumé : une fois, avec la carte',xml('Avec son'),True); son('le même fichier, redemandé',xml('Le même'),None,True); son('un autre fichier : une fois',xml('Encore'),True); son('muette : rien',xml('Muette',apres='<audio silent="true"/>'),False)
son('un rappel : sa sonnerie',rappel('Un rappel'),True); son('après un rappel : une fois',xml('Après'),True)
commande('--quitter'); time.sleep(3); ecrire_ini(Remplacer=1,Tinte=0); lancer(); verifier('la place est reprise',prise()); time.sleep(5); remettre('après un aller-retour'); dire('   Tinte',ini('Tinte')); son('coupé : la carte vient, sans son',xml('Son coupé ici'),False); son('coupé : encore',xml('Encore'),False)
commande('--quitter'); time.sleep(3); ecrire_ini(Remplacer=1,Tinte=1); lancer(); verifier('la place est reprise encore',prise()); time.sleep(5); remettre('après un aller-retour'); son('rallumé : une fois',xml('Rallumé'),True)
commande('--quitter'); journal(40); dire('RÉSUMÉ',sum(x[0] for x in BILAN),'bons sur',len(BILAN),'ratés :',[x[1] for x in BILAN if not x[0]])
