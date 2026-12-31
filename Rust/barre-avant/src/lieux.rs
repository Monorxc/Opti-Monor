//! Où la barre écrit ses fichiers. Rangée dans Opti Monor (`Application\Lanceur`), elle les met avec les siens
//! (`Application\Donnees\barre`) ; seule, à côté d'elle.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static LIEU: OnceLock<PathBuf> = OnceLock::new();

/// `voulu` : un autre endroit, pour les essais.
pub fn choisir(voulu: Option<&str>) {
    let d = voulu.map_or_else(|| depuis(&std::env::current_exe().unwrap_or_default()), PathBuf::from);
    let _ = std::fs::create_dir_all(&d);
    let _ = LIEU.set(d);
}
fn depuis(exe: &Path) -> PathBuf {
    let ici = exe.parent().unwrap_or(Path::new("."));
    match ici.parent() {
        Some(application) if ici.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Lanceur")) => application.join("Donnees\\barre"),
        _ => ici.to_path_buf(),
    }
}
pub fn donnees() -> PathBuf {
    LIEU.get_or_init(|| depuis(&std::env::current_exe().unwrap_or_default())).clone()
}
pub fn reglages() -> PathBuf {
    donnees().join("barre.ini")
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn a_sa_place() {
        assert_eq!(depuis(Path::new(r"C:\Jeux\MODE JEU\Application\Lanceur\Barre.exe")), Path::new(r"C:\Jeux\MODE JEU\Application\Donnees\barre"));
        assert_eq!(depuis(Path::new(r"C:\Essai\Barre.exe")), Path::new(r"C:\Essai"));
    }
}
