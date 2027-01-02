//! Tout ce qui se demande à l'Explorateur à propos de ses barres : où elles sont, leur découpe, « se cacher toute seule », la place
//! réservée au bord de l'écran. Il peut être figé, en train de redémarrer ou absent : ici, rien ne l'attend sans limite.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Le bureau où tourne ce programme : « Default » pour celui de la personne.
pub fn bureau() -> String {
    let mut t = [0u16; 128];
    let _ = unsafe { GetThreadDesktop(GetCurrentThreadId()).and_then(|d| GetUserObjectInformationW(HANDLE(d.0), UOI_NAME, Some(t.as_mut_ptr() as _), 256, None)) };
    String::from_utf16_lossy(&t).trim_end_matches('\0').to_string()
}
/// La version d'essai ne touche jamais à la vraie barre, même si on le lui demande.
pub fn permis() -> bool {
    let b = bureau();
    !b.is_empty() && !b.eq_ignore_ascii_case("Winlogon") && (cfg!(not(feature = "scenario")) || !b.eq_ignore_ascii_case("Default") || std::env::var_os("GITHUB_ACTIONS").is_some())
}

// -------------------------------------------------------- Attendre, mais pas sans fin ------

/// Attend que ce soit fini, `ms` au plus, en répondant à ceux qui nous parlent pendant ce temps : l'Explorateur en fait partie.
pub fn patienter(ms: u64, quand: Option<HANDLE>, mut fini: impl FnMut() -> bool) -> bool {
    let debut = Instant::now();
    loop {
        if fini() {
            return true;
        }
        let reste = ms.saturating_sub(debut.elapsed().as_millis() as u64);
        if reste == 0 {
            return false;
        }
        // Sans évènement à attendre, un coup d'œil toutes les cinq millisecondes.
        let pas = if quand.is_some() { reste } else { reste.min(5) } as u32;
        unsafe {
            MsgWaitForMultipleObjects(quand.as_ref().map(std::slice::from_ref), false, pas, QS_SENDMESSAGE);
            let mut m = MSG::default();
            let _ = PeekMessageW(&mut m, None, 0, 0, PEEK_MESSAGE_REMOVE_TYPE(PM_NOREMOVE.0 | QS_SENDMESSAGE.0 << 16));
        }
    }
}

type Travail = Box<dyn FnOnce() + Send>;
/// Le fil qui parle à l'Explorateur. Un seul, pour que les demandes lui arrivent dans l'ordre : la dernière est bien celle qui reste.
static FIL: Mutex<Option<Sender<Travail>>> = Mutex::new(None);
static EN_COURS: AtomicU32 = AtomicU32::new(0);
struct Signal(HANDLE);
unsafe impl Send for Signal {}
impl Drop for Signal {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Fait cet appel à part et attend sa réponse un court instant. Rien : pas de réponse à temps.
fn a_part<T: Send + 'static>(ms: u64, quoi: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if EN_COURS.load(Ordering::Acquire) > 4 {
        return None; // déjà bloqué : n'en rajoutons pas
    }
    let (fait, reponse) = channel();
    let ici = Signal(unsafe { CreateEventW(None, true, false, None) }.ok()?);
    let mut autre = HANDLE::default();
    let moi = unsafe { GetCurrentProcess() };
    unsafe { DuplicateHandle(moi, ici.0, moi, &mut autre, 0, false, DUPLICATE_SAME_ACCESS) }.ok()?;
    let la = Signal(autre);
    let travail: Travail = Box::new(move || {
        let _ = fait.send(quoi());
        EN_COURS.fetch_sub(1, Ordering::Release);
        let la = la;
        let _ = unsafe { SetEvent(la.0) };
    });
    let mut f = FIL.lock().unwrap_or_else(|e| e.into_inner());
    if f.is_none() {
        let (vers, recus) = channel::<Travail>();
        std::thread::Builder::new().stack_size(128 << 10).spawn(move || recus.into_iter().for_each(|t| t())).ok()?;
        *f = Some(vers);
    }
    EN_COURS.fetch_add(1, Ordering::Acquire);
    f.as_ref()?.send(travail).ok()?;
    drop(f);
    let mut r = None;
    patienter(ms, Some(ici.0), || {
        r = reponse.try_recv().ok();
        r.is_some()
    });
    r
}

