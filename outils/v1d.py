"""Exécuté par dedans.py, dans la session d'essai : v1d.py <action> [valeurs en JSON]. Rend `r`. Machines de GitHub seulement."""
import threading,json,base64
act=A[1]; P_=json.loads(base64.b64decode(A[2])) if len(A)>2 else {}; NOTES=r'Software\Opti Monor\Depart'; OUTILS=r'C:\essai-session\outils'
u.SendMessageW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]; dw=C.WinDLL('dwmapi'); dw.DwmGetWindowAttribute.argtypes=[H,W.DWORD,C.c_void_p,W.DWORD]
def masquee(f): m=W.DWORD(); dw.DwmGetWindowAttribute(f,14,C.byref(m),4); return m.value
def enfants(h):
    v=[]
    @C.WINFUNCTYPE(W.BOOL,H,W.LPARAM)
    def f(c,_): t=texte(c); t and v.append(t); return True
    u.EnumChildWindows(h,f,0); return v
def brut(cle,nom):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,cle,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY) as c: v,g=winreg.QueryValueEx(c,nom); return [v if isinstance(v,(str,int)) else repr(v),g]
    except OSError: return None
def a_nous(): v=brut(WL,'Shell'); return bool(v and '--ouvrir-la-session' in str(v[0]))
def chemin_de(pid):
    h=k.OpenProcess(0x1000,False,pid)
    if not h: return ''
    b=C.create_unicode_buffer(1024); n=W.DWORD(1024); k.QueryFullProcessImageNameW.argtypes=[C.c_void_p,W.DWORD,W.LPWSTR,C.c_void_p]; k.QueryFullProcessImageNameW(h,0,b,C.byref(n)); k.CloseHandle(h); return b.value
def les_notres(): return [x for x in processus() if x['ses']==ma_session() and x['nom'].lower() in('optimonorrust.exe','barre.exe','depart.exe','batteries.exe','melangeur.exe','taches.exe','installer.exe','mauvais.exe')]
def applis(): return [(pid_de(f),chemin_de(pid_de(f))) for f in fenetres() if classe(f)=='OptiMonorRust']
def tuer(v):
    for x in v: h=k.OpenProcess(1,False,x['pid']); h and k.TerminateProcess(h,1); h and k.CloseHandle(h)
