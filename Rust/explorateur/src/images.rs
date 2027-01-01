//! Les icônes et les miniatures déjà venues, gardées sous une limite. Seul ce qui se voit est demandé : rien n'attend derrière quand on défile vite.
use crate::lien::Voulu;
use crate::toile::Image;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cle {
    pub voulu: Voulu,
    pub px: u32,
    pub attributs: u32,
    /// Changé depuis : son image aussi.
    pub date: i64,
    pub chemin: PathBuf,
}
enum Etat {
    EnRoute,
    /// L'image, sa vraie taille, et à quel dessin de la fenêtre elle a servi.
    Prete(Rc<Image>, (u32, u32), u64),
    Ratee,
}
/// Assez pour un grand écran de miniatures.
pub const BUDGET: usize = 20 << 20;
const EN_MEME_TEMPS: usize = 6;
#[derive(Default)]
pub struct Images {
    cache: HashMap<Cle, Etat>,
    voulues: Vec<Cle>,
    en_cours: HashMap<u32, Cle>,
    dessin: u64,
    /// Combien sont arrivées depuis que plus rien n'était attendu.
    venues: usize,
    pub poids: usize,
    /// Ce que Windows dit de chaque genre de fichier.
    pub genres: HashMap<String, String>,
    /// Ces fins de noms n'ont jamais donné de miniature : inutile d'insister.
    sans: HashMap<String, u8>,
}
fn fin(p: &std::path::Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
const JAMAIS: u8 = 200;
impl Images {
    pub fn obtenir(&mut self, c: Cle) -> Option<Rc<Image>> {
        self.avec_taille(c).map(|x| x.0)
    }
    pub fn avec_taille(&mut self, c: Cle) -> Option<(Rc<Image>, (u32, u32))> {
        match self.cache.get_mut(&c) {
            Some(Etat::Prete(i, t, d)) => {
                *d = self.dessin;
                return Some((i.clone(), *t));
            }
            Some(_) => return None,
            None => {}
        }
        if c.voulu == Voulu::Vignette && self.sans.get(&fin(&c.chemin)).is_some_and(|n| (3..JAMAIS).contains(n)) {
            return None;
        }
        if !self.voulues.contains(&c) {
            self.voulues.push(c);
        }
        None
    }
    /// Elle a été demandée, et il n'y en a pas.
    #[cfg(test)]
    pub fn ratee(&self, c: &Cle) -> bool {
        matches!(self.cache.get(c), Some(Etat::Ratee))
    }
    /// Toute la liste va être redessinée : ce qui n'est pas redemandé ne se voit plus.
    pub fn nouveau_dessin(&mut self) {
        self.dessin += 1;
        self.voulues.clear();
    }
    /// La prochaine à demander, sous ce numéro.
    pub fn suivante(&mut self, numero: u32) -> Option<Cle> {
        if self.en_cours.len() >= EN_MEME_TEMPS || self.voulues.is_empty() {
            return None;
        }
        let c = self.voulues.remove(0);
        self.cache.insert(c.clone(), Etat::EnRoute);
        self.en_cours.insert(numero, c.clone());
        Some(c)
    }
    pub fn attend(&self) -> bool {
        !self.en_cours.is_empty() || !self.voulues.is_empty()
    }
    /// La part de ce qui se voit qui est déjà là, de 0 à 1.
    pub fn part(&self) -> f32 {
        let attendues = self.en_cours.len() + self.voulues.len();
        if attendues == 0 { 1.0 } else { self.venues as f32 / (self.venues + attendues) as f32 }
    }
    pub fn arrivee(&mut self, numero: u32, i: Option<Image>, nom: String, vraie: (u32, u32)) {
        let Some(c) = self.en_cours.remove(&numero) else { return };
        self.venues = if self.attend() { self.venues + 1 } else { 0 };
        if c.voulu == Voulu::Genre && !nom.is_empty() {
            self.genres.insert(if c.attributs & 16 != 0 { String::new() } else { fin(&c.chemin) }, nom);
        }
        if c.voulu == Voulu::Vignette {
            let n = self.sans.entry(fin(&c.chemin)).or_default();
            *n = if i.is_some() { JAMAIS } else { n.saturating_add((*n < JAMAIS) as u8) };
        }
        // Jetée entre-temps : la fenêtre a été réduite.
        if !matches!(self.cache.get(&c), Some(Etat::EnRoute)) {
            return;
        }
        let e = match i {
            Some(i) => {
                self.poids += i.poids();
                Etat::Prete(Rc::new(i), vraie, self.dessin)
            }
            None => Etat::Ratee,
        };
        self.cache.insert(c, e);
        self.alleger();
    }
    /// L'aide est partie sans répondre : ce qu'elle regardait n'est pas redemandé, c'est peut-être ce qui l'a fait tomber.
    pub fn perdues(&mut self) {
        self.venues = 0;
        for (_, c) in self.en_cours.drain() {
            self.cache.insert(c, Etat::Ratee);
        }
    }
    /// Revient sous la limite, par les plus anciennes. Jamais une image du dernier dessin : elle serait redemandée aussitôt, sans fin.
    fn alleger(&mut self) {
        while self.poids > BUDGET {
            let vieille = self.cache.iter().filter_map(|(k, e)| if let Etat::Prete(_, _, d) = e { (*d < self.dessin).then_some((*d, k)) } else { None }).min_by_key(|x| x.0).map(|x| x.1.clone());
            let Some(k) = vieille else { break };
            if let Some(Etat::Prete(i, ..)) = self.cache.remove(&k) {
                self.poids -= i.poids();
            }
        }
    }
    /// Un autre dossier : les miniatures de l'ancien ne servent plus, les icônes si.
    pub fn changer_de_dossier(&mut self) {
        self.venues = 0;
        let mut poids = 0;
        self.cache.retain(|c, e| {
            let garde = c.voulu == Voulu::Genre || matches!(e, Etat::EnRoute);
            if let (true, Etat::Prete(i, ..)) = (garde, &*e) {
                poids += i.poids();
            }
            garde
        });
        self.cache.shrink_to_fit();
        self.poids = poids;
        self.voulues = vec![];
    }
    pub fn vider(&mut self) {
        self.cache = HashMap::new();
        self.voulues = vec![];
        self.poids = 0;
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn c(n: usize, voulu: Voulu) -> Cle {
        Cle { voulu, px: 96, attributs: 0, date: 0, chemin: format!("C:\\{n}.jpg").into() }
    }
    fn grande() -> Option<Image> {
        Some(Image { w: 1024, h: 1024, px: vec![0; 1 << 20] })
    }
    #[test]
    fn seulement_ce_qui_se_voit() {
        let mut i = Images::default();
        i.nouveau_dessin();
        for n in 0..20 {
            assert!(i.obtenir(c(n, Voulu::Vignette)).is_none() && i.obtenir(c(n, Voulu::Vignette)).is_none());
        }
        let mut v = vec![];
        while let Some(x) = i.suivante(v.len() as u32) {
            v.push(x);
        }
        assert_eq!(v.len(), EN_MEME_TEMPS);
        assert_eq!(i.part(), 0.0);
        i.arrivee(5, grande(), String::new(), (1, 1));
        assert_eq!(i.part(), 1.0 / 20.0, "une venue sur vingt");
        // La personne a défilé : les suivantes de l'ancien écran ne partiront jamais.
        i.nouveau_dessin();
        i.obtenir(c(50, Voulu::Vignette));
        i.arrivee(0, grande(), String::new(), (1, 1));
        assert_eq!(i.suivante(9).unwrap(), c(50, Voulu::Vignette));
        assert!(i.suivante(10).is_none());
    }
    #[test]
    fn limite_de_memoire() {
        let mut i = Images::default();
        for tour in 0..12usize {
            i.nouveau_dessin();
            i.obtenir(c(tour, Voulu::Icone));
            i.suivante(tour as u32).unwrap();
            i.arrivee(tour as u32, grande(), String::new(), (0, 0));
        }
        assert!(i.poids <= BUDGET && i.obtenir(c(11, Voulu::Icone)).is_some() && i.obtenir(c(0, Voulu::Icone)).is_none());
        // Toutes à l'écran : elles restent, même au-delà de la limite.
        i.vider();
        i.nouveau_dessin();
        for n in 0..8 {
            i.obtenir(c(n, Voulu::Icone));
            i.suivante(n as u32);
            i.arrivee(n as u32, grande(), String::new(), (0, 0));
        }
        assert_eq!(i.poids, 32 << 20);
        i.changer_de_dossier();
        assert_eq!(i.poids, 0);
    }
    #[test]
    fn genres_sans_miniature() {
        let mut i = Images::default();
        i.nouveau_dessin();
        for n in 0..3 {
            i.obtenir(c(n, Voulu::Vignette));
            i.suivante(n as u32);
            i.arrivee(n as u32, None, String::new(), (0, 0));
        }
        assert!(i.ratee(&c(0, Voulu::Vignette)));
        i.obtenir(c(7, Voulu::Vignette));
        assert!(i.suivante(8).is_none(), "trois échecs, aucune réussite : on n'insiste pas");
        i.obtenir(c(1, Voulu::Genre));
        i.suivante(5);
        i.arrivee(5, None, "Image JPEG".into(), (0, 0));
        assert_eq!(i.genres["jpg"], "Image JPEG");
        i.obtenir(c(2, Voulu::Genre));
        i.suivante(6);
        i.perdues();
        assert!(!i.attend() && i.ratee(&c(2, Voulu::Genre)));
    }
}
