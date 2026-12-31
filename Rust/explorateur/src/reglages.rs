//! Les choix de la personne, dans `Donnees\dossiers\dossiers.ini`. Écrit à côté puis remplacé : jamais de fichier à moitié écrit.
use crate::liste::{Par, Tri, PARS};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vue {
    Liste,
    Icones,
    Grandes,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    pub theme: usize,
    pub vue: Vue,
    pub tri: Tri,
    pub apercu: bool,
    /// `None` : comme dans l'Explorateur de Windows.
    pub caches: Option<bool>,
    /// Gauche, haut, largeur, hauteur, en points de l'écran.
    pub fenetre: Option<[i32; 4]>,
    /// Un dossier que Windows nous passe s'ouvre dans une fenêtre de plus, au lieu d'un onglet.
    pub de_plus: bool,
    pub epingles: Vec<PathBuf>,
}
impl Default for Reglages {
    fn default() -> Self {
        Reglages { theme: 0, vue: Vue::Liste, tri: Tri { par: Par::Nom, inverse: false }, apercu: false, caches: None, fenetre: None, de_plus: false, epingles: vec![] }
    }
}
const PAR: [&str; 4] = ["nom", "date", "genre", "taille"];
impl Reglages {
    fn fichier(d: &Path) -> PathBuf {
        d.join("dossiers.ini")
    }
    pub fn lire(d: &Path) -> Reglages {
        Self::de(&std::fs::read_to_string(Self::fichier(d)).unwrap_or_default())
    }
    /// Une valeur absente ou impossible garde celle de départ.
    fn de(s: &str) -> Reglages {
        let mut r = Reglages::default();
        for (k, v) in s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
            match (k.trim(), v.trim()) {
                ("theme", v) => r.theme = v.parse().ok().filter(|n| *n < crate::themes::THEMES.len()).unwrap_or(0),
                ("vue", "icones") => r.vue = Vue::Icones,
                ("vue", "grandes") => r.vue = Vue::Grandes,
                ("tri", v) => {
                    let (p, i) = v.strip_suffix('-').map_or((v, false), |p| (p, true));
                    if let Some(n) = PAR.iter().position(|x| *x == p) {
                        r.tri = Tri { par: PARS[n], inverse: i };
                    }
                }
                ("apercu", v) => r.apercu = v == "1",
                ("fenetre-de-plus", v) => r.de_plus = v == "1",
                ("caches", v) => r.caches = Some(v == "1"),
                ("fenetre", v) => r.fenetre = v.split(',').map(|x| x.trim().parse().ok()).collect::<Option<Vec<i32>>>().and_then(|v| <[i32; 4]>::try_from(v).ok()).filter(|f| f[2] > 200 && f[3] > 200),
                ("garde", v) => r.epingles.extend(crate::chemins::net(Path::new(v))),
                _ => {}
            }
        }
        r
    }
    fn vers(&self) -> String {
        let oui = |b: bool| b as u8;
        let mut s = format!("theme={}\r\nvue={}\r\ntri={}{}\r\napercu={}\r\n", self.theme, ["liste", "icones", "grandes"][self.vue as usize], PAR.get(self.tri.par as usize).unwrap_or(&"nom"), if self.tri.inverse { "-" } else { "" }, oui(self.apercu));
        if let Some(c) = self.caches {
            s += &format!("caches={}\r\n", oui(c));
        }
        if let Some(f) = self.fenetre {
            s += &format!("fenetre={},{},{},{}\r\n", f[0], f[1], f[2], f[3]);
        }
        if self.de_plus {
            s += "fenetre-de-plus=1\r\n";
        }
        for p in &self.epingles {
            s += &format!("garde={}\r\n", p.display());
        }
        s
    }
    pub fn garder(&self, d: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(d)?;
        let (f, neuf) = (Self::fichier(d), d.join("dossiers.neuf"));
        std::fs::write(&neuf, self.vers()).and_then(|_| std::fs::rename(&neuf, f)).inspect_err(|_| drop(std::fs::remove_file(&neuf)))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn aller_retour() {
        let b = crate::liste::essais::Bac::new("reglages");
        assert_eq!(Reglages::lire(&b.0), Reglages::default());
        let r = Reglages { theme: 3, de_plus: true, vue: Vue::Grandes, tri: Tri { par: Par::Taille, inverse: true }, apercu: true, caches: Some(false), fenetre: Some([-1200, 40, 900, 700]), epingles: vec!["D:\\Été = a".into(), "\\\\serveur\\partage\\x".into()] };
        r.garder(&b.0.join("neuf")).unwrap();
        assert_eq!(Reglages::lire(&b.0.join("neuf")), r);
        let l = Reglages::de("theme=99\nvue=x\ntri=rien\nfenetre=1,2,3\ngarde=bonjour\nabîmé");
        assert_eq!(l, Reglages::default());
    }
}
