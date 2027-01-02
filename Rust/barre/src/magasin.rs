//! Paramètres, la Calculatrice et les autres applications du Store, sans faire revenir l'Explorateur.
//!
//! Leurs fenêtres ne se montrent que si une partie de Windows, l'interface « immersive », tourne quelque part. D'habitude c'est dans
//! l'Explorateur ; Windows a aussi un petit programme fait pour ça, `ShellAppRuntime.exe`, sans barre, sans dossiers et sans icônes. Il est
//! ouvert à la demande, et fermé peu après la dernière de ces applications. Microsoft ne le décrit pas : s'il manque, s'il ne s'ouvre pas ou
//! s'il s'arrête, l'Explorateur revient un moment, comme avant.
//!
//! Il ne reste ouvert que si la place du bureau de Windows est libre, et seule une fenêtre qui disparaît la libère (sinon : code 2, mesuré).
//! Un second bureau à nous s'ouvre donc d'abord devant le premier, sans prendre la place ; le premier s'en va et finit seul sa copie en
//! cours, comme quand la barre rend la place. À la fin, le second devient celui de Windows : rien ne se voit, et rien n'est coupé.
//!
//! Son numéro est noté avec ce que garde le secours : si tout s'arrête au milieu, celui qui remet l'Explorateur l'arrête d'abord, car il
//! l'empêcherait de reprendre son bureau. Rien n'est écrit dans les réglages de Windows.
use crate::evenements::Attente;
use crate::{bureau, fenetres, interface, noter, secours, touches, M_BUREAU};
use std::cell::RefCell;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const NOM: &str = "ShellAppRuntime.exe";
/// Le temps laissé à notre second bureau, à l'ancien pour s'en aller, puis à ce programme pour prendre la place.
const BUREAU: Duration = Duration::from_secs(8);
const PLACE: Duration = Duration::from_secs(4);
const NAISSANCE: Duration = Duration::from_secs(8);
/// Notre second bureau est ouvert, mais Windows n'en montre rien tant que ses icônes ne sont pas lues : l'ancien s'en va après, sinon l'écran est
/// noir pendant ce temps (mesuré). Au plus ce temps-là, s'il ne le dit pas.
const SE_DESSINER: Duration = Duration::from_millis(1500);
/// Il tient la place, mais n'a pas fini de s'installer : une application demandée à cet instant démarre et ne se montre pas, une fois sur
/// deux (mesuré ; jamais une seconde plus tard). Le temps laissé après ses deux dernières fenêtres, et au plus si elles ne viennent pas.
const S_INSTALLER: Duration = Duration::from_millis(600);
const SANS_ELLES: Duration = Duration::from_millis(2500);
/// Toujours rien à l'écran : la demander de nouveau suffit (mesuré), deux fois au plus.
const TOUJOURS_RIEN: Duration = Duration::from_millis(2500);
const REDEMANDER: u8 = 2;
/// Plus aucune application ouverte depuis ce temps : il est fermé. La suivante s'ouvre tout de suite si elle vient avant.
const APRES_LA_DERNIERE: Duration = Duration::from_secs(30);
/// Il s'est mal ouvert ou s'est arrêté seul tant de fois : l'Explorateur fait de nouveau le travail pendant un moment.
const ECHECS: usize = 3;
static RATES: Mutex<Vec<Instant>> = Mutex::new(vec![]);
/// Passé ce temps, un échec est oublié : trois pannes en un mois ne sont pas trois pannes de suite.
const OUBLI: Duration = Duration::from_secs(600);
fn rates(un_de_plus: bool) -> usize {
    let mut v = RATES.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|t| t.elapsed() < OUBLI);
    if un_de_plus {
        v.push(Instant::now());
    }
    v.len()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Etape {
    Rien,
    /// Notre second bureau s'ouvre.
    Bureau,
    /// Le premier s'en va.
    Place,
    /// Le programme de Windows s'ouvre.
    Naissance,
    /// Il tient la place, et finit de s'installer.
    Installation,
    La,
}
struct Hote {
    etape: Etape,
    depuis: Instant,
    lui: Option<(Child, Option<Attente>)>,
    /// Depuis quand il ne sert plus à rien.
    vide: Option<Instant>,
    /// Une copie en cours retient notre premier bureau, et c'est déjà noté.
    patience: bool,
    /// Ses dernières fenêtres sont là.
    entier: Option<Instant>,
    /// Ce qui vient d'être ouvert juste après son arrivée : quand, combien de fois, et les fenêtres d'avant.
    a_revoir: Option<(Vec<String>, Instant, u8, Vec<isize>)>,
    minuterie: usize,
}
thread_local! { static ICI: RefCell<Hote> = RefCell::new(Hote { etape: Etape::Rien, depuis: Instant::now(), lui: None, vide: None, patience: false, entier: None, a_revoir: None, minuterie: 0 }); }
/// Ce qui attend qu'il soit là.
static A_OUVRIR: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Notre bureau vient de reprendre sa place : l'Explorateur n'y est pour rien.
static REPRISE: AtomicBool = AtomicBool::new(false);
pub fn reprise() -> bool {
    REPRISE.swap(false, Ordering::Relaxed)
}
/// La place du bureau n'est pas à nous en ce moment, ou va cesser de l'être.
static PRETEE: AtomicBool = AtomicBool::new(false);
pub fn pretee() -> bool {
    PRETEE.load(Ordering::Relaxed)
}
/// Il est ouvert, et une application du Store peut se montrer.
pub fn la() -> bool {
    ICI.with(|i| i.try_borrow().is_ok_and(|h| h.etape == Etape::La))
}

