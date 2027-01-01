//! Un mélangeur de volume près de l'horloge. Fermé, il ne garde qu'une icône ; tout le reste est créé à l'ouverture et rendu à la fermeture.
#![windows_subsystem = "windows"]
mod audio;
#[cfg(test)]
#[path = "../examples/faux/mod.rs"]
mod faux;
mod fenetre;
mod fil;
mod langue;
mod modele;
mod panneau;
mod toile;

fn main() {
    fenetre::lancer(audio::Son::new);
}
