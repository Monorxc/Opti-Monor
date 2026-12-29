//! « Ouvrir un dossier » : un seul endroit pour tout le programme, avec le programme au choix (`Dossiers=` dans `barre.ini`).
//!
//! Sans choix, c'est l'Explorateur de Windows. Quand nous tenons l'interface, il s'ouvre à la demande sans la reprendre : une fenêtre
//! d'interface existe déjà, la nôtre. Il se ferme, et rend sa mémoire, peu après sa dernière fenêtre.
use std::path::Path;
use std::process::Command;

/// « Ce PC », pour Windows + E.
pub const CE_PC: &str = "shell:MyComputerFolder";

/// Est-ce un dossier, et pas un programme ou une page de réglages ?
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn en_est_un(quoi: &str) -> bool {
    quoi == CE_PC || quoi.get(1..3) == Some(":\\") && Path::new(quoi).is_dir() || quoi.starts_with("\\\\") && Path::new(quoi).is_dir()
}
/// Le programme choisi, s'il existe encore.
pub fn choisi(programme: Option<&str>) -> Option<&str> {
    programme.filter(|p| !p.is_empty() && Path::new(p).is_file())
}
/// Ouvre ce dossier. Vrai si le programme choisi, ou Windows, a accepté.
pub fn ouvrir(quoi: &str, programme: Option<&str>) -> bool {
    if let Some(p) = choisi(programme) {
        let mut c = Command::new(p);
        if quoi != CE_PC {
            c.arg(quoi);
        }
        match c.spawn() {
            Ok(_) => return true,
            Err(e) => crate::noter(&format!("{p} ne s'ouvre pas, l'Explorateur de Windows prend sa place : {e}")),
        }
    }
    crate::fenetres::lancer(quoi)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn dossier_ou_non() {
        assert!(en_est_un("C:\\Windows") && en_est_un(CE_PC));
        assert!(!en_est_un("C:\\Windows\\explorer.exe") && !en_est_un("ms-settings:") && !en_est_un("taskmgr.exe") && !en_est_un("é") && !en_est_un(""));
        assert_eq!(choisi(Some("C:\\rien du tout.exe")), None);
    }
}
