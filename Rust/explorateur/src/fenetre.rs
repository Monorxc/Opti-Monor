//! La fenêtre : elle traduit les messages de Windows en gestes, et ne fait rien d'autre. Sans clic, sans touche et sans changement dans le dossier montré, elle dort.
use crate::appli::*;
use crate::gestes::Avec;
use crate::glisser;
use crate::langue::t;
use crate::reglages::Reglages;
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASSE: PCWSTR = w!("OptiMonorDossiers");
/// Un champ est fini : 1 validé, 0 abandonné, 2 quitté.
const BULLE: PCWSTR = w!("OptiMonorDossiersBulle");
const M_CHAMP: u32 = WM_APP + 2;
/// Demandé par l'aide avant de montrer un menu.
pub const M_DEVANT: u32 = WM_APP + 3;

thread_local! {
    static APPLI: RefCell<Option<Appli>> = const { RefCell::new(None) };
    static NOUVELLES: RefCell<Option<Receiver<Nouvelle>>> = const { RefCell::new(None) };
    static MOITIE: Cell<u16> = const { Cell::new(0) };
    /// Les petites fenêtres du menu, de la première à la plus profonde.
    static BULLES: RefCell<Vec<HWND>> = const { RefCell::new(vec![]) };
    /// Où était la souris pour le menu : à son ouverture, puis à chaque mouvement.
    static SOURIS: Cell<POINT> = const { Cell::new(POINT { x: 0, y: 0 }) };
    static SUIVIE: Cell<bool> = const { Cell::new(false) };
    /// La couleur derrière un champ, et sa police.
    static PINCEAU: Cell<(HBRUSH, u32, u32)> = const { Cell::new((HBRUSH(std::ptr::null_mut()), 0, 0)) };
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
    pub lieux: Vec<PathBuf>,
    /// À choisir dans leur dossier, sans les ouvrir.
    pub montrer: Vec<PathBuf>,
    /// Une fenêtre est peut-être déjà ouverte à la même place.
    pub de_plus: bool,
    /// Pour l'aide : la langue choisie, et le dossier d'essai.
    pub arguments: Vec<OsString>,
    #[cfg(feature = "scenario")]
    pub scenario: Option<PathBuf>,
}

