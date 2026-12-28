//! Le fond de la fenêtre, d'après le thème choisi (`themes.rs`) : un dessin de lumière.
//! Il est calculé point par point à la vraie taille de la fenêtre : net partout, sans bande ni tache. Le verre a ainsi quelque chose à dévier.
use smooth_compose::painter::Bitmap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use verre::optique::{clarte, Image};

pub type Rvb = [f32; 3];

pub use crate::themes::Ambiance;
use crate::themes::Teintes;

pub const fn c(v: u32) -> Rvb {
    [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}

pub fn mele(a: Rvb, b: Rvb, t: f32) -> Rvb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
pub fn doux(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Peint une ligne du fond. `n` : largeur ; `pas` : taille d'un point, en part de la hauteur ; `y` : de 0 à 1.
fn ligne(t: &Teintes, sombre: bool, y: f32, pas: f32, rang: usize, sortie: &mut [[u8; 4]]) {
    let n = sortie.len();
    let large = n as f32 * pas;
    let base = mele(t.haut, t.bas, y);
    for (i, px) in sortie.iter_mut().enumerate() {
        let x = (i as f32 + 0.5) * pas;
        // La position le long de la fenêtre, de 0 à 1 : le dessin garde sa place quelle que soit la forme de la fenêtre.
        let u = x / large;
        let mut l = [0.0f32; 3];
        let mut fil = 0.0f32;
        for r in t.dessin {
            fil = fil.max(r.eclairer(t, u, y, large, pas, &mut l));
        }
        let couleur = if sombre {
            // La lumière s'ajoute, sans jamais brûler.
            let v = [0, 1, 2].map(|c| base[c] + (1.0 - base[c]) * (1.0 - (-l[c] * 0.80).exp()));
            // Un titre blanc posé à même le fond doit se lire, même sur la partie la plus vive.
            let k = 0.2126 * v[0] * v[0] + 0.7152 * v[1] * v[1] + 0.0722 * v[2] * v[2];
            // Sous les phrases du haut de la page, encore un peu moins vif. Un trait fin comme un cheveu, lui, peut briller.
            let haut = 1.0 - doux(0.6, 1.0, y / (230.0 * pas).min(0.30));
            let (genou, marge) = (0.09 - 0.035 * haut, 0.065 - 0.035 * haut + 0.16 * fil.min(1.0) * (1.0 - haut));
            if k > genou {
                let f = ((genou + marge * (1.0 - (-(k - genou) / marge).exp())) / k).sqrt();
                v.map(|x| x * f)
            } else {
                v
            }
        } else {
            // Sur du clair, la soie teinte le papier.
            let f = (l[0] + l[1] + l[2]) / 3.0;
            [0, 1, 2].map(|c| base[c] * (1.0 - (1.0 - (-f * 1.3).exp())) + (l[c] / f.max(1e-4) * 0.78).min(1.0) * (1.0 - (-f * 1.3).exp()))
        };
        // Un grain d'un ton au plus : aucune marche dans les dégradés.
        let n = grain(i, rang);
        let v = couleur.map(|c| (c * 255.0 + n).clamp(0.0, 255.0) as u8);
        *px = [v[2], v[1], v[0], 255];
    }
}

/// Le fond tout entier, en `l` × `h` points.
pub fn peindre(a: Ambiance, sombre: bool, jeu: bool, l: usize, h: usize) -> Image {
    let (l, h) = (l.max(2), h.max(2));
    let t = Teintes::nouvelles(a, sombre, jeu);
    let mut im = Image { l, h, px: vec![[0; 4]; l * h] };
    let pas = 1.0 / h as f32;
    let ouvriers = if l * h < 60_000 { 1 } else { std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6) };
    let part = h.div_ceil(ouvriers);
    std::thread::scope(|s| {
        for (n, bande) in im.px.chunks_mut(part * l).enumerate() {
            let t = &t;
            s.spawn(move || {
                for (i, rang) in bande.chunks_exact_mut(l).enumerate() {
                    let y = n * part + i;
                    ligne(t, sombre, (y as f32 + 0.5) * pas, pas, y, rang);
                }
            });
        }
    });
    im
}

// ------------------------------------------------------- Le verre dépoli ------

/// La clarté que le fond d'une carte ne dépasse jamais, une fois vu à travers le verre : les textes s'y lisent toujours. Sur le thème clair, c'est l'inverse : jamais plus sombre.
pub const PLAFOND: f32 = 0.060;
pub const PLANCHER: f32 = 0.66;
/// La même chose pour un fond d'écran, sous les textes écrits à même le fond.
const PLAFOND_PAPIER: f32 = 0.075;
const PLANCHER_PAPIER: f32 = 0.72;

/// Tout ce dont un fond dépend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Demande {
    pub ambiance: Ambiance,
    pub sombre: bool,
    pub jeu: bool,
    pub taille: (usize, usize),
    /// Le verre : de 0 (clair) à 1 (teinté).
    pub verre: f32,
    pub k: f32,
    pub coin: (i32, i32),
}
pub struct Decor {
    pub demande: Demande,
    /// Le fond, net, à la vraie taille.
    pub net: Image,
    /// Le même, un point pour quatre : ce que le bord du verre dévie.
    pub demi: Image,
    /// Le même vu à travers le verre des cartes, un point pour quatre.
    pub givre: Image,
}
/// Le fond d'écran déjà lu, avec la taille et l'endroit pour lesquels il l'a été.
pub type Photo = std::sync::Arc<Image>;

