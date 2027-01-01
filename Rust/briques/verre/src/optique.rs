//! L'optique du verre, sans rien de Windows : une image, un bord bombé qui la dévie, un reflet, et la teinte qu'il faut pour lire dessus.

/// Une image en bleu, vert, rouge et présence. Les trois couleurs sont déjà multipliées par la présence.
#[derive(Clone, Default)]
pub struct Image {
    pub l: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

impl Image {
    pub fn unie(l: usize, h: usize, bvr: [u8; 3]) -> Image {
        Image { l, h, px: vec![[bvr[0], bvr[1], bvr[2], 255]; l * h] }
    }
    pub fn octets(&self) -> &[u8] {
        self.px.as_flattened()
    }
    fn a(&self, x: i32, y: i32) -> [u8; 4] {
        self.px[y.clamp(0, self.h as i32 - 1) as usize * self.l + x.clamp(0, self.l as i32 - 1) as usize]
    }
    /// Entre quatre points. En dehors, le bord se prolonge.
    pub fn lire(&self, x: f32, y: f32) -> [f32; 3] {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i32, y0 as i32);
        let (a, b, c, d) = (self.a(x0, y0), self.a(x0 + 1, y0), self.a(x0, y0 + 1), self.a(x0 + 1, y0 + 1));
        let (pb, pc, pd) = (fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy);
        let pa = 1.0 - pb - pc - pd;
        [0, 1, 2].map(|i| a[i] as f32 * pa + b[i] as f32 * pb + c[i] as f32 * pc + d[i] as f32 * pd)
    }
    /// Un flou doux : trois moyennes glissantes de suite valent presque une courbe en cloche.
    pub fn flouter(&mut self, sigma: f32) {
        if sigma < 0.4 || self.l < 2 || self.h < 2 {
            return;
        }
        let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
        for _ in 0..3 {
            let mut t = vec![[0u8; 4]; self.l * self.h];
            for (de, vers) in self.px.chunks_exact(self.l).zip(t.chunks_exact_mut(self.l)) {
                glisser(de, r, |i, v| vers[i] = v);
            }
            let mut colonne = vec![[0u8; 4]; self.h];
            for x in 0..self.l {
                (0..self.h).for_each(|y| colonne[y] = t[y * self.l + x]);
                glisser(&colonne, r, |y, v| self.px[y * self.l + x] = v);
            }
        }
    }
    /// Le flou mange les couleurs : on leur rend un peu de vie.
    pub fn aviver(&mut self, k: f32) {
        for p in &mut self.px {
            let gris = 0.114 * p[0] as f32 + 0.587 * p[1] as f32 + 0.299 * p[2] as f32;
            (0..3).for_each(|i| p[i] = (gris + (p[i] as f32 - gris) * k).clamp(0.0, 255.0) as u8);
        }
    }
}

fn glisser(de: &[[u8; 4]], r: usize, mut poser: impl FnMut(usize, [u8; 4])) {
    let n = de.len();
    let large = (2 * r + 1) as u32;
    let en = |i: isize| de[i.clamp(0, n as isize - 1) as usize];
    let mut s = [0u32; 3];
    for i in -(r as isize)..=r as isize {
        (0..3).for_each(|c| s[c] += en(i)[c] as u32);
    }
    for i in 0..n {
        poser(i, [(s[0] / large) as u8, (s[1] / large) as u8, (s[2] / large) as u8, 255]);
        let (sort, entre) = (en(i as isize - r as isize), en(i as isize + r as isize + 1));
        (0..3).for_each(|c| s[c] = s[c] + entre[c] as u32 - sort[c] as u32);
    }
}

/// La forme d'une plaque : arrondie, avec un bord bombé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forme {
    pub l: u32,
    pub h: u32,
    pub rayon: f32,
    /// Largeur du bord bombé.
    pub bord: f32,
    /// De combien de pixels il dévie, au plus.
    pub force: f32,
}

