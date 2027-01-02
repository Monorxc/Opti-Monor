//! Fausse barre de Windows, fausses fenêtres et faux programme à icônes, pour essayer la barre sans toucher à rien de vrai.
//! Refuse de s'ouvrir sur le bureau de la personne : seulement sur un bureau à part.
//!
//!   faux-bureau --barres --journal o.txt [--fenetres 8] [--relance] [--auto 1]
//!   faux-bureau --barres --annonce 1500   un Explorateur qui revient : ses barres se montrent, il ne l'annonce que plus tard
//!   faux-bureau --appli 3 --journal o.txt [--sourde 1]      n'entend pas la première fois qu'on lui demande ses icônes
#![windows_subsystem = "windows"]
use std::cell::RefCell;
use std::io::Write;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Comme si l'Explorateur redémarrait.
const RENAITRE: u32 = WM_APP + 100;
/// Comme si l'Explorateur remontrait sa barre tout seul.
const REMONTRER: u32 = WM_APP + 101;
/// L'application remet ses icônes ou en change une.
const CHANGER: u32 = WM_APP + 102;
/// L'Explorateur ne répond plus à personne pendant ce nombre de millisecondes.
const FIGER: u32 = WM_APP + 103;
/// La prochaine fois qu'il renaît, les barres des autres écrans arrivent ce nombre de millisecondes après la première.
const RETARDER: u32 = WM_APP + 104;
/// Il refuse toute place réservée (1), ou les accepte de nouveau (0).
const REFUSER: u32 = WM_APP + 105;
const RAPPEL: u32 = WM_APP + 7;
const HAUTEUR: i32 = 48;

#[derive(Default)]
struct Etat {
    journal: String,
    barres: Vec<isize>,
    places: Vec<(isize, u32, RECT)>,
    icones: Vec<(u32, u32)>,
    auto: isize,
    nees: u32,
    retard: u32,
    refuse: bool,
    applis: u32,
    sourde: u32,
}
thread_local! { static E: RefCell<Etat> = RefCell::default(); }

fn dire(t: &str) {
    E.with(|e| {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&e.borrow().journal) {
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() % 1_000_000);
            let _ = writeln!(f, "{t} @{ms}");
        }
    });
}
fn ecrans() -> Vec<(RECT, bool)> {
    unsafe extern "system" fn un(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        (*(l.0 as *mut Vec<(RECT, bool)>)).push((i.rcMonitor, i.dwFlags & 1 == 1));
        true.into()
    }
    let mut v = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(un), LPARAM(&mut v as *mut _ as isize)) };
    v
}
fn fenetre(classe: PCWSTR, titre: &str, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE, r: RECT) -> HWND {
    unsafe { CreateWindowExW(ex, classe, &HSTRING::from(titre), style, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, None, None) }.unwrap_or_default()
}
/// `quoi` : 0 pour toutes, 1 pour la barre principale, 2 pour les autres.
fn naitre(quoi: u32) {
    let mut v = vec![];
    for (r, premier) in ecrans() {
        if quoi == if premier { 2 } else { 1 } {
            continue;
        }
        let f = fenetre(if premier { w!("Shell_TrayWnd") } else { w!("Shell_SecondaryTrayWnd") }, "", WS_POPUP | WS_VISIBLE, WS_EX_TOOLWINDOW, RECT { top: r.bottom - HAUTEUR, ..r });
        v.push(f.0 as isize);
    }
    E.with(|e| {
        let mut e = e.borrow_mut();
        if quoi == 2 {
            return e.barres.extend(v);
        }
        e.barres = v;
        e.places.clear();
        e.icones.clear();
        e.nees += 1;
    });
}

