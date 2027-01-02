//! Un plein écran est devant : la touche Windows en sort, et une fenêtre choisie passe vraiment devant.
//!
//! Un jeu qui perd le clavier se réduit parfois lui-même, et Windows donne alors un instant le clavier à une autre fenêtre. Rien de tout ça ne
//! vient de la personne : ce qu'elle a demandé est vérifié, et redemandé quelques fois, jamais sans fin.
use crate::barre::Barre;
use crate::{fenetres, T_CONFIRMER, T_JEU};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Le menu ouvert par-dessus un plein écran, sur demande.
#[derive(Default)]
pub struct Sortie {
    /// Le jeu, et quand la touche a été appuyée.
    demandee: Option<(isize, Instant)>,
}
impl Sortie {
    pub fn oui(&self) -> bool {
        self.demandee.is_some()
    }
}
/// Le temps qu'il faut à un jeu pour lâcher l'écran.
const LACHER: Duration = Duration::from_millis(900);
/// Une fenêtre demandée : quand vérifier qu'elle est bien devant, en millisecondes d'un regard au suivant.
const VERIFIER: [u32; 5] = [60, 90, 150, 250, 400];
/// Un jeu qui reprend l'écran n'écoute rien pendant ce temps. Windows n'a alors plus aucune fenêtre devant : la sienne y passera dès qu'il
/// répondra. La redemander n'y fait rien, l'abandonner non plus : on attend, cinq secondes au plus.
const ARRIVE: u32 = 250;
const PATIENCE: u32 = 20;
#[derive(Clone, Copy, PartialEq)]
enum Devant {
    Elle,
    Personne,
    UneAutre,
}
/// Un jeu qui se réduit laisse passer devant ce qui reste : souvent notre barre ou notre bureau. La personne n'a rien choisi, c'est comme s'il n'y
/// avait personne. Sauf si elle vient d'ouvrir notre menu : là, c'est elle.
fn qui(elle: bool, devant: Option<HWND>, menu: bool) -> Devant {
    match devant {
        _ if elle => Devant::Elle,
        None => Devant::Personne,
        Some(d) if !menu && (fenetres::a_nous(d) || crate::interface::a_nous(d)) => Devant::Personne,
        Some(_) => Devant::UneAutre,
    }
}
#[derive(Default)]
pub struct Demandee {
    f: isize,
    regards: usize,
    /// Vue devant aux derniers regards.
    bien: u32,
    /// Combien de fois il a fallu la redemander.
    redites: u32,
    /// Regards passés à l'attendre, parce qu'elle ne répondait pas encore.
    attentes: u32,
}
impl Demandee {
    /// Un regard de plus. Vrai s'il faut la redemander.
    fn regarder(&mut self, devant: Devant, repond: impl FnOnce() -> bool) -> bool {
        match devant {
            Devant::Elle => self.bien += 1,
            Devant::Personne if self.attentes < PATIENCE && !repond() => {
                (self.bien, self.attentes) = (0, self.attentes + 1);
                return false;
            }
            // Longtemps après la demande, c'est la personne qui est passée à autre chose : ne pas la lui reprendre.
            Devant::UneAutre if self.attentes > 0 => (self.bien, self.regards) = (0, VERIFIER.len()),
            _ => {
                (self.bien, self.redites) = (0, self.redites + 1);
                self.regards += 1;
                return true;
            }
        }
        self.regards += 1;
        false
    }
    /// Dans combien de temps regarder de nouveau. Rien : elle est là (vue deux fois de suite), ou elle ne viendra pas.
    fn suite(&self, attend: bool) -> Option<u32> {
        if attend { Some(ARRIVE) } else { VERIFIER.get(self.regards).copied().filter(|_| self.bien < 2) }
    }
}
/// Ce programme écoute-t-il ses messages en ce moment ?
fn repond(f: HWND) -> bool {
    unsafe { SendMessageTimeoutW(f, WM_NULL, Default::default(), Default::default(), SMTO_ABORTIFHUNG, 40, None) }.0 != 0
}
/// Ce qui s'est passé depuis l'appui sur Alt + Tab : écrit dans le journal seulement si ça rate, sans titre ni nom de programme.
pub struct Trace {
    plein: bool,
    pub liste: &'static str,
    pub fin: &'static str,
}
thread_local! {
    static TRACE: RefCell<Option<Trace>> = const { RefCell::new(None) };
    /// Combien ont déjà été écrites : pas plus de vingt par ouverture de la barre.
    static ECRITES: Cell<u32> = const { Cell::new(0) };
}
impl Trace {
    pub fn commencer(plein: bool) {
        TRACE.with(|t| *t.borrow_mut() = Some(Trace { plein, liste: "liste pas ouverte, Alt déjà relâché", fin: "" }));
    }
    pub fn noter(f: impl FnOnce(&mut Trace)) {
        TRACE.with(|t| t.borrow_mut().as_mut().map(f));
    }
    fn finir(d: &Demandee) {
        let Some(t) = TRACE.with(|t| t.borrow_mut().take()) else { return };
        if d.redites == 0 && (d.attentes == 0 || d.bien > 0) || ECRITES.get() >= 20 {
            return;
        }
        ECRITES.set(ECRITES.get() + 1);
        crate::noter(&t.texte(d.redites, d.attentes, d.bien > 0, qui_est_devant()));
    }
    fn texte(&self, redites: u32, attentes: u32, bien: bool, devant: &str) -> String {
        let mut n = format!("{redites} demande{} de plus", if redites > 1 { "s" } else { "" });
        if attentes > 0 {
            n += &format!(" et {:.1} s d'attente sans réponse de son programme", (attentes * ARRIVE) as f32 / 1000.0);
        }
        let fin = if bien { format!("la fenêtre est passée devant après {n}") } else { format!("la fenêtre n'est pas passée devant malgré {n}, {devant} y est") };
        format!("Alt + Tab : appui reçu{}, {}{}, {fin}", if self.plein { " pendant un plein écran" } else { "" }, self.liste, self.fin)
    }
}
fn qui_est_devant() -> &'static str {
    let d = unsafe { GetForegroundWindow() };
    match () {
        _ if d.is_invalid() => "aucune",
        _ if fenetres::a_nous(d) => "la barre",
        _ if fenetres::est_le_bureau(d) => "le bureau",
        _ => "une autre",
    }
}

