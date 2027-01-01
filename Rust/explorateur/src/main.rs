//! Dossiers : l'explorateur de fichiers léger d'Opti Monor.
//!
//! Deux programmes en un : la fenêtre, qui ne charge que de quoi dessiner et lire des dossiers ; et son aide (`--aide`), lancée quand il faut une icône, une miniature, un menu de Windows ou une copie, et qui s'en va ensuite.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod aide;
mod appli;
mod chemins;
mod chercher;
mod corbeille;
#[allow(dead_code)] // une partie ne sert qu'au relais
mod defaut;
mod disques;
#[allow(dead_code)]
mod droits;
mod fenetre;
mod gestes;
mod glisser;
mod grille;
mod images;
mod langue;
mod lien;
mod liste;
mod menu;
mod menu_windows;
mod operations;
mod pages;
mod reglages;
#[cfg(feature = "scenario")]
mod scenario;
mod themes;
mod toile;
mod veille;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tenu tant que la fenêtre est là : une seule à la fois. La version d'essai a le sien.
const NOM: PCWSTR = if cfg!(feature = "scenario") { w!("Local\\OptiMonorDossiersEssai") } else { w!("Local\\OptiMonorDossiers") };

/// Ce qu'est devenue la demande d'ouvrir ces dossiers.
#[derive(PartialEq)]
enum Suite {
    /// Rien n'est ouvert, ou la personne veut une fenêtre de plus : à celui-ci de s'ouvrir.
    Ouvrir,
    /// La fenêtre déjà ouverte s'en occupe.
    Passe,
    /// Il y en a une, mais elle ne répond pas.
    Muette,
}
/// Déjà ouvert : ces dossiers s'y ouvrent, chacun dans un onglet. Sauf si la personne préfère une fenêtre de plus.
fn deja_ouvert(d: &fenetre::Depart) -> Suite {
    unsafe {
        let fin = Instant::now() + Duration::from_secs(5);
        let f = loop {
            let m = CreateMutexW(None, false, NOM);
            if m.is_err() || GetLastError() != ERROR_ALREADY_EXISTS || d.de_plus {
                return Suite::Ouvrir; // gardé jusqu'à la fin du programme
            }
            if let Ok(f) = FindWindowW(fenetre::CLASSE, None) {
                break f;
            }
            // Pas de fenêtre : l'autre s'ouvre encore, ou finit de se fermer. On prend sa place dès qu'il est parti.
            let _ = CloseHandle(m.unwrap_or_default());
            if Instant::now() > fin {
                return Suite::Muette;
            }
            std::thread::sleep(Duration::from_millis(40));
        };
        if IsIconic(f).as_bool() {
            let _ = ShowWindowAsync(f, SW_RESTORE);
        }
        let _ = SetForegroundWindow(f);
        let mut mots: Vec<(usize, Vec<u16>)> = d.lieux.iter().chain(&d.montrer.is_empty().then(PathBuf::new).filter(|_| d.lieux.is_empty())).map(|p| (1, chemins::large(p))).collect();
        // Sans le zéro de la fin.
        mots.iter_mut().for_each(|m| m.1.truncate(m.1.len() - 1));
        if !d.montrer.is_empty() {
            mots.push((chemins::CHOISIR, d.montrer.iter().flat_map(chemins::large).collect()));
        }
        for (quoi, u) in mots {
            let c = COPYDATASTRUCT { dwData: quoi, cbData: u.len() as u32 * 2, lpData: u.as_ptr() as _ };
            // Une fenêtre occupée n'est pas attendue sans fin.
            if SendMessageTimeoutW(f, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 5000, None).0 == 0 {
                return Suite::Muette;
            }
        }
        Suite::Passe
    }
}
/// Ferme proprement tout ce qui est ouvert. 0 : fermé, ou il n'y en avait pas. 1 : toujours là après cinq secondes.
fn quitter() -> i32 {
    let fin = Instant::now() + Duration::from_secs(5);
    unsafe {
        let mut f = None;
        while let Ok(n) = FindWindowExW(None, f, fenetre::CLASSE, None) {
            let _ = PostMessageW(Some(n), WM_CLOSE, WPARAM(0), LPARAM(0));
            f = Some(n);
        }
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
/// `--par-defaut oui|non|etat` : le réglage « Ouvrir mes dossiers ici », pour Opti Monor. Une phrase est écrite, et le code dit :
/// - `oui`, `non` : 0, c'est fait ; 1, non ; 2, un autre programme a pris la place entre-temps, la sienne reste.
/// - `etat` : 0, les dossiers s'ouvrent ici ; 1, avec Windows ; 2, avec un autre programme.
fn par_defaut(quoi: &str, donnees: &Path) -> i32 {
    use defaut::Etat;
    use langue::{t, tf};
    use std::io::Write;
    let dit = |e: Etat| match e {
        Etat::Nous => (0, t("Tes dossiers s'ouvrent ici.").to_string()),
        Etat::Windows => (1, t("Tes dossiers s'ouvrent avec Windows.").into()),
        Etat::Autre(n) => (2, tf("Un autre programme ouvre tes dossiers (%1) : son réglage n'est pas touché.", &[&n])),
    };
    let (code, phrase) = match quoi {
        "etat" => {
            // Allumé mais abîmé (relais effacé, programme déplacé) : réparé au passage.
            defaut::suivre(donnees);
            dit(defaut::etat())
        }
        "oui" => match defaut::prendre(donnees) {
            Ok(_) => (0, t("C'est fait : tes dossiers s'ouvrent ici.").into()),
            Err(e) => (1, t(e).into()),
        },
        "non" => match defaut::rendre(donnees) {
            Ok(e @ Etat::Autre(_)) => dit(e),
            Ok(_) => (0, t("C'est fait : tes dossiers s'ouvrent de nouveau avec Windows.").into()),
            Err(e) => (1, t(e).into()),
        },
        _ => (3, "--par-defaut oui|non|etat".into()),
    };
    let _ = writeln!(std::io::stdout(), "{phrase}");
    code
}
fn main() {
    let (donnees, choix_langue) = chemins::places(&std::env::current_exe().unwrap_or_default());
    let mut d = fenetre::Depart { donnees, ..Default::default() };
    let (mut langue, mut aide, mut de_windows, mut rendre) = (None, false, false, None);
    let mut mots = std::env::args_os().skip(1);
    while let Some(m) = mots.next() {
        match m.to_str().unwrap_or("") {
            "--quitter" => std::process::exit(quitter()),
            "--aide" => aide = true,
            "--par-defaut" => rendre = Some(mots.next().and_then(|m| m.into_string().ok()).unwrap_or_default()),
            "--rendre-dossiers" => rendre = Some("non".into()),
            defaut::ACCUEIL => de_windows = true,
            defaut::MARQUE => {
                de_windows = true;
                d.lieux.extend(mots.next().and_then(|p| if corbeille::est_elle(&p) { Some(corbeille::MARQUE.into()) } else { chemins::de_windows(&p) }));
            }
            "--donnees" => d.donnees = mots.next().map(PathBuf::from).unwrap_or(d.donnees),
            "--langue" => {
                langue = mots.next().and_then(|l| l.into_string().ok());
                d.arguments.extend(["--langue".into(), langue.clone().unwrap_or_default().into()]);
            }
            #[cfg(feature = "scenario")]
            "--scenario" => d.scenario = mots.next().map(PathBuf::from),
            #[cfg(feature = "scenario")]
            "--essai" => {
                if let Some(p) = mots.next() {
                    d.arguments.extend(["--essai".into(), p.clone()]);
                    let _ = operations::ESSAI.set(p.into());
                }
            }
            // « /select,C:\x » et « /e,C:\x » : ce que les autres programmes disent à l'Explorateur.
            s if s.to_lowercase().starts_with("/select,") => match chemins::compris(&s[8..]) {
                // Un disque n'est dans aucun dossier : il s'ouvre.
                Some(p) if p.parent().is_some() => d.montrer.push(p),
                p => d.lieux.extend(p),
            },
            s if s.starts_with('/') || s.is_empty() => {}
            _ if corbeille::est_elle(&m) => d.lieux.push(corbeille::MARQUE.into()),
            _ => d.lieux.extend(std::path::absolute(PathBuf::from(&m)).ok().and_then(|p| chemins::net(&p))),
        }
    }
    langue::charger(&choix_langue, langue.as_deref());
    if let Some(quoi) = rendre {
        std::process::exit(par_defaut(&quoi, &d.donnees));
    }
    if aide {
        return aide::servir();
    }
    // Le dossier d'où l'on est lancé n'est retenu par personne : il peut être effacé, et sa clé USB retirée.
    let _ = std::env::set_current_dir(std::env::current_exe().unwrap_or_default().parent().unwrap_or(Path::new("\\")));
    if de_windows && droits::rouvrir(&d.lieux) {
        return;
    }
    d.de_plus = de_windows && reglages::Reglages::lire(&d.donnees).de_plus;
    match deja_ouvert(&d) {
        Suite::Ouvrir => {}
        Suite::Passe => return,
        // Le relais ouvre alors le dossier avec l'Explorateur.
        Suite::Muette => std::process::exit(if de_windows { 3 } else { 0 }),
    }
    defaut::suivre(&d.donnees);
    unsafe { let _ = OleInitialize(None); }
    if let Err(e) = fenetre::ouvrir(d) {
        unsafe { MessageBoxW(None, &HSTRING::from(e.message()), w!("Opti Monor · Dossiers"), MB_ICONERROR) };
    }
    unsafe { OleUninitialize() };
    disques::finir();
}
