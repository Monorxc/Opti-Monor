//! Le Gestionnaire des tâches d'Opti Monor. Il s'ouvre en premier, même quand un jeu prend tout le PC, et ne laisse rien derrière lui quand il se ferme.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod actions;
mod aide;
mod appli;
mod colonnes;
mod demarrage;
mod droits;
#[cfg(feature = "scenario")]
mod faux;
mod fenetre;
mod fiches;
mod groupes;
mod langue;
mod menu;
mod pages;
mod perf;
mod registre;
mod reglages;
mod releve;
mod remplacer;
#[cfg(feature = "scenario")]
mod scenario;
mod services;
mod themes;
mod toile;
mod vital;

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tenu tant que la fenêtre est là : une seule à la fois. La version d'essai a le sien.
const NOM: PCWSTR = if cfg!(feature = "scenario") { w!("Local\\OptiMonorTachesEssai") } else { w!("Local\\OptiMonorTaches") };
/// Le dossier d'Opti Monor, quand ce programme vit dans « Program Files ».
pub static CHEZ: OnceLock<PathBuf> = OnceLock::new();
/// À redire à chaque autre exemplaire qu'on ouvre : sans ça, celui de « Program Files » ne sait plus où est Opti Monor, et ne garde plus aucun réglage.
fn chez_opti_monor() -> Vec<String> {
    CHEZ.get().into_iter().flat_map(|c| ["--chez".to_string(), c.display().to_string()]).collect()
}

