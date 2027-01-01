//! « Ouvrir un dossier » : un seul endroit pour tout le programme, avec le programme au choix (`Dossiers=` dans `barre.ini`).
//!
//! Sans choix, Windows décide : son Explorateur, ou Dossiers si la personne le lui a demandé dans Dossiers. `Dossiers=Opti Monor` prend celui
//! d'Opti Monor, trouvé tout seul à côté ; sinon, le chemin d'un programme. Quand nous tenons l'interface, il s'ouvre à la demande sans la reprendre : une fenêtre
//! d'interface existe déjà, la nôtre. Il se ferme, et rend sa mémoire, peu après sa dernière fenêtre.
use std::path::{Path, PathBuf};
use std::process::Command;

/// « Ce PC », pour Windows + E.
pub const CE_PC: &str = "shell:MyComputerFolder";

/// Ce que dit `Dossiers=` pour prendre celui d'Opti Monor, où qu'il soit.
pub const LE_NOTRE: &str = "Opti Monor";
const NOM: &str = "Dossiers.exe";

/// L'explorateur de fichiers d'Opti Monor : à côté de la barre, dans l'application, ou dans son propre dossier à côté d'elle.
pub fn le_notre() -> Option<PathBuf> {
    trouver(&std::env::current_exe().ok()?, NOM)
}
/// Comment Windows appelle son Gestionnaire des tâches : ce que disent le clic droit, Windows + X et le clic du milieu.
pub const GESTIONNAIRE: &str = "taskmgr.exe";
/// Ouvre ce qui est demandé. Pour le Gestionnaire des tâches : celui d'Opti Monor s'il est là et qu'il s'ouvre, sinon celui de Windows.
/// L'icône de celui de Windows, épinglée ou dans la recherche, dit son chemin entier : elle ouvre toujours le sien.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn ouvrir_tout(quoi: &str) -> bool {
    quoi == GESTIONNAIRE && std::env::current_exe().is_ok_and(|b| ouvrir_le_gestionnaire(&b)) || crate::fenetres::lancer(quoi)
}
fn ouvrir_le_gestionnaire(barre: &Path) -> bool {
    let Some(p) = trouver(barre, "Taches.exe") else { return false };
    Command::new(&p).spawn().map_err(|e| crate::noter(&format!("{} ne s'ouvre pas, celui de Windows prend sa place : {e}", p.display()))).is_ok()
}
fn trouver(barre: &Path, nom: &str) -> Option<PathBuf> {
    let ici = barre.parent()?;
    let opti = crate::donnees::dossier_opti(barre);
    let dedans = opti.iter().flat_map(|o| ["Application\\Dossiers", "Application\\Lanceur", "Application", ""].map(|d| o.join(d)));
    let voisins = [ici.parent(), opti.as_deref().and_then(Path::parent)].into_iter().flatten().flat_map(|d| ["Dossiers", "Explorateur Opti Monor"].map(|n| d.join(n)));
    let trouve = std::iter::once(ici.to_path_buf()).chain(dedans).chain(voisins).map(|d| d.join(nom)).find(|f| f.is_file());
    trouve
}
/// La personne a demandé à Dossiers d'ouvrir ses dossiers : Windows passe alors par un petit relais, et sans lui un double-clic ne donnerait
/// qu'une erreur. Dossiers le vérifie et le remet lui-même. Ici, ces clés sont seulement lues, jamais écrites.
pub fn veiller_sur_le_relais() {
    const VERBE: &str = "OptiMonorDossiers";
    const SHELL: &str = "Software\\Classes\\Directory\\shell";
    if cfg!(feature = "scenario") || lire(SHELL, "").as_deref() != Some(VERBE) {
        return;
    }
    // Celui qui tient la place d'abord : un autre exemplaire la prendrait pour lui.
    let sien = lire(&format!("{SHELL}\\{VERBE}"), "Programme").map(PathBuf::from).filter(|p| p.is_file() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(NOM)));
    let Some(p) = sien.or_else(le_notre) else { return crate::noter("Dossiers ouvre les dossiers de Windows, mais son programme manque") };
    if let Err(e) = Command::new(&p).args(["--par-defaut", "etat"]).spawn() {
        crate::noter(&format!("Dossiers n'a pas pu vérifier son relais : {e}"));
    }
}
fn lire(cle: &str, nom: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut o = [0u16; 1024];
    let mut n = size_of_val(&o) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(cle), &HSTRING::from(nom), RRF_RT_REG_SZ, None, Some(o.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(o.len())]))
}
/// L'icône de l'Explorateur : avec un autre programme pour les dossiers, c'est lui qu'elle ouvre.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn est_l_explorateur(quoi: &str) -> bool {
    let q = quoi.to_lowercase();
    q.ends_with("\\explorer.exe") || q == "explorer.exe" || q.ends_with("microsoft.windows.explorer") || q.ends_with("\\file explorer.lnk")
}

