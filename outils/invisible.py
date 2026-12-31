"""La version d'essai sur un bureau invisible : invisible.py <Barre.exe> <option> <secondes> <dossier>"""
import ctypes as C, ctypes.wintypes as W, os, shutil, sys
k,u=C.WinDLL('kernel32',use_last_error=True),C.WinDLL('user32',use_last_error=True); P=C.c_void_p
u.CreateDesktopW.restype=P; u.CreateDesktopW.argtypes=[W.LPCWSTR,P,P,W.DWORD,W.DWORD,P]
class Demarrage(C.Structure): _fields_=[('cb',W.DWORD),('r',W.LPWSTR),('bureau',W.LPWSTR),('titre',W.LPWSTR)]+[(n,W.DWORD) for n in ('x','y','l','h','cx','cy','f','d')]+[('m',W.WORD),('n',W.WORD)]+[(n,P) for n in 'abcd']
class Processus(C.Structure): _fields_=[('p',W.HANDLE),('f',W.HANDLE),('pid',W.DWORD),('tid',W.DWORD)]
exe,quoi,s,d=os.path.abspath(sys.argv[1]),sys.argv[2],int(sys.argv[3]),os.path.abspath(sys.argv[4])
shutil.rmtree(d,ignore_errors=True); os.makedirs(d); e=os.path.join(d,'Barre.exe'); shutil.copy(exe,e)
nom=f'essai-{os.getpid()}'; h=u.CreateDesktopW(nom,None,None,0,0x10000000,None)
if not h: sys.exit('bureau invisible refusé')
a,p=Demarrage(cb=C.sizeof(Demarrage),bureau=nom),Processus()
if not k.CreateProcessW(None,C.create_unicode_buffer(f'"{e}" {quoi}'),None,None,False,0,None,d,C.byref(a),C.byref(p)): sys.exit(f'lancement refusé {C.get_last_error()}')
r=k.WaitForSingleObject(p.p,s*1000); c=W.DWORD(); k.GetExitCodeProcess(p.p,C.byref(c)); print('fini' if r==0 else 'PAS FINI',hex(c.value))
if r: k.TerminateProcess(p.p,1)
for x,_,fs in os.walk(d):
    for f in fs:
        if f in('scenario.txt','barre.log'): print(open(os.path.join(x,f),encoding='utf-8').read())
