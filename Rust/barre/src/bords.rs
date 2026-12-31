//! La place réservée au bord de l'écran, quand l'Explorateur n'est plus l'interface de Windows : c'est alors à nous de répondre aux
//! questions des barres (`SHAppBarMessage`) et de dire à Windows où les fenêtres agrandies s'arrêtent. Seul `interface` s'en sert.
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Une barre posée au bord d'un écran : la nôtre, ou celle d'un autre programme.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bord {
    f: isize,
    message: u32,
    cote: u32,
    place: Option<RECT>,
}
thread_local! { static ICI: RefCell<Vec<Bord>> = const { RefCell::new(vec![]) }; }

/// `APPBARDATA` telle qu'elle voyage d'un programme à l'autre : toujours 40 octets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Question {
    pub f: isize,
    pub message: u32,
    pub cote: u32,
    pub place: RECT,
    pub valeur: i64,
}
impl Question {
    pub fn lire(o: &[u8]) -> Option<Question> {
        let n = |a: usize| o.get(a..a + 4).map(|b| i32::from_le_bytes(b.try_into().unwrap()));
        Some(Question { f: n(4)? as isize, message: n(8)? as u32, cote: n(12)? as u32, place: RECT { left: n(16)?, top: n(20)?, right: n(24)?, bottom: n(28)? }, valeur: i64::from_le_bytes(o.get(32..40)?.try_into().unwrap()) })
    }
    pub fn ecrire(&self, o: &mut [u8]) {
        let p = self.place;
        for (n, v) in [self.f as i32, self.message as i32, self.cote as i32, p.left, p.top, p.right, p.bottom].into_iter().enumerate() {
            o[4 + n * 4..8 + n * 4].copy_from_slice(&v.to_le_bytes());
        }
        o[32..40].copy_from_slice(&self.valeur.to_le_bytes());
    }
}

/// La même chose que Windows : chacun se pose contre ceux qui étaient là avant lui.
fn ajuster(v: &[Bord], q: &Question, meme_ecran: impl Fn(&RECT) -> bool) -> RECT {
    let mut p = q.place;
    for r in v.iter().take_while(|b| b.f != q.f).filter(|b| b.cote == q.cote).filter_map(|b| b.place).filter(|r| meme_ecran(r)) {
        match q.cote {
            ABE_LEFT => p.left = p.left.max(r.right),
            ABE_TOP => p.top = p.top.max(r.bottom),
            ABE_RIGHT => p.right = p.right.min(r.left),
            _ => p.bottom = p.bottom.min(r.top),
        }
    }
    p
}
/// Ce qui reste de cet écran une fois toutes les barres posées.
fn reste(ecran: RECT, places: impl Iterator<Item = (u32, RECT)>) -> RECT {
    places.fold(ecran, |mut t, (cote, r)| {
        match cote {
            ABE_LEFT => t.left = t.left.max(r.right),
            ABE_TOP => t.top = t.top.max(r.bottom),
            ABE_RIGHT => t.right = t.right.min(r.left),
            _ => t.bottom = t.bottom.min(r.top),
        }
        t
    })
}
fn ecran_de(r: &RECT) -> HMONITOR {
    unsafe { MonitorFromRect(r, MONITOR_DEFAULTTONEAREST) }
}
fn infos(m: HMONITOR) -> MONITORINFO {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(m, &mut i) };
    i
}

