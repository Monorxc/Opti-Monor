//! La même porte que `spotify.rs`, pour une version faite sans lui.
use crate::appli::Nouvelle;
use crate::catalogue::{Genre, Mot};
use crate::son::Reglage;
use crate::travail::Messager;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Demande {
    Connecter(bool),
    Annuler,
    Deconnecter,
    Liste(Mot, Genre),
    Chercher(String),
    Titres(Vec<String>),
    Jouer { numero: u64, uri: Mot, debut: u32, en_pause: bool, fondu: Duration },
    Preparer(Mot),
    Pause(bool),
    Aller(u32),
    Arreter(Duration),
    Qualite(u32),
}
pub struct Lien;
impl Lien {
    pub fn nouveau(_: Messager<Nouvelle>, _: Arc<Reglage>, _: &Path, _: u32) -> Option<Lien> {
        None
    }
    pub fn dire(&self, _: Demande) {}
    pub fn reveiller(&self) {}
}
