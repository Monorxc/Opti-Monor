"""Charge un des services cachés de l'Explorateur dans un programme à part, comme lui. service.py <sortie> <clsid> <secondes>"""
from commun import *
import threading
o.CoInitializeEx(None,2)
class GUID(C.Structure): _fields_=[('a',C.c_uint32),('b',C.c_uint16),('c',C.c_uint16),('d',C.c_ubyte*8)]
def gu(s): x=GUID(); o.CLSIDFromString(C.c_wchar_p(s),C.byref(x)); return x
def appel(p,n,*a,types=None):
    vt=C.cast(C.cast(p,C.POINTER(C.c_void_p))[0],C.POINTER(C.c_void_p)); return C.WINFUNCTYPE(C.c_long,C.c_void_p,*(types or [C.c_void_p]*len(a)))(vt[n])(p,*a)&0xffffffff
p=C.c_void_p(); r=o.CoCreateInstance(C.byref(gu(sys.argv[2])),None,1,C.byref(gu('{B722BCCB-4E68-101B-A2BC-00AA00404770}')),C.byref(p))&0xffffffff; print('creer',hex(r),flush=True)
V=C.c_void_p; T=[V,W.DWORD,W.DWORD,V,V]; g=gu('{000214D2-0000-0000-C000-000000000046}')
if p.value: print('ouvrir',hex(appel(p,4,C.addressof(g),2,0,None,None,types=T)),flush=True)
m=W.MSG(); u.PeekMessageW.argtypes=[C.c_void_p,H,W.UINT,W.UINT,W.UINT]; d=time.time()
while time.time()-d<float(sys.argv[3]):
    while u.PeekMessageW(C.byref(m),None,0,0,1): u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
    time.sleep(.02)
if p.value: print('fermer',hex(appel(p,4,C.addressof(g),3,0,None,None,types=T)),flush=True)
os._exit(0)
