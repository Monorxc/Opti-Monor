//! Tenir l'interface de Windows à la place de l'Explorateur, et la lui rendre.
//!
//! Cacher la barre de Windows ne rend pas sa mémoire : l'Explorateur, son menu Démarrer et ses notifications tournent toujours. Ici, on
//! lui demande de se fermer par la sortie prévue pour ça (celle de « Quitter l'Explorateur »), jamais de force, puis notre bureau (voir
//! `bureau`) prend sa place. Rien n'est changé dans les réglages de Windows : au prochain démarrage du PC, l'Explorateur est là comme avant.
//!
//! La barre cache d'abord celle de Windows (voir `remplacer`). C'est le repli : si l'Explorateur ne part pas, on en reste là.
//! Les applications du Store et les Paramètres ne se montrent pas sans lui : un petit programme de Windows prend alors le relais (voir
//! `magasin`). S'il ne peut pas, l'Explorateur revient un moment, puis repart une fois qu'elles sont fermées.
use crate::evenements::Attente;
use crate::explorateur::{self, barres, patienter};
use crate::{ancien, bords, bureau, fenetres, langue, lieux, noter, secours, M_BUREAU};
use std::cell::RefCell;
use std::os::windows::io::AsRawHandle;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// « Quitter l'Explorateur », le message que sa barre s'envoie à elle-même.
const QUITTER: u32 = WM_USER + 436;
/// Le temps laissé à un Explorateur que nous ne pouvons pas suivre.
const DEPART: Duration = Duration::from_secs(15);
/// Sans barre ni bureau depuis ce temps, l'Explorateur ne tient plus rien même s'il tourne encore.
const FANTOME: Duration = Duration::from_secs(6);
/// Figé en partant, ou resté à mi-chemin, depuis ce temps : il ne finira plus seul.
const MI_CHEMIN: Duration = Duration::from_secs(8);
/// La nouvelle barre de Windows, muette depuis ce temps : quelqu'un la retient. Plus longtemps encore, elle ne s'en remettra pas.
const MUETTE: Duration = Duration::from_secs(4);
const PERDUE: Duration = Duration::from_secs(25);
/// L'Explorateur absent depuis ce temps ne reviendra pas seul : Windows ne relance pas celui que nous avons ouvert.
const ABSENT: Duration = Duration::from_secs(4);
/// Le temps, une fois l'Explorateur revenu, avant qu'il sache ouvrir une application du Store.
const PRET_A_OUVRIR: Duration = Duration::from_secs(3);
/// Un fond animé vient de demander le bureau de Windows : le temps qu'il s'y installe.
const S_INSTALLER: Duration = Duration::from_secs(60);
/// Pas deux Explorateurs lancés coup sur coup : le second n'ouvrirait qu'un dossier.
const ENTRE_DEUX: i64 = 10;

/// Relancé sans jamais revenir : d'abord coup sur coup, puis plus doucement, puis plus du tout.
const VITE: u32 = 4;
const EN_TOUT: u32 = 8;
const DOUCEMENT: i64 = 60;
static ESSAIS: AtomicU32 = AtomicU32::new(0);
static DIT: AtomicBool = AtomicBool::new(false);
/// L'Explorateur ne revient pas, même relancé plusieurs fois ; ou il ne le peut pas.
pub fn perdu() -> bool {
    assez_essaye() || INCONNU.load(Ordering::Relaxed)
}
fn assez_essaye() -> bool {
    ESSAIS.load(Ordering::Relaxed) >= VITE
}
/// Secondes à laisser depuis la dernière relance, après tant d'essais. Rien : assez essayé.
fn pause(essais: u32) -> Option<i64> {
    (essais < EN_TOUT).then_some(if essais < VITE { ENTRE_DEUX } else { DOUCEMENT })
}
fn a_relancer() -> bool {
    pause(ESSAIS.load(Ordering::Relaxed)).is_some_and(|s| !secours::relance_recente(s))
}
fn est_revenu() {
    ESSAIS.store(0, Ordering::Relaxed);
    DIT.store(false, Ordering::Relaxed);
    INCONNU.store(false, Ordering::Relaxed);
    INCONNU_DIT.store(false, Ordering::Relaxed);
}

/// L'Explorateur qui plante deux fois dans ce temps ne supporte pas d'être remplacé ici.
const RAPPROCHES: Duration = Duration::from_secs(120);

/// Notre bureau s'arrête une fois : il se rouvre. Tant de fois en ce temps : un programme installé ici ne le supporte pas.
const CHUTES: usize = 4;
const EN_PEU_DE_TEMPS: Duration = Duration::from_secs(900);
/// Note cet arrêt. Vrai s'il ne sert plus à rien de le rouvrir.
fn tombe_trop(chutes: &mut Vec<Instant>, la: Instant) -> bool {
    chutes.retain(|t| la.saturating_duration_since(*t) < EN_PEU_DE_TEMPS);
    chutes.push(la);
    chutes.len() >= CHUTES
}
/// Départs qui ont mal fini avant de laisser l'Explorateur en place.
const ECHECS: u32 = 3;

static TENUE: AtomicBool = AtomicBool::new(false);
/// Tenons-nous l'interface de Windows en ce moment ? Vrai dans la barre seulement.
pub fn tenue() -> bool {
    TENUE.load(Ordering::Relaxed)
}

static RENONCE: AtomicBool = AtomicBool::new(false);
/// L'Explorateur s'est arrêté deux fois de suite : la barre a rendu la place, jusqu'à ce que la personne la redemande.
pub fn renonce() -> bool {
    RENONCE.load(Ordering::Relaxed)
}
/// Faut-il renoncer maintenant ? Vrai une seule fois.
pub fn trop_d_arrets() -> bool {
    let trop = ICI.with(|i| i.try_borrow_mut().is_ok_and(|mut i| {
        i.arrets.retain(|t| t.elapsed() < RAPPROCHES);
        i.arrets.len() > 1 && { i.arrets.clear(); true }
    })) || assez_essaye() && !DIT.swap(true, Ordering::Relaxed);
    if trop {
        RENONCE.store(true, Ordering::Relaxed);
    }
    trop
}