/// `rapide` : en tout petit, pour ne jamais montrer une fenêtre vide.
pub fn preparer(d: Demande, photo: Option<&Image>, rapide: bool) -> Decor {
    let n = if rapide { 8 } else { 1 };
    let (l, h) = (d.taille.0 / n, d.taille.1 / n);
    let net = match photo.filter(|_| d.ambiance == Ambiance::Papier) {
        Some(p) => temperer(p, d.sombre),
        None => peindre(d.ambiance, d.sombre, d.jeu, l, h),
    };
    let demi = reduire(&net);
    let givre = givrer(&demi, d.sombre, d.verre, (5.0 + 34.0 * d.verre) * d.k / (2 * n) as f32);
    Decor { demande: d, net, demi: adoucir(&demi, 3.0 * d.k / n as f32), givre }
}

/// Un rien de flou : ce que le bord du verre dévie ne finit jamais par une arête dure.
fn adoucir(i: &Image, sigma: f32) -> Image {
    let mut px: Vec<[f32; 3]> = i.px.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    flouter(&mut px, i.l, i.h, sigma);
    Image { l: i.l, h: i.h, px: px.iter().map(|p| [(p[0] + 0.5) as u8, (p[1] + 0.5) as u8, (p[2] + 0.5) as u8, 255]).collect() }
}

/// Un point pour quatre.
fn reduire(i: &Image) -> Image {
    let (l, h) = ((i.l / 2).max(1), (i.h / 2).max(1));
    let mut px = Vec::with_capacity(l * h);
    for y in 0..h {
        let (a, b) = (&i.px[y * 2 * i.l..], &i.px[(y * 2 + 1).min(i.h - 1) * i.l..]);
        for x in 0..l {
            let (x0, x1) = (x * 2, (x * 2 + 1).min(i.l - 1));
            px.push(std::array::from_fn(|c| ((a[x0][c] as u32 + a[x1][c] as u32 + b[x0][c] as u32 + b[x1][c] as u32 + 2) / 4) as u8));
        }
    }
    Image { l, h, px }
}

