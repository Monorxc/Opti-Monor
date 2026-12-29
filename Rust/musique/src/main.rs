//! Musique : le lecteur léger d'Opti Monor, pour les fichiers de musique de ce PC.
//! La partie Spotify n'est pas dans les versions livrées : voir `Cargo.toml`.
#![cfg_attr(not(test), windows_subsystem = "windows")]
// Sans Spotify, une partie des messages ne sert pas.
#![cfg_attr(not(feature = "spotify"), allow(dead_code))]
mod appli;
mod catalogue;
mod coffre;
#[cfg(feature = "spotify")]
mod connexion;
mod demo;
mod egaliseur;
mod fenetre;
mod fichiers;
mod file;
mod images;
mod langue;
mod lecteur;
mod obtenir;
mod pages;
mod paroles;
mod photos;
mod prise;
mod reglages;
mod soloist;
mod son;
#[cfg_attr(not(feature = "spotify"), path = "spotify_absent.rs")]
mod spotify;
mod themes;
mod toile;
mod touches;
mod travail;
mod web;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Où ranger ses données, et où est écrite la langue choisie dans Opti Monor.
/// Livré dans `Application\Lanceur` : `Application\Donnees\musique`. Ailleurs : un dossier `musique` à côté du programme.
fn places(exe: &Path) -> (PathBuf, PathBuf) {
    let d = exe.parent().unwrap_or(exe);
    match d.parent().filter(|_| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Lanceur"))) {
        Some(p) => (p.join(r"Donnees\musique"), p.join(r"Donnees\langue.txt")),
        None => (d.join("musique"), d.join(r"musique\langue.txt")),
    }
}
/// Faux : rien à l'écran ne propose Spotify, et rien ne lui parle.
pub const SPOTIFY: bool = cfg!(feature = "spotify");
/// Tenu tant que le programme tourne : un seul à la fois.
const NOM: PCWSTR = w!("Local\\OptiMonorMusique");
/// Déjà ouvert : il revient devant, et joue le fichier demandé.
fn deja_ouvert(fichier: &Option<PathBuf>) -> bool {
    unsafe {
        let fin = Instant::now() + Duration::from_secs(5);
        let f = loop {
            let m = CreateMutexW(None, false, NOM);
            if m.is_err() || GetLastError() != ERROR_ALREADY_EXISTS {
                return false; // gardé jusqu'à la fin du programme
            }
            if let Ok(f) = FindWindowW(fenetre::CLASSE, None) {
                break f;
            }
            // Pas de fenêtre : l'autre s'ouvre encore, ou finit de se fermer. On prend sa place dès qu'il est parti.
            let _ = CloseHandle(m.unwrap_or_default());
            if Instant::now() > fin {
                return true;
            }
            std::thread::sleep(Duration::from_millis(40));
        };
        if IsIconic(f).as_bool() {
            let _ = ShowWindow(f, SW_RESTORE);
        }
        let _ = SetForegroundWindow(f);
        if let Some(p) = fichier {
            let u: Vec<u16> = p.to_string_lossy().encode_utf16().collect();
            let c = COPYDATASTRUCT { dwData: 1, cbData: u.len() as u32 * 2, lpData: u.as_ptr() as _ };
            SendMessageW(f, WM_COPYDATA, None, Some(LPARAM(&c as *const _ as isize)));
        }
        true
    }
}
/// Ferme proprement celui qui est ouvert. 0 : fermé, ou il n'y en avait pas. 1 : toujours là après cinq secondes.
fn quitter() -> i32 {
    let fin = Instant::now() + Duration::from_secs(5);
    unsafe {
        while let Ok(f) = FindWindowW(fenetre::CLASSE, None) {
            let mut n = 0;
            GetWindowThreadProcessId(f, Some(&mut n));
            let _ = PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0));
            let reste = fin.saturating_duration_since(Instant::now()).as_millis() as u32;
            // La fenêtre part avant le programme : c'est lui qu'on attend.
            if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, n) {
                let r = WaitForSingleObject(p, reste);
                let _ = CloseHandle(p);
                if r != WAIT_OBJECT_0 {
                    return 1;
                }
            } else if reste == 0 {
                return 1;
            } else {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        // Fermé juste avant par la personne : la fenêtre n'est plus là, le programme finit encore.
        while let Ok(m) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, NOM) {
            let _ = CloseHandle(m);
            if Instant::now() > fin {
                return 1;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    0
}
fn main() {
    // Le lecteur de Spotify ouvre son propre atelier : un seul ouvrier lui suffit. Posé avant tout autre fil.
    std::env::set_var("TOKIO_WORKER_THREADS", "1");
    let (donnees, choix_langue) = places(&std::env::current_exe().unwrap_or_default());
    let (mut d, mut langue, mut photos) = (fenetre::Depart { donnees, ..Default::default() }, None, None);
    let mut mots = std::env::args_os().skip(1);
    while let Some(m) = mots.next() {
        match m.to_str().unwrap_or("") {
            "--quitter" => std::process::exit(quitter()),
            "--demo" => d.demo = true,
            "--sans-touches" => d.sans_touches = true,
            "--donnees" => d.donnees = mots.next().map(PathBuf::from).unwrap_or(d.donnees),
            "--langue" => langue = mots.next().and_then(|l| l.into_string().ok()),
            "--photos" => photos = mots.next().map(PathBuf::from),
            _ => d.fichier = Some(PathBuf::from(m)).filter(|f| fichiers::est_musique(f) && f.is_file()),
        }
    }
    langue::charger(&choix_langue, langue.as_deref());
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); }
    if let Some(p) = photos {
        std::process::exit(photos::prendre(&p).is_err() as i32);
    }
    if deja_ouvert(&d.fichier) {
        return;
    }
    // Le tampon du titre en cours, chiffré par Spotify : un arrêt brutal a pu en laisser.
    let _ = std::fs::remove_dir_all(d.donnees.join("tampon"));
    if let Err(e) = fenetre::ouvrir(d) {
        unsafe { MessageBoxW(None, &HSTRING::from(e.message()), w!("Opti Monor · Musique"), MB_ICONERROR) };
    }
    unsafe { CoUninitialize() };
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn ou_sont_les_donnees() {
        let p = |s: &str| { let (a, b) = places(Path::new(s)); (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned()) };
        assert_eq!(p(r"D:\Opti\Application\Lanceur\Musique.exe"), (r"D:\Opti\Application\Donnees\musique".into(), r"D:\Opti\Application\Donnees\langue.txt".into()));
        assert_eq!(p(r"D:\Essai\Musique.exe").0, r"D:\Essai\musique");
    }
}
