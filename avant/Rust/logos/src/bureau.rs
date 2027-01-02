//! Essai du vrai programme sur un bureau invisible, devant une fausse barre des tâches : rien ne bouge sur l'écran, ni dans la vraie barre.
//! `OPTI_ESSAI_EXE` : le programme. `OPTI_ESSAI_DOSSIER` : où ranger les photos des menus.
use crate::base::{large, maintenant, p};
use crate::systeme::attendre;
use crate::win::{self, dedans, h, n, place, visible, Fen};
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::core::{w, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static BARRE: AtomicIsize = AtomicIsize::new(0);
static ICONES: AtomicU32 = AtomicU32::new(0);
unsafe extern "system" fn fausse(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // L'icône de l'horloge arrive par ici.
        WM_COPYDATA => {
            ICONES.fetch_add(1, Relaxed);
            LRESULT(1)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(f, m, w, l),
    }
}
fn classe(nom: &str) {
    let c = large(nom);
    unsafe { RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(fausse), hInstance: GetModuleHandleW(None).unwrap().into(), hbrBackground: CreateSolidBrush(COLORREF(0x1C1C1C)), lpszClassName: p(&c), ..Default::default() }) };
}
fn poser(nom: &str, parent: Option<Fen>, x: i32, y: i32, l: i32, t: i32) -> Fen {
    classe(nom);
    let style = if parent.is_some() { WS_CHILD } else { WS_POPUP } | WS_VISIBLE;
    unsafe { n(CreateWindowExW(WS_EX_TOOLWINDOW, p(&large(nom)), w!(""), style, x, y, l, t, parent.map(h), None, Some(GetModuleHandleW(None).unwrap().into()), None).unwrap()) }
}
fn memoire(programme: HANDLE) -> f64 {
    let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
    unsafe { GetProcessMemoryInfo(programme, &mut m as *mut _ as *mut _, m.cb).unwrap() };
    m.PrivateUsage as f64 / 1048576.0
}
/// Une photo de cette fenêtre, en BMP.
pub fn photo(f: Fen, nom: &str) {
    let Ok(d) = std::env::var("OPTI_ESSAI_DOSSIER") else { return };
    let r = place(f).unwrap();
    let (l, t) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let ecran = GetDC(None);
        let dc = CreateCompatibleDC(Some(ecran));
        let forme = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: l, biHeight: -t, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut points = std::ptr::null_mut();
        let b = CreateDIBSection(Some(ecran), &forme, DIB_RGB_COLORS, &mut points, None, 0).unwrap();
        let avant = SelectObject(dc, b.into());
        const TOUT: u32 = 2;
        let _ = PrintWindow(h(f), dc, PRINT_WINDOW_FLAGS(TOUT));
        let _ = GdiFlush();
        let octets = std::slice::from_raw_parts(points as *const u8, (l * t * 4) as usize);
        let mut s = b"BM".to_vec();
        for x in [54 + octets.len() as u32, 0, 54, 40, l as u32, -t as u32, 1 | 32 << 16, 0, octets.len() as u32, 0, 0, 0, 0] {
            s.extend(x.to_le_bytes());
        }
        s.extend(octets);
        std::fs::write(PathBuf::from(d).join(format!("{nom}.bmp")), s).unwrap();
        SelectObject(dc, avant);
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, ecran);
    }
}
fn seule(classe: &str) -> Option<Fen> {
    dedans(None, 0, classe).filter(|f| visible(*f))
}
fn dire(f: Fen, m: u32, w: usize, l: isize) {
    unsafe { PostMessageW(Some(h(f)), m, WPARAM(w), LPARAM(l)).unwrap() };
}

