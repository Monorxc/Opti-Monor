"""Restaurer, supprimer, vider : chaque façon, après Windows et après nous."""
from bac import *
from bac import _s,_v,_windows_jette
def cas_restaurer(qui,jette):
    titre(f'Mis à la Corbeille par {qui}'); au_depart(); base=R+'\\'+qui
    noms=['simple.txt','é à 🎈 ñ 漢字.txt','sans extension','double.tar.gz','.commence par un point','x'*200+'.txt']
    v=[fichier(base+'\\'+n,flux=i==0) for i,n in enumerate(noms)]
    v+=[fichier(base+'\\vide.txt',b''),fichier(base+'\\gros.bin',H.randbytes(30<<20))]
    v.append(fichier(base+'\\lecture seule.txt')); os.chmod(v[-1],stat.S_IREAD)
    v.append(fichier(base+'\\cache.txt')); S.run(['attrib','+h','+s',v[-1]])
    v+=[arbre(base+'\\dossier plein.v1')]; os.makedirs(base+'\\dossier vide'); v.append(base+'\\dossier vide')
    avant={x:empreinte(x) for x in v}; droit={x:droits(x) for x in v[:2]+v[-2:]}
    r=jette(v); dire('   jeté :',str(r)[:200]); b=ou(v)
    if not ok(f'{qui} : tout est dans la Corbeille',len(b)==len(v) and not any(os.path.exists(L(x)) for x in v),len(b),len(v)): return
    tailles={o:t for _,o,t,_ in dedans()}; ok(f'{qui} : taille notée du dossier',tailles[base+'\\dossier plein.v1']==sum(x[1] for x in avant[base+'\\dossier plein.v1'].values() if x[0]!='dossier'),tailles[base+'\\dossier plein.v1'])
    c=windows_compte(); ok(f'{qui} : Windows en compte autant',c[0]==len(v),c); ok(f'{qui} : icône pleine',icone()=='pleine',icone())
    # Place libre, tous d'un coup.
    r=restaurer(b); ok(f'{qui} : restaurer {len(v)} éléments',len(r['traces'])==len(v) and not r['souci'] and not r['pris'],r['souci'],r['pris'])
    diff=[(x,c,avant[x].get(c),n.get(c)) for x in v if os.path.lexists(L(x)) for n in [empreinte(x)] for c in set(avant[x])|set(n) if avant[x].get(c)!=n.get(c)]+[x for x in v if not os.path.lexists(L(x))]
    ok(f'{qui} : contenu, dates, attributs et flux identiques',not diff,diff[:3]); ok(f'{qui} : droits identiques',all(droits(x)==d for x,d in droit.items()),[(d,droits(x)) for x,d in droit.items() if droits(x)!=d][:1])
    ok(f'{qui} : plus rien dans la Corbeille, ni fiche',not dedans() and not orphelines(),dedans()[:2],orphelines()[:2]); ok(f'{qui} : Windows la voit vide',windows_compte()==(0,0) and not windows_voit(),windows_compte()); ok(f'{qui} : icône vide',icone()=='vide',icone())
    # Annuler la restauration : ils y retournent.
    a=annuler(r['traces']); b=ou(v); ok(f'{qui} : Annuler les y remet',len(b)==len(v) and not any(os.path.lexists(L(x)) for x in v),a['souci'],a['question'],len(b)); ok(f'{qui} : icône pleine de nouveau',icone()=='pleine',icone())
    # Le dossier d'origine n'existe plus.
    shutil.rmtree(base); r=restaurer(b); ok(f'{qui} : dossier d’origine refait',len(r['traces'])==len(v) and all(empreinte(x)==avant[x] for x in v),r['souci']); pas_revenu(qui)
def cas_place(qui,jette):
    au_depart(); a=fichier(R+'\\a.txt',b'vieux'); d=R+'\\d'; fichier(d+'\\x.txt',b'avant'); long=fichier(R+'\\'+'n'*220+'.txt',b'1'); v=[a,d,long]
    va=[empreinte(x) for x in v]; jette(v); b=ou(v); fichier(a,b'neuf'); fichier(d+'\\x.txt',b'apres'); fichier(long,b'2'); neufs=[empreinte(x) for x in v]
    r=restaurer(b); ok(f'{qui} : place prise, rien ne bouge',sorted(r['pris'])==sorted(b) and r['question'] and not r['traces'] and [empreinte(x) for x in v]==neufs and len(ou(v))==3,r)
    r=restaurer(b,1); c=[R+'\\a (2).txt',R+'\\d (2)',R+'\\'+'n'*220+' (2).txt']; ok(f'{qui} : à côté, sans toucher aux nouveaux',[empreinte(x) for x in v]==neufs and all(os.path.exists(L(x)) for x in c) and [empreinte(x) for x in c]==va and not dedans(),r['souci'],os.listdir(R))
    # Deux du même nom, jetés l'un après l'autre.
    au_depart()
    for o in(b'un',b'deux'): fichier(a,o); jette([a]); time.sleep(1.1)
    b=[p for p,*_ in sorted(dedans(),key=lambda x:x[3])]; r=restaurer(b); ok(f'{qui} : deux du même nom, le dernier jeté revient',open(a,'rb').read()==b'deux' and r['pris']==b[:1],r)
    r=restaurer(b[:1],1); ok(f'{qui} : l’autre à côté',open(R+'\\a (2).txt','rb').read()==b'un'); pas_revenu(qui+', place prise')
