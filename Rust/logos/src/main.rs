//! Les logos de batterie d'Opti Monor dans la barre des tâches, et ce que l'application lui fait faire en arrière-plan.
//! Il remplace Batteries.exe écrit en C# : mêmes mots, mêmes fichiers, mêmes signaux.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(unsafe_op_in_unsafe_fn)]
mod appareils;
mod autonomie;
mod barre;
mod base;
#[cfg(test)]
mod banc;
#[cfg(test)]
mod bureau;
mod cachees;
mod chercheur;
mod demarrer;
mod dessin;
mod ghub;
mod hid;
mod icones;
mod jeux;
mod langue;
mod logitech;
mod manettes;
mod menu;
mod moteur;
mod pilotes;
mod programme;
mod registre;
mod reperes;
mod rig;
mod souris;
mod sources;
mod systeme;
mod verrou;
mod win;

use std::io::Write;
use std::path::Path;
use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX};

/// Ce programme n'a pas de fenêtre noire : son texte va seulement à qui l'a lancé.
fn dire(texte: &str) {
    let mut s = std::io::stdout();
    let _ = s.write_all(texte.as_bytes());
    let _ = s.flush();
}
/// Une ligne par appareil : nom, sorte, pourcentage, en charge, âge en minutes, source, heures restantes, en veille, à peu près, minutes restantes. En charge, ces minutes mènent à la batterie pleine.
fn lire(donnees: &Path) -> String {
    let lues = sources::lire(&donnees.join("batteries.tsv"), false);
    manettes::relever(donnees);
    lues.into_iter()
        .map(|mut b| {
            b.coupee = b.genre == "manette" && manettes::est_coupee(&b.nom);
            if b.coupee {
                b.reste = 0; // sa batterie peut se recharger ou se vider sans nous
            }
            format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n", b.nom.replace('\t', " "), b.genre, b.pourcent, b.en_charge() as u8, b.age(), b.source, if b.en_charge() { 0 } else { (b.reste as f64 / 60.0).round() as i64 }, b.veille() as u8, b.environ as u8, b.reste)
        })
        .collect()
}
fn main() {
    // Un lecteur sans carte ou un pilote abîmé ne doit pas ouvrir de fenêtre d'erreur.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
    let mots: Vec<String> = std::env::args().skip(1).collect();
    let mots: Vec<&str> = mots.iter().map(String::as_str).collect();
    let donnees = base::ici().join("..\\Donnees");
    let donnees = std::path::absolute(&donnees).unwrap_or(donnees);
    // Une panne laisse sa raison dans un fichier, jamais ailleurs.
    let note = donnees.join("batteries.log");
    std::panic::set_hook(Box::new(move |p| base::noter(&note, &format!("arrêt imprévu : {p}"))));
    let code = match mots[..] {
        ["lire", ..] => {
            dire(&lire(&donnees));
            rig::finir();
            0
        }
        ["rig", ..] => {
            dire(&format!("{}\r\n", rig::essayer(&donnees.join("essai-rig.txt"))));
            0
        }
        // Tout de suite, sans attendre le programme en arrière-plan.
        ["icones", quoi, ..] => {
            let (endroit, note) = (icones::Endroit::default(), donnees.join("icones.tsv"));
            if quoi == "montrer" { endroit.montrer(&note, true) } else { endroit.rendre(&note) }.is_err() as i32
        }
        ["gardien", numero, ..] => {
            cachees::attendre(&donnees, numero);
            0
        }
        ["manettes", ..] => manettes::ecrire(&donnees).map_or(1, |s| {
            dire(&s);
            0
        }),
        ["souris"] => {
            dire(&format!("{}\r\n", logitech::dire(logitech::lire())));
            0
        }
        ["souris", "retenir"] => !logitech::retenir(&donnees) as i32,
        // Rend les Hz et les DPI que la souris a pris.
        ["souris", quoi @ ("hz" | "dpi"), n, ..] => {
            let n = n.parse().ok();
            let r = n.and_then(|_| logitech::regler(&donnees, n.filter(|_| quoi == "hz"), n.filter(|_| quoi == "dpi")));
            dire(&r.map_or("absente\r\n".into(), |(hz, dpi)| format!("{hz}\t{dpi}\r\n")));
            r.is_none() as i32
        }
        ["manette", quoi, id, ..] => {
            let (mot, detail) = manettes::demander(&donnees, quoi, id);
            dire(&format!("{mot}\t{detail}\r\n"));
            manettes::MOTS.iter().position(|m| *m == mot).map_or(-1, |i| i as i32)
        }
        _ => {
            // Essais : « reglages <fichier> » lit un autre fichier, « memoire » en plus ne montre que les mesures du .tsv voisin.
            let essai = if let ["reglages", f, ..] = mots[..] { Some((f.into(), mots.get(2) == Some(&"memoire"))) } else { None };
            barre::net();
            programme::tenir(essai, mots.first() == Some(&"demarrage"));
            rig::finir(); // une fois la place libérée : un casque en cours de lecture est d'abord remis comme il était
            0
        }
    };
    std::process::exit(code);
}