/// La place que notre barre réserve sur l'écran principal ; sans réservation, une bande de même hauteur que d'habitude en bas de cet écran.
pub fn la_notre() -> Option<RECT> {
    let e = infos(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) }).rcMonitor;
    let notre = ICI.with(|i| i.try_borrow().ok()?.iter().filter(|b| crate::interface::programme(HWND(b.f as _)) == std::process::id()).filter_map(|b| b.place).find(|p| p.left >= e.left && p.right <= e.right && p.top >= e.top && p.bottom <= e.bottom));
    (e.right > e.left).then(|| notre.filter(|p| p.bottom > p.top).unwrap_or(RECT { top: e.bottom - (e.bottom - e.top) / 20, ..e }))
}
/// Répond à la place de l'Explorateur. `nous` : où est notre propre barre, pour qui demande celle de Windows.
pub fn repondre(quoi: u32, q: &mut Question, nous: RECT) -> usize {
    ICI.with(|i| {
        let mut v = i.borrow_mut();
        let n = v.iter().position(|b| b.f == q.f);
        match quoi {
            ABM_NEW if n.is_some() || q.f == 0 => 0,
            ABM_NEW => {
                v.push(Bord { f: q.f, message: q.message, cote: ABE_BOTTOM, place: None });
                1
            }
            ABM_REMOVE => {
                if let Some(n) = n {
                    let avait = v.remove(n).place.is_some();
                    if avait {
                        ranger(&v, q.f);
                    }
                }
                1
            }
            ABM_QUERYPOS | ABM_SETPOS => {
                let m = ecran_de(&q.place);
                q.place = ajuster(&v, q, |r| ecran_de(r) == m);
                if let (ABM_SETPOS, Some(n)) = (quoi, n) {
                    let neuf = Bord { cote: q.cote, place: Some(q.place), ..v[n] };
                    if v[n] != neuf {
                        v[n] = neuf;
                        ranger(&v, q.f);
                    }
                }
                1
            }
            ABM_GETTASKBARPOS => {
                let e = infos(ecran_de(&nous)).rcMonitor;
                (q.place, q.cote) = (nous, if nous.top - e.top < e.bottom - nous.bottom { ABE_TOP } else { ABE_BOTTOM });
                1
            }
            // « Toujours devant », sans se cacher : ce que Windows 11 répond.
            ABM_GETSTATE => ABS_ALWAYSONTOP as usize,
            ABM_GETAUTOHIDEBAR | ABM_GETAUTOHIDEBAREX => 0,
            _ => 1,
        }
    })
}
/// Dit à Windows la place qui reste, puis aux autres barres que quelque chose a bougé.
fn ranger(v: &[Bord], sauf: isize) {
    let a_faire: Vec<(RECT, RECT)> = crate::barre::ecrans()
        .into_iter()
        .filter_map(|m| {
            let i = infos(m);
            let t = reste(i.rcMonitor, v.iter().filter_map(|b| b.place.map(|p| (b.cote, p))).filter(|(_, p)| ecran_de(p) == m));
            (t != i.rcWork && t.right > t.left && t.bottom > t.top).then_some((i.rcWork, t))
        })
        .collect();
    if !a_faire.is_empty() && crate::interface::tenue() {
        // À part : une des fenêtres à étirer peut être figée.
        std::thread::spawn(move || {
            for (avant, mut t) in a_faire {
                // Sans annonce à tous les programmes : les fenêtres qu'on agrandira s'y tiennent d'elles-mêmes, et celles qui le sont déjà sont étirées ici.
                if unsafe { SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut t as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.is_ok() {
                    etirer(avant, t);
                }
            }
        });
    }
    for b in v.iter().filter(|b| b.f != sauf && b.message != 0) {
        const PLACES_CHANGEES: usize = 1;
        let _ = unsafe { PostMessageW(Some(HWND(b.f as _)), b.message, WPARAM(PLACES_CHANGEES), LPARAM(0)) };
    }
}
/// Les fenêtres déjà agrandies sur cet écran suivent la place qui a changé. Sans l'Explorateur, Windows ne le fait pas.
fn etirer(avant: RECT, apres: RECT) {
    unsafe extern "system" fn une(f: HWND, l: LPARAM) -> windows::core::BOOL {
        let (avant, apres) = &*(l.0 as *const (RECT, RECT));
        let mut r = RECT::default();
        if IsWindowVisible(f).as_bool() && IsZoomed(f).as_bool() && !IsIconic(f).as_bool() && GetWindowRect(f, &mut r).is_ok() {
            if let Some(n) = etiree(r, *avant, *apres) {
                let _ = SetWindowPos(f, None, n.left, n.top, n.right - n.left, n.bottom - n.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
            }
        }
        true.into()
    }
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&(avant, apres) as *const _ as _)) };
}
/// Sa nouvelle place, si elle remplissait l'ancienne : ses bords invisibles débordent d'autant qu'avant.
fn etiree(r: RECT, avant: RECT, apres: RECT) -> Option<RECT> {
    let d = |a: i32, b: i32| (a - b).abs() <= 20;
    (d(r.left, avant.left) && d(r.top, avant.top) && d(r.right, avant.right) && d(r.bottom, avant.bottom)).then(|| RECT {
        left: r.left + apres.left - avant.left,
        top: r.top + apres.top - avant.top,
        right: r.right + apres.right - avant.right,
        bottom: r.bottom + apres.bottom - avant.bottom,
    })
}
/// Une barre arrêtée de force ne rend pas sa place ; les écrans changent. À revoir de temps en temps.
pub fn verifier() {
    ICI.with(|i| {
        if let Ok(mut v) = i.try_borrow_mut() {
            v.retain(|b| unsafe { IsWindow(Some(HWND(b.f as _))) }.as_bool());
            ranger(&v, 0);
        }
    });
}
/// L'Explorateur reprend ce travail, avec sa propre liste.
pub fn oublier() {
    ICI.with(|i| i.borrow_mut().clear());
}