#[test]
#[ignore]
fn devant_une_fausse_barre() {
    let exe = std::env::var("OPTI_ESSAI_EXE").expect("OPTI_ESSAI_EXE");
    let racine = std::env::temp_dir().join(format!("opti-logos-bureau-{}", std::process::id()));
    let (lanceur, donnees) = (racine.join("Application\\Lanceur"), racine.join("Application\\Donnees"));
    std::fs::create_dir_all(&lanceur).unwrap();
    std::fs::create_dir_all(&donnees).unwrap();
    std::fs::copy(&exe, lanceur.join("Batteries.exe")).unwrap();
    let pas = |min: i64| maintenant() / 1000 - min * 60;
    std::fs::write(donnees.join("batteries.tsv"), format!("Souris d'essai\tsouris\t92\t0\t{0}\tOpti Monor\t.\nCasque d'essai\tcasque\t60\t1\t{0}\tOpti Monor\t.\nManette d'essai\tmanette\t9\t0\t{1}\tOpti Monor\t.\n", pas(0), pas(30))).unwrap();
    let ecrire = |s: &str| std::fs::write(donnees.join("batteries.json"), s).unwrap();
    ecrire(r#"{"Actif":true,"Taille":20,"Raccourcis":true}"#);
    let nom = format!("OptiLogos{}", std::process::id());
    let (nl, reglages) = (large(&nom), donnees.join("batteries.json"));
    unsafe {
        let bureau = CreateDesktopW(p(&nl), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
        let b = bureau.0 as isize;
        let (large_, haut) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        // La fausse barre a son propre fil, comme celle de l'Explorateur.
        let fil = std::thread::spawn(move || {
            SetThreadDesktop(HDESK(b as _)).unwrap();
            let f = poser("Shell_TrayWnd", None, 0, haut - 48, large_, 48);
            poser("TrayNotifyWnd", Some(f), large_ - 300, 0, 300, 48);
            poser("ToggleButton", Some(f), 800, 0, 45, 48);
            for i in 0..3 {
                poser("Taskbar.Bouton", Some(f), 845 + 44 * i, 0, 44, 48);
            }
            BARRE.store(f, Relaxed);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
        });
        SetThreadDesktop(bureau).unwrap();
        assert!(attendre(3000, || BARRE.load(Relaxed) != 0));
        let barre = BARRE.load(Relaxed);
        let mut ici = large(&nom);
        let mut mots = large(&format!("\"{}\" reglages \"{}\" memoire", lanceur.join("Batteries.exe").display(), reglages.display()));
        let depart = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(ici.as_mut_ptr()), ..Default::default() };
        let mut lance = PROCESS_INFORMATION::default();
        CreateProcessW(None, Some(PWSTR(mots.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &depart, &mut lance).unwrap();
        let debut = std::time::Instant::now();
        let essai = std::panic::catch_unwind(|| {
            let logos = || dedans(Some(h(barre)), 0, "OptiMonor.Logos").filter(|f| visible(*f));
            assert!(attendre(5000, || logos().is_some()), "les logos sont là");
            println!("montrés en {} ms", debut.elapsed().as_millis());
            let l = logos().unwrap();
            let e = win::echelle(barre);
            assert_eq!(win::titre(l), "Opti Monor Batteries");
            let (trois, marge) = (3 * (44.0 * e) as i32, (4.0 * e) as i32);
            let ou = |f: Fen| place(f).map(|r| (r.left, r.right - r.left, r.top, r.bottom)).unwrap();
            if e == 1.0 {
                assert_eq!(ou(l), (large_ - 300 - trois - marge, trois, haut - 48, haut), "contre l'horloge");
            }
            assert!(attendre(3000, || ICONES.load(Relaxed) > 0), "l'icône de l'horloge est demandée");

            // Un autre choix, et le signal de l'application.
            let ecoute = n(FindWindowW(None, w!("Opti Monor Batteries Ecoute")).unwrap());
            ecrire(r#"{"Actif":true,"Taille":20,"Raccourcis":true,"Gauche":true}"#);
            dire(ecoute, 0x8001, 0, 0);
            assert!(attendre(1500, || ou(l).0 == 2 * marge), "à gauche : {:?}", ou(l));
            let ecran = crate::cachees::ecran_de(barre);
            ecrire(&serde_json::json!({ "Actif": true, "Taille": 20, "Raccourcis": true, "Places": { ecran: "demarrer" } }).to_string());
            dire(ecoute, 0x8001, 0, 0);
            assert!(attendre(3000, || ou(l).0 == 800 - marge - trois), "contre Démarrer : {:?}", ou(l));

            // Les boutons glissent sans que rien ne prévienne, comme pour une application épinglée : le coup d'œil le voit.
            let boutons: Vec<Fen> = ["ToggleButton", "Taskbar.Bouton"].iter().flat_map(|c| std::iter::successors(dedans(Some(h(barre)), 0, c), |f| dedans(Some(h(barre)), *f, c))).collect();
            assert_eq!(boutons.len(), 4);
            std::thread::sleep(std::time::Duration::from_millis(2500)); // les mesures qui suivent un choix sont finies
            for f in boutons {
                SetWindowPos(h(f), None, ou(f).0 - 40, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
            }
            let bouge = std::time::Instant::now();
            assert!(attendre(5000, || ou(l).0 == 760 - marge - trois), "ils suivent Démarrer : {:?}", ou(l));
            println!("suivi en {} ms", bouge.elapsed().as_millis());
            // Contre l'horloge, dont la zone s'élargit d'une icône.
            ecrire(r#"{"Actif":true,"Taille":20,"Raccourcis":true}"#);
            dire(ecoute, 0x8001, 0, 0);
            let zone = dedans(Some(h(barre)), 0, "TrayNotifyWnd").unwrap();
            SetWindowPos(h(zone), None, large_ - 324, 0, 324, 48, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
            assert!(attendre(5000, || ou(l).0 == large_ - 324 - trois - marge), "ils s'écartent de l'icône : {:?}", ou(l));

            // La barre d'Opti Monor prend la place de celle de Windows : plus de logos, et ce n'est pas une barre où en poser. Puis elle la rend.
            let plateau = poser("Shell_TrayWnd", None, 0, haut - 48, large_, 48);
            SetPropW(h(plateau), w!("OptiMonor.Plateau"), Some(HANDLE(1 as _))).unwrap();
            assert!(win::remplacee() && win::barres() == [barre]);
            assert!(attendre(4000, || logos().is_none()), "ils s'effacent");
            std::thread::sleep(std::time::Duration::from_millis(1500));
            assert!(logos().is_none() && dedans(Some(h(plateau)), 0, "OptiMonor.Logos").is_none());
            RemovePropW(h(plateau), w!("OptiMonor.Plateau")).unwrap();
            DestroyWindow(h(plateau)).unwrap();
            assert!(!win::remplacee() && attendre(4000, || logos().is_some()), "ils reviennent");
            let l = logos().unwrap();
            // Vidée, sans personne pour la rendre : laissée si la barre d'Opti Monor n'a jamais servi ici, remise sinon.
            let vider = || SetWindowRgn(h(barre), Some(CreateRectRgn(0, 0, 0, 0)), true);
            vider();
            assert!(!attendre(11_500, || !win::vide(barre)), "elle n'est pas à nous");
            std::fs::create_dir_all(donnees.join("barre")).unwrap();
            assert!(attendre(12_000, || !win::vide(barre)), "la barre de Windows est remise");

            // Au survol : son nom, juste au-dessus.
            // La vraie souris n'est pas ici : Windows dit tout de suite qu'elle est partie, et l'étiquette se referme. Elle est donc remontrée pour la photo.
            let etiquette = || dedans(None, 0, "OptiMonor.Etiquette");
            dire(l, WM_MOUSEMOVE, 0, 60 | 10 << 16);
            assert!(attendre(1500, || etiquette().is_some()), "le nom au survol");
            let x = etiquette().unwrap();
            assert!(attendre(1500, || !visible(x)), "la souris est partie");
            let _ = ShowWindowAsync(h(x), SW_SHOWNOACTIVATE);
            std::thread::sleep(std::time::Duration::from_millis(200));
            photo(x, "etiquette");
            let _ = ShowWindowAsync(h(x), SW_HIDE);
            let milieu = (ou(x).0 * 2 + ou(x).1) / 2 - ou(l).0;
            assert!((milieu - 66).abs() <= 2 && ou(x).3 <= ou(l).2, "au-dessus du deuxième logo : {milieu}");

            // Clic droit : le menu de la manette, puis celui de l'icône.
            const MENU: &str = "#32768";
            for (quoi, f, m, w, l) in [("manette", l, WM_RBUTTONUP, 0, 110 | 10 << 16), ("icone", ecoute, 0x8003, 1, WM_RBUTTONUP as isize)] {
                dire(f, m, w, l);
                assert!(attendre(6000, || seule(MENU).is_some()), "menu {quoi}");
                std::thread::sleep(std::time::Duration::from_millis(400));
                photo(seule(MENU).unwrap(), &format!("menu-{quoi}"));
                // Pendant qu'il est ouvert, les logos suivent toujours.
                if quoi == "icone" {
                    ecrire(r#"{"Actif":true,"Taille":20,"Raccourcis":true}"#);
                    assert!(attendre(3000, || dedans(Some(h(barre)), 0, "OptiMonor.Logos").map(ou).is_some_and(|x| x.0 > 1000)), "menu ouvert, les logos bougent encore");
                }
                dire(ecoute, WM_CANCELMODE, 0, 0);
                assert!(attendre(2000, || seule(MENU).is_none()), "fermé");
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
            println!("mémoire : {:.1} Mo", memoire(lance.hProcess));

            // Coupés dans l'application, puis tout coupé : il s'arrête de lui-même.
            ecrire(r#"{"Actif":false,"Jeux":true}"#);
            dire(ecoute, 0x8001, 0, 0);
            assert!(attendre(1500, || logos().is_none()), "plus de logos");
            assert_eq!(WaitForSingleObject(lance.hProcess, 300), WAIT_TIMEOUT);
            ecrire(r#"{"Actif":false}"#);
            assert_eq!(WaitForSingleObject(lance.hProcess, 4000), WAIT_OBJECT_0, "il s'arrête");
            let mut code = 9;
            GetExitCodeProcess(lance.hProcess, &mut code).unwrap();
            assert_eq!(code, 0);
        });
        let _ = TerminateProcess(lance.hProcess, 1);
        dire(barre, WM_CLOSE, 0, 0);
        let _ = fil.join();
        let _ = std::fs::remove_dir_all(&racine);
        if let Err(e) = essai {
            std::panic::resume_unwind(e);
        }
    }
}
