//! Les choix de la personne, dans `Donnees\taches\taches.ini`. Écrit à côté puis remplacé : jamais de fichier à moitié écrit.
use std::path::{Path, PathBuf};

pub const RYTHMES: [u32; 4] = [500, 1000, 2000, 4000];
/// Une colonne telle que la personne la veut. Largeur zéro : celle de départ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voulue {
    pub n: usize,
    pub w: f32,
    pub montre: bool,
    /// Cochée par la personne : elle se voit même dans une fenêtre étroite.
    pub force: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    pub theme: usize,
    pub devant: bool,
    /// Entre deux relevés, en millisecondes.
    pub rythme: u32,
    /// La page ouverte la dernière fois.
    pub page: usize,
    /// Gauche, haut, largeur, hauteur, en points de l'écran.
    pub fenetre: Option<[i32; 4]>,
    /// Pour chaque page, la colonne et le sens.
    pub tris: [(usize, bool); 5],
    /// Pour chaque page, l'ordre et la largeur des colonnes ; rien : comme au départ.
    pub colonnes: [Vec<Voulue>; 5],
    /// Les lignes qu'on ne connaît pas (une autre version les a écrites) : elles sont gardées.
    pub autres: Vec<String>,
}
impl Default for Reglages {
    fn default() -> Self {
        Reglages { theme: 0, devant: false, rythme: 1000, page: 0, fenetre: None, tris: [(0, false); 5], colonnes: Default::default(), autres: vec![] }
    }
}
impl Reglages {
    fn fichier(d: &Path) -> PathBuf {
        d.join("taches.ini")
    }
    pub fn lire(d: &Path) -> Reglages {
        Self::de(&std::fs::read_to_string(Self::fichier(d)).unwrap_or_default())
    }
    /// Une valeur absente ou impossible garde celle de départ.
    fn de(s: &str) -> Reglages {
        let mut r = Reglages::default();
        for ligne in s.trim_start_matches('\u{feff}').lines() {
            let Some((k, v)) = ligne.split_once('=') else {
                if !ligne.trim().is_empty() {
                    r.autres.push(ligne.into());
                }
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "theme" => r.theme = v.parse().ok().filter(|n| *n < crate::themes::THEMES.len()).unwrap_or(0),
                "devant" => r.devant = v == "1",
                "rythme" => r.rythme = v.parse().ok().filter(|n| RYTHMES.contains(n)).unwrap_or(1000),
                "page" => r.page = v.parse().ok().filter(|n| *n < 5).unwrap_or(0),
                "fenetre" => r.fenetre = v.split(',').map(|x| x.trim().parse().ok()).collect::<Option<Vec<i32>>>().and_then(|v| <[i32; 4]>::try_from(v).ok()).filter(|f| f[2] > 200 && f[3] > 200),
                _ => {
                    if let Some(n) = k.strip_prefix("colonnes").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 5) {
                        r.colonnes[n] = v.split(',').filter_map(|c| {
                            let m: Vec<u32> = c.split(':').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
                            let [n, w, montre] = m[..] else { return None };
                            (n < 16 && w < 4000).then_some(Voulue { n: n as usize, w: w as f32, montre: montre != 0, force: montre == 2 })
                        }).collect();
                    } else if let Some(n) = k.strip_prefix("tri").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 5) {
                        let (c, i) = v.strip_suffix('-').map_or((v, false), |c| (c, true));
                        r.tris[n] = (c.parse().unwrap_or(0), i);
                    } else {
                        r.autres.push(ligne.into());
                    }
                }
            }
        }
        r
    }
    fn vers(&self) -> String {
        let mut s = format!("theme={}\r\ndevant={}\r\nrythme={}\r\npage={}\r\n", self.theme, self.devant as u8, self.rythme, self.page);
        if let Some(f) = self.fenetre {
            s += &format!("fenetre={},{},{},{}\r\n", f[0], f[1], f[2], f[3]);
        }
        for (n, (c, i)) in self.tris.iter().enumerate() {
            s += &format!("tri{n}={c}{}\r\n", if *i { "-" } else { "" });
        }
        for (n, c) in self.colonnes.iter().enumerate().filter(|c| !c.1.is_empty()) {
            s += &format!("colonnes{n}={}\r\n", c.iter().map(|c| format!("{}:{}:{}", c.n, c.w.round() as u32, if c.force { 2 } else { c.montre as u8 })).collect::<Vec<_>>().join(","));
        }
        for l in &self.autres {
            s += l;
            s += "\r\n";
        }
        s
    }
    pub fn garder(&self, d: &Path) -> std::io::Result<()> {
        self.garder_avec(d, crate::droits::admin())
    }
    /// Avec les droits d'administrateur, le dossier de la personne reste le sien : un programme sans droits pourrait y poser un lien vers un fichier de Windows.
    fn garder_avec(&self, d: &Path, eleve: bool) -> std::io::Result<()> {
        use std::io::Write;
        let (f, neuf) = (Self::fichier(d), d.join("taches.neuf"));
        if eleve && [d, &f, &neuf].iter().any(|p| est_un_lien(p)) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        std::fs::create_dir_all(d)?;
        // Toujours un fichier neuf : jamais écrit à travers ce qui porterait déjà ce nom.
        let _ = std::fs::remove_file(&neuf);
        let ecrire = || std::fs::OpenOptions::new().write(true).create_new(true).open(&neuf)?.write_all(self.vers().as_bytes());
        ecrire().and_then(|()| std::fs::rename(&neuf, f)).inspect_err(|_| drop(std::fs::remove_file(&neuf)))
    }
}
/// Un lien ou une jonction, pas un vrai dossier ni un vrai fichier.
fn est_un_lien(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}
/// Où ce programme range ses données, et où est écrite la langue choisie dans Opti Monor.
/// Livré dans `Application\Lanceur` : `Application\Donnees\taches`. Ailleurs : un dossier `taches` à côté du programme.
/// `chez` : le dossier qui contient `Lanceur`, donné quand Windows nous ouvre depuis « Program Files ».
pub fn places(exe: &Path, chez: Option<&Path>) -> (PathBuf, PathBuf) {
    let d = exe.parent().unwrap_or(exe);
    // Opti Monor a été effacé ou déplacé : les réglages vont dans le dossier de la personne, « Program Files » ne s'écrit pas.
    let secours = || std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Opti Monor"));
    let d = match chez {
        Some(c) if c.is_dir() => c.to_path_buf(),
        Some(_) => secours().unwrap_or(d.into()),
        None => d.to_path_buf(),
    };
    match d.parent().filter(|_| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Lanceur"))) {
        Some(p) => (p.join(r"Donnees\taches"), p.join(r"Donnees\langue.txt")),
        None => (d.join("taches"), d.join(r"taches\langue.txt")),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn aller_retour() {
        let d = std::env::temp_dir().join(format!("opti-taches-reglages-{}", std::process::id()));
        assert_eq!(Reglages::lire(&d), Reglages::default());
        let r = Reglages { theme: 5, devant: true, rythme: 2000, page: 3, fenetre: Some([-1200, 40, 900, 700]), tris: [(2, true), (0, false), (1, true), (0, false), (4, false)], colonnes: [vec![], vec![], vec![Voulue { n: 0, w: 0.0, montre: true, force: false }, Voulue { n: 3, w: 120.0, montre: false, force: false }, Voulue { n: 1, w: 0.0, montre: true, force: true }], vec![], vec![]], autres: vec!["zoom=2".into(), "# à moi".into()] };
        r.garder(&d).unwrap();
        assert_eq!(Reglages::lire(&d), r);
        std::fs::remove_dir_all(&d).unwrap();
        let x = Reglages::de("theme=99\nrythme=3\npage=9\nfenetre=1,2,3\ntri9=1\ntri0=x\ncolonnes0=x:1,99:5:1,1:2\ncolonnes9=0:0:1\n\nabîmé");
        // Une valeur impossible est oubliée ; une ligne inconnue est gardée telle quelle.
        assert_eq!(x, Reglages { autres: vec!["tri9=1".into(), "colonnes9=0:0:1".into(), "abîmé".into()], ..Default::default() });
        assert_eq!(Reglages::de(&x.vers()), x);
    }
    /// Une jonction posée à la place du dossier : élevé, rien n'est écrit au bout.
    #[test]
    fn jamais_a_travers_un_lien() {
        let b = std::env::temp_dir().join(format!("opti-taches-lien-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        let (cible, lien) = (b.join("cible"), b.join("taches"));
        std::fs::create_dir_all(&cible).unwrap();
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&lien).arg(&cible).output().unwrap().status.success());
        assert!(Reglages::default().garder_avec(&lien, true).is_err());
        assert_eq!(std::fs::read_dir(&cible).unwrap().count(), 0);
        // Sans droits, une jonction de la personne reste la sienne.
        Reglages::default().garder_avec(&lien, false).unwrap();
        assert!(cible.join("taches.ini").is_file());
        std::fs::remove_dir(&lien).unwrap();
        std::fs::remove_dir_all(&b).unwrap();
    }
    #[test]
    fn a_leur_place() {
        let v = |a: &str, c: Option<&str>| places(Path::new(a), c.map(Path::new)).0;
        assert_eq!(v(r"D:\Opti\Application\Lanceur\Taches.exe", None), Path::new(r"D:\Opti\Application\Donnees\taches"));
        assert_eq!(v(r"D:\x\Taches.exe", None), Path::new(r"D:\x\taches"));
        assert!(v(r"C:\Program Files\Opti Monor\Gestionnaire\Taches.exe", Some(r"D:\parti\Lanceur")).ends_with(r"Opti Monor\taches"));
    }
}
