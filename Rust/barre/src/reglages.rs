//! Tout ce qui se choisit, gardé dans `barre.ini`, une ligne par réglage (`Nom=valeur`, sans section).
use crate::donnees::lire;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Genre {
    Mode,
    Programmes,
    Musique,
    Systeme,
    Batteries,
    Avis,
    Heure,
}
use Genre::*;

impl Genre {
    pub const TOUS: [Genre; 7] = [Mode, Programmes, Musique, Systeme, Batteries, Avis, Heure];
    pub fn nom(self) -> &'static str {
        match self {
            Mode => "Mode Jeu ou Bureautique",
            Programmes => "Programmes",
            Musique => "Musique",
            Systeme => "Processeur, mémoire…",
            Batteries => "Batteries",
            Avis => "Icônes près de l'heure",
            Heure => "Date et heure",
        }
    }
    fn cle(self) -> String {
        format!("{self:?}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cote {
    Gauche,
    Milieu,
    Droite,
}

/// Un îlot : où il va, et s'il est montré. L'ordre de la liste est l'ordre à l'écran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub genre: Genre,
    pub cote: Cote,
    pub montre: bool,
    /// Sa propre couleur, dans la même liste que celle de la barre ; 0 : la même que la barre.
    pub couleur: u8,
}

macro_rules! champs {
    ($($nom:ident $defaut:literal $mini:literal $maxi:literal),* $(,)?) => {
        /// Un réglage en nombre entier ; 0 et 1 pour non et oui.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Champ { $($nom),* }
        /// Champ, nom dans le fichier, valeur de départ, bornes.
        pub const CHAMPS: &[(Champ, &str, i32, i32, i32)] = &[$((Champ::$nom, stringify!($nom), $defaut, $mini, $maxi)),*];
    };
}
champs! {
    // Écrans
    Remplacer 0 0 1, Explorateur 0 0 1, Tous 0 0 1, Siennes 0 0 1,
    // Allure
    Centre 0 0 1, Haut 0 0 1, Ecran 0 0 3, Verre 20 0 100, Couleur 0 0 8, Colle 0 0 1, Cacher 0 0 2,
    Hauteur 0 0 64, Icones 100 70 140, Jour 8 2 24, Rond 100 20 100,
    // Programmes
    Demarrer 1 0 1, Rechercher 1 0 1, Taches 1 0 1, Bureau 0 0 1,
    Epingles 1 0 1, Noms 0 0 2, Apercus 1 0 1, Delai 250 0 1000, Large 150 60 240,
    // Mesures
    Processeur 1 0 1, Graphique 1 0 1, Memoire 1 0 1, Hertz 0 0 1,
    Mesures 0 0 2, Piles 0 0 2, Morceau 1 0 2, Etat 0 0 1,
    Jourdate 1 0 1, Secondes 0 0 1, Rapides 1 0 1,
    Etats 1 0 1, Cloche 1 0 1, Milieu 0 0 3,
    // Recherche
    Recherche 0 0 1, Web 0 0 3, Raccourci 0 0 1,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    fichier: PathBuf,
    v: Vec<i32>,
    /// Un profil de TrayCompact ; rien : le réglage en cours de TrayCompact.
    pub profil: Option<String>,
    pub ilots: Vec<Pose>,
    /// Programmes épinglés, dans l'ordre. Rien : ceux de la barre de Windows.
    pub epingles: Option<Vec<String>>,
    /// Le programme qui ouvre les dossiers. Rien : l'Explorateur de Windows.
    pub dossiers: Option<String>,
}

fn poses_de_depart() -> Vec<Pose> {
    Genre::TOUS.map(|genre| Pose { genre, cote: match genre { Mode | Programmes => Cote::Gauche, Musique => Cote::Milieu, _ => Cote::Droite }, montre: true, couleur: 0 }).to_vec()
}

/// Change seulement « remplacer la barre de Windows », sans toucher au reste : pour le secours et les commandes.
/// `partout` : Windows a une barre sur chaque écran, la nôtre s'ouvre donc aussi sur chacun.
pub fn ecrire_remplacer(oui: bool, partout: bool) -> bool {
    let mut r = Reglages::lire(crate::lieux::reglages());
    if partout {
        r.mettre(Champ::Tous, 1);
    }
    r.mettre(Champ::Remplacer, oui as i32);
    r.garder().map_err(|e| crate::noter(&format!("réglages non gardés : {e}"))).is_ok()
}

