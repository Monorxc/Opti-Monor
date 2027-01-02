"""Lit les deux fichiers d'une version avant de les publier. N'ouvre aucun programme, ne change rien.
    python Rust/paquet/verifier.py <version> <ZIP> <installateur> <OptiMonorRust.exe>
    python Rust/paquet/verifier.py --essai        essaie ce contrôle lui-même, sur de faux fichiers
Rend 1 au moindre doute, avec la raison."""
import io, os, re, struct, sys, zipfile, zlib

RACINE = 'Opti Monor Rust/'
LANCEUR = RACINE + 'Application/Lanceur/'
PROGRAMME, PASSERELLE = RACINE + 'OptiMonorRust.exe', RACINE + 'Opti Monor.exe'
# Exactement ces fichiers : un de moins, et une fonction manque ; un de plus, et il n'a pas été voulu.
ATTENDUS = ({RACINE + x for x in ('OptiMonorRust.exe', 'Config.psd1', 'Licences.txt', 'A LIRE EN PREMIER.txt', 'Application/Langues/en.tsv')}
            | {RACINE + f'Application/{x}.psd1' for x in ('Applis', 'Conseils', 'Demarrage', 'EcransBleus', 'Evenements', 'Jeux', 'Outils', 'Recherche', 'Reglages', 'Services')}
            | {LANCEUR + f'{x}.exe' for x in ('Batteries', 'Lecture', 'Carte', 'Musique', 'Barre', 'Depart', 'Dossiers', 'Dossiers-relais', 'Melangeur', 'Taches', 'Taches-relais')}
            | {LANCEUR + x for x in ('Licences-musique.txt', 'Pilotes.js', 'TrayCompact/TrayCompact.exe')})
TRAYCOMPACT = re.compile(re.escape(LANCEUR) + r'TrayCompact/TrayCompact-[\d.]+\.dll')  # son numéro est dans son nom
# Le lecteur publié n'a rien de Spotify (Rust/musique/outils/verifier.py regarde plus loin), et personne n'a son adresse ici.
MOTS = [b'librespot', b'@gmail.', b'@hotmail.', b'@outlook.']
DOSSIER = re.compile(rb'[a-z]:[\\/]+users[\\/]+([^\\/\0"<>|%()\t\r\n]{1,40})[\\/]', re.I)
NEUTRES = {b'runneradmin', b'public', b'default'}


class Refus(Exception):
    pass


def verifier(ok, raison):
    if not ok:
        raise Refus(raison)


def fin_du_programme(o):
    """Où s'arrête le programme lui-même, comme `fin_du_programme` dans poser.rs."""
    verifier(o[:2] == b'MZ' and len(o) > 4096, "ce n'est pas un programme")
    pe = struct.unpack_from('<I', o, 0x3c)[0]
    verifier(o[pe:pe + 4] == b'PE\0\0' and struct.unpack_from('<H', o, pe + 24)[0] == 0x20b, "ce n'est pas un programme de 64 bits")
    parties, options = struct.unpack_from('<H', o, pe + 6)[0], struct.unpack_from('<H', o, pe + 20)[0]
    signature = struct.unpack_from('<I', o, pe + 24 + 144)[0]
    fin = max(sum(struct.unpack_from('<II', o, pe + 24 + options + n * 40 + 16)) for n in range(parties))
    return fin, signature


def version_du_programme(o):
    i = o.find(struct.pack('<I', 0xFEEF04BD))
    verifier(i >= 0, 'le programme ne dit pas sa version')
    haut, bas = struct.unpack_from('<II', o, i + 8)
    return f'{haut >> 16}.{haut & 0xffff}.{bas >> 16}'


def lire(o, nom):
    try:
        z = zipfile.ZipFile(io.BytesIO(o))
        verifier(z.testzip() is None, f'{nom} est abîmé')
        noms = [i.filename for i in z.infolist() if not i.is_dir()]
        verifier(len(noms) == len(set(noms)), f'{nom} a deux fois le même fichier')
        # Comme `entier` dans deballer.rs : la fin du ZIP est la fin du fichier.
        fin = o.rfind(b'PK\x05\x06')
        verifier(fin + 22 + struct.unpack_from('<H', o, fin + 20)[0] == len(o), f"{nom} est coupé, ou a quelque chose à sa suite")
        return {n: z.read(n) for n in noms}
    except (zipfile.BadZipFile, zlib.error) as e:
        raise Refus(f'{nom} est abîmé : {e}')