def cas_supprimer(qui,jette):
    au_depart(); v=[fichier(R+f'\\f{i}.txt') for i in range(8)]+[arbre(R+'\\plein')]
    cible=fichier(r'C:\Essai Cible\precieux.txt',b'precieux'); S.run(['cmd','/c','mklink','/J',R+'\\plein\\lien',r'C:\Essai Cible'],capture_output=True); ok('la jonction est posée',os.path.exists(R+'\\plein\\lien\\precieux.txt'))
    e={x:empreinte(x) for x in v[:8]}; jette(v); b=ou(v); r=vider(b[1:4]+b[8:]); garde=[v[0]]+v[4:8]
    ok(f'{qui} : seulement les choisis',not r['souci'] and ou(v)==[b[0]]+b[4:8] and not orphelines(),r['souci'],len(ou(v)),orphelines()); ok(f'{qui} : ce que visait la jonction est intact',open(cible,'rb').read()==b'precieux')
    ok(f'{qui} : Windows voit les mêmes',[x.replace('.txt','') for x in windows_voit()]==sorted(x.replace('.txt','') for x in garde) and windows_compte()[0]==5,windows_voit(),windows_compte())
    # Windows sait encore se servir de ce que nous avons laissé.
    dire('  ',windows_restaure('f0')); ok(f'{qui} : Windows restaure ce que nous avons laissé',os.path.exists(v[0]) and empreinte(v[0])==e[v[0]]); boites(); laissees=orphelines(); dire('   fiches laissées par Windows après sa restauration :',laissees)
    b=ou(v); k.CreateFileW.restype=P; k.CreateFileW.argtypes=[W.LPCWSTR,W.DWORD,W.DWORD,P,W.DWORD,W.DWORD,P]; t=k.CreateFileW(b[0],0x80000000,0,None,3,0,None); n=len(b)
    r=restaurer(b[:1]); ok(f'{qui} : ouvert ailleurs, il reste',not r['traces'] and r['souci'] and len(ou(v))==n,r['souci'],r['traces']); r=vider(b[:1]); ok(f'{qui} : ouvert ailleurs, pas effacé',r['souci'] and len(ou(v))==n and orphelines()==laissees,r['souci'],orphelines()); k.CloseHandle(t)
    r=vider(ou(v)); ok(f'{qui} : tout vidé',not dedans() and orphelines()==laissees and windows_compte()==(0,0),r['souci'],windows_compte()); ok(f'{qui} : icône vide après nous',icone()=='vide',icone())
    ok(f'{qui} : les restaurés sont toujours là',os.path.exists(v[0]) and empreinte(v[0])==e[v[0]]); pas_revenu(qui+', supprimer')
def cas_droits():
    """Le dossier d'origine donne des droits à d'autres : ce qui revient doit les retrouver, comme avec Windows."""
    vus={}
    for qui in('Windows','nous'):
        au_depart(); d=R+'\\partage'; os.makedirs(d); S.run(['icacls',d,'/grant','*S-1-5-32-546:(OI)(CI)(M)'],capture_output=True); v=[fichier(d+'\\herite.txt'),fichier(d+'\\a lui.txt'),fichier(d+'\\ferme.txt'),d+'\\dossier']; fichier(d+'\\dossier\\sous\\dedans.txt')
        S.run(['icacls',v[1],'/grant','*S-1-5-32-547:(R)'],capture_output=True); S.run(['icacls',v[2],'/inheritance:r','/grant','*S-1-5-32-544:(F)','*S-1-5-18:(F)'],capture_output=True); tous=v+[d+'\\dossier\\sous',d+'\\dossier\\sous\\dedans.txt']; avant={x:droits(x) for x in tous}
        windows_jette(v); b=ou(v); bac=[droits(x) for x in b]
        if qui=='nous': r=restaurer(b); dire('   ',r['souci'])
        else:
            for n in('herite','a lui','ferme','dossier'): windows_restaure(n)
            boites()
        vus[qui]=[droits(x) if os.path.exists(x) else None for x in tous]
        for x,a,c,p in zip(tous,avant.values(),bac+[None]*2,vus[qui]): dire(f'    {qui}',os.path.basename(x),'pareil' if a==p else f'AVANT {a}\n        CORBEILLE {c}\n        APRÈS {p}')
        ok(f'{qui} : chacun retrouve ses droits',vus[qui]==list(avant.values()))
    ok('mêmes droits que si Windows restaurait',vus['nous']==vus['Windows'])