// -------------------------------------------------------- Les barres de Windows ------

/// La barre principale, puis celles des autres écrans. Jamais nos propres fenêtres.
pub fn barres() -> Vec<isize> {
    let mut v = vec![];
    for classe in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut f = HWND::default();
        while let Ok(x) = unsafe { FindWindowExW(None, Some(f), classe, None) } {
            // La fenêtre de nos icônes a la même classe : vue depuis le secours, elle est à un autre programme que lui.
            if !a_ce_programme(x) && !crate::plateau::a_nous(x) && de_windows(x) {
                v.push(x.0 as isize);
            }
            f = x;
        }
    }
    v
}
/// D'autres barres prennent le même nom pour recevoir les icônes : les cacher ou leur parler comme à celle de Windows les abîmerait. Un
/// programme qui ne dit pas son nom est cru : mieux vaut ça que perdre la vraie.
pub fn de_windows(f: HWND) -> bool {
    use std::sync::Mutex;
    static CONNUES: Mutex<Vec<(isize, u32, bool)>> = Mutex::new(vec![]);
    if cfg!(any(test, feature = "scenario")) {
        return true; // le faux Explorateur des essais
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
    let mut c = CONNUES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = c.iter().find(|x| (x.0, x.1) == (f.0 as isize, pid)) {
        return x.2;
    }
    let oui = crate::fenetres::chemin(pid).is_none_or(|p| p.to_lowercase().ends_with("\\explorer.exe"));
    if c.len() > 16 {
        c.clear();
    }
    c.push((f.0 as isize, pid, oui));
    oui
}
fn a_ce_programme(f: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
    pid == std::process::id()
}
/// Cette fenêtre est-elle une barre de Windows, principale ou non ?
pub fn est_une_barre(f: HWND) -> bool {
    let mut t = [0u16; 32];
    let n = unsafe { GetClassNameW(f, &mut t) }.max(0) as usize;
    matches!(String::from_utf16_lossy(&t[..n]).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") && !a_ce_programme(f) && !crate::plateau::a_nous(f)
}
fn place(f: isize) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(HWND(f as _), &mut r) }.ok().map(|_| r)
}
/// Découpée jusqu'au vide : elle est là, mais rien ne se voit et la souris passe au travers.
pub fn vide(f: isize) -> bool {
    let mut r = RECT::default();
    let s = unsafe { GetWindowRgnBox(HWND(f as _), &mut r) };
    s == NULLREGION
}
/// Ce qui dit que c'est nous qui l'avons rendue transparente : à défaire aussi.
const COUCHE: PCWSTR = w!("OptiMonor.Couche");
/// Transparente : même si l'Explorateur refait sa découpe, rien ne se voit avant que nous la vidions de nouveau.
pub fn transparente(f: isize) -> bool {
    let mut a = 255;
    let mut quoi = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
    unsafe { GetLayeredWindowAttributes(HWND(f as _), None, Some(&mut a), Some(&mut quoi)) }.is_ok() && quoi.contains(LWA_ALPHA) && a == 0
}
/// Attend une réponse de l'Explorateur : à appeler à part.
fn rendre_transparente(f: isize, oui: bool) {
    let h = HWND(f as _);
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let couche = WS_EX_LAYERED.0 as isize;
        if oui {
            if style & couche == 0 {
                let _ = SetPropW(h, COUCHE, Some(HANDLE(1 as _)));
                SetWindowLongPtrW(h, GWL_EXSTYLE, style | couche);
            }
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA);
        } else if transparente(f) {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            if RemovePropW(h, COUCHE).is_ok_and(|p| !p.is_invalid()) {
                SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) & !couche);
            }
        }
    }
}
/// L'écran d'une barre de Windows. Réglée pour se cacher toute seule, elle glisse presque entière sur l'écran d'à côté.
pub fn ecran_de(f: isize) -> isize {
    let Some(r) = place(f) else { return 0 };
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let couchee = r.right - r.left >= r.bottom - r.top;
    let (debut, fin) = if couchee { ((x, r.top), (x, r.bottom - 1)) } else { ((r.left, y), (r.right - 1, y)) };
    let ecran = |p: (i32, i32)| unsafe { MonitorFromPoint(POINT { x: p.0, y: p.1 }, MONITOR_DEFAULTTONEAREST) };
    let (a, b) = (ecran(debut), ecran(fin));
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(a, &mut i) };
    let premier = if couchee { depasse_apres(r.top, r.bottom, i.rcMonitor.bottom) } else { depasse_apres(r.left, r.right, i.rcMonitor.right) };
    if a == b || premier { a.0 as isize } else { b.0 as isize }
}
/// À cheval sur deux écrans : elle est à celui où il n'en reste qu'un trait.
fn depasse_apres(debut: i32, fin: i32, bout: i32) -> bool {
    bout - debut < (fin - debut) / 2
}
/// L'Explorateur est-il là, et répond-il ?
pub fn repond(ms: u32) -> bool {
    barres().first().is_some_and(|f| {
        let mut r = 0usize;
        unsafe { SendMessageTimeoutW(HWND(*f as _), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, ms, Some(&mut r)) }.0 != 0
    })
}