def contenu(f, nom):
    dll = {n for n in f if TRAYCOMPACT.fullmatch(n)}
    verifier(len(dll) == 1, f'{nom} : il faut une seule TrayCompact.dll')
    manque, trop = ATTENDUS - set(f), set(f) - ATTENDUS - dll
    verifier(not manque, f'{nom} : il manque {sorted(manque)}')
    verifier(not trop, f'{nom} : en trop {sorted(trop)}')
    for n, o in f.items():
        verifier(o, f'{nom} : {n} est vide')
        if n.endswith(('.exe', '.dll')):
            verifier(o[:2] == b'MZ', f"{nom} : {n} n'est pas un programme")
            # En majuscules, c'est la liste de ce dont il a besoin ; en minuscules, l'application en parle seulement.
            verifier(b'VCRUNTIME140.dll' not in o, f"{nom} : {n} a besoin d'un fichier que tous les PC n'ont pas")
        simple = o.replace(b'\0', b'')
        for m in MOTS:
            verifier(m not in o.lower() and m not in simple.lower(), f'{nom} : {n} contient « {m.decode()} »')
        # Le dossier de la personne qui fabrique. Sur GitHub, il n'y en a pas ; ailleurs, le programme ne se publie pas.
        perso = {m.lower() for m in DOSSIER.findall(o) + DOSSIER.findall(simple)} - NEUTRES
        if perso and n.endswith(('.exe', '.dll')):
            if os.environ.get('GITHUB_ACTIONS'):
                raise Refus(f"{nom} : {n} contient le dossier d'une personne")
            print(f"  à savoir : {n} contient le dossier d'une personne. Fabriqué ici, il ne se publie pas.")


def tout(version, zip_, installateur, programme):
    verifier(re.fullmatch(r'\d+\.\d+\.\d+', version), f'« {version} » : il faut trois nombres')
    fin, signature = fin_du_programme(programme)
    verifier(fin == len(programme) and not signature, "OptiMonorRust.exe a déjà quelque chose à sa suite")
    dit = version_du_programme(programme)
    verifier(dit == version, f'OptiMonorRust.exe est en version {dit}, pas {version}')

    # Ce que fera l'application : lire son propre fichier, et trouver le paquet juste après le programme.
    verifier(installateur.startswith(programme), "l'installateur ne commence pas par OptiMonorRust.exe")
    paquet = installateur[fin_du_programme(installateur)[0]:]
    verifier(paquet, "l'installateur ne porte pas de paquet : il s'ouvrirait comme l'application")
    verifier(paquet.startswith(b'PK\x03\x04'), "le paquet de l'installateur est abîmé")
    f = lire(paquet, "l'installateur")
    contenu(f, "l'installateur")
    verifier(f[PROGRAMME] == programme, "le paquet de l'installateur porte un autre programme que lui")

    g = lire(zip_, 'le ZIP')
    # Ce que demandent les versions 0.8.3 à 0.8.25 : le premier « Opti Monor.exe » est à côté d'OptiMonorRust.exe et du dossier Application.
    verifier([n for n in g if n.endswith('/Opti Monor.exe')] == [PASSERELLE], 'le ZIP n\'a pas le « Opti Monor.exe » que cherchent les versions déjà en ligne')
    verifier(g.pop(PASSERELLE) == programme, "le « Opti Monor.exe » du ZIP n'est pas OptiMonorRust.exe : ce serait l'ancien")
    verifier(g == f, "le ZIP et l'installateur n'ont pas le même contenu")
    verifier(sum(map(len, g.values())) + len(programme) < 600 << 20, 'le ZIP est trop gros : l\'application le refuserait')
    return len(f)


