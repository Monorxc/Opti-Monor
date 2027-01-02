//! La fenêtre : elle traduit les messages de Windows en gestes, et ne fait rien d'autre. Reprise de `Rust/explorateur`.
use crate::appli::*;
use crate::reglages::Reglages;
use crate::releve::Consignes;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASSE: PCWSTR = if cfg!(feature = "scenario") { w!("OptiMonorTachesEssai") } else { w!("OptiMonorTaches") };
const BULLE: PCWSTR = w!("OptiMonorTachesBulle");
/// Un champ est fini : 1 validé, 0 abandonné, 2 quitté.
const M_CHAMP: u32 = WM_APP + 2;
/// Un autre exemplaire vient d'être lancé : viens devant, sur cette page.
pub const M_MONTRER: u32 = WM_APP + 0x51;
/// « --quitter » : fermer proprement, même ouvert en administrateur.
pub const M_QUITTER: u32 = WM_APP + 0x52;

thread_local! {
    static APPLI: RefCell<Option<Appli>> = const { RefCell::new(None) };
    static NOUVELLES: RefCell<Option<Receiver<Nouvelle>>> = const { RefCell::new(None) };
    static PRET: RefCell<Option<String>> = const { RefCell::new(None) };
    static MOITIE: Cell<u16> = const { Cell::new(0) };
    /// Les petites fenêtres du menu, de la première à la plus profonde.
    static BULLES: RefCell<Vec<HWND>> = const { RefCell::new(vec![]) };
    static SOURIS: Cell<POINT> = const { Cell::new(POINT { x: 0, y: 0 }) };
    static SUIVIE: Cell<bool> = const { Cell::new(false) };
    /// La couleur derrière un champ, et sa police.
    static PINCEAU: Cell<(HBRUSH, u32)> = const { Cell::new((HBRUSH(std::ptr::null_mut()), 0)) };
    static ENCRE: Cell<u32> = const { Cell::new(0xffffff) };
    static POLICE: Cell<(HFONT, i32)> = const { Cell::new((HFONT(std::ptr::null_mut()), 0)) };
}
pub fn avec<T>(f: impl FnOnce(&mut Appli) -> T) -> Option<T> {
    APPLI.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}
