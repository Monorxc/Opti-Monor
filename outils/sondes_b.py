# Suite de sondes.py, lue par lui : ce qui se mesure avant et après chaque reprise.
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
    A=[x[3] for x in d]; return dict(ok=A[-1]-A[0]<50,atomes=A,detail=d)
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
        if os.path.exists(q): v.append(S.run([q,'-NoProfile','-Command',c],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=60).stdout.decode('mbcs','replace').strip()[-300:])
    return dict(ok=len(v)==2 and all('rend 1' in x for x in v),reponses=v)
def s_touche_rendue():
    """Un raccourci pris par un autre programme au moment de la prise : nous revient-il ? (posé par l'étape)"""
    return dict(ok=not u.RegisterHotKey(None,9,8,0x45))
def s_magasin_marche():
    return dict(reglages=s_reglages(),calculatrice=apparait(lambda: ouvrir('shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App'),lambda f: 'alcul' in texte(f),25),ok=True)
