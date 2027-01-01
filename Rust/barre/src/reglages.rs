//! Tout ce qui se choisit, gardé dans `barre.ini`, une ligne par réglage (`Nom=valeur`, sans section).
use crate::donnees::lire;
use smooth_shapes::color::Color;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Genre {
    /// Le logo de Windows.
    Demarrer,
    Recherche,
    /// La vue des tâches.
    Taches,
    /// Afficher le bureau.
    Bureau,
    Mode,
    Programmes,
    Musique,
    Systeme,
    Batteries,
    Avis,
    Heure,
    /// Fermée, quelques valeurs ; ouverte, les commandes du PC.
    Pilule,
    /// Ce que Windows montre près de l'heure, chacun à part.
    Cles,
    Micro,
    Langue,
    Reseau,
    Son,
    /// Le nom du programme de devant, et le titre de sa fenêtre.
    Fenetre,
    /// Les bureaux virtuels : rien tant qu'il n'y en a qu'un.
    Bureaux,
    /// « … » : ce qui n'a pas la place. La barre le pose elle-même, il ne se choisit pas : il n'est pas dans `TOUS`.
    Reste,
}
use Genre::*;
/// Séparés des icônes des programmes en 0.5.1.
const DISSOCIES: [Genre; 5] = [Cles, Micro, Langue, Reseau, Son];

impl Genre {
    pub const TOUS: [Genre; 19] = [Demarrer, Recherche, Taches, Bureau, Mode, Programmes, Musique, Systeme, Batteries, Avis, Heure, Pilule, Cles, Micro, Langue, Reseau, Son, Fenetre, Bureaux];
    pub fn nom(self) -> &'static str {
        match self {
            Demarrer => "Logo Windows",
            Recherche => "Recherche",
            Taches => "Vue des tâches",
            Bureau => "Afficher le bureau",
            Mode => "Opti Monor",
            Programmes => "Programmes",
            Musique => "Musique",
            Systeme => "Mesures du PC",
            Batteries => "Batteries",
            Avis => "Autres icônes",
            Heure => "Date et heure",
            Pilule => "Pilule",
            Cles => "Clés USB",
            Micro => "Micro utilisé",
            Langue => "Langue du clavier",
            Reseau => "Réseau",
            Son => "Volume",
            Fenetre => "Fenêtre de devant",
            Bureaux => "Bureaux virtuels",
            Reste => "Le reste de la barre",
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

/// Où poser un élément.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lieu {
    /// Tout à gauche.
    Debut,
    /// Dans le même îlot que celui-là, avant ou après lui.
    Contre(Genre, bool),
    /// Dans un îlot à lui, avant ou après l'îlot de celui-là.
    Pres(Genre, bool),
    /// De ce côté, là où il n'y a rien.
    Cote(Cote),
}

/// Un élément de la barre : où il va, et s'il est montré. L'ordre de la liste est l'ordre à l'écran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub genre: Genre,
    pub cote: Cote,
    pub montre: bool,
    /// Sa propre couleur, dans la même liste que celle de la barre ; 0 : la même que la barre.
    pub couleur: u8,
    /// Dans le même îlot que celui d'avant.
    pub colle: bool,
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
    Remplacer 0 0 1, Explorateur 0 0 1, Tous 0 0 1, Siennes 0 0 1, Pareil 1 0 1,
    // Allure
    Centre 0 0 3, Haut 0 0 1, Ecran 0 0 3, Verre 20 0 100, Couleur 0 0 9, Colle 0 0 1, Reunis 0 0 1, Cacher 4 0 4, Fenetres 0 0 2,
    // Le verre : montré ou uni, sa couleur (d'après le fond d'écran, clair, sombre, la sienne), et la couleur vive de la personne.
    Transparence 1 0 1, Theme 0 0 3, Teinte 215 0 359, Vivacite 45 0 100, Clarte 22 0 100, Vive 200 0 359,
    // Les mouvements de la barre : comme Windows, toujours, jamais.
    Animations 0 0 2,
    // Hauteur et icônes à zéro : celles de TrayCompact.
    Hauteur 48 0 72, Cote 24 0 44, Serre 12 2 30, Jour 10 2 24, Rond 70 0 100,
    // L'écart entre les petites icônes près de l'heure, en pour cent de celui de départ.
    Petites 100 10 150,
    // Programmes
    Epingles 1 0 1, Noms 0 0 2, Apercus 1 0 1, Vue 100 60 160, Grandeur 1 0 1, Delai 250 0 1000, Large 150 60 240,
    // Mesures
    Processeur 1 0 1, Graphique 1 0 1, Memoire 1 0 1, Hertz 0 0 1,
    Mesures 0 0 2, Piles 0 0 2, Morceau 1 0 2, Etat 0 0 1,
    // Date : non, « mer. 30 déc. » ou 30/12/2026.
    Jourdate 1 0 2, Secondes 0 0 1,
    Cloche 0 0 1, Milieu 0 0 3,
    // Le son des notifications que la barre montre à la place de l'Explorateur.
    Tinte 1 0 1,
    // La musique, la date et l'heure sur une seule ligne, même dans une barre haute.
    Ligne 0 0 1,
    // Pilule
    AltTab 1 0 1,
    // Bureaux virtuels : la barre et Alt + Tab montrent aussi les fenêtres des autres.
    ToutBureau 0 0 1,
    PSurvol 1 0 1, PSeul 1 0 1,
    // Recherche
    Recherche 0 0 1, Web 0 0 3, Raccourci 0 0 1,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    fichier: PathBuf,
    /// La barre à qui sont ces valeurs et ces éléments : la première, puis une par écran.
    pub numero: usize,
    v: Vec<i32>,
    /// Chaque barre a les siens : valeurs et éléments, dans l'ordre des barres. Rien : toutes pareilles.
    toutes: Vec<(Vec<i32>, Vec<Pose>)>,
    /// Ce qui n'est montré que sur un écran absent : la première barre l'accueille en attendant.
    accueil: Vec<Genre>,
    /// Un profil de TrayCompact ; rien : le réglage en cours de TrayCompact.
    pub profil: Option<String>,
    pub ilots: Vec<Pose>,
    /// Programmes épinglés, dans l'ordre. Rien : ceux de la barre de Windows.
    pub epingles: Option<Vec<String>>,
    /// Le programme qui ouvre les dossiers. Rien : l'Explorateur de Windows.
    pub dossiers: Option<String>,
    /// Les appareils dont la batterie n'est montrée nulle part, par leur nom. Un nouvel appareil est montré.
    pub batteries_retirees: Vec<String>,
    /// La même sur toutes les barres.
    pub pilule: crate::widgets::Pilule,
}

