"""Une vraie souris sur les vraies cartes : la tenir, la croix, le corps, un bouton, à côté, et dans la liste."""
from notif import *
reg(r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1,racine=winreg.HKEY_LOCAL_MACHINE); silence('taskkill /im WWAHost.exe /f'); remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire();
MARGE_BAS=66; CARTE,LISTE='Barre Opti Monor - notification','Barre Opti Monor - liste des notifications'; S_=r'Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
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

def souris(x,y): u.SetCursorPos(int(x),int(y)); time.sleep(.35)
def clic(x,y,b=2): souris(x,y); u.mouse_event(b,0,0,0,0); u.mouse_event(b*2,0,0,0,0); time.sleep(.6)
u.WindowFromPoint.argtypes=[W.POINT]; u.WindowFromPoint.restype=C.c_void_p
def dessous(x,y): f=u.WindowFromPoint(W.POINT(int(x),int(y))); return texte(f) if f else None
g=C.windll.gdi32; g.CreateRectRgn.restype=C.c_void_p; g.GetRgnBox.argtypes=[C.c_void_p,C.c_void_p]; g.PtInRegion.argtypes=[C.c_void_p,C.c_int,C.c_int]; u.GetWindowRgn.argtypes=[C.c_void_p,C.c_void_p]; u.GetWindowLongW.argtypes=[C.c_void_p,C.c_int]
def forme(titre):
    f=u.FindWindowExW(None,None,None,titre)
    if not f: return None
    h=g.CreateRectRgn(0,0,0,0); n=u.GetWindowRgn(f,h); b=W.RECT(); g.GetRgnBox(h,C.byref(b)); x=rect(f)
    return dict(place=x,sorte=n,boite=(b.left,b.top,b.right,b.bottom),style=hex(u.GetWindowLongW(f,-20)&0xffffffff),marge=g.PtInRegion(h,x[2]-x[0]-15,x[3]-x[1]-80),visible=bool(u.IsWindowVisible(f)))
def une(x,aid=AID):
    souris(100,100); toast(xml(*x[:1],**x[1]),aid); attendre(lambda:la(CARTE),4); time.sleep(.8); f=la(CARTE); r=rect(f) if f else (0,0,0,30); return (r[0],r[1],r[2],r[3]-30) # la fenêtre va jusqu'au bord, la carte s'arrête au-dessus de la barre
os.makedirs(r'C:\essai',exist_ok=True); essai('témoin',temoin); Calme().mettre('Unrestricted'); time.sleep(1); une_prise('départ'); time.sleep(5)
devant=u.GetForegroundWindow()
titre('tenue'); r=une(('Sous la souris',{})); D,B=r[2],r[3]; dire('   place',r); souris(D-200,B-80); photo('souris'); dire('   sous la souris',dessous(D-200,B-80)); time.sleep(9); verifier('la souris la retient',la(CARTE)); souris(100,100); t=time.time(); verifier('sans elle, la carte part',attendre(lambda:not la(CARTE),8),f'{time.time()-t:.1f} s')
titre('la croix'); recu(); une(('Avec sa croix',dict(racine='launch="croix=1"')),'Essai.Clic'); souris(D-200,B-80); photo('souris'); souris(D-33,B-104); photo('croix'); clic(D-33,B-104); time.sleep(3); x=recu(); verifier('la croix la ferme, sans rien ouvrir',not la(CARTE) and not x,x)
titre('le clic droit'); une(('Clic droit',{})); clic(D-200,B-80,8); verifier('le clic droit la ferme',not la(CARTE))
titre('le corps'); recu(); une(('À cliquer',dict(racine='launch="vrai=1"')),'Essai.Clic'); clic(D-200,B-80); time.sleep(4); x=recu(); verifier('le programme reçoit le clic','[Essai.Clic|vrai=1|0]' in x,x)
titre('un bouton'); une(('Un choix',dict(apres='<actions><action content="Oui" arguments="oui=1"/><action content="Non" arguments="non=1"/></actions>')),'Essai.Clic'); souris(D-290,B-66); photo('bouton'); clic(D-290,B-66); time.sleep(4); x=recu(); verifier('le programme reçoit le bouton','[Essai.Clic|oui=1|0]' in x,x)
titre('à côté'); une(('À côté',{})); dire('   carte',forme(CARTE+' - souris')); dire('   barre',forme('Barre Opti Monor - souris')); photo('à-côté')
for x,y in((D-200,B-80),(D-200,B-300),(D-200,B-500),(D-15,B-80),(D-390,B-80),(D-395,B-80),(D-200,B-20),(D-430,B-80)): dire('    point',x-D,y-B,dessous(x,y))
a=dessous(D-200,B-300),dessous(D-6,B-80),dessous(D-390,B-80); verifier('la souris traverse autour de la carte',not any(CARTE in (z or '') for z in a),a); clic(D-200,B-80,8)
verifier('aucune carte n\'a pris le clavier','Opti Monor' not in (texte(u.GetForegroundWindow()) or ''),texte(u.GetForegroundWindow()))
titre('la liste'); [toast(xml(f'Pour la liste {i}')) for i in range(8)]; toast(xml('Dans la liste',racine='launch="liste=1"'),'Essai.Clic'); time.sleep(9); touche(0x5B,0x4E); attendre(lambda:la(LISTE),3); time.sleep(1); l=rect(la(LISTE)); dire('   place',l); photo('liste'); f=forme(LISTE+' - souris'); H=f['place'][1]+f['boite'][1]; dire('   haut de la liste',H)
u.SetCursorPos(D-200,H+200); time.sleep(.3); u.mouse_event(0x800,0,0,C.c_ulong(-240&0xffffffff),0); time.sleep(.6); photo('liste-molette'); u.mouse_event(0x800,0,0,1200,0); time.sleep(.6)
recu(); clic(D-200,H+100); time.sleep(4); x=recu(); verifier('la première s\'ouvre','[Essai.Clic|liste=1|0]' in x,x)
if not la(LISTE): touche(0x5B,0x4E); attendre(lambda:la(LISTE),3); time.sleep(1)
clic(D-12-55,H+25); time.sleep(.6); photo('tout-effacer'); clic(100,100); verifier('un clic ailleurs la ferme',not la(LISTE)); touche(0x5B,0x4E); attendre(lambda:la(LISTE),3); time.sleep(1); l=la(LISTE); photo('liste-vide'); dire('   place',rect(l) if l else None); touche(0x1B); time.sleep(.6)
titre('deux mises en route'); n=len(rangs()); verifier('rien d\'effacé dans la base de Windows',n>=8,n)
commande('--quitter'); journal(30); dire('RÉSUMÉ',sum(x[0] for x in BILAN),'bons sur',len(BILAN),'ratés :',[x[1] for x in BILAN if not x[0]])