def cas_jonction():
    """Les droits reviennent dans le dossier restauré, jamais au travers d'une jonction."""
    au_depart(); d=R+'\\partage'; os.makedirs(d); S.run(['icacls',d,'/grant','*S-1-5-32-546:(OI)(CI)(M)'],capture_output=True); nettoyer(r'C:\Essai Cible'); c=fichier(r'C:\Essai Cible\precieux.txt',b'precieux'); fichier(d+'\\plein\\a.txt'); S.run(['cmd','/c','mklink','/J',d+'\\plein\\lien',r'C:\Essai Cible'],capture_output=True); S.run(['cmd','/c','mklink','/J',d+'\\seule',r'C:\Essai Cible'],capture_output=True)
    v=[d+'\\plein',d+'\\seule']; avant=[droits(c),droits(r'C:\Essai Cible')]; a=droits(d+'\\plein\\a.txt'); windows_jette(v); r=restaurer(ou(v)); ok('jonctions restaurées',os.path.exists(d+'\\plein\\lien\\precieux.txt') and os.path.exists(d+'\\seule\\precieux.txt'),r['souci'],len(r['traces'])); ok('les droits de ce qu’elles montrent n’ont pas bougé',[droits(c),droits(r'C:\Essai Cible')]==avant,avant,droits(c)); ok('ceux du dossier sont revenus',droits(d+'\\plein\\a.txt')==a,a,droits(d+'\\plein\\a.txt'))
    for x in(d+'\\plein\\lien',d+'\\seule'): os.path.lexists(x) and os.rmdir(x)
def cas_aussitot():
    """Restauré dans l'instant : la fiche peut être encore tenue."""
    au_depart(); d='C:\\$Recycle.Bin\\'+SID; rates=0; souci=''; a=Aide(); f=fichier(R+'\\aussitot.txt',b'x')
    for i in range(150):
        _windows_jette([f]); b=[d+'\\'+x for x in os.listdir(d) if x[:2]=='$R']; a.envoyer(7,_v(b)+struct.pack('<I',0)); r=a.recevoir()
        if not os.path.exists(f): rates+=1; souci=r['souci']; time.sleep(1); restaurer(ou([f])); fichier(f,b'x')
    a.fin(); ok('jeté puis restauré aussitôt, 150 fois',not rates,rates,souci)
def cas_beaucoup(jette):
    au_depart(); v=[fichier(R+f'\\{i%20}\\f{i}.txt',b'%d'%i) for i in range(2000)]; e={x:un(x) for x in v}; t=time.time(); jette(v); dire(f'   2000 jetés en {time.time()-t:.1f} s'); b=ou(v); t=time.time(); r=restaurer(b); d=time.time()-t
    ok('2000 fichiers restaurés d’un coup',len(b)==2000 and all(os.path.exists(x) and un(x)==e[x] for x in v),f'{d:.2f} s',r['souci'])
    jette(v); b=ou(v); t=time.time(); r=vider(b); ok('2000 fichiers effacés d’un coup',len(b)==2000 and not dedans() and not orphelines(),f'{time.time()-t:.2f} s',r['souci'])
def cas_refus():
    """Un dossier d'origine où personne ne peut écrire."""
    au_depart(); a=fichier(R+'\\ferme\\a.txt',b'a'); windows_jette([a]); b=ou([a]); S.run(['icacls',R+'\\ferme','/deny','*S-1-1-0:(WD,AD)'],capture_output=True)
    with Guetteur() as g: r=restaurer(b)
    la,ici=len(ou([a])),os.path.exists(a); ok('dossier fermé en écriture : rien de perdu',la+ici==1 and (la or open(a,'rb').read()==b'a'),f'dans la Corbeille {la}, à sa place {ici}',r['souci'],r['traces'],g.v); S.run(['icacls',R+'\\ferme','/reset'],capture_output=True)
    if la: r=restaurer(ou([a])); ok('rouvert : il revient',os.path.exists(a),r['souci'])
def series():
    for qui,j in(('Windows',lambda v:windows_jette(v)),('nous',lambda v:jeter(v))):
        for c in(cas_restaurer,cas_place,cas_supprimer):
            try: c(qui,j)
            except Exception: import traceback; dire(traceback.format_exc()[-900:]); RATES.append(f'{c.__name__} {qui}')
    for c in(cas_aussitot,cas_droits,cas_jonction,lambda:cas_beaucoup(windows_jette),cas_refus):
        try: c()
        except Exception: import traceback; dire(traceback.format_exc()[-900:]); RATES.append('erreur')
def bilan(): dire('fiches tenues, vues par l’essai :',TENUES[0]); dire(f'{FAITS[0]} vérifications, RATÉS : {len(RATES)}',RATES)
