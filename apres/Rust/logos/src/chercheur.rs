//! La recherche d'Opti Monor à la place de celle de Windows. Rien ne reste ouvert pour elle : un raccourci, et de quoi savoir que le menu Démarrer est devant.
//! Taper dans le menu Démarrer ouvre alors la fenêtre de recherche, avec ce qui est déjà écrit.
//! Le clavier n'est jamais surveillé : les lettres sont de simples raccourcis de Windows, posés seulement pendant que ce menu est devant, et rendus juste après.
use crate::demarrer;
use crate::registre::Cle;
use crate::systeme::{self, Reveil};
use crate::win::{self, h, n, Fen};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Choisi dans l'application.
pub static VOULU: AtomicBool = AtomicBool::new(false);
pub static CHANGE: Reveil = Reveil::neuf();
static FENETRE: AtomicIsize = AtomicIsize::new(0);

/// La fenêtre de recherche est prête : elle donne son numéro.
const VOILA: u32 = 0x8004;
const REGARDER: usize = 1;
const FERMER: usize = 2;
const INSISTER: usize = 3;
const DEMARRER: &str = "startmenuexperiencehost.exe";
/// Le raccourci qui marche sur ce PC, lu par l'application.
const NOTE: &str = "recherche-touche.txt";
/// Le premier que Windows accepte. Tant que sa recherche est là, il garde Windows + S pour lui.
const RACCOURCIS: [(HOT_KEY_MODIFIERS, char, &str); 3] = [(MOD_WIN, 'S', "Windows + S"), (HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_ALT.0), 'S', "Windows + Alt + S"), (HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_ALT.0), 'F', "Windows + Alt + F")];
const RACCOURCI: i32 = 1;
const LETTRES: i32 = 100;
/// Ces touches n'ont de sens qu'une fois une lettre écrite : avant, elles sont au menu Démarrer.
const SUITE: [VIRTUAL_KEY; 3] = [VK_SPACE, VK_BACK, VK_RETURN];
/// Jamais plus longtemps : si la fenêtre ne vient pas, le clavier est rendu.
const PATIENCE: Duration = Duration::from_millis(1800);
/// Windows ne rouvre plus sa recherche. Si autre chose le fait, elle est refermée, mais pas sans fin.
const FERMETURES: u32 = 3;

/// Les touches qui écrivent quelque chose : lettres, chiffres, pavé numérique, ponctuation.
fn touches() -> impl Iterator<Item = u16> {
    (0x30..=0x39).chain(0x41..=0x5A).chain(0x60..=0x6F).chain(0xBA..=0xC0).chain(0xDB..=0xDF).chain([0xE2])
}
/// Ce que chaque raccourci a pour numéro : le même pour le poser et le rendre.
fn numero(touche: u16, maj: bool) -> i32 {
    LETTRES + touche as i32 * 2 + maj as i32
}

/// Écrit pendant que la fenêtre s'ouvre.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Frappe {
    Lettre(u16),
    Touche(u16),
}
/// Les raccourcis de Windows. Les essais ont les leurs : un vrai prendrait les touches de la personne qui se sert du PC.
#[derive(Clone, Copy)]
struct Clavier {
    poser: fn(Fen, i32, HOT_KEY_MODIFIERS, u16) -> bool,
    rendre: fn(Fen, i32),
    /// La lettre de cette touche, selon la langue du clavier.
    ecrire: fn(u16, bool) -> Option<u16>,
}
const WINDOWS: Clavier = Clavier {
    poser: |f, id, avec, touche| unsafe { RegisterHotKey(Some(h(f)), id, avec, touche as u32) }.is_ok(),
    rendre: |f, id| unsafe { _ = UnregisterHotKey(Some(h(f)), id) },
    ecrire,
};
fn ecrire(touche: u16, maj: bool) -> Option<u16> {
    unsafe {
        let langue = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None));
        let mut etat = [0u8; 256];
        etat[VK_SHIFT.0 as usize] = if maj { 0x80 } else { 0 };
        etat[VK_CAPITAL.0 as usize] = (GetKeyState(VK_CAPITAL.0 as i32) & 1) as u8;
        let mut lu = [0u16; 8];
        // Sans rien changer à l'état du clavier : un accent en attente n'est pas à nous.
        const SANS_TOUCHER: u32 = 4;
        let code = MapVirtualKeyExW(touche as u32, MAPVK_VK_TO_VSC, Some(langue));
        (ToUnicodeEx(touche as u32, code, &etat, &mut lu, SANS_TOUCHER, Some(langue)) == 1 && lu[0] >= 0x20).then_some(lu[0])
    }
}