/// Ce que les programmes demandent à la barre de Windows : une place au bord de l'écran, ou une icône près de l'heure.
unsafe fn demande(c: &COPYDATASTRUCT) -> isize {
    let o = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
    let n = |a: usize| o.get(a..a + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    match c.dwData {
        0 => {
            // Taille, fenêtre, rappel, bord, place, valeur ; puis la demande, une mémoire partagée et son programme.
            let (f, bord) = (n(4) as isize, n(12));
            let mut r = RECT { left: n(16) as i32, top: n(20) as i32, right: n(24) as i32, bottom: n(28) as i32 };
            let suite = if o.len() >= 64 { 40 } else { 36 };
            let (quoi, pid) = (n(suite), n(suite + 16));
            // Sur 64 bits dans le message : une adresse, si le programme se parle à lui-même.
            let partage = n(suite + 8) as u64 | (n(suite + 12) as u64) << 32;
            let mut retour = 1;
            E.with(|e| {
                let mut e = e.borrow_mut();
                match quoi {
                    ABM_NEW => {
                        let deja = e.places.iter().any(|p| p.0 == f);
                        if deja || e.refuse {
                            retour = 0;
                        } else {
                            e.places.push((f, 9, RECT::default()));
                        }
                    }
                    ABM_REMOVE => e.places.retain(|p| p.0 != f),
                    ABM_QUERYPOS | ABM_SETPOS => {
                        // Comme l'Explorateur : sa propre barre reste au bord, les autres se mettent au-dessus.
                        for (m, _) in ecrans() {
                            if bord == ABE_BOTTOM && r.left >= m.left && r.left < m.right && e.auto == 0 {
                                r.bottom = r.bottom.min(m.bottom - HAUTEUR);
                            }
                        }
                        if e.refuse {
                            retour = 0;
                        } else if quoi == ABM_SETPOS {
                            if let Some(p) = e.places.iter_mut().find(|p| p.0 == f) {
                                (p.1, p.2) = (bord, r);
                            }
                        }
                    }
                    ABM_GETSTATE => retour = e.auto,
                    ABM_SETSTATE => e.auto = n(32) as isize & 1,
                    _ => {}
                }
            });
            if partage != 0 && quoi == ABM_GETTASKBARPOS {
                let p = SHLockShared(HANDLE(partage as usize as _), pid) as *mut u8;
                if p.is_null() {
                    dire(&format!("pas de reponse possible : {} octets, partage {partage:x} de {pid}, moi {} : {}", o.len(), std::process::id(), Error::from_thread()));
                } else {
                    let (m, _) = ecrans().into_iter().find(|e| e.1).unwrap_or_default();
                    *(p.add(12) as *mut u32) = ABE_BOTTOM;
                    *(p.add(16) as *mut RECT) = RECT { top: m.bottom - HAUTEUR, ..m };
                    let _ = SHUnlockShared(p as _);
                }
            }
            if partage != 0 && (quoi == ABM_QUERYPOS || quoi == ABM_SETPOS) {
                let p = SHLockShared(HANDLE(partage as usize as _), pid) as *mut u8;
                if p.is_null() {
                    dire(&format!("pas de reponse possible : partage {partage:x} de {pid}, moi {}", std::process::id()));
                } else {
                    *(p.add(16) as *mut RECT) = r;
                    let _ = SHUnlockShared(p as _);
                }
            }
            dire(&format!("place {} fenetre {f:x} bord {bord} {},{},{},{} -> {retour}", nom(quoi), r.left, r.top, r.right, r.bottom));
            retour
        }
        1 => {
            let (quoi, f, id) = (n(4), n(12), n(16));
            let retour = E.with(|e| {
                let mut e = e.borrow_mut();
                let deja = e.icones.contains(&(f, id));
                match quoi {
                    0 if !deja => e.icones.push((f, id)),
                    0 => return 0,
                    2 => e.icones.retain(|x| *x != (f, id)),
                    _ => {}
                }
                1
            });
            dire(&format!("icone {quoi} fenetre {f:x} numero {id} -> {retour}"));
            retour
        }
        x => {
            dire(&format!("autre demande {x}"));
            0
        }
    }
}
fn nom(q: u32) -> &'static str {
    match q {
        ABM_NEW => "nouvelle",
        ABM_REMOVE => "retiree",
        ABM_QUERYPOS => "question",
        ABM_SETPOS => "prise",
        ABM_GETSTATE => "etat",
        ABM_SETSTATE => "changer-etat",
        ABM_ACTIVATE => "devant",
        ABM_WINDOWPOSCHANGED => "bougee",
        ABM_GETTASKBARPOS => "ou",
        _ => "autre",
    }
}

extern "system" fn barre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COPYDATA => return LRESULT(demande(&*(l.0 as *const COPYDATASTRUCT))),
            WM_SHOWWINDOW => dire(&format!("barre {:x} {}", f.0 as isize, if w.0 != 0 { "montree" } else { "cachee" })),
            RENAITRE => {
                let v = E.with(|e| std::mem::take(&mut e.borrow_mut().barres));
                v.into_iter().for_each(|f| drop(DestroyWindow(HWND(f as _))));
                let retard = E.with(|e| std::mem::take(&mut e.borrow_mut().retard));
                naitre((retard > 0) as u32);
                if retard > 0 {
                    SetTimer(Some(HWND(E.with(|e| e.borrow().barres[0]) as _)), 1, retard, None);
                }
                dire("explorateur relance");
                let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
            }
            WM_TIMER => {
                let _ = KillTimer(Some(f), 1);
                naitre(2);
                dire("les autres barres arrivent");
            }
            FIGER => {
                dire("explorateur fige");
                std::thread::sleep(std::time::Duration::from_millis(w.0 as u64));
                dire("explorateur repart");
            }
            RETARDER => E.with(|e| e.borrow_mut().retard = w.0 as u32),
            REFUSER => E.with(|e| e.borrow_mut().refuse = w.0 != 0),
            REMONTRER => {
                let v = E.with(|e| e.borrow().barres.clone());
                v.into_iter().for_each(|f| {
                    let _ = ShowWindow(HWND(f as _), SW_SHOWNA);
                });
                dire("explorateur remontre");
            }
            _ => {}
        }
        DefWindowProcW(f, m, w, l)
    }
}

