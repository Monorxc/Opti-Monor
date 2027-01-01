"""Exécuté par dedans.py, dans la session d'essai : croise.py <action>. Rend `r`."""
OU=r'C:\essai-session\temoins'; os.makedirs(OU,exist_ok=True); ICI=r'C:\essai-session\outils'; CTRL,WIN=0x11,0x5b
u.IsIconic.argtypes=[H]; dw=C.WinDLL('dwmapi'); dw.DwmGetWindowAttribute.argtypes=[H,W.DWORD,C.c_void_p,W.DWORD]
def tem(): return {texte(f)[7:]:f for f in fenetres(False) if classe(f)=='Temoin' and texte(f).startswith('Témoin ')}
def vue(): return {n:('visible' if u.IsWindowVisible(f) else 'cachée par la barre' if u.GetPropW(f,'OptiMonor.Bureaux') else 'cachée') for n,f in sorted(tem().items())}
def ouvrir(n,s):
    S.Popen([sys.executable,os.path.join(ICI,'fenetre.py'),n,s,OU],stdin=S.DEVNULL,stdout=S.DEVNULL,stderr=S.DEVNULL,creationflags=8); return attendre(lambda: n in tem(),20)
def masquee(f): m=W.DWORD(); dw.DwmGetWindowAttribute(f,14,C.byref(m),4); return m.value
def apps(): return [texte(f) for f in fenetres() if classe(f)=='ApplicationFrameWindow' and texte(f) and not masquee(f)]
def moi(n): return len([x for x in des(n) if x['ses']==ma_session()])
def ou(): f=u.GetShellWindow(); return dict(place=('nous' if u.GetPropW(f,'OptiMonor.Bureau') else nom_de(pid_de(f))) if f else None,explorer=moi('explorer.exe'),hote=moi('ShellAppRuntime.exe'),apps=apps(),temoins=vue())
def jusqu(q,s=8): attendre(q,s); return vue()
V='visible'; B='cachée par la barre'; act=A[1]
if act=='preparer':
    r={}
    for x in os.listdir(OU): os.remove(os.path.join(OU,x))
    r['ouvertes']=[ouvrir(*x) for x in (('a1','normale'),('a2','agrandie'),('r1','retient'),('g1','cachee'))]; time.sleep(1)
    d=time.time(); touches(WIN,0x49); r['app en']=attendre(apps,40); time.sleep(3); r['avec app']=ou()
    touches(CTRL,WIN,0x44); time.sleep(1.5); ouvrir('b1','normale'); time.sleep(1); r['bureau 2']=jusqu(lambda: vue()=={'a1':B,'a2':B,'r1':B,'g1':'cachée','b1':V})
    touches(CTRL,WIN,0x25); r['bureau 1']=jusqu(lambda: vue()=={'a1':V,'a2':V,'r1':V,'g1':'cachée','b1':B}); time.sleep(.5)
    touches(CTRL,WIN,0x27); r['bureau 2 encore']=jusqu(lambda: vue()=={'a1':B,'a2':B,'r1':B,'g1':'cachée','b1':V}); time.sleep(.5); r['etat']=ou()
if act=='etat': r=ou()
if act=='visibles': t=attendre(lambda: tem() and all((v==V)==(n!='g1') for n,v in vue().items()),float(A[2]),.05); r=[t,ou()]
if act=='gauche': touches(CTRL,WIN,0x25); time.sleep(1.5); r=ou()
if act=='fermer_windows': r=[bool(u.ExitWindowsEx(0,0x80000000)),C.get_last_error()]
