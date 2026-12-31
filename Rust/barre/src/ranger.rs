//! Windows + flèches pendant le remplacement : l'Explorateur s'en chargeait. Mêmes règles que lui : les côtés, les coins, agrandie, réduite, l'écran d'à côté.
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fleche {
    Gauche,
    Droite,
    Haut,
    Bas,
}
use Fleche::*;
/// Colonne (0 : toute la largeur, 1 : gauche, 2 : droite), puis rangée (0 : toute la hauteur, 1 : haut, 2 : bas).
pub type Zone = (u8, u8);
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Libre,
    Agrandie,
    Zone(Zone),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Geste {
    Rien,
    Agrandir,
    Remettre,
    Reduire,
    Ranger(Zone),
    /// Sur l'écran d'à côté, s'il y en a un.
    Ailleurs(Zone),
}
fn geste(p: Place, f: Fleche) -> Geste {
    use Geste::*;
    match (p, f) {
        (Place::Libre | Place::Agrandie, Gauche) => Ranger((1, 0)),
        (Place::Libre | Place::Agrandie, Droite) => Ranger((2, 0)),
        (Place::Libre, Haut) => Agrandir,
        (Place::Libre, Bas) => Reduire,
        (Place::Agrandie, Haut) => Rien,
        (Place::Agrandie, Bas) => Remettre,
        (Place::Zone((1, r)), Gauche) => Ailleurs((2, r)),
        (Place::Zone((2, r)), Droite) => Ailleurs((1, r)),
        (Place::Zone((_, 0)), Gauche | Droite) => Remettre,
        (Place::Zone((_, r)), Gauche) => Ranger((1, r)),
        (Place::Zone((_, r)), Droite) => Ranger((2, r)),
        (Place::Zone((c, 0)), Haut) => Ranger((c, 1)),
        (Place::Zone((c, 2)), Haut) if c != 0 => Ranger((c, 0)),
        (Place::Zone(_), Haut) => Agrandir,
        (Place::Zone((c, 0)), Bas) => Ranger((c, 2)),
        (Place::Zone((0, 1)), Bas) => Remettre,
        (Place::Zone((c, 1)), Bas) => Ranger((c, 0)),
        (Place::Zone(_), Bas) => Reduire,
    }
}
pub fn cadre((c, r): Zone, t: RECT) -> RECT {
    let (mx, my) = ((t.left + t.right) / 2, (t.top + t.bottom) / 2);
    RECT { left: if c == 2 { mx } else { t.left }, right: if c == 1 { mx } else { t.right }, top: if r == 2 { my } else { t.top }, bottom: if r == 1 { my } else { t.bottom } }
}
fn proche(a: RECT, b: RECT) -> bool {
    [(a.left, b.left), (a.top, b.top), (a.right, b.right), (a.bottom, b.bottom)].iter().all(|(a, b)| (a - b).abs() <= 4)
}
/// Celles que nous avons rangées, et leur place d'avant.
static AVANT: Mutex<Vec<(isize, RECT)>> = Mutex::new(vec![]);

