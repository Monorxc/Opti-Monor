//! Le mélangeur devant dix fausses sorties dont neuf muettes, sur un bureau invisible : le PC d'une personne qui a SteelSeries Sonar.
//! Rien de ce qu'il règle n'existe. `banc` : fluidité à la souris. `essai` : ce qui s'affiche. `--photo x.bmp [--tout] [--clair]` : une image.
#![allow(dead_code)]
#[path = "../src/audio.rs"]
mod audio;
#[path = "faux/banc.rs"]
mod banc;
#[path = "faux/mod.rs"]
mod faux;
#[path = "../src/fenetre.rs"]
mod fenetre;
#[path = "../src/fil.rs"]
mod fil;
#[path = "../src/langue.rs"]
mod langue;
#[path = "../src/modele.rs"]
mod modele;
#[path = "../src/panneau.rs"]
mod panneau;
#[path = "../src/toile.rs"]
mod toile;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const M_OU: u32 = WM_APP + 9;

fn dormir(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
fn fenetre_melangeur() -> HWND {
    loop {
        if let Ok(f) = unsafe { FindWindowW(w!("Monorxc.Melangeur"), None) } {
            let mut n = 0;
            unsafe { GetWindowThreadProcessId(f, Some(&mut n)) };
            assert_eq!(n, std::process::id(), "ce mélangeur n'est pas celui de l'essai");
            return f;
        }
        dormir(20);
    }
}
struct Pilote(HWND);
impl Pilote {
    fn dire(&self, m: u32, w: usize, l: isize) {
        unsafe { PostMessageW(Some(self.0), m, WPARAM(w), LPARAM(l)).unwrap() }
    }
    fn basculer(&self) {
        self.dire(WM_APP + 1, 0, WM_USER as isize);
    }
    /// La hauteur de la ligne d'un programme dans la fenêtre ; rien si elle n'est pas montrée.
    fn ou(&self, pid: u32) -> Option<i32> {
        let y = unsafe { SendMessageW(self.0, M_OU, Some(WPARAM(pid as usize)), None) }.0 as i32;
        (y >= 0).then_some(y)
    }
    fn haut(&self) -> RECT {
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.0, &mut r).unwrap() };
        r
    }
    fn souris(&self, m: u32, w: usize, x: i32, y: i32) {
        self.dire(m, w, ((y as isize) << 16) | (x as isize & 0xFFFF));
    }
    fn vus(&self) -> Vec<&'static str> {
        ["Claude", "Discord", "Spotify", "SteelSeriesSonar", "wallpaper64", "Steam"].into_iter().filter(|n| self.ou(numero(n)).is_some()).collect()
    }
}
fn numero(nom: &str) -> u32 {
    faux::sorties().iter().find_map(|s| s.programmes.lock().unwrap().iter().find(|p| p.nom == nom).map(|p| p.pid)).unwrap()
}
fn jouer(s: usize, nom: &str, j: faux::Jeu) {
    *faux::trouver(s, nom).jeu.lock().unwrap() = j;
}

fn banc(p: Pilote) {
    dormir(500);
    p.basculer();
    dormir(1500);
    let r = p.haut();
    println!("panneau de {} par {}", r.right - r.left, r.bottom - r.top);
    banc::memoire("ouvert");
    let serie = || {
        for (cas, lent, us) in [("aucun appareil lent", u32::MAX, 0u64), ("un autre appareil lent (5 ms par appel)", 4, 5000), ("l'appareil réglé est lent (5 ms par appel)", 0, 5000)] {
            println!("{cas}");
            faux::LENT.store(lent, SeqCst);
            faux::LENTEUR.store(us, SeqCst);
            dormir(500);
            let (y, g) = (p.ou(numero("Spotify")).unwrap(), p.ou(0).unwrap());
            for hz in [125, 1000, 8000] {
                banc::glisser("Spotify", p.0, y, 70, 300, hz, || *faux::trouver(0, "Spotify").volume.lock().unwrap());
            }
            banc::glisser("volume général", p.0, g, 70, 300, 1000, || *faux::sorties()[0].volume.lock().unwrap());
        }
        faux::LENT.store(u32::MAX, SeqCst);
    };
    serie();
    p.ou(u32::MAX).map(|y| p.souris(WM_LBUTTONDOWN, 1, 200, y));
    dormir(1500);
    let r = p.haut();
    println!("\n« Tout afficher » : panneau de {} par {}", r.right - r.left, r.bottom - r.top);
    banc::memoire("ouvert");
    serie();
}