/// Ce qui retient le départ de l'Explorateur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pourquoi {
    Demarrage,
    Dossiers,
    Copie,
    Magasin,
    Fond,
    /// Une fenêtre d'un autre bureau de Windows resterait masquée sans lui.
    Bureaux,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Etat {
    Non,
    /// Quelque chose le retient, ou il est encore trop tôt.
    Attend(Option<Pourquoi>),
    /// Notre bureau s'ouvre.
    Prepare,
    /// L'Explorateur s'en va.
    Depart,
    Tenue,
    /// Il revient, pour de bon ou un moment.
    Retour,
    /// Il n'a pas voulu partir : sa barre reste seulement cachée.
    Garde,
}
struct Bureau {
    enfant: Child,
    f: HWND,
    _veille: Option<Attente>,
    /// On lui a déjà demandé de se fermer.
    prie: bool,
}
impl Bureau {
    /// Rien : il est parti. Sinon : figé, mais en train de copier.
    fn fermer(self) -> Option<Bureau> {
        let mut b = self;
        b._veille = None;
        let parti = |b: &mut Bureau, ms| patienter(ms, None, || !matches!(b.enfant.try_wait(), Ok(None)) || !b.f.is_invalid() && !unsafe { IsWindow(Some(b.f)) }.as_bool());
        if !b.f.is_invalid() {
            let deja = std::mem::replace(&mut b.prie, true);
            let _ = unsafe { PostMessageW(Some(b.f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            if parti(&mut b, if deja { 100 } else { 2000 }) {
                return None;
            }
        }
        if travaille(b.enfant.id(), HANDLE(b.enfant.as_raw_handle() as _)) {
            return Some(b);
        }
        if matches!(b.enfant.try_wait(), Ok(None)) {
            let _ = (b.enfant.kill(), b.enfant.wait());
        }
        None
    }
}
struct Interface {
    etat: Etat,
    depuis: Instant,
    pas_avant: Option<Instant>,
    chef: HWND,
    bureau: Option<Bureau>,
    /// Celui d'avant, tant que le second s'ouvre devant lui (voir `magasin`), et quand le second a été prêt.
    premier: Option<Bureau>,
    second_pret: Option<Instant>,
    second_peint: bool,
    explorateur: HANDLE,
    /// Quand notre bureau s'est arrêté ; départs qui ont mal fini.
    chutes: Vec<Instant>,
    echecs: u32,
    a_ouvrir: Option<(String, Option<Instant>)>,
    /// Le programme de l'Explorateur, et ce qui nous prévient de son arrêt.
    guet: Option<(u32, HANDLE, Option<Attente>)>,
    /// Quand il a planté.
    arrets: Vec<Instant>,
    /// Quand un fond animé a demandé le bureau de Windows, et combien de fois.
    fond: (Option<Instant>, u32),
}
thread_local! { static ICI: RefCell<Interface> = RefCell::new(Interface { etat: Etat::Non, depuis: Instant::now(), pas_avant: None, chef: HWND::default(), bureau: None, premier: None, second_pret: None, second_peint: false, explorateur: HANDLE::default(), chutes: vec![], echecs: 0, a_ouvrir: None, guet: None, arrets: vec![], fond: (None, 0) }); }

/// Au-delà, l'Explorateur revenu pour un moment est là pour longtemps.
const RETOUR_COURT: Duration = Duration::from_secs(10);
pub fn etat() -> Etat {
    ICI.with(|i| i.try_borrow().map_or(Etat::Non, |i| i.etat))
}
/// L'Explorateur est sur le point de laisser sa place : rien n'est à changer dans sa barre, il l'enregistrerait en partant.
pub fn va_partir() -> bool {
    ICI.with(|i| i.try_borrow().is_ok_and(|i| match i.etat {
        Etat::Non | Etat::Prepare | Etat::Depart | Etat::Tenue => true,
        Etat::Attend(None) => i.pas_avant.is_none_or(|t| Instant::now() >= t),
        _ => false,
    }))
}
const INCONNU_LA: &str = "Un programme de Windows occupe la place du bureau, et l'Explorateur ne peut pas revenir. Enregistre ton travail, puis ferme ta session et rouvre-la.";
static INCONNU: AtomicBool = AtomicBool::new(false);
/// Un `ShellAppRuntime.exe` que rien ne dit à nous tient la place du bureau, et l'Explorateur a déjà été essayé à côté de lui : il n'ouvrirait
/// qu'un dossier de plus à chaque fois. Ni arrêté, ni réessayé, jusqu'à ce qu'il s'en aille.
pub fn gardee_par_un_inconnu() -> bool {
    let n = crate::veilleur::inconnu(&secours::fichier()).filter(|n| crate::veilleur::deja_essaye(&secours::fichier(), *n));
    if INCONNU.swap(n.is_some(), Ordering::Relaxed) != n.is_some() {
        noter(&n.map_or("la place du bureau est de nouveau libre".into(), |n| format!("ShellAppRuntime.exe ({}) tient la place du bureau, et rien ne dit qu'il est à nous : l'Explorateur n'est plus relancé", n.0)));
    }
    n.is_some()
}
static INCONNU_DIT: AtomicBool = AtomicBool::new(false);
/// La personne n'irait pas le lire d'elle-même : à montrer maintenant ? Vrai une seule fois, tant que l'Explorateur n'est pas revenu.
pub fn inconnu_a_dire() -> bool {
    INCONNU.load(Ordering::Relaxed) && !INCONNU_DIT.swap(true, Ordering::Relaxed)
}
/// Ce que la personne doit savoir, s'il y a quelque chose à dire.
pub fn mot() -> Option<&'static str> {
    use ancien::Occupe;
    if INCONNU.load(Ordering::Relaxed) {
        return Some(INCONNU_LA);
    }
    if perdu() {
        return Some("Windows n'arrive pas à rouvrir son bureau et sa barre. Enregistre ton travail, puis ferme ta session et rouvre-la : ils reviendront.");
    }
    match (etat(), ancien::occupe()) {
        (Etat::Tenue, Some(Occupe::Dossiers)) => return Some("Des dossiers sont ouverts dans l'ancien Explorateur. Sa mémoire sera rendue quand ils seront fermés."),
        (Etat::Tenue, Some(_)) => return Some("L'ancien Explorateur finit une copie ou attend une réponse. Sa mémoire sera rendue ensuite."),
        (Etat::Retour, Some(_)) => return Some("L'ancien Explorateur finit une copie ou attend une réponse. La barre de Windows reviendra ensuite."),
        _ => {}
    }
    Some(match etat() {
        Etat::Attend(Some(Pourquoi::Demarrage)) => "Windows finit de démarrer. L'Explorateur laissera sa place ensuite.",
        Etat::Attend(Some(Pourquoi::Dossiers)) => "Ferme tes dossiers ouverts : l'Explorateur laissera alors sa place, et sa mémoire.",
        Etat::Attend(Some(Pourquoi::Copie)) => "Une copie de fichiers est en cours. L'Explorateur laissera sa place quand elle sera finie.",
        Etat::Attend(Some(Pourquoi::Magasin)) => "Une application du Store ou les Paramètres sont ouverts. L'Explorateur laissera sa place ensuite.",
        Etat::Attend(Some(Pourquoi::Fond)) => "Un fond d'écran animé est ouvert : le bureau de Windows reste, et sa mémoire n'est pas rendue. L'Explorateur laissera sa place quand tu le fermeras.",
        Etat::Attend(Some(Pourquoi::Bureaux)) => "Une fenêtre est sur un autre bureau de Windows, et son programme ne se laisse pas déplacer. Ramène-la ici ou ferme-la : l'Explorateur laissera alors sa place.",
        Etat::Garde => "L'Explorateur n'a pas pu laisser sa place : sa barre est seulement cachée, sa mémoire n'est pas rendue.",
        _ => return None,
    })
}

// ------------------------------------------------------- Regarder l'Explorateur ------

/// L'Explorateur est-il l'interface de Windows ? Sa barre et son bureau sont là.
pub fn explorateur_la() -> bool {
    let b = unsafe { GetShellWindow() };
    !b.is_invalid() && !a_nous(b) && barres().first().is_some_and(|f| crate::veilleur::du_meme(programme(HWND(*f as _)), programme(b), |p| fenetres::chemin(p).unwrap_or_default()))
}
/// Notre bureau, vu de n'importe lequel de nos programmes.
pub fn a_nous(f: HWND) -> bool {
    !unsafe { GetPropW(f, bureau::MARQUE) }.is_invalid()
}
/// Tous ceux qui sont ouverts : celui de Windows en ce moment, ou celui qui accompagne le programme des applications du Store.
pub fn nos_bureaux() -> Vec<HWND> {
    let (mut v, mut f) = (vec![], HWND::default());
    while let Ok(x) = unsafe { FindWindowExW(None, Some(f), w!("Progman"), None) } {
        if a_nous(x) {
            v.push(x);
        }
        f = x;
    }
    v
}
pub fn programme(f: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
    pid
}
/// Depuis combien de secondes la personne a ouvert sa session.
fn age_de_la_session() -> Option<u64> {
    let (mut t, mut n) = (PWSTR::null(), 0);
    unsafe {
        WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfo, &mut t, &mut n).ok()?;
        let i = (n as usize >= size_of::<WTSINFOW>()).then(|| std::ptr::read_unaligned(t.0 as *const WTSINFOW));
        WTSFreeMemory(t.0 as _);
        let i = i.filter(|i| i.LogonTime > 0)?;
        Some((i.CurrentTime.saturating_sub(i.LogonTime).max(0) / 10_000_000) as u64)
    }
}
/// Lancer ou fermer le vrai Explorateur n'est permis que sur le bureau de la personne, et jamais à une version d'essai.
pub fn le_vrai_bureau() -> bool {
    cfg!(not(any(test, feature = "scenario"))) && explorateur::bureau().eq_ignore_ascii_case("Default")
}
/// Depuis quand l'Explorateur manque, vu de ce programme.
static MANQUE: Mutex<Option<Instant>> = Mutex::new(None);
/// L'Explorateur est là, ou il vient d'être relancé et il est revenu. Absent depuis peu, il est laissé tranquille : un autre programme le redémarre peut-être.
pub fn relancer_si_absent(ms: u64) -> bool {
    // Sur un bureau d'essai, celui de la personne n'a rien à voir avec nous.
    if !le_vrai_bureau() {
        return true;
    }
    let la = explorateur_la();
    // Prié de partir, il est peut-être sur le point de le faire : il ne compte qu'une fois sûr qu'il reste.
    if la && (ancien::va_partir() || ancien::la()) {
        return remettre_l_explorateur(ms);
    }
    let depuis = {
        let mut m = MANQUE.lock().unwrap_or_else(|e| e.into_inner());
        if la {
            *m = None;
        }
        m.get_or_insert_with(Instant::now).elapsed()
    };
    if la {
        *MANQUE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        est_revenu();
        return true;
    }
    if depuis < ABSENT {
        return false;
    }
    // Ce qui est à nous s'en va d'abord : le reste ne l'est pas.
    if crate::magasin::ecarter() && gardee_par_un_inconnu() {
        return false;
    }
    if a_relancer() {
        noter("l'Explorateur manque : il est relancé");
    }
    remettre_l_explorateur(ms)
}
/// Ce qui se perdrait si l'Explorateur partait maintenant.
fn retenu(deja_parti: bool) -> Option<Pourquoi> {
    let lui = barres().first().map_or(0, |f| programme(HWND(*f as _)));
    let mut r = None;
    for f in fenetres::toutes() {
        let h = HWND(f as _);
        // Une copie peut se faire sur un autre bureau virtuel.
        let copie = fenetres::classe(h) == "OperationStatusWindow";
        // Un dossier ou une application du Store sur un autre bureau de Windows se perdrait tout autant.
        let compte = || matches!(fenetres::classe(h).as_str(), "CabinetWClass" | "ExploreWClass" | "ApplicationFrameWindow") && crate::bureaux_windows::sur_un_autre(h);
        if !crate::cachette::ouverte(h) || !copie && fenetres::masquee(h) && !compte() {
            continue;
        }
        match fenetres::classe(h).as_str() {
            "OperationStatusWindow" => return Some(Pourquoi::Copie),
            "CabinetWClass" | "ExploreWClass" => r = Some(Pourquoi::Dossiers),
            // Les propriétés d'un fichier, une question posée par l'Explorateur.
            "#32770" if programme(h) == lui => r = Some(Pourquoi::Dossiers),
            // L'Explorateur les ferme en partant (mesuré), avec ce qui n'y est pas enregistré. Masquée, elle est sur un autre bureau de Windows.
            "ApplicationFrameWindow" => r = r.or(Some(Pourquoi::Magasin)),
            _ => {}
        }
    }
    if r.is_none() && !deja_parti {
        r = age_de_la_session().is_some_and(|a| crate::demarrage::en_cours(a, lui)).then_some(Pourquoi::Demarrage);
    }
    let r = r.or_else(|| crate::bureaux_ici::retives().then_some(Pourquoi::Bureaux));
    // En dernier : c'est ce qui dure.
    r.or_else(|| crate::fond::anime().then_some(Pourquoi::Fond))
}

// ------------------------------------------------------------ Prendre et rendre ------

impl Interface {
    fn passer(&mut self, e: Etat) {
        if self.etat != e {
            (self.etat, self.depuis) = (e, Instant::now());
        }
    }
    /// Être prévenu si l'Explorateur s'arrête, tant que c'est lui qui tient l'interface.
    fn guetter(&mut self) {
        let lui = if matches!(self.etat, Etat::Depart | Etat::Tenue | Etat::Retour) { 0 } else { barres().first().map_or(0, |f| programme(HWND(*f as _))) };
        if self.guet.as_ref().map_or(0, |g| g.0) == lui {
            return;
        }
        self.ne_plus_guetter();
        if lui != 0 {
            if let Ok(p) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, lui) } {
                self.guet = Some((lui, p, Attente::nouvelle(p, self.chef, M_BUREAU, bureau::PLUS_D_EXPLORATEUR)));
            }
        }
    }
    fn ne_plus_guetter(&mut self) {
        if let Some((_, p, a)) = self.guet.take() {
            drop(a);
            let _ = unsafe { CloseHandle(p) };
        }
    }
    fn ouvrir_le_bureau(&mut self) -> bool {
        let r = std::env::current_exe().and_then(|e| {
            Command::new(e)
                .args(["--bureau", &std::process::id().to_string(), &(self.chef.0 as isize).to_string(), "--langue", if langue::anglais() { "en" } else { "fr" }, "--donnees"])
                .arg(lieux::donnees())
                .spawn()
        });
        match r {
            Ok(enfant) => {
                let veille = Attente::nouvelle(HANDLE(enfant.as_raw_handle() as _), self.chef, M_BUREAU, 0);
                self.bureau = Some(Bureau { enfant, f: HWND::default(), _veille: veille, prie: false });
                true
            }
            Err(e) => {
                noter(&format!("le bureau n'a pas pu s'ouvrir : {e}"));
                false
            }
        }
    }
    /// Ferme notre bureau. Sa fenêtre s'en va tout de suite ; son programme, lui, finit seul la copie ou la question qu'il a en cours
    /// (voir `bureau::finir_ce_qui_reste`). Il est à nous : s'il est figé, il est arrêté. Faux : figé, mais en train de copier.
    fn fermer_le_bureau(&mut self) -> bool {
        self.fermer_le_premier() && {
            self.bureau = self.bureau.take().and_then(Bureau::fermer);
            self.bureau.is_none()
        }
    }
    fn fermer_le_premier(&mut self) -> bool {
        self.premier = self.premier.take().and_then(Bureau::fermer);
        self.premier.is_none()
    }
    fn lacher_l_explorateur(&mut self) {
        if !self.explorateur.is_invalid() {
            let _ = unsafe { CloseHandle(std::mem::take(&mut self.explorateur)) };
        }
    }
    /// L'Explorateur ne part pas : sa barre reste seulement cachée, comme avant.
    fn renoncer(&mut self, pourquoi: &str) {
        noter(&format!("{pourquoi} : la barre de Windows reste seulement cachée"));
        self.fermer_le_bureau();
        self.lacher_l_explorateur();
        ancien::oublier();
        secours::noter_interface(false);
        self.passer(Etat::Garde);
    }
    /// L'Explorateur revient ; la suite se fait pas à pas (voir `un_pas`), même s'il est déjà là.
    fn faire_revenir(&mut self) {
        if self.revenir(0) {
            self.passer(Etat::Retour);
        }
        unsafe { SetTimer(Some(self.chef), crate::T_INTERFACE, 150, None) };
    }
    /// Le départ a commencé, ou il est fini : l'Explorateur doit revenir. Vrai quand il est là.
    fn revenir(&mut self, ms: u64) -> bool {
        self.passer(Etat::Retour);
        crate::magasin::rendre();
        if tenue() || self.bureau.is_some() {
            // Tant que l'ancien vit, notre bureau garde la place : le nouveau se figerait.
            // Il s'en va peut-être seulement maintenant : le temps donné sert d'abord à le voir partir.
            let limite = Instant::now() + Duration::from_millis(ms);
            while ancien::va_partir() && Instant::now() < limite {
                patienter(60, None, || false);
            }
            if !ancien::ecarter() || !self.fermer_le_bureau() {
                return false;
            }
            TENUE.store(false, Ordering::Relaxed);
            crate::coulisses::rendre(self.chef);
            self.lacher_l_explorateur();
        }
        if !remettre_l_explorateur(ms) {
            return false;
        }
        bords::oublier();
        secours::noter_interface(false);
        self.passer(Etat::Non);
        true
    }
}