/// Un bouton est tenu, ou l'a été depuis le dernier `a_clique`.
static CLIC: AtomicBool = AtomicBool::new(false);
/// Un bouton de la souris est tenu, où que ce soit. Windows ne dit qu'une fois un clic trop court pour être vu : il est retenu pour `a_clique`.
pub fn bouton_appuye() -> bool {
    let v = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(|k| unsafe { GetAsyncKeyState(k.0 as i32) });
    if v.iter().any(|v| *v != 0) {
        CLIC.store(true, Ordering::Relaxed);
    }
    v.iter().any(|v| *v < 0)
}
/// Un clic depuis la dernière question, même très court.
pub fn a_clique() -> bool {
    bouton_appuye();
    CLIC.swap(false, Ordering::Relaxed)
}
/// La fenêtre passe devant et reçoit le clavier. Vrai si c'est fait.
pub fn donner_le_clavier(f: HWND) -> bool {
    unsafe {
        let _ = SetForegroundWindow(f);
        // Windows ne laisse passer devant que le programme qui vient de recevoir une entrée. Une souris qui ne bouge pas en est une.
        if GetForegroundWindow() != f {
            let rien = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } } };
            SendInput(&[rien], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(f);
        }
        GetForegroundWindow() == f
    }
}
/// Est-elle devant, elle ou une de ses boîtes de dialogue ?
fn est_devant(f: isize) -> bool {
    unsafe {
        let d = GetForegroundWindow();
        d.0 as isize == f || !d.is_invalid() && GetAncestor(d, GA_ROOTOWNER).0 as isize == f
    }
}

impl Barre {
    // ------------------------------------------------------ La touche Windows ------

