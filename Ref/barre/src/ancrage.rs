//! Une fenêtre tirée à la souris contre un bord de l'écran prend sa moitié ; dans un coin, son quart. Sans l'Explorateur, Windows ne garde
//! que le bord du haut (elle s'agrandit), et la laisse sinon à moitié dehors.
//!
//! Aucun crochet dans les autres programmes : Windows prévient quand une fenêtre commence à bouger, et la souris n'est regardée que pendant
//! ce temps-là. Un cadre clair montre la place avant de lâcher. Le réglage « Ancrer les fenêtres » de Windows est respecté.
use crate::fenetres;
use crate::ranger::{self, Zone};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

/// À un bord que la souris traverse pour aller sur l'écran d'à côté, elle doit s'arrêter un instant.
const POSEE: Duration = Duration::from_millis(150);

struct Tirage {
    h: HWND,
    /// Les écrans pris par un jeu ou une vidéo en plein écran : aucune place n'y est proposée.
    pris: Vec<RECT>,
    /// Sa place au départ ; agrandie, celle qu'elle reprend en se décollant.
    depart: Option<RECT>,
    /// Windows réglé pour ne montrer qu'un contour : la fenêtre ne bouge qu'à la fin. Sinon, on attend de la voir bouger.
    contour: Option<POINT>,
    /// La même avec ses bords invisibles : c'est elle qui lui sera rendue.
    taille: RECT,
    /// La souris vient d'être lâchée, et Windows ne l'a pas encore annoncé.
    lachee: Option<Instant>,
    /// Rangée par nous avant ce geste.
    rangee: bool,
    minuterie: usize,
    /// La place visée, son cadre sur l'écran, et depuis quand.
    visee: Option<(Zone, RECT, Instant)>,
    montree: bool,
}
#[derive(Default)]
struct Ancrage {
    crochet: HWINEVENTHOOK,
    cadre: HWND,
    tirage: Option<Tirage>,
}
thread_local! { static ICI: RefCell<Ancrage> = RefCell::default(); }