impl Interface {
    /// Après une coupure, Windows relance l'Explorateur de lui-même. Nous avons pris le bureau pendant qu'il s'ouvrait : il ne lui reste que sa
    /// barre et un dossier ouvert pour rien. Il est prié de repartir, comme au premier départ ; notre bureau ne bouge pas.
    fn faire_repartir(&mut self) {
        let bureau = unsafe { GetShellWindow() };
        let Some(barre) = barres().first().map(|f| HWND(*f as _)).filter(|_| le_vrai_bureau() && !bureau.is_invalid() && a_nous(bureau)) else { return };
        let lui = programme(barre);
        if tombe_trop(&mut self.chutes, Instant::now()) {
            noter("l'Explorateur revient sans cesse prendre sa barre : il reste");
            self.echecs = ECHECS;
            return self.faire_revenir();
        }
        noter(&format!("l'Explorateur s'est ouvert en même temps que notre bureau (programme {lui}) : il n'a que sa barre, il repart"));
        self.lacher_l_explorateur();
        self.explorateur = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, lui) }.unwrap_or_default();
        ancien::noter_le_depart(lui);
        let _ = unsafe { PostMessageW(Some(barre), QUITTER, WPARAM(0), LPARAM(0)) };
        self.passer(Etat::Depart);
        unsafe { SetTimer(Some(self.chef), crate::T_INTERFACE, 60, None) };
    }
}

