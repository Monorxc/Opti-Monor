//! Essai réel sur un bureau invisible. Ne règle que le son muet joué par cet essai ; les autres volumes sont comparés avant et après.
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
use modele::Appareil;
use reel::lire as ouvrir;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn dormir(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
fn memoire(p: HANDLE) -> String {
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let _ = GetProcessMemoryInfo(p, &mut m as *mut _ as _, m.cb);
        let o = |v: usize| v as f64 / 1048576.0;
        format!("Gestionnaire des tâches {:.1} Mo | privée réservée {:.1} Mo | plage de travail {:.1} Mo | objets GDI {}", o(m.PrivateWorkingSetSize), o(m.PrivateUsage), o(m.WorkingSetSize), GetGuiResources(p, GR_GDIOBJECTS))
    }
}
fn temps(p: HANDLE) -> f64 {
    let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let _ = unsafe { GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u) };
    let s = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
    s(k) + s(u)
}
fn tout(a: &[Appareil], sauf: &str) -> Vec<(String, i32, bool)> {
    a.iter().flat_map(|x| std::iter::once((x.nom.clone(), x.vol, x.muet)).chain(x.apps.iter().filter(|y| y.cle != sauf).map(|y| (y.nom.clone(), y.vol, y.muet)))).map(|(n, v, m)| (n, (v * 1000.0).round() as i32, m)).collect()
}

