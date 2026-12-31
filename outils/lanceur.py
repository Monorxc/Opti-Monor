"""lanceur.py <voie> <quoi> <réponse> : une seule ouverture, dans un programme à part."""
import ctypes as C,sys,subprocess as S
v,q,r=sys.argv[1:]; o=C.windll.ole32; o.CoInitializeEx(None,2); C.windll.user32.AllowSetForegroundWindow(-1)
def dire(x): open(r,'w').write(str(x))
class G(C.Structure): _fields_=[('a',C.c_uint32),('b',C.c_uint16),('c',C.c_uint16),('d',C.c_ubyte*8)]
def g(s): x=G(); o.CLSIDFromString(C.c_wchar_p(s),C.byref(x)); return x
if v=='execute':
    f=C.windll.shell32.ShellExecuteW; f.restype=C.c_void_p; f.argtypes=[C.c_void_p]+[C.c_wchar_p]*4+[C.c_int]; dire('rend %s'%f(None,None,q,None,None,1))
elif v=='active':
    p=C.c_void_p(); h=o.CoCreateInstance(C.byref(g('{45BA127D-10A8-46EA-8AB7-56EA9078943C}')),None,4,C.byref(g('{2E941141-7F97-4756-BA1D-9DECDE894A3D}')),C.byref(p)); m='créer %#x'%(h&0xffffffff)
    if p.value:
        o.CoAllowSetForegroundWindow(p,None); vt=C.cast(C.cast(p,C.POINTER(C.c_void_p))[0],C.POINTER(C.c_void_p)); n=C.c_uint32(); h=C.WINFUNCTYPE(C.c_long,C.c_void_p,C.c_wchar_p,C.c_wchar_p,C.c_int,C.POINTER(C.c_uint32))(vt[3])(p,q,None,0,C.byref(n)); m+=' activer %#x'%(h&0xffffffff)
    dire(m)
elif v=='alias': dire('code %s'%S.run(['cmd','/c','start','',*q.split()]).returncode)