impl Reglages {
    pub fn lire(fichier: PathBuf) -> Reglages {
        // Les choix faits avec les premiers essais, quand le fichier avait un autre nom.
        let t = lire(&fichier).or_else(|| lire(&fichier.with_file_name("essai.ini"))).unwrap_or_default();
        Reglages::depuis(&t, fichier)
    }
    pub fn depuis(t: &str, fichier: PathBuf) -> Reglages {
        let v = |k: &str| t.lines().find_map(|l| l.split_once('=').filter(|x| x.0 == k).map(|x| x.1.trim().to_string()));
        let mut ilots: Vec<Pose> = vec![];
        for p in v("Ilots").unwrap_or_default().split(',').filter_map(lire_pose) {
            if !ilots.iter().any(|x| x.genre == p.genre) {
                ilots.push(p);
            }
        }
        // Un îlot apparu dans une nouvelle version prend sa place de départ.
        for p in poses_de_depart() {
            if !ilots.iter().any(|x| x.genre == p.genre) {
                let apres = ilots.iter().rposition(|x| x.cote == p.cote).map_or(ilots.len(), |n| n + 1);
                ilots.insert(apres, p);
            }
        }
        ilots.sort_by_key(|p| p.cote as u8);
        Reglages {
            v: CHAMPS.iter().map(|c| v(c.1).and_then(|v| v.parse().ok()).unwrap_or(c.2).clamp(c.3, c.4)).collect(),
            profil: v("Profil").filter(|p| !p.is_empty()),
            epingles: v("ProgrammesEpingles").map(|e| e.split('|').filter(|s| !s.is_empty()).map(str::to_string).collect()),
            dossiers: v("Dossiers").filter(|d| !d.is_empty()),
            ilots,
            fichier,
        }
    }
    pub fn texte(&self) -> String {
        let mut t: String = CHAMPS.iter().zip(&self.v).map(|(c, v)| format!("{}={v}\n", c.1)).collect();
        t += &format!("Profil={}\n", self.profil.as_deref().unwrap_or(""));
        let poses: Vec<String> = self.ilots.iter().map(|p| format!("{}{}:{}{}", if p.montre { "" } else { "-" }, ["g", "m", "d"][p.cote as usize], p.genre.cle(), if p.couleur > 0 { format!(":{}", p.couleur) } else { String::new() })).collect();
        t += &format!("Ilots={}\n", poses.join(","));
        if let Some(e) = &self.epingles {
            t += &format!("ProgrammesEpingles={}\n", e.join("|"));
        }
        if let Some(d) = &self.dossiers {
            t += &format!("Dossiers={d}\n");
        }
        t
    }
    pub fn garder(&self) -> std::io::Result<()> {
        // D'abord à côté, puis à sa place : une coupure au mauvais moment ne vide pas les réglages.
        let a_cote = self.fichier.with_extension("ini.neuf");
        std::fs::write(&a_cote, self.texte())?;
        // Un antivirus ou un autre programme le lit peut-être en ce moment : un instant suffit.
        let mut r = std::fs::rename(&a_cote, &self.fichier);
        for _ in 0..10 {
            if r.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
            r = std::fs::rename(&a_cote, &self.fichier);
        }
        r
    }
    pub fn de(&self, c: Champ) -> i32 {
        self.v[c as usize]
    }
    pub fn oui(&self, c: Champ) -> bool {
        self.de(c) != 0
    }
    pub fn mettre(&mut self, c: Champ, v: i32) {
        let b = CHAMPS[c as usize];
        self.v[c as usize] = v.clamp(b.3, b.4);
    }
    /// Tout comme au premier jour, sauf les programmes épinglés et la place prise à la barre de Windows.
    pub fn remettre(&mut self) {
        let gardes = [Champ::Remplacer, Champ::Explorateur, Champ::Tous].map(|c| (c, self.de(c)));
        self.v = CHAMPS.iter().map(|c| c.2).collect();
        gardes.iter().for_each(|(c, v)| self.mettre(*c, *v));
        self.profil = None;
        self.ilots = poses_de_depart();
    }
    pub fn pose(&self, g: Genre) -> Pose {
        self.ilots.iter().copied().find(|p| p.genre == g).unwrap_or(Pose { genre: g, cote: Cote::Droite, montre: false, couleur: 0 })
    }
    pub fn teinter(&mut self, g: Genre, combien: u8) {
        self.ilots.iter_mut().filter(|p| p.genre == g).for_each(|p| p.couleur = (p.couleur + 1) % combien);
    }
    pub fn montrer(&mut self, g: Genre, oui: bool) {
        self.ilots.iter_mut().filter(|p| p.genre == g).for_each(|p| p.montre = oui);
    }
    /// Un îlot change de côté. Au milieu, il passe devant les autres ; à gauche, derrière.
    pub fn ranger(&mut self, g: Genre, cote: Cote) {
        let Some(n) = self.ilots.iter().position(|p| p.genre == g).filter(|n| self.ilots[*n].cote != cote) else { return };
        let mut p = self.ilots.remove(n);
        p.cote = cote;
        let ou = self.ilots.iter().take_while(|x| if cote == Cote::Gauche { x.cote as u8 <= cote as u8 } else { (x.cote as u8) < cote as u8 }).count();
        self.ilots.insert(ou, p);
    }
    /// D'un cran vers la gauche ou la droite ; au bout d'un groupe, il passe dans le suivant.
    pub fn deplacer(&mut self, g: Genre, droite: bool) {
        let Some(n) = self.ilots.iter().position(|p| p.genre == g) else { return };
        let cotes = [Cote::Gauche, Cote::Milieu, Cote::Droite];
        let voisin = if droite { n + 1 } else { n.wrapping_sub(1) };
        match self.ilots.get(voisin) {
            Some(v) if v.cote == self.ilots[n].cote => self.ilots.swap(n, voisin),
            _ => {
                let c = self.ilots[n].cote as usize;
                let vers = if droite { c + 1 } else { c.wrapping_sub(1) };
                if let Some(c) = cotes.get(vers) {
                    self.ilots[n].cote = *c;
                }
            }
        }
    }
}