fn main() {
    let exe = std::env::args().nth(1).expect("chemin de Melangeur.exe");
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let son = audio::Son::new().unwrap();
        // Un bureau par essai : deux essais peuvent tourner ensemble.
        let bureau_nom = format!("MelangeurEssai{}", std::process::id());
        let bureau = CreateDesktopW(&HSTRING::from(&bureau_nom), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
        SetThreadDesktop(bureau).unwrap();
        let mut nom: Vec<u16> = bureau_nom.encode_utf16().chain([0]).collect();
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(nom.as_mut_ptr()), ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        CreateProcessW(&HSTRING::from(exe), None, None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &si, &mut pi).unwrap();
        let p = pi.hProcess;
        dormir(1200);
        let f = FindWindowW(w!("Monorxc.Melangeur"), None).expect("fenêtre introuvable");
        println!("lancé               : {}", memoire(p));
        dormir(1500);
        println!("au repos            : {}", memoire(p));
        let t = temps(p);
        dormir(3000);
        println!("au repos, processeur : {:.2} % d'un coeur", (temps(p) - t) / 3.0 * 100.0);

        let dire = |m: u32, w: usize, l: isize| PostMessageW(Some(f), m, WPARAM(w), LPARAM(l)).unwrap();
        let bascule = || dire(WM_APP + 1, 0, WM_USER as isize);
        bascule();
        dormir(600);
        assert!(IsWindowVisible(f).as_bool(), "le panneau ne s'ouvre pas");
        println!("ouvert              : {}", memoire(p));

        let ou = |pid: u32| SendMessageW(f, WM_APP + 9, Some(WPARAM(pid as usize)), None).0 as i32;
        let pid = std::process::id();
        let mut r = RECT::default();
        GetWindowRect(f, &mut r).unwrap();
        let avant_h = r.bottom - r.top;
        // Un flux ouvert mais muet ne se montre pas. Dès qu'il en sort quelque chose, sa ligne arrive toute seule.
        let (muet, son_faible) = (reel::wav(0.0), reel::wav(reel::INAUDIBLE));
        PlaySoundW(PCWSTR(muet.as_ptr() as _), None, SND_MEMORY | SND_LOOP | SND_ASYNC).unwrap();
        dormir(1800);
        println!("flux ouvert mais muet : {}", if ou(pid) < 0 { "pas montré OK" } else { "ÉCHEC" });
        PlaySoundW(PCWSTR(son_faible.as_ptr() as _), None, SND_MEMORY | SND_LOOP | SND_ASYNC).unwrap();
        dormir(1800);
        GetWindowRect(f, &mut r).unwrap();
        println!("il sonne            : hauteur {} -> {} : {}", avant_h, r.bottom - r.top, if r.bottom - r.top > avant_h && ou(pid) > 0 { "OK" } else { "ÉCHEC" });

        let moi = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        let routes = audio::Routes::new();
        let depart = ouvrir(&son);
        // L'essai se lance sur un écran à 100 %.
        let ech = GetDpiForWindow(f) as f32 / 96.0;
        let y = ou(pid);
        let lp = |x: f32| ((y as isize) << 16) | ((x * ech) as isize & 0xFFFF);
        let voir = |quoi: &str, vol: f32, muet: bool| {
            dormir(250);
            let a = ouvrir(&son);
            let x = a.iter().flat_map(|x| &x.apps).find(|x| x.cle == moi).unwrap();
            let ok = (x.vol - vol).abs() < 0.011 && x.muet == muet;
            println!("{quoi:<20} : {:.0} %{} {}", x.vol * 100.0, if x.muet { " coupé" } else { "" }, if ok { "OK" } else { "ÉCHEC" });
        };
        let x_de = |v: f32| 62.0 + v * (372.0 - 66.0 - 62.0);
        dire(WM_LBUTTONDOWN, 1, lp(x_de(0.5)));
        dire(WM_MOUSEMOVE, 1, lp(x_de(0.3)));
        dire(WM_LBUTTONUP, 0, lp(x_de(0.3)));
        voir("glisser à 30 %", 0.3, false);
        dire(WM_LBUTTONDOWN, 1, lp(30.0));
        dire(WM_LBUTTONUP, 0, lp(30.0));
        voir("couper", 0.3, true);
        dire(WM_LBUTTONDOWN, 1, lp(x_de(0.6)));
        dire(WM_LBUTTONUP, 0, lp(x_de(0.6)));
        voir("régler rend le son", 0.6, false);
        let mut pt = POINT { x: (100.0 * ech) as i32, y };
        let _ = windows::Win32::Graphics::Gdi::ClientToScreen(f, &mut pt);
        for _ in 0..3 {
            dire(WM_MOUSEWHEEL, (120i32 << 16) as usize, ((pt.y as isize) << 16) | (pt.x as isize & 0xFFFF));
        }
        voir("molette, 3 crans", 0.66, false);
        dire(WM_LBUTTONDOWN, 1, lp(x_de(1.0)));
        dire(WM_LBUTTONUP, 0, lp(x_de(1.0)));
        voir("remis à 100 %", 1.0, false);
        // Le bouton de sortie : son menu se pilote au clavier. Ne change que la sortie de cet essai.
        let autres = |a: &[Appareil]| -> Vec<_> { a.iter().flat_map(|x| x.apps.iter().filter(|y| y.cle != moi)).flat_map(|y| y.pids.iter().map(|p| (*p, routes.lire(*p, false), routes.lire(*p, true)))).collect() };
        let routes_avant = autres(&depart);
        let (sorties, micros) = (son.noms(false), son.noms(true));
        let bouton = lp(374.0);
        // Lignes : par défaut, chaque sortie, par défaut, chaque micro. Le clavier passe aussi par les titres grisés.
        let choisir = |touches: usize| {
            dire(WM_LBUTTONDOWN, 1, bouton);
            dormir(400);
            let vu = FindWindowW(w!("#32768"), None).is_ok();
            for t in std::iter::repeat_n(0x28usize, touches).chain([0x0D]) {
                dire(WM_KEYDOWN, t, 0);
                dormir(40);
            }
            dormir(400);
            vu
        };
        let dit = |quoi: &str, ok: bool| println!("{quoi:<20} : {}", if ok { "OK" } else { "ÉCHEC" });
        // Un clic ouvre le menu, un deuxième le referme, un troisième le rouvre.
        let clic = || {
            dire(WM_LBUTTONDOWN, 1, bouton);
            dire(WM_LBUTTONUP, 0, bouton);
            dormir(600);
            FindWindowW(w!("#32768"), None).is_ok_and(|m| IsWindowVisible(m).as_bool())
        };
        let vus = [clic(), clic(), clic(), clic()];
        dit(&format!("clics {vus:?}"), vus == [true, false, true, false]);
        if vus[3] {
            dire(WM_KEYDOWN, 0x1B, 0);
            dormir(300);
        }
        dit("au départ, défaut", routes.lire(pid, false).is_none() && routes.lire(pid, true).is_none());
        for n in 1..=(4 + sorties.len() + micros.len()) {
            let vu = choisir(n);
            println!("  {n} bas : menu={vu} sortie={:?} micro={:?}", routes.lire(pid, false).and_then(|c| sorties.iter().position(|x| x.0.eq_ignore_ascii_case(&c))), routes.lire(pid, true).and_then(|c| micros.iter().position(|x| x.0.eq_ignore_ascii_case(&c))));
        }
        choisir(2);
        choisir(3 + sorties.len() + 1);
        dit("« Par défaut »", routes.lire(pid, false).is_none() && routes.lire(pid, true).is_none());
        routes.ecrire(&[pid], false, None);
        routes.ecrire(&[pid], true, None);
        dit("autres applications", autres(&ouvrir(&son)) == routes_avant);
        let fin = ouvrir(&son);
        let (a, b) = (tout(&depart, &moi), tout(&fin, &moi));
        println!("autres volumes      : {}", if a == b { "inchangés OK".into() } else { format!("CHANGÉS {a:?} {b:?}") });

        let (t, d) = (temps(p), Instant::now());
        dormir(4000);
        println!("ouvert, processeur  : {:.1} % d'un coeur", (temps(p) - t) / d.elapsed().as_secs_f64() * 100.0);
        println!("ouvert, longtemps   : {}", memoire(p));
        dire(WM_LBUTTONDOWN, 1, ((ou(u32::MAX) as isize) << 16) | 200);
        dormir(1500);
        println!("« Tout afficher »   : {}", memoire(p));
        bascule();
        dormir(2200);
        println!("fermé               : {}", memoire(p));
        for _ in 0..25 {
            bascule();
            dormir(150);
            bascule();
            dormir(350);
        }
        dormir(2000);
        println!("après 25 ouvertures : {} visible={}", memoire(p), IsWindowVisible(f).as_bool());
        let _ = PlaySoundW(None, None, SND_FLAGS(0));
        dire(WM_CLOSE, 0, 0);
        println!("quitter             : {}", if WaitForSingleObject(p, 2000) == WAIT_OBJECT_0 { "OK" } else { "ÉCHEC" });
    }
}
