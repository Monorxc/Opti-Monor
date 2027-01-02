//! La fenêtre de Windows : ses messages, ses bords, et le départ de l'application.
use crate::app::*;
use crate::donnees::Dossier;
use crate::etat::Etat;
use smooth_compose::Gfx;
use std::cell::RefCell;
use std::path::PathBuf;
use windows::core::*;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ExtractIconExW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

pub const CLASSE: PCWSTR = w!("OptiMonorRust");
#[cfg(not(feature = "scenario"))]
const VERROU: PCWSTR = w!("Local\\OptiMonor.Rust");
/// La version d'essai ne gêne pas celle qui est déjà ouverte.
#[cfg(feature = "scenario")]
const VERROU: PCWSTR = w!("Local\\OptiMonor.Rust.Essai");
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

/// Ce qui ne va pas s'écrit à côté du programme, jamais ailleurs.
pub fn noter(s: &str) {
    use std::io::Write;
    let f = std::env::current_exe().unwrap_or_default().with_file_name("opti-monor-rust.log");
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 200_000) {
        let _ = std::fs::remove_file(&f);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = writeln!(f, "{} {s}", crate::donnees::maintenant());
    }
}
/// Rend `None` si l'application est déjà en train de faire quelque chose.
pub fn avec<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    #[cfg(feature = "scenario")]
    crate::scenario::debut();
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}
fn fait(quoi: &str, r: Option<Result<()>>) -> bool {
    #[cfg(feature = "scenario")]
    crate::scenario::duree(quoi);
    if let Some(Err(e)) = &r {
        noter(&format!("{quoi} : {e}"));
        // La carte graphique a pu être remplacée (pilote mis à jour) : tout est repeint.
        avec(|a| a.gfx.recover().then(|| a.refaire()));
    }
    crate::acces::dire();
    r.is_some()
}

pub fn bordure(f: HWND, sombre: bool) {
    let v = BOOL(sombre as i32);
    let _ = unsafe { DwmSetWindowAttribute(f, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const _ as _, 4) };
}
pub fn presse_papiers(f: HWND) -> String {
    unsafe {
        if OpenClipboard(Some(f)).is_err() {
            return String::new();
        }
        let s = GetClipboardData(13).ok().map(|h| {
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u16;
            let s = if p.is_null() { String::new() } else { PCWSTR(p).to_string().unwrap_or_default() };
            let _ = GlobalUnlock(h);
            s
        });
        let _ = CloseClipboard();
        s.unwrap_or_default().lines().next().unwrap_or("").to_string()
    }
}
/// Le presse-papiers des essais : celui de la personne n'est ni lu ni changé.
static PAPIER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// Tout le texte du presse-papiers.
pub fn papier(f: HWND) -> String {
    if crate::donnees::A_BLANC.load(std::sync::atomic::Ordering::Relaxed) {
        return PAPIER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    }
    unsafe {
        // Parfois tenu un instant par une autre appli.
        if !(0..5).any(|n| {
            std::thread::sleep(std::time::Duration::from_millis(if n == 0 { 0 } else { 60 }));
            OpenClipboard(Some(f)).is_ok()
        }) {
            return String::new();
        }
        let s = GetClipboardData(13).ok().map(|h| {
            let h = HGLOBAL(h.0);
            let p = GlobalLock(h) as *const u16;
            let s = if p.is_null() { String::new() } else { PCWSTR(p).to_string().unwrap_or_default() };
            let _ = GlobalUnlock(h);
            s
        });
        let _ = CloseClipboard();
        s.unwrap_or_default()
    }
}
/// Met un texte dans le presse-papiers. Rend faux s'il est tenu par une autre appli.
pub fn copier(f: HWND, s: &str) -> bool {
    if crate::donnees::A_BLANC.load(std::sync::atomic::Ordering::Relaxed) {
        *PAPIER.lock().unwrap_or_else(|e| e.into_inner()) = s.into();
    }
    crate::donnees::effet(&format!("copier {s}"), || unsafe {
        let v: Vec<u16> = s.encode_utf16().chain([0]).collect();
        OpenClipboard(Some(f)).map_err(|e| e.message())?;
        let fait = (|| -> Result<()> {
            EmptyClipboard()?;
            let h = GlobalAlloc(GMEM_MOVEABLE, v.len() * 2)?;
            let p = GlobalLock(h) as *mut u16;
            std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len());
            let _ = GlobalUnlock(h);
            SetClipboardData(13, Some(HANDLE(h.0)))?;
            Ok(())
        })();
        let _ = CloseClipboard();
        fait.map_err(|e| e.message())
    })
    .is_ok()
}

