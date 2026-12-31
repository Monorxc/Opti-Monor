"""Les cartes devant une fausse base, sur un bureau invisible. `lancer` crée le bureau ; le reste tourne dessus."""
import ctypes as C, ctypes.wintypes as W, os, shutil, sqlite3, struct, subprocess as S, sys, time, zlib
ICI = os.path.dirname(os.path.abspath(__file__)); D = os.path.join(ICI, 'd'); JOURNAL = os.path.join(ICI, 'journal.txt')
BARRE = os.environ.get('BARRE_ESSAI') or os.path.join(ICI, '..', '..', 'pub', 'notifications', 'Rust', 'barre', 'target', 'scenario', 'essai', 'Barre.exe')
u = C.WinDLL('user32', use_last_error=True); k = C.WinDLL('kernel32', use_last_error=True); H = C.c_void_p
u.CreateDesktopW.restype = H; u.CreateDesktopW.argtypes = [W.LPCWSTR, H, H, W.DWORD, W.DWORD, H]
u.FindWindowExW.restype = H; u.FindWindowExW.argtypes = [H, H, W.LPCWSTR, W.LPCWSTR]
u.PostMessageW.argtypes = [H, W.UINT, C.c_size_t, C.c_ssize_t]; u.GetWindowRect.argtypes = [H, H]; u.IsWindowVisible.argtypes = [H]; u.GetForegroundWindow.restype = H


def dire(*a): open(JOURNAL, 'a', encoding='utf8').write(' '.join(map(str, a)) + '\n')


class SI(C.Structure): _fields_ = [('cb', W.DWORD), ('r', H), ('desk', W.LPWSTR), ('t', H), ('x', W.DWORD * 7), ('f', W.DWORD), ('sw', W.WORD), ('n', W.WORD), ('r2', H), ('h', H * 3)]
class PI(C.Structure): _fields_ = [('p', H), ('t', H), ('pid', W.DWORD), ('tid', W.DWORD)]


def lancer(quoi):
    if os.path.exists(JOURNAL): os.remove(JOURNAL)
    nom = 'EssaiCartes%d' % os.getpid(); u.CreateDesktopW(nom, None, None, 0, 0x10000000, None)
    s = SI(desk=nom); s.cb = C.sizeof(SI); q = PI(); c = C.create_unicode_buffer(S.list2cmdline([sys.executable, __file__] + quoi))
    k.CreateProcessW.argtypes = [H] * 4 + [W.BOOL, W.DWORD] + [H] * 4
    if not k.CreateProcessW(None, c, None, None, False, 0x08000000, None, None, C.byref(s), C.byref(q)): sys.exit('raté %d' % C.get_last_error())
    k.WaitForSingleObject.argtypes = [H, W.DWORD]; k.WaitForSingleObject(q.p, 240000); print(open(JOURNAL, encoding='utf8').read())


def png(ou, l, h, point):
    r = b''.join(b'\0' + b''.join(bytes(point(x, y)) for x in range(l)) for y in range(h)); b = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(ou, 'wb').write(b'\x89PNG\r\n\x1a\n' + b(b'IHDR', struct.pack('>IIBBBBB', l, h, 8, 2, 0, 0, 0)) + b(b'IDAT', zlib.compress(r)) + b(b'IEND', b''))


def bmp_en_png(n):
    a = os.path.join(D, n + '.bmp'); o = open(a, 'rb').read(); l, h = struct.unpack_from('<ii', o, 18); h = abs(h); p = o[54:]
    r = bytearray(l * h * 3); r[0::3], r[1::3], r[2::3] = p[2::4], p[1::4], p[0::4]; b = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    open(os.path.join(ICI, n + '.png'), 'wb').write(b'\x89PNG\r\n\x1a\n' + b(b'IHDR', struct.pack('>IIBBBBB', l, h, 8, 2, 0, 0, 0)) + b(b'IDAT', zlib.compress(b''.join(b'\0' + bytes(r[y * l * 3:(y + 1) * l * 3]) for y in range(h)), 6)) + b(b'IEND', b'')); os.remove(a)