#[cfg(test)]
mod essais {
    use super::*;
    const E: RECT = RECT { left: 0, top: 0, right: 1000, bottom: 800 };
    #[test]
    fn chacun_contre_le_precedent() {
        let bas = |f, haut| Bord { f, message: 0, cote: ABE_BOTTOM, place: Some(RECT { top: haut, ..E }) };
        let v = [bas(1, 740), bas(2, 700)];
        let q = |f| Question { f, message: 0, cote: ABE_BOTTOM, place: RECT { top: 750, ..E }, valeur: 0 };
        assert_eq!(ajuster(&v, &q(1), |_| true).bottom, 800, "la première ne se gêne pas elle-même");
        assert_eq!(ajuster(&v, &q(2), |_| true).bottom, 740);
        assert_eq!(ajuster(&v, &q(3), |_| true).bottom, 700);
        assert_eq!(ajuster(&v, &q(3), |_| false).bottom, 800, "un autre écran ne compte pas");
    }
    #[test]
    fn ce_qui_reste() {
        let p = [(ABE_BOTTOM, RECT { top: 740, ..E }), (ABE_TOP, RECT { bottom: 30, ..E }), (ABE_BOTTOM, RECT { top: 760, ..E })];
        assert_eq!(reste(E, p.into_iter()), RECT { top: 30, bottom: 740, ..E });
    }
    #[test]
    fn les_agrandies_suivent() {
        let (avant, apres) = (RECT { bottom: 740, ..E }, E);
        let r = RECT { left: -8, top: -8, right: 1008, bottom: 748 };
        assert_eq!(etiree(r, avant, apres), Some(RECT { bottom: 808, ..r }));
        assert_eq!(etiree(RECT { bottom: 808, ..r }, apres, avant), Some(r), "et retour");
        assert_eq!(etiree(RECT { left: 1000, right: 2000, ..r }, avant, apres), None, "un autre écran");
    }
    #[test]
    fn aller_retour_des_octets() {
        let q = Question { f: 0x1234, message: 77, cote: 3, place: RECT { left: -5, top: 6, right: 7, bottom: 8 }, valeur: 2 };
        let mut o = [0u8; 40];
        q.ecrire(&mut o);
        assert_eq!(Question::lire(&o), Some(q));
        assert_eq!(Question::lire(&o[..30]), None);
    }
}