fn essai(p: Pilote) {
    use faux::Jeu::*;
    let dit = |quoi: &str, ok: bool, vu: String| println!("{quoi:<58} : {} {vu}", if ok { "OK   " } else { "ÉCHEC" });
    let voir = |quoi: &str, attendu: &[&str]| {
        let v = p.vus();
        dit(quoi, v == attendu, format!("{v:?}"));
    };
    dormir(400);
    // Discord est entre deux phrases au moment d'ouvrir : le flux est ouvert, rien ne sort.
    jouer(0, "Discord", Silence);
    p.basculer();
    dormir(500);
    voir("à l'ouverture, Discord se tait", &["Spotify"]);
    let ecran = |n: &str| p.ou(numero(n)).map(|y| p.haut().top + y);
    let avant = ecran("Spotify");
    jouer(0, "Discord", Musique);
    dormir(400);
    voir("Discord parle : sa ligne arrive", &["Discord", "Spotify"]);
    dit("la ligne de Spotify n'a pas bougé à l'écran", ecran("Spotify") == avant, format!("{avant:?} puis {:?}", ecran("Spotify")));
    jouer(0, "Discord", Silence);
    jouer(0, "Spotify", Rien);
    dormir(1500);
    voir("Discord se tait, Spotify en pause : rien ne part", &["Discord", "Spotify"]);
    jouer(0, "Spotify", Musique);

    // Un programme arrive pendant qu'on tient un bouton.
    let y = p.ou(numero("Spotify")).unwrap();
    p.souris(WM_LBUTTONDOWN, 1, 200, y);
    jouer(0, "Claude", Musique);
    for k in 0..30 {
        p.souris(WM_MOUSEMOVE, 1, 200 + k, y);
        dormir(20);
    }
    voir("Claude sonne pendant qu'on tient Spotify : il attend", &["Discord", "Spotify"]);
    p.souris(WM_LBUTTONUP, 0, 229, y);
    dormir(1500);
    voir("la souris lâche et se calme : il arrive", &["Claude", "Discord", "Spotify"]);
    dit("Spotify n'a toujours pas bougé à l'écran", ecran("Spotify") == avant, String::new());
    jouer(0, "Claude", Rien);

    // Le même programme sur deux sorties réglées pareil : une ligne, qui règle les deux.
    jouer(4, "Spotify", Musique);
    let v = |s: usize| *faux::trouver(s, "Spotify").volume.lock().unwrap();
    *faux::trouver(4, "Spotify").volume.lock().unwrap() = v(0);
    dormir(1300);
    let h = p.haut();
    p.souris(WM_LBUTTONDOWN, 1, 123, p.ou(numero("Spotify")).unwrap());
    p.souris(WM_LBUTTONUP, 0, 123, y);
    dormir(300);
    dit("Spotify sur deux sorties : un geste règle les deux", (v(0) - 0.25).abs() < 0.01 && v(0) == v(4), format!("{:.3} et {:.3}", v(0), v(4)));
    dit("sans ligne de plus", p.haut().bottom - p.haut().top == h.bottom - h.top, String::new());
    dit("le Discord muet de l'autre sortie n'est pas touché", *faux::trouver(4, "Discord").volume.lock().unwrap() == 1.0, String::new());

    // Coupé d'ici, mis en pause, panneau refermé : on doit le retrouver.
    p.souris(WM_LBUTTONDOWN, 1, 34, p.ou(numero("Claude")).unwrap());
    p.souris(WM_LBUTTONUP, 0, 34, y);
    dormir(200);
    dit("couper Claude", *faux::trouver(0, "Claude").muet.lock().unwrap(), String::new());
    p.basculer();
    dormir(300);
    let calme = faux::APPELS.load(SeqCst);
    dormir(3000);
    dit("refermé, plus un seul appel au son", faux::APPELS.load(SeqCst) == calme, format!("{} en 3 s", faux::APPELS.load(SeqCst) - calme));
    jouer(4, "Spotify", Rien);
    p.basculer();
    dormir(400);
    voir("rouvert : Claude coupé, Discord en appel, Spotify", &["Claude", "Discord", "Spotify"]);

    // Tout afficher, et retour.
    let h = p.haut();
    p.souris(WM_LBUTTONDOWN, 1, 200, p.ou(u32::MAX).unwrap());
    p.souris(WM_LBUTTONUP, 0, 200, 0);
    dormir(800);
    let g = p.haut();
    voir("« Tout afficher »", &["Claude", "Discord", "Spotify", "SteelSeriesSonar", "wallpaper64", "Steam"]);
    let (_, zone) = ((), unsafe {
        let mut z = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut z as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).unwrap();
        z
    });
    dit("le panneau tient dans l'écran", g.top >= zone.top && g.bottom <= zone.bottom && g.bottom - g.top > h.bottom - h.top, format!("{} à {} dans {} à {}", g.top, g.bottom, zone.top, zone.bottom));
    p.souris(WM_LBUTTONDOWN, 1, 200, p.ou(u32::MAX).unwrap());
    p.souris(WM_LBUTTONUP, 0, 200, 0);
    dormir(500);
    voir("retour à ce qui joue", &["Claude", "Discord", "Spotify"]);

    // Le dernier réglage part même si on ferme aussitôt, sur un appareil lent.
    faux::LENT.store(0, SeqCst);
    faux::LENTEUR.store(20_000, SeqCst);
    let y = p.ou(numero("Spotify")).unwrap();
    p.souris(WM_LBUTTONDOWN, 1, 100, y);
    for x in 100..=184 {
        p.souris(WM_MOUSEMOVE, 1, x, y);
    }
    p.souris(WM_LBUTTONUP, 0, 184, y);
    p.dire(WM_CLOSE, 0, 0);
    dormir(1500);
    dit("fermé juste après un geste, appareil lent : dernière valeur", (v(0) - 0.5).abs() < 0.006, format!("{:.3}", v(0)));
}

fn main() {
    let ordre = std::env::args().nth(1).unwrap_or_default();
    if ordre == "--photo" {
        faux::FIGE.store(1, SeqCst);
    } else {
        let bureau = unsafe {
            let b = CreateDesktopW(&HSTRING::from(format!("MelangeurSimule{}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
            SetThreadDesktop(b).unwrap();
            b.0 as isize
        };
        std::thread::spawn(move || {
            // Un fil neuf naît sur le bureau de la personne : il y trouverait son mélangeur à elle.
            unsafe { SetThreadDesktop(HDESK(bureau as _)).unwrap() };
            let p = Pilote(fenetre_melangeur());
            if ordre == "banc" {
                banc(p);
            } else {
                essai(p);
            }
            std::process::exit(0);
        });
    }
    fenetre::lancer(|| Ok(audio::Son::avec(faux::liste(), faux::chemin)));
    dormir(3000);
}