def essai():
    def programme(version=(1, 2, 3), suite=b''):
        o = bytearray(8192)
        o[:2], o[0x3c:0x40], o[256:260] = b'MZ', struct.pack('<I', 256), b'PE\0\0'
        struct.pack_into('<H', o, 262, 1), struct.pack_into('<H', o, 276, 240), struct.pack_into('<H', o, 280, 0x20b)
        struct.pack_into('<II', o, 256 + 24 + 240 + 16, 4096, 4096)
        struct.pack_into('<III', o, 5000, 0xFEEF04BD, 0x10000, version[0] << 16 | version[1]), struct.pack_into('<I', o, 5012, version[2] << 16)
        return bytes(o) + suite

    def emballer(f):
        b = io.BytesIO()
        with zipfile.ZipFile(b, 'w', zipfile.ZIP_DEFLATED) as z:
            z.comment = b'0' * 40  # git archive écrit le numéro du commit à la fin
            for n, o in sorted(f.items()):
                z.writestr(n, o)
        return b.getvalue()

    def abimer(o, ou):
        """Un octet changé dans le contenu du premier fichier, pas dans sa date ou son nom : là, rien ne serait abîmé."""
        i = zipfile.ZipFile(io.BytesIO(o)).infolist()[0]
        n = i.header_offset + 30 + len(i.filename.encode()) + int(ou * (i.compress_size - 1))
        return o[:n] + bytes([o[n] ^ 0xff]) + o[n + 1:]

    p = programme()
    bon = {n: p if n.endswith('.exe') else b'x' for n in ATTENDUS} | {LANCEUR + 'TrayCompact/TrayCompact-1.1.1.dll': p}
    avec = lambda **c: emballer(bon | {PASSERELLE: p} | c.get('plus', {}))
    sans = lambda n: emballer({k: v for k, v in (bon | {PASSERELLE: p}).items() if k != n})
    paquet = emballer(bon)
    assert tout('1.2.3', avec(), p + paquet, p) == len(bon)
    refuses = {
        'autre version': ('1.2.4', avec(), p + paquet, p),
        'numéro à deux nombres': ('1.2', avec(), p + paquet, p),
        'installateur sans paquet': ('1.2.3', avec(), p, p),
        'installateur coupé': ('1.2.3', avec(), (p + paquet)[:-9], p),
        'installateur avec une suite': ('1.2.3', avec(), p + paquet + b'x', p),
        'paquet pas collé au programme': ('1.2.3', avec(), p + b'\0' * 8 + paquet, p),
        'installateur avec un autre programme': ('1.2.3', avec(), p + emballer(bon | {PROGRAMME: programme((1, 2, 2))}), p),
        'ZIP coupé': ('1.2.3', avec()[:-30], p + paquet, p),
        'ZIP abîmé au début': ('1.2.3', abimer(avec(), 0), p + paquet, p),
        'ZIP abîmé au milieu': ('1.2.3', abimer(avec(), 0.5), p + paquet, p),
        'ZIP abîmé à la fin': ('1.2.3', abimer(avec(), 1), p + paquet, p),
        'sans Depart.exe': ('1.2.3', sans(LANCEUR + 'Depart.exe'), p + paquet, p),
        'sans passerelle': ('1.2.3', paquet, p + paquet, p),
        "l'ancien programme": ('1.2.3', avec(plus={PASSERELLE: programme((1, 11, 6))}), p + paquet, p),
        'un script en plus': ('1.2.3', avec(plus={RACINE + 'ModeJeu.ps1': b'x'}), p + paquet, p),
        'un script en plus partout': ('1.2.3', avec(plus={RACINE + 'ModeJeu.ps1': b'x'}), p + emballer(bon | {RACINE + 'ModeJeu.ps1': b'x'}), p),
        'contenus différents': ('1.2.3', avec(plus={RACINE + 'Licences.txt': b'y'}), p + paquet, p),
    }
    for quoi, sur in [('runtime manquant', b'VCRUNTIME140.dll'), ('une adresse', b'quelqu.un@' b'gmail.com'), ('une adresse en UTF-16', ('quelqu.un@' 'gmail.com').encode('utf-16-le'))]:
        f = bon | {LANCEUR + 'Barre.exe': p + sur}
        refuses[quoi] = ('1.2.3', emballer(f | {PASSERELLE: p}), p + emballer(f), p)
    for quoi, cas in refuses.items():
        try:
            tout(*cas)
        except Refus as e:
            print(f'  refusé, {quoi} : {e}')
        else:
            sys.exit(f'ESSAI RATÉ : « {quoi} » est passé')
    print(f'Contrôle essayé : 1 bon accepté, {len(refuses)} mauvais refusés.')


if __name__ == '__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    if sys.argv[1:] == ['--essai']:
        essai()
    elif len(sys.argv) == 5:
        try:
            n = tout(sys.argv[1], *(open(x, 'rb').read() for x in sys.argv[2:]))
        except Refus as e:
            print(f'::error::{e}' if os.environ.get('GITHUB_ACTIONS') else f'REFUSÉ : {e}')
            sys.exit(1)
        print(f"Le ZIP et l'installateur portent les mêmes {n} fichiers, en version {sys.argv[1]}.")
    else:
        sys.exit(__doc__)