class Base:
    def __init__(s):
        s.ou = os.path.join(D, 'base.db'); s.c = sqlite3.connect(s.ou, isolation_level=None); s.n = 100
        for x in ('PRAGMA journal_mode=WAL', 'CREATE TABLE NotificationHandler(RecordId INTEGER PRIMARY KEY, PrimaryId TEXT)', 'CREATE TABLE Notification("Order" INTEGER PRIMARY KEY, Id INTEGER, HandlerId INTEGER, Type TEXT, Payload BLOB, Tag TEXT, "Group" TEXT, ExpiryTime INT64, ArrivalTime INT64)',
                  'CREATE TABLE TransientTable(NotificationId INTEGER, SuppressPopup BOOLEAN DEFAULT \'FALSE\')', 'CREATE TABLE NotificationData(NotificationId INTEGER, Key TEXT, Value TEXT)'): s.c.execute(x)
    def mettre(s, de, xml, marque='', il_y_a=0):
        r = s.c.execute('SELECT RecordId FROM NotificationHandler WHERE PrimaryId=?', (de,)).fetchone(); r = r[0] if r else s.c.execute('INSERT INTO NotificationHandler(PrimaryId) VALUES(?)', (de,)).lastrowid
        s.n += 1; t = int((time.time() - il_y_a + 11644473600) * 1e7)
        s.c.execute('INSERT INTO Notification(Id,HandlerId,Type,Payload,Tag,"Group",ExpiryTime,ArrivalTime) VALUES(?,?,?,?,?,?,?,?)', (s.n, r, 'toast', xml.encode(), marque, '', t + 10**13, t)); return s.n
    def retirer(s, n): s.c.execute('DELETE FROM Notification WHERE Id=?', (n,))


def ordre(*m):
    f = os.path.join(D, 'ordre.txt'); open(f + '~', 'w', encoding='utf8').write(' '.join(m)); os.replace(f + '~', f); t = time.time()
    while os.path.exists(f) and time.time() - t < 8: time.sleep(.02)
    if os.path.exists(f): dire('ECHEC  pas de réponse à', m)
def photo(n):
    ordre('photo', n); f = os.path.join(D, n + '.bmp'); t = time.time(); v = -1
    while time.time() - t < 15 and not (os.path.exists(f) and os.path.getsize(f) == v): v = os.path.getsize(f) if os.path.exists(f) else -1; time.sleep(.08)
    bmp_en_png(n)
def faits():
    f = os.path.join(D, 'scenario.txt'); n = os.path.getsize(f) if os.path.exists(f) else 0; ordre('faits'); time.sleep(.1); return open(f, encoding='utf8').read()[n:].strip()
def fen(titre):
    f = None
    while True:
        f = u.FindWindowExW(None, f, None, titre)
        if not f: return None
        if u.IsWindowVisible(f): return f
def ecart():
    """Du bas de l'écran à la première carte : la barre de Windows, quand elle est là, la remonte."""
    ordre('ou'); time.sleep(.1); return float(open(os.path.join(D, 'scenario.txt'), encoding='utf8').read().strip().splitlines()[-1].rstrip(']').split('écart ')[1])
CARTE, LISTE = 'Barre Opti Monor - notification', 'Barre Opti Monor - liste des notifications'