/// Un fond d'écran trop clair pour y écrire en blanc est assombri d'un coup, jamais taché ; l'inverse sur le thème clair.
fn temperer(i: &Image, sombre: bool) -> Image {
    let mut v: Vec<[f32; 3]> = i.px.iter().step_by((i.px.len() / 4000).max(1)).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    v.sort_by(|a, b| clarte(*a).total_cmp(&clarte(*b)));
    let pire = v[v.len() * if sombre { 98 } else { 2 } / 100];
    let mut f = 0.12f32;
    let vers = if sombre { 0.0 } else { 255.0 };
    let mele = |c: f32, f: f32| c + (vers - c) * f;
    while f < 0.97 && if sombre { clarte(pire.map(|c| mele(c, f))) > PLAFOND_PAPIER } else { clarte(pire.map(|c| mele(c, f))) < PLANCHER_PAPIER } {
        f += 0.01;
    }
    let table: [u8; 256] = std::array::from_fn(|c| (mele(c as f32, f) + 0.5) as u8);
    Image { l: i.l, h: i.h, px: i.px.iter().map(|p| [table[p[0] as usize], table[p[1] as usize], table[p[2] as usize], 255]).collect() }
}

/// Une couleur vue à travers le verre : un peu plus claire sur un thème sombre, laiteuse sur un thème clair. Bleu, vert, rouge, de 0 à 255.
pub fn lever(c: [f32; 3], sombre: bool, v: f32) -> [f32; 3] {
    if sombre {
        const PANNEAU: [f32; 3] = [48.0, 38.0, 34.0];
        [0, 1, 2].map(|i| {
            let x = c[i] + (255.0 - c[i]) * 0.075;
            x + (PANNEAU[i] - x) * 0.72 * v
        })
    } else {
        c.map(|x| x + (255.0 - x) * (0.52 + 0.36 * v))
    }
}
/// Ramène une couleur dans la clarté où le texte se lit, en douceur et sans changer sa teinte.
fn borner(mut c: [f32; 3], sombre: bool) -> [f32; 3] {
    let k = clarte(c);
    if sombre {
        let genou = PLAFOND * 0.55;
        if k > genou {
            let voulu = genou + (PLAFOND - genou) * (1.0 - (-(k - genou) / (PLAFOND - genou)).exp());
            for _ in 0..2 {
                let f = (voulu / clarte(c)).powf(1.0 / 2.2);
                c = c.map(|x| x * f);
            }
        }
    } else {
        let mut n = 0;
        while clarte(c) < PLANCHER && n < 40 {
            c = c.map(|x| x + (255.0 - x) * 0.06);
            n += 1;
        }
    }
    c
}

