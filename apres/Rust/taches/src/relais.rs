//! Ce que Windows appelle à la place de son Gestionnaire, quand le remplacement est allumé. Il ouvre le nôtre et reste quelques secondes : si le nôtre manque, plante, se fige ou ne montre rien, celui de Windows s'ouvre à sa place.
#![windows_subsystem = "windows"]
#[allow(dead_code)]
mod droits;
#[allow(dead_code)]
mod langue;
#[allow(dead_code)]
mod registre;
#[allow(dead_code)]
mod remplacer;

use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

/// Un PC à bout de souffle met plusieurs secondes à ouvrir quoi que ce soit.
const PATIENCE: Duration = Duration::from_secs(8);
/// Une fois ouvert, il doit tenir au moins ce temps-là.
const VEILLE: Duration = Duration::from_secs(4);
/// Pendant ce temps-là, une fenêtre qui ne répond pas aussi longtemps est figée.
const MUETTE: Duration = Duration::from_secs(2);

fn main() {
    droits::bibliotheques_de_windows_seulement();
    let _ = unsafe { SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) };
    let (mut chez, mut de_windows) = (String::new(), vec![]);
    let mut mots = std::env::args_os().skip(1).map(|m| m.to_string_lossy().into_owned());
    while let Some(m) = mots.next() {
        match m.as_str() {
            "--present" => return,
            // Demandé par le relais lui-même, une fois que Windows lui a donné les droits.
            "--celui-de-windows" => std::process::exit(!remplacer::celui_de_windows(&mots.collect::<Vec<_>>()) as i32),
            "--chez" => chez = mots.next().unwrap_or_default(),
            // Le chemin de son programme, puis ses réglages.
            remplacer::FIN => de_windows = mots.by_ref().collect(),
            _ => {}
        }
    }
    let reste: Vec<String> = de_windows.iter().skip(1).cloned().collect();
    if !ouvrir(&chez, &de_windows) {
        remplacer::celui_de_windows(&reste);
    }
}
/// Vrai : le nôtre est ouvert, et il tient.
fn ouvrir(chez: &str, de_windows: &[String]) -> bool {
    let Some(exe) = std::env::current_exe().ok().map(|e| e.with_file_name(remplacer::TACHES)).filter(|e| e.is_file()) else { return false };
    let nom = format!("Local\\OptiMonorTachesPret{}", std::process::id());
    let Ok(pret) = (unsafe { CreateEventW(None, true, false, &HSTRING::from(&nom)) }) else { return false };
    let mut avec = vec!["--pret".to_string(), nom];
    if !chez.is_empty() {
        avec.extend(["--chez".into(), chez.into()]);
    }
    if let Some(p) = remplacer::page_voulue(de_windows) {
        avec.extend(["--page".into(), p.into()]);
    }
    let fin = Instant::now() + PATIENCE;
    // Dans un fil à part : devant un fichier abîmé, Windows peut poser une question et ne rendre la main qu'après la réponse.
    let (dire, savoir) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use windows::Win32::System::Diagnostics::Debug::*;
        let _ = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX, None) };
        let _ = dire.send(droits::avec_les_miens(&exe, &avec, HIGH_PRIORITY_CLASS));
    });
    let Ok(Some(p)) = savoir.recv_timeout(PATIENCE) else { return false };
    unsafe {
        let _ = AllowSetForegroundWindow(GetProcessId(p.0));
        let code = || {
            let mut c = 1;
            let _ = GetExitCodeProcess(p.0, &mut c);
            c
        };
        match WaitForMultipleObjects(&[pret, p.0], false, fin.saturating_duration_since(Instant::now()).as_millis() as u32) {
            WAIT_OBJECT_0 => {}
            // Parti tout de suite : il a passé la main à celui déjà ouvert (0), ou il est tombé.
            x if x.0 == WAIT_OBJECT_0.0 + 1 => return code() == 0,
            _ => return false,
        }
        // Ouvert. S'il tombe ou se fige dans les premières secondes, il ferait de même la prochaine fois.
        remplacer::tient(p.0, remplacer::CLASSE, VEILLE, MUETTE)
    }
}