/// Une fenêtre est déjà ouverte : elle vient devant. Faux : à nous de nous ouvrir.
fn deja_ouvert(d: &fenetre::Depart, a_la_suite: bool) -> bool {
    unsafe {
        // Relancé en administrateur : l'autre est en train de se fermer.
        let fin = Instant::now() + Duration::from_secs(if a_la_suite { 6 } else { 3 });
        loop {
            // Un refus veut dire qu'il existe, et qu'il est à un administrateur.
            let m = CreateMutexW(None, false, NOM);
            let deja = match &m {
                Ok(_) => GetLastError() == ERROR_ALREADY_EXISTS,
                Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
            };
            if !deja {
                return false; // gardé jusqu'à la fin du programme
            }
            if let Ok(m) = m {
                let _ = CloseHandle(m);
            }
            if !a_la_suite {
                if let Ok(f) = FindWindowW(fenetre::CLASSE, None) {
                    let mut pid = 0;
                    GetWindowThreadProcessId(f, Some(&mut pid));
                    let _ = AllowSetForegroundWindow(pid);
                    let mut r = 0;
                    let vu = SendMessageTimeoutW(f, fenetre::M_MONTRER, WPARAM(d.page.map_or(0, |p| p as usize + 1)), LPARAM(0), SMTO_ABORTIFHUNG, 1500, Some(&mut r)).0 != 0 && r == 1;
                    // Figée : une autre s'ouvre, c'est la sortie de secours.
                    return vu;
                }
            }
            if Instant::now() > fin {
                return false;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
}
/// Ferme proprement la fenêtre ouverte, même celle d'un administrateur. 0 : fermée, ou il n'y en avait pas. 1 : toujours là après cinq secondes.
fn quitter() -> i32 {
    let fin = Instant::now() + Duration::from_secs(5);
    unsafe {
        let mut f = None;
        while let Ok(n) = FindWindowExW(None, f, fenetre::CLASSE, None) {
            // Windows ne laisse pas passer une croix vers un administrateur, mais notre message à nous, si. La croix reste pour un exemplaire d'avant.
            let _ = PostMessageW(Some(n), fenetre::M_QUITTER, WPARAM(0), LPARAM(0));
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
/// `--installer`, `--retirer` : 0, c'est fait ; 5, la personne n'a pas donné son accord ; à partir de 10, ce qui a empêché. Une phrase est écrite.
/// `--etat` : 0, ce gestionnaire ; 1, celui de Windows ; 2, un autre programme ; 3, abîmé.
fn place(quoi: &str) -> i32 {
    use langue::{t, tf};
    use remplacer::Etat;
    use std::io::Write;
    let dit = |s: &str| drop(writeln!(std::io::stdout(), "{s}"));
    let exe = std::env::current_exe().unwrap_or_default();
    let ici = exe.parent().unwrap_or(&exe).to_path_buf();
    // Déjà rangé dans « Program Files » : le dossier d'Opti Monor vient de `--chez`.
    let chez = CHEZ.get().cloned().unwrap_or(ici.clone());
    let source = remplacer::source(&ici, &chez);
    if quoi == "--etat" {
        let (c, s) = match remplacer::etat() {
            Etat::Nous => (0, t("Ctrl + Maj + Échap ouvre ce gestionnaire.").to_string() + if remplacer::nouvelle_version(&source) { t(" Une version plus récente est prête.") } else { "" }),
            Etat::Windows => (1, t("Ctrl + Maj + Échap ouvre celui de Windows.").into()),
            Etat::Autre(p) => (2, tf("Un autre programme tient déjà cette place (%1) : son réglage n'est pas touché.", &[&p])),
            Etat::Abime => (3, t("Un fichier du remplacement manque : remets-le en place, ou retire-le.").into()),
        };
        dit(&s);
        return c;
    }
    if !droits::admin() {
        let mut mots = vec![quoi.to_string()];
        mots.extend(chez_opti_monor());
        // Windows demande ; l'autre exemplaire fait le travail.
        let c = droits::avec_les_droits(&exe, &mots, true).map_or(5, |c| c.unwrap_or(5));
        dit(match c {
            0 => t("C'est fait."),
            5 => t("Rien n'a changé : Windows n'a pas eu ton accord."),
            c => t(remplacer::phrase(c)),
        });
        return c as i32;
    }
    match if quoi == "--installer" { remplacer::prendre(&source, &chez) } else { remplacer::rendre() } {
        Ok(()) => {
            dit(t("C'est fait."));
            0
        }
        Err(c) => {
            dit(t(remplacer::phrase(c)));
            c as i32
        }
    }
}
fn main() {
    droits::bibliotheques_de_windows_seulement();
    if droits::admin() {
        droits::pas_de_jonctions_des_autres();
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let mut d = fenetre::Depart::default();
    let (mut langue, mut donnees, mut quoi, mut a_la_suite) = (None, None, None, false);
    let mut mots = std::env::args_os().skip(1).map(|m| m.to_string_lossy().into_owned());
    while let Some(m) = mots.next() {
        match m.as_str() {
            // Le remplacement vérifie ainsi que ce fichier s'ouvre bien.
            "--present" => return,
            "--quitter" => std::process::exit(quitter()),
            // Les textes n'y servent pas : inutile de lire la langue.
            "--faire" => std::process::exit(aide::servir(&mots.next().unwrap_or_default(), &mots.next().unwrap_or_default()) as i32),
            "--admin" => std::process::exit(appli::servir_admin(&mots.collect::<Vec<_>>()) as i32),
            "--celui-de-windows" => std::process::exit(!remplacer::celui_de_windows(&mots.collect::<Vec<_>>()) as i32),
            "--installer" | "--retirer" | "--etat" => quoi = Some(m),
            "--chez" => drop(CHEZ.set(mots.next().unwrap_or_default().into())),
            "--donnees" => donnees = mots.next().map(PathBuf::from),
            "--langue" => langue = mots.next(),
            "--page" => d.page = mots.next().and_then(|p| appli::Page::de(&p)),
            "--pret" => d.pret = mots.next(),
            "--a-la-suite" => a_la_suite = true,
            #[cfg(feature = "scenario")]
            "--scenario" => d.scenario = mots.next().map(PathBuf::from),
            #[cfg(feature = "scenario")]
            "--essai" => scenario::dossier(mots.next().unwrap_or_default().into()),
            #[cfg(feature = "scenario")]
            "--faux" => scenario::inventer(),
            _ => {}
        }
    }
    let (chez_nous, choix_langue) = reglages::places(&exe, CHEZ.get().map(PathBuf::as_path));
    d.donnees = donnees.unwrap_or(chez_nous);
    langue::charger(&choix_langue, langue.as_deref());
    if let Some(q) = quoi {
        std::process::exit(place(&q));
    }
    // Avant tout le reste : un jeu qui prend tous les cœurs ne nous retient pas.
    let _ = unsafe { SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) };
    if deja_ouvert(&d, a_la_suite) {
        return;
    }
    let _ = std::env::set_current_dir(exe.parent().unwrap_or(&exe));
    if fenetre::ouvrir(d).is_err() {
        // Le relais ouvre alors celui de Windows.
        std::process::exit(1);
    }
}
