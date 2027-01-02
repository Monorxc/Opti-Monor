"""Lit les deux fichiers d'une version avant de les publier. N'ouvre aucun programme, ne change rien.
    python Rust/paquet/verifier.py <version> <ZIP> <installateur> <OptiMonorRust.exe>
    python Rust/paquet/verifier.py --sources <programme>...   refuse un programme plus vieux que ses sources (avant d'emballer)
    python Rust/paquet/verifier.py --essai        essaie ce contrôle lui-même, sur de faux fichiers
Rend 1 au moindre doute, avec la raison."""
import io, os, re, struct, sys, tempfile, zipfile, zlib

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
# Par ces variables, les essais jouent un refus ou une panne : un programme qui les lit est une version d'essai.
ESSAIS = re.compile(rb'OPTI_ESSAI_[A-Z_]{0,16}|OPTI_DEPART_PANNE')
# Les seules de la version donnée, dans OptiMonorRust.exe : lues avec « --a-blanc » seulement, où rien ne change sur le PC.
A_BLANC = (b'OPTI_ESSAI_ANCIEN', b'OPTI_ESSAI_DOSSIER', b'OPTI_ESSAI_FICHIER', b'OPTI_ESSAI_SANS_BARRE')
# Sans cela, la barre ou « Depart.exe » est d'avant le veilleur : l'ouverture de Windows sans l'Explorateur n'aurait pas de filet.
VEILLEUR = b'--veiller-l-ouverture'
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
        if n.endswith(('.exe', '.dll')):
            for s in (o, simple):  # tel quel, puis écrit en UTF-16
                for m in ESSAIS.finditer(s):
                    verifier(n == PROGRAMME and s.startswith(A_BLANC, m.start()), f"{nom} : {n} est une version d'essai ({m.group().decode()})")
        for m in MOTS:
            verifier(m not in o.lower() and m not in simple.lower(), f'{nom} : {n} contient « {m.decode()} »')
        # Le dossier de la personne qui fabrique. Sur GitHub, il n'y en a pas ; ailleurs, le programme ne se publie pas.
        perso = {m.lower() for m in DOSSIER.findall(o) + DOSSIER.findall(simple)} - NEUTRES
        if perso and n.endswith(('.exe', '.dll')):
            if os.environ.get('GITHUB_ACTIONS'):
                raise Refus(f"{nom} : {n} contient le dossier d'une personne")
            print(f"  à savoir : {n} contient le dossier d'une personne. Fabriqué ici, il ne se publie pas.")
    for n in ('Barre.exe', 'Depart.exe'):
        verifier(VEILLEUR in f[LANCEUR + n], f"{nom} : {n} ne sait pas veiller sur l'ouverture de Windows ({VEILLEUR.decode()}) : il est trop vieux")


def a_jour(programmes):
    """Aucun programme n'est plus vieux que ce dont Cargo l'a fait : la liste est dans son fichier « .d », à côté de lui."""
    for p in programmes:
        nom = os.path.basename(p)
        try:
            fait = os.path.getmtime(p)
            with open(os.path.splitext(p)[0] + '.d', encoding='utf-8') as d:
                # « programme: source source... », une espace dans un chemin étant écrite « \\ ».
                sources = [x.replace('\\ ', ' ') for x in re.split(r'(?<!\\) ', d.readline().partition(': ')[2].strip()) if x]
            verifier(sources, f"{nom} : sa liste de sources est vide")
            # Ses réglages de compilation aussi, que Cargo n'écrit pas dans sa liste : le programme est dans « <son dossier>/target/release ».
            chez = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(p))))
            config = os.path.join(chez, '.cargo', 'config.toml')
            sources += [os.path.join(chez, 'Cargo.toml'), os.path.join(chez, 'Cargo.lock')] + ([config] if os.path.exists(config) else [])
            for s in sources:
                # Un dossier entier compte avec tout ce qu'il contient.
                for x in [s, *(os.path.join(a, b) for a, dossiers, fichiers in os.walk(s) for b in dossiers + fichiers)]:
                    verifier(os.path.getmtime(x) <= fait, f"{nom} est plus vieux que {x} : recompile-le")
        except OSError as e:
            raise Refus(f"{nom} : impossible de savoir s'il est à jour ({e})")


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
    barre, depart = LANCEUR + 'Barre.exe', LANCEUR + 'Depart.exe'
    bon[barre] = bon[depart] = p + VEILLEUR
    avec = lambda **c: emballer(bon | {PASSERELLE: p} | c.get('plus', {}))
    sans = lambda n: emballer({k: v for k, v in (bon | {PASSERELLE: p}).items() if k != n})
    paquet = emballer(bon)
    assert tout('1.2.3', avec(), p + paquet, p) == len(bon)

    def avec_dans(n, o):
        """La même version, où un programme est remplacé dans les deux fichiers."""
        f = bon | {n: o}
        q = f[PROGRAMME]
        return '1.2.3', emballer(f | {PASSERELLE: q}), q + emballer(f), q

    dans_le_programme = lambda s: p[:6000] + s + p[6000 + len(s):]  # rien à sa suite : c'est OptiMonorRust.exe
    assert tout(*avec_dans(PROGRAMME, dans_le_programme(b''.join(A_BLANC)))) == len(bon)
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
        refuses[quoi] = avec_dans(barre, bon[barre] + sur)
    refuses |= {
        "un programme d'essai": avec_dans(LANCEUR + 'Taches.exe', p + b'OPTI_ESSAI_JONCTIONS'),
        "l'application d'essai": avec_dans(PROGRAMME, dans_le_programme(b'OPTI_ESSAI_REFUS')),
        "une variable à blanc, ailleurs que dans l'application": avec_dans(barre, bon[barre] + A_BLANC[1]),
        'les pannes du départ': avec_dans(depart, bon[depart] + b'OPTI_DEPART_PANNE'),
        'un essai en UTF-16': avec_dans(LANCEUR + 'Musique.exe', p + 'OPTI_ESSAI_ICI'.encode('utf-16-le')),
        'une barre sans veilleur': avec_dans(barre, p),
        'un départ sans veilleur': avec_dans(depart, p),
    }
    for quoi, cas in refuses.items():
        try:
            tout(*cas)
        except Refus as e:
            print(f'  refusé, {quoi} : {e}')
        else:
            sys.exit(f'ESSAI RATÉ : « {quoi} » est passé')
    print(f'Contrôle essayé : 2 bons acceptés, {len(refuses)} mauvais refusés.')
    essai_des_sources()


