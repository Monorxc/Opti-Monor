//! Les raccourcis de Windows que l'Explorateur tenait, pendant que nous sommes à sa place. Demandés à Windows un par un
//! (`RegisterHotKey`), jamais en écoutant le clavier : les protections des jeux n'aiment pas ça. La touche Windows seule arrive à la barre
//! comme à celle de Windows (`SC_TASKLIST`, voir `bureau`). Alt + Tab a son propre fichier (`alttab`) ; Windows + L est fait par Windows lui-même.
use crate::ranger::Fleche;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use windows::core::BOOL;
use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, IsIconic, KillTimer, PostMessageW, SetTimer, ShowWindowAsync, GWL_STYLE, WS_MINIMIZEBOX, SC_TASKLIST, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, WM_HOTKEY, WM_SYSCOMMAND};

windows_core::link!("user32.dll" "system" fn SetTaskmanWindow(f: HWND) -> BOOL);
windows_core::link!("user32.dll" "system" fn GetTaskmanWindow() -> HWND);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touche {
    CePc,
    Bureau,
    Executer,
    Parametres,
    Capture,
    Rechercher,
    /// Windows + flèche ; vrai : avec Maj, d'un écran à l'autre.
    Ranger(Fleche, bool),
    /// Le programme numéro n de la barre.
    Programme(usize),
    /// Tous les autres (voir `raccourcis`).
    Autre(crate::raccourcis::Autre),
}
/// Au-dessus des autres raccourcis de la barre.
const PREMIER: i32 = 100;
pub fn liste() -> Vec<(HOT_KEY_MODIFIERS, VIRTUAL_KEY, Touche)> {
    let (rien, maj) = (MOD_WIN, MOD_WIN | MOD_SHIFT);
    let mut v = vec![
        (rien, VK_E, Touche::CePc),
        (rien, VK_D, Touche::Bureau),
        (rien, VK_M, Touche::Bureau),
        (rien, VK_R, Touche::Executer),
        (rien, VK_I, Touche::Parametres),
        (rien, VK_S, Touche::Rechercher),
        (rien, VK_Q, Touche::Rechercher),
        (maj, VK_S, Touche::Capture),
        (rien, VK_LEFT, Touche::Ranger(Fleche::Gauche, false)),
        (rien, VK_RIGHT, Touche::Ranger(Fleche::Droite, false)),
        (rien, VK_UP, Touche::Ranger(Fleche::Haut, false)),
        (rien, VK_DOWN, Touche::Ranger(Fleche::Bas, false)),
        (maj, VK_LEFT, Touche::Ranger(Fleche::Gauche, true)),
        (maj, VK_RIGHT, Touche::Ranger(Fleche::Droite, true)),
    ];
    v.extend(crate::raccourcis::liste());
    v.extend((0..9).map(|n| (rien, VIRTUAL_KEY(VK_1.0 + n), Touche::Programme(n as usize))));
    v
}
static PRISES: Mutex<Vec<i32>> = Mutex::new(vec![]);
/// Sur un bureau d'essai, rien n'est pris : la personne qui se sert du PC garde ses raccourcis.
pub fn prendre(f: HWND) {
    if cfg!(feature = "scenario") || !crate::explorateur::bureau().eq_ignore_ascii_case("Default") {
        return;
    }
    let mut p = PRISES.lock().unwrap_or_else(|e| e.into_inner());
    // La fenêtre qui reçoit la touche Windows seule. C'est à son propre programme de le demander.
    unsafe {
        // Celui qui montre les applications du Store en a besoin : c'est aussi par elle que Windows lui annonce les fenêtres. Reprise trop
        // tôt, plus aucune ne se montre (mesuré).
        if !crate::magasin::pretee() && GetTaskmanWindow() != f && (!SetTaskmanWindow(f).as_bool() || GetTaskmanWindow() != f) {
            crate::noter(&format!("la touche Windows n'ira pas à la barre : {:?}", GetLastError()));
        }
    }
    if !p.is_empty() {
        return;
    }
    let refusees = demander(f, &mut p);
    if !refusees.is_empty() {
        crate::noter(&format!("raccourcis de Windows déjà pris par un autre programme : {}", refusees.join(", ")));
        FOIS.store(0, Ordering::Relaxed);
        unsafe { SetTimer(None, 0, 15_000, Some(redemander)) };
    }
}
static FOIS: AtomicU32 = AtomicU32::new(0);
/// Un programme qui s'ouvrait à ce moment-là, ou l'Explorateur qui finissait de se fermer, les a peut-être rendus depuis. Quatre fois en une minute.
extern "system" fn redemander(_: HWND, _: u32, minuterie: usize, _: u32) {
    let mut p = PRISES.lock().unwrap_or_else(|e| e.into_inner());
    let finie = p.is_empty() || FOIS.fetch_add(1, Ordering::Relaxed) >= 3;
    let avant = p.len();
    if !p.is_empty() && demander(crate::chef(), &mut p).is_empty() || finie {
        let _ = unsafe { KillTimer(None, minuterie) };
    }
    if p.len() > avant {
        crate::noter(&format!("raccourcis de Windows : {} de plus, rendus depuis", p.len() - avant));
    }
}
/// Demande à Windows tous ceux que nous n'avons pas encore. Rend les noms de ceux qu'un autre programme tient.
fn demander(f: HWND, p: &mut Vec<i32>) -> Vec<String> {
    let mut refusees = vec![];
    for (n, (avec, k, _)) in liste().into_iter().enumerate().filter(|(_, t)| crate::raccourcis::voulue(t.2, t.0)) {
        let n = PREMIER + n as i32;
        if p.contains(&n) {
            continue;
        }
        match unsafe { RegisterHotKey(Some(f), n, MOD_NOREPEAT | avec, k.0 as u32) } {
            Ok(()) => p.push(n),
            // Windows garde ses flèches pour lui, même sans l'Explorateur, et n'en fait rien : les nôtres demandent deux touches de plus.
            Err(_) if matches!(k, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) && unsafe { RegisterHotKey(Some(f), n, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT | avec, k.0 as u32) }.is_ok() => p.push(n),
            Err(_) => refusees.push(crate::raccourcis::nom(avec, k)),
        }
    }
    crate::presse::suivre();
    refusees
}
/// Un autre programme en a besoin.
pub fn lacher_la_touche(f: HWND) {
    unsafe {
        if GetTaskmanWindow() == f && !f.is_invalid() {
            let _ = SetTaskmanWindow(HWND::default());
        }
    }
}
pub fn rendre(f: HWND) {
    crate::alttab::prendre(f, false);
    // Sans ça, l'Explorateur qui revient ne pourrait pas la reprendre.
    lacher_la_touche(f);
    for n in PRISES.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let _ = unsafe { UnregisterHotKey(Some(f), n) };
    }
}
/// Un bouton de la barre qui appuyait sur une touche de Windows. Faux : cette touche marche encore sans l'Explorateur.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn faire_a_sa_place(k: Option<VIRTUAL_KEY>) -> bool {
    let (m, n) = match k {
        None => (WM_SYSCOMMAND, SC_TASKLIST as usize),
        Some(k) => match liste().iter().position(|t| t.0 == MOD_WIN && t.1 == k) {
            Some(n) => (WM_HOTKEY, (PREMIER as usize) + n),
            None => return false,
        },
    };
    unsafe { PostMessageW(Some(crate::chef()), m, WPARAM(n), LPARAM(0)) }.is_ok()
}
/// Windows + D : tout réduire, puis tout remettre.
pub fn montrer_le_bureau() {
    le_bureau(None);
}
/// Vrai : tout réduire. Faux : tout remettre. Rien : l'un ou l'autre, selon ce qui est à l'écran.
pub fn le_bureau(vouloir: Option<bool>) {
    /// Celles que nous avons réduites, puis celles qui n'ont pas voulu : une question sans bouton pour réduire, un programme administrateur.
    static FENETRES: Mutex<(Vec<isize>, Vec<isize>)> = Mutex::new((vec![], vec![]));
    let mut g = FENETRES.lock().unwrap_or_else(|e| e.into_inner());
    let (reduites, restees) = &mut *g;
    let h = crate::fenetres::h;
    let reduite = |f: isize| unsafe { IsIconic(h(f)) }.as_bool();
    let ouvertes: Vec<isize> = crate::fenetres::toutes().into_iter().filter(|f| crate::fenetres::compte(h(*f)) && !reduite(*f)).collect();
    // Celles d'un autre bureau attendent qu'on y revienne.
    let la_bas: Vec<isize> = reduites.iter().copied().filter(|f| reduite(*f) && crate::bureaux_ici::ailleurs(*f)).collect();
    reduites.retain(|f| reduite(*f) && !la_bas.contains(f));
    if vouloir.map_or(!reduites.is_empty() && ouvertes.iter().all(|f| restees.contains(f)), |v| !v) {
        // De la plus basse à la plus haute : elles se retrouvent dans le même ordre.
        for f in reduites.drain(..).rev() {
            let _ = unsafe { ShowWindowAsync(h(f), SW_SHOWNOACTIVATE) };
        }
        *reduites = la_bas;
        return;
    }
    restees.clear();
    let mut neuves = vec![];
    for f in ouvertes {
        let bouton = unsafe { GetWindowLongPtrW(h(f), GWL_STYLE) } as u32 & WS_MINIMIZEBOX.0 != 0;
        if bouton && unsafe { ShowWindowAsync(h(f), SW_SHOWMINNOACTIVE) }.as_bool() {
            neuves.push(f);
        } else {
            restees.push(f);
        }
    }
    // Déjà réduites avant : plus basses que celles-ci.
    neuves.append(reduites);
    neuves.extend(la_bas);
    *reduites = neuves;
}
pub fn laquelle(n: i32) -> Option<Touche> {
    usize::try_from(n - PREMIER).ok().and_then(|n| liste().get(n).map(|t| t.2))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn numeros() {
        assert_eq!(laquelle(PREMIER), Some(Touche::CePc));
        assert_eq!(laquelle(1), None);
        assert_eq!(laquelle(PREMIER + liste().len() as i32 - 1), Some(Touche::Programme(8)));
        assert_eq!(laquelle(PREMIER + liste().len() as i32), None);
    }
}
