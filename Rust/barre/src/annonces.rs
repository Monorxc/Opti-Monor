//! « Ce fichier vient de changer » : l'Explorateur tient la fenêtre par laquelle les programmes se le disent (`SHChangeNotify`). Sans elle,
//! chacun reste dans son coin : un dossier ouvert ne montre pas ce qu'un autre programme y a changé, une image garde son ancienne icône, la
//! Corbeille ne sait pas qu'elle s'est remplie.
//!
//! C'est une pièce de Windows lui-même, que l'Explorateur ouvre à son démarrage. Notre bureau l'ouvre à sa place, une fois devenu celui de
//! Windows ; elle s'en va avec lui, et l'Explorateur ouvre la sienne en revenant. Comme elle n'est pas décrite par Microsoft, une vraie
//! annonce, faite par la barre, doit arriver jusqu'au bureau à chaque fois. Sinon c'est noté, et le bureau suit ses dossiers lui-même
//! (`dossiers`), ce qu'il fait de toute façon.
use crate::{lieux, noter};
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

windows_core::link!("user32.dll" "system" fn GetShellChangeNotifyWindow() -> HWND);
/// Sans nom dans Windows, mais c'est par ce contrat et ce numéro que `shell32` l'appelle pour l'Explorateur.
const CONTRAT: PCWSTR = w!("api-ms-win-shell-changenotify-l1-1-1.dll");
const OUVRIR: usize = 1002;
/// Libre dans `bureau` : 1 et 2 y sont pris.
const ARRIVEE: u32 = WM_APP + 20;
const T_ARRIVEE: usize = 20;
// Le numéro de notre inscription, le temps de la vérification.
thread_local! { static ATTENDUE: Cell<u32> = const { Cell::new(0) }; }

fn essai() -> PathBuf {
    lieux::donnees().join("annonces.essai")
}
/// Quel programme la tient ; zéro : personne.
pub fn tenues_par() -> u32 {
    let mut pid = 0;
    unsafe {
        let f = GetShellChangeNotifyWindow();
        if IsWindow(Some(f)).as_bool() {
            GetWindowThreadProcessId(f, Some(&mut pid));
        }
    }
    pid
}
/// Le bureau vient de devenir celui de Windows : la pièce s'ouvre, puis attend une annonce de la barre pour être sûre.
pub fn tenir(f: HWND) {
    if tenues_par() == 0 && !ouvrir() {
        return;
    }
    unsafe {
        let mut p = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(lieux::donnees().as_os_str()), None, &mut p, 0, None).is_err() {
            return;
        }
        let e = SHChangeNotifyEntry { pidl: p, fRecursive: false.into() };
        ATTENDUE.set(SHChangeNotifyRegister(f, SHCNRF_ShellLevel | SHCNRF_NewDelivery, SHCNE_UPDATEITEM.0 as i32, ARRIVEE, 1, &e));
        ILFree(Some(p));
        SetTimer(Some(f), T_ARRIVEE, 5000, None);
    }
}
fn ouvrir() -> bool {
    // Si Windows change, l'appel pourrait nous arrêter net. La trace reste alors, et rien n'est retenté avant le lendemain.
    let trace = essai();
    let recente = trace.metadata().and_then(|m| m.modified()).is_ok_and(|q| q.elapsed().unwrap_or_default() < Duration::from_secs(24 * 3600));
    if recente {
        noter("annonces de fichiers : Windows ne s'est pas laissé faire la dernière fois, le bureau suit ses dossiers seul");
        return false;
    }
    let _ = std::fs::write(&trace, "");
    let fait = unsafe {
        LoadLibraryExW(CONTRAT, None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok().and_then(|m| GetProcAddress(m, PCSTR(OUVRIR as _))).map(|f| {
            let f: extern "system" fn() -> BOOL = std::mem::transmute(f);
            f().as_bool()
        })
    };
    let _ = std::fs::remove_file(&trace);
    let bien = tenues_par() == std::process::id();
    if !bien {
        noter(&format!("annonces de fichiers non reprises ({fait:?}) : le bureau suit ses dossiers seul"));
    }
    bien
}
/// La barre, dès que le bureau tient sa place : l'annonce qui doit lui arriver.
pub fn eprouver() {
    let c = HSTRING::from(essai().as_os_str());
    unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, Some(c.as_ptr() as _), None) };
}
/// Vrai : ce message était pour la vérification.
pub fn recevoir(f: HWND, m: u32, w: WPARAM) -> bool {
    let n = match m {
        ARRIVEE => ATTENDUE.take(),
        WM_TIMER if w.0 == T_ARRIVEE => ATTENDUE.take(),
        _ => return false,
    };
    if n != 0 {
        noter(if m == ARRIVEE { "annonces de fichiers : elles circulent" } else { "annonces de fichiers : celle de la barre n'est pas arrivée, le bureau suit ses dossiers seul" });
    }
    unsafe {
        let _ = KillTimer(Some(f), T_ARRIVEE);
        if n != 0 {
            let _ = SHChangeNotifyDeregister(n);
        }
    }
    true
}
