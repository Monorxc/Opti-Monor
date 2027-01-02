//! S'entendre avec TrayCompact, qui règle la barre de Windows depuis l'Explorateur, pendant que l'Explorateur n'est plus là.
//!
//! Il prend pour l'Explorateur le programme qui tient l'interface : ce serait notre bureau, et il chercherait à s'y brancher. Notre bureau lui
//! répond donc lui-même, comme une barre déjà réglée. Et il se désactive, en oubliant la taille choisie, si l'Explorateur s'arrête deux fois de
//! suite moins de trente secondes après avoir été réglé : l'Explorateur ne repart pas avant.
use crate::{donnees, lieux, noter};
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Le temps qu'il se branche, puis ses trente secondes de surveillance.
const LE_TEMPS_DE_REGLER: i64 = 50;
/// Même sans lui, un Explorateur qui vient de s'ouvrir finit de se construire : dérangé trop tôt, il s'arrête.
const LE_TEMPS_DE_NAITRE: i64 = 10;
const REGLER: u32 = WM_APP + 1;
const COMBIEN: u32 = WM_APP + 2;

/// « TC2 case barre icône même », le titre par lequel il sait ce qui est en place. `v` : ces nombres rangés dans un seul ; 0, ceux de Windows.
fn titre(v: usize) -> String {
    let n = |d: u32| v >> d & 255;
    if v == 0 { "TC2 32 48 16 0".into() } else { format!("TC2 {} {} {} {}", n(0), n(8), n(16), n(24) & 1) }
}
/// À ouvrir par le programme qui tient l'interface.
pub fn repondre(module: HINSTANCE) {
    extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            REGLER => {
                let _ = unsafe { SetWindowTextW(f, &HSTRING::from(titre(w.0))) };
                LRESULT(0)
            }
            COMBIEN => LRESULT(0),
            _ => unsafe { DefWindowProcW(f, m, w, l) },
        }
    }
    const NOM: PCWSTR = w!("TrayCompact.Host");
    let c = WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: module, lpszClassName: NOM, ..Default::default() };
    let r = unsafe {
        RegisterClassW(&c);
        CreateWindowExW(WINDOW_EX_STYLE(0), NOM, &HSTRING::from(titre(0)), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module), None)
    };
    if let Err(e) = r {
        noter(&format!("TrayCompact n'aura pas de réponse : {e}"));
    }
}
/// Cet Explorateur est trop récent pour repartir déjà.
pub fn trop_recent(explorateur: u32) -> bool {
    let lui = unsafe { FindWindowW(w!("TrayCompact.Main"), None) }.map_or(0, |f| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
        pid
    });
    // Ouvert après l'Explorateur, c'est de son ouverture à lui que comptent ses trente secondes.
    age(explorateur).is_some_and(|a| a < LE_TEMPS_DE_NAITRE || lui != 0 && a.min(age(lui).unwrap_or(a)) < LE_TEMPS_DE_REGLER)
}
/// En secondes.
pub fn age(pid: u32) -> Option<i64> {
    let (mut debut, mut a, mut b, mut c) = Default::default();
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let r = GetProcessTimes(p, &mut debut, &mut a, &mut b, &mut c);
        let _ = CloseHandle(p);
        r.ok()?;
    }
    let debut = (debut.dwHighDateTime as i64) << 32 | debut.dwLowDateTime as i64;
    // Windows compte par dix-millionièmes de seconde depuis 1601.
    Some(crate::maintenant() - (debut / 10_000_000 - 11_644_473_600))
}

/// Ses réglages, ou les derniers lus s'il n'est plus installé : la barre garde ses tailles et ses profils sans lui.
pub fn reglages(ini: &Path) -> String {
    lire_ou_garder(ini, &lieux::donnees().join("tailles.ini"))
}
fn lire_ou_garder(ini: &Path, copie: &Path) -> String {
    let gardes = donnees::lire(copie);
    match donnees::lire(ini).filter(|t| t.contains("[TrayCompact]")) {
        Some(t) => {
            if gardes.as_ref() != Some(&t) {
                if let Err(e) = std::fs::write(copie, &t) {
                    noter(&format!("tailles non retenues : {e}"));
                }
            }
            t
        }
        None => gardes.unwrap_or_default(),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn titre_lisible() {
        assert_eq!(titre(0), "TC2 32 48 16 0");
        assert_eq!(titre(24 | 40 << 8 | 20 << 16 | 1 << 24), "TC2 24 40 20 1");
    }
    #[test]
    fn age_de_ce_programme() {
        assert!(age(std::process::id()).is_some_and(|a| (0..600).contains(&a)));
        assert_eq!(age(0), None);
    }
    #[test]
    fn tailles_gardees_sans_lui() {
        let d = std::env::temp_dir().join(format!("barre-tailles-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (ini, copie) = (d.join("TrayCompact.ini"), d.join("tailles.ini"));
        let taille = |b: u32| format!("[TrayCompact]\r\nBarre={b}\r\n[Profil 1]\r\nNom=\"Énorme\"\r\nBarre=60\r\n");
        let lue = || donnees::tailles(&lire_ou_garder(&ini, &copie));
        assert_eq!(lue().0.barre, 48.0, "jamais installé : la taille de Windows");
        // Il écrit en UTF-16.
        let utf16 = |t: &str| std::iter::once(0xfeff).chain(t.encode_utf16()).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        std::fs::write(&ini, utf16(&taille(40))).unwrap();
        assert_eq!(lue().0.barre, 40.0);
        std::fs::write(&ini, utf16(&taille(56))).unwrap();
        assert_eq!(lue().0.barre, 56.0, "un changement est suivi");
        std::fs::write(&ini, "").unwrap();
        assert_eq!(lue().0.barre, 56.0, "un fichier en cours d'écriture n'efface rien");
        std::fs::remove_file(&ini).unwrap();
        let (t, p) = lue();
        assert_eq!((t.barre, p.len(), p[0].nom.as_str(), p[0].barre), (56.0, 1, "Énorme", 60.0), "désinstallé : tailles et profils restent");
        std::fs::remove_file(&copie).unwrap();
        std::fs::remove_dir(&d).unwrap();
    }
}
