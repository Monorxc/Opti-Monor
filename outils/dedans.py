"""Lancé DANS la session d'essai : dedans.py <dossier de sortie> <fichier de réponse> <ordre> [valeurs…]. Machines de GitHub seulement."""
from commun import *
import json,traceback
R=sys.argv[2]; O=sys.argv[3]; A=sys.argv[4:]; WL=r'Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
def photo_(n):
    import struct,zlib
    g=C.WinDLL('gdi32'); V=C.c_void_p
    for x in 'CreateCompatibleDC CreateCompatibleBitmap SelectObject'.split(): getattr(g,x).restype=V
    u.GetDC.restype=V; l,h=u.GetSystemMetrics(0),u.GetSystemMetrics(1); d=V(u.GetDC(None)); m=V(g.CreateCompatibleDC(d)); b=V(g.CreateCompatibleBitmap(d,l,h)); g.SelectObject(m,b); ok=g.BitBlt(m,0,0,l,h,d,0,0,0x40CC0020)
    i=struct.pack('<IiiHHIIiiII',40,l,-h,1,32,0,0,0,0,0,0); o_=C.create_string_buffer(l*h*4); g.GetDIBits(m,b,0,h,o_,i,0); a=bytearray(o_.raw); r=bytearray(l*h*3); r[0::3]=a[2::4]; r[1::3]=a[1::4]; r[2::3]=a[0::4]
    q=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
    open(os.path.join(SORTIE,n+'.png'),'wb').write(b'\x89PNG\r\n\x1a\n'+q(b'IHDR',struct.pack('>IIBBBBB',l,h,8,2,0,0,0))+q(b'IDAT',zlib.compress(b''.join(b'\0'+bytes(r[y*l*3:(y+1)*l*3]) for y in range(h)),6))+q(b'IEND',b''))
    return [bool(ok),l,h,len(set(bytes(r[::997])))]
def etat():
    P=processus(); s=W.DWORD(); k.ProcessIdToSessionId(k.GetCurrentProcessId(),C.byref(s)); N={x['pid']:x['nom'] for x in P}; f=u.GetShellWindow()
    return dict(session=s.value,interface=[classe(f),nom_de(pid_de(f))] if f else None,barre=bool(trouver('Shell_TrayWnd')),programmes=[(x['nom'],N.get(x['pere'],'parti'),x['privee']//1024) for x in P if x['ses']==s.value and x['nom']!='python.exe'],fenetres=[(classe(f),texte(f)[:60],rect(f),N.get(pid_de(f))) for f in fenetres() if rect(f)[2]>rect(f)[0]],devant=texte(u.GetForegroundWindow()) if u.GetForegroundWindow() else None)
def touches(*v):
    for x in v: u.keybd_event(x,0,0,0); time.sleep(.04)
    for x in reversed(v): u.keybd_event(x,0,2,0); time.sleep(.04)
def ecrire(cle,nom,val):
    try:
        with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER,cle,0,winreg.KEY_SET_VALUE|winreg.KEY_WOW64_64KEY) as c:
            if val=='-':
                try: winreg.DeleteValue(c,nom)
                except FileNotFoundError: return 'absente'
            else: winreg.SetValueEx(c,nom,0,winreg.REG_SZ,val)
        return 'écrit'
    except OSError as x: return repr(x)
def faire():
    if O=='etat': return etat()
    if O=='photo': return photo_(A[0])
    if O=='shell': return ecrire(WL,'Shell',A[0])
    if O=='ecrire': return ecrire(*A)
    if O=='touches': touches(*[int(x,16) for x in A]); return True
    if O=='lancer': p=S.Popen(A,stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL,creationflags=8); return p.pid
    if O=='tuer': return [k.TerminateProcess(k.OpenProcess(1,False,x['pid']),int(A[1]) if len(A)>1 else 1) for x in des(A[0]) if x['ses']==etat()['session']]
    if O=='quitter': return quitter_explorateur()
    if O=='python': g={**globals()}; exec(open(A[0],encoding='utf-8').read(),g); return g.get('r')
try: r=faire()
except Exception: r=dict(erreur=traceback.format_exc())
json.dump(r,open(R+'.tmp','w',encoding='utf-8'),ensure_ascii=False,default=str); os.replace(R+'.tmp',R)
