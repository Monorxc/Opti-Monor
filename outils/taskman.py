"""Prendre la fenêtre de la touche Windows à l'hôte, et lui faire suivre tout le reste. taskman.py <réponse>"""
import ctypes as C, ctypes.wintypes as W, sys, time
u=C.WinDLL('user32',use_last_error=True); H=W.HWND; P=C.WINFUNCTYPE(C.c_ssize_t,H,W.UINT,W.WPARAM,W.LPARAM)
u.GetTaskmanWindow.restype=H; u.SetTaskmanWindow.argtypes=[H]; u.DefWindowProcW.restype=C.c_ssize_t; u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]; u.PostMessageW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]
u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD]+[C.c_int]*4+[H,C.c_void_p,C.c_void_p,C.c_void_p]
class CL(C.Structure): _fields_=[('s',W.UINT),('p',P),('a',C.c_int),('b',C.c_int),('i',C.c_void_p),('c',C.c_void_p),('d',C.c_void_p),('f',C.c_void_p),('m',W.LPCWSTR),('n',W.LPCWSTR)]
v=open(sys.argv[1],'w',buffering=1); LUI=None; n=[0]; t0=time.time()
def proc(f,m,w,l):
    if LUI and m not in(1,2,0x24,0x81,0x83,0x82,0x46,0x47,0x18):
        n[0]+=1; tache=m==0x112 and (w&0xfff0)==0xf130
        if n[0]<80: v.write(f'{time.time()-t0:.2f} message {m:#x} {w:#x} {l:#x} {"POUR NOUS" if tache else "suivi"}\n')
        if tache: return 0
        u.PostMessageW(LUI,m,w,l)
    return u.DefWindowProcW(f,m,w,l)
q=P(proc); c=CL(p=q,n='EssaiTaskman'); u.RegisterClassW(C.byref(c)); f=u.CreateWindowExW(0,'EssaiTaskman','t',0,0,0,0,0,None,None,None,None)
a=u.GetTaskmanWindow(); b=C.create_unicode_buffer(99); a and u.GetClassNameW(H(a),b,99); r=u.SetTaskmanWindow(None); e=C.get_last_error(); r2=u.SetTaskmanWindow(f); e2=C.get_last_error(); LUI=a
v.write(f'avant {a} {b.value} vider {r} {e} prendre {r2} {e2} maintenant {u.GetTaskmanWindow()==f}\n')
m=W.MSG(); u.SetTimer(f,1,500,None)
while time.time()-t0<float(sys.argv[2]) and u.GetMessageW(C.byref(m),None,0,0)>0:
    if m.message==0x113: continue
    u.DispatchMessageW(C.byref(m))
u.SetTaskmanWindow(None); a and u.SetTaskmanWindow(H(a)); v.write(f'rendu {u.GetTaskmanWindow()==a}\n')
