//! Ce que la barre lit chez Opti Monor et TrayCompact. Elle n'y écrit que la demande de changer de mode.
use crate::langue::{t, tf};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Batterie {
    pub nom: String,
    pub genre: String,
    pub pourcent: i32,
    pub charge: bool,
    /// Secondes depuis 1970.
    pub mesure: i64,
}

/// Le fichier `batteries.tsv` d'Opti Monor : nom, genre, pourcentage, en charge, date, source, marques.
/// Un appareil oublié depuis une semaine ne compte plus, comme dans Opti Monor.
pub fn batteries(texte: &str, maintenant: i64) -> Vec<Batterie> {
    texte
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            let b = Batterie { nom: c.first()?.to_string(), genre: c.get(1)?.to_string(), pourcent: c.get(2)?.parse().ok()?, charge: *c.get(3)? == "1", mesure: c.get(4)?.parse().ok()? };
            (maintenant - b.mesure < 7 * 86400 && (0..=100).contains(&b.pourcent)).then_some(b)
        })
        .collect()
}

/// Demande un mode à Opti Monor, par le même fichier que le menu de son icône : elle montre ce qui va changer, et attend la réponse.
/// Rend le programme à ouvrir : la 1.11.x si elle est ouverte, sinon la dernière qui a tenu la fenêtre, sinon celle du dossier.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn demander_un_mode(opti: &Path, jeu: bool, ouverte: impl Fn(&Path) -> bool) -> std::io::Result<PathBuf> {
    let (d, ancienne) = (opti.join("Application\\Donnees"), opti.join("Opti Monor.exe"));
    let neuf = d.join(format!("raccourci.json.{}", std::process::id()));
    let r = std::fs::write(&neuf, format!("{{\"Action\":\"{}\"}}", if jeu { "Jeu" } else { "Bureau" })).and_then(|_| std::fs::rename(&neuf, d.join("raccourci.json")));
    if r.is_err() {
        let _ = std::fs::remove_file(&neuf);
    }
    r?;
    if ouverte(&ancienne) {
        return Ok(ancienne);
    }
    let autre = lire(&d.join("fenetre.txt")).map(|t| PathBuf::from(t.trim_start_matches('\u{feff}').trim()));
    Ok(autre.filter(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("OptiMonorRust.exe")) && a.is_file()).unwrap_or_else(|| application(opti)))
}

/// Un profil de TrayCompact, dans ses propres unités (pixels à 100 %).
#[derive(Clone, Debug, PartialEq)]
pub struct Profil {
    pub nom: String,
    pub barre: f32,
    pub icones: f32,
    pub ecart: f32,
}

impl Profil {
    fn borne(mut self) -> Profil {
        self.barre = self.barre.clamp(32.0, 64.0);
        self.icones = self.icones.clamp(14.0, 32.0);
        self.ecart = self.ecart.clamp(18.0, 32.0);
        self
    }
    /// Les icônes des programmes font la moitié de la barre, comme dans Windows et TrayCompact.
    pub fn programme(&self) -> f32 {
        self.barre / 2.0
    }
}

/// Le réglage en cours, puis les profils enregistrés.
pub fn tailles(ini: &str) -> (Profil, Vec<Profil>) {
    let mut lus: Vec<(String, Profil)> = vec![];
    let vide = || Profil { nom: String::new(), barre: 48.0, icones: 16.0, ecart: 24.0 };
    for l in ini.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(s) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            lus.push((s.to_string(), vide()));
        } else if let (Some((k, v)), Some((_, p))) = (l.split_once('='), lus.last_mut()) {
            let n = v.trim().parse::<f32>().ok();
            match (k.trim(), n) {
                ("Nom", _) => p.nom = v.trim().trim_matches('"').to_string(),
                ("Barre", Some(n)) => p.barre = n,
                ("Icones", Some(n)) => p.icones = n,
                ("Ecart", Some(n)) => p.ecart = n,
                _ => {}
            }
        }
    }
    let actuel = lus.iter().find(|(s, _)| s == "TrayCompact").map_or_else(vide, |(_, p)| p.clone()).borne();
    let profils = lus.into_iter().filter(|(s, p)| s.starts_with("Profil ") && !p.nom.is_empty()).map(|(_, p)| p.borne()).collect();
    (actuel, profils)
}