fn programme() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join(NOM)
}
/// Sans cette marque, laissée par l'Explorateur à l'ouverture de la session, il lancerait lui-même tous les programmes du démarrage.
fn demarrage_fait() -> bool {
    use windows::Win32::System::Registry::*;
    let mut n = 0;
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut n) };
    let ou = HSTRING::from(format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\SessionInfo\\{n}\\RunStuffHasBeenRun"));
    let mut cle = HKEY::default();
    unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &ou, None, KEY_READ, &mut cle).is_ok() && RegCloseKey(cle).is_ok() }
}
/// Il pourra montrer les applications du Store quand l'Explorateur sera parti.
fn capable() -> bool {
    interface::le_vrai_bureau() && rates(false) < ECHECS && programme().is_file() && demarrage_fait()
}
fn possible() -> bool {
    interface::etat() == interface::Etat::Tenue && capable()
}

/// Ouvre ceci une fois qu'il est là. Faux : c'est à l'Explorateur de le faire.
pub fn ouvrir(quoi: &str) -> bool {
    ICI.with(|i| {
        let Ok(mut h) = i.try_borrow_mut() else { return false };
        if h.etape == Etape::Rien {
            if !possible() || !interface::second_bureau() {
                return false;
            }
            PRETEE.store(true, Ordering::Relaxed);
            h.passer(Etape::Bureau);
        }
        // Redemandée par impatience, la même touche n'en ouvre qu'une.
        let mut v = A_OUVRIR.lock().unwrap_or_else(|e| e.into_inner());
        if !v.iter().any(|x| x == quoi) {
            v.push(quoi.into());
        }
        drop(v);
        h.vide = None;
        h.revenir(15);
        true
    })
}
/// Les programmes du Store qui viennent de démarrer sans qu'on l'ait demandé.
static DEMARRES: Mutex<Vec<u32>> = Mutex::new(vec![]);
/// Un autre programme demande `ms-settings:` ou la Calculatrice sans passer par nous : elle démarre, et Windows ne la montre pas, faute de
/// quelqu'un pour le faire. Selon le Windows, sa fenêtre reste masquée (Server 2025) ou n'est même pas créée (Windows 11) ; celle-ci, à elle
/// seule et jamais visible, l'est toujours (mesuré). C'est à ça que la demande se voit.
pub fn remarquer(f: HWND) {
    if interface::etat() != interface::Etat::Tenue || pretee() || !matches!(fenetres::classe(f).as_str(), "XAMLMessageWindowClass" | "Windows.UI.Core.CoreWindow") {
        return;
    }
    let pid = interface::programme(f);
    let mut v = DEMARRES.lock().unwrap_or_else(|e| e.into_inner());
    if !v.contains(&pid) {
        v.push(pid);
        // Hors de cette annonce.
        unsafe { SetTimer(None, 0, 200, Some(les_montrer)) };
    }
}
unsafe extern "system" fn les_montrer(_: HWND, _: u32, minuterie: usize, _: u32) {
    let _ = KillTimer(None, minuterie);
    let v = std::mem::take(&mut *DEMARRES.lock().unwrap_or_else(|e| e.into_inner()));
    if interface::etat() != interface::Etat::Tenue || pretee() {
        return;
    }
    for pid in v {
        let Some(id) = identite(pid).filter(|_| fenetres::chemin(pid).is_some_and(|c| a_montrer(&c))) else { continue };
        let quoi = format!("shell:AppsFolder\\{id}");
        // Jamais par-dessus un jeu : certaines démarrent d'elles-mêmes.
        if besoin(&quoi) && !crate::batterie::un_jeu_devant() {
            noter("une application du Store demandée par un autre programme : elle va se montrer");
            interface::faire_revenir_pour(&quoi);
        }
    }
}
/// Le menu Démarrer, la recherche, le clavier à l'écran : des morceaux de Windows, faits pour rester cachés.
fn a_montrer(chemin: &str) -> bool {
    !chemin.to_lowercase().contains("\\systemapps\\")
}
fn identite(pid: u32) -> Option<String> {
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut n, mut b) = (256, [0u16; 256]);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        (r.is_ok() && n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
    }
}
impl Hote {
    fn passer(&mut self, e: Etape) {
        (self.etape, self.depuis) = (e, Instant::now());
        (self.a_revoir, self.patience) = (None, false);
    }
    fn revenir(&mut self, ms: u32) {
        self.minuterie = unsafe { SetTimer(None, self.minuterie, ms, Some(un_pas)) };
    }
    fn arreter(&mut self) -> bool {
        let Some((mut p, veille)) = self.lui.take() else { return true };
        drop(veille);
        let h = HANDLE(p.as_raw_handle() as _);
        // Avec le code d'une fin voulue : Windows n'ouvre pas l'Explorateur à sa place.
        let fini = unsafe { TerminateProcess(h, bureau::FIN_VOULUE as u32).is_ok() && WaitForSingleObject(h, 3000) == WAIT_OBJECT_0 };
        let _ = p.try_wait();
        if fini {
            secours::noter_hote(None);
        }
        fini
    }
    /// Il n'a pas pu s'ouvrir, ou ne tient plus : notre bureau reprend la place, et l'Explorateur ouvrira ce qui attend.
    fn abandonner(&mut self, pourquoi: &str) -> Vec<String> {
        let n = rates(true);
        noter(&format!("applications du Store : {pourquoi}, l'Explorateur revient les ouvrir ({n} sur {ECHECS})"));
        self.arreter();
        self.passer(Etape::Rien);
        std::mem::take(&mut A_OUVRIR.lock().unwrap_or_else(|e| e.into_inner()))
    }
}
/// Jamais sans qu'il soit noté : si la barre s'arrêtait là, personne ne saurait qu'il est à nous, et il garderait la place du bureau. Il est annoncé
/// avant de s'ouvrir, et son numéro suit aussitôt. L'ouvrir en pause pendant ce temps marcherait aussi, mais c'est un geste de virus.
fn ouvrir_et_noter(c: &mut Command, annoncer: impl FnOnce() -> bool, noter: impl Fn(Option<(u32, u64)>) -> bool) -> std::result::Result<Child, String> {
    if !annoncer() {
        noter(None);
        return Err(format!("{NOM} ne peut pas être noté, il ne s'ouvre pas"));
    }
    let mut p = c.spawn().map_err(|e| {
        noter(None);
        format!("{NOM} ne s'ouvre pas ({e})")
    })?;
    if noter(Some((p.id(), crate::ancien::ne_le(p.id())))) {
        return Ok(p);
    }
    let h = HANDLE(p.as_raw_handle() as _);
    if unsafe { TerminateProcess(h, bureau::FIN_VOULUE as u32).is_ok() && WaitForSingleObject(h, 3000) == WAIT_OBJECT_0 } {
        noter(None);
    }
    let _ = p.try_wait();
    Err(format!("{NOM} n'a pas pu être noté, il est arrêté"))
}
/// Le programme de la fenêtre qui tient la place du bureau de Windows. Zéro : personne.
fn a_la_place() -> u32 {
    let f = unsafe { GetShellWindow() };
    if f.is_invalid() { 0 } else { interface::programme(f) }
}
/// Ses fenêtres à lui, les dernières qu'il ouvre.
fn entier() -> bool {
    [w!("ApplicationManager_DesktopShellWindow"), w!("EdgeUiInputTopWndClass")].into_iter().all(|c| unsafe { FindWindowExW(None, None, c, None) }.is_ok())
}
/// Les cadres des applications du Store, même cachés : Windows en garde un ou deux d'avance, sans titre.
fn cadres() -> Vec<isize> {
    fenetres::toutes().into_iter().filter(|f| fenetres::classe(fenetres::h(*f)) == "ApplicationFrameWindow" && unsafe { GetWindowTextLengthW(fenetres::h(*f)) } > 0).collect()
}
/// Avec les fenêtres ordinaires : la Calculatrice de certains Windows n'est pas une application du Store.
fn ouvertes() -> Vec<isize> {
    let mut v = cadres();
    v.extend(fenetres::toutes().into_iter().filter(|f| unsafe { IsWindowVisible(fenetres::h(*f)) }.as_bool() && fenetres::pour_alt_tab(fenetres::h(*f)) && !fenetres::a_nous(fenetres::h(*f)) && fenetres::classe(fenetres::h(*f)) != "Progman"));
    v
}
/// Une application du Store a une fenêtre, même réduite.
fn servi() -> bool {
    fenetres::toutes().into_iter().map(fenetres::h).any(|f| unsafe { IsWindowVisible(f).as_bool() && fenetres::classe(f) == "ApplicationFrameWindow" && (IsIconic(f).as_bool() || !fenetres::masquee(f)) })
}
unsafe extern "system" fn un_pas(_: HWND, _: u32, minuterie: usize, _: u32) {
    let _ = KillTimer(None, minuterie);
    let mut rates = None;
    let a_faire = ICI.with(|i| {
        let mut h = i.try_borrow_mut().ok()?;
        h.minuterie = 0;
        let depuis = h.depuis.elapsed();
        match h.etape {
            Etape::Rien => return None,
            Etape::Bureau => match interface::second_pret() {
                Some((t, peint)) if peint || t >= SE_DESSINER => {
                    if !peint {
                        noter("applications du Store : notre second bureau n'a pas dit qu'il était dessiné");
                    }
                    h.passer(Etape::Place);
                    h.revenir(15);
                }
                None if depuis > BUREAU => rates = Some(h.abandonner("notre second bureau met trop longtemps à s'ouvrir")),
                _ => h.revenir(30),
            },
            Etape::Place => {
                if interface::premier_parti() && a_la_place() == 0 {
                    touches::lacher_la_touche(crate::chef());
                    // Rien de nous ne doit rester accroché à lui.
                    match ouvrir_et_noter(Command::new(programme()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()), secours::annoncer_hote, secours::noter_hote) {
                        Ok(p) => {
                            h.lui = Some((p, None));
                            h.passer(Etape::Naissance);
                            h.revenir(15);
                        }
                        Err(e) => rates = Some(h.abandonner(&e)),
                    }
                } else if interface::premier_copie() {
                    // Il finit d'écrire de gros fichiers et n'entend rien d'autre. L'Explorateur ne pourrait pas revenir non plus : on l'attend.
                    if depuis > PLACE && !h.patience {
                        h.patience = true;
                        noter("applications du Store : elles s'ouvriront à la fin de la copie en cours");
                    }
                    h.revenir(300);
                } else if depuis > PLACE {
                    rates = Some(h.abandonner("la place du bureau ne se libère pas"));
                } else {
                    h.revenir(30);
                }
            }
            Etape::Naissance => {
                let (pid, fini) = h.lui.as_mut().map_or((0, None), |l| (l.0.id(), l.0.try_wait().ok().flatten()));
                if let Some(c) = fini {
                    rates = Some(h.abandonner(&format!("{NOM} s'est arrêté aussitôt (code {:#x})", c.code().unwrap_or(0))));
                } else if pid != 0 && a_la_place() == pid {
                    interface::accompagner();
                    h.entier = None;
                    h.passer(Etape::Installation);
                    h.revenir(15);
                } else if depuis > NAISSANCE {
                    rates = Some(h.abandonner(&format!("{NOM} ne prend pas la place")));
                } else {
                    h.revenir(15);
                }
            }
            Etape::Installation => {
                if h.entier.is_none() && entier() {
                    h.entier = Some(Instant::now());
                }
                if a_la_place() == 0 {
                    rates = Some(h.abandonner(&format!("{NOM} s'est arrêté en s'installant")));
                } else if h.entier.is_some_and(|t| t.elapsed() >= S_INSTALLER) || depuis > SANS_ELLES {
                    if let Some((p, v)) = &mut h.lui {
                        *v = Attente::nouvelle(HANDLE(p.as_raw_handle() as _), crate::chef(), M_BUREAU, bureau::PLUS_D_HOTE);
                    }
                    h.passer(Etape::La);
                    h.revenir(500);
                    let v = std::mem::take(&mut *A_OUVRIR.lock().unwrap_or_else(|e| e.into_inner()));
                    // Demandée par un autre programme, elle est parfois déjà à l'écran : neuve, elle aussi. Sinon, fermée aussitôt, elle se rouvrirait.
                    let (mut avant, neuves) = (ouvertes(), cadres());
                    avant.retain(|f| !neuves.contains(f) || !unsafe { IsWindowVisible(fenetres::h(*f)) }.as_bool() || fenetres::masquee(fenetres::h(*f)));
                    h.a_revoir = Some((v.clone(), Instant::now(), 0, avant));
                    return Some(v);
                } else {
                    h.revenir(15);
                }
            }
            Etape::La => {
                let mut v = std::mem::take(&mut *A_OUVRIR.lock().unwrap_or_else(|e| e.into_inner()));
                if let Some((quoi, quand, fois, avant)) = h.a_revoir.take() {
                    // Neuve, ou déjà ouverte et passée devant.
                    let devant = unsafe { GetForegroundWindow() }.0 as isize;
                    if ouvertes().iter().any(|f| !avant.contains(f)) || cadres().iter().any(|f| *f == devant && !fenetres::masquee(fenetres::h(*f))) || fois >= REDEMANDER {
                        // Elle est là, ou elle ne viendra pas.
                    } else if quand.elapsed() < TOUJOURS_RIEN {
                        h.a_revoir = Some((quoi, quand, fois, avant));
                    } else {
                        noter("applications du Store : rien ne s'est montré, demandée de nouveau");
                        v.extend(quoi.iter().cloned());
                        h.a_revoir = Some((quoi, Instant::now(), fois + 1, avant));
                    }
                }
                if !v.is_empty() || servi() {
                    h.vide = None;
                } else if h.vide.get_or_insert_with(Instant::now).elapsed() > APRES_LA_DERNIERE {
                    if !h.arreter() {
                        noter(&format!("{NOM} ne se ferme pas : il est laissé"));
                    }
                    h.passer(Etape::Rien);
                    return Some(vec![]);
                }
                let ms = if h.a_revoir.is_some() { 500 } else { 2000 };
                h.revenir(ms);
                return Some(v);
            }
        }
        None
    });
    if let Some(v) = rates {
        interface::premier_parti();
        interface::reprendre_la_place();
        v.iter().for_each(|q| interface::par_l_explorateur(q));
        PRETEE.store(false, Ordering::Relaxed);
        return;
    }
    let Some(v) = a_faire else { return };
    if !la() {
        REPRISE.store(true, Ordering::Relaxed);
        PRETEE.store(false, Ordering::Relaxed);
        interface::reprendre_la_place();
        touches::prendre(crate::chef());
    }
    for q in v {
        // La barre est occupée à cet instant : au prochain passage.
        if crate::avec(crate::chef(), |b| b.c.lancer(&q)).is_none() {
            A_OUVRIR.lock().unwrap_or_else(|e| e.into_inner()).push(q);
        }
    }
}
/// Il s'est arrêté sans que nous l'ayons demandé. Selon son code, Windows ouvre alors l'Explorateur ; sinon notre bureau reprend la place.
pub fn mort() {
    let tombe = ICI.with(|i| {
        let mut h = i.try_borrow_mut().ok()?;
        let code = h.lui.as_mut().and_then(|l| l.0.try_wait().ok().flatten()).and_then(|c| c.code());
        let code = code.filter(|_| h.etape == Etape::La)?;
        rates(true);
        noter(&format!("{NOM} s'est arrêté (code {code:#x}) : les applications du Store ouvertes ne répondent peut-être plus"));
        h.lui = None;
        secours::noter_hote(None);
        h.passer(Etape::Rien);
        Some(code)
    });
    let Some(code) = tombe else { return };
    PRETEE.store(false, Ordering::Relaxed);
    if code == bureau::FIN_VOULUE {
        REPRISE.store(true, Ordering::Relaxed);
        interface::reprendre_la_place();
        touches::prendre(crate::chef());
    } else {
        interface::revient_seul();
    }
}
/// L'Explorateur doit revenir : il est fermé d'abord, sinon l'Explorateur n'ouvrirait qu'un dossier.
pub fn rendre() {
    ICI.with(|i| {
        if let Ok(mut h) = i.try_borrow_mut() {
            h.arreter();
            h.passer(Etape::Rien);
        }
    });
    A_OUVRIR.lock().unwrap_or_else(|e| e.into_inner()).clear();
    PRETEE.store(false, Ordering::Relaxed);
    ecarter();
}
/// La même chose depuis n'importe lequel de nos programmes, d'après ce qui a été noté. Seulement celui que nous avons ouvert.
pub fn ecarter() -> bool {
    ecarter_si(interface::le_vrai_bureau(), &programme())
}
fn ecarter_si(permis: bool, programme: &std::path::Path) -> bool {
    // Illisibles, elles ne prouvent rien : s'il tient la place, il est traité comme un inconnu (voir `interface::gardee_par_un_inconnu`).
    let Ok(l) = secours::notes() else { return true };
    let Some(n) = crate::veilleur::l_hote(&l, programme) else { return true };
    let fini = permis && crate::veilleur::arreter_l_hote(n, programme);
    if fini {
        secours::noter_hote(None);
    }
    fini
}
/// Une barre s'ouvre pour une place vide : l'est-elle ? Celle d'avant, arrêtée d'un coup, y a peut-être laissé le programme prêté : il s'en va.
/// `barre_la` : une autre barre est ouverte, et s'en sert.
pub fn liberer_la_place(vide: impl Fn() -> bool, barre_la: bool) -> bool {
    liberer(vide, barre_la, ecarter)
}
fn liberer(vide: impl Fn() -> bool, barre_la: bool, ecarter: impl FnOnce() -> bool) -> bool {
    vide() || !barre_la && secours::notes().is_ok_and(|l| l.iter().any(|l| secours::parle_de_l_hote(l))) && ecarter() && crate::explorateur::patienter(1000, None, vide)
}