impl Forme {
    /// À combien de pixels du bord est ce point, vers l'intérieur.
    pub fn dedans(&self, x: f32, y: f32) -> f32 {
        -self.distance(x, y).0
    }
    /// La distance au bord (négative dedans) et la direction du dehors.
    fn distance(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let (ml, mh) = (self.l as f32 / 2.0, self.h as f32 / 2.0);
        let r = self.rayon.min(ml).min(mh);
        let (px, py) = (x - ml, y - mh);
        let (qx, qy) = (px.abs() - ml + r, py.abs() - mh + r);
        let (sx, sy) = (px.signum(), py.signum());
        if qx > 0.0 && qy > 0.0 {
            let d = qx.hypot(qy).max(1e-4);
            (d - r, sx * qx / d, sy * qy / d)
        } else if qx > qy {
            (qx - r, sx, 0.0)
        } else {
            (qy - r, 0.0, sy)
        }
    }
}

/// Un point du bord bombé.
pub struct Point {
    pub ou: u32,
    pub x: f32,
    pub y: f32,
    /// D'où vient la lumière qu'on y voit.
    pub dx: f32,
    pub dy: f32,
    /// Part visible : le contour est adouci.
    pub a: f32,
    /// De 0 (là où le bord commence) à 1 (tout dehors), en douceur.
    pub t: f32,
}

/// Le bord bombé, calculé une fois par forme. Le milieu de la plaque est plat : il ne dévie rien, et n'est pas dans la liste.
pub struct Lentille {
    pub forme: Forme,
    points: Vec<Point>,
}

