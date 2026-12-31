"""La place des cartes et de la liste : barre ouverte, repliée, en haut, écran debout."""
from pilote import *
def dedans():
    import pilote as P
    P.D = os.path.join(ICI, 'd-places'); shutil.rmtree(P.D, ignore_errors=True); os.makedirs(P.D, exist_ok=True); b = Base(); D = P.D; ratés = [0]
    def verifier(ok, quoi, vu=''): dire('OK    ' if ok else 'ECHEC ', quoi, f'[{vu}]'); ratés[0] += not ok
    t = lambda *l: '<toast scenario="reminder"><visual><binding template="ToastGeneric">' + ''.join(f'<text>{x}</text>' for x in l) + '</binding></visual><actions><action content="Fermer" activationType="system" arguments="dismiss"/></actions></toast>'
    PAINT, CALC = 'Microsoft.Paint_8wekyb3d8bbwe!App', 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App'
    ou = lambda: (ordre('ou'), time.sleep(.1), open(os.path.join(D, 'scenario.txt'), encoding='utf8').read().strip().splitlines()[-1])[2]
    place = lambda f: (lambda r: (u.GetWindowRect(f, C.byref(r)), (r.left, r.top, r.right, r.bottom))[1])(W.RECT()) if f else None
    def vider():
        l = fen(CARTE)
        for _ in range(4):
            if not l: break
            r = place(l); k = 1; [u.PostMessageW(l, 0x208, 0, int(200) & 0xffff | int(y) << 16) for y in ((r[3] - r[1]) - 100, 100)]; time.sleep(.9); l = fen(CARTE)
        verifier(not fen(CARTE), '(cartes fermées)')
    p = S.Popen([BARRE, '--cartes', '--langue', 'fr', '--donnees', D, *([] if os.environ.get('GITHUB_ACTIONS') else sys.argv[2:])], env=dict(os.environ, OPTI_FAUSSE_BASE=b.ou), cwd=D); n = 0
    try:
        time.sleep(4); verifier(p.poll() is None, 'la barre est ouverte', p.poll())
        for ecran in ('couche', 'debout'):
            ordre('ecran', ecran); time.sleep(1)
            for haut in ('non', 'oui'):
                ordre('haut', haut); time.sleep(.8)
                for plie in ('oui', 'non'):
                    nom = f'{ecran}-{"haut" if haut == "oui" else "bas"}-{"repliee" if plie == "oui" else "ouverte"}'
                    ordre('plier', plie); time.sleep(3.5); a = ou(); verifier(('repliée true' in a) == (plie == 'oui'), nom, a)
                    for i, q in enumerate((PAINT, CALC)): n += 1; b.mettre(q, t(('Marie Dupont', 'Le compte est bon')[i], ('Tu viens ce soir ? On part vers huit heures.', 'Tout est rangé.')[i]))
                    ordre('lire'); time.sleep(1.2); verifier(fen(CARTE), 'les cartes sont là', place(fen(CARTE))); a = ou(); verifier(('repliée true' in a) == (plie == 'oui'), 'la barre n\'a pas bougé', a); photo(nom + '-cartes')
                    if plie == 'oui':
                        ordre('plier', 'non'); time.sleep(1.5); a = ou(); verifier('repliée false' in a, 'elle s\'ouvre sous les cartes', a); photo(nom + '-puis-ouverte'); ordre('plier', 'oui'); time.sleep(3.5); photo(nom + '-puis-repliee')
                    vider(); ordre('liste'); time.sleep(1.2); verifier(fen(LISTE), 'la liste est ouverte', place(fen(LISTE))); photo(nom + '-liste'); a = ou(); dire('    barre pendant la liste :', a); u.PostMessageW(fen(LISTE), 0x100, 0x1b, 0); time.sleep(1); verifier(not fen(LISTE), 'Échap la ferme')
        dire('    journal :', open(os.path.join(D, 'barre.log'), encoding='utf8').read() if os.path.exists(os.path.join(D, 'barre.log')) else 'vide')
    except Exception:
        import traceback; dire('ECHEC ', traceback.format_exc())
    finally: p.kill(); p.wait()
    dire('ratés', ratés[0])
if __name__ == '__main__':
    if os.environ.get('GITHUB_ACTIONS'):
        import pilote; o = os.path.abspath(sys.argv[1]); os.makedirs(o, exist_ok=True); pilote.BARRE = BARRE = os.path.abspath('prog/scenario.exe'); dedans()
        for f in os.listdir(ICI):
            if f.endswith('.png'): shutil.move(os.path.join(ICI, f), os.path.join(o, f))
        print(open(JOURNAL, encoding='utf8').read())
    elif sys.argv[1] == 'lancer':
        import pilote; pilote.__file__ = os.path.abspath(__file__); pilote.lancer(['dedans'] + sys.argv[2:])
    else: dedans()