/// TrayCompact écrit en Unicode de Windows (UTF-16), Opti Monor en UTF-8.
pub fn lire(f: &Path) -> Option<String> {
    let o = std::fs::read(f).ok()?;
    if o.starts_with(&[0xff, 0xfe]) {
        let u: Vec<u16> = o[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Some(String::from_utf16_lossy(&u));
    }
    Some(String::from_utf8_lossy(&o).into_owned())
}

const PROGRAMMES: [&str; 2] = ["OptiMonorRust.exe", "Opti Monor.exe"];
/// L'application à ouvrir : la version en Rust si elle est dans le dossier, sinon la 1.11.x.
pub fn application(opti: &Path) -> PathBuf {
    let v = PROGRAMMES.map(|n| opti.join(n));
    v.iter().find(|f| f.is_file()).unwrap_or(&v[0]).clone()
}
/// Le dossier d'Opti Monor (celui de son programme), cherché en remontant depuis la barre.
pub fn dossier_opti(depuis: &Path) -> Option<PathBuf> {
    depuis.ancestors().flat_map(|a| [a.join("MODE JEU"), a.to_path_buf()]).find(|d| application(d).is_file() && d.join("Application").is_dir())
}

pub const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
pub const MOIS_COURTS: [&str; 12] = ["janv.", "févr.", "mars", "avril", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
pub const JOURS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];

/// 0 pour lundi, 6 pour dimanche.
pub fn jour_semaine(a: i32, m: u32, j: u32) -> usize {
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let a = if m < 3 { a - 1 } else { a };
    ((a + a / 4 - a / 100 + a / 400 + t[m as usize - 1] + j as i32 + 6).rem_euclid(7)) as usize
}
pub fn jours_du_mois(a: i32, m: u32) -> u32 {
    match m {
        2 if a % 4 == 0 && (a % 100 != 0 || a % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// « il y a 3 min », pour dire l'âge d'une mesure.
pub fn age(secondes: i64) -> String {
    match secondes.max(0) / 60 {
        0..=1 => t("à l'instant").into(),
        m @ 2..=59 => tf("il y a %1 min", &[&m.to_string()]),
        m @ 60..=1439 => tf("il y a %1 h", &[&(m / 60).to_string()]),
        m => tf("il y a %1 j", &[&(m / 1440).to_string()]),
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn demande_de_mode() {
        let d = std::env::temp_dir().join(format!("barre-mode-{}", std::process::id()));
        let donnees = d.join("Application\\Donnees");
        std::fs::create_dir_all(&donnees).unwrap();
        assert!(dossier_opti(&donnees).is_none(), "un dossier sans programme");
        assert_eq!(demander_un_mode(&d, true, |_| false).unwrap(), d.join("OptiMonorRust.exe"));
        std::fs::write(d.join("Opti Monor.exe"), "").unwrap();
        assert_eq!((demander_un_mode(&d, true, |_| false).unwrap(), dossier_opti(&donnees)), (d.join("Opti Monor.exe"), Some(d.clone())));
        assert_eq!(std::fs::read_to_string(donnees.join("raccourci.json")).unwrap(), r#"{"Action":"Jeu"}"#);
        let rust = d.join("OptiMonorRust.exe");
        std::fs::write(&rust, "").unwrap();
        std::fs::write(donnees.join("fenetre.txt"), rust.to_str().unwrap()).unwrap();
        assert_eq!((demander_un_mode(&d, false, |_| false).unwrap(), demander_un_mode(&d, false, |_| true).unwrap()), (rust, d.join("Opti Monor.exe")));
        assert_eq!(std::fs::read_to_string(donnees.join("raccourci.json")).unwrap(), r#"{"Action":"Bureau"}"#);
        // Sans la 1.11.x : la version en Rust suffit.
        std::fs::remove_file(d.join("Opti Monor.exe")).unwrap();
        std::fs::remove_file(donnees.join("fenetre.txt")).unwrap();
        assert_eq!((demander_un_mode(&d, true, |_| false).unwrap(), dossier_opti(&donnees)), (d.join("OptiMonorRust.exe"), Some(d.clone())));
        std::fs::remove_dir_all(&d).unwrap();
        assert!(demander_un_mode(&d, true, |_| false).is_err(), "sans Opti Monor");
    }
    #[test]
    fn batteries_du_vrai_fichier() {
        let t = "PRO X2\tsouris\t74\t0\t1000000\tG HUB\tL.\nManette\tmanette\t100\t1\t1000000\tOpti Monor\t.\nVieux\tcasque\t50\t0\t1000\tx\t.\nabîmée\tcasque\n";
        let b = batteries(t, 1_000_060);
        assert_eq!(b.len(), 2);
        assert_eq!((b[0].nom.as_str(), b[0].pourcent, b[0].charge), ("PRO X2", 74, false));
        assert!(b[1].charge);
    }
    #[test]
    fn profils_de_traycompact() {
        let t = "\u{feff}[TrayCompact]\r\nEcart=24\r\nBarre=40\r\nIcones=16\r\n[Profil 1]\r\nNom=\"Normal\"\r\nEcart=24\r\nBarre=48\r\nIcones=16\r\n[Profil 2]\r\nNom=\"Énorme\"\r\nBarre=900\r\n";
        let (a, p) = tailles(t);
        assert_eq!((a.barre, a.icones, a.ecart, a.programme()), (40.0, 16.0, 24.0, 20.0));
        assert_eq!(p.iter().map(|p| p.nom.as_str()).collect::<Vec<_>>(), ["Normal", "Énorme"]);
        assert_eq!(p[1].barre, 64.0, "une valeur folle est ramenée dans les bornes");
        assert_eq!(tailles("").0.barre, 48.0, "sans TrayCompact : la taille de Windows");
    }
    #[test]
    fn calendrier() {
        assert_eq!(jour_semaine(2026, 12, 27), 6);
        assert_eq!(jour_semaine(2024, 2, 29), 3);
        assert_eq!(jour_semaine(2027, 1, 1), 4);
        assert_eq!((jours_du_mois(2024, 2), jours_du_mois(2100, 2), jours_du_mois(2026, 12)), (29, 28, 31));
    }
    #[test]
    fn ages() {
        assert_eq!([age(-5), age(30), age(600), age(7300), age(200_000)], ["à l'instant", "à l'instant", "il y a 10 min", "il y a 2 h", "il y a 2 j"]);
    }
}