/// Rend à Windows ce que le tas garde sans s'en servir.
fn rendre_la_memoire() {
    unsafe {
        if let Ok(h) = GetProcessHeap() {
            HeapCompact(h, HEAP_FLAGS(0));
        }
    }
}
#[derive(Default)]
pub struct Depart {
    pub donnees: PathBuf,
    pub page: Option<Page>,
    /// Le relais attend ce signal : la première image.
    pub pret: Option<String>,
    #[cfg(feature = "scenario")]
    pub scenario: Option<PathBuf>,
}
/// Un jeu ou une vidéo occupe tout l'écran devant nous.
fn plein_ecran_devant() -> bool {
    unsafe {
        let f = GetForegroundWindow();
        let (mut z, mut n) = (RECT::default(), [0u16; 40]);
        if f.is_invalid() || GetWindowRect(f, &mut z).is_err() {
            return false;
        }
        let l = GetClassNameW(f, &mut n).max(0) as usize;
        if ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&String::from_utf16_lossy(&n[..l]).as_str()) {
            return false;
        }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() && z.left <= m.rcMonitor.left && z.top <= m.rcMonitor.top && z.right >= m.rcMonitor.right && z.bottom >= m.rcMonitor.bottom && GetWindowLongPtrW(f, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0
    }
}
pub fn ouvrir(d: Depart) -> Result<()> {
    unsafe {
        let reglages = Reglages::lire(&d.donnees);
        // Les mesures partent tout de suite ; la fenêtre se prépare pendant ce temps.
        let consignes = Arc::new(Consignes::default());
        consignes.rythme.store(reglages.rythme, Ordering::Relaxed);
        consignes.details.store(d.page.unwrap_or(PAGES[reglages.page]) == Page::Details, Ordering::Relaxed);
        let jeu = plein_ecran_devant();
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        let c = WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: i, lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: LoadIconW(Some(i), PCWSTR(1 as _)).unwrap_or_default(), style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS, ..Default::default() };
        RegisterClassW(&c);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(recevoir_bulle), hInstance: i, lpszClassName: BULLE, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let f = CreateWindowExW(Default::default(), CLASSE, &HSTRING::from(crate::langue::t("Gestionnaire des tâches")), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 1100, 700, None, None, Some(i), None)?;
        // Ouvert en administrateur, il laisse quand même un exemplaire ordinaire l'appeler. Ce message ne fait que montrer la fenêtre.
        let _ = ChangeWindowMessageFilterEx(f, M_MONTRER, MSGFLT_ALLOW, None);
        // Celui-ci ne fait que fermer : un administrateur n'a rien à perdre à l'entendre.
        let _ = ChangeWindowMessageFilterEx(f, M_QUITTER, MSGFLT_ALLOW, None);
        let k = GetDpiForWindow(f) as f32 / 96.0;
        let (messager, nouvelles) = Messager::nouveau(f);
        let m = messager.clone();
        lancer_les_mesures(consignes.clone(), move |r| m.dire(Nouvelle::Releve(Box::new(r))));
        let place = reglages.fenetre.and_then(|p| {
            let e = MonitorFromPoint(POINT { x: p[0] + p[2] / 2, y: p[1] + 20 }, MONITOR_DEFAULTTONULL);
            (!e.is_invalid()).then(|| tenir(p, &place_libre(e)))
        });
        let l = place_libre(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST));
        let p = place.unwrap_or_else(|| {
            let (w, h) = (((1060.0 * k) as i32).min(l.right - l.left), ((700.0 * k) as i32).min(l.bottom - l.top));
            [(l.left + l.right - w) / 2, (l.top + l.bottom - h) / 2, w, h]
        });
        let mut a = Appli::nouvelle(f, k, d.donnees, reglages, messager, consignes.clone(), d.page)?;
        a.devant_un_jeu = jeu;
        NOUVELLES.with(|n| *n.borrow_mut() = Some(nouvelles));
        APPLI.with(|x| *x.borrow_mut() = Some(a));
        PRET.with(|p| *p.borrow_mut() = d.pret);
        // Deux fois : en arrivant sur un écran d'une autre échelle, Windows propose une taille agrandie d'autant. Celle gardée est déjà la bonne.
        for _ in 0..2 {
            let _ = SetWindowPos(f, None, p[0], p[1], p[2], p[3], SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
        habiller(f);
        au_dessus(f);
        // Avant la première image : les essais notent aussi le signal « prêt ».
        #[cfg(feature = "scenario")]
        if let Some(s) = d.scenario {
            crate::scenario::commencer(f, &s);
        }
        let _ = ShowWindow(f, SW_SHOW);
        let _ = SetForegroundWindow(f);
        let _ = UpdateWindow(f);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        consignes.fin.store(true, Ordering::Relaxed);
        consignes.sonner();
        APPLI.with(|a| a.borrow_mut().take());
        Ok(())
    }
}
fn lancer_les_mesures(c: Arc<Consignes>, dire: impl Fn(crate::releve::Releve) + Send + 'static) {
    #[cfg(feature = "scenario")]
    if crate::scenario::invente() {
        return crate::faux::suivre(c, dire);
    }
    crate::releve::suivre(c, dire)
}
/// La partie de l'écran que la barre des tâches laisse libre.
fn place_libre(e: HMONITOR) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(e, &mut m) };
    m.rcWork
}
/// Une place gardée sur un écran plus grand, ou à une autre échelle, tient quand même sur celui-ci.
fn tenir(p: [i32; 4], l: &RECT) -> [i32; 4] {
    let (w, h) = (p[2].min(l.right - l.left), p[3].min(l.bottom - l.top));
    [if w < p[2] { l.left } else { p[0] }, if h < p[3] { l.top } else { p[1] }, w, h]
}
/// La partie libre de l'écran où est ce point : gauche, haut, droite, bas.
fn libre(p: (i32, i32)) -> [i32; 4] {
    let r = place_libre(unsafe { MonitorFromPoint(POINT { x: p.0, y: p.1 }, MONITOR_DEFAULTTONEAREST) });
    [r.left, r.top, r.right, r.bottom]
}
fn garder_la_place(f: HWND) {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let _ = unsafe { GetWindowPlacement(f, &mut p) };
    let e = p.rcNormalPosition;
    avec(|a| {
        a.reglages.fenetre = Some([e.left, e.top, e.right - e.left, e.bottom - e.top]);
        a.garder();
    });
}
/// Le cadre de Windows, clair ou sombre comme le thème, et ses coins ronds.
fn habiller(f: HWND) {
    let sombre = BOOL::from(avec(|a| a.teintes.sombre).unwrap_or(true));
    let rond = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(f, DWMWA_USE_IMMERSIVE_DARK_MODE, &sombre as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(f, DWMWA_WINDOW_CORNER_PREFERENCE, &rond as *const _ as _, 4);
    }
}
fn au_dessus(f: HWND) {
    let oui = avec(|a| a.reglages.devant || a.devant_un_jeu).unwrap_or(false);
    let _ = unsafe { SetWindowPos(f, Some(if oui { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}
fn epaisseur(f: HWND) -> i32 {
    unsafe {
        let d = GetDpiForWindow(f);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
fn mots(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}
/// Ctrl, Maj, Alt.
fn touches() -> (bool, bool, bool) {
    let t = |v: VIRTUAL_KEY| unsafe { GetKeyState(v.0 as i32) < 0 };
    (t(VK_CONTROL), t(VK_SHIFT), t(VK_MENU))
}
fn montrer_une_autre(f: HWND) {
    unsafe {
        if !IsWindow(Some(f)).as_bool() {
            return;
        }
        if IsIconic(f).as_bool() {
            // Sans attendre : elle est peut-être figée.
            let _ = ShowWindowAsync(f, SW_RESTORE);
        }
        let _ = SetForegroundWindow(f);
    }
}

/// Ce qui doit attendre que l'état soit rendu : Windows répond à ces appels par d'autres messages.
pub fn finir(f: HWND) {
    while let Some(x) = avec(|a| if a.apres.is_empty() { None } else { Some(a.apres.remove(0)) }).flatten() {
        unsafe {
            match x {
                Apres::Reduire => drop(ShowWindow(f, SW_MINIMIZE)),
                Apres::Agrandir => drop(ShowWindow(f, if IsZoomed(f).as_bool() { SW_RESTORE } else { SW_MAXIMIZE })),
                Apres::Fermer => drop(PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0))),
                Apres::Habiller => habiller(f),
                Apres::AuDessus => au_dessus(f),
                Apres::Editer(q) => editer(f, q),
                Apres::FinirChamp(v) => fermer_champ(f, v),
                Apres::Copier(s) => {
                    let ok = copier(f, &s);
                    avec(|a| a.dire(if ok { crate::langue::t("Copié.") } else { crate::langue::t("Windows n'a pas laissé copier : réessaie.") }));
                }
                Apres::Bulles => bulles(f),
                Apres::Montrer(h) => montrer_une_autre(HWND(h as _)),
            }
        }
    }
}
fn copier(f: HWND, s: &str) -> bool {
    let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe {
        // Un autre programme l'a parfois ouvert un court instant.
        if !(0..5).any(|i| OpenClipboard(Some(f)).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(10 * i)); false }) {
            return false;
        }
        let faire = || -> Result<()> {
            EmptyClipboard()?;
            let h = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2)?;
            let p = GlobalLock(h) as *mut u16;
            if p.is_null() {
                return Err(Error::empty());
            }
            std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len());
            let _ = GlobalUnlock(h);
            // Le presse-papiers le garde : ce n'est plus à nous.
            SetClipboardData(13, Some(HANDLE(h.0))).map(|_| ())
        };
        let ok = faire().is_ok();
        let _ = CloseClipboard();
        ok
    }
}
/// Une petite fenêtre par niveau du menu. Elles sont à la nôtre : elles se cachent et se ferment avec elle, et ne prennent jamais le clavier.
unsafe fn bulles(f: HWND) {
    let places: Vec<[i32; 4]> = avec(|a| a.menu.as_ref().map_or(vec![], |m| m.niveaux.iter().map(|n| crate::menu::avec_ombre(n.place, a.k)).collect())).unwrap_or_default();
    let trop: Vec<HWND> = BULLES.with(|b| {
        let mut b = b.borrow_mut();
        let n = places.len().min(b.len());
        b.split_off(n)
    });
    for h in trop.into_iter().rev() {
        let _ = DestroyWindow(h);
    }
    if !places.is_empty() && BULLES.with(|b| b.borrow().is_empty()) {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        SOURIS.set(p);
    }
    for (n, p) in places.iter().enumerate() {
        let h = match BULLES.with(|b| b.borrow().get(n).copied()) {
            Some(h) => h,
            None => {
                let i = GetModuleHandleW(None).map(HINSTANCE::from).ok();
                let dessus = if avec(|a| a.reglages.devant || a.devant_un_jeu) == Some(true) { WS_EX_TOPMOST } else { WINDOW_EX_STYLE(0) };
                // Ses coins et son ombre sont dans son image : Windows n'y ajoute rien.
                let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | dessus, BULLE, w!("Opti Monor"), WS_POPUP, p[0], p[1], p[2], p[3], Some(f), None, i, None) else { return };
                let (carre, non) = (DWMWCP_DONOTROUND, BOOL::from(true));
                let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &carre as *const _ as _, 4);
                let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &non as *const _ as _, 4);
                BULLES.with(|b| b.borrow_mut().push(h));
                h
            }
        };
        avec(|a| if let Some(x) = a.menu.as_mut().and_then(|m| m.niveaux.get_mut(n)) { x.fenetre = h });
        let _ = SetWindowPos(h, Some(HWND_TOP), p[0], p[1], p[2], p[3], SWP_NOACTIVATE);
        peindre_bulle(h, n);
        let _ = ShowWindow(h, SW_SHOWNA);
    }
}
fn peindre_bulle(h: HWND, n: usize) {
    avec(|a| {
        if let Ok(z) = a.peindre_menu(n) {
            if let Some(t) = &a.toile {
                t.poser_sur(h, z);
            }
            a.minuteur(T_REPOS, 1500);
        }
    });
}
extern "system" fn recevoir_bulle(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(n) = BULLES.with(|b| b.try_borrow().ok().and_then(|b| b.iter().position(|x| *x == h))) else { return unsafe { DefWindowProcW(h, m, w, l) } };
    let y = |a: &Appli| mots(l).1 as f32 / a.k - crate::menu::OMBRE;
    unsafe {
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            // L'ombre laisse passer la souris vers ce qu'elle couvre.
            WM_NCHITTEST => {
                let mut z = RECT::default();
                let _ = GetWindowRect(h, &mut z);
                let (m, (x, y)) = (avec(|a| (crate::menu::OMBRE * a.k).round() as i32).unwrap_or(0), mots(l));
                let dedans = x >= z.left + m && x < z.right - m && y >= z.top + m && y < z.bottom - m;
                return LRESULT(if dedans { HTCLIENT as isize } else { HTTRANSPARENT as isize });
            }
            crate::menu::M_PEINDRE => {
                peindre_bulle(h, n);
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                // Windows en envoie aussi quand un menu s'ouvre sous une souris immobile : elle ne prend pas la place du clavier.
                let mut p = POINT { x: mots(l).0, y: mots(l).1 };
                let _ = ClientToScreen(h, &mut p);
                if SOURIS.replace(p) == p {
                    return LRESULT(0);
                }
                avec(|a| a.menu_passer(n, Some(y(a))));
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
            }
            WM_MOUSELEAVE => drop(avec(|a| a.menu_passer(n, None))),
            WM_LBUTTONUP | WM_RBUTTONUP => drop(avec(|a| a.menu_cliquer(n, y(a)))),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_LBUTTONDBLCLK => {}
            _ => return DefWindowProcW(h, m, w, l),
        }
        if let Ok(f) = GetWindow(h, GW_OWNER) {
            finir(f);
        }
        LRESULT(0)
    }
}
/// La personne est-elle passée ailleurs ? Certaines fenêtres se laissent cliquer sans devenir actives : la barre des tâches, par exemple.
unsafe fn ailleurs() -> bool {
    let presse = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|b| GetAsyncKeyState(b.0 as i32) < 0);
    let mut p = POINT::default();
    if !presse || GetCursorPos(&mut p).is_err() {
        return false;
    }
    let mut n = 0;
    GetWindowThreadProcessId(WindowFromPoint(p), Some(&mut n));
    n != std::process::id()
}