def essai_des_sources():
    with tempfile.TemporaryDirectory() as t:
        dans = os.path.join(t, 'un dossier')
        sortie = os.path.join(dans, 'target', 'release')
        for x in (sortie, os.path.join(dans, 'images'), os.path.join(dans, '.cargo')):
            os.makedirs(x)
        exe, code, image = os.path.join(sortie, 'Essai.exe'), os.path.join(dans, 'main.rs'), os.path.join(dans, 'images', 'a.ico')
        reglages = [os.path.join(dans, x) for x in ('Cargo.toml', 'Cargo.lock', os.path.join('.cargo', 'config.toml'))]
        for x in (exe, code, image, *reglages):
            open(x, 'wb').close()

        def dater(**quand):
            for x, q in {exe: 2000, code: 1000, image: 1000, os.path.dirname(image): 1000, **dict.fromkeys(reglages, 1000), **{{'code': code, 'image': image}[k]: v for k, v in quand.items()}}.items():
                os.utime(x, (q, q))

        def noter(*sources):
            with open(os.path.join(sortie, 'Essai.d'), 'w', encoding='utf-8') as d:
                d.write(' '.join(x.replace(' ', '\\ ') for x in (exe + ':', *sources)) + '\n')

        def refuse(quoi):
            try:
                a_jour([exe])
            except Refus as e:
                print(f'  refusé, {quoi} : {e}')
            else:
                sys.exit(f'ESSAI RATÉ : « {quoi} » est passé')

        noter(code, os.path.dirname(image))
        dater()
        a_jour([exe])
        dater(code=3000)
        refuse('une source changée depuis')
        dater(image=3000)
        refuse("un fichier changé depuis, dans un dossier")
        for x in reglages:
            dater()
            os.utime(x, (3000, 3000))
            refuse(f'{os.path.basename(x)} changé depuis')
        dater()
        os.remove(reglages[2])
        a_jour([exe])  # sans « config.toml », rien à comparer
        os.remove(reglages[1])
        refuse('plus de Cargo.lock')
        open(reglages[1], 'wb').close()
        os.utime(reglages[1], (1000, 1000))
        noter(code, os.path.join(dans, 'parti.rs'))
        refuse('une source disparue')
        noter()
        refuse('une liste vide')
        os.remove(os.path.join(sortie, 'Essai.d'))
        refuse('aucune liste')
    print('Sources essayées : 1 programme à jour accepté, 9 mauvais refusés.')


if __name__ == '__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    if sys.argv[1:] == ['--essai']:
        essai()
    elif sys.argv[1:2] == ['--sources'] and sys.argv[2:]:
        try:
            a_jour(sys.argv[2:])
        except Refus as e:
            print(f'::error::{e}' if os.environ.get('GITHUB_ACTIONS') else f'REFUSÉ : {e}')
            sys.exit(1)
    elif len(sys.argv) == 5:
        try:
            n = tout(sys.argv[1], *(open(x, 'rb').read() for x in sys.argv[2:]))
        except Refus as e:
            print(f'::error::{e}' if os.environ.get('GITHUB_ACTIONS') else f'REFUSÉ : {e}')
            sys.exit(1)
        print(f"Le ZIP et l'installateur portent les mêmes {n} fichiers, en version {sys.argv[1]}.")
    else:
        sys.exit(__doc__)