def dedans(langue='fr'):
    global D
    D = os.path.join(ICI, 'd-' + langue); shutil.rmtree(D, ignore_errors=True); os.makedirs(D, exist_ok=True); b = Base(); ratés = [0]
    def verifier(ok, quoi, vu=''): dire('OK    ' if ok else 'ECHEC ', quoi, f'[{vu}]'); ratés[0] += not ok
    rond = os.path.join(D, 'rond.png'); png(rond, 96, 96, lambda x, y: (240 - y, 150 + x // 3, 90 + y))
    large = os.path.join(D, 'large.png'); png(large, 364, 180, lambda x, y: (60 + x // 3, 140 + y // 3, 230 - x // 4) if (x - 260) ** 2 + (y - 70) ** 2 > 900 else (255, 226, 150))
    t = lambda *l, a='', plus='', **q: f'<toast {a}><visual><binding template="ToastGeneric">' + ''.join(f'<text>{x}</text>' for x in l) + plus + '</binding></visual>' + q.get('fin', '') + '</toast>'
    PAINT, CALC, MAIL = 'Microsoft.Paint_8wekyb3d8bbwe!App', 'Microsoft.WindowsCalculator_8wekyb3d8bbwe!App', 'Microsoft.WindowsStore_8wekyb3d8bbwe!App'
    b.mettre(MAIL, t('Vieille', 'Elle était là avant'), il_y_a=90000); b.mettre(CALC, t('Le compte est bon', 'Tout est rangé'), il_y_a=4000)
    e = dict(os.environ, OPTI_FAUSSE_BASE=b.ou); p = S.Popen([BARRE, '--cartes', '--langue', langue, '--donnees', D, *([] if os.environ.get('GITHUB_ACTIONS') else sys.argv[2:])], env=e, cwd=D)
    try:
        time.sleep(4); verifier(p.poll() is None, 'la barre est ouverte', p.poll()); verifier(not fen(CARTE), 'les anciennes ne sont pas montrées')
        a = u.GetForegroundWindow()
        b.mettre(PAINT, t('Marie Dupont', 'Tu viens ce soir ? On part vers huit heures.', plus=f'<image placement="appLogoOverride" hint-crop="circle" src="{rond}"/>')); ordre('lire'); time.sleep(.9)
        verifier(fen(CARTE), 'une carte arrive'); photo('1-une-claire'); verifier(u.GetForegroundWindow() == a, 'elle ne prend pas le clavier'); dire('   ', faits())
        n2 = b.mettre(MAIL, t('Mise à jour terminée', 'Trois applications sont à jour.'), 'm'); b.mettre(CALC, t('Photo du jour', 'Une image avec sa notification', plus=f'<image src="file:///{large}"/>', a='duration="long"')); ordre('lire'); time.sleep(1); photo('2-plusieurs')
        ordre('fond', '3'); time.sleep(.8); photo('3-plusieurs-sombre'); ordre('fond', '2'); time.sleep(.8); photo('4-plusieurs-blanc')
        # La souris sur la carte du bas, puis sa croix.
        f = fen(CARTE); r = W.RECT(); u.GetWindowRect(f, C.byref(r)); dire('    fenêtre', r.left, r.top, r.right, r.bottom); k_ = u.GetDpiForWindow(H(f)) / 96; bas = r.bottom - r.top
        ou = lambda x, y: int(x) & 0xffff | int(y) << 16
        X, Y = (r.right - r.left) - 12 * k_ - 21 * k_, bas - ecart() - 24 * k_
        u.PostMessageW(f, 0x200, 0, ou(X - 100, Y)); time.sleep(.05); photo('5-sous-la-souris')
        # Le même message, mis à jour : la carte change, et n'arrive pas une deuxième fois.
        b.retirer(n2); b.mettre(MAIL, t('Mise à jour en cours', 'Quatre applications.'), 'm'); ordre('lire'); time.sleep(.6); ordre('fond', '1'); time.sleep(.6); photo('6-changee')
        ordre('liste'); time.sleep(.9); verifier(fen(LISTE), 'la liste est ouverte'); photo('7-liste'); ordre('fond', '3'); time.sleep(.8); photo('8-liste-sombre')
        l = fen(LISTE); [u.PostMessageW(l, 0x100, x, 0) for x in (0x28, 0x28)]; time.sleep(.3); photo('9-liste-clavier'); u.PostMessageW(l, 0x100, 0x2e, 0); time.sleep(.6); photo('9b-une-de-moins')
        u.PostMessageW(l, 0x100, 0x1b, 0); time.sleep(.8); verifier(not fen(LISTE), 'Échap la ferme')
        ordre('fond', '1'); time.sleep(.5); open(os.path.join(D, 'calme'), 'w').close(); b.mettre(PAINT, t('Pendant le calme', 'Elle attend dans la liste')); ordre('lire'); time.sleep(.8); verifier(not fen(CARTE), '« Ne pas déranger » : pas de carte'); ordre('liste'); time.sleep(.9); photo('10-liste-calme')
        l = fen(LISTE); os.remove(os.path.join(D, 'calme')); r2 = W.RECT(); u.GetWindowRect(l, C.byref(r2)); ordre('liste'); time.sleep(.7)
        ordre('jeu', 'oui'); b.mettre(PAINT, t('Pendant un jeu', 'Elle attend')); ordre('lire'); time.sleep(.6); verifier(not fen(CARTE), 'devant un jeu : pas de carte'); ordre('jeu', 'non'); time.sleep(.5); verifier(not fen(CARTE), 'et rien après')
        dire('   ', faits())
        b.mettre(PAINT, t('Courte', 'Cinq secondes')); ordre('lire'); time.sleep(3); la = bool(fen(CARTE)); time.sleep(4); verifier(la and not fen(CARTE), 'elle part toute seule', la)
        b.mettre(PAINT, t('Rappel', 'Elle attend', a='scenario="reminder"', fin='<actions><action content="Fermer" activationType="system" arguments="dismiss"/></actions>')); ordre('lire'); time.sleep(9); f = fen(CARTE); verifier(f, 'un rappel reste')
        photo('11-rappel')
        if f:
            u.GetWindowRect(f, C.byref(r)); u.PostMessageW(f, 0x208, 0, ou(200 * k_, r.bottom - r.top - ecart() - 54 * k_)); time.sleep(.8); verifier(not fen(CARTE), 'le clic du milieu la ferme')
        for i in range(5): b.mettre(PAINT, t(f'Numéro {i + 1}', 'Plusieurs à la fois'))
        ordre('lire'); time.sleep(1); photo('12-cinq-d-un-coup'); time.sleep(1.5); photo('12b-apres')
        f = fen(CARTE); u.GetWindowRect(f, C.byref(r)); faits(); u.PostMessageW(f, 0x202, 0, ou(200 * k_, r.bottom - r.top - ecart() - 9 * k_)); time.sleep(2); dire('    un clic :', faits())
        for i in range(12): b.mettre([PAINT, CALC, MAIL][i % 3], t(f'Pour la liste {i + 1}', 'Un texte', 'Un autre texte un peu plus long, qui passe à la ligne'), il_y_a=60 * i)
        ordre('lire'); time.sleep(.5); ordre('liste'); time.sleep(1); l = fen(LISTE); photo('13-longue-liste'); [u.PostMessageW(l, 0x20a, -120 << 16 & 0xffffffff, 0) for _ in range(4)]; time.sleep(.4); photo('14-defilee')
        dire('    journal :', open(os.path.join(D, 'barre.log'), encoding='utf8').read() if os.path.exists(os.path.join(D, 'barre.log')) else 'vide')
        time.sleep(.2); l = fen(LISTE); l and u.PostMessageW(l, 0x100, 0x1b, 0); time.sleep(6)
        ordre('fond', '1'); b.mettre(PAINT, t('Camille Bernard', 'Un message bien plus long que les autres, avec des phrases qui se suivent, pour voir où la carte le coupe. ' * 4, plus=f'<text placement="attribution">par Exemple</text><image placement="appLogoOverride" hint-crop="circle" src="{rond}"/>')); ordre('lire'); time.sleep(1); photo('15-texte-long')
        b.mettre(MAIL, t('Réunion à 15 h', 'Salle bleue, avec toute l\'équipe', a='scenario="reminder"', fin='<actions><action content="Rejoindre" activationType="protocol" arguments="https://exemple.fr/"/><action content="" activationType="system" arguments="dismiss"/></actions>')); ordre('lire'); time.sleep(1); photo('16-boutons')
        f = fen(CARTE); u.GetWindowRect(f, C.byref(r)); H_, L_ = r.bottom - r.top - ecart(), r.right - r.left; faits(); u.PostMessageW(f, 0x200, 0, ou(L_ - 280 * k_, H_ - 19 * k_)); time.sleep(.2); ordre('fond', '3'); time.sleep(.8); photo('17-boutons-sombre'); u.PostMessageW(f, 0x202, 0, ou(L_ - 280 * k_, H_ - 19 * k_)); time.sleep(.6); x = faits(); verifier('https://exemple.fr/' in x, 'le bouton ouvre son adresse', x)
    except Exception as x:
        import traceback; dire('ECHEC ', traceback.format_exc())
    finally:
        p.kill(); p.wait()
    dire('ratés', ratés[0])


def alarme():
    """Une sonnerie qui recommence ne sonne jamais sans sa carte."""
    global D
    D = os.path.join(ICI, 'd-alarme'); shutil.rmtree(D, ignore_errors=True); os.makedirs(D, exist_ok=True); b = Base()
    def verifier(ok, quoi, vu=''): dire('OK    ' if ok else 'ECHEC ', quoi, f'[{vu}]')
    A, B = 'Microsoft.WindowsAlarms_8wekyb3d8bbwe!App', 'Microsoft.Paint_8wekyb3d8bbwe!App'
    def toast(x, a='', fin=''): return f'<toast {a}><visual><binding template="ToastGeneric"><text>{x}</text><text>Un texte</text></binding></visual>{fin}</toast>'
    def alarme_(x): return toast(x, 'scenario="alarm"', '<audio src="ms-winsoundevent:Notification.Looping.Alarm2" loop="true"/><actions><action content="Fermer" activationType="system" arguments="dismiss"/></actions>')
    b.mettre(B, toast('Vieille'), il_y_a=9000)
    p = S.Popen([BARRE, '--cartes', '--langue', 'fr', '--donnees', D], env=dict(os.environ, OPTI_FAUSSE_BASE=b.ou), cwd=D)
    try:
        time.sleep(4); faits(); b.mettre(A, alarme_('Alarme')); ordre('lire'); time.sleep(1); x = faits(); verifier(fen(CARTE) and 'sans fin' in x, 'une alarme sonne tant que sa carte est là', x)
        f = fen(CARTE); r = W.RECT(); u.GetWindowRect(f, C.byref(r)); k_ = u.GetDpiForWindow(H(f)) / 96; u.PostMessageW(f, 0x208, 0, int(200 * k_) | int(r.bottom - r.top - ecart() - 54 * k_) << 16); time.sleep(1); x = faits(); verifier(not fen(CARTE) and 'silence' in x, 'sa carte fermée, elle se tait', x)
        ordre('liste'); time.sleep(1); verifier(fen(LISTE), 'la liste est ouverte'); faits(); b.mettre(A, alarme_('Deuxième')); ordre('lire'); time.sleep(1); x = faits(); verifier('son ' in x and ('sans fin' not in x or 'silence' in x), 'liste ouverte, sans carte : elle sonne une fois', x)
        u.PostMessageW(fen(LISTE), 0x100, 0x1b, 0); time.sleep(1); faits()
        # Poussée dehors par d'autres alarmes, puis par la même place : tant qu'une carte sonne, le bruit reste ; sinon il s'arrête.
        b.mettre(A, alarme_('Troisième')); ordre('lire'); time.sleep(.8); x = faits()
        for i in range(6): b.mettre(B, toast(f'Autre {i}', 'scenario="reminder"', '<actions><action content="Fermer" activationType="system" arguments="dismiss"/></actions>'))
        ordre('lire'); time.sleep(1.5); y = faits(); verifier('sans fin' in x and 'silence' in y, "poussée dehors par d'autres cartes, elle se tait", (x, y))
    except Exception: import traceback; dire('ECHEC ', traceback.format_exc())
    finally: p.kill(); p.wait()

if __name__ == '__main__':
    if sys.argv[1] == 'lancer': lancer(['dedans'] + sys.argv[2:])
    elif sys.argv[1] == 'alarme': lancer(['dedans-alarme'])
    elif sys.argv[1] == 'dedans-alarme': alarme()
    else: dedans()
