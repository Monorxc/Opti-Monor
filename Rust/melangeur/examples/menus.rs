//! Où s'ouvre le menu de sortie de chaque application ? Sur un bureau invisible, panneau posé comme près de l'horloge. Ne choisit rien.
#![allow(dead_code)]
#[path = "../src/langue.rs"]
mod langue;
#[path = "../src/audio.rs"]
mod audio;
#[path = "../src/modele.rs"]
mod modele;
#[path = "faux/reel.rs"]
mod reel;
#[path = "../src/toile.rs"]
mod toile;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn main() {
    let exe = std::env::args().nth(1).expect("chemin de Melangeur.exe");
    let dormir = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // Au moins un programme à montrer, même quand rien d'autre n'est ouvert : cet essai, muet.
        let muet = reel::wav(0.0);
        PlaySoundW(PCWSTR(muet.as_ptr() as _), None, SND_MEMORY | SND_LOOP | SND_ASYNC).unwrap();
        let nom = format!("MelangeurMenus{}", std::process::id());
        let bureau = CreateDesktopW(&HSTRING::from(&nom), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
        SetThreadDesktop(bureau).unwrap();
        let mut nom: Vec<u16> = nom.encode_utf16().chain([0]).collect();
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(nom.as_mut_ptr()), ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        CreateProcessW(&HSTRING::from(exe), None, None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &si, &mut pi).unwrap();
        dormir(1000);
        let f = FindWindowW(w!("Monorxc.Melangeur"), None).expect("fenêtre introuvable");
        let dire = |m: u32, w: usize, l: isize| PostMessageW(Some(f), m, WPARAM(w), LPARAM(l)).unwrap();
        dire(WM_APP + 1, 0, WM_USER as isize);
        dormir(600);
        // Toutes les applications, pas seulement celles qui jouent.
        let ou = |n: u32| SendMessageW(f, WM_APP + 9, Some(WPARAM(n as usize)), None).0;
        dire(WM_LBUTTONDOWN, 1, (ou(u32::MAX) << 16) | 200);
        dormir(1200);
        let (mut i, mut r) = (MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }, RECT::default());
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut i);
        // Le bas du panneau à 12 points de la barre des tâches, à droite.
        GetWindowRect(f, &mut r).unwrap();
        let (l, h) = (r.right - r.left, r.bottom - r.top);
        // Un bureau invisible n'a pas de barre des tâches : on compte ses 40 points.
        let bas = i.rcMonitor.bottom - 40;
        SetWindowPos(f, None, i.rcWork.right - l - 60, bas - 12 - h, l, h, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
        dormir(200);
        GetWindowRect(f, &mut r).unwrap();
        println!("écran {:?}, zone de travail bas {}, panneau {} à {}", i.rcMonitor, i.rcWork.bottom, r.top, r.bottom);
        let son = audio::Son::new().unwrap();
        let ech = GetDpiForWindow(f) as f32 / 96.0;
        let bouton_x = (374.0 * ech) as isize;
        for app in reel::lire(&son).iter().flat_map(|x| &x.apps).filter(|y| !y.systeme) {
            let y = ou(app.pids[0]);
            if y < 0 {
                println!("{:<10} : pas de ligne, ÉCHEC", app.nom);
                continue;
            }
            let b = RECT { left: (358.0 * ech) as i32, top: y as i32 - (16.0 * ech) as i32, ..Default::default() };
            let clic = (y << 16) | bouton_x;
            dire(WM_LBUTTONDOWN, 1, clic);
            dormir(500);
            let mut m = RECT::default();
            if let Ok(w) = FindWindowW(w!("#32768"), None) {
                let _ = GetWindowRect(w, &mut m);
            }
            let bouton = r.top + b.top;
            println!("{:<10} bouton x {} haut {bouton} | menu x {} à {}, y {} à {} (hauteur {}) : {}", app.nom, r.left + b.left, m.left, m.right, m.top, m.bottom, m.bottom - m.top, if m.top >= bouton - 60 { "vers le bas" } else { "vers le HAUT" });
            dire(WM_KEYDOWN, 0x1B, 0);
            dormir(300);
        }
        // La roue dentée : la fenêtre « Son » doit s'ouvrir et le panneau se fermer. On la referme ensuite, et elle seule.
        for tour in 1..=2 {
            if !IsWindowVisible(f).as_bool() {
                dire(WM_APP + 1, 0, WM_USER as isize);
                dormir(500);
            }
            dire(WM_LBUTTONDOWN, 1, (ou(0) << 16) | bouton_x);
            dormir(2000);
            let (mut combien, mut derniere) = (0, HWND::default());
            while let Ok(s) = FindWindowExW(None, Some(derniere).filter(|d| !d.is_invalid()), w!("#32770"), w!("Son")) {
                (combien, derniere) = (combien + 1, s);
            }
            println!("roue dentée, clic {tour} : {combien} fenêtre « Son », panneau visible={}", IsWindowVisible(f).as_bool());
        }
        while let Ok(s) = FindWindowW(w!("#32770"), w!("Son")) {
            let _ = PostMessageW(Some(s), WM_CLOSE, WPARAM(0), LPARAM(0));
            dormir(500);
        }
        let _ = PlaySoundW(None, None, SND_FLAGS(0));
        dire(WM_CLOSE, 0, 0);
        println!("quitter {}", WaitForSingleObject(pi.hProcess, 2000) == WAIT_OBJECT_0);
    }
}