unsafe extern "system" fn annoncer(_: HWND, _: u32, n: usize, _: u32) {
    let _ = KillTimer(None, n);
    dire("explorateur relance");
    let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
}
fn notifier(f: HWND, quoi: NOTIFY_ICON_MESSAGE, n: u32, texte: &str) -> bool {
    unsafe {
        let i = [IDI_INFORMATION, IDI_WARNING, IDI_ERROR, IDI_SHIELD][n as usize % 4];
        let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: f, uID: n, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: RAPPEL, hIcon: LoadIconW(None, i).unwrap_or_default(), ..Default::default() };
        texte.encode_utf16().take(127).enumerate().for_each(|(k, c)| d.szTip[k] = c);
        let ok = Shell_NotifyIconW(quoi, &d).as_bool();
        // La deuxième icône parle la version récente du protocole.
        if quoi == NIM_ADD && n == 1 {
            d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
        ok
    }
}
extern "system" fn appli(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let nombre = E.with(|e| e.borrow().applis);
    if m == unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) } {
        let sourde = E.with(|e| std::mem::replace(&mut e.borrow_mut().sourde, 0));
        if sourde > 0 {
            E.with(|e| e.borrow_mut().sourde = sourde - 1);
            dire("sourde");
            return LRESULT(0);
        }
        for n in 0..nombre {
            dire(&format!("remise {n} {}", notifier(f, NIM_ADD, n, &format!("Essai {n}"))));
        }
        return LRESULT(0);
    }
    match m {
        RAPPEL => dire(&format!("rappel w {:x} l {:x}", w.0, l.0)),
        CHANGER if w.0 == 9 => drop(notifier(f, NIM_DELETE, 0, "")),
        CHANGER => drop(notifier(f, NIM_MODIFY, w.0 as u32, "Essai changé")),
        _ => {}
    }
    unsafe { DefWindowProcW(f, m, w, l) }
}
extern "system" fn simple(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(f, m, w, l) }
}

/// De vraies applications installées, pour de vraies icônes.
const QUI: [&str; 10] = ["Microsoft.Windows.Explorer", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Microsoft.Paint_8wekyb3d8bbwe!App", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Microsoft.WindowsStore_8wekyb3d8bbwe!App", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App", "MSEdge", "Microsoft.ScreenSketch_8wekyb3d8bbwe!App"];

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let apres = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // Une fausse « Shell_TrayWnd » sur le vrai bureau gênerait tous les programmes : jamais.
        let mut t = [0u16; 128];
        let ok = GetThreadDesktop(GetCurrentThreadId()).and_then(|d| GetUserObjectInformationW(HANDLE(d.0), UOI_NAME, Some(t.as_mut_ptr() as _), 256, None));
        let bureau = String::from_utf16_lossy(&t).trim_end_matches('\0').to_string();
        if ok.is_err() || bureau.eq_ignore_ascii_case("Default") || bureau.eq_ignore_ascii_case("Winlogon") {
            return;
        }
        E.with(|e| e.borrow_mut().journal = apres("--journal").unwrap_or("faux-bureau.txt".into()));
        for (n, p) in [(w!("Shell_TrayWnd"), barre as WNDPROC_), (w!("Shell_SecondaryTrayWnd"), barre), (w!("OptiMonor.FausseAppli"), appli), (w!("OptiMonor.FausseFenetre"), simple)] {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), lpszClassName: n, hbrBackground: GetSysColorBrush(COLOR_WINDOW), ..Default::default() });
        }
        if a.iter().any(|x| x == "--barres") {
            E.with(|e| e.borrow_mut().auto = apres("--auto").and_then(|a| a.parse().ok()).unwrap_or(0));
            naitre(0);
            if let Some(ms) = apres("--annonce").and_then(|n| n.parse().ok()) {
                SetTimer(None, 0, ms, Some(annoncer));
            }
            if a.iter().any(|x| x == "--relance") {
                dire("explorateur relance");
                let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
            }
        }
        for n in 0..apres("--fenetres").and_then(|n| n.parse().ok()).unwrap_or(0usize) {
            let x = 100 + 60 * n as i32;
            let f = fenetre(w!("OptiMonor.FausseFenetre"), &format!("Fenêtre d'essai {n}"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, WINDOW_EX_STYLE(0), RECT { left: x, top: 80 + 30 * n as i32, right: x + 900, bottom: 700 + 30 * n as i32 });
            if let Ok(s) = SHGetPropertyStoreForWindow::<IPropertyStore>(f) {
                let _ = s.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(QUI[n % QUI.len()]));
            }
        }
        if let Some(n) = apres("--appli").and_then(|n| n.parse::<u32>().ok()) {
            E.with(|e| e.borrow_mut().applis = n);
            let sourde = apres("--sourde").and_then(|n| n.parse().ok()).unwrap_or(0);
            let f = fenetre(w!("OptiMonor.FausseAppli"), "Fausse appli", WS_POPUP, WS_EX_TOOLWINDOW, RECT::default());
            for i in 0..n {
                dire(&format!("pose {i} {}", notifier(f, NIM_ADD, i, &format!("Essai {i}"))));
            }
            E.with(|e| e.borrow_mut().sourde = sourde);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
#[allow(non_camel_case_types)]
type WNDPROC_ = extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;
