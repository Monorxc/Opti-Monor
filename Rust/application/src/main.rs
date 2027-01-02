//! Opti Monor en Rust. À côté de la 1.11.3 : mêmes fichiers, même traduction ; ce qui n'est pas refait s'ouvre dans l'ancienne.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod acces;
mod adaptation;
mod admin;
mod affichage;
mod app;
mod archives;
mod automatique;
mod batteries;
mod bios;
mod chercheur;
mod choix;
mod compagnons;
mod connues;
mod conseilles;
mod copie;
mod couleurs;
mod dates;
mod deballer;
mod dessins;
mod devant;
mod diagnostic;
mod disque;
mod donnees;
mod ecrans_bleus;
mod elements;
mod energie;
mod etat;
mod eteints;
mod fenetre;
mod fichiers;
mod fond;
mod themes;
mod glace;
#[allow(dead_code)]
mod gpu;
mod inventaire;
mod jeu;
mod jeux;
mod journal;
mod langue;
mod liens;
mod liste_winget;
mod maj;
mod manettes;
mod sans_ghub;
mod sans_recherche;
mod materiel_pc;
mod mesure;
mod modes;
#[allow(dead_code)]
mod moteur;
mod motif;
mod nettoyer;
#[allow(dead_code)]
mod onglets;
mod ouverture;
mod pages;
mod partage;
#[allow(dead_code)]
mod pc;
mod pilote_carte;
mod poser;
mod profil;
#[allow(dead_code)]
mod programmes;
mod recherche;
mod remplacer;
mod reprise;
mod retirer;
#[cfg(feature = "scenario")]
mod scenario;
mod signaler;
mod sites;
mod souris;
mod sur_mesure;
mod spotify;
mod systeme;
mod reseau;
mod revo;
mod visual;
mod vue;
mod winget;

fn main() {
    std::panic::set_hook(Box::new(|p| fenetre::noter(&format!("arrêt imprévu : {p}"))));
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Ce programme porte un paquet : c'est l'installateur, et jamais l'application.
    if poser::executer() {
        return;
    }
    if remplacer::passerelle(&args) {
        return;
    }
    if admin::executer(&args) || spotify::executer(&args) || gpu::executer(&args) || disque::executer(&args) || chercheur::executer(&args) || archives::executer(&args) {
        return;
    }
    remplacer::attendre(&args);
    if !args.iter().any(|a| a == "--a-blanc") && !fenetre::seule() {
        return;
    }
    if let Err(e) = fenetre::lancer(&args) {
        fenetre::noter(&format!("l'application n'a pas pu s'ouvrir : {e}"));
    }
}
