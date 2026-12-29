//! Les choix de la personne, dans `Donnees\musique.json`. Écrit à côté puis remplacé : jamais de fichier à moitié écrit.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    Paroles,
    Touches,
    Couleurs,
    Egaliseur,
    Fondu,
    Cinema,
}
pub const MODULES: [Module; 6] = [Module::Paroles, Module::Touches, Module::Couleurs, Module::Egaliseur, Module::Fondu, Module::Cinema];
const NOMS: [&str; 6] = ["paroles", "touches", "couleurs", "egaliseur", "fondu", "cinema"];

#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    pub theme: usize,
    pub volume: f32,
    pub hasard: bool,
    pub repeter: u8,
    pub allumes: [bool; 6],
    pub economie: bool,
    pub bandes: [f32; 10],
    /// En secondes.
    pub fondu: u32,
    /// En kilobits : 96, 160 ou 320.
    pub qualite: u32,
    pub dossier: Option<PathBuf>,
    pub cinema: u8,
    /// Gauche, haut, largeur, hauteur, en points de l'écran.
    pub fenetre: Option<[i32; 4]>,
    pub compte: bool,
    /// Spotify joué par Soloist, son moteur officiel. Sinon : par librespot.
    pub officiel: bool,
}
impl Default for Reglages {
    fn default() -> Self {
        Reglages { theme: 0, volume: 0.6, hasard: false, repeter: 0, allumes: [false, true, true, false, false, true], economie: false, bandes: [0.0; 10], fondu: 6, qualite: 160, dossier: None, cinema: 0, fenetre: None, compte: false, officiel: true }
    }
}
impl Reglages {
    pub fn allume(&self, m: Module) -> bool {
        self.allumes[m as usize]
    }
    fn fichier(d: &Path) -> PathBuf {
        d.join("musique.json")
    }
    pub fn lire(d: &Path) -> Reglages {
        std::fs::read(Self::fichier(d)).ok().and_then(|o| serde_json::from_slice(&o).ok()).map(|v| Self::de(&v)).unwrap_or_default()
    }
    /// Une valeur absente ou impossible garde celle de départ.
    fn de(v: &Value) -> Reglages {
        let d = Reglages::default();
        let n = |c: &str| v[c].as_f64().filter(|x| x.is_finite());
        let oui = |c: &str, d: bool| v[c].as_bool().unwrap_or(d);
        let mut r = Reglages {
            theme: n("theme").map_or(d.theme, |x| x as usize).min(crate::themes::THEMES.len() - 1),
            volume: n("volume").map_or(d.volume, |x| x as f32).clamp(0.0, 1.0),
            hasard: oui("hasard", d.hasard),
            repeter: n("repeter").map_or(0, |x| x as u8).min(2),
            economie: oui("economie", d.economie),
            fondu: n("fondu").map_or(d.fondu, |x| x as u32).clamp(2, 12),
            qualite: n("qualite").map(|x| x as u32).filter(|q| [96, 160, 320].contains(q)).unwrap_or(d.qualite),
            dossier: v["dossier"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from),
            cinema: n("cinema").map_or(0, |x| x as u8).min(2),
            compte: oui("compte", false),
            // Déjà connecté avant que Soloist existe ici : rien ne change sans qu'on le demande.
            officiel: match v["moteur"].as_str() {
                Some(m) => m != "librespot",
                None => !oui("compte", false),
            },
            ..d
        };
        for (i, nom) in NOMS.iter().enumerate() {
            r.allumes[i] = v["modules"][nom].as_bool().unwrap_or(r.allumes[i]);
        }
        for (i, b) in r.bandes.iter_mut().enumerate() {
            *b = v["bandes"][i].as_f64().filter(|x| x.is_finite()).map_or(0.0, |x| x as f32).clamp(-12.0, 12.0);
        }
        let f: Vec<i32> = v["fenetre"].as_array().into_iter().flatten().filter_map(|x| x.as_i64()).map(|x| x as i32).collect();
        r.fenetre = <[i32; 4]>::try_from(f).ok().filter(|f| f[2] > 200 && f[3] > 200);
        r
    }
    fn vers(&self) -> Value {
        let modules: serde_json::Map<String, Value> = NOMS.iter().zip(self.allumes).map(|(n, a)| (n.to_string(), a.into())).collect();
        json!({"theme": self.theme, "volume": (self.volume * 1000.0).round() / 1000.0, "hasard": self.hasard, "repeter": self.repeter, "modules": modules, "economie": self.economie, "bandes": self.bandes, "fondu": self.fondu, "qualite": self.qualite, "dossier": self.dossier.as_ref().map(|d| d.to_string_lossy()), "cinema": self.cinema, "fenetre": self.fenetre, "compte": self.compte, "moteur": if self.officiel { "soloist" } else { "librespot" }})
    }
    pub fn garder(&self, d: &Path) -> std::io::Result<()> {
        ecrire(&Self::fichier(d), &serde_json::to_vec_pretty(&self.vers())?)
    }
}
pub fn ecrire(f: &Path, o: &[u8]) -> std::io::Result<()> {
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d)?;
    }
    let neuf = f.with_extension("neuf");
    let r = std::fs::write(&neuf, o).and_then(|_| std::fs::rename(&neuf, f));
    if r.is_err() {
        let _ = std::fs::remove_file(&neuf);
    }
    r
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn aller_retour() {
        let d = std::env::temp_dir().join(format!("opti-musique-reglages-{}", std::process::id()));
        assert_eq!(Reglages::lire(&d), Reglages::default());
        let mut r = Reglages { theme: 3, volume: 0.25, hasard: true, repeter: 2, economie: true, qualite: 320, dossier: Some("D:\\Sons".into()), fenetre: Some([-1200, 40, 900, 700]), cinema: 1, officiel: false, ..Default::default() };
        r.allumes[0] = true;
        r.bandes[4] = -3.5;
        r.garder(&d).unwrap();
        assert_eq!(Reglages::lire(&d), r);
        std::fs::write(d.join("musique.json"), r#"{"theme":99,"volume":-4,"qualite":5,"bandes":[80,"x"],"fenetre":[1,2,3]}"#).unwrap();
        let l = Reglages::lire(&d);
        assert_eq!((l.theme, l.volume, l.qualite, l.bandes[0], l.bandes[1], l.fenetre), (5, 0.0, 160, 12.0, 0.0, None));
        for (json, officiel) in [(r#"{"compte":true}"#, false), (r#"{"compte":false}"#, true), (r#"{"compte":true,"moteur":"soloist"}"#, true), (r#"{"moteur":"librespot"}"#, false)] {
            std::fs::write(d.join("musique.json"), json).unwrap();
            assert_eq!(Reglages::lire(&d).officiel, officiel, "{json}");
        }
        std::fs::write(d.join("musique.json"), "{abîmé").unwrap();
        assert_eq!(Reglages::lire(&d), Reglages::default());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
