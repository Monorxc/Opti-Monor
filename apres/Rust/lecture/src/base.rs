//! Ce qui sert aux deux lectures : écrire une ligne, un nombre, et passer d'un texte de Windows à un texte.
use std::fmt::Display;

/// Pourquoi le programme s'arrête avant la fin.
#[derive(Debug, PartialEq)]
pub enum Arret {
    /// À dire à la personne.
    Souci(&'static str),
    /// Plus personne ne lit ce qu'il écrit.
    PlusPersonne,
}
pub type Rendu<T> = Result<T, Arret>;
impl From<std::io::Error> for Arret {
    fn from(_: std::io::Error) -> Self {
        Arret::PlusPersonne
    }
}

/// Une tabulation ou un retour à la ligne dans un nom couperait la ligne en deux.
fn propre(texte: &str) -> String {
    texte.replace(['\t', '\r', '\n'], " ").trim().to_string()
}
/// Des colonnes séparées par des tabulations.
pub fn ligne(valeurs: &[&dyn Display]) -> String {
    valeurs.iter().map(|v| propre(&v.to_string())).collect::<Vec<_>>().join("\t") + "\r\n"
}
/// « 12.3 ». La moitié va vers le haut, comme avant : 0.25 donne 0.3, et 0.15 donne 0.2 même s'il est gardé en mémoire comme 0.1499999...
pub fn une_decimale(n: f64) -> String {
    format!("{:.1}", n * (1.0 + 2.0 * f64::EPSILON))
}
/// Le texte s'arrête au premier zéro.
pub fn etroit(u: &[u16]) -> String {
    String::from_utf16_lossy(u.split(|c| *c == 0).next().unwrap_or_default())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn lignes() {
        assert_eq!(ligne(&[&"P", &12, &" a\tb\r\nc ", &"", &"é"]), "P\t12\ta b  c\t\té\r\n");
        assert_eq!(ligne(&[&"D", &"sortie", &""]), "D\tsortie\t\r\n");
        assert_eq!((propre("\t x \n"), propre("")), ("x".into(), "".into()));
    }
    /// Ce que répond le format « 0.0 » de .NET pour les mêmes nombres.
    #[test]
    fn nombres() {
        let v = [0.05, 0.15, 0.25, 0.35, 1.15, 2.45, 99.95, 0.0, 12.349999, 0.0499999999, 1234567.85];
        assert_eq!(v.map(une_decimale).join(" "), "0.1 0.2 0.3 0.4 1.2 2.5 100.0 0.0 12.3 0.0 1234567.9");
    }
    #[test]
    fn textes_de_windows() {
        assert_eq!(etroit(&[65, 233, 0, 66]), "Aé");
        assert_eq!(etroit(&[]), "");
    }
}