def installer():
    """L'installateur, comme la personne : il s'ouvre, elle clique sur son premier bouton. Pendant ce temps, tout ce qui change est daté. `couper` : tout s'arrête net à ce moment-là."""
    d=P_['dossier']; J=d+r'\Application\Donnees\maj-en-cours.json'; exe=d+r'\OptiMonorRust.exe'; bar=d+r'\Application\Lanceur\Barre.exe'; couper=P_.get('couper'); t0=time.time(); frise=[]; fautes=[]; coupe=[]; stop=[]; avant={p for p,_ in applis()}
    k.CreateFileW.restype=C.c_void_p; k.CreateFileW.argtypes=[W.LPCWSTR,W.DWORD,W.DWORD,C.c_void_p,W.DWORD,W.DWORD,C.c_void_p]
    p=S.Popen([P_['exe']],cwd=os.path.dirname(P_['exe']),stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL)
    def trancher(ou):
        v=les_notres(); tuer([x for x in v if x['pid']==p.pid]); tuer(v); tuer(les_notres()); coupe.append([round(time.time()-t0,2),ou,dict(application=os.path.exists(exe),barre=os.path.exists(bar),journal=os.path.exists(J),shell=brut(WL,'Shell'),voulu=brut(NOTES,'Voulu'))])
    def guet():
        vu=None
        while not stop:
            e=dict(shell=a_nous(),echange=os.path.exists(J),appli=os.path.exists(exe),barre=os.path.exists(bar))
            if e['echange'] and a_nous() and os.path.exists(J): fautes.append(round(time.time()-t0,3))
            if e!=vu: frise.append([round(time.time()-t0,2),e]); vu=e
            if couper=='eteint' and not e['shell'] and not coupe: trancher('dès que le réglage est éteint')
            time.sleep(.004)
    def verrou():
        f={'barre':bar,'programme':exe,'taches':d+r'\Application\Lanceur\Taches.exe'}[couper]+'.neuf'
        while not stop:
            h=k.CreateFileW(f,0x80000000,3,None,3,0,None) # lu et écrit par d'autres, mais pas renommé : l'échange attend ici
            if h and h!=C.c_void_p(-1).value:
                if attendre(lambda: os.path.exists(J) and not os.path.exists(f[:-5]),20,.002) is not None: time.sleep(.2); trancher('pendant le remplacement de '+os.path.basename(f[:-5]))
                k.CloseHandle(h); return
            time.sleep(.001)
    def voleur():
        # Un antivirus : il retire le nouveau programme juste après sa copie.
        f=d+r'\Application\Lanceur\Depart.exe'
        while not stop:
            if os.path.exists(J) and os.path.exists(f) and not open(f,'rb').read().endswith(b'vieux'):
                try: os.remove(f); frise.append([round(time.time()-t0,2),'Depart.exe retiré']); return
                except OSError: pass
            time.sleep(.01)
    F=[guet]+([verrou] if couper in('barre','programme','taches') else [])+([voleur] if P_.get('voleur') else []); T=[threading.Thread(target=x,daemon=True) for x in F]
    boites=[]; h0=[]
    def boite(): return [f for f in fenetres() if classe(f)=='#32770' and pid_de(f)==p.pid]
    if attendre(lambda: boite() and enfants(boite()[0]),25) is None: return dict(erreur="la boîte ne s'ouvre pas",code=p.poll())
    h0=boite()[0]; boites.append(enfants(h0)); P_.get('photo') and photo_(P_['photo']); [x.start() for x in T]; time.sleep(.3); u.SendMessageW(h0,0x466,100,0); fin=time.time()+P_.get('temps',200); clics=0
    while time.time()<fin and p.poll() is None:
        for f in boite():
            t=enfants(f)
            if f!=h0 and t and t not in boites: boites.append(t)
            if f!=h0 and ('Fermer' in t or 'Close' in t): P_.get('photo') and photo_(P_['photo']+'-fin'); u.SendMessageW(f,0x466,2,0); clics+=1
        if couper=='ouverte' and not coupe and [x for x in applis() if x[0] not in avant]: trancher("dès que la nouvelle version s'est ouverte")
        time.sleep(.05)
    r=dict(code=p.poll(),temps=round(time.time()-t0,1),boites=boites); p.poll() is None and p.kill()
    if couper and couper!='ouverte': attendre(lambda: coupe,3)
    if couper=='ouverte' and not coupe and attendre(lambda: [x for x in applis() if x[0] not in avant],20) is not None: trancher("dès que la nouvelle version s'est ouverte")
    time.sleep(1); stop.append(1); return dict(r,frise=frise,fautes=fautes,coupe=coupe,applis=applis())
UIA=r'''param($classe,$nom,$attente)
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes; $A=[System.Windows.Automation.AutomationElement]; $S=[System.Windows.Automation.TreeScope]; $P=[System.Windows.Automation.PropertyCondition]
[Console]::OutputEncoding=[Text.Encoding]::UTF8; $fin=(Get-Date).AddSeconds([int]$attente); $dit=''
do { $w=$A::RootElement.FindFirst($S::Children,(New-Object $P($A::ClassNameProperty,$classe)))
 if($w){ $v=$w.FindAll($S::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
  if($nom -eq '*'){ foreach($e in $v){ $c=$e.Current; "$($c.ControlType.ProgrammaticName) | $($c.Name) | $($c.IsEnabled)" }; exit }
  $e=$v | ?{ $_.Current.Name -eq $nom -and $_.Current.IsEnabled } | %{ $i=$null; if($_.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$i) -or $_.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$i) -or $_.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern,[ref]$i)){ $i } } | Select -First 1
  if($e){ if($e -is [System.Windows.Automation.InvokePattern]){ $e.Invoke() } elseif($e -is [System.Windows.Automation.TogglePattern]){ $e.Toggle() } else { $e.Select() }; 'cliqué'; exit } }
 Start-Sleep -Milliseconds 400 } while((Get-Date) -lt $fin)
'INTROUVABLE'
'''
def uia(nom,attente=15,classe_='OptiMonorRust'):
    f=os.path.join(os.path.dirname(OUTILS),'demandes',f'uia-{os.getpid()}.ps1'); open(f,'w',encoding='utf-8-sig').write(UIA)
    try: q=S.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',f,classe_,nom,str(attente)],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=attente+60); return q.stdout.decode('utf-8','replace').strip()
    except S.TimeoutExpired: return 'uia trop long'