    /// La touche Windows, Windows + S : le menu s'ouvre ou se referme. Pendant un plein écran, la barre de cet écran revient avec lui.
    pub fn ouvrir_le_menu(&mut self) -> Result<()> {
        if self.cachee {
            self.sortie.demandee = Some((self.couverte, Instant::now()));
            self.ceder()?;
            self.compter(T_JEU, 50);
        }
        self.basculer_recherche()?;
        if self.sortie.oui() && self.recherche.p.ouverte {
            // Un jeu enferme souvent la souris au milieu de son écran.
            let _ = unsafe { ClipCursor(None) };
        }
        self.regarder_le_jeu()
    }
    /// Le menu est ouvert par-dessus un jeu : a-t-il toujours le clavier ? Refermé : la barre s'efface, et le jeu retrouve le sien.
    pub fn regarder_le_jeu(&mut self) -> Result<()> {
        let Some((jeu, quand)) = self.sortie.demandee else {
            self.arreter(T_JEU);
            return Ok(());
        };
        if self.recherche.p.ouverte {
            // Le jeu l'a repris pendant qu'il lâchait l'écran : le menu le redemande. Un clic, lui, vient de la personne.
            // Regardé pour de vrai : quand le jeu se réduit, une autre fenêtre passe parfois devant sans que le menu en soit prévenu.
            let f = self.recherche.p.s.saisie;
            if (!self.recherche.active || !est_devant(f.0 as isize)) && !bouton_appuye() {
                if quand.elapsed() < LACHER && donner_le_clavier(f) {
                    let _ = unsafe { SetFocus(Some(f)) };
                    self.recherche.active = true;
                } else if quand.elapsed() >= LACHER {
                    return self.fermer_recherche();
                }
            }
            return Ok(());
        }
        self.sortie.demandee = None;
        self.arreter(T_JEU);
        unsafe {
            let d = GetForegroundWindow();
            let j = fenetres::h(jeu);
            // Rien d'autre n'est passé devant, et il ne s'est pas réduit : il reprend le clavier.
            if (d.is_invalid() || fenetres::a_nous(d)) && IsWindow(Some(j)).as_bool() && !IsIconic(j).as_bool() {
                donner_le_clavier(j);
            }
        }
        self.fenetres()
    }
    /// Une autre fenêtre a pris le clavier pendant que le menu est ouvert.
    pub fn menu_sans_clavier(&mut self) -> Result<()> {
        if self.sortie.demandee.is_some_and(|d| d.1.elapsed() < LACHER) && !bouton_appuye() {
            self.recherche.active = false;
            return Ok(());
        }
        self.fermer_recherche()
    }
    /// Windows + un chiffre. Pendant un plein écran, la liste des programmes a vieilli : elle est relue d'abord.
    pub fn programme_numero(&mut self, n: usize) -> Result<()> {
        if self.cachee {
            self.cachee = false;
            let p = self.c.programmes();
            let r = self.regarder(p);
            self.cachee = true;
            r?;
        }
        if n < self.entrees.len() { self.agir_sur(crate::barre::Cible::Programme(n)) } else { Ok(()) }
    }

    /// Un plein écran a le clavier : Alt + Tab est alors à Windows.
    pub fn jeu_devant(&self) -> bool {
        self.couverte != 0 && est_devant(self.couverte)
    }

    // --------------------------------------------- Une fenêtre passe vraiment devant ------

