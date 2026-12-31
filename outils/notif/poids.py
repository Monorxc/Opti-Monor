"""Ce que coûtent les notifications : la barre d'avant et celle d'après, à tour de rôle, au repos puis après des notifications."""
from notif import *
import base, statistics
reg(r'SOFTWARE\Policies\Microsoft\Windows\OOBE','DisablePrivacyExperience',1,racine=winreg.HKEY_LOCAL_MACHINE); silence('taskkill /im WWAHost.exe /f'); remise(); fond(); time.sleep(2); dire('WINDOWS',version_windows()); inscrire(); Calme().mettre('Unrestricted')
k.QueryProcessCycleTime.argtypes=[C.c_void_p,C.c_void_p]
with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,r'HARDWARE\DESCRIPTION\System\CentralProcessor\0') as c: MHZ=winreg.QueryValueEx(c,'~MHz')[0]
def cycles(pid):
    h=k.OpenProcess(0x1000,False,pid); q=C.c_uint64(); k.QueryProcessCycleTime(h,C.byref(q)); k.CloseHandle(h); return q.value
def poids(pid): x=next(p for p in processus() if p['pid']==pid); return x['privee']/1024,x['presente']/1024,x['fils']
def repos(pid,s): a=cycles(pid); t=time.time(); time.sleep(s); return (cycles(pid)-a)/(MHZ*1000)/(time.time()-t)
R={}
def noter(q,v,*w): R.setdefault(q,{}).setdefault(v,[]).append(w)
for tour in range(3):
    for v,exe in ('avant','prog/avant.exe'),('après','prog/Barre.exe'):
        base.BARRE=os.path.abspath(exe); base.ecrire_ini(Remplacer=1); base.lancer(); attendre(bureau_a_nous,40); time.sleep(30); f=u.FindWindowExW(None,None,'OptiMonor.Barre','Barre Opti Monor'); pid=pid_de(f)
        noter('au repos',v,*poids(pid),repos(pid,40))
        for i in range(6): toast(xml(f'N{i}','Un texte'),tag=f'{tour}{v}{i}')
        a=cycles(pid); time.sleep(4); noter('six cartes à l\'écran',v,*poids(pid),(cycles(pid)-a)/(MHZ*1000)/4)
        time.sleep(25); noter('une demi-minute après',v,*poids(pid),repos(pid,20))
        base.commande('--quitter'); attendre(explorateur_la,20); time.sleep(8)
for q,d in R.items():
    print('\n'+q)
    for v,l in d.items(): print(f'   {v:6}','privée Mo',[round(x[0],1) for x in l],'présente Mo',[round(x[1],1) for x in l],'fils',[x[2] for x in l],'processeur ms par seconde',[round(x[3],3) for x in l],'| milieu',round(statistics.median(x[0] for x in l),1),round(statistics.median(x[1] for x in l),1),round(statistics.median(x[3] for x in l),3))
