"""Tourne en SYSTEM sur une machine de GitHub : ouvre un programme dans la session d'un autre compte, sur son bureau ou sur celui de l'ouverture de session.
Une demande = un fichier .json dans le dossier ; la réponse est à côté."""
import ctypes as C,ctypes.wintypes as W,json,os,sys,time
if not os.path.isdir('C:\\hostedtoolcache') and os.environ.get('GITHUB_ACTIONS')!='true': raise SystemExit('seulement sur une machine de GitHub')
D=sys.argv[1]; k=C.WinDLL('kernel32',use_last_error=True); a=C.WinDLL('advapi32',use_last_error=True); t=C.WinDLL('wtsapi32',use_last_error=True); e=C.WinDLL('userenv',use_last_error=True); P=C.c_void_p
class SI(C.Structure): _fields_=[('cb',W.DWORD),('r',W.LPWSTR),('d',W.LPWSTR),('t',W.LPWSTR)]+[(n,W.DWORD) for n in 'x y xs ys xc yc fa fl'.split()]+[('sw',W.WORD),('c2',W.WORD),('r2',P),('i',P),('o',P),('e',P)]
class PR(C.Structure): _fields_=[('p',P),('t',P),('pid',W.DWORD),('tid',W.DWORD)]
k.GetCurrentProcess.restype=P; a.OpenProcessToken.argtypes=[P,W.DWORD,C.POINTER(P)]; a.DuplicateTokenEx.argtypes=[P,W.DWORD,P,C.c_int,C.c_int,C.POINTER(P)]; a.SetTokenInformation.argtypes=[P,C.c_int,P,W.DWORD]; k.CloseHandle.argtypes=[P]
a.CreateProcessAsUserW.argtypes=[P,W.LPCWSTR,W.LPWSTR,P,P,W.BOOL,W.DWORD,P,W.LPCWSTR,C.POINTER(SI),C.POINTER(PR)]; e.CreateEnvironmentBlock.argtypes=[C.POINTER(P),P,W.BOOL]; t.WTSQueryUserToken.argtypes=[W.ULONG,C.POINTER(P)]
def lancer(q):
    j=P(); s=q['session']
    if q.get('systeme'):
        m=P(); a.OpenProcessToken(k.GetCurrentProcess(),0xF01FF,C.byref(m)); a.DuplicateTokenEx(m,0xF01FF,None,2,1,C.byref(j)); n=W.DWORD(s)
        if not a.SetTokenInformation(j,12,C.byref(n),4): return dict(erreur='session',code=C.get_last_error())
    elif not t.WTSQueryUserToken(s,C.byref(j)): return dict(erreur='jeton',code=C.get_last_error())
    v=P(); e.CreateEnvironmentBlock(C.byref(v),j,False); i=SI(); i.cb=C.sizeof(SI); i.d=q.get('bureau','winsta0\\default'); r=PR(); c=C.create_unicode_buffer(q['commande'])
    if not a.CreateProcessAsUserW(j,None,c,None,None,False,0x400|0x8000000,v,q.get('dossier'),C.byref(i),C.byref(r)): return dict(erreur='lancement',code=C.get_last_error())
    k.CloseHandle(r.p); k.CloseHandle(r.t); return dict(pid=r.pid)
d=time.time()
while time.time()-d<2400:
    for f in os.listdir(D):
        if f.endswith('.json'):
            f=os.path.join(D,f)
            try: q=json.load(open(f,encoding='utf-8')); r=lancer(q)
            except Exception as x: r=dict(erreur=repr(x))
            json.dump(r,open(f[:-5]+'.tmp','w')); os.remove(f); os.replace(f[:-5]+'.tmp',f[:-5]+'.reponse')
    if os.path.exists(os.path.join(D,'fin')): break
    time.sleep(.1)
