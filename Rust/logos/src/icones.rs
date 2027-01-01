//! Garde les icônes à côté de l'horloge toujours visibles, quand c'est demandé dans l'onglet « Barre des tâches ».
//! Windows 11 retient un choix par icône (IsPromoted) et suit tout de suite ce qui change. Windows 10 n'en a qu'un pour toutes (EnableAutoTray).
//! Ce qui a été changé est noté dans Donnees\icones.tsv, avec la valeur d'avant, vide s'il n'y en avait pas. Tant que ce fichier existe, l'option est active.
use crate::base;
use crate::registre::Cle;
use std::path::Path;

const VALEUR: &str = "IsPromoted";
const TOUTES: &str = "EnableAutoTray";
/// Les essais donnent un autre endroit du registre.
pub struct Endroit {
    pub cle: String,
    pub ancienne: String,
}
impl Default for Endroit {
    fn default() -> Self {
        Endroit { cle: "Control Panel\\NotifyIconSettings".into(), ancienne: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer".into() }
    }
}
impl Endroit {
    fn ouvrir(&self, nom: &str, ecrire: bool) -> Option<Cle> {
        if nom == TOUTES { Cle::moi(&self.ancienne, ecrire) } else { Cle::moi(&format!("{}\\{nom}", self.cle), ecrire) }
    }
    /// Combien il y a d'icônes connues : quand ce nombre n'a pas bougé, il n'y a rien à regarder.
    pub fn compter(&self) -> u32 {
        Cle::moi(&self.cle, false).map_or(0, |c| c.combien())
    }
    /// `toutes` : l'option vient d'être activée, même les icônes cachées à la main se montrent. Sinon, seulement celles que Windows voit pour la première fois : si tu en caches une ensuite, elle reste cachée. Rend combien ont changé.
    pub fn montrer(&self, fichier: &Path, toutes: bool) -> std::io::Result<usize> {
        seul(|| {
            if !toutes && !fichier.is_file() {
                return Ok(0);
            }
            let mut avant = lire(fichier);
            let mut a_faire = vec![];
            if let Some(racine) = Cle::moi(&self.cle, false) {
                for nom in racine.dedans() {
                    let Some(icone) = self.ouvrir(&nom, false) else { continue };
                    let v = icone.nombre(VALEUR);
                    if v != Some(1) && (v.is_none() || toutes) {
                        a_faire.push((nom, v));
                    }
                }
            } else if toutes {
                let v = Cle::moi(&self.ancienne, false).and_then(|c| c.nombre(TOUTES));
                if v != Some(0) {
                    a_faire.push((TOUTES.into(), v));
                }
            }
            for (nom, v) in &a_faire {
                if !avant.iter().any(|a| a.0 == *nom) {
                    avant.push((nom.clone(), v.map_or(String::new(), |v| v.to_string())));
                }
            }
            if toutes || !a_faire.is_empty() {
                // D'abord la note, puis le changement : il pourra toujours être annulé.
                if let Some(d) = fichier.parent() {
                    std::fs::create_dir_all(d)?;
                }
                base::poser(fichier, avant.iter().map(|(n, v)| format!("{n}\t{v}\r\n")).collect::<String>().as_bytes())?;
            }
            for (nom, _) in &a_faire {
                self.poser(nom, Some((nom != TOUTES) as i32));
            }
            Ok(a_faire.len())
        })
    }
    /// Tout redevient comme avant, sauf ce que tu as changé toi-même entre-temps.
    pub fn rendre(&self, fichier: &Path) -> std::io::Result<usize> {
        seul(|| {
            let mut faits = 0;
            for (nom, avant) in lire(fichier) {
                let toutes = nom == TOUTES;
                let ici = self.ouvrir(&nom, false).and_then(|c| c.nombre(if toutes { TOUTES } else { VALEUR }));
                if ici == Some(!toutes as i32) {
                    self.poser(&nom, avant.trim().parse().ok());
                    faits += 1;
                }
            }
            match std::fs::remove_file(fichier) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(faits),
            }
        })
    }
    fn poser(&self, nom: &str, v: Option<i32>) {
        // Introuvable : Windows vient de l'oublier.
        if let Some(c) = self.ouvrir(nom, true) {
            c.poser(if nom == TOUTES { TOUTES } else { VALEUR }, v);
        }
    }
}
fn lire(fichier: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    for l in base::lire_texte(fichier, 0).unwrap_or_default().lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() == 2 && !c[0].is_empty() && !v.iter().any(|x| x.0 == c[0]) {
            v.push((c[0].into(), c[1].into()));
        }
    }
    v
}
/// L'application et le programme des logos peuvent s'en occuper au même moment.
fn seul(action: impl FnOnce() -> std::io::Result<usize>) -> std::io::Result<usize> {
    crate::verrou::tour("OptiMonor.Icones", 5000, action).unwrap_or(Ok(0))
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::base::{large, p};
    use windows::Win32::System::Registry::*;
    /// À part dans le registre, jamais les vraies icônes.
    #[test]
    fn montrees_puis_rendues() {
        let racine = format!("Software\\OptiMonorEssai{}", std::process::id());
        let creer = |nom: &str, v: Option<i32>| unsafe {
            let mut k = HKEY::default();
            RegCreateKeyExW(HKEY_CURRENT_USER, p(&large(&format!("{racine}\\{nom}"))), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut k, None).ok().unwrap();
            let _ = RegCloseKey(k);
            Cle::moi(&format!("{racine}\\{nom}"), true).unwrap().poser(VALEUR, v);
        };
        let voir = |e: &Endroit| ["a", "b", "c", "d"].map(|n| e.ouvrir(n, false).and_then(|c| c.nombre(VALEUR)));
        let d = std::env::temp_dir().join(format!("opti-logos-icones-{}", std::process::id()));
        let (f, e) = (d.join("icones.tsv"), Endroit { cle: racine.clone(), ancienne: format!("{racine}-rien") });
        creer("a", Some(1));
        creer("b", Some(0));
        creer("c", None);
        assert_eq!((e.montrer(&f, false).unwrap(), f.exists()), (0, false), "l'option n'est pas activée");
        assert_eq!((e.compter(), e.montrer(&f, true).unwrap(), voir(&e)), (3, 2, [Some(1), Some(1), Some(1), None]));
        // Une nouvelle icône se montre, une icône cachée ensuite à la main reste cachée.
        creer("d", None);
        e.poser("b", Some(0));
        assert_eq!((e.montrer(&f, false).unwrap(), voir(&e)), (1, [Some(1), Some(0), Some(1), Some(1)]));
        assert_eq!((e.rendre(&f).unwrap(), voir(&e), f.exists()), (2, [Some(1), Some(0), None, None], false), "tout redevient comme avant");
        assert_eq!(e.rendre(&f).unwrap(), 0);
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, p(&large(&racine))).ok().unwrap() };
        std::fs::remove_dir_all(d).unwrap();
    }
}