impl Lentille {
    pub fn nouvelle(forme: Forme) -> Lentille {
        let mut points = vec![];
        let b = forme.bord.max(1.0);
        for y in 0..forme.h {
            let au_bord = (y as f32) < b.max(forme.rayon) + 1.0 || (forme.h - y) as f32 <= b.max(forme.rayon) + 1.0;
            let mut x = 0;
            while x < forme.l {
                // Sur un côté droit, on saute le milieu.
                if !au_bord && x as f32 > b + 1.0 && ((x as f32) < forme.l as f32 - b - 2.0) {
                    x = (forme.l as f32 - b - 2.0).ceil() as u32;
                    continue;
                }
                let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
                let (d, nx, ny) = forme.distance(cx, cy);
                let a = (0.5 - d).clamp(0.0, 1.0);
                if a > 0.0 && d > -b {
                    // Un quart de cercle : presque plat vers le milieu, très penché tout au bord.
                    let t = (1.0 + d / b).clamp(0.0, 1.0);
                    let m = forme.force * (1.0 - (1.0 - t * t).max(0.0).sqrt());
                    points.push(Point { ou: y * forme.l + x, x: cx, y: cy, dx: -nx * m, dy: -ny * m, a, t: t * t * (3.0 - 2.0 * t) });
                }
                x += 1;
            }
        }
        Lentille { forme, points }
    }
    /// À partir de combien de pixels du bord le milieu commence, sans rien laisser entre les deux.
    pub fn debut(&self) -> usize {
        self.forme.bord.max(1.0) as usize
    }
    /// Ce qu'on voit à travers le bord. `voir` donne la couleur du fond en un point de la plaque.
    pub fn rendre(&self, voir: impl Fn(f32, f32) -> [f32; 3], mut poser: impl FnMut(&Point, [f32; 3])) {
        for p in &self.points {
            let en = |k: f32| voir(p.x + p.dx * k, p.y + p.dy * k);
            // Le verre sépare un peu les couleurs, là où il penche le plus.
            let milieu = en(1.0);
            let c = if p.dx.abs() + p.dy.abs() > self.forme.force * 0.25 { [en(1.07)[0], milieu[1], en(0.93)[2]] } else { milieu };
            poser(p, c);
        }
    }
    /// La part visible de chaque point de la plaque : les coins sont arrondis.
    pub fn masque(&self) -> Vec<u8> {
        let f = &self.forme;
        let mut v = vec![255u8; (f.l * f.h) as usize];
        let r = f.rayon.ceil() as u32 + 1;
        for y in 0..f.h {
            for x in 0..f.l {
                if (x < r || x + r >= f.l) && (y < r || y + r >= f.h) {
                    v[(y * f.l + x) as usize] = ((0.5 - f.distance(x as f32 + 0.5, y as f32 + 0.5).0).clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
        }
        v
    }
}

/// La lumière sur le bord : elle vient d'en haut à gauche, et ressort un peu en bas à droite. Blanc plus ou moins transparent.
pub fn reflet(f: Forme, force: f32) -> Vec<u8> {
    let mut v = vec![0u8; (f.l * f.h * 4) as usize];
    let b = f.bord.max(2.0);
    for y in 0..f.h {
        for x in 0..f.l {
            let (d, nx, ny) = f.distance(x as f32 + 0.5, y as f32 + 0.5);
            let dedans = (0.5 - d).clamp(0.0, 1.0);
            if dedans == 0.0 || d < -b {
                continue;
            }
            let face = -(nx * 0.5 + ny * 0.866);
            let eclat = if face > 0.0 { face.powf(1.6) } else { (-face).powi(3) * 0.45 };
            // Un trait d'un pixel tout au bord, puis une lueur qui s'éteint vite.
            let trait_ = (1.0 - (d + 0.75).abs() / 0.95).clamp(0.0, 1.0);
            let lueur = (1.0 + d / b).clamp(0.0, 1.0).powi(3);
            let a = (trait_ * (0.16 + 0.62 * eclat) + lueur * 0.13 * eclat) * dedans * force;
            let o = ((y * f.l + x) * 4) as usize;
            v[o..o + 4].fill((a.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    v
}

fn lineaire(v: f32) -> f32 {
    let v = v / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
/// La clarté d'une couleur, de 0 à 1, comme la voit l'œil (règles d'accessibilité du web). Bleu, vert, rouge.
pub fn clarte(c: [f32; 3]) -> f32 {
    0.0722 * lineaire(c[0]) + 0.7152 * lineaire(c[1]) + 0.2126 * lineaire(c[2])
}
pub fn contraste(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (a, b) = (clarte(a) + 0.05, clarte(b) + 0.05);
    a.max(b) / a.min(b)
}

/// Le point le plus gênant pour lire dans cette zone : presque le plus clair sur un verre sombre, presque le plus foncé sur un verre clair.
pub fn genant(voir: impl Fn(f32, f32) -> [f32; 3], zone: (f32, f32, f32, f32), sombre: bool) -> [f32; 3] {
    const N: i32 = 24;
    let mut v: Vec<[f32; 3]> = (0..N * N).map(|i| voir(zone.0 + zone.2 * ((i % N) as f32 + 0.5) / N as f32, zone.1 + zone.3 * ((i / N) as f32 + 0.5) / N as f32)).collect();
    v.sort_by(|a, b| clarte(*a).total_cmp(&clarte(*b)));
    v[if sombre { v.len() * 97 / 100 } else { v.len() * 3 / 100 }]
}

/// Combien de teinte il faut poser sur ce fond pour que ce texte se lise : la plus légère qui atteint `voulu`, jamais moins que `mini`.
pub fn teinte(fond: [f32; 3], teinte: [f32; 3], texte: [f32; 3], voulu: f32, mini: f32) -> f32 {
    let mele = |a: f32| [0, 1, 2].map(|i| fond[i] * (1.0 - a) + teinte[i] * a);
    let mut a = mini;
    while a < 0.97 && contraste(mele(a), texte) < voulu {
        a += 0.01;
    }
    // Une plaque voulue unie l'est vraiment.
    a.min(mini.max(0.97))
}

#[cfg(test)]
mod essais {
    use super::*;
    fn damier() -> Image {
        let mut i = Image::unie(200, 100, [0; 3]);
        (0..i.px.len()).for_each(|n| i.px[n] = [(n % 200) as u8, (n / 200) as u8, 0, 255]);
        i
    }
    const F: Forme = Forme { l: 120, h: 60, rayon: 16.0, bord: 12.0, force: 30.0 };

    #[test]
    fn le_milieu_ne_devie_rien() {
        let (l, d) = (Lentille::nouvelle(F), damier());
        let mut v = vec![[-1.0f32; 2]; 120 * 60];
        l.rendre(|x, y| d.lire(40.0 + x, 20.0 + y), |p, c| v[p.ou as usize] = [c[0], p.a]);
        assert_eq!(v[30 * 120 + 60][1], -1.0, "milieu laissé au fond");
        assert_eq!(v[0][1], -1.0, "coin arrondi vide");
        let bleu = |x: usize| {
            let mut b = 0.0;
            l.rendre(|x, y| d.lire(40.0 + x, 20.0 + y), |p, c| if p.ou as usize == 30 * 120 + x { b = c[0] });
            b
        };
        // Là où le bord commence, l'image est à peine déplacée : pas de couture visible.
        assert!((bleu(11) - 51.0).abs() <= 1.0, "{}", bleu(11));
        // Tout au bord gauche, on voit bien plus à droite.
        assert!(bleu(0) > 40.0 + 15.0, "{}", bleu(0));
        let m = l.masque();
        assert_eq!((m[0], m[60], m[30 * 120], m[119]), (0, 255, 255, 0));
    }
    #[test]
    fn bord_symetrique() {
        let l = Lentille::nouvelle(F);
        let s: f32 = l.points.iter().map(|p| p.dx).sum::<f32>() + l.points.iter().map(|p| p.dy).sum::<f32>();
        assert!(s.abs() < 1.0, "{s}");
        assert!(l.points.len() < 120 * 60 / 2 + 400, "le milieu est sauté : {}", l.points.len());
    }
    #[test]
    fn flou() {
        let mut i = Image::unie(60, 40, [10, 20, 30]);
        i.px[20 * 60 + 30] = [255, 255, 255, 255];
        i.flouter(3.0);
        assert!(i.px[20 * 60 + 30][0] < 25 && i.px[0] == [10, 20, 30, 255]);
        let mut u = Image::unie(30, 30, [90, 90, 90]);
        u.aviver(1.5);
        assert_eq!(u.px[4], [90, 90, 90, 255], "un gris reste gris");
    }
    #[test]
    fn toujours_lisible() {
        let (sombre, texte, pale) = ([30.0, 23.0, 20.0], [244.0, 242.0, 241.0], [194.0, 184.0, 180.0]);
        for fond in [[255.0; 3], [0.0; 3], [0.0, 220.0, 255.0], [255.0, 80.0, 20.0], [128.0; 3]] {
            for t in [texte, pale] {
                let a = teinte(fond, sombre, t, 4.5, 0.2);
                let m = [0, 1, 2].map(|i| fond[i] * (1.0 - a) + sombre[i] * a);
                assert!(contraste(m, t) >= 4.45, "{fond:?} {t:?} {a}");
            }
        }
        assert_eq!(teinte([0.0; 3], sombre, texte, 4.5, 0.2), 0.2, "sur du noir, le verre reste clair");
        assert!((contraste([255.0; 3], [0.0; 3]) - 21.0).abs() < 0.01);
    }
    #[test]
    fn reflet_en_haut() {
        let r = reflet(F, 1.0);
        let a = |x: usize, y: usize| r[(y * 120 + x) * 4 + 3];
        assert!(a(60, 0) > a(60, 59) && a(60, 59) > 20 && a(60, 30) == 0, "{} {} {}", a(60, 0), a(60, 59), a(60, 30));
    }
}
