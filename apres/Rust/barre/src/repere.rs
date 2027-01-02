//! Où est « la barre de Windows », pour les programmes qui posent leur menu près d'elle ou près de l'heure. Sans l'Explorateur, c'est notre
//! fenêtre d'icônes qui leur répond : elle se tient, invisible, là où notre barre réserve sa place, avec les deux fenêtres intérieures que
//! ces programmes cherchent par leur nom.
use crate::bords;
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// La zone près de l'heure, puis l'heure.
    static DEDANS: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
    static PLACE: Cell<(RECT, RECT)> = const { Cell::new((RECT { left: 0, top: 0, right: 0, bottom: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 })) };
}

/// Avec la fenêtre d'icônes, et fermées avec elle.
pub fn ouvrir(plateau: HWND) -> Result<()> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let une = |classe: PCWSTR, pere: HWND| {
            let c = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW_), hInstance: module.into(), lpszClassName: classe, ..Default::default() };
            RegisterClassW(&c); // déjà connue si on a déjà remplacé une fois
            CreateWindowExW(WINDOW_EX_STYLE(0), classe, None, WS_CHILD, 0, 0, 0, 0, Some(pere), None, Some(module.into()), None)
        };
        let zone = une(w!("TrayNotifyWnd"), plateau)?;
        let heure = une(w!("TrayClockWClass"), zone)?;
        DEDANS.set((zone.0 as isize, heure.0 as isize));
        PLACE.take();
    }
    Ok(())
}
#[allow(non_snake_case)]
extern "system" fn DefWindowProcW_(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(f, m, w, l) }
}
/// La zone de l'heure, dans cette barre : autour des icônes si on sait où elles sont, sinon au bout.
fn zone(barre: RECT, icones: Option<RECT>) -> RECT {
    let r = icones.filter(|i| i.right > i.left && i.left >= barre.left && i.right <= barre.right);
    RECT { left: r.map_or(barre.right - (barre.right - barre.left) / 8, |i| i.left), right: r.map_or(barre.right, |i| i.right), ..barre }
}
/// Remet tout en place. `icones` : le rectangle qui les contient toutes, sur l'écran de la barre principale.
pub fn suivre(plateau: HWND, icones: Option<RECT>) {
    if plateau.is_invalid() || !crate::interface::tenue() {
        return;
    }
    let Some(barre) = bords::la_notre() else { return };
    let z = zone(barre, icones);
    if PLACE.replace((barre, z)) == (barre, z) {
        return;
    }
    let (f, heure) = DEDANS.get();
    let (l, h) = (z.right - z.left, barre.bottom - barre.top);
    unsafe {
        let _ = SetWindowPos(plateau, None, barre.left, barre.top, barre.right - barre.left, h, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = SetWindowPos(HWND(f as _), None, z.left - barre.left, 0, l, h, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = SetWindowPos(HWND(heure as _), None, l * 2 / 3, 0, l - l * 2 / 3, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn autour_des_icones() {
        let b = RECT { left: 0, top: 1000, right: 1600, bottom: 1060 };
        assert_eq!(zone(b, None), RECT { left: 1400, ..b });
        assert_eq!(zone(b, Some(RECT { left: 900, top: 1010, right: 1100, bottom: 1040 })), RECT { left: 900, right: 1100, ..b });
        // Sur un autre écran, ou nulle part.
        assert_eq!(zone(b, Some(RECT { left: 1700, top: 0, right: 1800, bottom: 40 })), RECT { left: 1400, ..b });
        assert_eq!(zone(b, Some(RECT::default())), RECT { left: 1400, ..b });
    }
}