def clics():
    """Une suite de boutons de l'application, par leur nom, comme le ferait un lecteur d'écran."""
    r=[]
    for x in P_['noms']:
        if isinstance(x,(int,float)): time.sleep(x); continue
        if x.startswith('photo '): r.append(photo_(x[6:])); continue
        r.append([x if x!='*' else 'tout',uia(x,P_.get('attente',20))]); 
        if r[-1][1]=='INTROUVABLE': break
    return r
def cadres(): return [f for f in fenetres() if classe(f)=='ApplicationFrameWindow' and texte(f) and not masquee(f)]
def ouvrir_de_loin():
    """Un autre programme, tout petit, demande une adresse à Windows. Rend quand une application du Store est vraiment à l'écran."""
    avant=set(cadres()); vus=[]; fini=[]
    def g():
        while not fini: des('explorer.exe') and [x for x in des('explorer.exe') if x['ses']==ma_session()] and vus.append(1); time.sleep(.1)
    threading.Thread(target=g,daemon=True).start(); t0=time.time()
    q=S.run([sys.executable,'-c','import os,sys,ctypes;ctypes.windll.user32.AllowSetForegroundWindow(-1);os.startfile(sys.argv[1])',P_['quoi']],stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT)
    t=attendre(lambda: [f for f in cadres() if f not in avant],40); time.sleep(3); n=[f for f in cadres() if f not in avant]; fini.append(1)
    r=dict(demande=q.returncode,delai=round(time.time()-t0-3,2) if t is not None else None,fenetres=[(texte(f),rect(f),u.GetForegroundWindow()==f) for f in n],explorer=len(vus),photo=photo_(P_['photo']),dit=q.stdout.decode('utf-8','replace')[-200:])
    [u.PostMessageW(f,0x10,0,0) for f in n]; time.sleep(2.5); r['fermée']=not [f for f in cadres() if f in n]; return r
def protocole(x):
    try: winreg.CloseKey(winreg.OpenKey(winreg.HKEY_CLASSES_ROOT,x)); return True
    except OSError: return False
def visible(nom):
    p={x['pid'] for x in des(nom) if x['ses']==ma_session()}; return [f for f in fenetres() if pid_de(f) in p and rect(f)[2]-rect(f)[0]>200 and classe(f) not in('MSCTFIME UI','IME')]
def vider():
    for n in('Taches-relais.exe','Taches.exe','Taskmgr.exe'): tuer([x for x in des(n) if x['ses']==ma_session()])
    attendre(lambda: not [x for n in('Taskmgr.exe','Taches.exe','Taches-relais.exe') for x in des(n) if x['ses']==ma_session()],8)
def gestionnaire():
    """Trois façons de le demander : Ctrl + Maj + Échap, taskmgr.exe par son nom, et une ligne de commande. Qui s'ouvre ?"""
    r={}
    for nom,f in(('ctrl+maj+échap',lambda: touches(0x11,0x10,0x1B)),('taskmgr.exe',lambda: os.startfile(r'C:\Windows\System32\taskmgr.exe')),('start taskmgr',lambda: S.Popen('cmd /c start taskmgr',stdin=S.DEVNULL,creationflags=0x08000000))):
        vider(); d=time.time()
        try: f()
        except OSError as x: r[nom]=[repr(x)[:120],0]; continue
        v=None
        while time.time()-d<P_.get('temps',20) and not v: v=next((n for n in('Taches.exe','Taskmgr.exe') if visible(n)),None); time.sleep(.03)
        r[nom]=[v,round(time.time()-d,2)]
        if v=='Taches.exe': time.sleep(1.5); r[nom].append('aussi Taskmgr' if visible('Taskmgr.exe') else chemin_de(pid_de(visible(v)[0])) if visible(v) else 'parti')
        if nom.startswith('ctrl') and P_.get('photo'): photo_(P_['photo'])
    vider(); return r
def registre():
    def tout(cle):
        v={}
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER,cle,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY) as c:
                i=0
                while True:
                    try: n,x,g=winreg.EnumValue(c,i); v[n]=[repr(x)[:200],g]; i+=1
                    except OSError: break
                i=0
                while True:
                    try: n=winreg.EnumKey(c,i); v[n+'\\']=tout(cle+'\\'+n); i+=1
                    except OSError: break
        except OSError: return None
        return v
    menu=os.path.join(os.environ['APPDATA'],r'Microsoft\Windows\Start Menu\Programs')
    return dict(shell=brut(WL,'Shell'),opti=tout(r'Software\Opti Monor'),run=tout(R_RUN),menu=[x for x in os.listdir(menu) if x.endswith('.lnk')],ouverts=[x['nom'] for x in les_notres()])
