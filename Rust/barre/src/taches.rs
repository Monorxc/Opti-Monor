//! Ce que les programmes disent à leur bouton de la barre des tâches : l'avancement d'un travail, et la pastille posée sur leur icône (messages
//! non lus…). Ils passent par ITaskbarList3, qui l'envoie à la fenêtre nommée dans la marque « TaskbandHWND » de la barre de Windows.
//!
//! Sans l'Explorateur, plus personne ne tenait cette fenêtre. Celle-ci le fait, et prévient chaque programme que son bouton existe : c'est ce
//! qu'ils attendent avant de parler. Tant que l'Explorateur est là, tout lui est transmis aussi : il sait où on en est quand sa barre revient.
//! Les numéros des messages sont décrits par ManagedShell (Apache-2.0) ; aucun code n'en vient.
use crate::explorateur::barres;
use crate::plateau::pixels;
use crate::{chef, M_TACHES};
use smooth_compose::{Bitmap, Painter};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::rect;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const VALEUR: u32 = WM_USER + 64;
const ETAT: u32 = WM_USER + 65;
const PASTILLE: u32 = WM_USER + 79;
/// La valeur que Windows envoie quand tout est fait.
const TOUT: u32 = 65534;
const MARQUE: PCWSTR = w!("TaskbandHWND");

/// Les états de Microsoft : `TBPF_*`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Allure {
    #[default]
    Rien,
    /// Un travail en cours, sans savoir où il en est.
    SansFin,
    Normal,
    Erreur,
    Pause,
}
impl Allure {
    fn lire(n: u32) -> Allure {
        match n {
            1 => Allure::SansFin,
            2 => Allure::Normal,
            4 => Allure::Erreur,
            8 => Allure::Pause,
            _ => Allure::Rien,
        }
    }
}
/// Ce que la barre montre : l'état, et la part faite en quarantièmes. Plus fin ne se verrait pas, et ferait repeindre pour rien.
pub type Avance = (Allure, u8);
const PARTS: u32 = 40;
type Image = (u32, Arc<Vec<u8>>);

#[derive(Default)]
struct Tache {
    allure: Allure,
    valeur: u32,
    pastille: Option<Image>,
}
impl Tache {
    fn avance(&self) -> Avance {
        (self.allure, if self.allure == Allure::Rien { 0 } else { (self.valeur.min(TOUT) * PARTS / TOUT) as u8 })
    }
    fn vide(&self) -> bool {
        self.allure == Allure::Rien && self.pastille.is_none()
    }
    /// Vrai si ce qui se voit a changé.
    fn recevoir(&mut self, m: u32, n: u32) -> bool {
        let avant = self.avance();
        match m {
            VALEUR => {
                self.valeur = n;
                // Comme dans Windows : donner une valeur suffit à montrer l'avancement.
                if matches!(self.allure, Allure::Rien | Allure::SansFin) {
                    self.allure = Allure::Normal;
                }
            }
            _ => {
                self.allure = Allure::lire(n);
                if self.allure == Allure::Rien {
                    self.valeur = 0;
                }
            }
        }
        self.avance() != avant
    }
}
#[derive(Default)]
struct Suivi {
    taches: HashMap<isize, Tache>,
    /// Les fenêtres dont la pastille a changé depuis la dernière lecture.
    pastilles: Vec<isize>,
    prevenu: bool,
    /// La dernière fois que la barre a été réveillée.
    dit: Option<Instant>,
}
/// Un programme qui change de pastille sans arrêt ne fait pas repeindre la barre plus souvent : mille changements de suite lui prenaient
/// plus de 200 Mo (mesuré le 31/12/2026). En millisecondes.
const ENTRE_DEUX: u128 = 250;
const T_DIRE: usize = 1;
thread_local! { static ICI: RefCell<Suivi> = RefCell::default(); }

/// Avec la fenêtre du plateau : la marque qui mène à la nôtre s'en va avec elle.
pub fn ouvrir(plateau: HWND) -> Result<()> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let c = WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: module.into(), lpszClassName: w!("OptiMonor.Taches"), ..Default::default() };
        RegisterClassW(&c); // déjà connue si on a déjà remplacé une fois
        // Fille du plateau : Windows la ferme en même temps.
        let f = CreateWindowExW(WINDOW_EX_STYLE(0), w!("OptiMonor.Taches"), None, WS_CHILD, 0, 0, 0, 0, Some(plateau), None, Some(module.into()), None)?;
        for m in [VALEUR, ETAT, PASTILLE] {
            let _ = ChangeWindowMessageFilterEx(f, m, MSGFLT_ALLOW, None);
        }
        SetPropW(plateau, MARQUE, Some(HANDLE(f.0)))
    }
}

extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_TIMER && w.0 == T_DIRE {
        let _ = unsafe { KillTimer(Some(f), T_DIRE) };
        reveiller();
        return LRESULT(0);
    }
    if !(WM_USER..WM_USER + 200).contains(&m) {
        return unsafe { DefWindowProcW(f, m, w, l) };
    }
    if matches!(m, VALEUR | ETAT | PASTILLE) {
        noter(f, m, w.0 as isize, l.0);
    }
    transmettre(m, w, l);
    LRESULT(0)
}
fn noter(ici: HWND, m: u32, f: isize, l: isize) {
    let image = if m == PASTILLE { pixels(HICON(l as _)) } else { None };
    let dire = ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return None };
        let t = i.taches.entry(f).or_default();
        let change = if m == PASTILLE {
            let change = t.pastille != image;
            t.pastille = image;
            change
        } else {
            t.recevoir(m, l as u32)
        };
        if t.vide() {
            i.taches.remove(&f);
        }
        if change && m == PASTILLE {
            i.pastilles.push(f);
        }
        // Un programme qui copie mille fichiers ne réveille la barre que si quelque chose se voit.
        let dire = change && !std::mem::replace(&mut i.prevenu, true);
        let attendre = i.dit.map_or(0, |d| ENTRE_DEUX.saturating_sub(d.elapsed().as_millis()));
        dire.then_some(attendre as u32)
    });
    match dire {
        Some(0) => reveiller(),
        Some(ms) => _ = unsafe { SetTimer(Some(ici), T_DIRE, ms, None) },
        None => {}
    }
}
fn reveiller() {
    ICI.with(|i| _ = i.try_borrow_mut().map(|mut i| i.dit = Some(Instant::now())));
    let _ = unsafe { PostMessageW(Some(chef()), M_TACHES, WPARAM(0), LPARAM(0)) };
}
/// La même chose à la barre de l'Explorateur, s'il est encore là. L'image d'une pastille ne vit que le temps de l'appel : il faut l'attendre un peu.
fn transmettre(m: u32, w: WPARAM, l: LPARAM) {
    if crate::interface::tenue() {
        return;
    }
    let vraie = barres().first().map(|b| unsafe { GetPropW(HWND(*b as _), MARQUE) }).filter(|h| !h.is_invalid());
    if let Some(h) = vraie {
        let _ = unsafe { SendMessageTimeoutW(HWND(h.0), m, w, l, SMTO_ABORTIFHUNG, 60, None) };
    }
}
/// Dit à ces fenêtres que leur bouton existe : elles redonnent leur avancement et leur pastille.
pub fn annoncer(fenetres: impl IntoIterator<Item = isize>) {
    let m = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    for f in fenetres {
        let _ = unsafe { SendNotifyMessageW(HWND(f as _), m, WPARAM(0), LPARAM(0)) };
    }
}
/// Ce que Windows raconte des fenêtres : une est née, une autre s'en va. L'Explorateur annonce lui-même les siennes tant qu'il est là.
pub fn suivre(quoi: u32, f: isize) {
    const NEE: u32 = 1;
    const PARTIE: u32 = 2;
    match quoi {
        NEE if crate::interface::tenue() => annoncer([f]),
        // Cachée avec son bureau, elle garde son avancement : elle va revenir.
        PARTIE if crate::cachette::marquee(f) => {}
        PARTIE => ICI.with(|i| _ = i.try_borrow_mut().map(|mut i| i.taches.remove(&f))),
        _ => {}
    }
}
/// Les fenêtres dont la pastille est à repeindre. La barre est de nouveau prévenue au prochain changement.
pub fn relever() -> Vec<isize> {
    ICI.with(|i| i.try_borrow_mut().map_or(vec![], |mut i| {
        i.prevenu = false;
        std::mem::take(&mut i.pastilles)
    }))
}
/// Pour un bouton de plusieurs fenêtres : celle qui a quelque chose à dire.
pub fn avance(fenetres: &[isize]) -> Avance {
    ICI.with(|i| i.try_borrow().map_or_else(|_| Avance::default(), |i| fenetres.iter().filter_map(|f| i.taches.get(f)).map(Tache::avance).find(|a| a.0 != Allure::Rien).unwrap_or_default()))
}
fn pastille(fenetres: &[isize]) -> Option<Image> {
    ICI.with(|i| i.try_borrow().ok().and_then(|i| fenetres.iter().find_map(|f| i.taches.get(f)?.pastille.clone())))
}

/// Un trait qui se remplit sous l'icône, à la place des points. Rien ne bouge tout seul : un travail sans fin connue a un trait plein, plus pâle.
pub fn peindre_avance(p: &Painter, (allure, part): Avance, milieu: f32, y: f32, pal: &Palette) {
    const LARGE: f32 = 24.0;
    let r = rect(milieu - LARGE / 2.0, y - 1.5, LARGE, 3.0);
    let ton: Color = match allure {
        Allure::Erreur => pal.bad,
        Allure::Pause => pal.warn,
        _ => pal.good,
    };
    p.fill(r, 1.5, pal.track);
    match allure {
        Allure::SansFin => p.fill(r, 1.5, ton.alpha(0.55)),
        // Un premier pour cent se voit déjà.
        _ => p.fill(rect(r.x, r.y, (LARGE * part as f32 / PARTS as f32).max(3.0), r.h), 1.5, ton),
    }
}
/// La pastille, en bas à droite de l'icône, comme dans Windows.
pub fn peindre_pastille(p: &Painter, fenetres: &[isize], cote: f32) {
    if let Some((c, px)) = pastille(fenetres) {
        let l = (cote * 0.58).max(12.0);
        p.image_fit(&Bitmap::new(c, c, px.to_vec()), rect(cote - l, cote - l, l, l), 1.0);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn l_avancement_suit_ce_que_dit_le_programme() {
        let mut t = Tache::default();
        assert!(t.recevoir(VALEUR, TOUT / 2));
        assert_eq!(t.avance(), (Allure::Normal, 20));
        assert!(!t.recevoir(VALEUR, TOUT / 2 + 3), "rien ne se voit : rien à repeindre");
        assert!(t.recevoir(ETAT, 4));
        assert_eq!(t.avance(), (Allure::Erreur, 20));
        assert!(t.recevoir(VALEUR, TOUT));
        assert_eq!(t.avance(), (Allure::Erreur, 40), "une valeur ne cache pas l'erreur");
        assert!(t.recevoir(ETAT, 0) && t.vide());
        assert!(t.recevoir(ETAT, 1));
        assert_eq!(t.avance().0, Allure::SansFin);
    }
    #[test]
    fn valeur_hors_bornes() {
        let mut t = Tache::default();
        t.recevoir(VALEUR, u32::MAX);
        assert_eq!(t.avance().1, 40);
    }
}
