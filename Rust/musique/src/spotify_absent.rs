//! La même porte que `spotify.rs`, pour une version faite sans lui.
use crate::appli::Nouvelle;
use crate::lecteur::Demande;
use crate::son::Reglage;
use crate::travail::Messager;
use std::path::Path;
use std::sync::Arc;

pub struct Lien;
impl Lien {
    pub fn nouveau(_: Messager<Nouvelle>, _: Arc<Reglage>, _: &Path, _: u32) -> Option<Lien> {
        None
    }
    pub fn dire(&self, _: Demande) {}
    pub fn reveiller(&self) {}
}
