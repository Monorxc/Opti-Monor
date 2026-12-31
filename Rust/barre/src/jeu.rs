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
pub struct Demandee {
    f: isize,
    regards: usize,
    /// Vue devant aux derniers regards.
    bien: u32,
    /// Combien de fois il a fallu la redemander.
    redites: u32,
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
        if d.redites == 0 || ECRITES.get() >= 20 {
            return;
        }
        ECRITES.set(ECRITES.get() + 1);
        crate::noter(&t.texte(d.redites, d.bien > 0, qui_est_devant()));
    }
    fn texte(&self, redites: u32, bien: bool, devant: &str) -> String {
        let n = format!("{redites} demande{} de plus", if redites > 1 { "s" } else { "" });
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
        self.demandee = Some(Demandee { f, regards: 0, bien: 0, redites: 0 });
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
        if est_devant(d.f) {
            d.bien += 1;
        } else {
            d.bien = 0;
            d.redites += 1;
            fenetres::montrer(d.f);
            donner_le_clavier(fenetres::h(d.f));
        }
        d.regards += 1;
        // Deux fois de suite devant : elle y est.
        if let Some(ms) = VERIFIER.get(d.regards).filter(|_| d.bien < 2) {
            self.compter(T_CONFIRMER, *ms);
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
        assert_eq!(t.texte(5, false, "le bureau"), "Alt + Tab : appui reçu pendant un plein écran, liste ouverte avec le clavier, fermée au relâchement, la fenêtre n'est pas passée devant malgré 5 demandes de plus, le bureau y est");
        assert!(t.texte(1, true, "").ends_with("passée devant après 1 demande de plus"));
    }
}