/// La session s'ouvre sans l'Explorateur : personne n'est à faire partir, la place est vide (voir `depart`).
static VIDE: AtomicBool = AtomicBool::new(false);
/// `--sans-explorateur` : dit si la barre doit bien le remplacer. À appeler une fois, avant d'ouvrir quoi que ce soit.
pub fn place_vide() -> bool {
    use crate::reglages::{Champ, Reglages};
    let r = Reglages::lire(lieux::reglages());
    if !le_vrai_bureau() || !r.oui(Champ::Remplacer) || r.oui(Champ::Explorateur) {
        return false;
    }
    let vide = || unsafe { GetShellWindow() }.is_invalid() && barres().is_empty();
    if crate::magasin::liberer_la_place(vide, crate::remplacer::tenue() || crate::veilleur::la_barre().is_some()) {
        secours::session_neuve();
        crate::depart_panneau::OUVERTE_PAR_LUI.store(true, Ordering::Relaxed);
        VIDE.store(true, Ordering::Relaxed);
    }
    true
}
impl Interface {
    /// Comme à la fin d'un départ réussi : noté pour le secours d'abord, puis notre bureau s'ouvre, et prend la place dès qu'il est prêt.
    fn prendre_la_place_vide(&mut self) {
        TENUE.store(true, Ordering::Relaxed);
        self.passer(Etat::Tenue);
        cacher_les_reduites();
        if !secours::noter_interface(true) || !self.ouvrir_le_bureau() {
            noter("la place vide n'a pas pu être prise : l'Explorateur revient");
            self.echecs = ECHECS;
            self.faire_revenir();
        }
    }
}