fn lire_pose(s: &str) -> Option<Pose> {
    let (montre, s) = s.trim().strip_prefix('-').map_or((true, s.trim()), |s| (false, s));
    let (c, g) = s.split_once(':')?;
    let (g, couleur) = g.split_once(':').map_or((g, 0), |(g, n)| (g, n.parse().unwrap_or(0)));
    let cote = match c {
        "g" => Cote::Gauche,
        "m" => Cote::Milieu,
        "d" => Cote::Droite,
        _ => return None,
    };
    Some(Pose { genre: Genre::TOUS.into_iter().find(|x| x.cle() == g)?, cote, montre, couleur: if couleur < 9 { couleur } else { 0 } })
}

#[cfg(test)]
mod essais {
    use super::*;
    fn de(t: &str) -> Reglages {
        Reglages::depuis(t, PathBuf::from("rien.ini"))
    }
    #[test]
    fn ancien_fichier() {
        // Celui de l'essai 0.2 : ses choix restent, le reste prend sa valeur de départ.
        let r = de("Centre=0\nSecondes=1\nHaut=0\nVerre=20\nProfil=2022\n");
        assert_eq!((r.oui(Champ::Secondes), r.de(Champ::Verre), r.profil.as_deref()), (true, 20, Some("2022")));
        assert_eq!((r.de(Champ::Noms), r.oui(Champ::Apercus), r.epingles.is_none()), (0, true, true));
        assert_eq!(r.ilots.iter().map(|p| p.genre).collect::<Vec<_>>(), Genre::TOUS);
    }
    #[test]
    fn aller_retour() {
        let mut r = de("");
        r.mettre(Champ::Verre, 900);
        r.montrer(Musique, false);
        r.deplacer(Heure, false);
        (0..3).for_each(|_| r.teinter(Mode, 9));
        r.epingles = Some(vec!["Brave".into(), r"c:\a.exe".into()]);
        r.profil = Some("Normal".into());
        assert_eq!(r.de(Champ::Verre), 100, "ramené dans les bornes");
        assert_eq!(de(&r.texte()), r);
        assert!(de("ProgrammesEpingles=\n").epingles.is_some_and(|e| e.is_empty()), "tout désépinglé n'est pas « comme Windows »");
        r.mettre(Champ::Remplacer, 1);
        r.remettre();
        assert!(r.oui(Champ::Remplacer), "« comme au début » ne rend pas la barre de Windows par surprise");
        assert_eq!((r.de(Champ::Verre), r.pose(Musique).montre, r.epingles.map(|e| e.len())), (20, true, Some(2)));
    }
    #[test]
    fn deplacer_un_ilot() {
        let mut r = de("");
        let ou = |r: &Reglages, g| (r.ilots.iter().position(|p| p.genre == g).unwrap(), r.pose(g).cote);
        r.deplacer(Programmes, true);
        assert_eq!(ou(&r, Programmes), (1, Cote::Milieu), "au bout de son groupe, il passe dans le suivant");
        r.deplacer(Programmes, true);
        assert_eq!(ou(&r, Programmes), (2, Cote::Milieu));
        (0..9).for_each(|_| r.deplacer(Mode, false));
        assert_eq!(ou(&r, Mode), (0, Cote::Gauche), "rien au-delà du bord");
        (0..30).for_each(|_| r.deplacer(Mode, true));
        assert_eq!(ou(&r, Mode), (6, Cote::Droite));
    }
    #[test]
    fn programmes_au_centre() {
        let mut r = de("");
        r.ranger(Programmes, Cote::Milieu);
        assert_eq!(r.ilots.iter().take(3).map(|p| (p.genre, p.cote)).collect::<Vec<_>>(), [(Mode, Cote::Gauche), (Programmes, Cote::Milieu), (Musique, Cote::Milieu)]);
        r.ranger(Programmes, Cote::Gauche);
        assert_eq!(r.ilots, de("").ilots, "et comme avant");
        r.ranger(Mode, Cote::Droite);
        assert_eq!((r.ilots.len(), r.ilots[2].genre, r.pose(Mode).cote), (7, Mode, Cote::Droite));
    }
    #[test]
    fn fichier_abime() {
        let r = de("Ilots=x:Heure,g:Rien,,d:Heure:77,-g:Mode:4\nVerre=abc\nIcones=9999\n");
        assert_eq!((r.de(Champ::Verre), r.de(Champ::Icones), r.ilots.len(), r.pose(Mode).montre), (20, 140, 7, false));
        assert_eq!((r.pose(Mode).couleur, r.pose(Heure).couleur), (4, 0));
        assert!(r.ilots.windows(2).all(|p| p[0].cote as u8 <= p[1].cote as u8));
    }
}
