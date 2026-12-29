//! Les raccourcis de Windows que l'Explorateur tenait, pendant que nous sommes à sa place. Demandés à Windows un par un
//! (`RegisterHotKey`), jamais en écoutant le clavier : les protections des jeux n'aiment pas ça. La touche Windows seule arrive à la barre
//! comme à celle de Windows (`SC_TASKLIST`, voir `bureau`). Alt + Tab, Windows + L et Windows + flèches sont faits par Windows lui-même.
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, ShowWindowAsync, IsIconic, SC_TASKLIST, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, WM_HOTKEY, WM_SYSCOMMAND};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touche {
    CePc,
    Bureau,
    Executer,
    Parametres,
    Capture,
    Rechercher,
    /// Le programme numéro n de la barre.
    Programme(usize),
}
/// Au-dessus des autres raccourcis de la barre.
const PREMIER: i32 = 100;
fn liste() -> Vec<(HOT_KEY_MODIFIERS, VIRTUAL_KEY, Touche)> {
    let rien = HOT_KEY_MODIFIERS(0);
    let mut v = vec![
        (rien, VK_E, Touche::CePc),
        (rien, VK_D, Touche::Bureau),
        (rien, VK_M, Touche::Bureau),
        (rien, VK_R, Touche::Executer),
        (rien, VK_I, Touche::Parametres),
        (rien, VK_S, Touche::Rechercher),
        (rien, VK_Q, Touche::Rechercher),
        (MOD_SHIFT, VK_S, Touche::Capture),
    ];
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
    if !p.is_empty() {
        return;
    }
    let mut refusees = 0;
    for (n, (avec, k, _)) in liste().into_iter().enumerate() {
        let n = PREMIER + n as i32;
        match unsafe { RegisterHotKey(Some(f), n, MOD_WIN | MOD_NOREPEAT | avec, k.0 as u32) } {
            Ok(()) => p.push(n),
            Err(_) => refusees += 1,
        }
    }
    if refusees > 0 {
        crate::noter(&format!("raccourcis de Windows déjà pris par un autre programme : {refusees}"));
    }
}
pub fn rendre(f: HWND) {
    for n in PRISES.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let _ = unsafe { UnregisterHotKey(Some(f), n) };
    }
}
/// Un bouton de la barre qui appuyait sur une touche de Windows. Faux : cette touche marche encore sans l'Explorateur.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn faire_a_sa_place(k: Option<VIRTUAL_KEY>) -> bool {
    let (m, n) = match k {
        None => (WM_SYSCOMMAND, SC_TASKLIST as usize),
        Some(k) => match liste().iter().position(|t| t.0 .0 == 0 && t.1 == k) {
            Some(n) => (WM_HOTKEY, (PREMIER as usize) + n),
            None => return false,
        },
    };
    unsafe { PostMessageW(Some(crate::chef()), m, WPARAM(n), LPARAM(0)) }.is_ok()
}
/// Windows + D : tout réduire, puis tout remettre.
pub fn montrer_le_bureau() {
    static REDUITES: Mutex<Vec<isize>> = Mutex::new(vec![]);
    let mut r = REDUITES.lock().unwrap_or_else(|e| e.into_inner());
    let h = crate::fenetres::h;
    let ouvertes: Vec<isize> = crate::fenetres::toutes().into_iter().filter(|f| crate::fenetres::compte(h(*f)) && !unsafe { IsIconic(h(*f)) }.as_bool()).collect();
    if ouvertes.is_empty() {
        // De la plus basse à la plus haute : elles se retrouvent dans le même ordre.
        for f in r.drain(..).rev().filter(|f| unsafe { IsIconic(h(*f)) }.as_bool()) {
            let _ = unsafe { ShowWindowAsync(h(f), SW_SHOWNOACTIVATE) };
        }
    } else {
        for f in &ouvertes {
            let _ = unsafe { ShowWindowAsync(h(*f), SW_SHOWMINNOACTIVE) };
        }
        *r = ouvertes;
    }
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