/// Le fond vu à travers une carte. Calculé en nombres à virgule sur une image réduite, puis agrandi avec un grain d'un ton : aucune marche.
fn givrer(demi: &Image, sombre: bool, v: f32, sigma: f32) -> Image {
    let pas = if demi.l.min(demi.h) >= 160 { 2 } else { 1 };
    let (l, h) = ((demi.l / pas).max(1), (demi.h / pas).max(1));
    let mut px: Vec<[f32; 3]> = Vec::with_capacity(l * h);
    for y in 0..h {
        for x in 0..l {
            let mut s = [0.0f32; 3];
            for dy in 0..pas {
                let rang = (y * pas + dy).min(demi.h - 1) * demi.l;
                for dx in 0..pas {
                    let p = demi.px[rang + (x * pas + dx).min(demi.l - 1)];
                    (0..3).for_each(|c| s[c] += p[c] as f32);
                }
            }
            px.push(s.map(|c| c / (pas * pas) as f32));
        }
    }
    flouter(&mut px, l, h, sigma / pas as f32);
    let vie = 1.30 + 0.25 * v;
    for p in &mut px {
        let gris = 0.114 * p[0] + 0.587 * p[1] + 0.299 * p[2];
        *p = borner(lever(p.map(|c| (gris + (c - gris) * vie).clamp(0.0, 255.0)), sombre, v), sombre);
    }
    let mut im = Image { l: demi.l, h: demi.h, px: Vec::with_capacity(demi.l * demi.h) };
    for y in 0..demi.h {
        let fy = ((y as f32 + 0.5) / pas as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (y0, ty) = (fy as usize, fy.fract());
        let (a, b) = (&px[y0 * l..(y0 + 1) * l], &px[(y0 + 1).min(h - 1) * l..]);
        for x in 0..demi.l {
            let fx = ((x as f32 + 0.5) / pas as f32 - 0.5).clamp(0.0, (l - 1) as f32);
            let (x0, tx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(l - 1);
            let n = grain(x, y);
            let q = |c: usize| {
                let (haut, bas) = (a[x0][c] + (a[x1][c] - a[x0][c]) * tx, b[x0][c] + (b[x1][c] - b[x0][c]) * tx);
                (haut + (bas - haut) * ty + n).clamp(0.0, 255.0) as u8
            };
            im.px.push([q(0), q(1), q(2), 255]);
        }
    }
    im
}
/// Entre 0 et 1, sans motif visible.
pub fn grain(x: usize, y: usize) -> f32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    let h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 12)) & 1023) as f32 / 1024.0
}
/// Trois moyennes glissantes de suite, en long puis en large.
fn flouter(px: &mut Vec<[f32; 3]>, l: usize, h: usize, sigma: f32) {
    if sigma < 0.4 || l < 2 || h < 2 {
        return;
    }
    let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as isize;
    let passe = |de: &[[f32; 3]], vers: &mut [[f32; 3]], n: usize, m: usize| {
        // Chaque rang de `de` devient une colonne de `vers` : deux passes remettent l'image à l'endroit.
        for (j, rang) in de.chunks_exact(n).enumerate() {
            let en = |i: isize| rang[i.clamp(0, n as isize - 1) as usize];
            let mut s = [0.0f32; 3];
            (-r..=r).for_each(|i| (0..3).for_each(|c| s[c] += en(i)[c]));
            for i in 0..n {
                vers[i * m + j] = s.map(|x| x / (2 * r + 1) as f32);
                let (sort, entre) = (en(i as isize - r), en(i as isize + r + 1));
                (0..3).for_each(|c| s[c] += entre[c] - sort[c]);
            }
        }
    };
    let mut autre = vec![[0.0f32; 3]; px.len()];
    for _ in 0..3 {
        passe(px, &mut autre, l, h);
        passe(&autre, px, h, l);
    }
}

// ------------------------------------------------------- Les petites images ------