    /// La fenêtre demandée il y a un instant, si elle n'est pas encore devant.
    pub fn en_route(&self) -> Option<isize> {
        self.demandee.as_ref().map(|d| d.f)
    }
    /// À appeler juste après l'avoir demandé.
    pub fn suivre_devant(&mut self, f: isize) {
        if cfg!(feature = "scenario") {
            return;
        }
        self.demandee = Some(Demandee { f, ..Default::default() });
        self.compter(T_CONFIRMER, VERIFIER[0]);
    }
    /// Le jeu demandé est là, et Alt + Tab est de nouveau à Windows : si une autre fenêtre passe devant, c'est la personne qui repart.
    pub fn arrivee_devant(&mut self, f: isize) {
        if self.demandee.as_ref().is_some_and(|d| d.f == f) {
            self.demandee = None;
            self.arreter(T_CONFIRMER);
        }
    }
    pub fn confirmer_devant(&mut self) -> Result<()> {
        self.arreter(T_CONFIRMER);
        let Some(mut d) = self.demandee.take() else { return Ok(()) };
        // La personne fait déjà autre chose, ou la fenêtre n'existe plus.
        if self.bascule.is_some() || bouton_appuye() || !fenetres::existe(d.f) {
            return Ok(());
        }
        let (f, avant) = (fenetres::h(d.f), d.attentes);
        let devant = qui(est_devant(d.f), Some(unsafe { GetForegroundWindow() }).filter(|d| !d.is_invalid()), self.recherche.p.ouverte);
        if d.regarder(devant, || repond(f)) {
            fenetres::montrer(d.f);
            donner_le_clavier(f);
        }
        if let Some(ms) = d.suite(d.attentes > avant) {
            self.compter(T_CONFIRMER, ms);
            self.demandee = Some(d);
        } else {
            Trace::finir(&d);
        }
        Ok(())
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn trace_d_une_bascule_ratee() {
        let t = Trace { plein: true, liste: "liste ouverte avec le clavier", fin: ", fermée au relâchement" };
        assert_eq!(t.texte(5, 0, false, "le bureau"), "Alt + Tab : appui reçu pendant un plein écran, liste ouverte avec le clavier, fermée au relâchement, la fenêtre n'est pas passée devant malgré 5 demandes de plus, le bureau y est");
        assert!(t.texte(1, 0, true, "").ends_with("passée devant après 1 demande de plus"));
        assert!(t.texte(0, 20, false, "aucune").ends_with("malgré 0 demande de plus et 5.0 s d'attente sans réponse de son programme, aucune y est"));
    }
    /// Joue une demande : `vu(ms)` dit qui est devant et si son programme répond. Rend les redites, si elle est là, et le temps passé.
    fn jouer(vu: impl Fn(u32) -> (Devant, bool)) -> (u32, bool, u32) {
        let (mut d, mut t) = (Demandee::default(), VERIFIER[0]);
        loop {
            let (avant, (devant, repond)) = (d.attentes, vu(t));
            d.regarder(devant, || repond);
            match d.suite(d.attentes > avant) {
                Some(ms) => t += ms,
                None => return (d.redites, d.bien > 1, t),
            }
        }
    }
    /// Notre barre ou notre bureau passe devant pendant que le jeu reprend l'écran : on continue de l'attendre, sans le bousculer.
    #[test]
    fn nos_fenetres_devant_comptent_pour_personne() {
        use windows::core::w;
        use windows::Win32::Foundation::{HANDLE, LPARAM, LRESULT, WPARAM};
        use windows::Win32::System::StationsAndDesktops::*;
        let fil = std::thread::spawn(|| unsafe {
            let bureau = CreateDesktopW(&windows::core::HSTRING::from(format!("OptiMonorEssai-devant-{}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None).unwrap();
            SetThreadDesktop(bureau).unwrap();
            unsafe extern "system" fn suite(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
                DefWindowProcW(f, m, w, l)
            }
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(suite), lpszClassName: w!("OptiMonor.EssaiDevant"), ..Default::default() });
            let notre = CreateWindowExW(WS_EX_TOOLWINDOW, w!("OptiMonor.EssaiDevant"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            // Celle d'un autre programme : le bureau de Windows ; puis la même, avec la marque de notre bureau, qui est lui aussi un programme à part.
            let autre = GetDesktopWindow();
            assert!(!fenetres::a_nous(autre));
            let vu = |elle, d, menu| match qui(elle, d, menu) { Devant::Elle => "elle", Devant::Personne => "personne", Devant::UneAutre => "une autre" };
            assert_eq!([vu(true, Some(autre), false), vu(false, None, false), vu(false, Some(autre), false)], ["elle", "personne", "une autre"]);
            assert_eq!([vu(false, Some(notre), false), vu(false, Some(notre), true)], ["personne", "une autre"], "notre barre ; et notre menu, ouvert par la personne");
            assert!(!crate::interface::a_nous(notre));
            SetPropW(notre, w!("OptiMonor.Bureau"), Some(HANDLE(1 as _))).unwrap();
            assert!(crate::interface::a_nous(notre) && vu(false, Some(notre), false) == "personne");
            let _ = DestroyWindow(notre);
        });
        fil.join().unwrap();
    }
    /// Le 01/01/2027 : aucune fenêtre devant, cinq demandes de plus en moins d'une seconde, puis l'abandon.
    #[test]
    fn un_jeu_qui_reprend_l_ecran_est_attendu() {
        let lent = jouer(|t| if t < 3000 { (Devant::Personne, false) } else { (Devant::Elle, true) });
        assert!(lent.0 == 0 && lent.1 && lent.2 < 3600, "trois secondes pour répondre : attendu, jamais bousculé : {lent:?}");
        let fige = jouer(|_| (Devant::Personne, false));
        assert!(!fige.1 && (5000..6500).contains(&fige.2), "figé pour de bon : pas sans fin : {fige:?}");
        assert_eq!(jouer(|t| if t < 200 { (Devant::Personne, true) } else { (Devant::Elle, true) }).1, true, "personne devant, mais il répond : redemandée tout de suite");
        assert_eq!(jouer(|_| (Devant::UneAutre, true)).0, 5, "une autre y reste : cinq demandes, comme avant");
        let parti = jouer(|t| if t < 1500 { (Devant::Personne, false) } else { (Devant::UneAutre, true) });
        assert!(parti.0 == 0 && parti.2 < 2000, "la personne est passée à autre chose : elle garde sa fenêtre : {parti:?}");
    }
}