// ---------------------------------------------------------------- Leur découpe ------

/// Les découpes que l'Explorateur n'a pas encore faites : entière ou vide.
static VOULUES: Mutex<Option<HashMap<isize, bool>>> = Mutex::new(None);
fn voulues<T>(quoi: impl FnOnce(&mut HashMap<isize, bool>) -> T) -> T {
    quoi(VOULUES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}
/// Une découpe est demandée pour cette barre, et pas encore faite.
pub fn en_route(f: isize) -> bool {
    voulues(|v| v.contains_key(&f))
}
/// L'Explorateur doit répondre pour changer la découpe : demandé à part, une seule demande à la fois par barre. La dernière volonté compte.
pub fn decouper(f: isize, entiere: bool) {
    if voulues(|v| v.insert(f, entiere)).is_none() {
        let fil = std::thread::Builder::new().stack_size(128 << 10).spawn(move || loop {
            let Some(voulue) = voulues(|v| v.get(&f).copied()) else { return };
            if voulue || !transparente(f) {
                rendre_transparente(f, !voulue);
            }
            if let Some(r) = if voulue { place(f) } else { Some(RECT::default()) } {
                unsafe {
                    // Entière : la même découpe que celle de l'Explorateur, tout le tour de la fenêtre (lue sur une vraie barre de Windows 11).
                    let d = CreateRectRgn(0, 0, r.right - r.left, r.bottom - r.top);
                    if SetWindowRgn(HWND(f as _), Some(d), true) == 0 {
                        let _ = DeleteObject(d.into()); // sinon elle est à Windows
                    }
                }
            }
            let finie = voulues(|v| {
                let finie = v.get(&f) == Some(&voulue);
                if finie {
                    v.remove(&f);
                }
                finie
            });
            if finie {
                return;
            }
        });
        if fil.is_err() {
            voulues(|v| v.remove(&f));
        }
    }
}
/// Rend leur découpe à ces barres et les remontre. Vrai si c'est fait pour toutes.
pub fn rendre_entieres(v: &[isize], ms: u64) -> bool {
    // Celles dont la découpe vide est encore en route comptent aussi : elle finirait après nous.
    for f in v.iter().filter(|f| vide(**f) || transparente(**f) || en_route(**f)) {
        decouper(*f, true);
    }
    let fait = patienter(ms, None, || !v.iter().any(|f| en_route(*f)));
    for f in v {
        let h = HWND(*f as _);
        if !unsafe { IsWindowVisible(h) }.as_bool() {
            let _ = unsafe { ShowWindowAsync(h, SW_SHOWNA) };
        }
    }
    fait && v.iter().all(|f| !vide(*f) && !transparente(*f))
}

// ------------------------------------------------------ La voie des barres (SHAppBarMessage) ------

/// Le temps laissé à l'Explorateur pour chaque question.
const REPONSE: u64 = 400;
pub struct Rendu {
    pub oui: usize,
    pub bord: u32,
    pub place: RECT,
}
/// Une demande à l'Explorateur, qu'il ait répondu ou non.
pub fn demander(quoi: u32, f: isize, bord: u32, rc: RECT, valeur: isize) -> Option<Rendu> {
    // Sans l'Explorateur, c'est notre propre fenêtre d'icônes qui répond (voir `bords`).
    if !crate::interface::tenue() && !repond(200) {
        return None;
    }
    let avant = crate::plateau::manques();
    let r = a_part(REPONSE, move || {
        let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: HWND(f as _), uCallbackMessage: crate::M_PLACE, uEdge: bord, rc, lParam: LPARAM(valeur) };
        let oui = unsafe { SHAppBarMessage(quoi, &mut a) };
        Rendu { oui, bord: a.uEdge, place: a.rc }
    })?;
    // La demande passe par notre propre fenêtre d'icônes : c'est elle qui sait si l'Explorateur s'est tu.
    (crate::plateau::manques() == avant).then_some(r)
}
/// Le réglage « se cacher toute seule » de Windows. Rien : pas de réponse.
pub fn etat() -> Option<u32> {
    demander(ABM_GETSTATE, 0, 0, RECT::default(), 0).map(|r| r.oui as u32)
}
/// Change ce réglage, et vérifie qu'il a changé.
pub fn mettre_etat(e: u32) -> bool {
    // Le reste de cet état n'existe plus dans Windows 11 : il ne reviendrait jamais.
    let voulu = |v: Option<u32>| v.is_some_and(|v| (v ^ e) & ABS_AUTOHIDE == 0);
    match etat() {
        None => false,
        la if voulu(la) => true,
        _ => {
            let f = barres().first().copied().unwrap_or(0);
            let fait = demander(ABM_SETSTATE, f, 0, RECT::default(), e as isize).is_some();
            // La place libre change : l'Explorateur va raccrocher les icônes du bureau à une autre grille.
            crate::icones::remettre();
            fait && (0..5).any(|n| {
                if n > 0 {
                    std::thread::sleep(Duration::from_millis(40));
                }
                voulu(etat())
            })
        }
    }
}
/// Le bord où Windows a mis la sienne. Rien : pas de réponse.
pub fn bord_de_windows() -> Option<u32> {
    demander(ABM_GETTASKBARPOS, 0, 0, RECT::default(), 0).map(|r| if r.oui == 0 { ABE_BOTTOM } else { r.bord })
}
/// Retire une place réservée. Vrai si l'Explorateur l'a entendu.
pub fn retirer(f: isize) -> bool {
    demander(ABM_REMOVE, f, 0, RECT::default(), 0).is_some()
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn a_cheval_sur_deux_ecrans() {
        // En bas d'un écran de 1440, 48 de haut, cachée toute seule : il en reste deux pixels, le reste est sur l'écran du dessous.
        assert!(depasse_apres(1438, 1486, 1440));
        // En haut de l'écran du dessous : il en reste deux pixels, le reste est au-dessus, sur celui d'avant.
        assert!(!depasse_apres(1394, 1442, 1440));
    }
    #[test]
    fn rien_n_attend_sans_fin() {
        let d = Instant::now();
        assert!(!patienter(60, None, || false) && d.elapsed() < Duration::from_millis(600));
        assert_eq!(a_part(3000, || 7), Some(7));
        let (vers, bloque) = channel::<()>();
        assert_eq!(a_part(50, move || bloque.recv().is_ok()), None, "pas de réponse à temps");
        // Le fil est bloqué : les suivantes attendent leur tour, et finissent par être refusées tout de suite.
        assert!((0..12).all(|_| a_part(5, || 1).is_none()));
        let d = Instant::now();
        assert!(a_part(500, || 1).is_none() && d.elapsed() < Duration::from_millis(100));
        vers.send(()).unwrap();
        assert!(patienter(3000, None, || EN_COURS.load(Ordering::Acquire) == 0));
        assert_eq!(a_part(3000, || 8), Some(8), "débloqué : tout remarche");
    }
}
