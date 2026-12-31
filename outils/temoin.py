"""Une fenêtre témoin : temoin.py <nom> <sorte>. Obéit à des messages. Machines de GitHub seulement."""
import ctypes as C, ctypes.wintypes as W, os, sys, time
if os.environ.get('GITHUB_ACTIONS')!='true': raise SystemExit('seulement sur une machine de GitHub')
u=C.WinDLL('user32'); k=C.WinDLL('kernel32'); H=W.HWND; L=C.c_ssize_t
PROC=C.WINFUNCTYPE(L,H,W.UINT,W.WPARAM,W.LPARAM)
class CL(C.Structure): _fields_=[('style',W.UINT),('proc',PROC),('a',C.c_int),('b',C.c_int),('i',C.c_void_p),('icone',C.c_void_p),('curseur',C.c_void_p),('fond',C.c_void_p),('menu',W.LPCWSTR),('nom',W.LPCWSTR)]
u.DefWindowProcW.restype=L; u.DefWindowProcW.argtypes=[H,W.UINT,W.WPARAM,W.LPARAM]
u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,C.c_void_p,C.c_void_p,C.c_void_p]
for n in ('ShowWindow','SetForegroundWindow','DestroyWindow','FlashWindow'): getattr(u,n).argtypes=[H]+([C.c_int] if n in('ShowWindow','FlashWindow') else [])
u.GetMessageW.argtypes=[C.POINTER(W.MSG),H,W.UINT,W.UINT]; u.DispatchMessageW.argtypes=[C.POINTER(W.MSG)]; u.SetPropW.argtypes=[H,W.LPCWSTR,C.c_void_p]
nom,sorte=sys.argv[1],sys.argv[2]; vues=[0]
def proc(f,m,w,l):
    a=m-0x8000
    if a==1: u.ShowWindow(f,5); u.SetForegroundWindow(f)
    elif a==2: u.SetForegroundWindow(f)
    elif a==3: u.ShowWindow(f,8)
    elif a==4: u.ShowWindow(f,0)
    elif a==5: time.sleep(w)
    elif a==6: d=dialogue(f); w and u.SetForegroundWindow(d)
    elif a==7: u.DestroyWindow(f)
    elif a==8: u.FlashWindow(f,1)
    elif a==9: u.ShowWindow(f,9); u.SetForegroundWindow(f)
    elif a==10: u.ShowWindow(f,4)
    elif m==0x18: vues[0]+=1; u.SetPropW(f,'Temoin.Vues',vues[0]) # WM_SHOWWINDOW
    elif m==0x47 and C.c_uint.from_address(l+32).value&0x40: vues[0]+=1; u.SetPropW(f,'Temoin.Vues',vues[0]); return u.DefWindowProcW(f,m,w,l) # montrée par SetWindowPos
    elif m==2 and f==principale[0]: u.PostQuitMessage(0)
    else: return u.DefWindowProcW(f,m,w,l)
    return 0
p=PROC(proc); c=CL(proc=p,nom='Temoin',fond=6); u.RegisterClassW(C.byref(c))
def dialogue(f): return u.CreateWindowExW(0,'Temoin','Dialogue '+nom,0x10C80000,300,300,260,140,f,None,None,None)
i=int(''.join(x for x in nom if x.isdigit()) or 0)
principale=[None]
ex={'dessus':8,'outil':0x80}.get(sorte,0)
if sorte=='plein': f=u.CreateWindowExW(0,'Temoin','Témoin '+nom,0x80000000,0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1),None,None,None,None)
else: f=u.CreateWindowExW(ex,'Temoin','Témoin '+nom,0x00CF0000,40+45*i,40+30*i,460,300,None,None,None,None)
principale[0]=f
if sorte!='cachee': u.ShowWindow(f,{'agrandie':3,'reduite':7}.get(sorte,1))
if sorte=='mere': dialogue(f)
m=W.MSG()
while u.GetMessageW(C.byref(m),None,0,0)>0: u.TranslateMessage(C.byref(m)); u.DispatchMessageW(C.byref(m))
