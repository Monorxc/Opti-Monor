//! Lit et change les réglages de la carte graphique, sans droits administrateur, et s'arrête.
//!   Carte.exe lire AMD|NVIDIA                    une ligne par réglage : clé, possible, valeur, min, max
//!   Carte.exe regler AMD|NVIDIA <clé> <valeur>   rien si c'est fait, sinon le message d'erreur et le code 1
//!   Carte.exe resolutions AMD <EDID>             une ligne par résolution sur mesure : largeur, hauteur, fréquence
//!   Carte.exe creer|enlever AMD <EDID> <largeur> <hauteur> <fréquence>
//! Colonnes séparées par des tabulations. Un programme à part : si le pilote plante, l'application reste ouverte.
//! Il remplace celui écrit en C#, que Windows Defender prenait pour un virus : mêmes commandes, mêmes réponses.
#[path = "../../application/src/pilote_carte.rs"]
mod pilote;

use pilote::{adlx, nvapi, Reglage, Rendu};
use std::io::Write;
use std::process::ExitCode;

windows::core::link!("kernel32.dll" "system" fn SetErrorMode(mode: u32) -> u32);

fn main() -> ExitCode {
    // Un plantage du pilote ne doit pas ouvrir de fenêtre de Windows.
    unsafe { SetErrorMode(3) };
    let demande: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let demande: Vec<&str> = demande.iter().map(|a| a.as_str()).collect();
    let (texte, code) = match faire(&demande) {
        Ok(texte) => (texte, 0),
        Err(souci) => (souci + "\r\n", 1),
    };
    // Si plus personne n'écoute, il n'y a personne à prévenir.
    let _ = std::io::stdout().write_all(texte.as_bytes());
    ExitCode::from(code)
}

/// Rend ce qu'il faut écrire.
fn faire(demande: &[&str]) -> Rendu<String> {
    match demande {
        ["lire", "AMD"] => adlx::lire().map(|v| lignes(&v)),
        ["lire", "NVIDIA"] => nvapi::lire().map(|v| lignes(&v)),
        ["regler", "AMD", cle, valeur] => adlx::regler(cle, entier(valeur)?).map(|_| String::new()),
        ["regler", "NVIDIA", cle, valeur] => nvapi::regler(cle, entier(valeur)?).map(|_| String::new()),
        ["resolutions", "AMD", edid] => Ok(adlx::resolutions(edid)?.iter().map(|r| format!("{}\t{}\t{}\r\n", r.largeur, r.hauteur, r.frequence)).collect()),
        ["creer", "AMD", edid, l, h, f] => adlx::creer(edid, (entier(l)?, entier(h)?, entier(f)?)).map(|_| String::new()),
        ["enlever", "AMD", edid, l, h, f] => adlx::enlever(edid, (entier(l)?, entier(h)?, entier(f)?)).map(|_| String::new()),
        _ => Err("Demande inconnue.".into()),
    }
}
fn lignes(reglages: &[Reglage]) -> String {
    reglages.iter().map(|r| format!("{}\t{}\t{}\t{}\t{}\r\n", r.cle, r.possible as u8, r.valeur, r.mini, r.maxi)).collect()
}
/// Le message est celui de Windows.
fn entier(texte: &str) -> Rendu<i32> {
    texte.trim().parse().map_err(|_| "Le format de la chaîne d'entrée est incorrect.".to_string())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn ce_qui_est_ecrit() {
        let r = |cle: &str, possible, valeur, mini, maxi| Reglage { cle: cle.into(), possible, valeur, mini, maxi };
        assert_eq!(lignes(&[r("AntiLag", true, 1, 0, 0), r("LimiteFps", false, -5, 20, 1000)]), "AntiLag\t1\t1\t0\t0\r\nLimiteFps\t0\t-5\t20\t1000\r\n");
        assert_eq!(lignes(&[]), "");
    }
    /// Rien de tout ça n'arrive jusqu'au pilote.
    #[test]
    fn demandes_refusees() {
        for d in [&[][..], &["effacer"], &["lire"], &["lire", "Intel"], &["regler", "AMD", "AntiLag"], &["creer", "NVIDIA", "00", "800", "600", "60"], &["creer", "AMD", "00", "800", "600"]] {
            assert_eq!(faire(d), Err("Demande inconnue.".into()), "{d:?}");
        }
        for d in [&["regler", "AMD", "AntiLag", "oui"][..], &["regler", "NVIDIA", "Latence", ""], &["creer", "AMD", "00", "800", "6OO", "60"], &["enlever", "AMD", "00", "800", "600", "99999999999"]] {
            assert_eq!(faire(d), Err("Le format de la chaîne d'entrée est incorrect.".into()), "{d:?}");
        }
        assert_eq!((entier(" 144 "), entier("-1"), entier("+5")), (Ok(144), Ok(-1), Ok(5)));
        assert_eq!(faire(&["regler", "AMD", "Couleur", "1"]), Err("Réglage inconnu : Couleur".into()));
        assert_eq!(faire(&["regler", "NVIDIA", "Couleur", "1"]), Err("Réglage inconnu : Couleur".into()));
    }
    /// Lecture seule, sur une vraie carte AMD : ce que le pilote envoie en ce moment à cet écran.
    #[test]
    #[ignore = "à lancer seul, avec l'EDID de l'écran dans EDID"]
    fn resolution_en_cours() {
        println!("{:?}", adlx::actuelle(&std::env::var("EDID").unwrap()));
    }
}
