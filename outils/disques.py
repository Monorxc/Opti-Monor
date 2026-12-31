"""D'autres disques (NTFS, exFAT, FAT32, par des VHD), disque plein, disque arraché."""
from fenetre import *
from fenetre import _s,_v
VHD=[('V','ntfs',400),('X','exfat',300),('Y','fat32',200)]
def dp(*l):
    open('sortie/dp.txt','w').write('\n'.join(l)); r=S.run(['diskpart','/s',os.path.abspath('sortie/dp.txt')],capture_output=True,stdin=S.DEVNULL); return r.returncode,r.stdout.decode('cp437','replace')[-300:]
def monter():
    for l,s,n in VHD:
        r=dp(rf'create vdisk file=C:\essai-{l}.vhd maximum={n} type=fixed',rf'select vdisk file=C:\essai-{l}.vhd','attach vdisk','create partition primary',f'format fs={s} quick label=ESSAI{l}',f'assign letter={l}'); ok(f'disque {l}: en {s}',os.path.exists(l+':\\'),r[0],'' if os.path.exists(l+':\\') else r[1])
def octets(l): a=C.c_ulonglong(); k.GetDiskFreeSpaceExW(l+':\\',C.byref(a),None,None); return a.value
def sur(l,qui,jette):
    d=l+':\\essai'; nettoyer(d); v=[fichier(d+f'\\f{i}.txt') for i in range(5)]+[fichier(d+'\\é 🎈.txt'),arbre(d+'\\plein',20) if l=='V' else os.path.dirname(fichier(d+'\\plein\\x.txt'))]
    e={x:empreinte(x) for x in v}; r=jette(v); b=ou(v); dire('   ',l,'éléments',len(b),'dans',{os.path.dirname(x) for x in b},'Windows :',windows_compte(l+':\\'))
    if not b and not any(os.path.exists(x) for x in v): return dire(f'    {l}: effacés pour de bon par {qui}, ce disque n’a pas de Corbeille')
    if not b: return ok(f'{l} {qui} : ne les a pas jetés',False,str(r)[:300])
    ok(f'{l} {qui} : tous dans la Corbeille',len(b)==len(v),len(b)); shutil.rmtree(d); r=restaurer(b); diff=[x for x in v if not os.path.exists(x) or empreinte(x)!=e[x]]; ok(f'{l} {qui} : restaurés, identiques, dossier refait',not diff and not r['souci'],r['souci'],[(e[x],os.path.exists(x) and empreinte(x)) for x in diff[:1]])
    jette(v); b=ou(v); r=vider(b[:3]); ok(f'{l} {qui} : trois effacés, les autres là',len(b)==len(v) and ou(v)==b[3:] and not r['souci'],r['souci'],len(ou(v))); r=vider(ou(v)); ok(f'{l} {qui} : vidée',not dedans(l+':\\') and windows_compte(l+':\\')==(0,0),r['souci'],windows_compte(l+':\\'))
def pour_de_bon(l):
    d=l+':\\essai'; nettoyer(d); v=[fichier(d+f'\\g{i}.txt') for i in range(3)]; r=faire(5,_v(v[:2])+struct.pack('<I',1)); ok(f'{l} : supprimer pour de bon, seulement ceux-là',[os.path.exists(x) for x in v]==[False,False,True],r['souci'])
def tous_ensemble():
    """Une seule page pour tous les disques : ce qu'elle montre est ce qu'elle restaure."""
    v=[fichier(d+'\\essai\\ensemble '+d[0]+f' {i}.txt') for d in('C:','V:','X:','Y:') for i in(1,2)]; e={x:un(x) for x in v}
    for x in v: windows_jette([x])
    n=len(ou(v)); dire('    dans les Corbeilles :',n); ouvrir(); photo('tous-les-disques'+str(int(SANS[0]))); appuie(0x11,0x41); time.sleep(.3); appuie(0x0D); time.sleep(1); appuie(0x0D); attendre(lambda:not dedans(),15); time.sleep(1); ok('la page montre et restaure ceux de tous les disques',n>=4 and not dedans() and all(os.path.exists(x) and un(x)==e[x] for x in v),n,[x for x in v if not os.path.exists(x)]); fermer()