/// Ce qui vaut pour toutes les barres, même quand chacune a ses réglages.
const COMMUNS: [Champ; 15] = [Champ::Animations, Champ::ToutBureau, Champ::Tinte, Champ::Remplacer, Champ::Explorateur, Champ::Tous, Champ::Siennes, Champ::Pareil, Champ::Ecran, Champ::Haut, Champ::Raccourci, Champ::Recherche, Champ::Web, Champ::PSurvol, Champ::AltTab];
/// Les tailles prêtes : hauteur, icônes, écart entre elles.
pub const TAILLES: [(&str, [i32; 3]); 3] = [("Petite", [40, 20, 10]), ("Normale", [48, 24, 12]), ("Grande", [58, 34, 14])];
const TAILLE: [Champ; 3] = [Champ::Hauteur, Champ::Cote, Champ::Serre];

/// Des îlots séparés : à gauche la recherche et la musique, au milieu le logo de Windows et les programmes, à droite l'état du PC et l'heure.
const DEPART: &str = "g:Recherche,+g:Taches,-+g:Bureau,+g:Mode,g:Bureaux,g:Musique,-g:Fenetre,m:Demarrer,+m:Programmes,d:Systeme,+d:Batteries,d:Pilule,d:Avis,d:Cles,+d:Micro,+d:Langue,+d:Reseau,+d:Son,d:Heure";
fn poses_de_depart() -> Vec<Pose> {
    DEPART.split(',').filter_map(lire_pose).collect()
}
/// Change avec l'allure de départ : un fichier plus ancien garde ce que la personne a choisi, et prend la nouvelle allure pour le reste.
pub const VERSION: i32 = 8;
/// La disposition en îlots date de celle-ci.
const ILOTS_DEPUIS: i32 = 5;
const DISSOCIES_DEPUIS: i32 = 6;
/// Le réseau, le son et le reste étaient dans l'élément des icônes : ils restent juste après, à part, montrés ou cachés comme avant.
fn dissocier(v: &mut Vec<Pose>, rapides: bool, detail: bool) {
    let Some(n) = v.iter().position(|p| p.genre == Avis).filter(|_| !v.iter().any(|p| DISSOCIES.contains(&p.genre))) else { return };
    let a = v[n];
    let groupe = a.colle || v.get(n + 1).is_some_and(|p| p.colle);
    for (d, genre) in DISSOCIES.into_iter().enumerate() {
        let montre = a.montre && match genre {
            Reseau => rapides,
            Son => rapides && detail,
            _ => true,
        };
        v.insert(n + 1 + d, Pose { genre, montre, colle: groupe || d > 0, ..a });
    }
}
/// La 0.5.1 montrait deux fois le son, le micro ou le réseau à qui reprenait d'anciens réglages : dans la pilule, et à côté.
const SANS_DOUBLE_DEPUIS: i32 = 7;
fn sans_double(v: &mut [Pose], p: &crate::widgets::Pilule) {
    use crate::widgets::Widget;
    if v.iter().any(|x| x.genre == Pilule && x.montre) {
        for (g, w) in [(Son, Widget::Volume), (Micro, Widget::Micro), (Reseau, Widget::Reseau)] {
            v.iter_mut().filter(|x| x.genre == g && p.a(false, w)).for_each(|x| x.montre = false);
        }
    }
}
/// Ce qui a changé de valeur de départ : depuis quelle version, et l'ancienne valeur.
const AVANT: [(i32, Champ, i32); 5] = [(8, Champ::Cacher, 0), (5, Champ::Hauteur, 0), (5, Champ::Jour, 8), (5, Champ::Rond, 100), (6, Champ::Cloche, 1)];
const ORDRE_AVANT: [(Genre, Cote); 7] = [(Mode, Cote::Gauche), (Programmes, Cote::Gauche), (Musique, Cote::Milieu), (Systeme, Cote::Droite), (Batteries, Cote::Droite), (Avis, Cote::Droite), (Heure, Cote::Droite)];

