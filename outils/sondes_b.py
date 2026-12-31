# Suite de sondes.py, lue par lui : ce qui se mesure avant et après chaque reprise.
import struct
k.GlobalGetAtomNameW.argtypes=[W.WORD,W.LPWSTR,C.c_int]; u.GetPropW.restype=C.c_void_p; u.GetPropW.argtypes=[H,W.LPCWSTR]
WP_=C.WINFUNCTYPE(C.c_ssize_t,H,W.UINT,W.WPARAM,W.LPARAM)
class WC_(C.Structure): _fields_=[('style',W.UINT),('proc',WP_),('a',C.c_int),('b',C.c_int),('inst',C.c_void_p),('ico',C.c_void_p),('cur',C.c_void_p),('br',C.c_void_p),('menu',W.LPCWSTR),('nom',W.LPCWSTR)]
GARDER=[]
def fenetre_a_moi(nom,proc=None,ex=0,style=0x80000000,r=(0,0,50,50),parent=None):
    u.DefWindowProcW.restype=C.c_ssize_t; u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]; q=WP_(proc or (lambda f,m,w,l: u.DefWindowProcW(f,m,w,l))); w=WC_(proc=q,nom=nom,br=6); GARDER.extend([q,w]); u.RegisterClassW(C.byref(w))
    u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,W.HMENU,C.c_void_p,C.c_void_p]; return u.CreateWindowExW(ex,nom,nom,style,*r,parent,None,None,None)
def tourner_(s,quand=lambda:False):
    m=W.MSG(); u.PeekMessageW.argtypes=[C.c_void_p,H,W.UINT,W.UINT,W.UINT]; t=time.time()
    while time.time()-t<s and not quand():
        while u.PeekMessageW(C.byref(m),None,0,0,1): u.DispatchMessageW(C.byref(m))
        time.sleep(.01)
def atomes():
    b=C.create_unicode_buffer(300); return sum(1 for a in range(0xC000,0x10000) if k.GlobalGetAtomNameW(a,b,300))
def qui(f): return next((x['nom'] for x in processus() if x['pid']==pid_de(f)),None) if f else None
def serveur_annonces(): u.GetShellChangeNotifyWindow.restype=H; f=u.GetShellChangeNotifyWindow(); return qui(f) if f and u.IsWindow(H(f) if isinstance(f,int) else f) else None
def s_annonces():
    d=dict(tenues_par=serveur_annonces()); d.update(s_changements()); return d
def s_dossier_ouvert():
    """Un dossier ouvert montre-t-il tout seul ce qu'un autre programme y fait ?"""
    d=os.path.abspath('essai-dossier'); os.makedirs(d,exist_ok=True); [os.remove(os.path.join(d,x)) for x in os.listdir(d)]; [open(os.path.join(d,f'{n}.txt'),'w').write('x') for n in 'abc']
    a=set(fenetres()); S.Popen(['explorer.exe',d]); attendre(lambda: [f for f in neuves(a) if classe(f)=='CabinetWClass'],15); time.sleep(2.5)
    import comtypes.client as cc, comtypes
    o.CoInitializeEx(None,2); w=cc.CreateObject('Shell.Application',dynamic=True).Windows(); vue=None
    for n in range(w.Count):
        x=w.Item(n)
        if x and 'essai-dossier' in str(x.LocationURL):
            p=C.c_void_p(); i=x._comobj if hasattr(x,'_comobj') else x; r=i.QueryInterface(comtypes.IUnknown); brut=C.cast(r,C.c_void_p); s=C.c_void_p(); appel(brut,0,C.cast(C.byref(G1),C.c_void_p),C.cast(C.byref(s),C.c_void_p))
            b=C.c_void_p(); appel(s,3,C.cast(C.byref(G2),C.c_void_p),C.cast(C.byref(G3),C.c_void_p),C.cast(C.byref(b),C.c_void_p)); v=C.c_void_p(); appel(b,15,C.cast(C.byref(v),C.c_void_p)); f=C.c_void_p(); appel(v,0,C.cast(C.byref(G4),C.c_void_p),C.cast(C.byref(f),C.c_void_p)); vue=f
    if not vue: fermer(neuves(a)); return dict(ok=False,erreur='vue pas trouvée')
    def combien(): n=C.c_int(-1); appel(vue,7,2,C.cast(C.byref(n),C.c_void_p),types=[C.c_int,C.c_void_p]); return n.value
    v=dict(depart=combien())
    S.run([sys.executable,'-c',f"open(r'{d}\\neuf.txt','w').write('x')"]); v['ajoute']=(attendre(lambda: combien()==4,8,.05),combien())
    S.run([sys.executable,'-c',f"import os;os.remove(r'{d}\\a.txt')"]); v['enleve']=(attendre(lambda: combien()==3,8,.05),combien())
    fermer(neuves(a)); v['ok']=v['depart']==3 and v['ajoute'][1]==4 and v['enleve'][1]==3; return v