// ------------------------------------------------------------------- Les champs ------
/// Un vrai champ de Windows par-dessus le dessin : accents, sélection, presse-papiers et claviers du monde entier y marchent déjà.
unsafe fn editer(f: HWND, quoi: QuelChamp) {
    if let Some(Some(c)) = avec(|a| a.champ.as_ref().filter(|c| c.quoi == quoi).map(|c| c.fenetre)) {
        let _ = SetFocus(Some(c));
        return;
    }
    fermer_champ(f, false);
    let Some(Some((z, texte))) = avec(|a| {
        if a.question.is_some() || a.panneau.is_some() != (quoi == QuelChamp::Tache) {
            return None;
        }
        a.options = false;
        a.vise = None;
        Some((a.place_du_champ(quoi), if quoi == QuelChamp::Recherche { a.cherche.clone() } else { String::new() }))
    }) else { return };
    let k = avec(|a| a.k).unwrap_or(1.0);
    let p = |v: f32| (v * k).round() as i32;
    let i = GetModuleHandleW(None).map(HINSTANCE::from).ok();
    let Ok(c) = CreateWindowExW(Default::default(), w!("EDIT"), &HSTRING::from(&texte), WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32), p(z.x), p(z.y), p(z.w), p(z.h), Some(f), None, i, None) else { return };
    let h = -p(13.5);
    if POLICE.get().1 != h {
        let n = CreateFontW(h, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let avant = POLICE.replace((n, h)).0;
        if !avant.is_invalid() {
            let _ = DeleteObject(avant.into());
        }
    }
    SendMessageW(c, WM_SETFONT, Some(WPARAM(POLICE.get().0 .0 as usize)), Some(LPARAM(0)));
    // À la fin : une lettre tapée sur la liste vient d'y être mise, la suite s'écrit derrière.
    let n = texte.encode_utf16().count();
    SendMessageW(c, EM_SETSEL, Some(WPARAM(n)), Some(LPARAM(n as isize)));
    let _ = SetWindowSubclass(c, Some(champ), 1, 0);
    avec(|a| {
        a.champ = Some(Champ { quoi, fenetre: c });
        a.tout();
    });
    let _ = ShowWindow(c, SW_SHOW);
    let _ = SetFocus(Some(c));
}
extern "system" fn champ(c: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let dire = |n: usize| drop(PostMessageW(GetParent(c).ok(), M_CHAMP, WPARAM(n), LPARAM(c.0 as isize)));
        let (ctrl, ..) = touches();
        match m {
            WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
                VK_RETURN => {
                    dire(1);
                    return LRESULT(0);
                }
                VK_ESCAPE => {
                    dire(0);
                    return LRESULT(0);
                }
                VK_TAB if !ctrl => {
                    dire(2);
                    return LRESULT(0);
                }
                // La liste se parcourt pendant qu'on cherche.
                VK_DOWN | VK_UP | VK_NEXT | VK_PRIOR | VK_F5 => {
                    if let Ok(p) = GetParent(c) {
                        SendMessageW(p, m, Some(w), Some(l));
                    }
                    return LRESULT(0);
                }
                VIRTUAL_KEY(0x41) if ctrl => {
                    SendMessageW(c, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                    return LRESULT(0);
                }
                VK_TAB | VIRTUAL_KEY(0x31..=0x35) | VIRTUAL_KEY(0x4E) | VIRTUAL_KEY(0x57) if ctrl => {
                    if let Ok(p) = GetParent(c) {
                        SendMessageW(p, m, Some(w), Some(l));
                    }
                    return LRESULT(0);
                }
                _ => {}
            },
            // Sans cela, Windows fait un bruit pour Entrée, Échap, Tab et les raccourcis.
            WM_CHAR if matches!(w.0, 13 | 27 | 9 | 1 | 14 | 23) => return LRESULT(0),
            // Rendu à la fenêtre elle-même, quand elle redevient active : elle le redonne aussitôt au champ.
            WM_KILLFOCUS if GetParent(c).is_ok_and(|p| p.0 as usize == w.0) => {}
            WM_KILLFOCUS => dire(3),
            _ => {}
        }
        DefSubclassProc(c, m, w, l)
    }
}
fn texte_de(c: HWND) -> String {
    unsafe {
        let mut o = vec![0u16; GetWindowTextLengthW(c).max(0) as usize + 1];
        let n = GetWindowTextW(c, &mut o).max(0) as usize;
        String::from_utf16_lossy(&o[..n])
    }
}
/// Retire le champ. `valider` : ce qui est écrit compte.
pub fn fermer_champ(f: HWND, valider: bool) {
    let Some(Some(c)) = avec(|a| a.champ.take()) else { return };
    let s = texte_de(c.fenetre);
    unsafe {
        let avait = GetFocus() == c.fenetre;
        let _ = DestroyWindow(c.fenetre);
        if avait {
            let _ = SetFocus(Some(f));
        }
    }
    avec(|a| {
        a.minuteur(T_CHERCHE, 0);
        if valider {
            a.champ_valide(c.quoi, &s);
        }
        a.tout();
    });
}

