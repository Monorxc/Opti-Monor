"""Lancé DANS la session d'essai : dedans.py <dossier de sortie> <fichier de réponse> <ordre> [valeurs…]. Machines de GitHub seulement."""
from commun import *
import json,traceback,struct,zlib
R=sys.argv[2]; O=sys.argv[3]; A=sys.argv[4:]; WL=r'Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
g=C.WinDLL('gdi32'); V=C.c_void_p
for x in 'CreateCompatibleDC CreateCompatibleBitmap SelectObject'.split(): getattr(g,x).restype=V
g.GetPixel.argtypes=[V,C.c_int,C.c_int]; g.GetPixel.restype=W.DWORD
u.GetDC.restype=V; u.GetDC.argtypes=[H]; u.ReleaseDC.argtypes=[H,V]; u.FindWindowW.restype=H; u.GetPropW.restype=V; u.GetPropW.argtypes=[H,W.LPCWSTR]
u.SendMessageTimeoutW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM,W.UINT,W.UINT,C.c_void_p]; u.SendMessageTimeoutW.restype=C.c_ssize_t
def photo_(n):
    l,h=u.GetSystemMetrics(0),u.GetSystemMetrics(1); d=V(u.GetDC(None)); m=V(g.CreateCompatibleDC(d)); b=V(g.CreateCompatibleBitmap(d,l,h)); g.SelectObject(m,b); ok=g.BitBlt(m,0,0,l,h,d,0,0,0x40CC0020)
    i=struct.pack('<IiiHHIIiiII',40,l,-h,1,32,0,0,0,0,0,0); o_=C.create_string_buffer(l*h*4); g.GetDIBits(m,b,0,h,o_,i,0); a=bytearray(o_.raw); r=bytearray(l*h*3); r[0::3]=a[2::4]; r[1::3]=a[1::4]; r[2::3]=a[0::4]
    q=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    open(os.path.join(SORTIE,n+'.png'),'wb').write(b'\x89PNG\r\n\x1a\n'+q(b'IHDR',struct.pack('>IIBBBBB',l,h,8,2,0,0,0))+q(b'IDAT',zlib.compress(b''.join(b'\0'+bytes(r[y*l*3:(y+1)*l*3]) for y in range(h)),6))+q(b'IEND',b''))
    p=bytes(r); c=[p[x:x+3] for x in range(0,len(p),2997)]; return [bool(ok),l,h,'couleurs',len(set(c)),'noir',round(sum(x==b'\0\0\0' for x in c)/len(c),2)]
def ma_session(): s=W.DWORD(); k.ProcessIdToSessionId(k.GetCurrentProcessId(),C.byref(s)); return s.value
def repond(f): return bool(f) and u.SendMessageTimeoutW(f,0,0,0,2,500,None)!=0
def etat():
    P=processus(); s=ma_session(); N={x['pid']:x['nom'] for x in P}; f=u.GetShellWindow(); b=trouver('Shell_TrayWnd'); n=u.FindWindowW(None,'Barre Opti Monor')
    vus=[(classe(x),texte(x)[:60],rect(x),N.get(pid_de(x))) for x in fenetres() if rect(x)[2]>rect(x)[0]]
    return dict(session=s,interface=[classe(f),nom_de(pid_de(f)),'le nôtre' if u.GetPropW(f,'OptiMonor.Bureau') else ''] if f else None,barre=[nom_de(pid_de(b)),bool(u.IsWindowVisible(b)),repond(b)] if b else None,notre=[bool(u.IsWindowVisible(n)),repond(n)] if n else None,
        programmes=[(x['nom'],N.get(x['pere'],'parti'),x['privee']//1024) for x in P if x['ses']==s and x['nom'].lower() not in('python.exe',)],fenetres=vus,devant=texte(u.GetForegroundWindow()) if u.GetForegroundWindow() else None)
def touches(*v):
    e=lambda x: 1 if x in(0x5b,0x25,0x26,0x27,0x28) else 0
    for x in v: u.keybd_event(x,0,e(x),0); time.sleep(.04)
    for x in reversed(v): u.keybd_event(x,0,2|e(x),0); time.sleep(.04)
def ecrire(cle,nom,val,genre='1'):
    try:
        with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER,cle,0,winreg.KEY_SET_VALUE|winreg.KEY_WOW64_64KEY) as c:
            if val=='-':
                try: winreg.DeleteValue(c,nom)
                except FileNotFoundError: return 'absente'
            else: winreg.SetValueEx(c,nom,0,int(genre),val if genre in'12' else bytes.fromhex(val) if genre=='3' else int(val))
        return 'écrit'
    except OSError as x: return repr(x)
def lire(cle,nom):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,cle,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY) as c: return repr(winreg.QueryValueEx(c,nom)[0])
    except OSError: return None
def sous_cles(cle):
    r=[]
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,cle,0,winreg.KEY_READ|winreg.KEY_WOW64_64KEY) as c:
            while True: r.append(winreg.EnumKey(c,len(r)))
    except OSError: pass
    return r
