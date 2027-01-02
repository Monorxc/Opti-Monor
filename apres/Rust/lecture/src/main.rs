//! Lit ce que Windows sait, sans rien changer et sans droits administrateur.
//!   Lecture.exe graphique          les programmes qui utilisent la carte graphique en ce moment
//!   Lecture.exe graphique <pid>    pareil, un relevé par seconde, tant que le programme <pid> est ouvert
//!   Lecture.exe peripheriques      audio, vidéo et jeux, périphériques système, sorties son et micros
//! Une ligne par élément, colonnes séparées par des tabulations. Chaque relevé se termine par FIN.
//! Il remplace celui écrit en C# (toujours dans la branche main : Application/Lanceur/Lecture.cs) : mêmes commandes, mêmes réponses.
mod base;
mod graphique;
mod peripheriques;

use base::{Arret, Rendu};
use graphique::Graphique;
use std::io::Write;
use std::process::ExitCode;
use std::time::Duration;
use windows::core::Owned;
use windows::Win32::Foundation::WAIT_TIMEOUT;
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

fn main() -> ExitCode {
    let demande: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let mut sortie = std::io::stdout().lock();
    ExitCode::from(match faire(&demande, &mut sortie) {
        Ok(code) => code,
        Err(Arret::PlusPersonne) => 0,
        Err(Arret::Souci(texte)) => {
            let _ = dire(&mut sortie, &format!("ERREUR\t{texte}\r\n"));
            1
        }
    })
}

/// Rend le code de sortie.
fn faire(demande: &[String], sortie: &mut impl Write) -> Rendu<u8> {
    if demande.first().is_some_and(|d| d == "peripheriques") {
        dire(sortie, &peripheriques::lire())?;
        return Ok(0);
    }
    let g = Graphique::ouvrir()?;
    let Some(pid) = demande.get(1) else {
        // Un pourcentage se mesure entre deux moments.
        std::thread::sleep(Duration::from_millis(600));
        dire(sortie, &g.relever())?;
        return Ok(0);
    };
    let pid = entier(pid)?;
    let Ok(parent) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid as u32) }) else { return Ok(1) };
    let parent = unsafe { Owned::new(parent) };
    // Attend une seconde, ou s'arrête tout de suite si l'application se ferme.
    while unsafe { WaitForSingleObject(*parent, 1000) } == WAIT_TIMEOUT {
        dire(sortie, &g.relever())?;
    }
    Ok(0)
}

/// Tout le relevé d'un coup, sans attendre la suite.
fn dire(sortie: &mut impl Write, texte: &str) -> std::io::Result<()> {
    sortie.write_all(texte.as_bytes())?;
    sortie.flush()
}

/// Le numéro d'un programme. Les deux messages sont ceux de Windows.
fn entier(texte: &str) -> Rendu<i32> {
    let texte = texte.trim();
    let chiffres = texte.strip_prefix(['+', '-']).unwrap_or(texte);
    if chiffres.is_empty() || !chiffres.bytes().all(|c| c.is_ascii_digit()) {
        return Err(Arret::Souci("Le format de la chaîne d'entrée est incorrect."));
    }
    texte.parse().map_err(|_| Arret::Souci("La valeur était trop grande ou trop petite pour un Int32."))
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Une sortie que plus personne ne lit.
    struct Fermee;
    impl Write for Fermee {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn numeros() {
        assert_eq!((entier("1234"), entier(" +5 "), entier("-1")), (Ok(1234), Ok(5), Ok(-1)));
        for faux in ["", "abc", "12x", "- 5", "99999999999x"] {
            assert_eq!(entier(faux), Err(Arret::Souci("Le format de la chaîne d'entrée est incorrect.")), "{faux}");
        }
        assert_eq!(entier("99999999999"), Err(Arret::Souci("La valeur était trop grande ou trop petite pour un Int32.")));
    }
    #[test]
    fn plus_personne() {
        assert_eq!(faire(&["peripheriques".into()], &mut Fermee), Err(Arret::PlusPersonne));
    }
}
