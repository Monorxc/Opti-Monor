//! Ce qui remplit un disque, montré comme une carte : chaque dossier est un rectangle, et sa surface dit la place prise.
//!
//! - `lire` : la lecture ordinaire, dossier par dossier. Elle ne demande aucun droit, et la carte peut être dessinée pendant qu'elle avance.
//! - `mft` : la lecture directe de la table d'un disque NTFS. Plus complète et plus rapide, mais Windows la réserve à l'administrateur.
//! - `arbre` : ce qui a été lu, gardé en mémoire.
//! - `carte` : la place de chaque rectangle.
//! - `chercher` : un fichier par son nom.
//! - `corbeille` : le seul effacement permis, et tout ce qu'il refuse.
//!
//! Rien ici ne dépend d'Opti Monor : ni ses textes, ni son dessin. Les refus sont des noms (`corbeille::Refus`), à dire par celui qui s'en sert.
pub mod arbre;
pub mod carte;
pub mod chercher;
pub mod corbeille;
pub mod lire;
pub mod mft;

pub use arbre::{Arbre, Objet, FICHIER};
pub use lire::Lecture;