/// Une image déjà prête, que deux dessins peuvent partager.
#[derive(Clone)]
pub struct Vignette(pub Rc<Bitmap>);
impl Vignette {
    /// Des pixels déjà lus ailleurs (l'icône d'un programme) : BGRA, multipliés par leur transparence.
    pub fn pixels(l: u32, h: u32, bgra: Vec<u8>) -> Vignette {
        Vignette(Bitmap::new(l, h, bgra))
    }
}
impl PartialEq for Vignette {
    fn eq(&self, a: &Vignette) -> bool {
        Rc::ptr_eq(&self.0, &a.0)
    }
}
impl std::fmt::Debug for Vignette {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Vignette({}x{})", self.0.w, self.0.h)
    }
}
type Cle = (Ambiance, bool, bool, u32, u32);
thread_local! {
    static VIGNETTES: RefCell<HashMap<Cle, Vignette>> = RefCell::default();
    static PHOTO: RefCell<Option<Photo>> = const { RefCell::new(None) };
}
/// Le fond d'écran a été lu, ou a changé.
pub fn retenir(p: Photo) {
    PHOTO.with(|x| *x.borrow_mut() = Some(p));
    VIGNETTES.with(|v| v.borrow_mut().retain(|c, _| c.0 != Ambiance::Papier));
}
/// À la fermeture : ces images appartiennent à Windows, qui veut les ravoir avant la fin.
pub fn oublier() {
    VIGNETTES.with(|v| v.borrow_mut().clear());
    PHOTO.with(|p| *p.borrow_mut() = None);
}
/// Les fonds en petit se refont en un instant : pas la peine de les garder quand personne ne regarde.
pub fn alleger() {
    VIGNETTES.with(|v| *v.borrow_mut() = HashMap::new());
}
/// Un fond en petit, en pixels.
pub fn vignette(a: Ambiance, sombre: bool, jeu: bool, l: u32, h: u32) -> Vignette {
    let (l, h) = (l.clamp(4, 900), h.clamp(4, 600));
    VIGNETTES.with(|v| {
        let mut v = v.borrow_mut();
        if v.len() > 160 {
            v.clear();
        }
        v.entry((a, sombre, jeu, l, h))
            .or_insert_with(|| {
                let photo = PHOTO.with(|p| p.borrow().clone()).filter(|_| a == Ambiance::Papier);
                let i = match photo {
                    Some(p) => {
                        let mut p = (*p).clone();
                        while p.l >= l as usize * 2 && p.h >= h as usize * 2 {
                            p = reduire(&p);
                        }
                        p
                    }
                    None => {
                        let mut i = peindre(a, sombre, jeu, l as usize, h as usize);
                        if sombre {
                            // Si petit, un fond sombre a besoin d'un peu plus de lumière pour montrer ses couleurs.
                            i.px.iter_mut().for_each(|p| (0..3).for_each(|c| p[c] = (p[c] as f32 * 1.4).min(255.0) as u8));
                        }
                        i
                    }
                };
                Vignette(Bitmap::new(i.l as u32, i.h as u32, i.octets().to_vec()))
            })
            .clone()
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    fn demande(ambiance: Ambiance, sombre: bool, jeu: bool, verre: f32) -> Demande {
        Demande { ambiance, sombre, jeu, taille: (590, 450), verre, k: 1.0, coin: (0, 0) }
    }
    #[test]
    fn les_cartes_restent_lisibles() {
        let blanc = Image::unie(590, 450, [255; 3]);
        let noir = Image::unie(590, 450, [0; 3]);
        // Chaque thème à part, quelques-uns à la fois.
        for groupe in crate::themes::FICHES.map(|f| f.ambiance).chunks(9) {
            std::thread::scope(|s| {
                for a in groupe {
                    let (blanc, noir) = (&blanc, &noir);
                    s.spawn(move || {
                        // Seul le fond d'écran dépend de la photo.
                        let photos: &[&Image] = if *a == Ambiance::Papier { &[blanc, noir] } else { &[blanc] };
                        for (sombre, jeu, v) in [(true, false, 0.0), (true, true, 0.2), (true, false, 1.0), (false, false, 0.0), (false, true, 1.0)] {
                            for p in photos {
                                let d = preparer(demande(*a, sombre, jeu, v), Some(p), false);
                                let k = d.givre.px.iter().map(|p| clarte([p[0] as f32, p[1] as f32, p[2] as f32]));
                                if sombre {
                                    let m = k.fold(0.0, f32::max);
                                    assert!(m <= PLAFOND * 1.08, "{a:?} {jeu} {v} : {m}");
                                } else {
                                    let m = k.fold(1.0, f32::min);
                                    assert!(m >= PLANCHER * 0.96, "{a:?} {jeu} {v} : {m}");
                                }
                            }
                        }
                    });
                }
            });
        }
    }
    #[test]
    fn le_verre_est_plus_clair_que_le_fond() {
        // Une carte ne doit jamais ressembler à un trou noir : là où le fond est sombre, elle est plus claire que lui.
        let d = preparer(demande(Ambiance::Aube, true, false, 0.2), None, false);
        let k = |i: &Image, n: usize| clarte([i.px[n][0] as f32, i.px[n][1] as f32, i.px[n][2] as f32]);
        let sombres: Vec<usize> = (0..d.demi.px.len()).filter(|n| k(&d.demi, *n) < 0.02).collect();
        assert!(sombres.len() > d.demi.px.len() / 4);
        assert!(sombres.iter().all(|n| k(&d.givre, *n) > k(&d.demi, *n)));
    }
    #[test]
    fn meme_dessin_en_petit() {
        let (p, g) = (peindre(Ambiance::Aube, true, false, 60, 45), peindre(Ambiance::Aube, true, false, 600, 450));
        let (a, b) = (p.lire(30.0, 30.0), g.lire(300.0, 300.0));
        assert!((0..3).all(|c| (a[c] - b[c]).abs() < 14.0), "{a:?} {b:?}");
    }
}
