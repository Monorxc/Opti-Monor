//! La fenêtre d'une installation passe devant Opti Monor : quand elle s'ouvre, puis quand elle change de page (le « Terminer » de la fin).
//! Seulement si Opti Monor est la fenêtre active : un jeu ou un autre logiciel n'est jamais dérangé, et Windows ne le permettrait pas.
use crate::jeu::{self, Programme};
use crate::jeux::comme;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Les programmes d'installation courants, quand ils ne descendent pas de winget.
const INSTALLEURS: &[&str] = &["msiexec", "*setup*", "*install*", "*redist*"];
/// Quand l'installation en cours a commencé. 0 : aucune.
static DEBUT: AtomicI64 = AtomicI64::new(0);

/// Une fenêtre d'installation, et ce que montrent ses boutons : ils changent avec la page, pas avec la barre qui avance.
struct Vue {
    fenetre: isize,
    boutons: u64,
}
/// Ce qui a déjà été mis devant, et ce qui vient de changer.
#[derive(Default)]
struct Memoire {
    montrees: HashMap<isize, u64>,
    neuves: HashMap<isize, u64>,
}
impl Memoire {
    /// La fenêtre à mettre devant maintenant. Une page doit rester la même deux regards de suite : le temps qu'elle finisse de s'afficher.
    fn suivante(&mut self, vues: &[Vue], active: isize, ici: bool) -> Option<isize> {
        let mut choix = None;
        for v in vues {
            let stable = self.neuves.insert(v.fenetre, v.boutons) == Some(v.boutons);
            if !stable || self.montrees.get(&v.fenetre) == Some(&v.boutons) {
                continue;
            }
            // Déjà devant : la personne la voit.
            if active == v.fenetre {
                self.montrees.insert(v.fenetre, v.boutons);
            } else if ici {
                self.montrees.insert(v.fenetre, v.boutons);
                choix = Some(v.fenetre);
            }
        }
        choix
    }
}
/// Les programmes d'une installation commencée à cette heure : ceux que winget a lancés, et ceux dont le nom le dit.
fn installeurs(tous: &[Programme], moi: u32, debut: i64) -> HashSet<u32> {
    let par: HashMap<u32, &Programme> = tous.iter().map(|p| (p.pid, p)).collect();
    let de_winget = |p: &Programme| {
        let (mut p, mut n) = (p, 0);
        while let Some(x) = par.get(&p.pere).filter(|x| x.ne <= p.ne && n < 8) {
            if x.nom.eq_ignore_ascii_case("winget") && x.ne >= debut {
                return true;
            }
            (p, n) = (x, n + 1);
        }
        false
    };
    tous.iter().filter(|p| p.pid != moi && p.ne >= debut && (INSTALLEURS.iter().any(|m| comme(&p.nom, m)) || de_winget(p))).map(|p| p.pid).collect()
}
fn boutons(h: HWND) -> u64 {
    unsafe extern "system" fn un(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let mut classe = [0u16; 64];
            let n = GetClassNameW(h, &mut classe).max(0) as usize;
            if IsWindowVisible(h).as_bool() && String::from_utf16_lossy(&classe[..n]).to_lowercase().contains("button") {
                let mut texte = [0u16; 128];
                // Le texte que Windows garde lui-même : une fenêtre occupée ne nous fait pas attendre.
                let n = InternalGetWindowText(h, &mut texte).max(0) as usize;
                // Sans les chiffres : un compte à rebours sur un bouton n'est pas une nouvelle page.
                let mots: Vec<u16> = texte[..n].iter().copied().filter(|c| !(48..58).contains(c)).collect();
                (mots, GetWindowLongW(h, GWL_STYLE) as u32 & WS_DISABLED.0 == 0).hash(&mut *(l.0 as *mut DefaultHasher));
            }
        }
        TRUE
    }
    let mut s = DefaultHasher::new();
    let _ = unsafe { EnumChildWindows(Some(h), Some(un), LPARAM(&mut s as *mut _ as isize)) };
    s.finish()
}
fn vues(debut: i64) -> Vec<Vue> {
    let p = installeurs(&jeu::programmes(), std::process::id(), debut);
    if p.is_empty() {
        return vec![];
    }
    jeu::fenetres().into_iter().filter(|(h, pid)| p.contains(pid) && jeu::visible(*h)).map(|(h, _)| Vue { fenetre: h.0 as isize, boutons: boutons(h) }).collect()
}
fn devant(h: isize) -> bool {
    let h = HWND(h as _);
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h).as_bool()
    }
}
/// Le bouton « Montrer sa fenêtre ». Faux : elle n'est pas encore ouverte.
pub fn montrer() -> bool {
    let debut = DEBUT.load(Ordering::Relaxed);
    debut != 0 && vues(debut).first().is_some_and(|v| devant(v.fenetre))
}

/// Regarde tant qu'il existe.
pub struct Guet(Arc<AtomicBool>);
impl Guet {
    pub fn lancer() -> Guet {
        let t = unsafe { GetSystemTimeAsFileTime() };
        let debut = ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64;
        DEBUT.store(debut, Ordering::Relaxed);
        let fini = Arc::new(AtomicBool::new(false));
        let f = fini.clone();
        std::thread::spawn(move || {
            let mut m = Memoire::default();
            while !f.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(500));
                let v = vues(debut);
                if v.is_empty() {
                    continue;
                }
                let active = unsafe { GetForegroundWindow() };
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(active, Some(&mut pid)) };
                if let Some(h) = m.suivante(&v, active.0 as isize, pid == std::process::id()) {
                    devant(h);
                }
            }
        });
        Guet(fini)
    }
}
impl Drop for Guet {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
        DEBUT.store(0, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn p(pid: u32, pere: u32, nom: &str, ne: i64) -> Programme {
        Programme { pid, pere, nom: nom.into(), ne, ..Default::default() }
    }
    #[test]
    fn qui_installe() {
        let tous = [p(1, 0, "OptiMonorRust", 10), p(2, 1, "winget", 100), p(3, 2, "Trucmuche", 110), p(4, 3, "Suite", 120), p(5, 0, "msiexec", 130), p(6, 0, "setup", 50), p(7, 0, "Spotify", 140), p(8, 2, "vieux", 90)];
        let mut v: Vec<u32> = installeurs(&tous, 1, 100).into_iter().collect();
        v.sort();
        assert_eq!(v, [3, 4, 5], "ni ce qui tournait avant, ni un autre logiciel");
    }
    #[test]
    fn devant_une_fois_par_page() {
        let mut m = Memoire::default();
        let v = |b: u64| [Vue { fenetre: 7, boutons: b }];
        assert_eq!(m.suivante(&v(1), 0, true), None, "elle s'affiche encore");
        assert_eq!(m.suivante(&v(1), 0, true), Some(7));
        assert_eq!(m.suivante(&v(1), 0, true), None, "une seule fois : la personne a pu revenir ici exprès");
        assert_eq!((m.suivante(&v(2), 0, true), m.suivante(&v(2), 0, true)), (None, Some(7)), "la page de la fin");
        assert_eq!((m.suivante(&v(3), 0, false), m.suivante(&v(3), 0, false)), (None, None), "un jeu est devant");
        assert_eq!(m.suivante(&v(3), 0, true), Some(7), "au retour dans Opti Monor");
        assert_eq!((m.suivante(&v(4), 7, false), m.suivante(&v(4), 7, false), m.suivante(&v(4), 0, true)), (None, None, None), "elle était déjà devant");
    }
}