pub fn ouvrir(d: Depart) -> Result<()> {
    unsafe {
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        let c = WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: i, lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: LoadIconW(Some(i), PCWSTR(1 as _)).unwrap_or_default(), style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS, ..Default::default() };
        RegisterClassW(&c);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(recevoir_bulle), hInstance: i, lpszClassName: BULLE, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let reglages = Reglages::lire(&d.donnees);
        let f = CreateWindowExW(Default::default(), CLASSE, w!("Opti Monor"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 1100, 700, None, None, Some(i), None)?;
        let k = GetDpiForWindow(f) as f32 / 96.0;
        let place = reglages.fenetre.and_then(|p| {
            let e = MonitorFromPoint(POINT { x: p[0] + p[2] / 2, y: p[1] + 20 }, MONITOR_DEFAULTTONULL);
            (!e.is_invalid()).then(|| tenir(p, &place_libre(e)))
        });
        let l = place_libre(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST));
        let p = place.unwrap_or_else(|| {
            let (w, h) = (((1100.0 * k) as i32).min(l.right - l.left), ((700.0 * k) as i32).min(l.bottom - l.top));
            [(l.left + l.right - w) / 2, (l.top + l.bottom - h) / 2, w, h]
        });
        let p = if d.de_plus { decaler(p, &l) } else { p };
        let (messager, nouvelles) = Messager::nouveau(f);
        let mut a = Appli::nouvelle(f, k, d.donnees, reglages, messager, d.arguments)?;
        if d.lieux.is_empty() && d.montrer.is_empty() {
            a.ouvrir_onglet(Lieu::Accueil, true);
        }
        for p in d.lieux {
            a.ouvrir_onglet(Lieu::de(&p).unwrap_or(Lieu::Accueil), true);
        }
        a.montrer_ceux(d.montrer);
        NOUVELLES.with(|n| *n.borrow_mut() = Some(nouvelles));
        APPLI.with(|x| *x.borrow_mut() = Some(a));
        // Deux fois : en arrivant sur un écran d'une autre échelle, Windows propose une taille agrandie d'autant. Celle gardée est déjà la bonne.
        for _ in 0..2 {
            let _ = SetWindowPos(f, None, p[0], p[1], p[2], p[3], SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
        habiller(f);
        let _ = ShowWindow(f, SW_SHOW);
        // Après la première image : ni les disques ni le glisser-déposer ne la font attendre.
        let _ = UpdateWindow(f);
        avec(|a| a.regarder_disques());
        let receveur = glisser::Receveur::nouveau(f);
        let _ = RegisterDragDrop(f, &receveur);
        #[cfg(feature = "scenario")]
        if let Some(s) = d.scenario {
            crate::scenario::commencer(f, &s);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        APPLI.with(|a| a.borrow_mut().take());
        Ok(())
    }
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
/// Un peu plus bas et à droite que celles déjà là : elles ne se cachent pas l'une l'autre.
fn decaler(mut p: [i32; 4], l: &RECT) -> [i32; 4] {
    let mut prises = vec![];
    let mut f = None;
    while let Ok(n) = unsafe { FindWindowExW(None, f, CLASSE, None) } {
        let mut r = RECT::default();
        if unsafe { IsWindowVisible(n).as_bool() && GetWindowRect(n, &mut r).is_ok() } {
            prises.push((r.left, r.top));
        }
        f = Some(n);
    }
    while prises.contains(&(p[0], p[1])) {
        (p[0], p[1]) = (p[0] + 32, p[1] + 32);
        if p[0] + p[2] > l.right || p[1] + p[3] > l.bottom {
            // Plus de place : on repart du coin.
            return [l.left + 32 * (prises.len() as i32 % 8), l.top, p[2], p[3]];
        }
    }
    p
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
fn epaisseur(f: HWND) -> i32 {
    unsafe {
        let d = GetDpiForWindow(f);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
fn mots(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}
fn touches() -> Avec {
    let t = |v: VIRTUAL_KEY| unsafe { GetKeyState(v.0 as i32) < 0 };
    Avec { ctrl: t(VK_CONTROL), maj: t(VK_SHIFT), alt: t(VK_MENU) }
}

/// Ce qui doit attendre que l'état soit rendu : Windows répond à ces appels par d'autres messages.
pub fn finir(f: HWND) {
    if let Some(t) = avec(|a| a.titre_neuf()).flatten() {
        let _ = unsafe { SetWindowTextW(f, &HSTRING::from(t)) };
    }
    while let Some(x) = avec(|a| if a.apres.is_empty() { None } else { Some(a.apres.remove(0)) }).flatten() {
        unsafe {
            match x {
                Apres::Reduire => drop(ShowWindow(f, SW_MINIMIZE)),
                Apres::Agrandir => drop(ShowWindow(f, if IsZoomed(f).as_bool() { SW_RESTORE } else { SW_MAXIMIZE })),
                Apres::Fermer => drop(PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0))),
                Apres::Habiller => habiller(f),
                Apres::Editer(q) => editer(f, q),
                Apres::FinirChamp => finir_champ(f),
                Apres::Glisser => glisser::glisser(f),
                Apres::Copier(v, couper) => {
                    let n = glisser::copier(f, &v, couper);
                    avec(|a| {
                        match n {
                            Ok(n) => a.coupes = (if couper { v.into_iter().collect() } else { Default::default() }, n),
                            Err(_) => a.dire(t("Windows n'a pas laissé copier : réessaie.").into(), false),
                        }
                        a.tout();
                    });
                }
                Apres::Coller(d) => glisser::coller(f, d),
                Apres::OublierCoupe(n) => {
                    if glisser::numero() == n {
                        glisser::vider(f);
                        avec(|a| {
                            a.coupes.0.clear();
                            a.tout();
                        });
                    }
                }
                Apres::Carte => carte(),
                Apres::Bulles => bulles(f),
                Apres::Aide(d) => {
                    avec(|a| a.demander(d));
                    // Le menu et les logiciels ouverts viennent de l'aide : elle a le droit de passer devant.
                    if let Some(Some(n)) = avec(|a| a.aide.numero()) {
                        let _ = AllowSetForegroundWindow(n);
                    }
                }
            }
        }
    }
    // Une copie demandée par un geste : ses questions s'ouvrent devant.
    if let Some(Some(n)) = avec(|a| a.operations_en_cours().then(|| a.aide.numero()).flatten()) {
        let _ = unsafe { AllowSetForegroundWindow(n) };
    }
}
/// Une petite fenêtre par niveau du menu. Elles sont à la nôtre : elles se cachent et se ferment avec elle, et ne prennent jamais le clavier.
unsafe fn bulles(f: HWND) {
    let places: Vec<[i32; 4]> = avec(|a| a.menu.as_ref().map_or(vec![], |m| m.niveaux.iter().filter(|n| !n.lignes.is_empty()).map(|n| crate::menu::avec_ombre(n.place, a.k)).collect())).unwrap_or_default();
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
                // Ses coins et son ombre sont dans son image : Windows n'y ajoute rien.
                let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, BULLE, w!("Opti Monor"), WS_POPUP, p[0], p[1], p[2], p[3], Some(f), None, i, None) else { return };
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
unsafe fn ailleurs(f: HWND) -> bool {
    let presse = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|b| GetAsyncKeyState(b.0 as i32) < 0);
    let mut p = POINT::default();
    if !presse || GetCursorPos(&mut p).is_err() {
        return false;
    }
    let mut n = 0;
    GetWindowThreadProcessId(WindowFromPoint(p), Some(&mut n));
    let _ = f;
    n != std::process::id()
}
/// La carte des disques est dans Opti Monor : livré dans `Application\Lanceur`, ce programme est deux dossiers plus bas que lui.
fn carte() {
    let exe = std::env::current_exe().ok().and_then(|e| e.ancestors().nth(3).map(|d| d.join("OptiMonorRust.exe")));
    let Some(Some(m)) = avec(|a| Some(a.messager.clone())) else { return };
    fil(move || {
        let ouvert = !cfg!(feature = "scenario") && exe.filter(|e| e.is_file()).is_some_and(|e| std::process::Command::new(&e).args(["--page", "Fichiers"]).current_dir(e.parent().unwrap_or(Path::new("."))).spawn().is_ok());
        if !ouvert {
            m.dire(Nouvelle::CarteAbsente);
        }
    });
}

// ------------------------------------------------------------------- Les champs ------
/// Un vrai champ de Windows par-dessus le dessin : accents, sélection, presse-papiers et claviers du monde entier y marchent déjà.
unsafe fn editer(f: HWND, quoi: QuelChamp) {
    finir_champ(f);
    let Some(Some((z, texte, element, choix))) = avec(|a| {
        if a.question.is_some() {
            return None;
        }
        a.options = false;
        let p = a.parties();
        let o = a.onglet();
        Some(match quoi {
            QuelChamp::Adresse => (crate::toile::r(p.adresse.x + 10.0, p.adresse.y + 7.0, p.adresse.w - 20.0, 20.0), if o.lieu.corbeille() { t("Corbeille").into() } else { o.lieu.dossier().map(|d| d.display().to_string()).unwrap_or_default() }, None, (0, -1)),
            QuelChamp::Recherche => {
                let s = if let Lieu::Recherche(_, m) | Lieu::Corbeille(m) = &o.lieu { m.clone() } else { String::new() };
                (crate::toile::r(p.recherche.x + 34.0, p.recherche.y + 7.0, p.recherche.w - 66.0, 20.0), s, None, (0, -1))
            }
            QuelChamp::Nom => {
                let (pos, i) = (o.foyer, o.seul()?);
                let (nom, dossier, chemin) = (o.liste.nom(i).into_owned(), o.liste.v[i as usize].dossier(), o.liste.chemin(i));
                let z = a.place_du_nom(pos);
                // La fin du nom (« .jpg ») n'est pas choisie : on la perd rarement exprès.
                let n = if dossier { nom.encode_utf16().count() } else { nom.rfind('.').filter(|p| *p > 0).map_or(nom.len(), |p| p) };
                let n = if dossier { n } else { nom[..n].encode_utf16().count() };
                (crate::toile::r(z.x, z.y + (z.h - 22.0).max(0.0) / 2.0 * (z.h < 32.0) as u8 as f32, z.w, 22.0), nom, Some(chemin), (0, n as isize))
            }
        })
    }) else { return };
    let k = avec(|a| a.k).unwrap_or(1.0);
    let p = |v: f32| (v * k).round() as i32;
    let i = GetModuleHandleW(None).map(HINSTANCE::from).ok();
    let centre = if quoi == QuelChamp::Nom && avec(|a| a.onglet().vue != crate::reglages::Vue::Liste) == Some(true) { ES_CENTER } else { 0 };
    let style = WS_CHILD | WINDOW_STYLE((ES_AUTOHSCROLL | centre) as u32);
    let Ok(c) = CreateWindowExW(Default::default(), w!("EDIT"), &HSTRING::from(texte), style, p(z.x), p(z.y), p(z.w), p(z.h), Some(f), None, i, None) else { return };
    let h = -p(13.5);
    if POLICE.get().1 != h {
        let n = CreateFontW(h, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let avant = POLICE.replace((n, h)).0;
        if !avant.is_invalid() {
            let _ = DeleteObject(avant.into());
        }
    }
    SendMessageW(c, WM_SETFONT, Some(WPARAM(POLICE.get().0 .0 as usize)), Some(LPARAM(0)));
    SendMessageW(c, EM_SETSEL, Some(WPARAM(choix.0 as usize)), Some(LPARAM(choix.1)));
    let _ = SetWindowSubclass(c, Some(champ), 1, 0);
    avec(|a| {
        a.champ = Some(Champ { quoi, fenetre: c, element });
        a.tout();
        // Sa couleur dépend de ce qu'il est : il la redemande.
        let _ = InvalidateRect(Some(c), None, true);
    });
    let _ = ShowWindow(c, SW_SHOW);
    let _ = SetFocus(Some(c));
}
extern "system" fn champ(c: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let dire = |n: usize| drop(PostMessageW(GetParent(c).ok(), M_CHAMP, WPARAM(n), LPARAM(c.0 as isize)));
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
                VK_TAB => {
                    dire(2);
                    return LRESULT(0);
                }
                VIRTUAL_KEY(0x41) if touches().ctrl => {
                    SendMessageW(c, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                    return LRESULT(0);
                }
                _ => {}
            },
            // Sans cela, Windows fait un bruit pour Entrée, Échap et Tab.
            WM_CHAR if matches!(w.0, 13 | 27 | 9 | 1) => return LRESULT(0),
            // Rendu à la fenêtre elle-même, quand elle redevient active : elle le redonne aussitôt au champ.
            WM_KILLFOCUS if GetParent(c).is_ok_and(|p| p.0 as usize == w.0) => {}
            WM_KILLFOCUS => dire(2),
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
/// On passe à autre chose : un nom déjà écrit est gardé, comme dans l'Explorateur.
fn finir_champ(f: HWND) {
    let nom = avec(|a| a.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Nom)) == Some(true);
    fermer_champ(f, nom);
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
            a.champ_valide(c.quoi, c.element, &s);
        }
        a.question_suivante();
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
        match &self.tenu {
            Some(Tenu::Defiler { prise }) => {
                let p = *prise;
                return self.tirer_barre(y - p);
            }
            Some(Tenu::Cadre(_)) => return self.etirer(x, y),
            Some(Tenu::Elements { x: x0, y: y0, .. }) => {
                if (x - x0).abs().max((y - y0).abs()) > 5.0 {
                    self.tenu = None;
                    // Les tuiles de l'accueil sont les vrais dossiers du compte : elles ne se prennent pas.
                    // Dans la Corbeille, un élément s'appelle « $R… » : il se restaure, il ne se glisse pas ailleurs.
                    if !matches!(self.onglet().liste.sorte, crate::liste::Sorte::Accueil | crate::liste::Sorte::Corbeille) {
                        self.apres.push(Apres::Glisser);
                    }
                }
                return;
            }
            None => {}
        }
        let ici = self.trouver(x, y).map(|z| (z.geste.clone(), z.aide)).filter(|g| g.0 != Geste::Rien);
        let ligne = self.sous(x, y);
        if avant != self.souris && self.bulle_aide.take().is_some() {
            self.tout();
        }
        if ligne != self.survole {
            let d = self.onglet().defile;
            for p in [self.survole, ligne].into_iter().flatten() {
                self.redire(Some(self.grille.rect(p, d)));
            }
            self.survole = ligne;
        }
        if self.survol.as_ref() != ici.as_ref().map(|i| &i.0) {
            let places: Vec<_> = self.zones.iter().filter(|z| Some(&z.geste) == self.survol.as_ref() || Some(&z.geste) == ici.as_ref().map(|i| &i.0)).map(|z| z.r).collect();
            places.into_iter().for_each(|r| self.redire(Some(r.dedans(-2.0))));
            self.minuteur(T_AIDE, if ici.as_ref().is_some_and(|i| !i.1.is_empty()) { 600 } else { 0 });
            self.survol = ici.map(|i| i.0);
        }
    }
    fn tirer_barre(&mut self, haut: f32) {
        let Some((rail, b)) = self.barre else { return };
        let part = ((haut - rail.y) / (rail.h - b.h).max(1.0)).clamp(0.0, 1.0);
        let max = self.grille.defile_max();
        self.onglet_mut().defile = part as f64 * max;
        self.tout();
    }
    /// Rend vrai si la souris doit être tenue.
    pub fn appuyer(&mut self, x: f32, y: f32, a: Avec, double: bool) -> bool {
        self.souris = (x, y);
        self.minuteur(T_AIDE, 0);
        if self.champ.is_some() {
            self.apres.push(Apres::FinirChamp);
        }
        if let Some(g) = self.trouver(x, y).map(|z| z.geste.clone()) {
            if g == Geste::Defiler {
                if let Some((_, b)) = self.barre {
                    let prise = if b.contient(b.x, y) { y - b.y } else { b.h / 2.0 };
                    self.tenu = Some(Tenu::Defiler { prise });
                    self.tirer_barre(y - prise);
                }
            } else {
                self.enfonce = Some(g);
                self.tout();
            }
            return true;
        }
        if std::mem::take(&mut self.options) {
            self.tout();
        }
        if let Some(p) = self.sous(x, y) {
            if double && !a.ctrl && !a.maj {
                self.tenu = None;
                self.ouvrir_choisis(false);
                return false;
            }
            let deja = self.onglet().elem(p).is_some_and(|i| self.onglet().choix.a(i));
            if deja || self.prise(p, x) {
                let seul = (deja && !a.maj && !a.ctrl && self.onglet().choix.n > 1).then_some(p);
                if !deja || a.ctrl || a.maj {
                    self.choisir(p, a);
                }
                self.tenu = Some(Tenu::Elements { x, y, seul });
                return true;
            }
            if a.ctrl || a.maj {
                self.choisir(p, a);
                return false;
            }
            // À côté du nom : un cadre commence, et sans bouger, c'est la ligne qui est choisie.
            self.commencer_cadre(x, y, false);
            self.choisir(p, a);
            return true;
        }
        if self.parties().contenu.contient(x, y) && self.question.is_none() {
            if !a.ctrl && !a.maj {
                self.rien_choisir();
            }
            self.commencer_cadre(x, y, a.ctrl || a.maj);
            return true;
        }
        false
    }
    pub fn relacher(&mut self, x: f32, y: f32) {
        self.souris = (x, y);
        self.minuteur(T_CADRE, 0);
        match self.tenu.take() {
            Some(Tenu::Elements { seul, .. }) => {
                if let Some(p) = seul {
                    self.choisir(p, Avec::default());
                }
                return;
            }
            Some(_) => {
                self.regarder_apercu();
                return self.tout();
            }
            None => {}
        }
        let enfonce = self.enfonce.take();
        self.tout();
        if let Some(g) = self.trouver(x, y).map(|z| z.geste.clone()).filter(|g| Some(g) == enfonce.as_ref()) {
            if matches!(g, Geste::Reponse(_)) && !self.question.as_ref().is_some_and(Question::prete) {
                return;
            }
            self.faire(g);
        }
    }
    fn clic_droit(&mut self, x: f32, y: f32, ecran: (i32, i32), a: Avec) {
        if self.question.is_some() {
            return;
        }
        self.apres.push(Apres::FinirChamp);
        // Le nom en cours d'écriture d'abord : le menu parlerait encore de l'ancien.
        if self.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Nom) {
            return;
        }
        if self.trouver(x, y).is_some() || !self.parties().contenu.contient(x, y) {
            return;
        }
        match self.sous(x, y) {
            Some(p) => {
                if !self.onglet().elem(p).is_some_and(|i| self.onglet().choix.a(i)) {
                    self.choisir(p, Avec::default());
                }
            }
            None => self.rien_choisir(),
        }
        self.ouvrir_menu(ecran, libre(ecran), a.maj, false);
    }
    fn roulette(&mut self, crans: f32, a: Avec) {
        if self.question.is_some() {
            return;
        }
        if a.ctrl {
            use crate::reglages::Vue::*;
            let v = match (self.onglet().vue, crans > 0.0) {
                (Liste, true) => Icones,
                (Icones, true) | (Grandes, true) => Grandes,
                (Grandes, false) => Icones,
                (Icones, false) | (Liste, false) => Liste,
            };
            return self.faire(Geste::Vue(v));
        }
        let max = self.grille.defile_max();
        let d = self.onglet().defile;
        let pas = if self.grille.hauteur < 60.0 { self.grille.hauteur * 3.0 } else { self.grille.hauteur * 0.75 };
        let neuf = (d - (crans * pas) as f64).clamp(0.0, max);
        if neuf != d {
            self.onglet_mut().defile = neuf;
            self.survole = None;
            self.redire(Some(self.parties().contenu));
        }
    }
    fn cacher(&mut self, oui: bool) {
        if self.cachee != oui {
            self.cachee = oui;
            if oui {
                self.fermer_menu();
                self.minuteur(T_REPOS, 0);
                self.images.vider();
                if let Some(t) = &mut self.toile {
                    t.tout_liberer();
                }
                rendre_la_memoire();
            } else {
                self.regarder_disques();
            }
        }
    }
    fn minuterie(&mut self, n: usize) {
        match n {
            T_RELIRE => self.relire(),
            T_CADRE => {
                let (x, y) = self.souris;
                self.etirer(x, y);
            }
            T_BULLE => {
                self.minuteur(n, 0);
                self.bulle = None;
                self.tout();
            }
            T_AIDE => {
                self.minuteur(n, 0);
                let (x, y) = self.souris;
                if let Some(s) = self.trouver(x, y).map(|z| z.aide).filter(|s| !s.is_empty()) {
                    self.bulle_aide = Some((s.into(), x, y));
                    self.tout();
                }
            }
            T_REPOS => {
                self.minuteur(n, 0);
                if let Some(t) = &mut self.toile {
                    t.liberer();
                }
                rendre_la_memoire();
            }
            T_CONGE => {
                self.minuteur(n, 0);
                if !self.images.attend() && !self.operations_en_cours() {
                    self.aide.quitter();
                }
            }
            T_ONGLET => {
                self.minuteur(n, 0);
                if let Some(Geste::Onglet(n)) = self.survol.take() {
                    self.choisir_onglet(n);
                }
            }
            _ => self.minuteur(n, 0),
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
                avec(|a| {
                    let z = p.rcPaint;
                    if a.cachee || z.right <= z.left || z.bottom <= z.top || a.peindre(z).is_err() {
                        return;
                    }
                    if let Some(t) = &a.toile {
                        t.montrer(dc, z);
                    }
                    a.demander_images();
                    a.minuteur(T_REPOS, 1500);
                });
                let _ = EndPaint(f, &p);
                return LRESULT(0);
            }
            WM_SIZE => {
                let (x, y) = mots(l);
                finir_champ(f);
                avec(|a| {
                    if w.0 as u32 != SIZE_MINIMIZED {
                        a.taille = (x as f32 / a.k, y as f32 / a.k);
                        a.grande = w.0 as u32 == SIZE_MAXIMIZED;
                    }
                    a.cacher(w.0 as u32 == SIZE_MINIMIZED);
                    a.fermer_menu();
                    a.tout();
                });
                finir(f);
            }
            WM_ACTIVATE => {
                avec(|a| {
                    a.active = w.0 & 0xffff != 0;
                    if a.active {
                        a.revenir();
                    }
                    // Notre menu ne reste pas devant un autre programme. Celui de Windows a lui-même le premier plan.
                    if !a.active && a.menu.is_some() {
                        a.fermer_menu();
                    }
                    // Une fenêtre de propriétés arrive parfois un peu après : elle a le droit de passer devant.
                    if let Some(n) = a.aide.numero().filter(|_| a.active) {
                        let _ = AllowSetForegroundWindow(n);
                    }
                    // Coupé ailleurs entre-temps : ce qui était pâle ici ne l'est plus.
                    if a.active && !a.coupes.0.is_empty() && glisser::numero() != a.coupes.1 {
                        a.coupes.0.clear();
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
                avec(|a| {
                    a.k = (w.0 & 0xffff) as f32 / 96.0;
                    a.images.vider();
                });
                let p = *(l.0 as *const RECT);
                let _ = SetWindowPos(f, None, p.left, p.top, p.right - p.left, p.bottom - p.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(f) as f32 / 96.0;
                let l2 = place_libre(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST));
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: ((560.0 * k) as i32).min(l2.right - l2.left), y: ((380.0 * k) as i32).min(l2.bottom - l2.top) };
            }
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT && HWND(w.0 as _) == f => {
                let texte = avec(|a| matches!(a.survol, Some(Geste::Adresse | Geste::Chercher))).unwrap_or(false);
                if let Ok(c) = LoadCursorW(None, if texte { IDC_IBEAM } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_CTLCOLOREDIT => {
                let dc = HDC(w.0 as _);
                let (fond, encre) = avec(|a| {
                    let o = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
                    let g = |c: crate::toile::C| o(c.0) | o(c.1) << 8 | o(c.2) << 16;
                    let fond = match a.champ.as_ref().map(|c| c.quoi) {
                        Some(QuelChamp::Adresse) => a.verre_du_champ(a.parties().adresse),
                        Some(QuelChamp::Recherche) => a.verre_du_champ(a.parties().recherche),
                        _ => a.teintes.flottant,
                    };
                    (g(fond), g(a.teintes.texte))
                }).unwrap_or((PINCEAU.get().1, PINCEAU.get().2));
                if PINCEAU.get().1 != fond || PINCEAU.get().0.is_invalid() {
                    let avant = PINCEAU.replace((CreateSolidBrush(COLORREF(fond)), fond, encre)).0;
                    if !avant.is_invalid() {
                        let _ = DeleteObject(avant.into());
                    }
                }
                SetTextColor(dc, COLORREF(encre));
                SetBkColor(dc, COLORREF(fond));
                return LRESULT(PINCEAU.get().0 .0 as isize);
            }
            WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => {
                // La recherche part quand on s'arrête d'écrire, pas à chaque lettre.
                avec(|a| if a.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Recherche) { a.minuteur(T_CHERCHE, 350) });
                return LRESULT(0);
            }
            // L'aide a un menu prêt : est-il encore voulu ? La fenêtre, qui est devant, lui laisse le premier plan ; sans lui, il ne saurait pas quand se fermer.
            M_DEVANT => {
                let oui = avec(|a| a.active && a.attendue(l.0 as u32)) == Some(true);
                if oui {
                    // Il le prend lui-même : donné d'ici, il arriverait pendant que le menu s'ouvre, et le refermerait.
                    let _ = AllowSetForegroundWindow(w.0 as u32);
                }
                return LRESULT(oui as isize);
            }
            M_CHAMP => {
                // Un champ déjà remplacé par un autre ne parle plus.
                let quoi = avec(|a| a.champ.as_ref().filter(|c| c.fenetre.0 as isize == l.0).map(|c| c.quoi)).flatten();
                // Quitté un instant seulement : la personne y écrit de nouveau.
                if let Some(q) = quoi.filter(|_| w.0 != 2 || GetFocus().0 as isize != l.0) {
                    // Quitter un nom le garde, comme dans l'Explorateur ; quitter l'adresse ne mène nulle part.
                    fermer_champ(f, w.0 == 1 || w.0 == 2 && q == QuelChamp::Nom);
                    finir(f);
                }
                return LRESULT(0);
            }
            // Un clic à côté du menu le ferme, et rien d'autre. Au clic droit, un nouveau menu s'ouvre au relâcher.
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
                if avec(|a| a.apres.iter().any(|x| matches!(x, Apres::Glisser))) == Some(true) {
                    let _ = ReleaseCapture();
                    finir(f);
                }
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
                SUIVIE.set(false);
                avec(|a| if a.tenu.is_none() { a.passer(-1.0, -1.0) });
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let t = touches();
                let tient = avec(|a| {
                    let (x, y) = a.point(l);
                    a.appuyer(x, y, t, m == WM_LBUTTONDBLCLK)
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
                    if a.tenu.take().is_some() {
                        a.minuteur(T_CADRE, 0);
                        a.tout();
                    }
                });
            }
            WM_MBUTTONUP => {
                avec(|a| {
                    let (x, y) = a.point(l);
                    match a.trouver(x, y).map(|z| z.geste.clone()) {
                        Some(Geste::Onglet(n)) => a.fermer_onglet(n),
                        Some(Geste::Aller(lieu)) => a.ouvrir_onglet(lieu, false),
                        None => {
                            if let Some(p) = a.sous(x, y) {
                                a.choisir(p, Avec::default());
                                a.ouvrir_choisis(true);
                            }
                        }
                        _ => {}
                    }
                });
                finir(f);
                return LRESULT(0);
            }
            WM_RBUTTONUP => {
                let (x, y) = mots(l);
                let mut p = POINT { x, y };
                let _ = ClientToScreen(f, &mut p);
                let t = touches();
                avec(|a| a.clic_droit(x as f32 / a.k, y as f32 / a.k, (p.x, p.y), t));
                finir(f);
                return LRESULT(0);
            }
            // La touche « menu » du clavier, ou Maj + F10.
            WM_CONTEXTMENU if l.0 as i32 == -1 => {
                let p = avec(|a| {
                    let z = if a.onglet().choix.n > 0 { a.place_du_nom(a.onglet().foyer) } else { a.grille.zone };
                    POINT { x: ((z.x + 20.0) * a.k) as i32, y: ((z.y + 20.0).clamp(a.grille.zone.y, a.grille.zone.bas()) * a.k) as i32 }
                });
                if let Some(mut p) = p {
                    let _ = ClientToScreen(f, &mut p);
                    // Avec F10, Majuscule fait partie du raccourci : elle ne demande pas le menu complet.
                    let maj = touches().maj && GetKeyState(VK_F10.0 as i32) >= 0;
                    avec(|a| a.ouvrir_menu((p.x, p.y), libre((p.x, p.y)), maj, true));
                    finir(f);
                }
                return LRESULT(0);
            }
            WM_XBUTTONUP => {
                avec(|a| a.faire(if w.0 >> 16 == 1 { Geste::Precedent } else { Geste::Suivant }));
                finir(f);
                return LRESULT(1);
            }
            WM_MOUSEWHEEL => {
                let cran = (w.0 >> 16) as i16 as f32 / 120.0;
                if avec(|a| a.menu.is_some()) == Some(true) {
                    // Sur le menu, elle le fait défiler ; à côté, elle le ferme.
                    let (x, y) = mots(l);
                    let ou = WindowFromPoint(POINT { x, y });
                    let n = BULLES.with(|b| b.borrow().iter().position(|h| *h == ou));
                    avec(|a| match n {
                        Some(n) => a.menu_roulette(n, cran),
                        None => a.fermer_menu(),
                    });
                    finir(f);
                    return LRESULT(0);
                }
                let t = touches();
                fermer_champ_de_nom(f);
                avec(|a| a.roulette(cran, t));
                finir(f);
                return LRESULT(0);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let t = touches();
                let servi = avec(|a| a.clavier(VIRTUAL_KEY(w.0 as u16), t)).unwrap_or(false);
                finir(f);
                if servi {
                    return LRESULT(0);
                }
            }
            // Une lettre avec Alt déjà servie : sans cela, Windows fait un bruit.
            WM_SYSCHAR if matches!(w.0, 13 | 0x64 | 0x44 | 0x70 | 0x50) => return LRESULT(0),
            WM_CHAR => {
                let c = w.0 as u16;
                let v = match c {
                    0xD800..=0xDBFF => {
                        MOITIE.set(c);
                        vec![]
                    }
                    0xDC00..=0xDFFF => vec![MOITIE.replace(0), c],
                    0x20.. if c != 0x7f => vec![c],
                    _ => vec![],
                };
                avec(|a| if !v.is_empty() && a.question.is_none() { a.frapper(&v) });
                return LRESULT(0);
            }
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == 1 && c.cbData < 70_000 {
                    let s = if c.lpData.is_null() || c.cbData < 2 { vec![] } else { std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2).to_vec() };
                    let p: OsString = std::os::windows::ffi::OsStringExt::from_wide(&s);
                    let lieu = Lieu::de(Path::new(&p)).unwrap_or(Lieu::Accueil);
                    avec(|a| {
                        // Déjà ouvert dans un onglet : il revient devant.
                        match a.onglets.iter().position(|o| o.lieu == lieu) {
                            Some(n) => a.choisir_onglet(n),
                            None => a.ouvrir_onglet(lieu, true),
                        }
                    });
                    // Le champ ouvert se ferme après : l'autre programme attend cette réponse.
                    let _ = PostMessageW(Some(f), M_NOUVELLE, WPARAM(0), LPARAM(0));
                }
                if c.dwData == crate::chemins::CHOISIR && c.cbData < 200_000 && !c.lpData.is_null() {
                    let s = std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2);
                    let v = s.split(|c| *c == 0).filter_map(|u| crate::chemins::net(Path::new(&<OsString as std::os::windows::ffi::OsStringExt>::from_wide(u)))).collect();
                    avec(|a| a.montrer_ceux(v));
                    let _ = PostMessageW(Some(f), M_NOUVELLE, WPARAM(0), LPARAM(0));
                }
                return LRESULT(1);
            }
            WM_DEVICECHANGE => {
                // Un disque arrive ou s'en va.
                match w.0 as u32 {
                    DBT_DEVICEQUERYREMOVE => drop(avec(|a| a.lacher_les_disques())),
                    DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE | DBT_DEVICEQUERYREMOVEFAILED => drop(avec(|a| {
                        a.regarder_disques();
                        if matches!(a.onglet().lieu, Lieu::Dossier(_) | Lieu::Corbeille(_)) {
                            a.reprendre();
                        }
                    })),
                    _ => {}
                }
                return LRESULT(1);
            }
            M_NOUVELLE => {
                while let Some(n) = NOUVELLES.with(|n| n.borrow().as_ref().and_then(|n| n.try_recv().ok())) {
                    avec(|a| a.recevoir(n));
                    finir(f);
                }
                finir(f);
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
                    // La recherche change la liste, pas le champ : on continue d'écrire.
                    avec(|a| {
                        a.lancer_recherche(&s);
                        a.apres.retain(|x| !matches!(x, Apres::FinirChamp));
                    });
                    finir(f);
                }
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_MENU => {
                let dehors = ailleurs(f);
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
            WM_CLOSE => {
                garder_la_place(f);
                let _ = RevokeDragDrop(f);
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
/// Défiler pendant qu'un nom s'écrit le laisserait à la mauvaise place : il est gardé d'abord.
fn fermer_champ_de_nom(f: HWND) {
    if avec(|a| a.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Nom)) == Some(true) {
        fermer_champ(f, true);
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