struct Ecoute {
    fen: Fen,
    clavier: Clavier,
    donnees: PathBuf,
    /// Les lettres sont à nous en ce moment, avec les touches de la suite.
    lettres: bool,
    suite: bool,
    saisi: Vec<Frappe>,
    /// La fenêtre de recherche a été demandée.
    attend: Option<Instant>,
    ouverte: Fen,
    /// Combien de fois la fenêtre de recherche a été remise devant.
    tours: u32,
    fermetures: u32,
}
impl Ecoute {
    fn prendre(&mut self, suite: bool) {
        if !self.lettres {
            self.lettres = true;
            for t in touches() {
                (self.clavier.poser)(self.fen, numero(t, false), HOT_KEY_MODIFIERS(0), t);
                (self.clavier.poser)(self.fen, numero(t, true), MOD_SHIFT, t);
            }
            unsafe { SetTimer(Some(h(self.fen)), REGARDER, 100, None) };
        }
        if suite && !self.suite {
            self.suite = true;
            for t in SUITE {
                (self.clavier.poser)(self.fen, numero(t.0, false), HOT_KEY_MODIFIERS(0), t.0);
            }
        }
    }
    fn rendre(&mut self) {
        if std::mem::take(&mut self.lettres) {
            for t in touches() {
                (self.clavier.rendre)(self.fen, numero(t, false));
                (self.clavier.rendre)(self.fen, numero(t, true));
            }
            unsafe { _ = KillTimer(Some(h(self.fen)), REGARDER) };
        }
        if std::mem::take(&mut self.suite) {
            SUITE.iter().for_each(|t| (self.clavier.rendre)(self.fen, numero(t.0, false)));
        }
    }
    /// Une autre fenêtre est devant.
    fn devant(&mut self, demarrer: bool) {
        if demarrer {
            self.prendre(false);
        } else if self.attend.is_none() {
            self.rendre();
        }
    }
    /// De temps en temps, tant que les lettres sont à nous : elles ne le restent jamais pour rien.
    fn regarder(&mut self, demarrer: bool) {
        if self.attend.is_some_and(|a| a.elapsed() > PATIENCE) {
            (self.attend, self.saisi) = (None, vec![]);
        }
        self.devant(demarrer);
    }
    /// Vrai : la fenêtre de recherche est à ouvrir.
    fn frapper(&mut self, touche: u16, maj: bool) -> bool {
        let f = match (self.clavier.ecrire)(touche, maj) {
            Some(c) if touche != VK_RETURN.0 && touche != VK_BACK.0 => Frappe::Lettre(c),
            _ if SUITE.iter().any(|s| s.0 == touche) => Frappe::Touche(touche),
            _ => return false,
        };
        if self.saisi.len() < 200 {
            self.saisi.push(f);
        }
        self.demander()
    }
    fn demander(&mut self) -> bool {
        self.prendre(true);
        self.attend.replace(self.attend.unwrap_or_else(Instant::now)).is_none()
    }
    /// La fenêtre est là : le clavier lui revient, avec ce qui a été écrit en l'attendant.
    fn accueillir(&mut self, f: Fen) -> Vec<Frappe> {
        (self.ouverte, self.attend, self.tours) = (f, None, 0);
        self.rendre();
        std::mem::take(&mut self.saisi)
    }
}

thread_local! { static ICI: RefCell<Option<Ecoute>> = const { RefCell::new(None) }; }
fn avec<T: Default>(f: impl FnOnce(&mut Ecoute) -> T) -> T {
    ICI.with(|e| e.try_borrow_mut().ok().and_then(|mut e| e.as_mut().map(f))).unwrap_or_default()
}