/// La Corbeille. Avec notre explorateur, c'est lui : celle de Windows relance explorer.exe, que la barre vient de fermer.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn est_la_corbeille(quoi: &str) -> bool {
    ["::{645FF040-5081-101B-9F08-00AA002F954E}", "shell:::{645FF040-5081-101B-9F08-00AA002F954E}", "shell:RecycleBinFolder"].iter().any(|x| x.eq_ignore_ascii_case(quoi))
}

/// Est-ce un dossier, et pas un programme ou une page de réglages ?
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn en_est_un(quoi: &str) -> bool {
    quoi == CE_PC || est_la_corbeille(quoi) || quoi.get(1..3) == Some(":\\") && Path::new(quoi).is_dir() || quoi.starts_with("\\\\") && Path::new(quoi).is_dir()
}
/// Le programme choisi, s'il existe encore.
pub fn choisi(programme: Option<&str>) -> Option<PathBuf> {
    match programme? {
        LE_NOTRE => le_notre(),
        p => Some(PathBuf::from(p)).filter(|p| p.is_file()),
    }
}
/// Le programme pour cet endroit-là : la Corbeille va toujours dans le nôtre s'il est là, un autre ne saurait pas forcément l'ouvrir.
pub fn pour(quoi: &str, programme: Option<&str>) -> Option<PathBuf> {
    if est_la_corbeille(quoi) { le_notre() } else { choisi(programme) }
}
/// Ouvre ce dossier. Vrai si le programme choisi, ou Windows, a accepté.
pub fn ouvrir(quoi: &str, programme: Option<&str>) -> bool {
    if let Some(p) = pour(quoi, programme) {
        let mut c = Command::new(&p);
        if quoi != CE_PC && !est_l_explorateur(quoi) {
            c.arg(quoi);
        }
        match c.spawn() {
            Ok(_) => return true,
            Err(e) => crate::noter(&format!("{} ne s'ouvre pas, l'Explorateur de Windows prend sa place : {e}", p.display())),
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
        assert_eq!((choisi(Some("C:\\rien du tout.exe")), choisi(Some("")), choisi(None)), (None, None, None));
        for q in ["C:\\Windows\\explorer.exe", "shell:AppsFolder\\Microsoft.Windows.Explorer", "C:\\x\\TaskBar\\File Explorer.lnk"] {
            assert!(est_l_explorateur(q), "{q}");
        }
        assert!(!est_l_explorateur("C:\\Jeux\\iexplorer.exe") && !est_l_explorateur("C:\\Windows"));
    }
    /// `where.exe` tient le rôle du nôtre : il s'ouvre, se plaint et s'arrête, sans rien montrer.
    #[test]
    fn le_gestionnaire_des_taches() {
        let d = std::env::temp_dir().join(format!("opti-gestionnaire-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (barre, le_notre) = (d.join("Barre.exe"), d.join("Taches.exe"));
        assert!(!ouvrir_le_gestionnaire(&barre), "pas livré : celui de Windows");
        std::fs::write(&le_notre, b"").unwrap();
        assert!(!ouvrir_le_gestionnaire(&barre), "abîmé : celui de Windows");
        std::fs::copy("C:\\Windows\\System32\\where.exe", &le_notre).unwrap();
        assert!(ouvrir_le_gestionnaire(&barre), "le nôtre");
        // Il s'arrête tout de suite, mais Windows tient encore son fichier un instant.
        for _ in 0..50 {
            if std::fs::remove_dir_all(&d).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    #[test]
    fn la_corbeille_dans_le_notre() {
        for q in ["::{645FF040-5081-101B-9F08-00AA002F954E}", "::{645ff040-5081-101b-9f08-00aa002f954e}", "shell:RecycleBinFolder"] {
            assert!(est_la_corbeille(q) && en_est_un(q) && !est_l_explorateur(q), "{q}");
            assert_eq!(pour(q, Some("C:\\Windows\\notepad.exe")), le_notre(), "jamais dans un autre programme");
        }
        assert!(!est_la_corbeille(CE_PC) && !est_la_corbeille("C:\\$Recycle.Bin") && !est_la_corbeille(""));
        assert_eq!(pour("C:\\Windows", Some("C:\\Windows\\notepad.exe")), Some(PathBuf::from("C:\\Windows\\notepad.exe")), "un dossier : celui de la personne");
    }
    #[test]
    fn trouve_celui_d_opti_monor() {
        let d = std::env::temp_dir().join(format!("opti-dossiers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let barre = d.join("Barre Opti Monor\\Barre.exe");
        let poser = |f: &str| {
            let f = d.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, b"").unwrap();
            f
        };
        assert_eq!(trouver(&barre, NOM), None, "rien à proposer");
        let voisin = poser("Explorateur Opti Monor\\Dossiers.exe");
        assert_eq!(trouver(&barre, NOM), Some(voisin));
        poser("MODE JEU\\Opti Monor.exe");
        let dedans = poser("MODE JEU\\Application\\Dossiers\\Dossiers.exe");
        assert_eq!(trouver(&barre, NOM), Some(dedans.clone()), "celui de l'application d'abord");
        assert_eq!(trouver(&d.join("MODE JEU\\Application\\Lanceur\\Barre.exe"), NOM), Some(dedans));
        let _ = std::fs::remove_dir_all(&d);
    }
}
