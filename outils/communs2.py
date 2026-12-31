"""Ouvrir un dossier de toutes les façons, et dire qui l'a ouvert."""
from commun import *
import json, struct
ad=C.WinDLL('advapi32',use_last_error=True); P=C.c_void_p
D=r'C:\Essai Dossiers'; MARQUES=os.path.abspath('sortie/marques.txt'); PY=sys.executable; MARQUE=os.path.abspath('outils/marque.py')
B=r'Software\Classes'
class SEI(C.Structure): _fields_=[('cb',W.DWORD),('m',W.ULONG),('h',P),('verbe',W.LPCWSTR),('f',W.LPCWSTR),('p',W.LPCWSTR),('d',W.LPCWSTR),('n',C.c_int),('i',P),('id',P),('cl',W.LPCWSTR),('hk',P),('hot',W.DWORD),('ic',P),('pr',P)]
sh.ShellExecuteExW.argtypes=[P]; sh.ILCreateFromPathW.restype=P; sh.ILCreateFromPathW.argtypes=[W.LPCWSTR]; sh.SHOpenFolderAndSelectItems.argtypes=[P,C.c_uint,P,W.DWORD]; sh.SHChangeNotify.argtypes=[C.c_long,C.c_uint,P,P]
o.CoInitializeEx(None,2)
def ouvre(f,verbe=None,classe=None,masque=0x400):
    e=SEI(); e.cb=C.sizeof(SEI); e.m=masque|(1 if classe else 0); e.verbe=verbe; e.f=f; e.n=1; e.cl=classe; t=time.time(); r=sh.ShellExecuteExW(C.byref(e)); return f"{'oui' if r else 'non, erreur '+str(C.get_last_error())} {(time.time()-t)*1000:.0f} ms"
def choisir(f):
    p=sh.ILCreateFromPathW(f); t=time.time(); r=sh.SHOpenFolderAndSelectItems(p,0,None,0); return f"{r:#x} {(time.time()-t)*1000:.0f} ms"
def touches(*v):
    for x in v: u.keybd_event(x,0,0,0); time.sleep(.05)
    for x in reversed(v): u.keybd_event(x,0,2,0); time.sleep(.05)
def lance(*a): S.Popen(list(a) if len(a)>1 else a[0],stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL); return 'lancé'
def explorateurs():
    r=ps1("[Console]::OutputEncoding=[Text.Encoding]::UTF8;(New-Object -ComObject Shell.Application).Windows() | % { \"$($_.HWND)|$($_.LocationURL)|$($_.LocationName)|$(try{($_.Document.SelectedItems() | select -First 1).Name}catch{})\" }"); return [l for l in r.splitlines() if '|' in l]
def fermer_explorateurs():
    for f in fenetres():
        if classe(f)=='CabinetWClass': u.PostMessageW(f,0x10,0,0)
    attendre(lambda: not any(classe(f)=='CabinetWClass' for f in fenetres()),5)
def lu(): 
    try: return open(MARQUES,encoding='utf-8').read().splitlines()
    except OSError: return []
def nettoie():
    fermer_explorateurs()
    for x in des('Dossiers.exe'): S.run(['taskkill','/f','/pid',str(x['pid'])],capture_output=True)
    for f in fenetres():
        if classe(f)=='#32770': dire('   boîte fermée :',texte(f),'|',textes(f)); u.PostMessageW(f,0x10,0,0)
def textes(f):
    v=[]; e=None
    while True:
        e=u.FindWindowExW(f,e,None,None)
        if not e: return ' / '.join(v)[:300]
        if texte(e): v.append(texte(e))
def cree(cle,valeurs):
    with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER,B+'\\'+cle,0,winreg.KEY_WRITE) as h:
        for n,v in valeurs.items(): winreg.SetValueEx(h,n,0,winreg.REG_EXPAND_SZ if isinstance(v,tuple) else winreg.REG_SZ,v[0] if isinstance(v,tuple) else v)
def efface(cle):
    S.run(['reg','delete','HKCU\\'+B+'\\'+cle,'/f'],capture_output=True)
def prevenir(): sh.SHChangeNotify(0x08000000,0,None,None); time.sleep(.7)
def cas(nom,f,s=6):
    """Fait l'action, puis dit ce qui est apparu."""
    n=len(lu()); av=set(fenetres()); t=time.time(); r=f(); quand=None
    while time.time()-t<s:
        neuves=[x for x in fenetres() if x not in av and classe(x) in('CabinetWClass','#32770','OptiMonorDossiers','NativeHWNDHost')]
        if len(lu())>n or neuves: quand=time.time()-t; break
        time.sleep(.02)
    time.sleep(1.2); neuves=[f"{classe(x)}«{texte(x)}»{' ['+textes(x)+']' if classe(x)=='#32770' else ''}" for x in fenetres() if x not in av and classe(x) in('CabinetWClass','#32770','OptiMonorDossiers','NativeHWNDHost')]
    dire(f"{nom:34} -> {r} | {'rien' if quand is None else f'{quand*1000:.0f} ms'} | marque {[l.split(chr(9),1)[1] for l in lu()[n:]]} | fenêtres {neuves} | explorer {len(des('explorer.exe'))}"); nettoie(); return quand,neuves,lu()[n:]
def moyen(ligne,attendre=60000):
    """Lance avec les droits ordinaires (niveau moyen)."""
    class SI(C.Structure): _fields_=[('cb',W.DWORD)]+[(f'a{i}',P) for i in range(3)]+[(f'b{i}',W.DWORD) for i in range(8)]+[('c',W.WORD),('d',W.WORD)]+[(f'e{i}',P) for i in range(4)]
    class PR(C.Structure): _fields_=[('p',P),('t',P),('i',W.DWORD),('j',W.DWORD)]
    class SA(C.Structure): _fields_=[('sid',P),('at',W.DWORD)]
    j=P(); n=P(); k.GetCurrentProcess.restype=P; ad.OpenProcessToken.argtypes=[P,W.DWORD,P]; ad.OpenProcessToken(k.GetCurrentProcess(),0xF01FF,C.byref(j))
    ad.CreateRestrictedToken.argtypes=[P]+[W.DWORD]*2+[P]+[W.DWORD]+[P]+[W.DWORD]+[P]*2; ad.CreateRestrictedToken(j,4,0,None,0,None,0,None,C.byref(n)) # LUA_TOKEN
    sid=P(); ad.ConvertStringSidToSidW.argtypes=[W.LPCWSTR,P]; ad.ConvertStringSidToSidW('S-1-16-8192',C.byref(sid)); a=SA(sid,0x20); ad.SetTokenInformation.argtypes=[P,C.c_int,P,W.DWORD]; r1=ad.SetTokenInformation(n,25,C.byref(a),C.sizeof(a)+12)
    s=SI(); s.cb=C.sizeof(s); p=PR(); ad.CreateProcessWithTokenW.argtypes=[P,W.DWORD,W.LPCWSTR,W.LPWSTR,W.DWORD,P,W.LPCWSTR,P,P]; b=C.create_unicode_buffer(ligne)
    r=ad.CreateProcessWithTokenW(n,0,None,b,0,None,os.getcwd(),C.byref(s),C.byref(p)); e=C.get_last_error()
    if r and attendre: k.WaitForSingleObject(p.p,attendre)
    return f"niveau {r1}, lancé {r}, erreur {e if not r else 0}"