/// La barre remplace celle de Windows : l'Explorateur doit-il partir aussi ? Appelé à chaque accord, sans effet si c'est déjà en route.
pub fn vouloir(chef: HWND, oui: bool) {
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return };
        i.chef = chef;
        match i.etat {
            Etat::Non if oui => {
                RENONCE.store(false, Ordering::Relaxed);
                (i.echecs, i.chutes) = (0, vec![]);
                if VIDE.swap(false, Ordering::Relaxed) {
                    i.prendre_la_place_vide();
                } else {
                    i.passer(Etat::Attend(None));
                }
            }
            // « Garder le bureau de Windows » vient d'être choisi.
            Etat::Attend(_) | Etat::Garde | Etat::Prepare if !oui => {
                i.fermer_le_bureau();
                i.passer(Etat::Non);
            }
            Etat::Depart | Etat::Tenue if !oui => {
                crate::bureaux_ici::tout_remontrer(); // il revient pour de bon, avec ses propres bureaux
                i.revenir(0);
            }
            // Revenu sans nous le demander : il n'y a plus à le remplacer, seulement à le cacher.
            Etat::Tenue if explorateur_la() => {
                noter("l'Explorateur est revenu tout seul");
                TENUE.store(false, Ordering::Relaxed);
                crate::coulisses::rendre(chef);
                i.fermer_le_bureau();
                bords::oublier();
                secours::noter_interface(false);
                i.echecs += 1;
                i.pas_avant = Some(Instant::now() + Duration::from_secs(60));
                let suite = if i.echecs < ECHECS { Etat::Attend(None) } else { Etat::Garde };
                i.passer(suite);
            }
            Etat::Tenue => i.faire_repartir(),
            _ => {}
        }
        i.guetter();
        let absent = !matches!(i.etat, Etat::Depart | Etat::Tenue | Etat::Retour) && !explorateur_la();
        if absent || i.etat != Etat::Non && i.etat != Etat::Tenue && i.etat != Etat::Garde {
            unsafe { SetTimer(Some(chef), crate::T_INTERFACE, 50, None) };
        }
    });
}
/// Un pas de plus. Rend le temps jusqu'au prochain, et ce qu'il faut ouvrir maintenant que l'Explorateur est là.
pub fn avancer() -> (Option<u32>, Option<String>) {
    let (suite, a_ouvrir) = un_pas();
    // L'ancien Explorateur est regardé jusqu'à sa fin, même si un autre est revenu entre-temps.
    let lui = if matches!(etat(), Etat::Depart | Etat::Retour) { None } else { ancien::avancer() };
    (suite.into_iter().chain(lui).min(), a_ouvrir)
}
fn un_pas() -> (Option<u32>, Option<String>) {
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return (Some(200), None) };
        let i = &mut *i;
        // Quel que soit le mode, la personne ne reste jamais sans barre ni bureau de Windows quand nous ne tenons pas leur place.
        if !matches!(i.etat, Etat::Depart | Etat::Tenue | Etat::Retour) && crate::remplacer::actif() {
            if !relancer_si_absent(0) {
                if i.etat == Etat::Prepare {
                    i.fermer_le_bureau();
                    i.passer(Etat::Attend(None));
                }
                return (Some(500), None);
            }
            i.guetter();
        }
        let suite = match i.etat {
            Etat::Non | Etat::Tenue | Etat::Garde => None,
            Etat::Attend(_) => {
                match &i.a_ouvrir {
                    Some((_, Some(t))) if Instant::now() >= *t => {
                        i.pas_avant = Some(Instant::now() + Duration::from_secs(25));
                        return (Some(1000), i.a_ouvrir.take().map(|a| a.0));
                    }
                    Some(_) => return (Some(300), None),
                    None => {}
                }
                if i.pas_avant.is_some_and(|t| Instant::now() < t) {
                    return (Some(1000), None);
                }
                if barres().first().is_some_and(|f| crate::traycompact::trop_recent(programme(HWND(*f as _)))) {
                    return (Some(1000), None);
                }
                // Figé, il n'entendrait pas qu'on lui demande de partir. Un plus ancien le retient peut-être.
                if le_vrai_bureau() && !reveiller(300, false) {
                    return (Some(1500), None);
                }
                let r = retenu(i.pas_avant.is_some()).or(i.fond.0.is_some_and(|t| t.elapsed() < S_INSTALLER).then_some(Pourquoi::Fond));
                if i.etat != Etat::Attend(r) {
                    if let Some(p) = r {
                        noter(&format!("l'Explorateur garde sa place pour l'instant : {p:?}"));
                        // Il s'était accroché à notre bureau, qui s'est fermé : c'est à cette annonce que ces programmes recommencent.
                        if p == Pourquoi::Fond && i.fond.0.is_some_and(|t| t.elapsed() < S_INSTALLER) {
                            crate::plateau::demander_les_icones();
                        }
                    }
                    i.passer(Etat::Attend(r));
                }
                if let Some(p) = r {
                    // Son retour dure : il reprend ses raccourcis, et les fenêtres des bureaux de la barre ne se retrouveraient plus au clavier.
                    if crate::bureaux_ici::etat().0 > 1 && i.pas_avant.is_some_and(|t| t.elapsed() > RETOUR_COURT) {
                        crate::bureaux_ici::tout_remontrer();
                    }
                    return (Some(if p == Pourquoi::Fond { 10_000 } else { 2000 }), None);
                }
                // Il se rouvre : personne ne saurait relancer l'Explorateur d'ici là.
                if !crate::remplacer::gardee() {
                    return (Some(1000), None);
                }
                if i.ouvrir_le_bureau() {
                    i.passer(Etat::Prepare);
                    Some(8000) // il prévient quand il est prêt
                } else {
                    i.renoncer("pas de bureau à mettre à la place de celui de l'Explorateur");
                    None
                }
            }
            Etat::Prepare if i.bureau.as_ref().is_some_and(|b| !b.f.is_invalid()) => {
                if let Some(p) = retenu(true) {
                    i.fermer_le_bureau();
                    i.passer(Etat::Attend(Some(p)));
                    return (Some(2000), None);
                }
                let Some(barre) = barres().first().copied() else {
                    i.renoncer("la barre de l'Explorateur a disparu");
                    return (None, None);
                };
                match crate::bureaux_ici::ramener_celles_de_windows() {
                    crate::bureaux_ici::Ramenees::Toutes => {}
                    crate::bureaux_ici::Ramenees::Encore(ms) => return (Some(ms), None),
                    crate::bureaux_ici::Ramenees::Jamais => {
                        i.fermer_le_bureau();
                        i.passer(Etat::Attend(Some(Pourquoi::Bureaux)));
                        return (Some(2000), None);
                    }
                }
                i.explorateur = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, programme(HWND(barre as _))) }.unwrap_or_default();
                ancien::noter_le_depart(programme(HWND(barre as _)));
                // Noté avant de le demander : si tout s'arrête là, le secours sait qu'il faut le relancer.
                if !secours::noter_interface(true) {
                    i.renoncer("le secours ne peut rien noter");
                } else if let Err(e) = unsafe { PostMessageW(Some(HWND(barre as _)), QUITTER, WPARAM(0), LPARAM(0)) } {
                    i.renoncer(&format!("l'Explorateur n'a pas entendu : {e}"));
                } else {
                    i.passer(Etat::Depart);
                }
                Some(60)
            }
            Etat::Prepare => {
                if i.depuis.elapsed() > Duration::from_secs(8) {
                    i.renoncer("notre bureau met trop longtemps à s'ouvrir");
                }
                Some(500)
            }
            Etat::Depart => {
                let sorti = !i.explorateur.is_invalid() && unsafe { WaitForSingleObject(i.explorateur, 0) } == WAIT_OBJECT_0;
                // Sans barre, mais encore avec son bureau, il tient toujours la place : la nôtre serait refusée.
                let bureau = unsafe { GetShellWindow() };
                let vide = barres().is_empty() && (bureau.is_invalid() || a_nous(bureau));
                if vide && (sorti || i.depuis.elapsed() > FANTOME) {
                    if !sorti {
                        noter("la barre et le bureau de l'Explorateur sont fermés, mais son programme ne s'est pas arrêté : il est surveillé");
                    }
                    i.lacher_l_explorateur();
                    TENUE.store(true, Ordering::Relaxed);
                    i.passer(Etat::Tenue);
                    cacher_les_reduites();
                    match i.bureau.as_ref().map(|b| b.f) {
                        Some(f) => _ = unsafe { PostMessageW(Some(f), bureau::PRENDRE, WPARAM(0), LPARAM(0)) },
                        // Arrêté pendant ce départ : il en faut un autre, qui dira quand il est prêt.
                        None if i.ouvrir_le_bureau() => {}
                        None => {
                            i.echecs = ECHECS;
                            i.faire_revenir();
                            return (Some(150), None);
                        }
                    }
                    return (None, None);
                }
                // Il s'est figé en partant, ou n'a fermé que son bureau ou sa barre : la personne n'aurait plus ni l'un ni l'autre.
                if i.depuis.elapsed() > MI_CHEMIN && ancien::la() {
                    // Occupé à une copie ou à une question, il n'est pas arrêté : notre bureau et notre barre restent devant jusque-là.
                    return (Some(if ancien::ecarter() { 60 } else { 1500 }), None);
                }
                // Tant qu'il n'est pas sûr qu'il reste, il peut encore partir : notre bureau ne se ferme pas avant.
                if i.depuis.elapsed() > MI_CHEMIN && !ancien::va_partir() && (explorateur_la() || i.depuis.elapsed() > DEPART) {
                    i.renoncer("l'Explorateur ne part pas");
                    return (None, None);
                }
                Some(if i.depuis.elapsed() > MI_CHEMIN { 300 } else { 60 })
            }
            Etat::Retour => {
                if !i.revenir(0) {
                    return (Some(if ancien::occupe().is_some() { 1500 } else { 150 }), None);
                }
                // Encore un instant : le menu et les applications du Store arrivent après la barre.
                if let Some(a) = &mut i.a_ouvrir {
                    a.1 = Some(Instant::now() + PRET_A_OUVRIR);
                }
                i.pas_avant = Some(Instant::now() + Duration::from_secs(5));
                // Un programme le redemande sans fin et ne s'installe jamais, ou notre bureau ne tient pas : pas d'allers et retours.
                let reste = i.fond.1 > 3 || i.echecs >= ECHECS;
                if reste {
                    crate::bureaux_ici::tout_remontrer();
                }
                i.passer(if reste { Etat::Garde } else { Etat::Attend(None) });
                i.guetter();
                return (Some(500), None);
            }
        };
        (suite, None)
    })
}
/// Notre bureau parle. Vrai s'il tient l'interface depuis cet instant.
pub fn le_bureau_dit(quoi: usize, f: isize) -> bool {
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return false };
        let i = &mut *i;
        match quoi {
            bureau::PLUS_D_EXPLORATEUR => {
                let fin = i.guet.as_ref().map_or((0, 0), |g| {
                    let mut c = 0;
                    let _ = unsafe { GetExitCodeProcess(g.1, &mut c) };
                    (g.0, c)
                });
                i.ne_plus_guetter();
                if !matches!(i.etat, Etat::Depart | Etat::Tenue | Etat::Retour) {
                    noter(&format!("l'Explorateur s'est arrêté sans que nous l'ayons demandé (programme {}, code {:#x})", fin.0, fin.1));
                    // 0 et 1 : il a été fermé ou arrêté exprès.
                    if fin.1 > 1 {
                        i.arrets.push(Instant::now());
                    }
                    unsafe { SetTimer(Some(i.chef), crate::T_INTERFACE, 500, None) };
                }
            }
            bureau::PRET => {
                if let Some(b) = &mut i.bureau {
                    b.f = HWND(f as _);
                }
                if crate::magasin::pretee() {
                    // La place est prêtée au programme de Windows qui montre les applications du Store.
                    i.second_pret = Some(Instant::now());
                    let _ = unsafe { PostMessageW(Some(HWND(f as _)), bureau::ACCOMPAGNER, WPARAM(0), LPARAM(0)) };
                } else if i.etat == Etat::Tenue {
                    // Rouvert après un arrêt : la place est déjà libre.
                    let _ = unsafe { PostMessageW(Some(HWND(f as _)), bureau::PRENDRE, WPARAM(0), LPARAM(0)) };
                } else {
                    unsafe { SetTimer(Some(i.chef), crate::T_INTERFACE, 10, None) };
                }
            }
            bureau::TENU if crate::bureaux_ici::perdue() => {
                noter("une fenêtre d'un autre bureau de Windows est restée masquée : l'Explorateur revient, et reste");
                i.echecs = ECHECS;
                i.faire_revenir();
            }
            bureau::TENU => {
                crate::coulisses::prendre(i.chef);
                i.faire_repartir();
                bords::verifier();
                return true;
            }
            bureau::PEINT => i.second_peint = true,
            bureau::PLUS_D_HOTE => return false, // voir `magasin::mort`
            bureau::FOND_ANIME if i.etat == Etat::Tenue => {
                i.fond = (Some(Instant::now()), i.fond.1 + 1);
                noter("un fond d'écran animé demande le bureau de Windows : l'Explorateur revient, et reste tant qu'il est ouvert");
                i.faire_revenir();
            }
            bureau::FOND_ANIME => {}
            _ if i.etat == Etat::Tenue => {
                // Refusé par Windows : il est ouvert pour rien, et se ferme. Arrêté : rouvert, mais pas sans fin.
                let refuse = quoi == bureau::REFUSE;
                let code = if refuse { None } else { i.bureau.take().and_then(|mut b| b.enfant.try_wait().ok().flatten()).and_then(|c| c.code()) };
                let trop = tombe_trop(&mut i.chutes, Instant::now());
                let plante = code.is_some_and(|c| c != bureau::FIN_VOULUE) && !crate::magasin::pretee();
                if plante {
                    // Windows relance déjà l'Explorateur de lui-même.
                    secours::noter_relance();
                }
                // Après une coupure, Windows relance l'Explorateur de lui-même : il a pu prendre la place juste avant nous. Il finit de
                // s'ouvrir, puis repart comme d'habitude. Compté avec les arrêts : pas d'allers et retours sans fin.
                let prise = unsafe { GetShellWindow() };
                if refuse && !trop && !prise.is_invalid() && !a_nous(prise) {
                    noter(&format!("la place du bureau est déjà prise (programme {}) : il finit de s'ouvrir, et la barre la reprendra ensuite", programme(prise)));
                    i.faire_revenir();
                } else if refuse || trop || !plante && !i.ouvrir_le_bureau() {
                    noter(&format!("notre bureau ne tient pas (code {:#x}) : l'Explorateur revient, et reste", code.unwrap_or(0)));
                    i.echecs = ECHECS;
                    i.faire_revenir();
                } else if plante {
                    // Il repartira juste après.
                    noter(&format!("le bureau s'est arrêté (code {:#x}) : l'Explorateur revient un moment", code.unwrap_or(0)));
                    i.faire_revenir();
                }
            }
            bureau::REFUSE => {}
            _ => {
                i.bureau = None;
                if matches!(i.etat, Etat::Prepare) {
                    i.renoncer("notre bureau s'est arrêté");
                }
            }
        }
        false
    })
}
/// Un second bureau s'ouvre devant le nôtre, sans prendre la place (voir `magasin`).
pub fn second_bureau() -> bool {
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return false };
        if i.etat != Etat::Tenue || i.premier.is_some() || i.bureau.as_ref().is_none_or(|b| b.f.is_invalid()) {
            return false;
        }
        // Ses icônes d'abord : le second les lit là où le premier les écrit.
        if let Some(b) = i.bureau.as_mut() {
            b._veille = None;
            unsafe { SendMessageTimeoutW(b.f, bureau::GARDER, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None) };
        }
        i.premier = i.bureau.take();
        (i.second_pret, i.second_peint) = (None, false);
        i.ouvrir_le_bureau() || {
            i.bureau = i.premier.take();
            false
        }
    })
}
/// Depuis quand le second est ouvert, et s'il se voit déjà.
pub fn second_pret() -> Option<(Duration, bool)> {
    ICI.with(|i| i.try_borrow().ok().and_then(|i| Some((i.second_pret?.elapsed(), i.second_peint))))
}
/// Le premier s'en va : la place du bureau de Windows se libère. Sa copie en cours, elle, continue.
pub fn premier_parti() -> bool {
    ICI.with(|i| i.try_borrow_mut().is_ok_and(|mut i| i.fermer_le_premier()))
}
/// Il a une copie en cours, et ne s'en va pas avant.
pub fn premier_copie() -> bool {
    ICI.with(|i| i.try_borrow().is_ok_and(|i| i.premier.is_some()))
}
fn dire_au_bureau(quoi: u32) {
    ICI.with(|i| {
        if let Some(b) = i.try_borrow().ok().as_ref().and_then(|i| i.bureau.as_ref()).filter(|b| !b.f.is_invalid()) {
            let _ = unsafe { PostMessageW(Some(b.f), quoi, WPARAM(0), LPARAM(0)) };
        }
    });
}
/// Notre bureau fait son travail, sans être celui de Windows.
pub fn accompagner() {
    dire_au_bureau(bureau::ACCOMPAGNER);
}
/// Le programme des applications du Store s'est mal arrêté : Windows relance déjà l'Explorateur de lui-même, qui repartira juste après.
pub fn revient_seul() {
    ICI.with(|i| {
        if let Ok(mut i) = i.try_borrow_mut() {
            secours::noter_relance();
            i.faire_revenir();
        }
    });
}
/// La place est libre de nouveau : elle est à lui.
pub fn reprendre_la_place() {
    if tenue() {
        dire_au_bureau(bureau::PRENDRE);
    }
}
/// Ouvre ce qui ne se montre pas sans l'Explorateur : avec le programme de Windows fait pour ça, sinon avec lui.
pub fn faire_revenir_pour(quoi: &str) {
    if quoi.starts_with("touche:") || !crate::magasin::ouvrir(quoi) {
        par_l_explorateur(quoi);
    }
}
/// L'Explorateur revient un moment pour ouvrir ce qui ne s'ouvre pas sans lui, puis repartira.
pub fn par_l_explorateur(quoi: &str) {
    ICI.with(|i| {
        if let Ok(mut i) = i.try_borrow_mut() {
            i.a_ouvrir = Some((quoi.into(), None));
            i.faire_revenir();
        }
    });
}
/// Tout rendre à l'Explorateur, en l'attendant `ms` au plus. Vrai quand il tient de nouveau l'interface.
pub fn rendre(ms: u64) -> bool {
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return false };
        i.a_ouvrir = None;
        match i.etat {
            Etat::Depart | Etat::Tenue | Etat::Retour => i.revenir(ms),
            _ => {
                i.fermer_le_bureau();
                i.ne_plus_guetter();
                i.passer(Etat::Non);
                relancer_si_absent(ms)
            }
        }
    })
}
/// La session de Windows se ferme : ne surtout pas relancer l'Explorateur pendant ce temps.
pub fn finir_avec_la_session() {
    ICI.with(|i| {
        if let Ok(mut i) = i.try_borrow_mut() {
            TENUE.store(false, Ordering::Relaxed);
            i.fermer_le_bureau();
            i.passer(Etat::Non);
        }
    });
    secours::noter_interface(false);
}

