//! Ce dont les essais automatiques se servent. Absent de la version donnée.
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// Un endroit du dossier temporaire où rien n'existe encore. Le numéro du programme n'y suffit pas : Windows le redonne plus tard à un autre, qui
/// trouverait ce qu'un essai coupé net a laissé.
pub fn place(nom: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let quand = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("opti-essai-{}-{quand}-{}-{nom}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}