R_RUN=r'Software\Microsoft\Windows\CurrentVersion\Run'
if act=='installer': r=installer()
if act=='clics': r=clics()
if act=='store': r=ouvrir_de_loin()
if act=='ouvrir': os.startfile(P_['quoi']); r=attendre(lambda: [texte(f) for f in cadres()],30)
if act=='cadres': attendre(cadres,20); r=[texte(f) for f in cadres()]
if act=='fermer_dossiers': r=[u.PostMessageW(f,0x10,0,0) for f in fenetres() if classe(f)=='CabinetWClass']
if act=='fermer_cadres': r=[(texte(f),u.PostMessageW(f,0x10,0,0)) for f in cadres()]; attendre(lambda: not cadres(),8)
if act=='jeu':
    # Un jeu en plein écran : il se réduit quand il perd la main, et n'écoute rien pendant 2,5 s quand on y revient.
    JEU="import tkinter as t,time\nr=t.Tk();r.title('essai-jeu');r.configure(bg='#204060');r.attributes('-fullscreen',1,'-topmost',1);S=[0]\ndef perdu(e):\n    if e.widget is r and S[0]==0: S[0]=1;r.attributes('-topmost',0);r.iconify()\ndef revenu(e):\n    if e.widget is r and S[0]==1 and r.state()!='iconic': S[0]=2;time.sleep(2.5);r.after(300,lambda:S.__setitem__(0,0))\nr.bind('<FocusOut>',perdu);r.bind('<FocusIn>',revenu);r.bind('<Map>',revenu);r.after(30000,r.destroy);r.focus_force();r.mainloop()"
    AUTRE="import tkinter as t\nr=t.Tk();r.title('essai-autre');r.geometry('500x300+100+100');r.after(30000,r.destroy);r.focus_force();r.mainloop()"
    la=lambda n: next((f for f in fenetres(False) if texte(f)==n),None); q=[S.Popen([sys.executable,'-c',JEU],stdin=S.DEVNULL,creationflags=8)]; attendre(lambda: la('essai-jeu'),15); time.sleep(1.5); q.append(S.Popen([sys.executable,'-c',AUTRE],stdin=S.DEVNULL,creationflags=8)); attendre(lambda: la('essai-autre'),15); time.sleep(1.5)
    u.SetForegroundWindow.argtypes=[H]; u.keybd_event(0x87,0,0,0); u.keybd_event(0x87,0,2,0); u.SetForegroundWindow(la('essai-autre')); time.sleep(1.5); depart_=texte(u.GetForegroundWindow()); u.keybd_event(0x12,0,0,0); time.sleep(.05); u.keybd_event(9,0,0,0); time.sleep(.05); u.keybd_event(9,0,2,0); time.sleep(.35); u.keybd_event(0x12,0,2,0); d=time.time(); suite=[]
    while time.time()-d<10:
        f=u.GetForegroundWindow(); n='aucune' if not f else 'jeu' if f==la('essai-jeu') else 'autre' if f==la('essai-autre') else classe(f)
        if not suite or suite[-1][1]!=n: suite.append((round(time.time()-d,2),n))
        time.sleep(.01)
    r=dict(depart=depart_,suite=suite,fin=suite[-1][1],reduit=bool(u.IsIconic(la('essai-jeu')))); [x.kill() for x in q]
if act=='protocoles': r=[x for x in P_['noms'] if protocole(x)]
if act=='gestionnaire': r=gestionnaire()
if act=='registre': r=registre()
if act=='reduire': r=[u.ShowWindow(f,6) for f in fenetres() if classe(f)=='OptiMonorRust']; time.sleep(1.5)
if act=='applis': r=applis()
if act=='fermer_appli': r=[u.PostMessageW(f,0x10,0,0) for f in fenetres() if classe(f)=='OptiMonorRust']
if act=='tuer_tout': r=len(les_notres()); tuer(les_notres()); tuer(les_notres())
if act=='brut': r=brut(P_['cle'],P_['nom'])
if act=='droits': import ctypes; r=dict(admin=ctypes.windll.shell32.IsUserAnAdmin(),locale=os.environ.get('LOCALAPPDATA'),profil=os.environ.get('USERPROFILE'))