fn epaisseur(f: HWND) -> i32 {
    unsafe {
        let d = GetDpiForWindow(f);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
/// La taille et le coin de l'intérieur, tels qu'ils sont maintenant.
fn mesurer(f: HWND, bouge: bool, taille: bool) {
    unsafe {
        let mut r = RECT::default();
        let mut p = POINT::default();
        let _ = GetClientRect(f, &mut r);
        let _ = ClientToScreen(f, &mut p);
        let k = GetDpiForWindow(f) as f32 / 96.0;
        let ok = if IsIconic(f).as_bool() { fait("réduite", avec(|a| { a.reduire(); Ok(()) })) } else { fait(
            "mise en place",
            avec(|a| {
                a.reveiller()?;
                if bouge {
                    a.bouger(p.x as f32, p.y as f32)?;
                }
                if taille && (a.dim != (r.right as f32, r.bottom as f32) || a.k != k) {
                    a.tailler(r.right as f32, r.bottom as f32, k)?;
                }
                Ok(())
            }),
        ) };
        if !ok {
            let _ = PostMessageW(Some(f), M_REFAIRE, WPARAM(0), LPARAM(0));
        }
    }
}
fn point(l: LPARAM) -> (f32, f32) {
    ((l.0 & 0xffff) as i16 as f32, ((l.0 >> 16) & 0xffff) as i16 as f32)
}
fn appuyee(v: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(v.0 as i32) < 0 }
}

extern "system" fn messages(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_NCCALCSIZE if w.0 == 1 => {
                // Les bords de Windows restent, sauf celui du haut : le bandeau est dessiné par l'application.
                let p = l.0 as *mut NCCALCSIZE_PARAMS;
                let haut = (*p).rgrc[0].top;
                DefWindowProcW(f, m, w, l);
                (*p).rgrc[0].top = haut + if IsZoomed(f).as_bool() { epaisseur(f) } else { 0 };
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let r = DefWindowProcW(f, m, w, l);
                if r.0 != HTCLIENT as isize {
                    return r;
                }
                let (x, y) = point(l);
                let mut p = POINT { x: x as i32, y: y as i32 };
                let _ = ScreenToClient(f, &mut p);
                let k = GetDpiForWindow(f) as f32 / 96.0;
                let (x, y) = (p.x as f32, p.y as f32);
                if y < 5.0 * k && !IsZoomed(f).as_bool() {
                    return LRESULT(HTTOP as isize);
                }
                let sur = avec(|a| {
                    let n = a.trouver(x, y);
                    let z = n.and_then(|(q, n)| a.vue(q).dessin.zones.get(n));
                    // Le bouton « agrandir » : Windows 11 y montre ses dispositions de fenêtres.
                    if z.is_some_and(|z| z.action == Action::Agrandir) { HTMAXBUTTON } else if z.is_some() || a.ouvert.is_some() || y > 34.0 * k { HTCLIENT } else { HTCAPTION }
                });
                return LRESULT(sur.unwrap_or(HTCLIENT) as isize);
            }
            WM_NCMOUSEMOVE => {
                let (x, y) = point(l);
                let mut p = POINT { x: x as i32, y: y as i32 };
                let _ = ScreenToClient(f, &mut p);
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: f, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                fait("souris", avec(|a| if w.0 == HTMAXBUTTON as usize { a.souris(p.x as f32, p.y as f32) } else { a.sortir() }));
            }
            WM_NCLBUTTONDOWN if w.0 == HTMAXBUTTON as usize => return LRESULT(0),
            WM_NCLBUTTONUP if w.0 == HTMAXBUTTON as usize => {
                fait("agrandir", avec(|a| a.agir(Action::Agrandir, Default::default())));
                return LRESULT(0);
            }
            WM_GETOBJECT => {
                if let Some(r) = crate::acces::demande(f, w, l) {
                    return r;
                }
            }
            crate::acces::M_ACCES => {
                fait("lecteur d'écran", avec(crate::acces::obeir));
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(f) as f32 / 96.0;
                let i = &mut *(l.0 as *mut MINMAXINFO);
                (i.ptMinTrackSize.x, i.ptMinTrackSize.y) = ((760.0 * k) as i32, (560.0 * k) as i32);
                return LRESULT(0);
            }
            WM_SIZE => {
                mesurer(f, true, true);
                return LRESULT(0);
            }
            WM_MOVE => {
                mesurer(f, true, false);
                return LRESULT(0);
            }
            M_REFAIRE => {
                mesurer(f, true, true);
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(f, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                mesurer(f, true, true);
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_THEMECHANGED => {
                // Le fond d'écran, les couleurs ou les écrans ont pu changer. Plusieurs messages arrivent d'un coup : un seul suffit.
                SetTimer(Some(f), T_DECOR, 400, None);
            }
            WM_ACTIVATE => {
                fait("activation", avec(|a| a.revenir(w.0 & 0xffff != 0)));
                crate::acces::activer(w.0 & 0xffff != 0);
            }
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: f, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                let (x, y) = point(l);
                fait("souris", avec(|a| a.souris(x, y)));
                return LRESULT(0);
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
                fait("souris", avec(|a| a.sortir()));
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                SetCapture(f);
                let (x, y) = point(l);
                fait("clic", avec(|a| a.souris(x, y).and_then(|_| a.appuyer())));
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let (x, y) = point(l);
                fait("clic", avec(|a| a.souris(x, y).and_then(|_| a.relacher())));
                return LRESULT(0);
            }
            WM_RBUTTONUP => {
                let (x, y) = point(l);
                fait("clic droit", avec(|a| a.souris(x, y).and_then(|_| a.bouton_droit(false))));
                return LRESULT(0);
            }
            WM_XBUTTONUP => {
                let a_faire = if (w.0 >> 16) & 0xffff == 1 { Action::Retour } else { Action::Avancer };
                fait("retour", avec(|a| a.agir(a_faire, Default::default())));
                return LRESULT(1);
            }
            WM_MOUSEWHEEL => {
                let crans = ((w.0 >> 16) & 0xffff) as u16 as i16 as f32 / 120.0;
                fait("molette", avec(|a| a.molette(crans)));
                return LRESULT(0);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let v = VIRTUAL_KEY(w.0 as u16);
                let r = avec(|a| a.touche(v, appuyee(VK_CONTROL), appuyee(VK_SHIFT), m == WM_SYSKEYDOWN && appuyee(VK_MENU)));
                if let Some(Ok(true)) = r {
                    return LRESULT(0);
                }
                fait("clavier", r.map(|r| r.map(|_| ())));
            }
            WM_CHAR => {
                let c = char::from_u32(w.0 as u32).filter(|c| !c.is_control());
                if let Some(c) = c {
                    fait("texte", avec(|a| if a.e.saisie.is_some() && !(appuyee(VK_CONTROL) && !appuyee(VK_MENU)) { a.inserer(&c.to_string()) } else { Ok(()) }));
                }
                return LRESULT(0);
            }
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
                let main = avec(|a| {
                    let n = a.survol;
                    n.and_then(|(q, n)| a.vue(q).dessin.zones.get(n)).filter(|z| z.actif).map(|z| z.role == crate::elements::Role::Champ)
                });
                let c = match main.flatten() {
                    Some(true) => IDC_IBEAM,
                    Some(false) => IDC_HAND,
                    None => IDC_ARROW,
                };
                SetCursor(LoadCursorW(None, c).ok());
                return LRESULT(1);
            }
            WM_TIMER if w.0 == T_DECOR => {
                let _ = KillTimer(Some(f), T_DECOR);
                fait("décor", avec(|a| a.relire_decor()));
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_FIN => {
                let _ = DestroyWindow(f);
                return LRESULT(0);
            }
            #[cfg(feature = "scenario")]
            WM_TIMER if w.0 == crate::scenario::MINUTERIE => {
                crate::scenario::etape(f);
                return LRESULT(0);
            }
            WM_TIMER => {
                fait("minuterie", avec(|a| a.minuterie(w.0)));
                return LRESULT(0);
            }
            M_NOUVELLE => {
                if !fait("nouvelles", avec(|a| a.nouvelles())) {
                    let _ = PostMessageW(Some(f), M_NOUVELLE, WPARAM(0), LPARAM(0));
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                // Un changement en cours, un écran à l'essai ou un choix pas encore appliqué passent avant.
                if let Some(Ok(false)) = avec(|a| a.fermeture()) {
                    if IsIconic(f).as_bool() {
                        let _ = ShowWindow(f, SW_RESTORE); // la question, ou la raison d'attendre, doit se voir
                    }
                    return LRESULT(0);
                }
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
const T_DECOR: usize = 20;

pub fn lancer(args: &[String]) -> Result<()> {
    let apres = |nom: &str| args.iter().position(|a| a == nom).and_then(|i| args.get(i + 1));
    let exe = std::env::current_exe().unwrap_or_default();
    let dossier = match apres("--dossier") {
        Some(d) => Some(Dossier(PathBuf::from(d))).filter(Dossier::complet),
        None => Dossier::trouver(&exe),
    };
    crate::langue::charger(dossier.as_ref().map(|d| d.0.as_path()).unwrap_or(&exe));
    if args.iter().any(|a| a == "--a-blanc") {
        crate::donnees::A_BLANC.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    // Avant tout le reste : une mise à jour coupée par un arrêt du PC est défaite.
    if let Some(d) = dossier.as_ref().filter(|_| !crate::pc::a_blanc()) {
        crate::remplacer::reparer(d);
    }
    crate::automatique::commencer(args, dossier.as_ref());
    let sans_fenetre = crate::automatique::sans_fenetre();
    // Les essais parlent à un faux G HUB.
    #[cfg(feature = "scenario")]
    if let Some(p) = apres("--ghub").and_then(|p| p.parse().ok()) {
        crate::souris::PORT.store(p, std::sync::atomic::Ordering::Relaxed);
    }
    if let Some(refus) = dossier.as_ref().and_then(crate::adaptation::refus_dossier) {
        noter(&refus);
        // Sans fenêtre, un jeu est peut-être ouvert : rien par-dessus.
        if !sans_fenetre {
            unsafe {
                let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                MessageBoxW(None, &HSTRING::from(refus), w!("Opti Monor"), MB_OK | MB_ICONWARNING);
            }
        }
        return Ok(());
    }
    // Avant de lire quoi que ce soit : les états d'origine d'un autre PC seraient faux ici.
    let ailleurs = dossier.as_ref().and_then(|d| crate::adaptation::autre_pc(d).unwrap_or_else(|e| {
        noter(&format!("autre PC : {e}"));
        None
    }));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _file: DispatcherQueueController = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(messages), hInstance: i, lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        if RegisterClassExW(&c) == 0 {
            return Err(Error::from_thread());
        }
        // Au milieu de l'écran où est la souris, comme la 1.11.3.
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let ecran = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
        let _ = GetMonitorInfoW(ecran, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(ecran, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let k = dx as f32 / 96.0;
        let r = mi.rcWork;
        let taille = |s: &String| s.split_once('x').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?)));
        let (l, h) = apres("--taille").and_then(taille).unwrap_or((1180.0, 900.0));
        // Les bords invisibles de Windows s'ajoutent à droite, à gauche et en bas.
        let bord = GetSystemMetricsForDpi(SM_CYSIZEFRAME, dx) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dx);
        let (l, h) = (((l * k) as i32 + 2 * bord).min(r.right - r.left), ((h * k) as i32 + bord).min(r.bottom - r.top));
        let (mut x, mut y) = ((r.left + r.right - l) / 2, (r.top + r.bottom - h) / 2);
        if let Some((a, b)) = apres("--place").and_then(|s| s.split_once(',')).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) {
            (x, y) = (a, b);
        }
        let f = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, CLASSE, w!("Opti Monor (Rust)"), WS_OVERLAPPEDWINDOW, x, y, l, h, None, None, Some(i), None)?;
        if let Some(d) = &dossier {
            let (mut grande, mut petite) = (HICON::default(), HICON::default());
            ExtractIconExW(&HSTRING::from(d.exe().as_os_str()), 0, Some(&mut grande), Some(&mut petite), 1);
            SendMessageW(f, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(grande.0 as isize)));
            SendMessageW(f, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(petite.0 as isize)));
        }
        let gfx = Gfx::new()?;
        let cible: DesktopWindowTarget = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(f, false)?;
        let racine = gfx.compositor.CreateContainerVisual()?;
        cible.SetRoot(&racine)?;
        let mut e = Etat::nouveau(dossier, apres("--reglages").map(PathBuf::from).unwrap_or_else(|| exe.with_file_name("reglages-rust.json")));
        if let Some(p) = apres("--page").and_then(|p| crate::etat::MENU.iter().flatten().find(|m| format!("{:?}", m.0).eq_ignore_ascii_case(p))) {
            (e.page, e.visites) = (p.0, vec![p.0]);
        }
        bordure(f, e.t.sombre);
        let fondu = e.prefs.ouverture;
        let mut a = App::nouvelle(f, gfx, racine.clone(), e)?;
        if let Some(x) = ailleurs {
            a.dire(&x.dire())?;
        }
        let doux = fondu && !a.m.reduced;
        APP.with(|x| *x.borrow_mut() = Some(a));
        // Recalcule les bords avec nos règles, ce qui donne aussi la taille.
        SetWindowPos(f, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
        mesurer(f, true, true);
        if doux {
            smooth_compose::glass::fade(&racine, Some(0.0), 1.0, std::time::Duration::from_millis(220), std::time::Duration::ZERO)?;
        }
        let derriere = args.iter().any(|a| a == "--derriere");
        if sans_fenetre {
            // Rien ne s'affiche, et rien n'est à relire de temps en temps.
            SetTimer(Some(f), T_AUTO, 100, None);
        } else if derriere {
            // Pour les essais : sous les autres fenêtres, sans prendre la main.
            SetWindowPos(f, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        } else {
            let _ = ShowWindow(f, SW_SHOW);
        }
        if !sans_fenetre {
            SetTimer(Some(f), T_FICHIERS, 4000, None);
            SetTimer(Some(f), T_BATTERIES, 60_000, None);
            if crate::automatique::principale() || crate::automatique::inscrite() {
                SetTimer(Some(f), T_AUTO, 1000, None);
            }
        }
        if let Some(s) = apres("--secondes").and_then(|s| s.parse::<u32>().ok()) {
            SetTimer(Some(f), T_FIN, s * 1000, None);
        }
        #[cfg(feature = "scenario")]
        crate::scenario::preparer(f, args);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        // Libérer dans l'ordre : ce qui dessine d'abord, la file de Windows ensuite.
        crate::acces::fermer();
        let fin = APP.with(|x| x.borrow_mut().take());
        drop(fin);
        crate::fond::oublier();
        crate::programmes::icones::oublier();
        let _ = cible.Close();
        Ok(())
    }
}

/// Une seule à la fois : la deuxième montre la première.
/// Le même verrou, sans rien montrer. Vrai : aucune fenêtre d'Opti Monor n'est ouverte, et aucune ne s'ouvrira tant que ce programme tourne.
static PLACE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub fn rendre_la_place() {
    let h = PLACE.swap(0, std::sync::atomic::Ordering::AcqRel);
    if h != 0 {
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(windows::Win32::Foundation::HANDLE(h as _)) };
    }
}
pub fn prendre_la_place() -> bool {
    unsafe {
        let Ok(h) = CreateMutexW(None, true, VERROU) else { return false };
        let deja = GetLastError() == ERROR_ALREADY_EXISTS;
        if deja {
            let _ = windows::Win32::Foundation::CloseHandle(h);
        } else {
            PLACE.store(h.0 as isize, std::sync::atomic::Ordering::Release);
        }
        !deja
    }
}
pub fn seule() -> bool {
    unsafe {
        let h = CreateMutexW(None, true, VERROU);
        let deja = GetLastError() == ERROR_ALREADY_EXISTS;
        std::mem::forget(h);
        if deja {
            if let Ok(f) = FindWindowW(CLASSE, None) {
                if IsIconic(f).as_bool() {
                    let _ = ShowWindow(f, SW_RESTORE);
                }
                let _ = SetForegroundWindow(f);
            }
        }
        !deja
    }
}
