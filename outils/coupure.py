"""Le programme arrêté net en plein milieu, puis rouvert."""
from fenetre import *
from fenetre import _s,_v
BAC='C:\\$Recycle.Bin\\'+SID
def combien():
    try: return sum(x[:2]=='$R' for x in os.listdir(BAC))
    except OSError: return 0
def coupe(code,corps,ecart):
    """Arrêtée net dès que `ecart` éléments ont bougé dans la Corbeille."""
    a=Aide(); n=combien(); a.envoyer(code,corps); fin=time.time()+30
    while abs(combien()-n)<ecart and time.time()<fin: pass
    a.p.kill(); a.p.wait(); return n
def tout():
    degager(); au_depart(); N=2500; v=[fichier(R+f'\\{i%40}\\f{i}.txt',b'%d,'%i*40) for i in range(N)]; e={x:un(x) for x in v}; milieu={'restaurer':0,'vider':0,'jeter':0}
    def etat(): return [x for x in v if os.path.exists(x)],dedans()
    def intacts(ici,la): return all(un(x)==e[x] for x in ici) and all(o in e and un(p)[0]==e[o][0] for p,o,_,_ in la)
    def tout_jeter():
        """Par Windows. Le dossier d'origine ne disparaît que si tout est bien dans la Corbeille."""
        for _ in range(4):
            j=windows_jette([x for x in v if os.path.exists(x)]); b=ou(v)
            if len(b)==N: shutil.rmtree(R); return b
            dire('    Windows n’a pas tout jeté :',j,len(b),'restent',sum(os.path.exists(x) for x in v)); time.sleep(2)
        raise Exception('Windows ne jette pas tout')
    def restes(): return f'fiches seules {len(orphelines())}'
    for t in(1,200,900,1800,2400):
        titre(f'Restaurer, coupé après {t}'); b=tout_jeter(); coupe(7,_v(b)+struct.pack('<I',0),t); ici,la=etat(); milieu['restaurer']+=0<len(ici)<N
        ok(f'restaurer coupé ({t}) : chacun une fois, intact',len(ici)+len(la)==N and len(set(ici)|{o for _,o,_,_ in la})==N and intacts(ici,la),f'à leur place {len(ici)}, dans la Corbeille {len(la)},',restes())
        r=restaurer([p for p,*_ in la]); ok('   puis tout est revenu',all(os.path.exists(x) and un(x)==e[x] for x in v) and not dedans(),r['souci'])
    for t in(0,1,300,1100):
        titre(f'Vider, coupé après {t}'); windows_vide(); gardes=[fichier(R+f'\\garde{i}.txt') for i in range(10)]; eg={x:empreinte(x) for x in gardes}; gros=R+'\\gros'; [fichier(gros+f'\\{i%9}\\{i}.txt',b'x') for i in range(1500)]; w=[fichier(R+f'\\v\\f{i}.txt',b'%d'%i) for i in range(1200)]; ew={x:un(x)[0] for x in w}
        windows_jette(gardes+[gros]+w); b=ou([gros]+w); ok('   tout est jeté',len(b)==1201,len(b)); coupe(8,_v(b),t); la=dedans(); gg=[p for p,o,_,_ in la if o in eg]; reste=[(p,o) for p,o,_,_ in la if o not in eg]; milieu['vider']+=0<len(reste)<1201
        ok(f'vider coupé ({t}) : les autres sont intacts',len(gg)==10 and all(empreinte(p)==eg[o] for p,o,_,_ in la if o in eg)); ok(f'vider coupé : ce qui reste garde son nom et son contenu',all(o and (o==gros or un(p)[0]==ew[o]) for p,o in reste),f'restent {len(reste)},',restes())
        if t==1: ouvrir(); photo('rouverte'); fermer()
        r=vider([p for p,_ in reste]); ok('   puis le reste s’efface',len(dedans())==10,r['souci']); r=restaurer(gg); ok('   et les gardés reviennent',all(os.path.exists(x) and empreinte(x)==eg[x] for x in gardes),r['souci'])
    for t in(1,600,2000):
        titre(f'Notre « Supprimer », coupé après {t}'); windows_vide(); [fichier(x,b'%d,'%i*40) for i,x in enumerate(v) if not os.path.exists(x)]; e.update({x:un(x) for x in v}); coupe(4,_v(v)+struct.pack('<I',1),t); ici,la=etat(); milieu['jeter']+=0<len(ici)<N
        ok(f'jeter coupé ({t}) : aucun perdu, tous intacts',len(set(ici)|{o for _,o,_,_ in la if o})==N and intacts(ici,la),f'restés {len(ici)}, dans la Corbeille {len(la)}, sans fiche {sum(o is None for _,o,_,_ in la)}'); r=restaurer([p for p,o,_,_ in la if o]); ok('   puis tout est revenu',all(os.path.exists(x) and un(x)==e[x] for x in v),r['souci'])
    # Tout le programme arrêté, fenêtre comprise, pendant qu'il restaure.
    titre('La fenêtre et son aide arrêtées ensemble'); tout_jeter(); ouvrir(); appuie(0x11,0x41); time.sleep(.4); appuie(0x0D); time.sleep(1.5); photo('question'); n=combien(); appuie(0x0D); attendre(lambda:combien()<n-200,15,.001); [k.TerminateProcess(k.OpenProcess(1,False,x['pid']),1) for x in des('Dossiers.exe')]; time.sleep(.5); ici,la=etat(); milieu['fenêtre']=int(0<len(ici)<N)
    ok('fenêtre coupée : chacun une fois, intact',len(ici)+len(la)==N and intacts(ici,la),f'à leur place {len(ici)}, dans la Corbeille {len(la)}'); ouvrir(); photo('rouverte-apres'); appuie(0x11,0x41); time.sleep(.4); appuie(0x0D); time.sleep(1.5); appuie(0x0D); attendre(lambda:not dedans(),30); time.sleep(1); photo('revenus'); ok('rouverte : le reste revient, au clavier',all(os.path.exists(x) and un(x)==e[x] for x in v),len(dedans())); fermer()
    dire('coupures tombées vraiment au milieu :',milieu); bilan()
