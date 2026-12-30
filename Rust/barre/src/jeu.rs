//! Un plein écran est devant : la touche Windows en sort, et une fenêtre choisie passe vraiment devant.
//!
//! Un jeu qui perd le clavier se réduit parfois lui-même, et Windows donne alors un instant le clavier à une autre fenêtre. Rien de tout ça ne
//! vient de la personne : ce qu'elle a demandé est vérifié, et redemandé quelques fois, jamais sans fin.
use crate::barre::Barre;
use crate::{fenetres, T_CONFIRMER, T_JEU};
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
}

fn bouton_appuye() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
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
            if !self.recherche.active && !bouton_appuye() {
                let f = self.recherche.p.s.saisie;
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
        self.demandee = Some(Demandee { f, regards: 0, bien: 0 });
        self.compter(T_CONFIRMER, VERIFIER[0]);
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
            fenetres::montrer(d.f);
            donner_le_clavier(fenetres::h(d.f));
        }
        d.regards += 1;
        // Deux fois de suite devant : elle y est.
        if let Some(ms) = VERIFIER.get(d.regards).filter(|_| d.bien < 2) {
            self.compter(T_CONFIRMER, *ms);
            self.demandee = Some(d);
        }
        Ok(())
    }
}