/// Change seulement « remplacer la barre de Windows », sans toucher au reste : pour le secours et les commandes.
/// `partout` : Windows a une barre sur chaque écran, la nôtre s'ouvre donc aussi sur chacun.
pub fn ecrire_remplacer(oui: bool, partout: bool) -> bool {
    let mut r = Reglages::lire(crate::lieux::reglages());
    if partout {
        r.mettre(Champ::Tous, 1);
    }
    r.mettre(Champ::Remplacer, oui as i32);
    if !oui {
        crate::depart_panneau::rendre();
    }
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
        let version = v("Version").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let ancien = version < ILOTS_DEPUIS;
        if ancien && ilots.len() == 7 && ilots.iter().zip(ORDRE_AVANT).all(|(p, o)| (p.genre, p.cote) == o) {
            // Rien n'avait été déplacé : la nouvelle disposition, avec ce qui était caché ou coloré.
            let siens = std::mem::replace(&mut ilots, poses_de_depart());
            ilots.iter_mut().for_each(|p| if let Some(s) = siens.iter().find(|s| s.genre == p.genre) { (p.montre, p.couleur) = (s.montre, s.couleur) });
        } else if let Some(n) = ilots.iter().position(|p| p.genre == Programmes && ancien) {
            // Les boutons étaient dans l'îlot des programmes : ils y restent.
            let p = ilots[n];
            ilots[n].colle = true;
            for (d, genre) in [Demarrer, Recherche, Taches, Bureau].into_iter().enumerate() {
                ilots.insert(n + d, Pose { genre, colle: p.colle || d > 0, ..p });
            }
        }
        let non = |c: &str| v(c).as_deref() == Some("0");
        let (rapides, detail) = (!non("Rapides"), !non("Etats"));
        if version < DISSOCIES_DEPUIS {
            dissocier(&mut ilots, rapides, detail);
        }
        // Un élément apparu dans une nouvelle version prend sa place de départ.
        let depart = poses_de_depart();
        for (n, p) in depart.iter().enumerate() {
            if !ilots.iter().any(|x| x.genre == p.genre) {
                // Devant celui qui le suit au départ, s'il est encore de ce côté.
                let devant = depart[n + 1..].iter().find_map(|s| ilots.iter().position(|x| x.genre == s.genre && x.cote == p.cote && !x.colle));
                let ou = devant.or(ilots.iter().rposition(|x| x.cote == p.cote).map(|n| n + 1)).unwrap_or(ilots.len());
                ilots.insert(ou, *p);
            }
        }
        // Chaque bouton avait son interrupteur.
        let programmes = ilots.iter().any(|p| p.genre == Programmes && p.montre);
        for (g, cle, depart) in [(Demarrer, "Demarrer", 1), (Recherche, "Rechercher", 1), (Taches, "Taches", 1), (Bureau, "Bureau", 0)].into_iter().filter(|_| ancien && !t.is_empty()) {
            let oui = programmes && v(cle).and_then(|v| v.parse().ok()).unwrap_or(depart) != 0;
            ilots.iter_mut().filter(|p| p.genre == g).for_each(|p| p.montre = oui);
        }
        ilots.sort_by_key(|p| p.cote as u8);
        separer(&mut ilots);
        let profil = v("Profil").filter(|p| !p.is_empty());
        let lu = |c: &(Champ, &str, i32, i32, i32)| {
            let n = v(c.1).and_then(|v| v.parse().ok())?;
            // Une taille de TrayCompact choisie exprès reste. Les façons de montrer une batterie ne sont plus les mêmes.
            let depart = AVANT.iter().any(|a| version < a.0 && (a.1, a.2) == (c.0, n)) && !(c.0 == Champ::Hauteur && profil.is_some()) || c.0 == Champ::Piles && version < 6;
            (!depart).then_some(n)
        };
        let v0 = |c: &(Champ, &str, i32, i32, i32)| if ancien && matches!(c.0, Champ::Hauteur | Champ::Cote) && profil.is_some() { 0 } else { c.2 };
        let mut valeurs: Vec<i32> = CHAMPS.iter().map(|c| lu(c).unwrap_or(v0(c)).clamp(c.3, c.4)).collect();
        // La taille des icônes était une part de la hauteur.
        if let Some(part) = v("Icones").and_then(|v| v.parse::<i32>().ok()).filter(|n| ancien && *n != 100) {
            let c = CHAMPS[Champ::Cote as usize];
            valeurs[Champ::Cote as usize] = (valeurs[Champ::Hauteur as usize].max(40) * part.clamp(70, 140) / 200).clamp(14, c.4);
        }
        // « Ne pas montrer ailleurs » s'en charge quand il est allumé ; éteint, c'est à régler ici, une fois.
        let pilule = crate::widgets::Pilule::depuis(&v);
        let a_trier = |valeurs: &[i32]| version < SANS_DOUBLE_DEPUIS && valeurs[Champ::PSeul as usize] == 0;
        if a_trier(&valeurs) {
            sans_double(&mut ilots, &pilule);
        }
        // Les autres barres : seulement ce qu'elles ont de différent.
        let mut toutes = vec![];
        if valeurs[Champ::Pareil as usize] == 0 {
            toutes.push((valeurs.clone(), ilots.clone()));
            for n in 2.. {
                let Some(i) = v(&format!("Ilots@{n}")) else { break };
                let mut siens: Vec<Pose> = vec![];
                i.split(',').filter_map(lire_pose).for_each(|p| if !siens.iter().any(|x| x.genre == p.genre) { siens.push(p) });
                if version < DISSOCIES_DEPUIS {
                    dissocier(&mut siens, rapides, detail);
                }
                // Un élément inconnu de cette barre y est retiré : il est quelque part sur une autre.
                siens.extend(ilots.iter().filter(|p| !siens.iter().any(|x| x.genre == p.genre)).map(|p| Pose { montre: false, ..*p }).collect::<Vec<_>>());
                siens.sort_by_key(|p| p.cote as u8);
                separer(&mut siens);
                let siennes: Vec<i32> = CHAMPS.iter().zip(&valeurs).map(|(c, d)| v(&format!("{}@{n}", c.1)).and_then(|v| v.parse().ok()).filter(|_| !COMMUNS.contains(&c.0) && !(version < 6 && matches!(c.0, Champ::Piles | Champ::Cloche))).unwrap_or(*d).clamp(c.3, c.4)).collect();
                if a_trier(&siennes) {
                    sans_double(&mut siens, &pilule);
                }
                toutes.push((siennes, siens));
            }
        }
        Reglages {
            numero: 0,
            v: valeurs,
            toutes,
            accueil: vec![],
            profil: profil.clone(),
            epingles: v("ProgrammesEpingles").map(|e| e.split('|').filter(|s| !s.is_empty()).map(str::to_string).collect()),
            dossiers: v("Dossiers").filter(|d| !d.is_empty()),
            batteries_retirees: v("BatteriesRetirees").map(|e| e.split('|').filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default(),
            pilule,
            ilots,
            fichier,
        }
    }
    /// Les réglages de cette barre-là. Les mêmes, sauf si chacune a les siens.
    pub fn pour(&self, n: usize) -> Reglages {
        let mut r = Reglages { numero: n, ..self.clone() };
        if self.oui(Champ::Pareil) || n == self.numero {
            return r;
        }
        while r.toutes.len() <= n.max(self.numero) {
            r.toutes.push((self.v.clone(), self.ilots.clone()));
        }
        r.toutes[self.numero] = (self.v.clone(), self.ilots.clone());
        (r.v, r.ilots) = r.toutes[n].clone();
        COMMUNS.iter().for_each(|c| r.mettre(*c, self.de(*c)));
        r
    }
    /// Avec ce nombre de barres ouvertes, rien ne doit manquer. Vrai si ça change.
    pub fn accueillir(&mut self, barres: usize) -> bool {
        let a = |i: &[Pose], g: Genre| i.iter().any(|p| p.genre == g && p.montre);
        let manque = |g: &Genre| !self.oui(Champ::Pareil) && self.toutes.iter().skip(barres).any(|b| a(&b.1, *g)) && !a(&self.pour(0).ilots, *g) && !self.toutes.iter().take(barres).skip(1).any(|b| a(&b.1, *g));
        let neuf: Vec<Genre> = Genre::TOUS.into_iter().filter(manque).collect();
        std::mem::replace(&mut self.accueil, neuf) != self.accueil
    }
    /// Ce que donne un élément glissé de la barre `de` vers un autre endroit, ou retiré.
    pub fn glisser(&self, g: Genre, de: usize, vers: Option<(usize, Lieu)>, barres: usize) -> Reglages {
        let mut r = self.pour(de);
        match vers {
            // Il en faut un pour rouvrir le menu.
            None if r.ilots.iter().any(|p| p.montre && p.genre != g) => r.montrer(g, false),
            None => {}
            Some((n, lieu)) if n == de => r.poser(g, lieu),
            Some((n, lieu)) => {
                let couleur = r.pose(g).couleur;
                r.separer_les_barres(true, barres);
                if r.ilots.iter().any(|p| p.montre && p.genre != g) {
                    r.montrer(g, false);
                }
                r = r.pour(n);
                r.poser(g, lieu);
                r.ilots.iter_mut().filter(|p| p.genre == g).for_each(|p| p.couleur = couleur);
            }
        }
        r
    }
    /// Chaque barre a ses réglages, ou toutes les mêmes que celle-ci.
    pub fn separer_les_barres(&mut self, oui: bool, combien: usize) {
        if oui != self.oui(Champ::Pareil) {
            return;
        }
        self.mettre(Champ::Pareil, !oui as i32);
        self.toutes = if oui { vec![(self.v.clone(), self.ilots.clone()); combien.max(self.numero + 1)] } else { vec![] };
    }
    pub fn texte(&self) -> String {
        if self.numero > 0 {
            return self.pour(0).texte();
        }
        let mut t: String = CHAMPS.iter().zip(&self.v).map(|(c, v)| format!("{}={v}\n", c.1)).collect();
        t += &format!("Version={VERSION}\nProfil={}\n", self.profil.as_deref().unwrap_or(""));
        let poses = |v: &[Pose]| v.iter().map(|p| format!("{}{}{}:{}{}", if p.montre { "" } else { "-" }, if p.colle { "+" } else { "" }, ["g", "m", "d"][p.cote as usize], p.genre.cle(), if p.couleur > 0 { format!(":{}", p.couleur) } else { String::new() })).collect::<Vec<_>>().join(",");
        t += &format!("Ilots={}\n", poses(&self.ilots));
        if !self.oui(Champ::Pareil) {
            for (n, (v, i)) in self.toutes.iter().enumerate().skip(1) {
                t += &format!("Ilots@{}={}\n", n + 1, poses(i));
                for (c, (v, d)) in CHAMPS.iter().zip(v.iter().zip(&self.v)).filter(|(c, (v, d))| v != d && !COMMUNS.contains(&c.0)) {
                    let _ = d;
                    t += &format!("{}@{}={v}\n", c.1, n + 1);
                }
            }
        }
        if let Some(e) = &self.epingles {
            t += &format!("ProgrammesEpingles={}\n", e.join("|"));
        }
        if let Some(d) = &self.dossiers {
            t += &format!("Dossiers={d}\n");
        }
        t += &self.pilule.texte();
        if !self.batteries_retirees.is_empty() {
            t += &format!("BatteriesRetirees={}\n", self.batteries_retirees.join("|"));
        }
        t
    }
    /// Comme s'il n'y avait que cette barre-ci.
    pub fn une_seule_barre(&mut self) {
        self.mettre(Champ::Pareil, 1);
        (self.numero, self.toutes, self.accueil) = (0, vec![], vec![]);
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
        self.toutes = vec![];
        self.ilots = poses_de_depart();
        self.batteries_retirees = vec![];
        self.pilule = Default::default();
    }
    /// La batterie de cet appareil est montrée, ou plus.
    pub fn basculer_batterie(&mut self, nom: &str) {
        match self.batteries_retirees.iter().position(|b| b == nom) {
            Some(n) => drop(self.batteries_retirees.remove(n)),
            None => self.batteries_retirees.push(nom.replace(['|', '\n', '\r'], " ")),
        }
    }
    /// La taille prête en place, si c'en est une.
    pub fn taille(&self) -> Option<usize> {
        TAILLES.iter().position(|t| TAILLE.map(|c| self.de(c)) == t.1)
    }
    pub fn mettre_taille(&mut self, n: usize) {
        self.profil = None;
        TAILLE.iter().zip(TAILLES[n].1).for_each(|(c, v)| self.mettre(*c, v));
    }
    /// Le logo de Windows est dans l'îlot des programmes, juste devant eux.
    pub fn logo_avec(&self) -> bool {
        self.ilots.windows(2).any(|p| p[0].genre == Demarrer && p[1].genre == Programmes && p[1].colle)
    }
    /// Le logo de Windows avec les programmes, ou tout au début de la barre.
    pub fn placer_logo(&mut self, avec: bool) {
        self.poser(Demarrer, if avec { Lieu::Contre(Programmes, false) } else { Lieu::Debut });
    }
    /// Pose un élément à un endroit de la barre, et le montre.
    pub fn poser(&mut self, g: Genre, lieu: Lieu) {
        let Some(n) = self.ilots.iter().position(|p| p.genre == g) else { return };
        if matches!(lieu, Lieu::Contre(v, _) | Lieu::Pres(v, _) if v == g) {
            return;
        }
        let mut p = Pose { montre: true, ..self.detacher(n) };
        let ou = |r: &Reglages, v: Genre| r.ilots.iter().position(|p| p.genre == v).unwrap_or(0);
        let n = match lieu {
            Lieu::Debut => {
                p.cote = Cote::Gauche;
                0
            }
            Lieu::Contre(v, apres) => {
                let n = ou(self, v);
                p.cote = self.ilots[n].cote;
                if apres {
                    p.colle = true;
                } else {
                    p.colle = std::mem::replace(&mut self.ilots[n].colle, true);
                }
                n + apres as usize
            }
            Lieu::Pres(v, apres) => {
                // Au bord de l'îlot de ce voisin, sans y entrer.
                let mut n = ou(self, v);
                p.cote = self.ilots[n].cote;
                if apres {
                    n += 1;
                    while self.ilots.get(n).is_some_and(|x| x.colle) {
                        n += 1;
                    }
                } else {
                    while self.ilots[n].colle {
                        n -= 1;
                    }
                }
                n
            }
            Lieu::Cote(c) => {
                p.cote = c;
                self.ilots.iter().take_while(|x| if c == Cote::Droite { (x.cote as u8) < c as u8 } else { x.cote as u8 <= c as u8 }).count()
            }
        };
        self.ilots.insert(n, p);
        separer(&mut self.ilots);
    }
    pub fn pose(&self, g: Genre) -> Pose {
        self.ilots.iter().copied().find(|p| p.genre == g).map(|p| Pose { montre: p.montre || self.numero == 0 && self.accueil.contains(&g), ..p }).unwrap_or(Pose { genre: g, cote: Cote::Droite, montre: false, couleur: 0, colle: false })
    }
    /// La couleur vive de la personne, et celle de son verre.
    pub fn vive(&self) -> Color {
        Color::from_hsl(self.de(Champ::Vive) as f32, 0.82, 0.68)
    }
    pub fn fond(&self) -> Color {
        Color::from_hsl(self.de(Champ::Teinte) as f32, self.de(Champ::Vivacite) as f32 / 100.0, self.de(Champ::Clarte) as f32 / 100.0)
    }
    pub fn teinter(&mut self, g: Genre, combien: u8) {
        self.ilots.iter_mut().filter(|p| p.genre == g).for_each(|p| p.couleur = (p.couleur + 1) % combien);
    }
    pub fn montrer(&mut self, g: Genre, oui: bool) {
        self.accueil.retain(|a| *a != g);
        self.ilots.iter_mut().filter(|p| p.genre == g).for_each(|p| p.montre = oui);
    }
    /// Un îlot change de côté. Au milieu, il passe devant les autres ; à gauche, derrière.
    /// Une disposition toute faite du logo de Windows et des programmes : au centre, logo au début, à gauche, à droite.
    pub fn disposer(&mut self, n: usize) {
        self.mettre(Champ::Centre, 0);
        self.ranger(Programmes, [Cote::Milieu, Cote::Milieu, Cote::Gauche, Cote::Droite][n.min(3)]);
        self.placer_logo(n != 1);
        self.montrer(Programmes, true);
    }
    /// Celle qui est en place, si c'en est une.
    pub fn disposition(&self) -> Option<usize> {
        let p = self.pose(Programmes);
        if self.oui(Champ::Centre) || !p.montre || !self.pose(Demarrer).montre {
            return None;
        }
        match (self.logo_avec(), p.cote) {
            (true, Cote::Milieu) => Some(0),
            (true, Cote::Gauche) => Some(2),
            (true, Cote::Droite) => Some(3),
            (false, Cote::Milieu) if self.ilots.first().is_some_and(|p| p.genre == Demarrer) => Some(1),
            _ => None,
        }
    }
    pub fn ranger(&mut self, g: Genre, cote: Cote) {
        // Le logo de Windows suit les programmes quand il est avec eux.
        let logo = g == Programmes && self.logo_avec();
        self.ranger_seul(g, cote);
        if logo {
            let montre = self.pose(Demarrer).montre;
            self.placer_logo(true);
            self.montrer(Demarrer, montre);
        }
    }
    fn ranger_seul(&mut self, g: Genre, cote: Cote) {
        let Some(n) = self.ilots.iter().position(|p| p.genre == g).filter(|n| self.ilots[*n].cote != cote) else { return };
        let mut p = self.detacher(n);
        p.cote = cote;
        let ou = self.ilots.iter().take_while(|x| if cote == Cote::Gauche { x.cote as u8 <= cote as u8 } else { (x.cote as u8) < cote as u8 }).count();
        self.ilots.insert(ou, p);
        separer(&mut self.ilots);
    }
    /// Retire un élément de la liste : celui qui le suivait dans le même îlot reste avec ceux d'avant, ou devient le premier.
    fn detacher(&mut self, n: usize) -> Pose {
        let p = self.ilots.remove(n);
        if let Some(s) = self.ilots.get_mut(n).filter(|s| s.cote == p.cote) {
            s.colle &= p.colle;
        }
        Pose { colle: false, ..p }
    }
    /// D'un cran vers la gauche ou la droite ; au bout d'un groupe, il passe dans le suivant.
    pub fn deplacer(&mut self, g: Genre, droite: bool) {
        let Some(n) = self.ilots.iter().position(|p| p.genre == g) else { return };
        let cotes = [Cote::Gauche, Cote::Milieu, Cote::Droite];
        let pas = |i: usize| if droite { i + 1 } else { i.wrapping_sub(1) };
        // Par-dessus ceux qui ne se voient pas : un clic le fait toujours bouger.
        let mut voisin = pas(n);
        while self.ilots.get(voisin).is_some_and(|v| v.cote == self.ilots[n].cote && !v.montre) {
            voisin = pas(voisin);
        }
        match self.ilots.get(voisin) {
            Some(v) if v.cote == self.ilots[n].cote => {
                let p = self.detacher(n);
                self.ilots.insert(voisin, p);
                // Il ne coupe pas un îlot en deux : il en fait partie.
                self.ilots[voisin].colle = self.ilots.get(voisin + 1).is_some_and(|s| s.colle && s.cote == p.cote);
            }
            _ => {
                let c = self.ilots[n].cote as usize;
                let vers = if droite { c + 1 } else { c.wrapping_sub(1) };
                if let Some(c) = cotes.get(vers) {
                    let p = self.detacher(n);
                    self.ilots.insert(if droite { voisin - 1 } else { voisin.wrapping_add(1) }, Pose { cote: *c, ..p });
                }
            }
        }
        separer(&mut self.ilots);
    }
}