// ------------------------------------------------- Lesquelles en ont besoin ? ------

windows_core::link!("kernel32.dll" "system" fn GetPackagesByPackageFamily(famille: PCWSTR, n: *mut u32, noms: *mut PWSTR, l: *mut u32, texte: *mut u16) -> u32);
windows_core::link!("kernel32.dll" "system" fn GetPackagePathByFullName(nom: PCWSTR, l: *mut u32, texte: *mut u16) -> u32);

/// Ce qui est demandé est-il une application qui ne se montre pas seule ? Le Bloc-notes, Paint ou le Terminal viennent aussi du Store, mais
/// ce sont des programmes ordinaires : ils s'ouvrent sans rien de plus.
pub fn besoin(quoi: &str) -> bool {
    if quoi.starts_with("ms-settings:") {
        return true;
    }
    if let Some(id) = quoi.strip_prefix("shell:AppsFolder\\") {
        return immersive(id);
    }
    // Une adresse, « calculator: » : Windows sait quelle application lui répond.
    let Some((sorte, _)) = quoi.split_once(':').filter(|s| s.0.len() > 1 && s.0.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))) else { return false };
    application_de(sorte).is_some_and(|id| immersive(&id))
}
/// Personne n'est là pour la montrer : Windows attendrait jusqu'à une minute avant de renoncer. Faux, donc, tout de suite.
/// Un programme ordinaire venu du Store s'ouvre, mais seulement si on le demande par son identité : par `shell:AppsFolder`, Windows répond
/// « accès refusé » sans l'Explorateur (mesuré). Rien : à ouvrir comme le reste. Vu de n'importe lequel de nos programmes.
pub fn ouvrir_seule(quoi: &str) -> Option<bool> {
    let f = unsafe { GetShellWindow() };
    if f.is_invalid() || !interface::a_nous(f) {
        return None;
    }
    if besoin(quoi) {
        return Some(false);
    }
    let id = quoi.strip_prefix("shell:AppsFolder\\").filter(|id| id.contains('!'))?;
    activer(id).then_some(true)
}
fn activer(id: &str) -> bool {
    use windows::Win32::System::Com::{CoAllowSetForegroundWindow, CoCreateInstance, CLSCTX_LOCAL_SERVER};
    use windows::Win32::UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NONE};
    unsafe {
        CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER).is_ok_and(|a| {
            let _ = CoAllowSetForegroundWindow(&a, None);
            a.ActivateApplication(&HSTRING::from(id), PCWSTR::null(), AO_NONE).is_ok()
        })
    }
}
fn application_de(sorte: &str) -> Option<String> {
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_IS_PROTOCOL, ASSOCSTR_APPID};
    let (mut t, mut n) = ([0u16; 512], 512u32);
    unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_APPID, &HSTRING::from(sorte), None, Some(PWSTR(t.as_mut_ptr())), &mut n) }.ok().ok()?;
    Some(String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0)?])).filter(|t| t.contains('!'))
}
fn immersive(id: &str) -> bool {
    let Some((famille, application)) = id.split_once('!') else { return false };
    dossier_de(famille).and_then(|d| std::fs::read_to_string(d.join("AppxManifest.xml")).ok()).is_some_and(|m| du_manifeste(&m, application))
}
fn dossier_de(famille: &str) -> Option<PathBuf> {
    let famille = HSTRING::from(famille);
    unsafe {
        let (mut n, mut l) = (0u32, 0u32);
        GetPackagesByPackageFamily(PCWSTR(famille.as_ptr()), &mut n, std::ptr::null_mut(), &mut l, std::ptr::null_mut());
        if n == 0 || l == 0 || n > 64 {
            return None;
        }
        let (mut noms, mut texte) = (vec![PWSTR::null(); n as usize], vec![0u16; l as usize]);
        if GetPackagesByPackageFamily(PCWSTR(famille.as_ptr()), &mut n, noms.as_mut_ptr(), &mut l, texte.as_mut_ptr()) != 0 || n == 0 {
            return None;
        }
        let (mut o, mut l) = ([0u16; 1024], 1024u32);
        let ok = GetPackagePathByFullName(PCWSTR(noms[0].0), &mut l, o.as_mut_ptr()) == 0;
        ok.then(|| PathBuf::from(String::from_utf16_lossy(&o[..(l as usize).saturating_sub(1)])))
    }
}
/// Le manifeste dit comment chaque application du paquet démarre. Un programme ordinaire y a un point d'entrée « de confiance », ou un
/// comportement de programme ordinaire ; toutes les autres sont immersives.
fn du_manifeste(m: &str, application: &str) -> bool {
    let valeur = |b: &str, nom: &str| {
        b.match_indices(nom).find_map(|(i, _)| {
            let avant = b[..i].chars().last().is_some_and(|c| c.is_whitespace() || c == ':');
            let suite = b[i + nom.len()..].trim_start().strip_prefix('=')?.trim_start();
            let q = suite.chars().next().filter(|q| avant && matches!(q, '"' | '\''))?;
            Some(suite[1..].split(q).next()?.to_string())
        })
    };
    m.match_indices("<Application").map(|(i, t)| &m[i + t.len()..]).filter(|b| b.starts_with(char::is_whitespace)).filter_map(|b| b.split('>').next()).any(|b| {
        let ordinaire = valeur(b, "EntryPoint").is_some_and(|e| matches!(e.as_str(), "Windows.FullTrustApplication" | "Windows.PartialTrustApplication"))
            || valeur(b, "RuntimeBehavior").is_some_and(|c| matches!(c.as_str(), "packagedClassicApp" | "win32App"));
        valeur(b, "Id").is_some_and(|i| i.eq_ignore_ascii_case(application)) && !ordinaire
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Le 02/01/2027, sur une vraie machine : la barre arrêtée pendant que Paramètres était ouvert, le programme prêté gardait la place, et aucune
    /// autre barre ne la reprenait. Un programme à nous, sans fenêtre, joue son rôle.
    #[test]
    fn une_barre_neuve_reprend_la_place_pretee_par_une_disparue() {
        use std::os::windows::process::CommandExt;
        let faux = crate::veilleur::dossier_de_windows().join("System32\\PING.EXE");
        let p = RefCell::new(Command::new(&faux).args(["-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).creation_flags(0x0800_0000).spawn().unwrap());
        let vide = || p.borrow_mut().try_wait().unwrap().is_some();
        let note = || crate::veilleur::hote_note(&secours::notes().unwrap());
        let (pid, ecarter) = (p.borrow().id(), || ecarter_si(true, &faux));
        secours::noter_hote(None);
        assert!(!liberer(vide, false, ecarter) && !vide(), "pas noté : il n'est pas à nous");
        secours::noter_hote(Some((pid, crate::ancien::ne_le(pid) + 1)));
        assert!(!liberer(vide, false, ecarter) && !vide(), "un autre programme a repris ce numéro");
        secours::noter_hote(Some((pid, crate::ancien::ne_le(pid))));
        // Ce qui repart de zéro à l'ouverture ne l'oublie pas, tant qu'il est là.
        secours::session_neuve();
        assert!(!liberer(vide, true, ecarter) && !vide(), "une autre barre s'en sert");
        assert!(!ecarter_si(false, &faux) && note().is_some(), "pas arrêté : il reste noté, pour un autre essai");
        assert!(liberer(vide, false, ecarter) && vide(), "la place est libre");
        assert_eq!(note(), None);
    }
    /// Pas noté : il ne reste pas ouvert. Une autre barre ne saurait pas qu'il est à nous.
    #[test]
    fn jamais_ouvert_sans_etre_note() {
        use std::os::windows::process::CommandExt;
        let ping = || {
            let mut c = Command::new(crate::veilleur::dossier_de_windows().join("System32\\PING.EXE"));
            c.args(["-n", "60", "127.0.0.2"]).stdin(Stdio::null()).stdout(Stdio::null()).creation_flags(0x0800_0000);
            c
        };
        let vus = RefCell::new(vec![]);
        let refuser = |h: Option<(u32, u64)>| {
            vus.borrow_mut().push(h);
            h.is_none()
        };
        assert!(ouvrir_et_noter(&mut ping(), || false, refuser).is_err());
        assert_eq!(vus.take(), [None], "pas même ouvert");
        assert!(ouvrir_et_noter(&mut ping(), || true, refuser).is_err());
        let vus = vus.take();
        let (pid, ne) = vus[0].unwrap();
        assert!(ne > 0 && crate::veilleur::chemin(pid).is_empty() | (crate::ancien::ne_le(pid) != ne) && vus[1].is_none(), "ouvert, pas noté : arrêté");
        // La barre arrêtée net entre l'ouverture et la note : l'annonce suffit à le retrouver.
        assert!(secours::annoncer_hote());
        let mut p = ping().spawn().unwrap();
        assert!(crate::veilleur::l_hote(&secours::notes().unwrap(), &crate::veilleur::dossier_de_windows().join("System32\\PING.EXE")).is_some());
        p.kill().unwrap();
        p.wait().unwrap();
        let mut p = ouvrir_et_noter(&mut ping(), secours::annoncer_hote, secours::noter_hote).unwrap();
        assert!(p.try_wait().unwrap().is_none());
        assert_eq!(crate::veilleur::hote_note(&secours::notes().unwrap()), Some((p.id(), crate::ancien::ne_le(p.id()))));
        p.kill().unwrap();
        p.wait().unwrap();
        assert!(secours::noter_hote(None));
        assert!(ouvrir_et_noter(&mut Command::new("C:\\pas la.exe"), secours::annoncer_hote, secours::noter_hote).is_err() && secours::notes().unwrap().is_empty());
    }
    #[test]
    fn les_programmes_ordinaires_n_en_ont_pas_besoin() {
        let m = r#"<Package><Applications>
            <Application Id="App" Executable="Notepad\Notepad.exe" EntryPoint="Windows.FullTrustApplication"><x Id="Autre"/></Application>
            <Application
                Executable='Calc.exe'
                EntryPoint = 'CalculatorApp.App'
                Id = 'Calc' />
            <Application Id="Neuve" Executable="a.exe" uap10:RuntimeBehavior="packagedClassicApp" uap10:TrustLevel="mediumIL"/>
            <Application Id="Vieille" Executable="b.exe" uap10:RuntimeBehavior="windowsApp" EntryPoint="B.App"/></Applications></Package>"#;
        assert!(!du_manifeste(m, "App") && !du_manifeste(m, "Neuve"));
        assert!(du_manifeste(m, "Calc") && du_manifeste(m, "calc") && du_manifeste(m, "Vieille"));
        assert!(!du_manifeste(m, "Inconnue") && !du_manifeste(m, "Autre") && !du_manifeste("", "App"));
    }
    #[test]
    fn ce_qui_n_est_pas_une_application() {
        // Comme la barre et son aide : chercher à qui est une adresse passe par COM.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) }.unwrap();
        assert!(besoin("ms-settings:") && besoin("ms-settings:sound"));
        for q in ["C:\\Windows\\explorer.exe", "taskmgr.exe", "", "shell:MyComputerFolder", "https://exemple.fr", "mailto:", "é:x", "shell:AppsFolder\\Pas.Installee_x!App", "shell:AppsFolder\\Brave"] {
            assert!(!besoin(q), "{q}");
        }
    }
    /// Lu dans les paquets de ce PC, sans rien ouvrir.
    #[test]
    fn les_parametres_sont_immersifs() {
        let id = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
        if dossier_de("windows.immersivecontrolpanel_cw5n1h2txyewy").is_some() {
            assert!(immersive(id));
        }
    }
    #[test]
    fn rien_ne_s_ouvre_pendant_un_essai() {
        assert!(!possible() && !ouvrir("ms-settings:") && !pretee() && !la());
    }
}
