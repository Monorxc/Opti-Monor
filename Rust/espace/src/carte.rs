//! La carte d'un dossier : des rectangles l'un dans l'autre, dont la surface dit la place prise.
//!
//! Le rangement est celui des « squarified treemaps » (Bruls, Huizing et van Wijk, 2000) : du plus gros au plus petit, rangée après rangée le long du petit côté, tant que les rectangles restent proches du carré.
use crate::arbre::{Arbre, FICHIER};
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cadre {
    pub x: f64,
    pub y: f64,
    pub l: f64,
    pub h: f64,
}
impl Cadre {
    pub fn de(l: f64, h: f64) -> Cadre {
        Cadre { x: 0.0, y: 0.0, l, h }
    }
    pub fn surface(&self) -> f64 {
        self.l * self.h
    }
    pub fn dedans(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.l && y >= self.y && y < self.y + self.h
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    /// Le numéro du dossier.
    Dossier(u32),
    Fichier,
    /// Ce qui est trop petit pour être montré un par un : combien.
    Reste(u32),
    /// La place libre du disque.
    Libre,
    /// Utilisé d'après Windows, mais pas vu : pas encore lu, ou fermé.
    Inconnu,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Case {
    pub cadre: Cadre,
    pub sorte: Sorte,
    /// Son entrée dans l'arbre. Le reste d'un dossier : celle du dossier.
    pub entree: u32,
    pub taille: u64,
    /// Zéro : posé directement dans le dossier regardé.
    pub profondeur: u8,
    /// Son nom est écrit en haut, et ce qu'il contient est dessous.
    pub titre: bool,
    /// Ce qu'il contient est dessiné dedans.
    pub ouvert: bool,
    /// La case qui le contient. `None` : la carte elle-même.
    pub dans: Option<u32>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carte {
    pub cadre: Cadre,
    /// Un dossier vient toujours avant ce qu'il contient.
    pub cases: Vec<Case>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sens {
    Gauche,
    Droite,
    Haut,
    Bas,
}
/// Autour de ce qui a été lu, pour un disque entier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Autour {
    pub utilise: u64,
    pub libre: u64,
    /// La lecture n'est pas finie : ce qui manque reste au bord, pour que le reste ne saute pas d'un endroit à l'autre.
    pub en_cours: bool,
}
/// Plus petit que cela, rien ne se vise ni ne se lit : c'est montré avec les autres petits.
const MINI: f64 = 48.0;
/// La hauteur du nom d'un dossier, et la marge autour de ce qu'il contient.
pub const TITRE: f64 = 19.0;
pub const MARGE: f64 = 3.0;

/// Place `surfaces` dans `r`, rangée après rangée. Leur somme doit être la surface de `r`.
pub fn ranger(surfaces: &[f64], r: Cadre) -> Vec<Cadre> {
    let mut r = r;
    let mut v = Vec::with_capacity(surfaces.len());
    let mut i = 0;
    while i < surfaces.len() {
        let cote = r.l.min(r.h).max(1e-9);
        // Le pire des rectangles de la rangée : son grand côté divisé par le petit.
        let pire = |somme: f64, grand: f64, petit: f64| {
            let c2 = cote * cote;
            (c2 * grand / (somme * somme)).max(somme * somme / (c2 * petit.max(1e-9)))
        };
        let (mut somme, mut grand, mut petit) = (surfaces[i], surfaces[i], surfaces[i]);
        let mut fin = i + 1;
        while fin < surfaces.len() {
            let s = surfaces[fin];
            let (s2, g2, p2) = (somme + s, grand.max(s), petit.min(s));
            if pire(s2, g2, p2) > pire(somme, grand, petit) {
                break;
            }
            (somme, grand, petit, fin) = (s2, g2, p2, fin + 1);
        }
        // Une rangée debout le long du côté gauche, ou couchée en haut.
        let debout = r.l >= r.h;
        let epais = if fin == surfaces.len() { if debout { r.l } else { r.h } } else { (somme / cote).min(if debout { r.l } else { r.h }) };
        let mut ou = 0.0;
        for s in &surfaces[i..fin] {
            let long = if somme > 0.0 { cote * s / somme } else { 0.0 };
            v.push(if debout { Cadre { x: r.x, y: r.y + ou, l: epais, h: long } } else { Cadre { x: r.x + ou, y: r.y, l: long, h: epais } });
            ou += long;
        }
        r = if debout { Cadre { x: r.x + epais, l: (r.l - epais).max(0.0), ..r } } else { Cadre { y: r.y + epais, h: (r.h - epais).max(0.0), ..r } };
        i = fin;
    }
    v
}
/// Coupe un bord du cadre, le long du grand côté : ce qui reste, puis le bord.
fn couper(r: Cadre, part: f64) -> (Cadre, Cadre) {
    let part = part.clamp(0.0, 1.0);
    if r.l >= r.h {
        let l = r.l * part;
        (Cadre { l: r.l - l, ..r }, Cadre { x: r.x + r.l - l, l, ..r })
    } else {
        let h = r.h * part;
        (Cadre { h: r.h - h, ..r }, Cadre { y: r.y + r.h - h, h, ..r })
    }
}

impl Carte {
    /// La carte de ce dossier. `autour` : seulement pour un disque entier, dont la place libre et la place inconnue sont montrées.
    pub fn new(a: &Arbre, d: u32, cadre: Cadre, autour: Option<Autour>) -> Carte {
        let mut c = Carte { cadre, cases: vec![] };
        if cadre.l < 1.0 || cadre.h < 1.0 {
            return c;
        }
        let lu = a.taille(a.entree(d));
        let mut r = cadre;
        let mut inconnu = 0;
        if let Some(x) = autour {
            let total = x.utilise.max(lu).saturating_add(x.libre);
            let bord = |sorte, cadre, taille| Case { cadre, sorte, entree: 0, taille, profondeur: 0, titre: false, ouvert: false, dans: None };
            if x.libre > 0 {
                let (reste, l) = couper(r, x.libre as f64 / total as f64);
                c.cases.push(bord(Sorte::Libre, l, x.libre));
                r = reste;
            }
            inconnu = x.utilise.saturating_sub(lu);
            if x.en_cours && inconnu > 0 {
                let (reste, l) = couper(r, inconnu as f64 / x.utilise as f64);
                c.cases.push(bord(Sorte::Inconnu, l, inconnu));
                (r, inconnu) = (reste, 0);
            }
        }
        c.remplir(a, d, r, inconnu, None, 0);
        let mut i = 0;
        while i < c.cases.len() {
            let x = c.cases[i];
            if let (Sorte::Dossier(n), Some(r)) = (x.sorte, dedans(&x.cadre)) {
                if x.taille > 0 {
                    c.cases[i].titre = r.1;
                    c.cases[i].ouvert = true;
                    c.remplir(a, n, r.0, 0, Some(i as u32), x.profondeur.saturating_add(1));
                }
            }
            i += 1;
        }
        c
    }
    /// Pose ce que contient un dossier dans ce cadre.
    fn remplir(&mut self, a: &Arbre, d: u32, r: Cadre, inconnu: u64, dans: Option<u32>, profondeur: u8) {
        let x = a.dossiers[d as usize];
        let total = a.taille(x.entree).saturating_add(inconnu);
        if total == 0 || r.surface() < MINI {
            return;
        }
        let echelle = r.surface() / total as f64;
        let assez = |n: &u32| a.entrees[*n as usize].taille as f64 * echelle >= MINI;
        let ou = x.premier..x.premier + x.nombre;
        // Rangé, les premiers suffisent ; pendant la lecture, il faut les trouver. Dans les deux cas, seuls ceux qui seront vus sont triés.
        let mut v: Vec<u32> = if a.range { ou.take_while(assez).collect() } else { ou.filter(assez).collect() };
        if !a.range {
            v.sort_unstable_by_key(|n| (Reverse(a.entrees[*n as usize].taille), a.entrees[*n as usize].nom));
        }
        let vu = v.iter().fold(0u64, |t, n| t.saturating_add(a.entrees[*n as usize].taille));
        let mut cases: Vec<Case> = v.iter().map(|n| {
            let e = &a.entrees[*n as usize];
            Case { cadre: r, sorte: if e.dossier == FICHIER { Sorte::Fichier } else { Sorte::Dossier(e.dossier) }, entree: *n, taille: e.taille, profondeur, titre: false, ouvert: false, dans }
        }).collect();
        // Pendant la lecture, un total peut être en retard sur ce qu'il couvre.
        let reste = (total - inconnu).saturating_sub(vu);
        let mut glisser = |sorte, taille: u64| {
            if taille > 0 {
                let i = cases.partition_point(|c| c.taille >= taille);
                cases.insert(i, Case { cadre: r, sorte, entree: x.entree, taille, profondeur, titre: false, ouvert: false, dans });
            }
        };
        glisser(Sorte::Reste((x.nombre as usize - v.len()) as u32), reste);
        glisser(Sorte::Inconnu, inconnu);
        let surfaces: Vec<f64> = cases.iter().map(|c| c.taille as f64 * echelle).collect();
        for (c, r) in cases.iter_mut().zip(ranger(&surfaces, r)) {
            c.cadre = r;
        }
        self.cases.append(&mut cases);
    }
    /// La case sous ce point : la plus profonde.
    pub fn sous(&self, x: f64, y: f64) -> Option<usize> {
        self.cases.iter().rposition(|c| c.cadre.dedans(x, y))
    }
}
/// Le rectangle voisin, pour les flèches : le plus proche dans ce sens, parmi ceux qui ne le contiennent pas et qu'il ne contient pas.
pub fn voisin(v: &[Cadre], i: usize, sens: Sens) -> Option<usize> {
    let r = v.get(i)?;
    let (x, y) = (r.x + r.l / 2.0, r.y + r.h / 2.0);
    let ecart = |q: &Cadre| {
        // La distance dans le sens demandé, puis combien il faut se décaler de côté.
        let (devant, cote) = match sens {
            Sens::Gauche => (r.x - (q.x + q.l), (q.y - y).max(y - (q.y + q.h))),
            Sens::Droite => (q.x - (r.x + r.l), (q.y - y).max(y - (q.y + q.h))),
            Sens::Haut => (r.y - (q.y + q.h), (q.x - x).max(x - (q.x + q.l))),
            Sens::Bas => (q.y - (r.y + r.h), (q.x - x).max(x - (q.x + q.l))),
        };
        (devant > -0.5).then_some(devant.max(0.0) + 3.0 * cote.max(0.0))
    };
    // À distance égale, le premier : un dossier vient avant ce qu'il contient.
    v.iter().enumerate().filter(|(n, _)| *n != i).filter_map(|(n, q)| ecart(q).map(|e| (n, e))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}
/// La place laissée à ce que contient un dossier, et si son nom tient au-dessus. `None` : trop petit pour montrer dedans.
fn dedans(r: &Cadre) -> Option<(Cadre, bool)> {
    let titre = r.l >= 44.0 && r.h >= TITRE + 16.0;
    let marge = if titre { MARGE } else { 2.0 };
    let haut = if titre { TITRE } else { marge };
    let q = Cadre { x: r.x + marge, y: r.y + haut, l: r.l - 2.0 * marge, h: r.h - haut - marge };
    (q.l >= 8.0 && q.h >= 8.0).then_some((q, titre))
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::arbre::Vu;
    fn faux(v: &[(&str, u64)]) -> Arbre {
        Arbre::inventer("Z:\\", v)
    }
    /// Les cases posées au même endroit ne se chevauchent pas, ne sortent pas, et le remplissent.
    fn verifier(c: &Carte) {
        for (i, x) in c.cases.iter().enumerate() {
            let q = x.dans.map_or(c.cadre, |p| c.cases[p as usize].cadre);
            assert!(x.cadre.x >= q.x - 1e-6 && x.cadre.y >= q.y - 1e-6 && x.cadre.x + x.cadre.l <= q.x + q.l + 1e-6 && x.cadre.y + x.cadre.h <= q.y + q.h + 1e-6, "{x:?} sort de {q:?}");
            for y in c.cases[..i].iter().filter(|y| y.dans == x.dans) {
                let l = (x.cadre.x + x.cadre.l).min(y.cadre.x + y.cadre.l) - x.cadre.x.max(y.cadre.x);
                let h = (x.cadre.y + x.cadre.h).min(y.cadre.y + y.cadre.h) - x.cadre.y.max(y.cadre.y);
                assert!(l <= 1e-6 || h <= 1e-6, "{x:?} sur {y:?}");
            }
        }
        for p in std::iter::once(None).chain((0..c.cases.len() as u32).filter(|i| c.cases[*i as usize].ouvert).map(Some)) {
            let dedans: Vec<&Case> = c.cases.iter().filter(|x| x.dans == p).collect();
            let place = p.map_or(c.cadre, |p| super::dedans(&c.cases[p as usize].cadre).unwrap().0).surface();
            let somme: f64 = dedans.iter().map(|x| x.cadre.surface()).sum();
            assert!(dedans.is_empty() || (somme - place).abs() < 1e-3 * place, "{somme} pour {place}");
            // La surface dit la place : partout la même échelle à l'intérieur d'un dossier.
            let total: f64 = dedans.iter().map(|x| x.taille as f64).sum();
            for x in &dedans {
                let (vrai, vu) = (x.taille as f64 / total, x.cadre.surface() / place);
                assert!((vrai - vu).abs() < 1e-6, "{x:?} : {vrai} montré {vu}");
            }
        }
    }
    #[test]
    fn surfaces_justes() {
        // L'exemple de l'article : 6, 6, 4, 3, 2, 2, 1 dans 6 sur 4.
        let v = ranger(&[6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0], Cadre::de(6.0, 4.0));
        assert_eq!((v[0], v[1]), (Cadre { x: 0.0, y: 0.0, l: 3.0, h: 2.0 }, Cadre { x: 0.0, y: 2.0, l: 3.0, h: 2.0 }));
        assert!((v[2].l - 12.0 / 7.0).abs() < 1e-9 && (v[2].h - 7.0 / 3.0).abs() < 1e-9, "{:?}", v[2]);
        let a = faux(&[("jeux\\un\\a.pak", 700), ("jeux\\un\\b.pak", 500), ("jeux\\deux.bin", 300), ("films\\x.mkv", 900), ("films\\y.mkv", 90), ("seul.zip", 210)]);
        for (l, h) in [(1000.0, 600.0), (300.0, 900.0), (57.0, 33.0), (2560.0, 1300.0)] {
            let c = Carte::new(&a, 0, Cadre::de(l, h), None);
            verifier(&c);
            verifier(&Carte::new(&a, a.exact("Z:\\jeux").unwrap(), Cadre::de(l, h), None));
        }
        let c = Carte::new(&a, 0, Cadre::de(1000.0, 600.0), None);
        let jeux = c.cases.iter().find(|x| a.nom_de(x.entree) == "jeux").unwrap();
        assert!((jeux.cadre.surface() / 600_000.0 - 1500.0 / 2700.0).abs() < 1e-9 && jeux.titre);
        assert!(c.cases.iter().filter(|x| x.dans.is_none()).all(|x| x.cadre.l / x.cadre.h < 5.0 && x.cadre.h / x.cadre.l < 5.0), "proches du carré");
    }
    #[test]
    fn un_disque() {
        let a = faux(&[("a.bin", 300), ("b\\c.bin", 200)]);
        for en_cours in [false, true] {
            let c = Carte::new(&a, 0, Cadre::de(900.0, 500.0), Some(Autour { utilise: 600, libre: 400, en_cours }));
            verifier(&c);
            let part = |s: Sorte| c.cases.iter().find(|x| x.sorte == s).unwrap().cadre.surface() / 450_000.0;
            assert!((part(Sorte::Libre) - 0.4).abs() < 1e-9 && (part(Sorte::Inconnu) - 0.1).abs() < 1e-9);
        }
        // Windows dit parfois moins que ce qui a été lu : rien n'est inventé.
        let c = Carte::new(&a, 0, Cadre::de(900.0, 500.0), Some(Autour { utilise: 100, libre: 0, en_cours: false }));
        assert!(c.cases.iter().all(|x| x.sorte != Sorte::Inconnu && x.sorte != Sorte::Libre));
        verifier(&c);
        assert!(Carte::new(&faux(&[]), 0, Cadre::de(900.0, 500.0), None).cases.is_empty());
        assert!(Carte::new(&a, 0, Cadre::de(0.0, 500.0), None).cases.is_empty());
    }
    /// Cent mille petits fichiers ne font pas cent mille cases, et rien n'est perdu.
    #[test]
    fn les_petits() {
        let noms: Vec<String> = (0..100_000).map(|i| format!("p\\{i}")).collect();
        let mut v: Vec<(&str, u64)> = noms.iter().enumerate().map(|(i, n)| (n.as_str(), 1 + i as u64 % 13)).collect();
        v.push(("gros.bin", 5_000_000));
        // Sans passer par la recherche des doublons du faux disque, trop lente ici.
        let mut a = Arbre::vide("Z:\\");
        let (mut o, mut w, mut neufs) = (vec![], vec![], vec![]);
        for (n, t) in &v {
            w.push(Vu { taille: *t, nom: o.len() as u32, long: n.len() as u16, ..Default::default() });
            o.extend_from_slice(n.as_bytes());
        }
        a.remplir(0, &w, &o, &mut neufs);
        for range in [false, true] {
            if range { a.finir() } else { a.compter() }
            let c = Carte::new(&a, 0, Cadre::de(1000.0, 600.0), None);
            verifier(&c);
            assert_eq!(c.cases.iter().map(|x| x.taille).sum::<u64>(), a.compte().0);
            assert!(matches!(c.cases.iter().find(|x| x.sorte != Sorte::Fichier).unwrap().sorte, Sorte::Reste(100_000)) && c.cases.len() == 2);
        }
    }
    #[test]
    fn viser() {
        let a = faux(&[("jeux\\un.pak", 700), ("jeux\\deux.bin", 300), ("films\\x.mkv", 900), ("seul.zip", 210)]);
        let c = Carte::new(&a, 0, Cadre::de(1000.0, 600.0), None);
        for (i, x) in c.cases.iter().enumerate() {
            let (mx, my) = (x.cadre.x + x.cadre.l / 2.0, x.cadre.y + x.cadre.h / 2.0);
            let s = c.sous(mx, my).unwrap();
            assert!(s == i || (x.ouvert && c.cases[s].dans == Some(i as u32)));
        }
        assert_eq!(c.sous(-1.0, 5.0), None);
        // Aller puis revenir ; et au bord, plus rien.
        let v: Vec<Cadre> = c.cases.iter().map(|x| x.cadre).collect();
        let ou = |n: &str| c.cases.iter().position(|x| a.nom_de(x.entree) == n).unwrap();
        let jeux = ou("jeux");
        let droite = voisin(&v, jeux, Sens::Droite).unwrap();
        assert!(c.cases[droite].dans.is_none() && voisin(&v, droite, Sens::Gauche) == Some(jeux) && voisin(&v, jeux, Sens::Gauche).is_none());
        // De tout en haut, « bas » mène partout où il y a quelque chose dessous, sans jamais entrer dans un dossier.
        let bas = voisin(&v, droite, Sens::Bas).unwrap();
        assert!(c.cases[bas].dans.is_none() && voisin(&v, bas, Sens::Haut) == Some(droite) && voisin(&v, bas, Sens::Bas).is_none());
    }
}
