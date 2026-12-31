//! Ce que la barre demande à Windows en appuyant à sa place sur ses raccourcis : menu Démarrer, recherche, vue des tâches.
#[cfg(not(feature = "scenario"))]
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
#[cfg(not(feature = "scenario"))]
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_TASKLIST, WM_SYSCOMMAND};

/// La touche Windows seule, ou avec une autre.
#[cfg(not(feature = "scenario"))]
pub fn windows_et(touche: Option<VIRTUAL_KEY>) {
    // Sans l'Explorateur, plus personne n'écoute ces touches : la barre fait elle-même ce qu'elles demandaient.
    if crate::interface::tenue() && crate::touches::faire_a_sa_place(touche) {
        return;
    }
    // Windows ignore nos touches quand un programme administrateur est devant. Le menu Démarrer a une autre porte : la barre de Windows elle-même.
    if touche.is_none() && crate::droits::devant_protege() {
        if let Some(f) = crate::explorateur::barres().first() {
            let _ = unsafe { PostMessageW(Some(HWND(*f as _)), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0)) };
            return;
        }
    }
    let une = |k: VIRTUAL_KEY, monte: bool| {
        let mut o = if monte { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        if k == VK_LWIN {
            o |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: o, ..Default::default() } } }
    };
    let mut v = vec![une(VK_LWIN, false)];
    if let Some(t) = touche {
        v.extend([une(t, false), une(t, true)]);
    }
    v.push(une(VK_LWIN, true));
    unsafe { SendInput(&v, size_of::<INPUT>() as i32) };
}
/// Pendant un essai, rien n'est envoyé : la touche irait au bureau de la personne qui se sert du PC.
#[cfg(feature = "scenario")]
pub fn windows_et(touche: Option<VIRTUAL_KEY>) {
    crate::scenario::noter_touche(touche.map_or(0, |t| t.0));
}
pub fn appuyee(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}