/// Tant que l'Explorateur n'est plus là.
pub fn tenir(oui: bool) {
    let avant = ICI.with(|i| i.borrow_mut().crochet);
    if oui == !avant.is_invalid() {
        return;
    }
    if oui {
        let c = unsafe { SetWinEventHook(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND, None, Some(bouge), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
        ICI.with(|i| i.borrow_mut().crochet = c);
    } else {
        finir();
        let _ = unsafe { UnhookWinEvent(avant) };
        ICI.with(|i| i.borrow_mut().crochet = HWINEVENTHOOK::default());
    }
}
unsafe extern "system" fn bouge(_: HWINEVENTHOOK, quoi: u32, h: HWND, objet: i32, _: i32, _: u32, _: u32) {
    if objet != OBJID_WINDOW.0 {
        return;
    }
    if quoi == EVENT_SYSTEM_MOVESIZESTART {
        commencer(h);
    } else if let Some(t) = finir().filter(|t| t.h == h) {
        lacher(t);
    }
}
fn lire(q: SYSTEM_PARAMETERS_INFO_ACTION) -> bool {
    let mut oui = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(q, 0, Some(&mut oui as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    oui.as_bool()
}
fn souris() -> POINT {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}
fn rectangle(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}
/// Le curseur le dit : une double flèche, elle est étirée. Regarder où on l'a prise ne suffit pas, la souris est déjà plus loin.
fn en_double_fleche() -> bool {
    let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe { GetCursorInfo(&mut c) }.is_ok() && [IDC_SIZEWE, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZENESW].iter().any(|n| unsafe { LoadCursorW(None, *n) }.is_ok_and(|n| n == c.hCursor))
}
/// Au contour, rien ne bouge avant la fin : c'est l'endroit où elle a été prise qui dit si elle est déplacée ou étirée.
fn prise_par_un_bord(h: HWND, p: POINT, r: RECT) -> bool {
    let mut ou = 0;
    let l = LPARAM((p.y as u16 as u32 as isize) << 16 | p.x as u16 as isize);
    unsafe { SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), l, SMTO_ABORTIFHUNG, 100, Some(&mut ou)) };
    par_un_bord(ou as u32, p, r, 60 * unsafe { GetDpiForWindow(h) }.max(96) as i32 / 96)
}
/// Seulement ce qui est sûr : prise par le titre et tirée vite, la souris peut déjà être sur un bord, ou dehors. Le reste se voit à la fin.
fn par_un_bord(ou: u32, p: POINT, r: RECT, titre: i32) -> bool {
    let dehors = p.x < r.left || p.x >= r.right || p.y >= r.bottom;
    p.y > r.top + titre && ((HTLEFT..=HTBOTTOMRIGHT).contains(&ou) || dehors)
}
fn voulu() -> bool {
    lire(SPI_GETWINARRANGING) && lire(SPI_GETDOCKMOVING)
}
fn ecrans_pris() -> Vec<RECT> {
    fenetres::toutes().into_iter().filter_map(|f| {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let lu = unsafe { GetMonitorInfoW(MonitorFromWindow(HWND(f as _), MONITOR_DEFAULTTONEAREST), &mut m) }.as_bool();
        (lu && fenetres::plein_ecran(HWND(f as _), m.rcMonitor)).then_some(m.rcMonitor)
    }).collect()
}
fn commencer(h: HWND) {
    finir();
    let style = unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32;
    if !voulu() || crate::batterie::un_jeu_devant() || !fenetres::compte(h) || style & WS_THICKFRAME.0 == 0 {
        return;
    }
    let grande = unsafe { IsZoomed(h) }.as_bool();
    let contour = (!lire(SPI_GETDRAGFULLWINDOWS)).then(souris);
    if contour.is_some_and(|p| prise_par_un_bord(h, p, rectangle(h))) {
        return;
    }
    let minuterie = unsafe { SetTimer(None, 0, 30, Some(regarder)) };
    ICI.with(|i| i.borrow_mut().tirage = Some(Tirage { h, pris: ecrans_pris(), depart: (!grande).then(|| fenetres::place(h.0 as isize)), contour, taille: rectangle(h), lachee: None, rangee: !grande && ranger::rangee(h), minuterie, visee: None, montree: false }));
}
/// Le geste est fini, ou abandonné : plus de cadre, plus de minuterie.
fn finir() -> Option<Tirage> {
    let (t, cadre) = ICI.with(|i| {
        let mut i = i.borrow_mut();
        (i.tirage.take(), std::mem::take(&mut i.cadre))
    });
    unsafe {
        if let Some(t) = &t {
            let _ = KillTimer(None, t.minuterie);
        }
        if !cadre.is_invalid() {
            let _ = DestroyWindow(cadre);
        }
    }
    t
}
/// Étirée par un bord, et non déplacée : deux côtés voisins n'ont pas bougé. D'un écran à l'autre, une autre échelle change aussi la taille.
fn etiree(a: RECT, b: RECT) -> bool {
    let taille = |r: RECT| (r.right - r.left, r.bottom - r.top);
    taille(a) != taille(b) && (a.left == b.left || a.right == b.right) && (a.top == b.top || a.bottom == b.bottom)
}
/// La place que désigne la souris. `ailleurs` : y a-t-il un écran à cet endroit ? Vrai avec la place : elle doit s'y arrêter.
fn viser(p: POINT, m: RECT, k: f32, ailleurs: impl Fn(i32) -> bool) -> Option<(Zone, bool)> {
    let bande = |partage: bool| if partage { (8.0 * k) as i32 } else { 2 };
    let (a_gauche, a_droite) = (ailleurs(m.left - 1), ailleurs(m.right));
    let (col, partage) = if p.x < m.left + bande(a_gauche) {
        (1, a_gauche)
    } else if p.x >= m.right - bande(a_droite) {
        (2, a_droite)
    } else {
        return None;
    };
    let coin = ((m.bottom - m.top) as f32 * 0.14).min(150.0 * k) as i32;
    let rang = if p.y < m.top + coin { 1 } else if p.y >= m.bottom - coin { 2 } else { 0 };
    Some(((col, rang), partage))
}
extern "system" fn regarder(_: HWND, _: u32, _: usize, _: u32) {
    let Some((h, depart, contour, avant, montree)) = ICI.with(|i| i.borrow().tirage.as_ref().map(|t| (t.h, t.depart, t.contour, t.visee, t.montree))) else { return };
    unsafe {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        // Programme figé ou fermé en route : rien ne doit rester à l'écran.
        if GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g).is_err() || g.flags.0 & GUI_INMOVESIZE.0 == 0 {
            // Lâchée : l'annonce de Windows, qui la range, arrive juste après.
            let depuis = ICI.with(|i| i.borrow_mut().tirage.as_mut().map(|t| *t.lachee.get_or_insert_with(Instant::now)));
            if depuis.is_some_and(|d| d.elapsed() > Duration::from_millis(500)) {
                finir();
            }
            return;
        }
        let place = fenetres::place(h.0 as isize);
        let p = souris();
        match depart {
            // Pas encore bougée.
            _ if contour.is_some_and(|c| (c.x - p.x).abs() + (c.y - p.y).abs() < 8) => return,
            _ if contour.is_some() && en_double_fleche() => {
                finir();
                return;
            }
            _ if contour.is_some() => {}
            None if IsZoomed(h).as_bool() => return,
            None => return ICI.with(|i| _ = i.borrow_mut().tirage.as_mut().map(|t| (t.depart, t.taille) = (Some(place), rectangle(h)))),
            Some(d) if etiree(d, place) => {
                finir();
                return;
            }
            Some(d) if d == place => return,
            _ => {}
        }
        let e = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dx, mut dy) = (96, 96);
        let _ = (GetMonitorInfoW(e, &mut m), GetDpiForMonitor(e, MDT_EFFECTIVE_DPI, &mut dx, &mut dy));
        let k = dx as f32 / 96.0;
        let pris = ICI.with(|i| i.borrow().tirage.as_ref().is_some_and(|t| t.pris.contains(&m.rcMonitor)));
        let vise = if pris { None } else { viser(p, m.rcMonitor, k, |x| !MonitorFromPoint(POINT { x, y: p.y }, MONITOR_DEFAULTTONULL).is_invalid()) };
        let neuve = vise.map(|(z, partage)| {
            let r = ranger::cadre(z, m.rcWork);
            let depuis = avant.filter(|a| a.0 == z && a.1 == r).map_or(Instant::now(), |a| a.2);
            ((z, r, depuis), !partage || depuis.elapsed() >= POSEE)
        });
        let montrer = neuve.is_some_and(|n| n.1);
        let change = montree != montrer || montrer && avant.map(|a| a.1) != neuve.map(|n| n.0 .1);
        ICI.with(|i| {
            if let Some(t) = i.borrow_mut().tirage.as_mut() {
                (t.visee, t.montree) = (neuve.map(|n| n.0), montrer);
            }
        });
        if change {
            dessiner(h, neuve.filter(|_| montrer).map(|n| n.0 .1), k);
        }
    }
}
/// Le cadre, juste sous la fenêtre tirée. Il paraît et s'en va d'un coup.
fn dessiner(h: HWND, r: Option<RECT>, k: f32) {
    let mut f = ICI.with(|i| i.borrow().cadre);
    unsafe {
        let Some(r) = r else {
            let _ = ShowWindow(f, SW_HIDE);
            return;
        };
        if f.is_invalid() {
            let Ok(module) = GetModuleHandleW(None) else { return };
            let c = WNDCLASSW { lpfnWndProc: Some(cadre), hInstance: module.into(), lpszClassName: w!("OptiMonor.Ancrage"), hbrBackground: CreateSolidBrush(COLORREF(0x00FF_FAF6)), ..Default::default() };
            if RegisterClassW(&c) == 0 {
                let _ = DeleteObject(c.hbrBackground.into()); // déjà connue
            }
            let Ok(n) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("OptiMonor.Ancrage"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(module.into()), None) else { return };
            f = n;
            let _ = SetLayeredWindowAttributes(f, COLORREF(0), 120, LWA_ALPHA);
            let (rond, bord) = (DWMWCP_ROUND, COLORREF(0x00FF_FFFF));
            let _ = DwmSetWindowAttribute(f, DWMWA_WINDOW_CORNER_PREFERENCE, &rond as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(f, DWMWA_BORDER_COLOR, &bord as *const _ as _, 4);
            ICI.with(|i| i.borrow_mut().cadre = f);
        }
        let j = (8.0 * k) as i32;
        let _ = SetWindowPos(f, Some(h), r.left + j, r.top + j, r.right - r.left - 2 * j, r.bottom - r.top - 2 * j, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}
extern "system" fn cadre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    unsafe { DefWindowProcW(f, m, w, l) }
}
fn lacher(t: Tirage) {
    let place = fenetres::place(t.h.0 as isize);
    // Échap pendant le geste : Windows l'a remise où elle était.
    if t.depart == Some(place) || t.contour.is_some() && t.depart.is_some_and(|d| etiree(d, place)) {
        return;
    }
    if let Some((z, ..)) = t.visee.filter(|_| t.montree) {
        // Sa taille d'avant est celle du départ, pas celle qu'elle a au bord de l'écran.
        ranger::zone_depuis(t.h, z, t.depart.filter(|_| !t.rangee).map(|_| t.taille));
    } else if t.rangee && t.depart.is_some_and(|d| !etiree(d, place)) && !unsafe { IsZoomed(t.h) }.as_bool() {
        ranger::reprendre_sa_taille(t.h, rectangle(t.h), souris().x);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    const E: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    fn la(x: i32, y: i32, ailleurs: bool) -> Option<(Zone, bool)> {
        viser(POINT { x, y }, E, 1.0, |x| ailleurs && x >= 1920)
    }
    #[test]
    fn bords_et_coins() {
        assert_eq!(la(0, 540, false), Some(((1, 0), false)));
        assert_eq!(la(1919, 540, false), Some(((2, 0), false)));
        assert_eq!(la(0, 20, false), Some(((1, 1), false)));
        assert_eq!(la(1919, 1070, false), Some(((2, 2), false)));
        assert_eq!(la(960, 0, false), None);
        assert_eq!(la(10, 540, false), None);
    }
    #[test]
    fn entre_deux_ecrans() {
        assert_eq!(la(1914, 540, true), Some(((2, 0), true)));
        assert_eq!(la(1914, 540, false), None);
        assert_eq!(la(0, 540, true), Some(((1, 0), false)));
    }
    #[test]
    fn au_contour_l_endroit_le_dit() {
        let r = RECT { left: 300, top: 200, right: 700, bottom: 480 };
        let la = |ou, x, y| par_un_bord(ou, POINT { x, y }, r, 60);
        assert!(!la(HTCAPTION, 400, 210) && la(HTLEFT, 304, 350) && la(HTBOTTOMRIGHT, 699, 479));
        assert!(la(HTNOWHERE as u32, 290, 350), "sortie par le côté");
        assert!(!la(HTNOWHERE as u32, 290, 190), "sortie par le haut, depuis le titre");
        assert!(!la(HTTOP, 460, 201) && !la(HTLEFT, 302, 214), "titre tiré vite, la souris passe sur un bord");
    }
    #[test]
    fn etirer_n_est_pas_deplacer() {
        let d = RECT { left: 100, top: 100, right: 600, bottom: 400 };
        assert!(etiree(d, RECT { right: 700, ..d }));
        assert!(etiree(d, RECT { left: 50, top: 60, ..d }));
        assert!(!etiree(d, RECT { left: 150, top: 120, right: 650, bottom: 420 }));
        // Un écran à une autre échelle : tout a bougé.
        assert!(!etiree(d, RECT { left: 2000, top: 130, right: 2750, bottom: 580 }));
    }
}