/// Le premier de chaque côté commence forcément un îlot.
fn separer(ilots: &mut [Pose]) {
    for n in 0..ilots.len() {
        if n == 0 || ilots[n - 1].cote != ilots[n].cote {
            ilots[n].colle = false;
        }
    }
}
pub fn est_une_pose(s: &str) -> bool {
    lire_pose(s).is_some()
}
fn lire_pose(s: &str) -> Option<Pose> {
    let (montre, s) = s.trim().strip_prefix('-').map_or((true, s.trim()), |s| (false, s));
    let (colle, s) = s.strip_prefix('+').map_or((false, s), |s| (true, s));
    let (c, g) = s.split_once(':')?;
    let (g, couleur) = g.split_once(':').map_or((g, 0), |(g, n)| (g, n.parse().unwrap_or(0)));
    let cote = match c {
        "g" => Cote::Gauche,
        "m" => Cote::Milieu,
        "d" => Cote::Droite,
        _ => return None,
    };
    Some(Pose { genre: Genre::TOUS.into_iter().find(|x| x.cle() == g)?, cote, montre, couleur: if couleur < 9 { couleur } else { 0 }, colle })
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
        assert_eq!((r.de(Champ::Hauteur), r.de(Champ::Cote), r.de(Champ::Rond), r.de(Champ::Jour)), (0, 0, 70, 10), "la taille de TrayCompact choisie exprès reste");
        assert_eq!(r.ilots, poses_de_depart());
        // Celui de la 0.4, sans rien de déplacé, puis avec les programmes au milieu.
        let r = de("Hauteur=0\nRond=45\nJour=8\nIlots=g:Mode,g:Programmes,-m:Musique,d:Systeme:3,d:Batteries,d:Avis,d:Heure\n");
        assert_eq!((r.de(Champ::Hauteur), r.de(Champ::Rond), r.de(Champ::Jour)), (48, 45, 10));
        assert_eq!((r.pose(Programmes).cote, r.pose(Musique).montre, r.pose(Systeme).couleur), (Cote::Milieu, false, 3));
        let r = de("Ilots=g:Mode,m:Programmes,m:Musique,d:Systeme,d:Batteries,d:Avis,d:Heure\n");
        assert_eq!(r.ilots.iter().filter(|p| p.montre).take(7).map(|p| (p.genre, p.cote as u8, p.colle)).collect::<Vec<_>>(), [(Mode, 0, false), (Bureaux, 0, false), (Demarrer, 1, false), (Recherche, 1, true), (Taches, 1, true), (Programmes, 1, true), (Musique, 1, false)]);
        let r = de("Rechercher=0\nBureau=1\nIcones=140\nHauteur=50\n");
        assert_eq!((r.pose(Recherche).montre, r.pose(Bureau).montre, r.pose(Taches).montre, r.de(Champ::Cote)), (false, true, true, 35), "ses boutons et la taille de ses icônes");
        assert_eq!(de(&r.texte()), r);
        assert_eq!(de("Version=5\nHauteur=0\nRond=100\n").de(Champ::Rond), 100, "un choix fait depuis reste");
        // La barre qui se replie : pour qui n'avait rien choisi, jamais à la place d'un choix.
        let cacher = |t: &str| de(t).de(Champ::Cacher);
        assert_eq!((cacher(""), cacher("Version=7\nCacher=0\n")), (crate::repli::AU_CHOIX, crate::repli::AU_CHOIX));
        assert_eq!((cacher("Version=7\nCacher=1\n"), cacher("Version=7\nCacher=2\n"), cacher("Version=8\nCacher=0\n")), (1, 2, 0));
    }
    #[test]
    fn chaque_ecran_garde_sa_facon() {
        use crate::repli::FACONS;
        let choisir = |r: &mut Reglages, n: usize| {
            r.mettre(Champ::Cacher, FACONS[n].2);
            r.mettre(Champ::Fenetres, FACONS[n].3);
        };
        let facon = |r: &Reglages| (r.de(Champ::Cacher), r.de(Champ::Fenetres));
        let mut un = de("");
        choisir(&mut un, 0);
        un.separer_les_barres(true, 2);
        // Le deuxième écran choisit la sienne, puis c'est au premier d'en changer.
        let mut deux = un.pour(1);
        choisir(&mut deux, 1);
        let mut un = deux.pour(0);
        assert_eq!((facon(&un), facon(&un.pour(1))), ((FACONS[0].2, FACONS[0].3), (FACONS[1].2, FACONS[1].3)));
        choisir(&mut un, 2);
        assert_eq!(facon(&un.pour(1)), (FACONS[1].2, FACONS[1].3), "l'autre écran n'a pas bougé");
        let lu = de(&un.texte());
        assert_eq!((facon(&lu), facon(&lu.pour(1))), ((FACONS[2].2, FACONS[2].3), (FACONS[1].2, FACONS[1].3)), "et c'est gardé");
        // Un fichier d'avant n'en avait qu'une pour toutes : rien ne change chez cette personne.
        let vieux = de("Version=8\nPareil=0\nCacher=2\nIlots@2=g:Mode\n");
        assert_eq!((vieux.de(Champ::Cacher), vieux.pour(1).de(Champ::Cacher)), (2, 2));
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
        r.deplacer(Musique, true);
        assert_eq!(ou(&r, Musique), (6, Cote::Milieu), "au bout de son groupe, il passe dans le suivant");
        r.deplacer(Musique, true);
        assert_eq!(ou(&r, Musique), (7, Cote::Milieu));
        assert!(r.pose(Musique).colle && r.pose(Programmes).colle, "il entre dans l'îlot qu'il traverse");
        (0..9).for_each(|_| r.deplacer(Mode, false));
        assert_eq!(ou(&r, Mode), (0, Cote::Gauche), "rien au-delà du bord");
        assert!(!r.pose(Mode).colle && !r.pose(Recherche).colle, "chacun son îlot : {:?}", r.ilots);
        (0..30).for_each(|_| r.deplacer(Mode, true));
        assert_eq!(ou(&r, Mode), (Genre::TOUS.len() - 1, Cote::Droite));
        // Un élément qui traverse un îlot en fait partie, puis en ressort.
        let mut r = de("");
        (0..2).for_each(|_| r.deplacer(Avis, false));
        assert!(r.pose(Avis).colle && r.pose(Batteries).colle && ou(&r, Avis).0 == 10, "{:?}", r.ilots);
        r.deplacer(Avis, false);
        assert!(!r.pose(Avis).colle && !r.pose(Systeme).colle && r.pose(Batteries).colle, "{:?}", r.ilots);
        // Le premier d'un îlot s'en va : le suivant le remplace.
        r.ranger(Systeme, Cote::Gauche);
        assert!(!r.pose(Batteries).colle);
    }
    #[test]
    fn programmes_au_centre() {
        let mut r = de("");
        r.ranger(Programmes, Cote::Gauche);
        assert_eq!(r.ilots.iter().take(9).map(|p| p.genre).collect::<Vec<_>>(), [Recherche, Taches, Bureau, Mode, Bureaux, Musique, Fenetre, Demarrer, Programmes], "le logo suit");
        assert!(r.logo_avec());
        r.ranger(Programmes, Cote::Milieu);
        assert_eq!(r.ilots, de("").ilots, "et comme avant");
        r.ranger(Mode, Cote::Droite);
        assert_eq!((r.ilots.len(), r.ilots[8].genre, r.pose(Mode).cote), (Genre::TOUS.len(), Mode, Cote::Droite));
    }
    #[test]
    fn poser_un_element() {
        let mut r = de("");
        assert!(r.logo_avec(), "le logo de Windows est avec les programmes au départ");
        r.placer_logo(false);
        assert_eq!((r.ilots[0].genre, r.pose(Demarrer).cote, r.pose(Programmes).colle, r.pose(Recherche).colle), (Demarrer, Cote::Gauche, false, false));
        r.placer_logo(true);
        assert_eq!(r.ilots, de("").ilots);
        r.poser(Batteries, Lieu::Pres(Recherche, true));
        assert_eq!((r.ilots[4].genre, r.pose(Batteries).colle, r.pose(Musique).colle), (Batteries, false, false), "à côté de l'îlot, pas dedans");
        r.poser(Batteries, Lieu::Contre(Recherche, false));
        assert_eq!((r.ilots[0].genre, r.pose(Recherche).colle, r.pose(Batteries).colle), (Batteries, true, false));
        let avant = r.clone();
        r.poser(Batteries, Lieu::Contre(Recherche, false));
        assert_eq!(r, avant, "deux fois au même endroit ne change rien");
        r.montrer(Musique, false);
        r.poser(Musique, Lieu::Cote(Cote::Droite));
        assert_eq!((r.pose(Musique).montre, r.pose(Musique).cote), (true, Cote::Droite));
    }
    #[test]
    fn une_barre_par_ecran() {
        let r = de("");
        let x = r.glisser(Heure, 0, Some((1, Lieu::Contre(Recherche, true))), 3);
        assert_eq!(x.numero, 1);
        let montre = |n: usize| (x.pour(n).pose(Heure).montre, x.pour(n).pose(Heure).cote);
        assert_eq!([montre(0), montre(1), montre(2)], [(false, Cote::Droite), (true, Cote::Gauche), (true, Cote::Droite)]);
        let mut p = x.pour(0);
        p.mettre_taille(0);
        p.mettre(Champ::Haut, 1);
        assert_eq!((p.taille(), p.pour(1).taille(), p.pour(1).oui(Champ::Haut)), (Some(0), Some(1), true), "la taille est à elle, le bord est à toutes");
        let lu = de(&p.texte());
        assert_eq!((0..3).map(|n| lu.pour(n).ilots).collect::<Vec<_>>(), (0..3).map(|n| p.pour(n).ilots).collect::<Vec<_>>());
        assert_eq!((lu.pour(1).taille(), lu.texte()), (Some(1), p.texte()));
        assert_eq!(p.pour(2).texte(), p.texte(), "le même fichier, quelle que soit la barre");
        // L'écran où est l'heure est débranché.
        let mut seul = r.glisser(Heure, 0, Some((1, Lieu::Debut)), 2).pour(0);
        assert!(!seul.pose(Heure).montre && seul.accueillir(1) && seul.pose(Heure).montre && !seul.accueillir(1));
        assert!(seul.accueillir(2) && !seul.pose(Heure).montre);
        seul.separer_les_barres(false, 2);
        assert_eq!(seul.pour(1).ilots, seul.ilots);
        assert!(r.glisser(Heure, 0, None, 1).pour(1).pose(Heure).montre == false, "retiré partout quand elles sont pareilles");
    }
    /// Un fichier de la 0.5.0 : ses choix restent, et les icônes de Windows deviennent des éléments à part.
    #[test]
    fn reprend_la_version_d_avant() {
        let avant = |plus: &str| de(&format!("Version=5\nRond=70\nHauteur=36\nTous=1\nPareil=0\nIlots=g:Recherche,m:Demarrer,+m:Programmes,-d:Musique,d:Batteries,d:Pilule,d:Avis:3,d:Heure\nIlots@2=m:Programmes,d:Heure,-d:Avis\n{plus}"));
        let r = avant("");
        assert_eq!((r.de(Champ::Rond), r.de(Champ::Hauteur), r.oui(Champ::Tous), r.pose(Musique).montre), (70, 36, true, false));
        let g: Vec<Genre> = r.ilots.iter().map(|p| p.genre).collect();
        let n = g.iter().position(|g| *g == Avis).unwrap();
        assert_eq!(g[n..], [Avis, Cles, Micro, Langue, Reseau, Son, Heure], "juste après");
        assert!(DISSOCIES.iter().all(|g| r.pose(*g).montre && r.pose(*g).couleur == 3) && r.pose(Son).colle);
        assert!(DISSOCIES.iter().all(|g| !r.pour(1).pose(*g).montre), "cachées sur l'autre écran : elles le restent");
        assert_eq!((r.pilule.fermee.contains(&crate::widgets::Widget::Volume), r.de(Champ::Cloche), r.de(Champ::Piles)), (true, 0, 0));
        // Ce qui était éteint le reste, et une seconde lecture ne change plus rien.
        let r = avant("Rapides=0\n");
        assert!(!r.pose(Reseau).montre && !r.pose(Son).montre && r.pose(Cles).montre);
        assert_eq!(de(&r.texte()).ilots, r.ilots);
        assert!(!avant("Etats=0\n").pose(Son).montre);
        // « Ne pas montrer ailleurs » éteint : ce que la pilule montre n'apparaît pas une seconde fois, même après un passage par la 0.5.1.
        for version in ["Version=5\nIlots=d:Pilule,d:Avis,d:Heure\n", "Version=6\nIlots=d:Pilule,d:Avis,d:Micro,d:Reseau,d:Son,d:Heure\n"] {
            let r = de(&format!("{version}PSeul=0\nPVolume=1\n"));
            assert_eq!([Son, Micro, Reseau, Pilule].map(|g| r.pose(g).montre), [false, false, true, true]);
            assert_eq!(de(&r.texte()).ilots, r.ilots);
        }
        // Choisi depuis, ça reste. Sans la pilule, ou sans le son dedans, l'élément est montré.
        assert!(de("Version=7\nPSeul=0\nIlots=d:Pilule,d:Avis,d:Micro,d:Son,d:Heure\n").pose(Son).montre);
        assert!(de("Version=5\nPSeul=0\nIlots=-d:Pilule,d:Avis,d:Heure\n").pose(Son).montre);
        assert!(de("Version=5\nPSeul=0\nPVolume=0\nIlots=d:Pilule,d:Avis,d:Heure\n").pose(Son).montre);
    }
    #[test]
    fn fichier_abime() {
        let r = de("Ilots=x:Heure,g:Rien,,d:Heure:77,-g:Mode:4\nVerre=abc\nIcones=9999\n");
        assert_eq!((r.de(Champ::Verre), r.de(Champ::Cote), r.ilots.len(), r.pose(Mode).montre), (20, 33, Genre::TOUS.len(), false));
        assert_eq!((r.pose(Mode).couleur, r.pose(Heure).couleur), (4, 0));
        assert!(r.ilots.windows(2).all(|p| p[0].cote as u8 <= p[1].cote as u8));
    }
}
