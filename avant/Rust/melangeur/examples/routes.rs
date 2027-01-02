//! Lit, sans rien changer, la sortie et le micro que Windows a retenus pour chaque application.
#![allow(dead_code)]
#[path = "../src/langue.rs"]
mod langue;
#[path = "../src/audio.rs"]
mod audio;
#[path = "../src/modele.rs"]
mod modele;
#[path = "faux/reel.rs"]
mod reel;
#[path = "../src/toile.rs"]
mod toile;
use windows::Win32::System::Com::*;
fn main() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let son = audio::Son::new().unwrap();
    for entree in [false, true] {
        for (id, nom, choisi) in son.noms(entree) {
            println!("{} {nom} {id}{}", if entree { "micro " } else { "sortie" }, if choisi { " (par défaut)" } else { "" });
        }
    }
    let r = audio::Routes::new();
    for x in reel::lire(&son) {
        println!("[{}] forme {}", x.nom, x.forme);
        for y in &x.apps {
            let lue = |entree| y.pids.iter().find_map(|p| r.lire(*p, entree));
            println!("  {} {:?} flux ouvert={} niveau={:.4} sortie={:?} micro={:?}", y.nom, y.pids, y.ouvert, y.pic, lue(false), lue(true));
        }
    }
}