impl Appli {
    fn point(&self, l: LPARAM) -> (f32, f32) {
        let (x, y) = mots(l);
        (x as f32 / self.k, y as f32 / self.k)
    }
    fn passer(&mut self, x: f32, y: f32) {
        let avant = self.souris;
        self.souris = (x, y);
        if let Some(p) = self.tenu {
            return self.tirer_barre(y - p);
        }
        if self.tirer_colonne(x) {
            return;
        }
        let ici = self.trouver(x, y).map(|z| (z.geste.clone(), z.aide)).filter(|g| g.0 != Geste::Rien || !g.1.is_empty());
        let ligne = self.sous(x, y);
        if avant != self.souris && self.bulle_aide.take().is_some() {
            self.tout();
        }
        if ligne != self.survole {
            for i in [self.survole, ligne].into_iter().flatten() {
                self.redire(Some(self.place_du_rang(i)));
            }
            self.survole = ligne;
        }
        if self.survol.as_ref() != ici.as_ref().map(|i| &i.0) {
            let places: Vec<_> = self.zones.iter().filter(|z| Some(&z.geste) == self.survol.as_ref() || Some(&z.geste) == ici.as_ref().map(|i| &i.0)).map(|z| z.r).collect();
            places.into_iter().for_each(|r| self.redire(Some(r.dedans(-4.0))));
            self.minuteur(T_AIDE, if ici.as_ref().is_some_and(|i| !i.1.is_empty()) { 600 } else { 0 });
            self.survol = ici.map(|i| i.0);
        }
        // La souris vient de quitter la liste : elle se range tout de suite.
        if self.fige && !self.liste_tenue() {
            self.ranger(false);
            self.tout();
        }
    }
    fn tirer_barre(&mut self, haut: f32) {
        let Some((rail, b)) = self.barre else { return };
        let part = ((haut - rail.y) / (rail.h - b.h).max(1.0)).clamp(0.0, 1.0);
        self.defile[self.page as usize] = part as f64 * self.defile_max();
        self.tout();
    }
    /// Rend vrai si la souris doit être tenue.
    fn appuyer(&mut self, x: f32, y: f32, double: bool) -> bool {
        self.souris = (x, y);
        self.presse = (x, y);
        self.minuteur(T_AIDE, 0);
        self.vise = None;
        let g = self.trouver(x, y).map(|z| z.geste.clone());
        if self.options && !self.zones.iter().any(|z| z.geste == Geste::ToujoursDevant && x >= z.r.x - 8.0 && x < z.r.droite() + 8.0) && g != Some(Geste::Options) {
            self.options = false;
            self.tout();
            return false;
        }
        if let Some(g) = g {
            if g == Geste::Defiler {
                if let Some((_, b)) = self.barre {
                    let prise = if b.contient(b.x, y) { y - b.y } else { b.h / 2.0 };
                    self.tenu = Some(prise);
                    self.tirer_barre(y - prise);
                }
            } else if let Geste::Largeur(n) = g {
                self.prendre_bord(n, x, double);
            } else {
                self.enfonce = Some(g);
                self.tout();
            }
            return true;
        }
        if self.question.is_some() || self.panneau.is_some() {
            return false;
        }
        match self.sous(x, y) {
            Some(i) => {
                let id = self.rangs[i].id.clone();
                let deja = self.choix.as_ref() == Some(&id);
                self.choisir(Some(id));
                if double && deja {
                    self.ouvrir_choisi();
                }
            }
            None => self.choisir(None),
        }
        false
    }
    fn relacher(&mut self, x: f32, y: f32) {
        self.souris = (x, y);
        if self.tenu.take().is_some() {
            return self.tout();
        }
        if self.lacher_colonne() {
            return;
        }
        let enfonce = self.enfonce.take();
        self.tout();
        let Some((g, z)) = self.trouver(x, y).map(|z| (z.geste.clone(), z.r)).filter(|g| Some(&g.0) == enfonce.as_ref()) else { return };
        if matches!(g, Geste::Reponse(_)) && self.question.as_ref().is_some_and(|q| !q.prete()) {
            return;
        }
        if g == Geste::Plus {
            return self.ouvrir_plus(z, false);
        }
        self.faire(g);
    }
    /// Sous son bouton.
    fn ouvrir_plus(&mut self, z: crate::toile::R, clavier: bool) {
        let mut p = POINT { x: (z.droite() * self.k) as i32, y: ((z.bas() + 4.0) * self.k) as i32 };
        let _ = unsafe { ClientToScreen(self.f, &mut p) };
        let v = self.menu_plus();
        let e = libre((p.x, p.y));
        // Il s'aligne à droite du bouton.
        self.ouvrir_menu(v, (p.x, p.y), [e[0], e[1], p.x.min(e[2]).max(e[0] + 1), e[3]], clavier);
    }
    fn clic_droit(&mut self, x: f32, y: f32, ecran: (i32, i32)) {
        if self.question.is_some() || self.panneau.is_some() {
            return;
        }
        if let Some(v) = self.menu_des_colonnes(x, y) {
            return self.ouvrir_menu(v, ecran, libre(ecran), false);
        }
        if let Some(i) = self.sous(x, y) {
            let id = self.rangs[i].id.clone();
            if !matches!(id, Id::Section(_)) {
                self.choisir(Some(id));
                let v = self.menu_du_choix();
                self.ouvrir_menu(v, ecran, libre(ecran), false);
            }
        }
    }
    fn roulette(&mut self, crans: f32) {
        if self.question.is_some() || self.panneau.is_some() || self.page == Page::Performances {
            return;
        }
        let max = self.defile_max();
        let d = &mut self.defile[self.page as usize];
        let neuf = (*d - (crans * crate::pages::LIGNE * 3.0) as f64).clamp(0.0, max);
        if neuf != *d {
            *d = neuf;
            let (x, y) = self.souris;
            self.survole = self.sous(x, y);
            self.redire(Some(self.parties().contenu));
        }
    }
    fn cacher(&mut self, oui: bool) {
        if self.cachee != oui {
            self.cachee = oui;
            self.consignes.pause.store(oui, Ordering::Relaxed);
            if oui {
                self.fermer_menu();
                self.minuteur(T_REPOS, 0);
                self.souris = (-1.0, -1.0);
                if let Some(t) = &mut self.toile {
                    t.tout_liberer();
                }
                rendre_la_memoire();
            } else {
                self.consignes.sonner();
            }
        }
    }
    fn minuterie(&mut self, n: usize) {
        self.minuteur(n, 0);
        match n {
            T_BULLE => {
                self.bulle = None;
                self.tout();
            }
            T_RANGER => {
                // Les vrais noms viennent d'arriver, juste après l'ouverture : la liste se range une fois.
                let debut = self.releves < 3;
                self.ranger(debut || !self.page.processus());
                self.tout();
            }
            T_AIDE => {
                let (x, y) = self.souris;
                if let Some(s) = self.trouver(x, y).map(|z| z.aide).filter(|s| !s.is_empty()) {
                    self.bulle_aide = Some((s.into(), x, y));
                    self.tout();
                }
            }
            T_REPOS => {
                if let Some(t) = &mut self.toile {
                    t.liberer();
                }
                rendre_la_memoire();
            }
            _ => {}
        }
    }
    /// Ce qu'il y a derrière un champ : la couleur du verre à cet endroit.
    fn derriere(&self) -> crate::toile::C {
        use crate::toile::{C, LUEURS};
        let c = &self.teintes;
        if self.champ.as_ref().is_some_and(|x| x.quoi == QuelChamp::Tache) {
            return c.survol.sur(c.flottant);
        }
        let z = self.parties().recherche;
        let (x, y) = ((z.x + z.w / 2.0) / self.taille.0, (z.y + z.h / 2.0) / self.taille.1);
        let i = ((y * (LUEURS.1 - 1) as f32).round() as usize).min(LUEURS.1 - 1) * LUEURS.0 + ((x * (LUEURS.0 - 1) as f32).round() as usize).min(LUEURS.0 - 1);
        let f = c.fond[i];
        c.verre.0.vers(c.verre.1, 0.5).sur(C(f[0] / 255.0, f[1] / 255.0, f[2] / 255.0, 1.0))
    }
}
/// La première image est montrée : le relais peut s'en aller.
fn dire_pret() {
    if let Some(n) = PRET.with(|p| p.borrow_mut().take()) {
        #[cfg(feature = "scenario")]
        crate::scenario::noter(&format!("prêt après {} relevés", avec(|a| a.releves).unwrap_or(0)));
        unsafe {
            if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &HSTRING::from(n)) {
                let _ = SetEvent(e);
                let _ = CloseHandle(e);
            }
        }
    }
}

extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_NCCALCSIZE if w.0 == 1 => {
                // Les bords de Windows restent, sauf celui du haut : le bandeau est dessiné ici.
                let p = l.0 as *mut NCCALCSIZE_PARAMS;
                let haut = (*p).rgrc[0].top;
                DefWindowProcW(f, m, w, l);
                (*p).rgrc[0].top = haut + if IsZoomed(f).as_bool() { epaisseur(f) } else { 0 };
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let n = DefWindowProcW(f, m, w, l);
                if n.0 != HTCLIENT as isize {
                    return n;
                }
                let (x, y) = mots(l);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(f, &mut p);
                let entiere = IsZoomed(f).as_bool();
                return LRESULT(avec(|a| {
                    let (x, y) = (p.x as f32 / a.k, p.y as f32 / a.k);
                    if y < 5.0 && !entiere {
                        return HTTOP;
                    }
                    match a.trouver(x, y).map(|z| &z.geste) {
                        // Windows 11 montre ses dispositions de fenêtres sur ce bouton.
                        Some(Geste::Agrandir) => HTMAXBUTTON,
                        Some(_) => HTCLIENT,
                        None if y < crate::pages::HAUT => HTCAPTION,
                        None => HTCLIENT,
                    }
                }).unwrap_or(HTCLIENT) as isize);
            }
            WM_NCMOUSEMOVE => {
                let (x, y) = mots(l);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(f, &mut p);
                avec(|a| a.passer(p.x as f32 / a.k, p.y as f32 / a.k));
                suivre(f, true);
            }
            WM_NCLBUTTONDOWN if w.0 == HTMAXBUTTON as usize => return LRESULT(0),
            WM_NCLBUTTONUP if w.0 == HTMAXBUTTON as usize => {
                avec(|a| a.faire(Geste::Agrandir));
                finir(f);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(f, &mut p);
                let montre = avec(|a| {
                    let z = p.rcPaint;
                    if a.cachee || z.right <= z.left || z.bottom <= z.top || a.peindre(z).is_err() {
                        return false;
                    }
                    if let Some(t) = &a.toile {
                        t.montrer(dc, z);
                    }
                    a.minuteur(T_REPOS, 1500);
                    true
                });
                let _ = EndPaint(f, &p);
                // Dès la première image, liste lue ou non : un PC à genoux la lit tard, et le relais ouvrirait alors aussi celui de Windows.
                if montre == Some(true) {
                    dire_pret();
                }
                return LRESULT(0);
            }
            WM_SIZE => {
                let (x, y) = mots(l);
                avec(|a| {
                    if w.0 as u32 != SIZE_MINIMIZED {
                        a.taille = (x as f32 / a.k, y as f32 / a.k);
                        a.grande = w.0 as u32 == SIZE_MAXIMIZED;
                        let (p, max) = (a.page as usize, a.defile_max());
                        a.defile[p] = a.defile[p].min(max);
                    }
                    a.cacher(w.0 as u32 == SIZE_MINIMIZED);
                    a.fermer_menu();
                    a.tout();
                });
                // Le champ suit sa place.
                if let Some(Some((c, z, k))) = avec(|a| a.champ.as_ref().map(|c| (c.fenetre, a.place_du_champ(c.quoi), a.k))) {
                    let p = |v: f32| (v * k).round() as i32;
                    let _ = SetWindowPos(c, None, p(z.x), p(z.y), p(z.w), p(z.h), SWP_NOZORDER | SWP_NOACTIVATE);
                }
                finir(f);
            }
            WM_ACTIVATE => {
                avec(|a| {
                    a.active = w.0 & 0xffff != 0;
                    if !a.active && a.menu.is_some() {
                        a.fermer_menu();
                    }
                    a.tout();
                });
                finir(f);
            }
            WM_SETFOCUS => {
                if let Some(Some(c)) = avec(|a| a.champ.as_ref().map(|c| c.fenetre)) {
                    let _ = SetFocus(Some(c));
                }
            }
            WM_DPICHANGED => {
                fermer_champ(f, false);
                avec(|a| {
                    a.k = (w.0 & 0xffff) as f32 / 96.0;
                    a.fiches.cote = (20.0 * a.k).round() as u32;
                    a.fiches.vider();
                });
                let p = *(l.0 as *const RECT);
                let _ = SetWindowPos(f, None, p.left, p.top, p.right - p.left, p.bottom - p.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(f) as f32 / 96.0;
                let l2 = place_libre(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST));
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ((600.0 * k) as i32).min(l2.right - l2.left), y: ((440.0 * k) as i32).min(l2.bottom - l2.top) };
            }
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT && HWND(w.0 as _) == f => {
                let forme = avec(|a| match a.survol {
                    Some(Geste::Chercher | Geste::Ecrire) => IDC_IBEAM,
                    Some(Geste::Largeur(_)) => IDC_SIZEWE,
                    _ => IDC_ARROW,
                }).unwrap_or(IDC_ARROW);
                if let Ok(c) = LoadCursorW(None, forme) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_CTLCOLOREDIT => {
                let dc = HDC(w.0 as _);
                if let Some((fond, encre)) = avec(|a| {
                    let o = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                    let g = |c: crate::toile::C| o(c.0) | o(c.1) << 8 | o(c.2) << 16;
                    (g(a.derriere()), g(a.teintes.texte))
                }) {
                    if PINCEAU.get().1 != fond || PINCEAU.get().0.is_invalid() {
                        let avant = PINCEAU.replace((CreateSolidBrush(COLORREF(fond)), fond)).0;
                        if !avant.is_invalid() {
                            let _ = DeleteObject(avant.into());
                        }
                    }
                    ENCRE.set(encre);
                }
                SetTextColor(dc, COLORREF(ENCRE.get()));
                SetBkColor(dc, COLORREF(PINCEAU.get().1));
                return LRESULT(PINCEAU.get().0 .0 as isize);
            }
            WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => {
                avec(|a| if a.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Recherche) { a.minuteur(T_CHERCHE, 90) });
                return LRESULT(0);
            }
            M_CHAMP => {
                // Un champ déjà remplacé par un autre ne parle plus.
                let quoi = avec(|a| a.champ.as_ref().filter(|c| c.fenetre.0 as isize == l.0).map(|c| c.quoi)).flatten();
                match (quoi, w.0) {
                    (None, _) => {}
                    // Quitté pour un autre programme : le champ attend le retour. Quitté pour la liste : il se ferme, et la recherche reste.
                    (Some(_), 3) => {}
                    (Some(QuelChamp::Recherche), 0) => {
                        fermer_champ(f, false);
                        avec(|a| a.faire(Geste::EffacerRecherche));
                    }
                    (Some(QuelChamp::Recherche), 1) => fermer_champ(f, true),
                    (Some(QuelChamp::Recherche), _) => fermer_champ(f, false),
                    (Some(QuelChamp::Tache), 1) => fermer_champ(f, true),
                    (Some(QuelChamp::Tache), 0) => drop(avec(|a| a.faire(Geste::Reponse(false)))),
                    // Tab : la case, puis les boutons. Ce qui est écrit reste dans le champ.
                    (Some(QuelChamp::Tache), _) => {
                        let _ = SetFocus(Some(f));
                        avec(|a| {
                            a.vise = Some(Geste::Administrateur);
                            a.tout();
                        });
                    }
                }
                finir(f);
                return LRESULT(0);
            }
            // Un clic à côté du menu le ferme, et rien d'autre.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN | WM_XBUTTONDOWN if avec(|a| a.menu.is_some()) == Some(true) => {
                avec(|a| a.fermer_menu());
                finir(f);
                if !matches!(m, WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN) {
                    return LRESULT(0);
                }
            }
            WM_MOUSEMOVE if avec(|a| a.menu.is_some()) == Some(true) => {}
            WM_MOUSEMOVE => {
                avec(|a| {
                    let (x, y) = a.point(l);
                    a.passer(x, y);
                });
                suivre(f, false);
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
                SUIVIE.set(false);
                avec(|a| if a.tenu.is_none() && a.tire.is_none() { a.passer(-1.0, -1.0) });
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // Cliquer ailleurs quitte le champ ; dans le panneau « Exécuter », il garde ce qui est écrit.
                if avec(|a| a.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Recherche)) == Some(true) {
                    fermer_champ(f, false);
                }
                let tient = avec(|a| {
                    let (x, y) = a.point(l);
                    a.appuyer(x, y, m == WM_LBUTTONDBLCLK)
                });
                if tient == Some(true) {
                    SetCapture(f);
                }
                finir(f);
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                // D'abord le geste : perdre la capture annule ce qui est tenu.
                avec(|a| {
                    let (x, y) = a.point(l);
                    a.relacher(x, y);
                });
                let _ = ReleaseCapture();
                finir(f);
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => {
                avec(|a| {
                    a.enfonce = None;
                    a.lacher_colonne();
                    if a.tenu.take().is_some() {
                        a.tout();
                    }
                });
            }
            WM_RBUTTONUP => {
                let (x, y) = mots(l);
                let mut p = POINT { x, y };
                let _ = ClientToScreen(f, &mut p);
                avec(|a| a.clic_droit(x as f32 / a.k, y as f32 / a.k, (p.x, p.y)));
                finir(f);
                return LRESULT(0);
            }
            // La touche « menu » du clavier, ou Maj + F10.
            WM_CONTEXTMENU if l.0 as i32 == -1 => {
                let p = avec(|a| {
                    let i = a.rang_choisi().filter(|_| a.question.is_none() && a.panneau.is_none())?;
                    a.montrer_choix();
                    let z = a.place_du_rang(i);
                    Some(POINT { x: ((z.x + 40.0) * a.k) as i32, y: ((z.y + 24.0) * a.k) as i32 })
                }).flatten();
                if let Some(mut p) = p {
                    let _ = ClientToScreen(f, &mut p);
                    avec(|a| {
                        let v = a.menu_du_choix();
                        a.ouvrir_menu(v, (p.x, p.y), libre((p.x, p.y)), true);
                    });
                    finir(f);
                }
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                let cran = (w.0 >> 16) as i16 as f32 / 120.0;
                if avec(|a| a.menu.is_some()) == Some(true) {
                    let (x, y) = mots(l);
                    let ou = WindowFromPoint(POINT { x, y });
                    let n = BULLES.with(|b| b.borrow().iter().position(|h| *h == ou));
                    avec(|a| match n {
                        Some(n) => a.menu_roulette(n, cran),
                        None => a.fermer_menu(),
                    });
                } else {
                    avec(|a| a.roulette(cran));
                }
                finir(f);
                return LRESULT(0);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let (v, t) = (VIRTUAL_KEY(w.0 as u16), touches());
                // Le bouton « Autres actions » a besoin de sa place.
                let plus = matches!(v, VK_RETURN | VK_SPACE) && avec(|a| a.vise == Some(Geste::Plus) && a.menu.is_none() && a.question.is_none()) == Some(true);
                let servi = if plus {
                    avec(|a| if let Some(z) = a.zones.iter().find(|z| z.geste == Geste::Plus).map(|z| z.r) { a.ouvrir_plus(z, true) });
                    true
                } else {
                    avec(|a| a.clavier(v, t)).unwrap_or(false)
                };
                finir(f);
                if servi {
                    return LRESULT(0);
                }
            }
            // Alt + Entrée déjà servi : sans cela, Windows fait un bruit.
            WM_SYSCHAR if w.0 == 13 => return LRESULT(0),
            WM_CHAR => {
                let c = w.0 as u16;
                let v = match c {
                    0xD800..=0xDBFF => {
                        MOITIE.set(c);
                        vec![]
                    }
                    0xDC00..=0xDFFF => vec![MOITIE.replace(0), c],
                    0x21.. if c != 0x7f => vec![c],
                    _ => vec![],
                };
                if !v.is_empty() {
                    avec(|a| a.frapper(&String::from_utf16_lossy(&v)));
                    finir(f);
                }
                return LRESULT(0);
            }
            M_MONTRER => {
                if IsIconic(f).as_bool() {
                    let _ = ShowWindow(f, SW_RESTORE);
                }
                // Un jeu a pu passer devant entre-temps.
                if plein_ecran_devant() && GetForegroundWindow() != f {
                    avec(|a| a.devant_un_jeu = true);
                }
                au_dessus(f);
                let _ = SetWindowPos(f, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                let _ = SetForegroundWindow(f);
                if let Some(p) = w.0.checked_sub(1).and_then(|p| PAGES.get(p)) {
                    avec(|a| if a.question.is_none() && a.panneau.is_none() { a.aller(*p) });
                    finir(f);
                }
                return LRESULT(1);
            }
            M_NOUVELLE => {
                while let Some(n) = NOUVELLES.with(|n| n.borrow().as_ref().and_then(|n| n.try_recv().ok())) {
                    avec(|a| a.recevoir(n));
                    finir(f);
                }
                return LRESULT(0);
            }
            #[cfg(feature = "scenario")]
            WM_TIMER if w.0 == T_SCENARIO => {
                crate::scenario::suivant(f);
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_CHERCHE => {
                if let Some(Some(c)) = avec(|a| {
                    a.minuteur(T_CHERCHE, 0);
                    a.champ.as_ref().filter(|c| c.quoi == QuelChamp::Recherche).map(|c| c.fenetre)
                }) {
                    let s = texte_de(c);
                    avec(|a| a.chercher(&s));
                    finir(f);
                }
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_MENU => {
                let dehors = ailleurs();
                avec(|a| if dehors { a.fermer_menu() } else { a.menu_minuterie() });
                finir(f);
                return LRESULT(0);
            }
            WM_TIMER => {
                avec(|a| a.minuterie(w.0));
                finir(f);
                return LRESULT(0);
            }
            WM_ENDSESSION => {
                if w.0 != 0 {
                    garder_la_place(f);
                }
                return LRESULT(0);
            }
            WM_CLOSE | M_QUITTER => {
                garder_la_place(f);
                let _ = DestroyWindow(f);
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(f, m, w, l)
    }
}
fn suivre(f: HWND, cadre: bool) {
    if !SUIVIE.replace(true) {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: if cadre { TME_LEAVE | TME_NONCLIENT } else { TME_LEAVE }, hwndTrack: f, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut t) };
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn toujours_dans_l_ecran() {
        let l = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
        assert_eq!(tenir([100, 50, 1180, 760], &l), [100, 50, 1180, 760]);
        assert_eq!(tenir([-300, 90, 2360, 1520], &l), [0, 0, 1920, 1032]);
    }
}
