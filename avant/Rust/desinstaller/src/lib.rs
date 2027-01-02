//! Le désinstallateur d'Opti Monor, sans aucun écran et sans rien connaître de l'application : il servira aussi à un programme à part.
//!
//! 1. `programmes::lire` : ce qui est installé. `boutique::lire` : les applications du Store. `dossiers::mesurer` : les tailles, ensuite.
//! 2. `retrait::lancer` : le vrai désinstallateur du programme, visible, suivi jusqu'à la fin de ses enfants.
//! 3. `restes::chercher` : ce qui est resté, avec la raison de chaque attribution. Lecture seule.
//! 4. `supprimer::supprimer` : ce que la personne a coché, revérifié un par un, registre exporté et dossiers à la Corbeille. `supprimer::remettre` : l'inverse.
//!
//! La règle : en cas de doute, on laisse. Les refus sont tous dans `refus.rs`.
//!
//! `Lieux` dit où sont les dossiers et le registre. `Lieux::essai` donne un faux PC, dans un dossier et une clé à part : tout le reste marche pareil.
pub mod boutique;
pub mod coffre;
pub mod corbeille;
pub mod dossiers;
pub mod lieux;
pub mod msi;
pub mod noms;
pub mod processus;
pub mod programmes;
pub mod raccourcis;
pub mod refus;
pub mod registre;
pub mod restes;
pub mod retrait;
pub mod supprimer;
pub mod taches;

pub use lieux::Lieux;
pub use programmes::{Nature, Programme};
pub use refus::Refus;
pub use restes::{Empreinte, Genre, Niveau, Raison, Reste, Restes};

/// Ce que Windows dit d'une erreur, sans point à la fin.
pub(crate) fn dire(e: windows_core::Error) -> String {
    let m = e.message();
    if m.trim().is_empty() { format!("0x{:08X}", e.code().0) } else { m.trim().trim_end_matches('.').to_string() }
}
pub(crate) fn u16z(u: &[u16]) -> String {
    String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())])
}
/// Remplace les « %VARIABLES% ».
pub(crate) fn etendre(s: &str) -> String {
    if !s.contains('%') {
        return s.into();
    }
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
    let h = windows_core::HSTRING::from(s);
    unsafe {
        let mut v = vec![0u16; ExpandEnvironmentStringsW(&h, None) as usize + 1];
        ExpandEnvironmentStringsW(&h, Some(&mut v));
        u16z(&v)
    }
}
