//! Où est chaque élément de la liste, sans jamais les parcourir tous : cent mille fichiers coûtent autant que dix.
use crate::toile::{r, R};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grille {
    /// La partie qui défile.
    pub zone: R,
    pub colonnes: usize,
    pub largeur: f32,
    pub hauteur: f32,
    pub combien: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sens {
    Haut,
    Bas,
    Gauche,
    Droite,
    PageHaut,
    PageBas,
    Debut,
    Fin,
}
impl Grille {
    pub fn lignes(zone: R, hauteur: f32, combien: usize) -> Grille {
        Grille { zone, colonnes: 1, largeur: zone.w, hauteur, combien }
    }
    pub fn cases(zone: R, largeur: f32, hauteur: f32, combien: usize) -> Grille {
        let colonnes = ((zone.w / largeur) as usize).max(1);
        Grille { zone, colonnes, largeur: zone.w / colonnes as f32, hauteur, combien }
    }
    /// La hauteur de tout, comme si l'écran était sans fin.
    pub fn total(&self) -> f64 {
        self.combien.div_ceil(self.colonnes) as f64 * self.hauteur as f64
    }
    pub fn defile_max(&self) -> f64 {
        (self.total() - self.zone.h as f64).max(0.0)
    }
    pub fn rect(&self, i: usize, defile: f64) -> R {
        let (l, c) = (i / self.colonnes, i % self.colonnes);
        r(self.zone.x + c as f32 * self.largeur, self.zone.y + (l as f64 * self.hauteur as f64 - defile) as f32, self.largeur, self.hauteur)
    }
    pub fn visibles(&self, defile: f64) -> std::ops::Range<usize> {
        if self.hauteur <= 0.0 {
            return 0..0;
        }
        let a = (defile / self.hauteur as f64).max(0.0) as usize * self.colonnes;
        let b = ((defile + self.zone.h as f64) / self.hauteur as f64).ceil().max(0.0) as usize * self.colonnes;
        a.min(self.combien)..b.min(self.combien)
    }
    pub fn sous(&self, x: f32, y: f32, defile: f64) -> Option<usize> {
        if !self.zone.contient(x, y) {
            return None;
        }
        let c = ((x - self.zone.x) / self.largeur) as usize;
        let i = ((y - self.zone.y) as f64 + defile) / self.hauteur as f64;
        let i = i as usize * self.colonnes + c;
        (c < self.colonnes && i < self.combien).then_some(i)
    }
    /// Où défiler pour que celui-ci se voie en entier, en bougeant le moins possible.
    pub fn montrer(&self, i: usize, defile: f64) -> f64 {
        let y = (i / self.colonnes) as f64 * self.hauteur as f64;
        defile.min(y).max(y + self.hauteur as f64 - self.zone.h as f64).clamp(0.0, self.defile_max())
    }
    /// Ceux que touche un cadre tracé à la souris (en position absolue, défilement compris).
    pub fn dans(&self, x: (f32, f32), y: (f64, f64)) -> Vec<usize> {
        let (h, n) = (self.hauteur as f64, self.combien.div_ceil(self.colonnes));
        let (l0, l1) = ((y.0 / h).max(0.0) as usize, ((y.1 / h).max(0.0) as usize + 1).min(n));
        if x.1 < self.zone.x || x.0 > self.zone.droite() || y.1 < 0.0 {
            return vec![];
        }
        let c = |x: f32| ((x - self.zone.x) / self.largeur).max(0.0) as usize;
        let (c0, c1) = (c(x.0).min(self.colonnes), (c(x.1) + 1).min(self.colonnes));
        (l0..l1).flat_map(|l| (c0..c1).map(move |c| l * self.colonnes + c)).filter(|i| *i < self.combien).collect()
    }
    pub fn aller(&self, i: usize, s: Sens) -> usize {
        if self.combien == 0 {
            return 0;
        }
        let page = ((self.zone.h / self.hauteur) as usize).max(2) - 1;
        let fin = self.combien - 1;
        let bas = |n: usize| {
            let j = i + n * self.colonnes;
            // La dernière ligne n'est pas toujours pleine.
            if j <= fin { j } else if i / self.colonnes < fin / self.colonnes { fin.min(j) } else { i }
        };
        match s {
            Sens::Haut => i.checked_sub(self.colonnes).unwrap_or(i),
            Sens::Bas => bas(1),
            Sens::Gauche => if self.colonnes > 1 { i.saturating_sub(1) } else { i },
            Sens::Droite => if self.colonnes > 1 { (i + 1).min(fin) } else { i },
            Sens::PageHaut => i.checked_sub(page * self.colonnes).unwrap_or(i % self.colonnes),
            Sens::PageBas => bas(page),
            Sens::Debut => 0,
            Sens::Fin => fin,
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn cent_mille_lignes() {
        let g = Grille::lignes(r(10.0, 100.0, 500.0, 600.0), 30.0, 100_000);
        assert_eq!((g.visibles(0.0), g.defile_max()), (0..20, 2_999_400.0));
        let fin = g.defile_max();
        assert_eq!(g.visibles(fin), 99_980..100_000);
        assert_eq!((g.sous(50.0, 101.0, fin), g.sous(50.0, 699.0, fin), g.sous(5.0, 101.0, 0.0)), (Some(99_980), Some(99_999), None));
        assert_eq!(g.rect(99_999, fin).bas(), 700.0);
        assert_eq!(g.montrer(99_999, 0.0), fin);
        assert_eq!(g.montrer(5, 90.0), 90.0, "déjà visible : rien ne bouge");
        assert_eq!((g.aller(0, Sens::Haut), g.aller(99_999, Sens::Bas), g.aller(3, Sens::Droite), g.aller(5, Sens::PageBas), g.aller(5, Sens::Fin)), (0, 99_999, 3, 24, 99_999));
    }
    #[test]
    fn des_cases() {
        let g = Grille::cases(r(0.0, 0.0, 450.0, 300.0), 100.0, 100.0, 10);
        assert_eq!((g.colonnes, g.total(), g.visibles(150.0)), (4, 300.0, 4..10));
        assert_eq!((g.aller(5, Sens::Bas), g.aller(7, Sens::Bas), g.aller(9, Sens::Bas), g.aller(9, Sens::Haut), g.aller(1, Sens::Haut)), (9, 9, 9, 5, 1));
        assert_eq!(g.sous(449.0, 250.0, 0.0), None, "la dernière ligne n'est pas pleine");
        assert_eq!(g.dans((50.0, 150.0), (50.0, 120.0)), [0, 1, 4, 5]);
        assert_eq!(g.dans((-20.0, 9999.0), (-50.0, 9999.0)).len(), 10);
        assert!(Grille::lignes(r(0.0, 0.0, 10.0, 10.0), 30.0, 0).visibles(0.0).is_empty());
    }
}