fn travail(m: HMONITOR) -> Option<RECT> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(m, &mut i) }.as_bool().then_some(i.rcWork)
}
/// L'écran d'à côté, celui dont le milieu est le plus proche de ce côté-là.
fn voisin(ici: RECT, tous: &[(isize, RECT)], a_droite: bool) -> Option<(isize, RECT)> {
    let milieu = |r: &RECT| (r.left + r.right) / 2;
    let d = |r: &RECT| (milieu(r) - milieu(&ici)) * if a_droite { 1 } else { -1 };
    tous.iter().filter(|(_, r)| d(r) > 0).min_by_key(|(_, r)| (d(r), (r.top - ici.top).abs())).copied()
}
/// La fenêtre devant, d'après la flèche ; `ecran` : Maj est tenue, elle change seulement d'écran.
pub fn fleche(f: Fleche, ecran: bool) {
    deplacer(unsafe { GetForegroundWindow() }, f, ecran, None);
}
/// Cette fenêtre, là, sans passer par les flèches.
pub fn zone(h: HWND, z: Zone) {
    deplacer(h, Haut, false, Some(z));
}
/// Tirée là à la souris (`ancrage`) : la place à garder est celle du début du geste.
pub fn zone_depuis(h: HWND, z: Zone, depart: Option<RECT>) {
    zone(h, z);
    if let Some(d) = depart {
        AVANT.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().filter(|x| x.0 == h.0 as isize).for_each(|x| x.1 = d);
    }
}
/// Rangée par nous, et encore à cette place.
pub fn rangee(h: HWND) -> bool {
    let mut vue = RECT::default();
    let lue = unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut vue as *mut _ as _, size_of::<RECT>() as u32) }.is_ok();
    let t = travail(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) });
    lue && t.is_some_and(|t| (0..9).filter(|n| *n > 0).any(|n| proche(cadre((n / 3, n % 3), t), vue))) && AVANT.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|x| x.0 == h.0 as isize)
}
/// Rangée, puis tirée ailleurs : sa taille d'avant, le titre toujours sous la souris.
pub fn reprendre_sa_taille(h: HWND, ici: RECT, souris: i32) {
    let mut a = AVANT.lock().unwrap_or_else(|e| e.into_inner());
    let Some(d) = a.iter().position(|x| x.0 == h.0 as isize).map(|n| a.remove(n).1) else { return };
    let (large, avant) = ((ici.right - ici.left).max(1), d.right - d.left);
    let x = souris - (souris - ici.left).clamp(0, large) * avant / large;
    let _ = unsafe { SetWindowPos(h, None, x, ici.top, avant, d.bottom - d.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS) };
}
fn deplacer(h: HWND, f: Fleche, ecran: bool, la: Option<Zone>) {
    if h.is_invalid() || !crate::fenetres::compte(h) {
        return;
    }
    unsafe {
        let style = WINDOW_STYLE(GetWindowLongPtrW(h, GWL_STYLE) as u32);
        let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let Some(t) = travail(m) else { return };
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return;
        }
        // Ce qui se voit d'elle, sans ses bords invisibles.
        let mut vue = r;
        let _ = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut vue as *mut _ as _, size_of::<RECT>() as u32);
        let grande = IsZoomed(h).as_bool();
        let zones: Vec<Zone> = (0..3).flat_map(|c| (0..3).map(move |r| (c, r))).filter(|z| *z != (0, 0)).collect();
        let place = if grande { Place::Agrandie } else { zones.iter().find(|z| proche(cadre(**z, t), vue)).map_or(Place::Libre, |z| Place::Zone(*z)) };
        let ecrans: Vec<(isize, RECT)> = crate::barre::ecrans().into_iter().filter_map(|m| travail(m).map(|t| (m.0 as isize, t))).collect();
        let mut avant = AVANT.lock().unwrap_or_else(|e| e.into_inner());
        avant.retain(|(f, _)| IsWindow(Some(crate::fenetres::h(*f))).as_bool());
        let poser = |n: RECT| SetWindowPos(h, None, n.left, n.top, n.right - n.left, n.bottom - n.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
        if ecran {
            let Some((_, la)) = matches!(f, Gauche | Droite).then(|| voisin(t, &ecrans, f == Droite)).flatten() else { return };
            // Même coin, à la même distance, sans dépasser.
            let (l, ht) = ((r.right - r.left).min(la.right - la.left), (r.bottom - r.top).min(la.bottom - la.top));
            let (x, y) = ((la.left + r.left - t.left).clamp(la.left, la.right - l), (la.top + r.top - t.top).clamp(la.top, la.bottom - ht));
            if grande {
                // Remise à sa taille là-bas, puis agrandie : elle prend tout ce nouvel écran.
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                if GetWindowPlacement(h, &mut p).is_ok() {
                    let n = p.rcNormalPosition;
                    let (dx, dy) = (la.left - t.left, la.top - t.top);
                    p.rcNormalPosition = RECT { left: n.left + dx, right: n.right + dx, top: n.top + dy, bottom: n.bottom + dy };
                    p.showCmd = SW_SHOWNOACTIVATE.0 as u32;
                    p.flags = WPF_ASYNCWINDOWPLACEMENT;
                    let _ = SetWindowPlacement(h, &p);
                    let _ = ShowWindowAsync(h, SW_MAXIMIZE);
                }
            } else {
                let _ = poser(RECT { left: x, top: y, right: x + l, bottom: y + ht });
            }
            return;
        }
        let mut ranger = |z: Zone, t: RECT| {
            if !style.contains(WS_THICKFRAME) {
                return;
            }
            // Agrandie : ses bords invisibles ne se mesurent qu'une fois remise.
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(h, &mut p);
            if grande || place == Place::Libre {
                let n = if grande { p.rcNormalPosition } else { r };
                avant.retain(|x| x.0 != h.0 as isize);
                avant.push((h.0 as isize, n));
            }
            if grande {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                let _ = GetWindowRect(h, &mut r);
                vue = r;
                let _ = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut vue as *mut _ as _, size_of::<RECT>() as u32);
            }
            let c = cadre(z, t);
            if let Err(e) = poser(RECT { left: c.left - (vue.left - r.left), top: c.top - (vue.top - r.top), right: c.right + (r.right - vue.right), bottom: c.bottom + (r.bottom - vue.bottom) }) {
                crate::noter(&format!("cette fenêtre ne se laisse pas ranger : {e}"));
            }
        };
        match la.map_or_else(|| geste(place, f), Geste::Ranger) {
            Geste::Rien => {}
            Geste::Agrandir if style.contains(WS_MAXIMIZEBOX) => _ = ShowWindowAsync(h, SW_MAXIMIZE),
            Geste::Reduire if style.contains(WS_MINIMIZEBOX) => _ = ShowWindowAsync(h, SW_MINIMIZE),
            Geste::Agrandir | Geste::Reduire => {}
            Geste::Remettre if grande => _ = ShowWindowAsync(h, SW_RESTORE),
            Geste::Remettre => {
                if let Some(n) = avant.iter().position(|x| x.0 == h.0 as isize) {
                    let _ = poser(avant.remove(n).1);
                }
            }
            Geste::Ranger(z) => ranger(z, t),
            Geste::Ailleurs(z) => {
                if let Some((_, la)) = voisin(t, &ecrans, f == Droite) {
                    ranger(z, la);
                }
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    const T: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    #[test]
    fn comme_windows() {
        let suite = |v: &[Fleche]| {
            v.iter().fold(Place::Libre, |p, f| match geste(p, *f) {
                Geste::Rien => p,
                Geste::Agrandir => Place::Agrandie,
                Geste::Remettre | Geste::Reduire => Place::Libre,
                Geste::Ranger(z) | Geste::Ailleurs(z) => Place::Zone(z),
            })
        };
        assert_eq!(suite(&[Gauche]), Place::Zone((1, 0)));
        assert_eq!(suite(&[Gauche, Haut]), Place::Zone((1, 1)));
        assert_eq!(suite(&[Gauche, Haut, Haut]), Place::Agrandie);
        assert_eq!(suite(&[Gauche, Droite]), Place::Libre);
        assert_eq!(suite(&[Droite, Bas, Gauche]), Place::Zone((1, 2)));
        assert_eq!(suite(&[Haut, Bas]), Place::Libre);
        assert_eq!(geste(Place::Libre, Bas), Geste::Reduire);
        assert_eq!(geste(Place::Zone((1, 0)), Gauche), Geste::Ailleurs((2, 0)));
    }
    #[test]
    fn moities_et_coins() {
        assert_eq!(cadre((1, 0), T), RECT { right: 960, ..T });
        assert_eq!(cadre((2, 2), T), RECT { left: 960, top: 540, ..T });
        assert!(proche(cadre((2, 0), T), RECT { left: 958, ..T }));
        assert!(!proche(cadre((2, 0), T), T));
    }
    #[test]
    fn ecran_d_a_cote() {
        let (g, d) = ((1, RECT { left: -1920, right: 0, ..T }), (3, RECT { left: 1920, right: 4480, ..T }));
        let tous = [g, (2, T), d];
        assert_eq!(voisin(T, &tous, true).map(|x| x.0), Some(3));
        assert_eq!(voisin(T, &tous, false).map(|x| x.0), Some(1));
        assert_eq!(voisin(d.1, &tous, true), None);
    }
}
