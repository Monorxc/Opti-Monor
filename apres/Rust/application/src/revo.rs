//! « Mettre à jour » de Revo Uninstaller : récupère son programme d'installation officiel, vérifie qu'il est bien signé par Revo, puis l'ouvre. L'installation reste visible, et c'est la personne qui clique dans l'assistant.
use crate::donnees::*;
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PAGE: &str = "https://www.revouninstaller.com/revo-uninstaller-free-download/";
/// Le fichier du bouton « Free Download » de cette page.
const LIEN: &str = "https://download.revouninstaller.com/download/revosetup.exe";
const EDITEUR: &str = "VS REVO GROUP OOD";

/// Télécharge si besoin, vérifie, ouvre. Rend vrai si l'installation est ouverte, et ce qu'il y a à dire.
pub fn mettre_a_jour(version: &str, suivre: &mut dyn FnMut(u64, u64)) -> (bool, String) {
    let fichier = pc::telechargements().join(format!("revosetup-{}.exe", if version.is_empty() { "derniere" } else { version }));
    // Déjà reçu.
    let pret = !version.is_empty() && fichier.is_file() && pc::organisation(&fichier).as_deref() == Some(EDITEUR);
    if !pret {
        if let Err(e) = recevoir(&fichier, suivre) {
            return (false, tf("Téléchargement impossible : %1 Essaie « Télécharger sur le site ».", &[&e]));
        }
    }
    let nom = fichier.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match effet(&format!("ouvrir {nom}"), || crate::systeme::ouvrir(&fichier.to_string_lossy(), "")) {
        Ok(()) => (true, t("L'installation de Revo est ouverte. Suis les étapes : tes réglages sont gardés.")),
        Err(_) => (false, tf("L'installation n'a pas été ouverte (autorisation refusée ?). Le fichier est dans tes Téléchargements : %1.", &[&nom])),
    }
}
/// Un fichier modifié, ou signé par quelqu'un d'autre, n'est jamais ouvert : il est supprimé.
fn recevoir(fichier: &Path, suivre: &mut dyn FnMut(u64, u64)) -> Rendu<()> {
    let point = |e: String| format!("{}.", e.trim_end_matches('.'));
    if pc::a_blanc() {
        let _ = effet(&format!("recevoir {LIEN}"), || Ok::<(), String>(()));
        for n in 1..=6 {
            suivre(n << 20, 6 << 20);
            std::thread::sleep(Duration::from_millis(400));
        }
        return Ok(());
    }
    let partiel = PathBuf::from(format!("{}.partiel", fichier.display()));
    pc::telecharger(LIEN, &partiel, &mut |n, total| {
        suivre(n, total);
        true
    })
    .map_err(point)?;
    if pc::organisation(&partiel).as_deref() != Some(EDITEUR) {
        let _ = std::fs::remove_file(&partiel);
        return Err(t("le fichier reçu n'est pas signé par Revo, il a été supprimé."));
    }
    std::fs::rename(&partiel, fichier).map_err(|e| point(e.to_string()))?;
    // Marqué comme venant d'Internet, comme le ferait un navigateur : SmartScreen le contrôle normalement.
    let _ = std::fs::write(format!("{}:Zone.Identifier", fichier.display()), format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={LIEN}\r\n"));
    Ok(())
}