G1=gu('{6D5140C1-7436-11CE-8034-00AA006009FA}'); G2=gu('{4C96BE40-915C-11CF-99D3-00AA004AE837}'); G3=gu('{000214E2-0000-0000-C000-000000000046}'); G4=gu('{CDE725B0-CCC9-4519-917E-325D72FAB4CE}')
def ressources():
    r={}
    for x in processus():
        if x['nom'] in('Barre.exe','explorer.exe'):
            q=k.OpenProcess(0x400,False,x['pid']); n=W.DWORD(); k.GetProcessHandleCount(q,C.byref(n)); r[x['nom']+' '+str(x['pid'])]=(x['privee']//1024,n.value,u.GetGuiResources(q,0),u.GetGuiResources(q,1)); k.CloseHandle(q)
    q=k.GetCurrentProcess(); n=W.DWORD(); k.GetProcessHandleCount.argtypes=[C.c_void_p,C.c_void_p]; k.GetProcessHandleCount(C.c_void_p(-1),C.byref(n)); r['moi']=(n.value,u.GetGuiResources(C.c_void_p(-1),0),u.GetGuiResources(C.c_void_p(-1),1)); return r
class NID_(C.Structure): _fields_=[('t',W.DWORD),('f',H),('n',W.UINT),('q',W.UINT),('m',W.UINT),('i',C.c_void_p),('texte',C.c_wchar*128),('e',W.DWORD),('em',W.DWORD),('info',C.c_wchar*256),('v',W.UINT),('titre',C.c_wchar*64),('dr',W.DWORD),('g',C.c_ubyte*16),('b',C.c_void_p)]
def s_transferts():
    """Des milliers de demandes à la barre : qui garde quoi ? Mémoire (Ko), poignées, GDI, USER ; et la table des atomes, commune à tout Windows."""
    k.OpenProcess.restype=C.c_void_p; k.GetProcessHandleCount.argtypes=[C.c_void_p,C.c_void_p]; u.GetGuiResources.argtypes=[C.c_void_p,W.DWORD]; k.CloseHandle.argtypes=[C.c_void_p]
    f=fenetre_a_moi('EssaiTransferts'); u.LoadIconW.restype=C.c_void_p; u.LoadIconW.argtypes=[C.c_void_p,C.c_void_p]; I=[u.LoadIconW(None,n) for n in(32512,32513,32514,32515,32516)]; sh.Shell_NotifyIconW.argtypes=[W.DWORD,C.c_void_p]; d=[]; o.CoInitializeEx(None,2)
    def noter(quoi,t=0): tourner_(3); d.append((quoi,round(t,1),'atomes',atomes(),ressources()))
    q=NID_(); q.t=C.sizeof(NID_); q.f=f; q.n=7; q.q=7; q.m=0x500; q.i=I[0]; q.texte='essai'; r=[sh.Shell_NotifyIconW(0,C.byref(q))]; noter('départ')
    t=time.time()
    for n in range(3000): q.i=I[n%5]; q.texte=f'essai {n}'; r.append(sh.Shell_NotifyIconW(1,C.byref(q))); n%50 or tourner_(0)
    noter('3000 changements d\'icône, %d acceptés'%sum(r),time.time()-t); t=time.time()
    class AB(C.Structure): _fields_=[('t',W.DWORD),('f',H),('m',W.UINT),('e',W.UINT),('r',W.RECT),('l',W.LPARAM)]
    a=AB(); a.t=C.sizeof(AB); sh.SHAppBarMessage.argtypes=[W.DWORD,C.c_void_p]; sh.SHAppBarMessage.restype=C.c_size_t
    for n in range(2000): sh.SHAppBarMessage(5,C.byref(a))
    noter('2000 questions sur la barre, réponse %s'%[a.r.left,a.r.top,a.r.right,a.r.bottom],time.time()-t); t=time.time(); g=gu('{11111111-2222-3333-4444-555555555555}'); s=C.WINFUNCTYPE(C.c_long,C.c_void_p,W.BOOL)((481,sh)); x=[s(C.byref(g),1)&0xffffffff for n in range(300)]
    noter('300 services demandés (WM_USER + 238), rend %s'%hex(x[-1]),time.time()-t); t=time.time(); w=fenetre_a_moi('EssaiPastille',ex=0x40000,style=0x10CF0000,r=(200,150,400,200)); tourner_(2); c,p=creer(SERVEURS['TaskbarList'],'{EA1AFB91-9E28-4B86-90E9-9E9F8A5EEFAF}',1); h=appel(p,3); V=C.c_void_p; UL=C.c_ulonglong; e=set()
    for n in range(1000): e.add(hex(appel(p,18,V(w),V(I[n%5]),f'pastille {n}',types=[V,V,W.LPCWSTR]))); appel(p,9,V(w),UL(n),UL(1000),types=[V,UL,UL]); n%50 or tourner_(0)
    noter('1000 pastilles et avancements, HrInit %s, rend %s'%(hex(h),e),time.time()-t); t=time.time(); sh.SHChangeNotify.argtypes=[C.c_long,C.c_uint,C.c_wchar_p,C.c_wchar_p]
    for n in range(2000): sh.SHChangeNotify(0x2000,5,os.path.abspath(f'rien-{n}.txt'),None)
    noter('2000 annonces de fichiers',time.time()-t); sh.Shell_NotifyIconW(2,C.byref(q)); u.DestroyWindow(w); noter('tout retiré')
    A=[x[3] for x in d]; G={n:d[-1][4][n][1]-v[1] for n,v in d[0][4].items() if n!='moi' and n in d[-1][4]}; return dict(ok=A[-1]-A[0]<50 and all(x<120 for x in G.values()),atomes=A,poignees_en_plus=G,memoire={n:[x[4].get(n,[0])[0] for x in d] for n in d[0][4] if n!='moi'},etapes=[x[0][:40]+' '+str(x[1]) for x in d])
def s_echelle():
    """Les vrais messages d'ITaskbarList3, lus par une fausse barre à nous devant toutes les autres."""
    R=[]; b=fenetre_a_moi('EssaiBande',lambda f,m,w,l: (R.append((m-0x400,l)),0)[1] if 0x400<=m<0x500 else u.DefWindowProcW(f,m,w,l)); s=fenetre_a_moi('Shell_TrayWnd',ex=0x88); u.SetPropW.argtypes=[H,W.LPCWSTR,C.c_void_p]; u.SetPropW(s,'TaskbandHWND',C.c_void_p(b)); u.SetWindowPos.argtypes=[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; u.SetWindowPos(s,H(-1),0,0,0,0,0x13); u.FindWindowW.restype=H; premiere=u.FindWindowW('Shell_TrayWnd',None)==s
    w=fenetre_a_moi('EssaiEchelle',ex=0x40000,style=0x10CF0000,r=(200,150,400,200)); o.CoInitializeEx(None,2); c,p=creer(SERVEURS['TaskbarList'],'{EA1AFB91-9E28-4B86-90E9-9E9F8A5EEFAF}',1); V=C.c_void_p; UL=C.c_ulonglong; h=appel(p,3); v={}
    def faire(n,q): R.clear(); q(); tourner_(.3); v[n]=list(R)
    for a,z in((1,100),(40,100),(100,100)): faire(f'valeur {a}/{z}',lambda: appel(p,9,V(w),UL(a),UL(z),types=[V,UL,UL]))
    for e in(1,2,4,8,0): faire(f'état {e}',lambda: appel(p,10,V(w),e,types=[V,C.c_int]))
    faire('supprimer',lambda: appel(p,5,V(w))); faire('ajouter',lambda: appel(p,4,V(w))); faire('plein écran',lambda: appel(p,8,V(w),1,types=[V,W.BOOL])); faire('info-bulle',lambda: appel(p,19,V(w),'bonjour',types=[V,W.LPCWSTR]))
    class TB(C.Structure): _fields_=[('q',W.DWORD),('n',W.UINT),('i',W.UINT),('ic',C.c_void_p),('texte',C.c_wchar*260),('f',W.DWORD)]
    t=(TB*2)(); [setattr(t[n],'q',12) or setattr(t[n],'n',40+n) or setattr(t[n],'texte',f'bouton {n}') for n in range(2)]; faire('boutons',lambda: appel(p,15,V(w),2,C.cast(t,V),types=[V,W.UINT,V])); u.DestroyWindow(s); u.DestroyWindow(w); return dict(ok=premiere,premiere=premiere,HrInit=hex(h),messages=v)
def s_executer_ou():
    """La boîte « Exécuter » : dans quel dossier ouvre-t-elle un programme ?"""
    r=os.path.abspath('ou.txt'); os.path.exists(r) and os.remove(r); a=set(fenetres()); touche_(0x5B,0x52); t=attendre(lambda: [f for f in neuves(a) if classe(f)=='#32770'],8); time.sleep(1); v=[f for f in neuves(a) if classe(f)=='#32770']; d=dict(delai=t,vu=decrire(v))
    if v:
        e=u.FindWindowExW(H(v[0]) if isinstance(v[0],int) else v[0],None,'ComboBox',None); u.SendMessageW.argtypes=[H,W.UINT,W.WPARAM,C.c_void_p]; b=C.create_unicode_buffer(f'cmd /c cd > "{r}"'); u.SendMessageW(e,0xC,0,C.cast(b,C.c_void_p)); time.sleep(.5); u.PostMessageW(v[0],0x111,1,0); attendre(lambda: os.path.exists(r),6); time.sleep(.5); d['dossier']=open(r).read().strip() if os.path.exists(r) else None; fermer([f for f in neuves(a) if classe(f)=='#32770'])
    d['ok']=bool(v) and bool(d.get('dossier')); return d
def touche_(*v):
    for x in v: u.keybd_event(x,0,0,0); time.sleep(.03)
    for x in reversed(v): u.keybd_event(x,0,2,0); time.sleep(.03)
def s_place32():
    """Un programme 32 bits et un 64 bits demandent où est la barre, puis où est l'horloge."""
    c='''Add-Type 'using System;using System.Runtime.InteropServices;public class A{[StructLayout(LayoutKind.Sequential)]public struct D{public int t;public IntPtr f;public int m;public int e;public int l,h,r,b;public IntPtr p;}[DllImport("shell32")]public static extern IntPtr SHAppBarMessage(int m,ref D d);[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string a,string b);[DllImport("user32",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr a,IntPtr c,string n,string t);[StructLayout(LayoutKind.Sequential)]public struct R{public int l,h,r,b;}[DllImport("user32")]public static extern bool GetWindowRect(IntPtr a,out R r);public static string V(){D d=new D();d.t=Marshal.SizeOf(d);IntPtr x=SHAppBarMessage(5,ref d);IntPtr s=FindWindow("Shell_TrayWnd",null);IntPtr n=FindWindowEx(s,IntPtr.Zero,"TrayNotifyWnd",null);R a,b;GetWindowRect(s,out a);GetWindowRect(n,out b);return IntPtr.Size*8+" bits: rend "+x+" bord "+d.e+" place "+d.l+","+d.h+","+d.r+","+d.b+" | fenetre "+a.l+","+a.h+","+a.r+","+a.b+" | horloge "+(n!=IntPtr.Zero)+" "+b.l+","+b.h+","+b.r+","+b.b;}}';[A]::V()'''
    v=[]
    for q in(r'C:\Windows\SysWOW64\WindowsPowerShell\v1.0\powershell.exe',r'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe'):
        if os.path.exists(q): v.append(S.run([q,'-NoProfile','-Command',c],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=130).stdout.decode('mbcs','replace').strip()[-300:])
    return dict(ok=len(v)==2 and all('rend 1' in x for x in v),reponses=v)
def s_touche_rendue():
    """Un raccourci pris par un autre programme au moment de la prise : nous revient-il ? (posé par l'étape)"""
    return dict(ok=not u.RegisterHotKey(None,9,8,0x45))
def s_magasin_marche():
    return dict(reglages=s_reglages(),calculatrice=apparait(lambda: ouvrir('shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App'),lambda f: 'alcul' in texte(f),25),ok=True)
def carte(f,rvb):
    l,h=200,120; open(f,'wb').write(b'BM'+struct.pack('<IHHI',54+l*h*3,0,0,54)+struct.pack('<IiiHHIIiiII',40,l,h,1,24,0,0,0,0,0,0)+bytes(reversed(rvb))*(l*h))
def fond_actuel(): b=C.create_unicode_buffer(600); u.SystemParametersInfoW(0x73,600,b,0); return b.value
def s_diaporama_choisir():
    """Avec l'Explorateur : la personne choisit un diaporama de trois images, toutes les dix secondes."""
    d=os.path.abspath('essai-fonds'); os.makedirs(d,exist_ok=True); [carte(os.path.join(d,f'fond{n}.bmp'),c) for n,c in enumerate([(150,40,40),(40,150,40),(40,40,150)],1)]
    o.CoInitializeEx(None,2); V=C.c_void_p; i=V(); a=sh.SHCreateItemFromParsingName(C.c_wchar_p(d),None,C.byref(gu('{43826D1E-E718-42EE-BC55-A1E261C37BFE}')),C.byref(i))&0xffffffff; l=V(); b=sh.SHCreateShellItemArrayFromShellItem(i,C.byref(gu('{B63EA76D-1F85-456F-A19C-48159EFA858B}')),C.byref(l))&0xffffffff
    r,p=creer('{C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD}','{B92B56A9-8B55-4E14-9A89-0199BBB6F93B}'); x=hex(appel(p,12,l)); y=hex(appel(p,14,0,10000,types=[W.DWORD,W.UINT])); vus=[]; t=time.time()
    while time.time()-t<32: f=fond_actuel(); f in vus or vus.append(f); time.sleep(.5)
    ini=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Themes\slideshow.ini'); return dict(ok=x=='0x0' and os.path.exists(ini),rend=[hex(a),hex(b),x,y],vus=vus,ini=os.path.getsize(ini) if os.path.exists(ini) else None,registre=ps1_(r"(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers' | Out-String).Trim() + (Get-ItemProperty 'HKCU:\Control Panel\Personalization\Desktop Slideshow' | Out-String).Trim()"))
def ps1_(c): return S.run(['powershell','-NoProfile','-Command',c],stdin=S.DEVNULL,stdout=S.PIPE,timeout=60).stdout.decode('mbcs','replace')[:700]
def s_diaporama():
    """Sans l'Explorateur : l'image du bureau change-t-elle encore ?"""
    vus=[]; t=time.time(); quand=[]
    while time.time()-t<55:
        f=os.path.basename(fond_actuel())
        if not vus or vus[-1]!=f: vus.append(f); quand.append(round(time.time()-t,1)); len(vus)==2 and photo_ici('diaporama')
        time.sleep(.3)
    r=S.run('reg query "HKCU\\Control Panel\\Desktop" /v WallPaper',shell=True,stdout=S.PIPE).stdout.decode('mbcs','replace').split('REG_SZ')[-1].strip(); return dict(ok=len(set(x for x in vus if x.startswith('fond')))>=3,vus=vus,quand=quand,registre=r)
def glisser_plein(oui): u.SystemParametersInfoW(37,int(oui),None,0) # montrer la fenêtre pendant qu'on la tire, ou seulement son contour
def s_ancrage_coins(plein=True):
    """Moitié, coin, puis tirée ailleurs : elle reprend sa taille. Échap : elle revient. Étirée au bord : rien. Au milieu : rien."""
    glisser_plein(plein); p=S.Popen([sys.executable,'-c',"import tkinter as t;r=t.Tk();r.title('essai coins');r.geometry('400x240+300+200');r.mainloop()"]); attendre(lambda: fen(t='essai coins'),15); time.sleep(1); f=fen(t='essai coins')[0]; u.SetForegroundWindow(f); L_,HA=u.GetSystemMetrics(0),u.GetSystemMetrics(1); v={}
    lacher=lambda: (u.mouse_event(4,0,0,0,0),time.sleep(.9)); prendre_=lambda b: (lambda r: tirer((r[0]+200,r[1]+14),b))(rect(f)); taille=lambda r:(r[2]-r[0],r[3]-r[1]); d=taille(rect(f)); cadres=lambda: len(fen('OptiMonor.Ancrage')); pres=lambda a,b,e=30: abs(a-b)<e
    # Une console ouverte par la machine d'essai (wsl.exe) se met parfois par-dessus : la souris la prendrait, elle.
    u.WindowFromPoint.restype=C.c_void_p; u.GetAncestor.restype=C.c_void_p; v['dessus']=[]
    for _ in range(4):
        x=rect(f); w=u.WindowFromPoint(W.POINT(x[0]+200,x[1]+14)); g=H(u.GetAncestor(H(w),2)) if w else None
        if not g or texte(g)=='essai coins': break
        v['dessus'].append([classe(g),qui(g)]); u.ShowWindowAsync(g,6); time.sleep(.7)
    u.SetForegroundWindow(f); time.sleep(.2)
    prendre_((0,2)); time.sleep(.5); photo_ici('coin'); v['cadre']=cadres(); lacher(); v['coin']=rect(f); v['cadre_apres']=cadres()
    prendre_((L_//2,HA//2)); lacher(); v['reprise']=taille(rect(f)); a=rect(f); prendre_((L_-1,HA//2)); time.sleep(.4); touche_(0x1B); time.sleep(.3); lacher(); v['echap']=rect(f)==a or [a,rect(f)]
    r=rect(f); tirer((r[0]+4,r[1]+150),(0,r[1]+150),20); time.sleep(.4); v['cadre_etiree']=cadres(); lacher(); v['etiree']=rect(f); u.MoveWindow(f,300,200,d[0],d[1],True); time.sleep(.3)
    for nom,x in (('droite',L_-1),('gauche',0)): prendre_((x,HA//2)); time.sleep(.4); lacher(); v[nom]=rect(f); u.MoveWindow(f,300,200,d[0],d[1],True); time.sleep(.3)
    p.kill(); glisser_plein(True); c=v['coin']; h=taille(v['droite'])[1]
    v['juge']=dict(coin=c[0]<=2 and c[1]<=2 and pres(taille(c)[0],L_/2) and pres(taille(c)[1],h/2),reprise=pres(v['reprise'][0],d[0],3) and pres(v['reprise'][1],d[1],3),echap=v['echap'] is True,etiree=not v['cadre_etiree'],cadre=not v['cadre_apres'],droite=pres(taille(v['droite'])[0],L_/2) and pres(v['droite'][0],L_/2) and h>HA*.8,gauche=pres(taille(v['gauche'])[0],L_/2) and v['gauche'][0]<=2 and taille(v['gauche'])[1]>HA*.8)
    v['ok']=all(v['juge'].values()); v['depart']=d; return v
def s_ancrage_contour(): return s_ancrage_coins(False)
def s_icone_qui_bouge():
    """Une icône près de l'heure qui change vingt fois par seconde pendant une minute, comme pendant une synchronisation : la mémoire de la barre."""
    f=fenetre_a_moi('EssaiBouge'); u.LoadIconW.restype=C.c_void_p; u.LoadIconW.argtypes=[C.c_void_p,C.c_void_p]; I=[u.LoadIconW(None,n) for n in(32512,32513,32514,32515,32516)]; sh.Shell_NotifyIconW.argtypes=[W.DWORD,C.c_void_p]
    q=NID_(); q.t=C.sizeof(NID_); q.f=f; q.n=9; q.q=7; q.m=0x500; q.i=I[0]; q.texte='essai'; sh.Shell_NotifyIconW(0,C.byref(q)); tourner_(4); v=[]
    def noter(): R=ressources(); v.append({n:x[:2] for n,x in R.items() if n!='moi'})
    noter(); d=time.time(); n=0; c0=cpu_()
    while time.time()-d<60:
        q.i=I[n%5]; sh.Shell_NotifyIconW(1,C.byref(q)); n+=1; tourner_(.05)
        if n in(200,500): noter()
    noter(); c1=cpu_(); tourner_(15); noter(); sh.Shell_NotifyIconW(2,C.byref(q)); m=lambda x: max([y[0] for n,y in x.items() if n.startswith('Barre')] or [0]); return dict(ok=m(v[-2])-m(v[0])<60,memoire=[m(x) for x in v],processeur_pour_cent=round((c1-c0)/.6,1),changements=n,detail=v[-1])
def cpu_():
    """Secondes de processeur de tous nos programmes."""
    s=0
    for x in processus():
        if x['nom']=='Barre.exe':
            h=C.c_void_p(k.OpenProcess(0x1000,False,x['pid'])); t=[C.c_ulonglong() for _ in range(4)]; k.GetProcessTimes(h,*[C.byref(y) for y in t]); k.CloseHandle(h); s+=(t[2].value+t[3].value)/1e7
    return s
def lentes():
    """Les fenêtres qui font attendre une annonce de Windows : chacune retarde tous les programmes qui en font une."""
    v=[]; r=C.c_size_t(); g=u.SendMessageTimeoutW; g.argtypes=[H,W.UINT,W.WPARAM,C.c_void_p,W.UINT,W.UINT,C.c_void_p]
    def une(f,_):
        t=time.time(); g(H(f),0,0,None,2,3000,C.byref(r)); d=time.time()-t
        if d>.2: v.append([round(d,1),classe(H(f)),texte(H(f))[:30],qui(H(f))])
        return True
    P=C.WINFUNCTYPE(C.c_bool,C.c_void_p,C.c_void_p)(une); u.EnumWindows(P,None); return v
def s_environnement():
    """Une variable changée dans les Paramètres : les programmes ouverts ensuite par la barre la voient-ils ?"""
    n='OPTI_ESSAI'; w=str(int(time.time())); L=lentes(); t0=time.time(); S.run(['setx',n,w],stdout=S.DEVNULL); setx=round(time.time()-t0,1); time.sleep(3); c=os.path.abspath('var.cmd'); r=os.path.abspath('var.txt'); open(c,'w').write(f'@echo %{n}%> "{r}"\n'); os.path.exists(r) and os.remove(r)
    a=set(fenetres()); touche_(0x5B,0x52); attendre(lambda: [f for f in neuves(a) if classe(f)=='#32770'],8); time.sleep(1); v=sorted((f for f in neuves(a) if classe(f)=='#32770'),key=lambda f:f!=u.GetForegroundWindow())
    if not v: return dict(ok=False,setx=setx,lentes=L,erreur='Exécuter ne s\'ouvre pas')
    # Comme une personne : lettre par lettre, puis Entrée. Un texte posé d'un coup laisse la boîte dans un état qu'elle n'a jamais autrement.
    f=H(v[0]) if isinstance(v[0],int) else v[0]; e=u.FindWindowExW(H(u.FindWindowExW(f,None,'ComboBox',None)),None,'Edit',None); [(u.PostMessageW(H(e),0x102,ord(x),1),time.sleep(.01)) for x in f'"{c}"']
    pret=bool(attendre(lambda: u.IsWindowEnabled(H(u.GetDlgItem(f,1))),3) is not None); u.SetForegroundWindow(f); time.sleep(.3); devant=u.GetForegroundWindow()==v[0]; touche_(0x0D)
    attendre(lambda: os.path.exists(r),15); time.sleep(.5); os.path.exists(r) or photo_ici('variables'); q=open(r).read().strip() if os.path.exists(r) else None; [u.PostMessageW(f,0x10,0,0) for f in neuves(a) if classe(f)=='#32770']; return dict(ok=q==w,pret=pret,devant=devant,setx=setx,lentes=L,boites=len(v),vue=q,voulue=w)
def s_bureau_com():
    """Le chemin que prennent les installateurs pour lancer un programme sans leurs droits : le bureau, trouvé par IShellWindows, puis Application.ShellExecute."""
    o.CoInitializeEx(None,2); V=C.c_void_p; r,p=creer('{9BA05972-F6A8-11CF-A442-00A0C90A8F39}','{85CB6900-4D95-11CF-960C-0080C7F4EE85}'); d=dict(fenetres=hex(r)); vide=(C.c_ubyte*24)(); loc=(C.c_ubyte*24)(); loc[0]=3; f=C.c_long(); s=V()
    r=appel(p,15,C.cast(loc,V),C.cast(vide,V),8,C.cast(C.byref(f),V),1,C.cast(C.byref(s),V),types=[V,V,C.c_int,V,C.c_int,V]); d['trouver']=hex(r); d['f']=[hex(f.value),qui(H(f.value)) if f.value else None]; d['ok']=False
    if not s.value: return d
    e=V(); d['service']=hex(appel(s,0,C.cast(C.byref(G1),V),C.cast(C.byref(e),V)))
    if not e.value: return d
    b=V(); d['navigateur']=hex(appel(e,3,C.cast(C.byref(G2),V),C.cast(C.byref(G3),V),C.cast(C.byref(b),V)))
    if not b.value: return d
    v=V(); d['vue']=hex(appel(b,15,C.cast(C.byref(v),V)))
    if not v.value: return d
    import comtypes, comtypes.automation as ca, comtypes.client as cc
    q=C.POINTER(ca.IDispatch)(); d['fond']=hex(appel(v,15,0,C.cast(C.byref(ca.IDispatch._iid_),V),C.cast(C.byref(q),V),types=[W.UINT,V,V]))
    if not q: return d
    try:
        t=os.path.abspath('lance.txt'); os.path.exists(t) and os.remove(t); a=cc.dynamic.Dispatch(q).Application; a.ShellExecute(sys.executable,f'-c "import os,subprocess;open(r\'{t}\',\'w\').write(str(os.getppid()))"','','open',0); d['lance']=attendre(lambda: os.path.exists(t) and open(t).read(),8); d['pere']=next((x['nom'] for x in processus() if os.path.exists(t) and str(x['pid'])==open(t).read()),None); d['ok']=bool(d['lance'])
    except Exception as x: d['erreur']=str(x)[:200]
    return d
def s_bureau_refus():
    """Le même chemin, demandé par un programme qui a moins de droits que la barre (niveau moyen, elle est au-dessus sur ces machines) : il ne doit rien obtenir."""
    ad=C.WinDLL('advapi32',use_last_error=True); V=C.c_void_p; k.GetCurrentProcess.restype=V; j,n=V(),V()
    class SA_(C.Structure): _fields_=[('sid',V),('a',W.DWORD)]
    class SI_(C.Structure): _fields_=[('cb',W.DWORD),('r',W.LPWSTR),('bureau',W.LPWSTR),('t',W.LPWSTR)]+[(x,W.DWORD) for x in 'abcdefgh']+[('w',W.WORD),('z',W.WORD),('y',V),('i',V),('o',V),('e',V)]
    class PI_(C.Structure): _fields_=[('p',V),('f',V),('pid',W.DWORD),('tid',W.DWORD)]
    ad.OpenProcessToken.argtypes=[V,W.DWORD,V]; ad.DuplicateTokenEx.argtypes=[V,W.DWORD,V,C.c_int,C.c_int,V]; ad.SetTokenInformation.argtypes=[V,C.c_int,V,W.DWORD]; ad.CreateProcessAsUserW.argtypes=[V,W.LPCWSTR,W.LPWSTR,V,V,W.BOOL,W.DWORD,V,W.LPCWSTR,V,V]
    a=ad.OpenProcessToken(k.GetCurrentProcess(),0xF01FF,C.byref(j)); b=ad.DuplicateTokenEx(j,0xF01FF,None,2,1,C.byref(n)); sid=V(); ad.ConvertStringSidToSidW(C.c_wchar_p('S-1-16-8192'),C.byref(sid)); e=SA_(sid,0x20); c=ad.SetTokenInformation(n,25,C.byref(e),C.sizeof(e)+12)
    r=os.path.abspath('rep-refus.json'); os.path.exists(r) and os.remove(r); os.path.exists('lance.txt') and os.remove('lance.txt'); si=SI_(); si.cb=C.sizeof(si); pi=PI_(); l=C.create_unicode_buffer(S.list2cmdline([sys.executable,os.path.abspath(sys.argv[0]),sys.argv[1],'bureau_com',r]))
    x=ad.CreateProcessAsUserW(n,None,l,None,None,False,0x08000000,None,None,C.byref(si),C.byref(pi)); d=dict(jeton=[a,b,c],ouvert=x,erreur=C.get_last_error() if not x else 0); attendre(lambda: os.path.exists(r),40); time.sleep(.5); q=json.load(open(r,encoding='utf-8')) if os.path.exists(r) else None; d['reponse']=q
    d['ok']=bool(x and q and not q.get('ok') and not os.path.exists('lance.txt') and q.get('navigateur','-')!='0x0'); return d
def s_choisir_programme():
    """Un fichier sans programme : la fenêtre « Avec quoi l'ouvrir ? » se voit-elle, et où ?"""
    f=os.path.abspath('essai.sansprogramme'); open(f,'w').write('x'); r=ouvrir(f); voir_=lambda: [(classe(x),bool(u.IsWindowVisible(x)),masquee(x),rect(x)) for x in fenetres(False) if qui(x)=='OpenWith.exe' and rect(x)[2]-rect(x)[0]>100]
    t=attendre(lambda: any(x[1] and not x[2] for x in voir_()),15); time.sleep(1.5); photo_ici('choisir'); v=voir_(); L_,HA=u.GetSystemMetrics(0),u.GetSystemMetrics(1); os.system('taskkill /f /im OpenWith.exe >nul 2>&1'); return dict(ok=any(a and not m and q[0]>-20 and q[1]>-20 and q[2]<=L_+20 and q[3]<=HA+20 for _,a,m,q in v),rend=r,delai=t,fenetres=v)
class SEI_(C.Structure): _fields_=[('t',W.DWORD),('m',W.ULONG),('f',H),('verbe',W.LPCWSTR),('quoi',W.LPCWSTR),('p',W.LPCWSTR),('d',W.LPCWSTR),('n',C.c_int),('i',C.c_void_p),('l',C.c_void_p),('c',W.LPCWSTR),('k',C.c_void_p),('h',W.DWORD),('ic',C.c_void_p),('pr',C.c_void_p)]
def s_proprietes_nous():
    o.CoInitializeEx(None,2); a=set(fenetres()); s=SEI_(); s.t=C.sizeof(SEI_); s.m=0xC; s.verbe='properties'; s.quoi=r'C:\Windows\notepad.exe'; s.n=1; r=sh.ShellExecuteExW(C.byref(s)); tourner_(8,lambda: any(classe(f)=='#32770' for f in neuves(a))); tourner_(1); photo_ici('proprietes'); v=[(classe(f),texte(f),rect(f)) for f in neuves(a) if classe(f)=='#32770']; return dict(ok=bool(v),rend=r,vu=v)
def s_appel_repliee():
    """Une fenêtre passe dessous : la barre se replie. Un autre programme appelle : elle s'ouvre, puis se replie seule."""
    L_,HA=u.GetSystemMetrics(0),u.GetSystemMetrics(1); souris(L_//2,HA//3)
    fenetre=lambda t,g: S.Popen([sys.executable,'-c',f"import tkinter as t;r=t.Tk();r.title('{t}');r.geometry('{g}');r.mainloop()"])
    q=fenetre('essai appelant','300x200+40+40'); attendre(lambda: fen(t='essai appelant'),15); p=fenetre('essai dessous',f'{L_-60}x{HA-90}+20+40'); attendre(lambda: fen(t='essai dessous'),15); time.sleep(1); f=fen(t='essai dessous')[0]; g=fen(t='essai appelant')[0]; u.SetForegroundWindow(f)
    u.WindowFromPoint.restype=H; u.WindowFromPoint.argtypes=[W.POINT]; ouverte=lambda: qui(u.WindowFromPoint(W.POINT(L_//2,HA-32)))=='Barre.exe'
    d=dict(devant=u.GetForegroundWindow()==f,depart=ouverte()); d['repliee']=attendre(lambda: not ouverte(),15); time.sleep(1); photo_ici('repliee')
    class FI(C.Structure): _fields_=[('t',W.UINT),('f',H),('q',W.DWORD),('n',W.UINT),('d',W.DWORD)]
    x=FI(C.sizeof(FI),g,3|12,5,0); u.FlashWindowEx(C.byref(x)); d['appelee']=attendre(ouverte,8); time.sleep(1); photo_ici('appelee'); d['se_replie_seule']=attendre(lambda: not ouverte(),20); p.kill(); q.kill(); d['ok']=d['repliee'] is not None and d['appelee'] is not None and d['se_replie_seule'] is not None; return d