/// Relance l'Explorateur s'il manque, et attend `ms` au plus qu'il tienne sa barre et son bureau. De n'importe lequel de nos programmes.
pub fn remettre_l_explorateur(ms: u64) -> bool {
    let debut = Instant::now();
    // Prié de partir, il n'est pas revenu : il n'a pas encore fini de s'en aller.
    let part = explorateur_la() && ancien::va_partir() && {
        while ancien::va_partir() && debut.elapsed() < Duration::from_millis(ms) {
            patienter(60, None, || false);
        }
        ancien::va_partir()
    };
    if part {
        return false;
    }
    // Figé avec sa barre et son bureau, il partira en se réveillant : il est écarté comme les autres.
    if explorateur_la() && !ancien::la() {
        return reveiller(ms, true);
    }
    // Il tient la place du bureau de Windows : à côté de lui, l'Explorateur n'ouvrirait qu'un dossier.
    if !crate::magasin::ecarter() || gardee_par_un_inconnu() {
        return false;
    }
    // L'ancien d'abord, et notre bureau reste ouvert jusque-là : à côté de lui, le nouveau se figerait.
    if !ancien::ecarter() {
        return false;
    }
    // Tant que notre bureau est là, un Explorateur relancé n'ouvrirait qu'un dossier.
    let notre = unsafe { GetShellWindow() };
    if !notre.is_invalid() && a_nous(notre) {
        let _ = unsafe { PostMessageW(Some(notre), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        if !patienter(2000, None, || unsafe { GetShellWindow() }.is_invalid()) {
            if !arreter_le_notre(programme(notre)) {
                return false;
            }
            patienter(1000, None, || unsafe { GetShellWindow() }.is_invalid());
        }
    }
    // Le bureau de l'Explorateur sans sa barre : elle arrive, ou elle n'arrivera plus. Un autre à côté n'ouvrirait qu'un dossier.
    let reste = unsafe { GetShellWindow() };
    if !reste.is_invalid() && !a_nous(reste) && !ancien::ecarter_sans_barre(programme(reste)) {
        return patienter(ms, None, explorateur_la) && reveiller(ms, true);
    }
    if a_relancer() {
        // Le dernier n'est pas revenu : un autre, sans barre ni bureau, tient peut-être encore la place.
        if ESSAIS.fetch_add(1, Ordering::Relaxed) > 0 {
            ancien::ecarter_les_fantomes();
        }
        secours::noter_relance();
        // Windows le relance parfois lui-même quand notre bureau se ferme : un second n'ouvrirait qu'un dossier.
        crate::plateau::laisser_naitre();
        if !patienter(400, None, || !barres().is_empty()) {
            if let Some(n) = crate::veilleur::inconnu(&secours::fichier()) {
                crate::veilleur::noter_l_essai(&secours::fichier(), n);
            }
            lancer_l_explorateur();
        }
    }
    // Il recalcule sa grille en revenant. Celui qui remet les icônes l'attend s'il n'est pas encore là.
    crate::icones::remettre();
    patienter(ms.saturating_sub(debut.elapsed().as_millis() as u64), None, explorateur_la) && reveiller(ms.saturating_sub(debut.elapsed().as_millis() as u64), true)
}
/// Depuis quand la barre de Windows, revenue, ne répond pas : son programme, l'heure, et si nous avons déjà cherché qui la retient.
static MUET: Mutex<Option<(u32, Instant, bool)>> = Mutex::new(None);
pub fn muette() -> bool {
    MUET.lock().is_ok_and(|m| m.is_some())
}
/// La barre de Windows est là, mais répond-elle ? Sinon, ce qui la retient est arrêté, et en dernier recours elle aussi.
/// `la_notre` : c'est nous qui l'avons relancée. Sinon, elle n'est jamais arrêtée, elle a peut-être ses raisons d'être occupée.
pub fn reveiller(ms: u64, la_notre: bool) -> bool {
    let Some(f) = barres().first().map(|f| HWND(*f as _)) else { return false };
    let lui = programme(f);
    let repond = unsafe { SendMessageTimeoutW(f, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, ms.clamp(300, 1000) as u32, None) }.0 != 0;
    let mut m = MUET.lock().unwrap_or_else(|e| e.into_inner());
    if repond || !le_vrai_bureau() {
        *m = None;
        est_revenu();
        return true;
    }
    let (_, depuis, cherche) = m.take().filter(|m| m.0 == lui).unwrap_or((lui, Instant::now(), false));
    let muette = depuis.elapsed();
    if muette > PERDUE && la_notre {
        noter("la nouvelle barre de Windows reste figée : son Explorateur est arrêté, un autre va s'ouvrir");
        ancien::arreter_le_fige(lui);
        return false;
    }
    let chercher = muette > MUETTE && !cherche;
    if chercher && ancien::ecarter() {
        ancien::ecarter_les_autres(lui);
    }
    *m = Some((lui, depuis, cherche || chercher));
    false
}
/// Notre bureau, figé, finit-il une copie ou attend-il une réponse ?
fn travaille(pid: u32, p: HANDLE) -> bool {
    ancien::occupation(pid).is_some() || nos_bureaux().into_iter().any(|f| programme(f) == pid && bureau::copie_figee(f, p)) || ancien::copie(p)
}
/// Un programme figé, seulement si c'est le nôtre. Faux : une copie ou une question y est en cours, il est laissé.
pub fn arreter_le_notre(pid: u32) -> bool {
    let nous = std::env::current_exe().unwrap_or_default();
    if pid == 0 || pid == std::process::id() || !fenetres::chemin(pid).is_some_and(|c| nous.as_os_str().eq_ignore_ascii_case(&c)) {
        return true;
    }
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let libre = !travaille(pid, p);
        if libre {
            let _ = TerminateProcess(p, bureau::FIN_VOULUE as u32);
        }
        let _ = CloseHandle(p);
        libre
    }
}
/// Avec l'environnement d'une session neuve : tout ce que la personne ouvrira ensuite hérite du sien.
fn lancer_l_explorateur() {
    // Windows s'arrête ou la session se ferme : ce n'est plus le moment.
    if !le_vrai_bureau() || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 {
        return;
    }
    let dossier = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut c = Command::new(std::path::Path::new(&dossier).join("explorer.exe"));
    if let Some(v) = environnement() {
        c.env_clear().envs(v);
    }
    // Rien de nous ne doit rester accroché à lui : il vivra bien plus longtemps.
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    if let Err(e) = c.spawn() {
        noter(&format!("l'Explorateur n'a pas pu être relancé : {e}"));
    }
}
pub fn environnement() -> Option<Vec<(String, String)>> {
    unsafe {
        let (mut jeton, mut bloc) = (HANDLE::default(), std::ptr::null_mut());
        OpenProcessToken(GetCurrentProcess(), windows::Win32::Security::TOKEN_QUERY | windows::Win32::Security::TOKEN_DUPLICATE, &mut jeton).ok()?;
        let r = CreateEnvironmentBlock(&mut bloc, Some(jeton), false);
        let _ = CloseHandle(jeton);
        r.ok()?;
        let (mut v, mut p) = (vec![], bloc as *const u16);
        while *p != 0 {
            let l = PCWSTR(p).to_string().unwrap_or_default();
            p = p.add(PCWSTR(p).len() + 1);
            // « =C: » et ses semblables ne sont pas de vraies variables.
            if let Some((n, x)) = l.split_once('=').filter(|x| !x.0.is_empty()) {
                v.push((n.to_string(), x.to_string()));
            }
        }
        let _ = DestroyEnvironmentBlock(bloc);
        (v.len() > 5).then_some(v)
    }
}
/// Sans l'Explorateur, une fenêtre réduite deviendrait une petite barre de titre posée en bas du bureau.
fn cacher_les_reduites() {
    unsafe {
        let taille = size_of::<MINIMIZEDMETRICS>() as u32;
        let mut m = MINIMIZEDMETRICS { cbSize: taille, ..Default::default() };
        if SystemParametersInfoW(SPI_GETMINIMIZEDMETRICS, taille, Some(&mut m as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok() && m.iArrange.0 & ARW_HIDE == 0 {
            m.iArrange.0 |= ARW_HIDE;
            let _ = SystemParametersInfoW(SPI_SETMINIMIZEDMETRICS, taille, Some(&mut m as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Dit à la personne, dans les deux langues, et avant tout le reste.
    #[test]
    fn un_inconnu_se_dit() {
        assert!(!gardee_par_un_inconnu() && mot() != Some(INCONNU_LA) && !inconnu_a_dire());
        INCONNU.store(true, Ordering::Relaxed);
        let (dit, montre) = (mot(), [inconnu_a_dire(), inconnu_a_dire()]);
        INCONNU.store(false, Ordering::Relaxed);
        let parti = inconnu_a_dire();
        INCONNU.store(true, Ordering::Relaxed);
        let revenu = inconnu_a_dire();
        INCONNU.store(false, Ordering::Relaxed);
        INCONNU_DIT.store(false, Ordering::Relaxed);
        assert_eq!(dit, Some(INCONNU_LA));
        assert_eq!((montre, parti, revenu), ([true, false], false, false), "il se montre tout seul, une fois");
        assert!(include_str!("anglais.tsv").lines().any(|l| l.split_once('\t').is_some_and(|x| x.0 == INCONNU_LA)));
    }
    #[test]
    fn l_explorateur_n_est_pas_relance_sans_fin() {
        let p: Vec<_> = (0..10).map(pause).collect();
        assert_eq!(p, [Some(10), Some(10), Some(10), Some(10), Some(60), Some(60), Some(60), Some(60), None, None]);
    }
    #[test]
    fn un_bureau_qui_tombe_toujours_n_est_pas_rouvert_sans_fin() {
        let debut = Instant::now();
        let essayer = |ecart: u64| {
            let mut c = vec![];
            (0..20u64).map(|n| tombe_trop(&mut c, debut + Duration::from_secs(n * ecart))).position(|t| t)
        };
        assert_eq!(essayer(5), Some(3), "coup sur coup");
        assert_eq!(essayer(70), Some(3), "une fois par minute, le temps que l'Explorateur revienne et reparte");
        assert_eq!(essayer(3600), None, "une fois par heure : il se rouvre toujours");
    }
}