/// La politique officielle de Windows : sa recherche est coupée.
fn coupee() -> bool {
    Cle::ouvrir(HKEY_LOCAL_MACHINE, "SOFTWARE\\Policies\\Microsoft\\Windows\\Windows Search", false).and_then(|c| c.nombre("DisableSearch")) == Some(1)
}
fn nom_de(f: Fen) -> String {
    let mut n = 0;
    unsafe { GetWindowThreadProcessId(h(f), Some(&mut n)) };
    systeme::chemin_de(n).unwrap_or_default().rsplit('\\').next().unwrap_or_default().to_lowercase()
}
/// Le menu Démarrer est devant. Selon les versions, Windows y laisse le clavier à sa recherche : coupée, elle ne sert plus à rien d'autre.
fn est_demarrer(nom: &str, coupee: impl Fn() -> bool) -> bool {
    nom == DEMARRER || nom == "searchhost.exe" && coupee()
}
fn demarrer_devant() -> bool {
    est_demarrer(&nom_de(n(unsafe { GetForegroundWindow() })), coupee)
}
/// La version en Rust d'Opti Monor : c'est elle qui a la fenêtre de recherche. Posée à côté de la 1.11.x, elle laisse son chemin ; sinon elle est dans ce dossier-ci.
fn programme(donnees: &Path) -> Option<PathBuf> {
    let bon = |p: &PathBuf| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("OptiMonorRust.exe")) && p.is_file();
    let laisse = crate::base::lire_texte(&donnees.join("fenetre.txt"), 0).map(|t| PathBuf::from(t.trim()));
    laisse.filter(bon).or_else(|| donnees.parent()?.parent().map(|r| r.join("OptiMonorRust.exe")).filter(bon))
}
/// Mettre une fenêtre devant, avec le clavier. Windows ne le permet qu'au programme qui a reçu la dernière touche ; relâcher la lettre suffit à perdre ce droit.
fn mettre_devant(f: Fen) -> bool {
    let devant = || n(unsafe { GetForegroundWindow() }) == f;
    unsafe {
        let _ = SetForegroundWindow(h(f));
        if !devant() {
            // Un geste de souris vide, qui ne bouge et ne touche rien : le droit revient.
            SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(h(f));
        }
    }
    devant()
}
/// Dès la première lettre, ce programme passe devant avec une fenêtre d'un point, invisible : le menu Démarrer se ferme tout de suite, et la fenêtre de recherche n'a plus à lui prendre le clavier.
/// Posée sur le même écran que lui : la recherche s'ouvre là où est la fenêtre de devant.
fn s_avancer() {
    let fen = avec(|e| e.fen);
    unsafe {
        if let Some((e, _)) = win::ecran(win::moniteur(n(GetForegroundWindow()))) {
            let _ = SetWindowPos(h(fen), Some(HWND_TOPMOST), e.left, e.top, 1, 1, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    mettre_devant(fen);
}
fn se_retirer() {
    let fen = avec(|e| e.fen);
    if fen != 0 && win::visible(fen) {
        unsafe { _ = ShowWindow(h(fen), SW_HIDE) };
    }
}
/// Que faire de la fenêtre de recherche qui n'est toujours pas devant.
#[derive(Debug, PartialEq)]
enum Suite {
    Attendre,
    /// Le menu Démarrer est encore là : sa touche Échap le ferme.
    Echap,
    /// Une autre fenêtre a le clavier : sans lui, la recherche ne sert à rien et ne se fermerait jamais.
    Fermer,
    Finir,
}
fn suite(tour: u32, la: bool, demarrer: bool, personne: bool) -> Suite {
    const TOURS: u32 = 12;
    match tour {
        _ if !la => Suite::Finir,
        4 | 8 if demarrer => Suite::Echap,
        ..TOURS => Suite::Attendre,
        // Windows ne dit pas qui est devant : dans le doute, elle reste.
        _ if personne => Suite::Finir,
        _ => Suite::Fermer,
    }
}
/// Jusqu'à une demi-seconde, la fenêtre de recherche est remise devant.
fn insister() {
    let (fen, f, tour) = avec(|e| {
        e.tours += 1;
        (e.fen, e.ouverte, e.tours)
    });
    let la = win::existe(f) && !mettre_devant(f);
    match suite(tour, la, demarrer_devant(), unsafe { GetForegroundWindow() }.is_invalid()) {
        Suite::Attendre => return,
        Suite::Echap => {
            let echap = |dwFlags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_ESCAPE, dwFlags, ..Default::default() } } };
            unsafe { SendInput(&[echap(KEYBD_EVENT_FLAGS(0)), echap(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32) };
            return;
        }
        Suite::Fermer => win::envoyer(f, WM_CLOSE),
        Suite::Finir => {}
    }
    unsafe { _ = KillTimer(Some(h(fen)), INSISTER) };
    se_retirer();
}
fn ouvrir() {
    // Avant qu'il se referme : la fenêtre s'ouvrira là où il était.
    let menu = demarrer::place(unsafe { GetForegroundWindow() }, &avec(|e| e.donnees.clone())).map(|[g, h, d]| format!("{g},{h},{d}")).unwrap_or_default();
    s_avancer();
    let lance = avec(|e| programme(&e.donnees).map(|p| (p, e.fen, !e.saisi.is_empty()))).is_some_and(|(exe, fen, tape)| systeme::demarrer(&exe, &["--recherche", &fen.to_string(), if tape { "tape" } else { "vide" }, "--menu", &menu]));
    if !lance {
        // Le clavier est rendu tout de suite.
        avec(|e| {
            (e.attend, e.saisi) = (None, vec![]);
            e.rendre();
        });
        se_retirer();
    }
}
fn raccourci() {
    // Déjà ouverte : le même raccourci la ferme.
    let f = avec(|e| e.ouverte);
    if win::existe(f) && win::visible(f) {
        win::envoyer(f, WM_CLOSE);
    } else if avec(|e| e.attend.is_none() && e.demander()) {
        ouvrir();
    }
}
fn frappe(l: LPARAM) -> bool {
    let (maj, touche) = (l.0 as u32 & MOD_SHIFT.0 != 0, (l.0 as u32 >> 16) as u16);
    avec(|e| e.frapper(touche, maj))
}
fn accueillir(f: Fen) {
    let fen = avec(|e| e.fen);
    unsafe {
        // Nous sommes devant : c'est à nous de lui laisser la place.
        let mut n = 0;
        GetWindowThreadProcessId(h(f), Some(&mut n));
        let _ = AllowSetForegroundWindow(n);
        mettre_devant(f);
        // Ce qui est arrivé juste avant.
        let mut m = MSG::default();
        while PeekMessageW(&mut m, Some(h(fen)), WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool() {
            if m.wParam.0 as i32 >= LETTRES {
                frappe(m.lParam);
            }
        }
        for x in avec(|e| e.accueillir(f)) {
            let _ = match x {
                Frappe::Lettre(c) => PostMessageW(Some(h(f)), WM_CHAR, WPARAM(c as usize), LPARAM(1)),
                Frappe::Touche(t) => PostMessageW(Some(h(f)), WM_KEYDOWN, WPARAM(t as usize), LPARAM(1)),
            };
        }
        SetTimer(Some(h(fen)), INSISTER, 40, None);
    }
}
/// La recherche de Windows, restée ouverte ou rouverte alors qu'elle est coupée.
fn fermer_l_autre() {
    if avec(|e| e.fermetures) >= FERMETURES || !coupee() || nom_de(n(unsafe { GetForegroundWindow() })) == "searchhost.exe" {
        return;
    }
    let sienne = |c: &str| {
        let c = c.to_lowercase();
        c.contains("\\systemapps\\microsoftwindows.client.") && c.ends_with("\\searchhost.exe")
    };
    for p in systeme::tous_les_programmes().unwrap_or_default().into_iter().filter(|p| systeme::chemin_de(*p).is_some_and(|c| sienne(&c))) {
        if systeme::arreter(p) {
            avec(|e| e.fermetures += 1);
        }
    }
}

unsafe extern "system" fn repondre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_HOTKEY if w.0 as i32 == RACCOURCI => raccourci(),
        WM_HOTKEY => {
            if frappe(l) {
                ouvrir();
            }
        }
        VOILA => accueillir(w.0 as Fen),
        WM_TIMER if w.0 == REGARDER => {
            let d = demarrer_devant();
            // La fenêtre de recherche n'est pas venue à temps.
            if avec(|e| {
                e.regarder(d);
                e.attend.is_none()
            }) {
                se_retirer();
            }
        }
        WM_TIMER if w.0 == INSISTER => insister(),
        WM_TIMER if w.0 == FERMER => {
            SetTimer(Some(f), FERMER, 300_000, None);
            fermer_l_autre();
        }
        WM_CLOSE => PostQuitMessage(0),
        _ => return DefWindowProcW(f, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn change_devant(_: HWINEVENTHOOK, _: u32, f: HWND, _: i32, _: i32, _: u32, _: u32) {
    let nom = nom_de(n(f));
    let d = est_demarrer(&nom, coupee);
    avec(|e| e.devant(d));
    if nom == DEMARRER {
        demarrer::regarder(&avec(|e| e.donnees.clone()));
    }
}

/// Tant que c'est voulu. Sur son propre fil : même si l'Explorateur se bloque, les lettres sont rendues à temps.
pub fn tenir(donnees: &Path) {
    loop {
        if VOULU.load(Relaxed) {
            ecouter(donnees, WINDOWS);
        }
        if !VOULU.load(Relaxed) {
            CHANGE.attendre(Duration::from_secs(3600));
        } else {
            std::thread::sleep(Duration::from_secs(5)); // refusé par Windows : plus tard
        }
    }
}
/// Le choix vient de changer dans l'application.
pub fn changer(voulu: bool) {
    if VOULU.swap(voulu, Relaxed) != voulu {
        CHANGE.sonner();
        if !voulu {
            win::envoyer(FENETRE.load(Relaxed), WM_CLOSE);
        }
    }
}
fn ecouter(donnees: &Path, clavier: Clavier) {
    let Some(fen) = crate::barre::fenetre("OptiMonor.Recherche.Ecoute", "Opti Monor Recherche Ecoute", None, WS_EX_TOOLWINDOW | WS_EX_LAYERED, repondre) else { return };
    unsafe { _ = SetLayeredWindowAttributes(h(fen), COLORREF(0), 0, LWA_ALPHA) };
    FENETRE.store(fen, Relaxed);
    ICI.set(Some(Ecoute { fen, clavier, donnees: donnees.into(), lettres: false, suite: false, saisi: vec![], attend: None, ouverte: 0, tours: 0, fermetures: 0 }));
    let pris = RACCOURCIS.iter().find(|r| (clavier.poser)(fen, RACCOURCI, HOT_KEY_MODIFIERS(r.0 .0 | MOD_NOREPEAT.0), r.1 as u16));
    let _ = crate::base::poser(&donnees.join(NOTE), pris.map_or("", |r| r.2).as_bytes());
    unsafe {
        let oreille = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(change_devant), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        SetTimer(Some(h(fen)), FERMER, 4000, None);
        // Changé d'avis pendant la préparation.
        if VOULU.load(Relaxed) {
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        let _ = UnhookWinEvent(oreille);
        avec(|e| e.rendre());
        (clavier.rendre)(fen, RACCOURCI);
        let _ = std::fs::remove_file(donnees.join(NOTE));
        ICI.take();
        FENETRE.store(0, Relaxed);
        let _ = DestroyWindow(h(fen));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    thread_local! { static POSES: RefCell<Vec<i32>> = const { RefCell::new(vec![]) }; }
    /// Un clavier français de papier : aucun vrai raccourci n'est posé.
    const PAPIER: Clavier = Clavier {
        poser: |_, id, _, _| {
            POSES.with(|p| p.borrow_mut().push(id));
            true
        },
        rendre: |_, id| POSES.with(|p| p.borrow_mut().retain(|x| *x != id)),
        ecrire: |t, maj| match t {
            0x41..=0x5A => Some(t + if maj { 0 } else { 32 }),
            0x30..=0x39 if maj => Some(t),
            0x20 | 0x08 | 0x0D => Some(t),
            _ => None,
        },
    };
    fn neuve() -> Ecoute {
        POSES.with(|p| p.borrow_mut().clear());
        Ecoute { fen: 0, clavier: PAPIER, donnees: PathBuf::new(), lettres: false, suite: false, saisi: vec![], attend: None, ouverte: 0, tours: 0, fermetures: 0 }
    }
    fn poses() -> usize {
        POSES.with(|p| p.borrow().len())
    }
    #[test]
    fn numeros_differents() {
        let mut v: Vec<i32> = touches().chain(SUITE.map(|t| t.0)).flat_map(|t| [numero(t, false), numero(t, true)]).collect();
        let n = v.len();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), n);
        assert!(v[0] >= LETTRES && *v.last().unwrap() < 0xBFFF, "les seuls numéros permis à un programme");
    }
    #[test]
    fn taper_dans_demarrer() {
        let mut e = neuve();
        e.devant(true);
        let lettres = poses();
        assert!(lettres > 90 && !e.suite, "Entrée et Espace restent au menu Démarrer");
        assert!(!e.frapper(0xDB, false) && e.attend.is_none(), "une touche qui n'écrit rien n'ouvre rien");
        assert!(e.frapper(0x42, true), "la première lettre ouvre la recherche");
        assert_eq!(poses(), lettres + 3);
        assert!(!e.frapper(0x52, false) && !e.frapper(0x20, false) && !e.frapper(0x0D, false), "une seule fois");
        // La fenêtre se prépare : le menu Démarrer se ferme, mais les lettres sont encore pour elle.
        e.devant(false);
        assert_eq!(poses(), lettres + 3);
        use Frappe::*;
        assert_eq!(e.accueillir(7), [Lettre(b'B' as u16), Lettre(b'r' as u16), Lettre(32), Touche(13)]);
        assert_eq!((poses(), e.ouverte, e.attend), (0, 7, None));
    }
    #[test]
    fn clavier_toujours_rendu() {
        let mut e = neuve();
        e.devant(true);
        e.devant(false);
        assert_eq!(poses(), 0, "le menu Démarrer s'est refermé");
        // La fenêtre ne vient jamais.
        assert!(e.demander());
        e.regarder(false);
        assert!(poses() > 0, "elle a encore le temps");
        e.attend = Instant::now().checked_sub(PATIENCE * 2);
        e.regarder(false);
        assert_eq!((poses(), e.saisi.len(), e.lettres, e.suite), (0, 0, false, false));
    }
    #[test]
    fn toujours_devant() {
        let tout = |la, demarrer, personne| (1..=12).map(|t| suite(t, la, demarrer, personne)).collect::<Vec<_>>();
        use Suite::*;
        assert!(tout(false, true, false).iter().all(|s| *s == Finir), "elle est devant, ou déjà refermée");
        let v = tout(true, true, false);
        assert_eq!((v.iter().filter(|s| **s == Echap).count(), &v[11]), (2, &Fermer), "le menu Démarrer résiste");
        assert_eq!((tout(true, false, false).contains(&Echap), &tout(true, false, false)[11], &tout(true, false, true)[11]), (false, &Fermer, &Finir), "Échap ne va jamais ailleurs");
    }
    #[test]
    fn menu_reconnu() {
        assert!(est_demarrer("startmenuexperiencehost.exe", || false));
        assert!(est_demarrer("searchhost.exe", || true) && !est_demarrer("searchhost.exe", || false), "la recherche de Windows garde son clavier tant qu'elle n'est pas coupée");
        assert!(!est_demarrer("explorer.exe", || true) && !est_demarrer("", || true));
    }
    #[test]
    fn programme_en_rust() {
        let d = std::env::temp_dir().join(format!("opti-chercheur-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(programme(&d).is_none());
        let exe = d.join("OptiMonorRust.exe");
        std::fs::write(&exe, "").unwrap();
        std::fs::write(d.join("fenetre.txt"), format!("{}\r\n", exe.display())).unwrap();
        assert_eq!(programme(&d), Some(exe));
        std::fs::write(d.join("fenetre.txt"), d.join("autre.exe").display().to_string()).unwrap();
        assert!(programme(&d).is_none());
        // Dans son propre dossier, elle n'y laisse rien.
        let donnees = d.join("Application").join("Donnees");
        std::fs::create_dir_all(&donnees).unwrap();
        assert_eq!(programme(&donnees), Some(d.join("OptiMonorRust.exe")));
        std::fs::write(donnees.join("fenetre.txt"), d.join("partie.exe").display().to_string()).unwrap();
        assert_eq!(programme(&donnees), Some(d.join("OptiMonorRust.exe")), "un chemin qui ne vaut plus rien");
        std::fs::remove_file(d.join("OptiMonorRust.exe")).unwrap();
        assert!(programme(&donnees).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
    /// Toute la chaîne, sur un bureau que personne ne voit : la frappe, le programme qui s'ouvre, et ce qui lui est donné. Aucun vrai raccourci n'est posé.
    /// OPTI_ESSAI_EXE : OptiMonorRust.exe, dans un dossier à lui.
    #[test]
    #[ignore]
    fn vraie_fenetre_de_recherche() {
        use windows::core::{w, PWSTR};
        use windows::Win32::System::StationsAndDesktops::*;
        use windows::Win32::System::Threading::*;
        let exe = PathBuf::from(std::env::var("OPTI_ESSAI_EXE").expect("OPTI_ESSAI_EXE"));
        if std::env::var_os("OPTI_ESSAI_CACHE").is_none() {
            // Relancé tout entier là-bas : ce qu'il ouvre y reste aussi.
            let nom = format!("OptiRecherche{}", std::process::id());
            let (nl, mut ici) = (crate::base::large(&nom), crate::base::large(&nom));
            let moi = std::env::current_exe().unwrap();
            let mut mots = crate::base::large(&format!("\"{}\" vraie_fenetre_de_recherche --ignored --nocapture --test-threads 1", moi.display()));
            unsafe {
                let bureau = CreateDesktopW(windows::core::PCWSTR(nl.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), windows::Win32::Foundation::GENERIC_ALL.0, None).unwrap();
                std::env::set_var("OPTI_ESSAI_CACHE", "1");
                let depart = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(ici.as_mut_ptr()), ..Default::default() };
                let mut l = PROCESS_INFORMATION::default();
                CreateProcessW(None, Some(PWSTR(mots.as_mut_ptr())), None, None, true, PROCESS_CREATION_FLAGS(0), None, None, &depart, &mut l).unwrap();
                WaitForSingleObject(l.hProcess, 40_000);
                let mut code = 1;
                let _ = GetExitCodeProcess(l.hProcess, &mut code);
                let _ = CloseDesktop(bureau);
                assert_eq!(code, 0);
            }
            return;
        }
        let d = exe.parent().unwrap().join("Application").join("Donnees");
        std::fs::create_dir_all(&d).unwrap();
        let _ = std::fs::remove_file(d.join("fenetre.txt")); // chez elle, elle ne laisse pas son chemin
        let fil = std::thread::spawn(move || {
            VOULU.store(true, Relaxed);
            ecouter(&d, PAPIER);
        });
        let attendre = |max: u64, f: &dyn Fn() -> bool| (0..max / 5).any(|_| f() || { std::thread::sleep(Duration::from_millis(5)); false });
        assert!(attendre(3000, &|| FENETRE.load(Relaxed) != 0));
        let ecoute = FENETRE.load(Relaxed);
        let trouver = || unsafe { FindWindowW(w!("OptiMonor.Recherche"), None) }.map(n).unwrap_or(0);
        /// Un essai raté ne laisse rien ouvert derrière lui.
        struct Refermer;
        impl Drop for Refermer {
            fn drop(&mut self) {
                if let Ok(f) = unsafe { FindWindowW(w!("OptiMonor.Recherche"), None) } {
                    win::envoyer(n(f), WM_CLOSE);
                    std::thread::sleep(Duration::from_millis(800));
                }
            }
        }
        let _refermer = Refermer;
        let tours = std::env::var("OPTI_ESSAI_TOURS").ok().and_then(|t| t.parse().ok()).unwrap_or(3);
        for tour in 0..tours {
            let debut = Instant::now();
            for t in ['B', 'O'] {
                unsafe { PostMessageW(Some(h(ecoute)), WM_HOTKEY, WPARAM(numero(t as u16, false) as usize), LPARAM((t as isize) << 16)) }.unwrap();
            }
            assert!(attendre(5000, &|| win::visible(trouver())), "la fenêtre est là");
            println!("tour {tour} : montrée en {} ms", debut.elapsed().as_millis());
            let f = trouver();
            // Le titre dit ce qui est écrit : c'est par lui que l'essai le lit.
            assert!(attendre(3000, &|| win::titre(f).ends_with("bo")), "« {} »", win::titre(f));
            println!("        « {} » en {} ms", win::titre(f), debut.elapsed().as_millis());
            std::thread::sleep(Duration::from_millis(1200));
            if tour == 0 {
                crate::bureau::photo(f, "recherche");
            }
            // Le même raccourci la referme, et son programme s'arrête.
            unsafe { PostMessageW(Some(h(ecoute)), WM_HOTKEY, WPARAM(RACCOURCI as usize), LPARAM(0)) }.unwrap();
            assert!(attendre(3000, &|| trouver() == 0), "refermée");
        }
        VOULU.store(false, Relaxed);
        win::envoyer(ecoute, WM_CLOSE);
        fil.join().unwrap();
    }
    #[test]
    fn choix() {
        // Personne n'écoute encore : rien n'est envoyé.
        changer(true);
        assert!(VOULU.load(Relaxed));
        changer(false);
        assert!(!VOULU.load(Relaxed));
    }
}