def plein():
    d='V:\\essai'; nettoyer(d); v=[fichier(d+f'\\loin\\f{i}.txt') for i in range(40)]+[arbre(d+'\\gros',30)]; e={x:empreinte(x) for x in v}; windows_jette(v); b=ou(v); shutil.rmtree(d+'\\loin',ignore_errors=True)
    n=0
    for t in(1<<20,4096,600,1):
        try:
            while True: n+=1; open(f'V:\\bourre{n}','wb').write(b'x'*t)
        except OSError: pass
    dire('    disque plein, libre :',octets('V'),'octets,',n,'fichiers')
    with Guetteur() as g: r=restaurer(b)
    ici=[x for x in v if os.path.exists(x)]; la=ou(v); ok('disque plein : chacun revenu ou encore dans la Corbeille',len(b)==len(v)==len(ici)+len(la) and all(empreinte(x)==e[x] for x in ici),f'revenus {len(ici)}, restés {len(la)}',r['souci'],g.v)
    with Guetteur() as g: r2=jeter(ici) if ici else {'souci':'rien à jeter','question':'','definitifs':[]}
    ici=[x for x in v if os.path.exists(x)]; la=ou(v); ok('disque plein : jeter ne perd rien',len(ici)+len(la)==len(v) and all(empreinte(x)==e[x] for x in ici),f'restés {len(ici)}, jetés {len(la)}',r2['souci'],r2['question'],r2['definitifs'][:2],g.v)
    for i in range(1,n+1):
        try: os.remove(f'V:\\bourre{i}')
        except OSError: pass
    r=restaurer(ou(v)); ok('place refaite : tout revient identique',all(os.path.exists(x) and empreinte(x)==e[x] for x in v),r['souci'])
def arracher():
    """Le disque s'en va d'un coup, sans prévenir, pendant qu'on restaure ou qu'on vide."""
    vd=C.WinDLL('virtdisk')
    class T(C.Structure): _fields_=[('id',W.DWORD),('g',C.c_ubyte*16)]
    t=T(0,(C.c_ubyte*16)(*bytes(16))); vd.OpenVirtualDisk.argtypes=[P,W.LPCWSTR,W.DWORD,W.DWORD,P,P]; vd.DetachVirtualDisk.argtypes=[P,W.DWORD,W.DWORD]
    for quoi,attente in[('restaurer',.05),('restaurer',.2),('vider',.05),('vider',.2)]:
        d='V:\\essai'; nettoyer(d); windows_vide('V:\\'); v=[fichier(d+f'\\s{i%30}\\f{i}.txt',b'%d,'%i*50) for i in range(1500)]; e={x:un(x) for x in v}; windows_jette(v); b=ou(v); ps1('Write-VolumeCache V'); h=P(); r=vd.OpenVirtualDisk(C.byref(t),r'C:\essai-V.vhd',0x40000,0,None,C.byref(h))
        a=Aide(); q=[]
        with Guetteur() as g:
            fil=threading.Thread(target=lambda:q.append(a.recevoir())); a.envoyer(7 if quoi=='restaurer' else 8,_v(b)+(struct.pack('<I',0) if quoi=='restaurer' else b'')); fil.start(); time.sleep(attente); x=vd.DetachVirtualDisk(h,0,0); k.CloseHandle(h); fil.join(90)
        dire(f'    {quoi}, arraché après {attente*1000:.0f} ms : ouvert {r}, détaché {x},',f"{len(q[0]['traces'])} revenus avant" if q and q[0] else 'pas de réponse','|',(q[0]['souci'] if q and q[0] else '')[:160],g.v[:2]); a.p.poll() is None and a.fin()
        for _ in range(5):
            dp(r'select vdisk file=C:\essai-V.vhd','attach vdisk'); time.sleep(2)
            if os.path.exists('V:\\'): break
        ici=[x for x in v if os.path.exists(x)]; la=dedans('V:\\'); mauvais=[x for x in ici if un(x)!=e[x]]+[p for p,o,_,_ in la if o not in e or un(p)[0]!=e[o][0]]; f=len(orphelines('V:\\'))
        if quoi=='restaurer': ok(f'arraché ({attente*1000:.0f} ms) : rien de perdu, rien d’abîmé',len(b)==len(set(ici)|{o for _,o,_,_ in la})==len(ici)+len(la)==1500 and not mauvais,f'à leur place {len(ici)}, dans la Corbeille {len(la)}, fiches seules {f}',mauvais[:2]); r=restaurer([p for p,*_ in la]); ok('   puis le reste revient',all(os.path.exists(x) and un(x)==e[x] for x in v),r['souci'])
        else: ok(f'vider, arraché ({attente*1000:.0f} ms) : ce qui reste est entier',len(b)==1500 and not ici and not mauvais,f'encore dans la Corbeille {len(la)}, fiches seules {f}',mauvais[:2]); r=vider([p for p,*_ in la]); ok('   puis vidée',not dedans('V:\\'),r['souci'])
def tout():
    degager(); au_depart(); monter()
    for t in('avec','sans'):
        titre(t+' l’Explorateur')
        if t=='sans': dire(quitter_explorateur()); time.sleep(3); SANS[0]=True
        for l,_,_ in VHD:
            for q,j in(('Windows',windows_jette),('nous',jeter)): essaie(f'{l} {q}',lambda:sur(l,q,j))
            essaie('pour de bon '+l,lambda:pour_de_bon(l))
        essaie('tous',tous_ensemble); pas_revenu('disques '+t)
    titre('Disque plein'); essaie('plein',plein); titre('Disque arraché'); essaie('arraché',arracher); bilan()
