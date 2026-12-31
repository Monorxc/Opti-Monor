"""Une vraie Corbeille, sur une machine de GitHub : mise dedans par Windows ou par nous, relue par un lecteur à part, comparée octet par octet."""
from communs2 import *
import hashlib, random, struct, shutil, threading, stat
EXE=os.path.abspath('prog/Dossiers.exe'); R=r'C:\Essai Corbeille'; RATES=[]; FAITS=[0]
L=lambda p:p if p.startswith('\\\\?\\') else '\\\\?\\'+p
def ok(nom,vrai,*d):
    FAITS[0]+=1
    if not vrai: RATES.append(nom)
    dire('OK  ' if vrai else 'RATÉ',nom,'' if vrai and not d else '|',*[str(x)[:600] for x in d]); return vrai
SID=S.run(['whoami','/user','/fo','csv','/nh'],capture_output=True,text=True).stdout.strip().split('","')[1].strip('"')
# ------------------------------------------------------------------ L'aide de Dossiers, celle de la version livrée
def _s(t): b=t.encode('utf-16-le','surrogatepass'); return struct.pack('<I',len(b)//2)+b
def _v(v): return struct.pack('<I',len(v))+b''.join(_s(x) for x in v)
class Aide:
    """Le programme livré, à qui l'on parle comme sa fenêtre."""
    def __init__(s): s.p=S.Popen([EXE,'--aide','--langue','fr'],stdin=S.PIPE,stdout=S.PIPE,stderr=S.DEVNULL); s.id=0
    def envoyer(s,code,corps): s.id+=1; o=struct.pack('<III',3,s.id,code)+corps; s.p.stdin.write(struct.pack('<I',len(o))+o); s.p.stdin.flush()
    def recevoir(s):
        n=s.p.stdout.read(4)
        if len(n)<4: return None
        n=struct.unpack('<I',n)[0]; b=b''
        while len(b)<n:
            x=s.p.stdout.read(n-len(b))
            if not x: return None
            b+=x
        i=[8]
        def e(): i[0]+=4; return struct.unpack_from('<I',b,i[0]-4)[0]
        def t(): n=e(); i[0]+=2*n; return b[i[0]-2*n:i[0]].decode('utf-16-le','surrogatepass')
        def tr(): return [(e(),t(),t()) for _ in range(e())]
        def l(): return [t() for _ in range(e())]
        r=dict(traces=tr(),reste=tr(),neufs=l(),definitifs=l(),pris=l(),arrete=e()); r['question']=t(); r['souci']=t(); return r
    def fin(s):
        s.p.stdin.close()
        try: s.p.wait(20)
        except S.TimeoutExpired: s.p.kill()
def faire(code,corps):
    a=Aide(); a.envoyer(code,corps); r=a.recevoir(); a.fin(); return r
jeter=lambda v:faire(4,_v(v)+struct.pack('<I',1))
restaurer=lambda v,cote=0:faire(7,_v(v)+struct.pack('<I',cote))
vider=lambda v:faire(8,_v(v))
def annuler(tr): return faire(6,struct.pack('<I',len(tr))+b''.join(struct.pack('<I',n)+_s(a)+_s(b) for n,a,b in tr)+struct.pack('<III',0xffffffff,0x7fffffff,0))
# ------------------------------------------------------------------ Windows
class FO(C.Structure): _fields_=[('h',P),('f',W.UINT),('de',W.LPCWSTR),('vers',W.LPCWSTR),('d',W.WORD),('a',W.BOOL),('n',P),('t',W.LPCWSTR)]
sh.SHFileOperationW.argtypes=[P]
def windows_jette(v):
    """Redemandé si un autre programme (l'antivirus) tenait un fichier à cet instant."""
    for i in range(5):
        r=_windows_jette([x for x in v if os.path.lexists(L(x))]); reste=[x for x in v if os.path.lexists(L(x))]
        if not reste: return r
        dire('    Windows en a laissé',len(reste),'sur',len(v),': code',r,reste[:2]); time.sleep(1)
    return r
def _windows_jette(v):
    b=C.create_unicode_buffer('\0'.join(v)+'\0\0'); f=FO(None,3,C.cast(b,W.LPCWSTR),None,0x40|0x10|0x4|0x400,0,None,None); return sh.SHFileOperationW(C.byref(f)),f.a
class QI(C.Structure): _fields_=[('cb',W.DWORD),('taille',C.c_longlong),('n',C.c_longlong)]
def windows_compte(d=None): q=QI(C.sizeof(QI)); sh.SHQueryRecycleBinW.argtypes=[W.LPCWSTR,P]; r=sh.SHQueryRecycleBinW(d,C.byref(q)); return (q.n,q.taille) if r==0 else hex(r&0xffffffff)
def windows_vide(d=None): sh.SHEmptyRecycleBinW.argtypes=[P,W.LPCWSTR,W.DWORD]; return hex(sh.SHEmptyRecycleBinW(None,d,7)&0xffffffff)
def windows_voit(): return sorted(x for x in ps1("[Console]::OutputEncoding=[Text.Encoding]::UTF8;$d=(New-Object -ComObject Shell.Application).NameSpace(10);$d.Items()|%{$d.GetDetailsOf($_,1)+'\\'+$_.Name}").splitlines() if x)
def windows_restaure(nom):
    """Le verbe « Restaurer » de Windows lui-même."""
    return ps1(f"$d=(New-Object -ComObject Shell.Application).NameSpace(10);$i=$d.Items()|?{{$_.Name -like '{nom}*'}}|select -First 1;$i.InvokeVerb('undelete');sleep 2;'demandé'")
ICONE='''import ctypes as C,ctypes.wintypes as W
s=C.WinDLL('shell32');C.WinDLL('ole32').CoInitializeEx(None,2);p=C.c_void_p();s.SHGetSpecialFolderLocation(None,10,C.byref(p))
class F(C.Structure):_fields_=[('h',C.c_void_p),('i',C.c_int),('a',W.DWORD),('n',C.c_wchar*260),('t',C.c_wchar*80)]
class K(C.Structure):_fields_=[('cb',W.DWORD),('h',C.c_void_p),('i',C.c_int),('j',C.c_int),('n',C.c_wchar*260)]
f=F();s.SHGetFileInfoW.argtypes=[C.c_void_p,W.DWORD,C.c_void_p,W.UINT,W.UINT];s.SHGetFileInfoW(p,0,C.byref(f),C.sizeof(f),0x4008)
v=[]
for x in(31,32):k=K();k.cb=C.sizeof(K);s.SHGetStockIconInfo(x,0x4000,C.byref(k));v.append(k.i)
print('vide' if f.i==v[0] else 'pleine' if f.i==v[1] else f'autre {f.i} {v}')'''
def icone(): return S.run([sys.executable,'-c',ICONE],capture_output=True,text=True).stdout.strip()
# ------------------------------------------------------------------ Un lecteur de la Corbeille à part : pas celui de Dossiers
def racines(): m=k.GetLogicalDrives(); return [chr(65+i)+':\\' for i in range(26) if m>>i&1 and k.GetDriveTypeW(chr(65+i)+':\\') in(2,3)]
TENUES=[0]
def fiche_brute(p):
    """Toute neuve, elle est parfois tenue un instant par un autre programme de Windows."""
    for i in range(100):
        try: return open(p,'rb').read()
        except PermissionError: TENUES[0]+=1; time.sleep(.03)
    return open(p,'rb').read()
def dedans(seulement=None):
    """[(fichier $R, son origine ou None, taille, date)]"""
    v=[]
    for r in ([seulement] if seulement else racines()):
        for d in (r+'$Recycle.Bin\\'+SID,r+'$Recycle.Bin'):
            try: n=os.listdir(d)
            except OSError: continue
            for x in n:
                if x[:2].upper()!='$R' or x.upper()=='$RECYCLE.BIN': continue
                p=d+'\\'+x
                try:
                    b=fiche_brute(d+'\\$I'+x[2:]); q=struct.unpack_from('<qqq',b); o=(b[28:28+2*struct.unpack_from('<I',b,24)[0]] if q[0]==2 else b[24:]).decode('utf-16-le','surrogatepass').split('\0')[0]
                    v.append((p,o,q[1],q[2]))
                except (OSError,struct.error) as e: v.append((p,None,0,0)); dire('    fiche illisible :',x,repr(e)[:200],'winerror',getattr(e,'winerror',None),'là :',os.path.exists(d+'\\$I'+x[2:]))
    return v
def orphelines(r='C:\\'):
    d=r+'$Recycle.Bin\\'+SID; n=os.listdir(d) if os.path.isdir(d) else []; return [x for x in n if x[:2]=='$I' and '$R'+x[2:] not in n]
def ou(origines):
    """Où est chacun dans la Corbeille, dans l'ordre demandé."""
    m={}
    for p,o,_,q in sorted(dedans(),key=lambda x:x[3]): m[(o or '').lower()]=p
    return [m[x.lower()] for x in origines if x.lower() in m]
# ------------------------------------------------------------------ Contenu et dates
def un(p):
    s=os.stat(L(p),follow_symlinks=False); a=s.st_file_attributes&~0x20
    if stat.S_ISDIR(s.st_mode): return ('dossier',s.st_mtime_ns,s.st_birthtime_ns if hasattr(s,'st_birthtime_ns') else s.st_ctime_ns,a)
    h=hashlib.sha256(open(L(p),'rb').read()).hexdigest()
    try: f=open(L(p)+':flux','rb').read()
    except OSError: f=None
    return (h,s.st_size,s.st_mtime_ns,s.st_birthtime_ns if hasattr(s,'st_birthtime_ns') else s.st_ctime_ns,a,f)
def empreinte(p):
    r={'':un(p)}
    if os.path.isdir(L(p)):
        for d,s,f in os.walk(L(p)):
            for x in s+f: q=os.path.join(d,x); r[q[len(L(p)):]]=un(q)
    return r
H=random.Random(7)
def fichier(p,o=None,quand=None,flux=False):
    os.makedirs(L(os.path.dirname(p)),exist_ok=True); open(L(p),'wb').write(H.randbytes(H.randrange(1,9000)) if o is None else o)
    if flux: open(L(p)+':flux','wb').write(b'a cote')
    t=quand or H.randrange(10**9,17*10**8); os.utime(L(p),(t,t+.1234567)); return p
def arbre(p,n=60):
    for i in range(n): fichier(p+f'\\niveau {i%4}\\sous {i%7}\\fichier {i}.bin',flux=i%9==0)
    os.makedirs(p+'\\vide\\vide aussi'); os.chmod(fichier(p+'\\lecture seule.txt'),stat.S_IREAD); fichier(p+'\\rien.txt',b''); return p
def nettoyer(d=None):
    d=d or R
    if os.path.exists(L(d)): S.run(['cmd','/c','rd','/s','/q',L(d)],capture_output=True)
    os.makedirs(d,exist_ok=True)
def au_depart():
    S.run(['taskkill','/f','/im','Dossiers.exe'],capture_output=True); windows_vide(); nettoyer()
    for x in orphelines(): os.remove('C:\\$Recycle.Bin\\'+SID+'\\'+x) # celles que Windows laisse lui-même
def droits(p): return [x.strip() for x in S.run(['icacls',p],capture_output=True).stdout.decode('mbcs','replace').replace(p,'').splitlines() if ':(' in x]
SANS=[False]
def pas_revenu(t):
    if SANS[0]: v=des('explorer.exe'); ok(f'{t} : aucun explorer.exe relancé',not v,len(v)); [S.run(['taskkill','/f','/im','explorer.exe'],capture_output=True)] if v else None
def boites():
    """Ferme les questions de Windows, et les dit."""
    v=[]
    for f in fenetres():
        if classe(f) in('#32770','OperationStatusWindow'): v.append((classe(f),texte(f),textes(f))); u.PostMessageW(f,0x10,0,0)
    return v
class Guetteur:
    def __enter__(s):
        s.v=[]; s.fin=False
        def g():
            while not s.fin: s.v+=boites(); time.sleep(.4)
        s.t=threading.Thread(target=g,daemon=True); s.t.start(); return s
    def __exit__(s,*a): s.fin=True; s.t.join()