def guetter(s):
    """Du plus tôt possible : quand le bureau et une barre sont là, visibles, et répondent. Heures absolues."""
    r={}; fin=time.time()+float(s); note=lambda n: r.setdefault(n,time.time())
    note('guet')
    while time.time()<fin:
        f=u.GetShellWindow(); b=trouver('Shell_TrayWnd'); n=u.FindWindowW(None,'Barre Opti Monor')
        if f:
            note('interface')
            if u.FindWindowExW(f,None,'SHELLDLL_DefView',None): note('icones')
        if b and u.IsWindowVisible(b) and nom_de(pid_de(b)).lower()=='explorer.exe': note('barre de Windows'); 'barre de Windows répond' in r or repond(b) and note('barre de Windows répond')
        if n and u.IsWindowVisible(n): note('notre barre'); 'notre barre répond' in r or repond(n) and note('notre barre répond')
        d=u.GetDC(None); p={g.GetPixel(d,x,y) for x in range(20,1000,163) for y in range(20,640,103)}; u.ReleaseDC(None,d)
        if len(p-{0,0xFFFFFFFF})>0: note('pixels')
        if ('barre de Windows répond' in r or 'notre barre répond' in r) and 'interface' in r and time.time()-max(r.values())>3: break
        time.sleep(.03)
    return r
def faire():
    if O=='etat': return etat()
    if O=='photo': return photo_(A[0])
    if O=='guetter': return guetter(A[0])
    if O=='shell': return ecrire(WL,'Shell',A[0],*(A[1:2] or ['1']))
    if O=='ecrire': return ecrire(*A)
    if O=='lire': return lire(*A)
    if O=='sous': return sous_cles(A[0])
    if O=='touches': touches(*[int(x,16) for x in A]); return True
    if O=='lancer': p=S.Popen(A,stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL,creationflags=8); return p.pid
    if O=='commande': p=S.run(A,stdin=S.DEVNULL,stdout=S.PIPE,stderr=S.STDOUT,timeout=60); return [p.returncode,p.stdout.decode('utf-8','replace')[:3000]]
    if O=='tuer': return [k.TerminateProcess(k.OpenProcess(1,False,x['pid']),int(A[1]) if len(A)>1 else 1) for x in des(A[0]) if x['ses']==ma_session()]
    if O=='tuer_barre': p=pid_de(u.FindWindowW(None,'Barre Opti Monor')); return [p,nom_de(p),k.TerminateProcess(k.OpenProcess(1,False,p),1)]
    if O=='maj':
        f=time.time()+float(A[0])
        while time.time()<f: u.keybd_event(0x10,0,0,0); time.sleep(.05)
        u.keybd_event(0x10,0,2,0); return True
    if O=='tuer_bureau': f=u.GetShellWindow(); p=pid_de(f); return [p,nom_de(p),k.TerminateProcess(k.OpenProcess(1,False,p),5)]
    if O=='quitter': return quitter_explorateur()
    if O=='python': v={**globals()}; exec(open(A[0],encoding='utf-8').read(),v); return v.get('r')
try: r=faire()
except Exception: r=dict(erreur=traceback.format_exc())
json.dump(r,open(R+'.tmp','w',encoding='utf-8'),ensure_ascii=False,default=str); os.replace(R+'.tmp',R)
