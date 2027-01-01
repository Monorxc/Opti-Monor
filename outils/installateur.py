# Les vrais programmes, sur une machine jetable : mise à jour avec tout ouvert, réinstallation, première installation.
import ctypes as C,glob,hashlib,json,os,shutil,subprocess,sys,time,winreg,zipfile
from ctypes import wintypes as W
u=C.windll.user32; k=C.windll.kernel32
u.SendMessageW.argtypes=[W.HWND,C.c_uint,C.c_size_t,C.c_ssize_t]; k.OpenProcess.restype=C.c_void_p
k.QueryFullProcessImageNameW.argtypes=[C.c_void_p,C.c_uint,C.c_wchar_p,C.POINTER(C.c_uint)]; k.CloseHandle.argtypes=[C.c_void_p]
ICI=os.getcwd(); rate=[]; notes=[]
def dire(ok,quoi,plus=''):
    notes.append(f"{'OK   ' if ok else 'ECHEC'} {quoi} [{plus}]"); print(notes[-1],flush=True)
    if not ok: rate.append(quoi)
def arret(*e):
    import traceback
    t=''.join(traceback.format_exception(*e)); print(t)
    for j in glob.glob(os.path.expanduser('~')+r'\Downloads\Opti Monor Rust\Application\Donnees\barre\barre.log'): t+=open(j,encoding='utf-8',errors='replace').read()[-1500:]
    print('::error title=Arret::'+('\n'.join(notes)+'\n'+t).replace('%','%25').replace('\r','').replace('\n','%0A'),flush=True)
sys.excepthook=arret
def chemin(pid):
    h=k.OpenProcess(0x1000,False,pid)
    if not h: return ''
    t=C.create_unicode_buffer(1024); n=C.c_uint(1024); k.QueryFullProcessImageNameW(h,0,t,C.byref(n)); k.CloseHandle(h); return t.value
def fenetres(classe):
    v=[]
    @C.WINFUNCTYPE(C.c_bool,W.HWND,W.LPARAM)
    def f(h,_):
        c=C.create_unicode_buffer(99); u.GetClassNameW(h,c,99)
        if c.value==classe and u.IsWindowVisible(h):
            p=W.DWORD(); u.GetWindowThreadProcessId(h,C.byref(p)); v.append((h,p.value,chemin(p.value)))
        return True
    u.EnumWindows(f,0); return v
def attendre(f,s=40):
    fin=time.time()+s
    while time.time()<fin:
        r=f()
        if r: return r
        time.sleep(.25)
def textes(h):
    v=[]
    @C.WINFUNCTYPE(C.c_bool,W.HWND,W.LPARAM)
    def f(c,_):
        t=C.create_unicode_buffer(300); u.GetWindowTextW(c,t,300)
        if t.value: v.append(t.value)
        return True
    u.EnumChildWindows(h,f,0); return v
def procs(nom): 
    o=subprocess.run(['tasklist','/fo','csv','/nh','/fi',f'imagename eq {nom}'],capture_output=True,text=True).stdout
    return [int(l.split('","')[1]) for l in o.splitlines() if l.startswith('"')]
def version(f): return subprocess.run(['powershell','-NoProfile','-Command',f"(Get-Item '{f}').VersionInfo.ProductVersion"],capture_output=True,text=True).stdout.strip()
def remplir(d,exe):
    l=d+'/Application/Lanceur'; os.makedirs(l); shutil.copy(exe,d+'/OptiMonorRust.exe'); shutil.copy('Config.psd1',d)
    for f in glob.glob('Application/*.psd1'): shutil.copy(f,d+'/Application')
    shutil.copytree('Application/Langues',d+'/Application/Langues'); shutil.copy('Application/Lanceur/Pilotes.js',l); shutil.copy('prog/Barre.exe',l)
def installer(quoi,ou=ICI,voulu=None):
    t0=time.time(); p=subprocess.Popen([ou+'/Opti Monor - installer.exe'],cwd=ou)
    b=attendre(lambda:[x for x in fenetres('#32770') if x[1]==p.pid],20)
    if not b: dire(False,quoi+' : la boîte s\'ouvre',f'code {p.poll()}'); return None
    x=textes(b[0][0]); print('   boîte :',x,flush=True)
    u.SendMessageW(b[0][0],0x466,100,0)
    try: c=p.wait(150)
    except subprocess.TimeoutExpired: dire(False,quoi+' : il finit',str([textes(x[0]) for x in fenetres('#32770')])); p.kill(); return None
    print(f'   fini en {time.time()-t0:.1f} s, code {c}',flush=True); return c
neuf='paquet/Opti Monor Rust'; remplir(neuf,'prog/neuf.exe'); open(neuf+'/Application/Applis.psd1','a').write('\n# neuf\n')
with open(neuf+'/Application/Lanceur/Barre.exe','ab') as f: f.write(b'neuf')
shutil.make_archive('paquet','zip','paquet'); z=zipfile.ZipFile('paquet.zip','a'); z.comment=b'a'*40; z.close() # comme « git archive »
entier=open('prog/neuf.exe','rb').read()+open('paquet.zip','rb').read(); open('Opti Monor - installer.exe','wb').write(entier); open('coupe.exe','wb').write(entier[:-5000])
d=os.path.expanduser('~')+r'\Downloads\Opti Monor Rust'; remplir(d,'prog/vieux.exe'); exe=d+r'\OptiMonorRust.exe'; barre=d+r'\Application\Lanceur\Barre.exe'
donnees=d+r'\Application\Donnees'; os.makedirs(donnees+r'\barre'); open(donnees+r'\langue.txt','w').write('fr'); open(donnees+r'\barre\barre.ini','w').write('Hauteur=52\n'); open(donnees+r'\temoin.json','w').write('{"a":1}')
run=winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Run',0,winreg.KEY_ALL_ACCESS); winreg.SetValueEx(run,'Opti Monor Barre',0,winreg.REG_SZ,f'"{barre}"')
# 1. Tout est ouvert.
subprocess.Popen([exe]); subprocess.Popen([barre],cwd=os.path.dirname(barre))
a=attendre(lambda:fenetres('OptiMonorRust')); dire(bool(a),"l'ancienne version est ouverte",version(exe)); time.sleep(6)
subprocess.run([barre,'--remplacer','oui'],timeout=90); etat=lambda:subprocess.run([barre,'--etat'],timeout=30).returncode
dire(bool(attendre(lambda:etat()==2,60)),'la barre remplace celle de Windows',str(etat())); ini=lambda:dict(l.strip().split('=',1) for l in open(donnees+r'\barre\barre.ini',encoding='utf-8-sig',errors='replace') if '=' in l)
dire(ini().get('Remplacer')=='1','ce choix est noté'); vieux=a[0][1] if a else 0
installer('mise à jour',voulu=d)
b=attendre(lambda:[x for x in fenetres('OptiMonorRust') if x[1]!=vieux]); dire(bool(b) and b[0][2].lower()==exe.lower(),'la nouvelle version est ouverte, au même endroit',str(b and b[0][2].split('\\')[-3:]))
time.sleep(5); dire(version(exe)=='0.8.31','sa version',version(exe)); dire(len(fenetres('OptiMonorRust'))==1,'une seule application',str(len(fenetres('OptiMonorRust'))))
dire(open(barre,'rb').read().endswith(b'neuf') and bool(procs('Barre.exe')) and all(chemin(p).lower()==barre.lower() for p in procs('Barre.exe')),'la nouvelle barre est ouverte',str(procs('Barre.exe')))
dire(bool(attendre(lambda:etat()==2,60)) and ini().get('Remplacer')=='1','la barre remplace de nouveau celle de Windows',str(etat()))
dire(open(donnees+r'\temoin.json').read()=='{"a":1}' and 'Hauteur=52' in open(donnees+r'\barre\barre.ini',encoding='utf-8',errors='replace').read(),'les réglages sont là')
def note():
    try: return winreg.QueryValueEx(winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Opti Monor'),'Dossier')[0]
    except OSError as e: return str(e)
dire(note().lower()==d.lower(),'son dossier est noté'); dire(not os.path.exists(donnees+r'\maj'),'le paquet déballé est parti'); print('   bilan :',os.path.exists(donnees+r'\maj.json'))
# Un téléchargement coupé, avec l'application ouverte : il le dit, et elle ne bouge pas.
p=subprocess.Popen([ICI+'/coupe.exe']); b=attendre(lambda:[x for x in fenetres('#32770') if x[1]==p.pid],20); dire(bool(b) and len(fenetres('OptiMonorRust'))==1,'un fichier coupé le dit',str(b and textes(b[0][0]))); b and u.SendMessageW(b[0][0],0x466,2,0); p.wait(20)
# 2. La même, encore : sans rien d'ouvert, avec un fichier manquant.
subprocess.run(['taskkill','/f','/im','OptiMonorRust.exe'],capture_output=True); os.remove(d+r'\Application\Outils.psd1'); time.sleep(1)
installer('réinstallation'); dire(os.path.exists(d+r'\Application\Outils.psd1') and bool(attendre(lambda:fenetres('OptiMonorRust'))),'le fichier manquant revient, et elle s\'ouvre')
time.sleep(4)
def tout_fermer():
    subprocess.run([barre,'--quitter'],timeout=90); [subprocess.run(['taskkill','/f','/im',x],capture_output=True) for x in ('OptiMonorRust.exe','Barre.exe')]; time.sleep(2)
def oublier():
    for c,v in ((r'Software\Microsoft\Windows\CurrentVersion\Run','Opti Monor Barre'),(r'Software\Opti Monor','Dossier')):
        try: winreg.DeleteValue(winreg.OpenKey(winreg.HKEY_CURRENT_USER,c,0,winreg.KEY_ALL_ACCESS),v)
        except OSError: pass
# L'application retirée par un antivirus.
tout_fermer(); os.remove(exe); installer('réparation',voulu=d); b=attendre(lambda:fenetres('OptiMonorRust')); dire(bool(b) and b[0][2].lower()==exe.lower() and version(exe)=='0.8.31','elle est revenue à sa place',version(exe))
# L'installateur rangé dans le dossier d'Opti Monor, et rien qui dise où il est.
time.sleep(4); tout_fermer(); oublier(); shutil.copy(ICI+'/Opti Monor - installer.exe',d); installer('depuis son dossier',d,voulu=d); b=attendre(lambda:fenetres('OptiMonorRust')); dire(bool(b) and b[0][2].lower()==exe.lower() and note().lower()==d.lower(),'au même endroit, et noté',note())
dire(open(donnees+r'\temoin.json').read()=='{"a":1}','les réglages sont toujours là'); os.remove(d+'/Opti Monor - installer.exe')
# « Autre dossier... » : la fenêtre de Windows s'ouvre, et se ferme.
p=subprocess.Popen([ICI+'/Opti Monor - installer.exe']); b=attendre(lambda:[x for x in fenetres('#32770') if x[1]==p.pid],20); h=b[0][0]; u.PostMessageW(h,0x466,101,0)
c=attendre(lambda:[x for x in fenetres('#32770') if x[1]==p.pid and x[0]!=h],20); dire(bool(c) and not [t for t in textes(c[0][0]) if t==d],"« Autre dossier » s'ouvre",str(c and textes(c[0][0])[:12]))
if c: time.sleep(2); u.PostMessageW(c[0][0],0x111,2,0)
e=attendre(lambda:[x for x in fenetres('#32770') if x[1]==p.pid and (not c or x[0]!=c[0][0])],20); dire(bool(e),'puis la question revient',str(e and textes(e[0][0])[:4])); e and u.PostMessageW(e[0][0],0x466,2,0)
try: p.wait(20)
except Exception: dire(False,'il se ferme'); p.kill()
# 3. Un PC sans Opti Monor.
tout_fermer(); oublier(); os.chdir(ICI); shutil.rmtree(d,ignore_errors=True); dire(not os.path.exists(exe),'plus rien de l\'ancien',str(os.listdir(d) if os.path.exists(d) else ''))
installer('première installation'); n=os.environ['LOCALAPPDATA']+r'\Programs\Opti Monor'
c=attendre(lambda:fenetres('OptiMonorRust')); dire(bool(c) and c[0][2].lower()==(n+r'\OptiMonorRust.exe').lower(),'installée et ouverte',str(c and c[0][2].split('\\')[-4:]))
l=glob.glob(os.environ['APPDATA']+r'\Microsoft\Windows\Start Menu\Programs\Opti Monor*.lnk'); dire(len(l)==1,'son raccourci est dans le menu Démarrer',str([os.path.basename(x) for x in l])); dire(note().lower()==n.lower(),'son dossier est noté')
for f in glob.glob(d+r'\*.log')+glob.glob(n+r'\*.log'): print(open(f,encoding='utf-8',errors='replace').read()[-800:])
print(f"::{'error' if rate else 'notice'} title=Installateur::"+'%0A'.join(notes)); sys.exit(bool(rate))
