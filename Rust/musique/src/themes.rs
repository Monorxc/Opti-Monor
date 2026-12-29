//! Les thèmes, et les couleurs prises dans la pochette. Le verre est toujours plus clair que le fond, et le fond toujours assez calme pour que les textes se lisent.
use crate::toile::{rvb, Fond, Image, C, LUEURS};

pub struct Theme {
    pub sombre: bool,
    /// Le fond, puis trois lueurs : en haut à gauche, à droite, en bas.
    pub lueurs: [u32; 4],
    pub accent: u32,
}
/// Leurs noms sont dans `pages::nom_theme`.
pub const THEMES: [Theme; 6] = [
    Theme { sombre: true, lueurs: [0x0a0f1e, 0x274b8f, 0x1c6f8c, 0x3a2f86], accent: 0x8fc0ff }, // Nuit bleue
    Theme { sombre: true, lueurs: [0x100a1f, 0x5a2f9c, 0x8a2f7d, 0x2b3c96], accent: 0xc9a6ff }, // Ultraviolet
    Theme { sombre: true, lueurs: [0x170b0a, 0x8c3a22, 0x94601d, 0x6b2145], accent: 0xffb27a }, // Braise
    Theme { sombre: true, lueurs: [0x08130f, 0x1f6b4a, 0x2c6f73, 0x47691f], accent: 0x93e0ae }, // Forêt
    Theme { sombre: true, lueurs: [0x101114, 0x3d424c, 0x4a4650, 0x33404a], accent: 0xe4e7ee }, // Graphite
    Theme { sombre: false, lueurs: [0xe6ecf6, 0xc4d8ff, 0xffd9c9, 0xd6ccff], accent: 0x1f4fae }, // Matin clair
];

/// Toutes les couleurs d'un moment, prêtes à peindre.
pub struct Teintes {
    pub sombre: bool,
    pub fond: Fond,
    pub texte: C,
    pub discret: C,
    pub accent: C,
    /// Le bouton principal et ce qui est choisi, puis ce qui est écrit dessus.
    pub pastille: C,
    pub sur_pastille: C,
    pub verre: (C, C),
    pub bord: (C, C),
    pub touche: C,
    pub survol: C,
    pub creux: C,
    pub flottant: C,
    pub alerte: C,
}
const LISIBLE: f32 = 4.6;

impl Teintes {
    pub fn nouvelles(t: &Theme, pochette: Option<[C; 3]>) -> Teintes {
        let (b, n) = (C::BLANC, C::NOIR);
        let mut r = if t.sombre {
            Teintes { sombre: true, fond: vec![], texte: rvb(0xf6f7f9), discret: rvb(0xd9dde6), accent: rvb(t.accent), pastille: b.a(0.94), sur_pastille: rvb(0x0d0f14), verre: (b.a(0.135), b.a(0.075)), bord: (b.a(0.30), b.a(0.07)), touche: b.a(0.115), survol: b.a(0.075), creux: b.a(0.16), flottant: C::NOIR, alerte: rvb(0xf2c267) }
        } else {
            Teintes { sombre: false, fond: vec![], texte: rvb(0x14161b), discret: rvb(0x454a55), accent: rvb(t.accent), pastille: rvb(0x1b2030), sur_pastille: b, verre: (b.a(0.72), b.a(0.50)), bord: (b.a(0.95), b.a(0.45)), touche: b.a(0.78), survol: n.a(0.05), creux: n.a(0.12), flottant: C::NOIR, alerte: rvb(0x744c00) }
        };
        let mut l = t.lueurs.map(rvb);
        if let Some(p) = pochette {
            for (i, c) in p.into_iter().enumerate() {
                l[i + 1] = if t.sombre { c } else { c.vers(b, 0.62) };
            }
            l[0] = if t.sombre { p[0].vers(n, 0.86) } else { p[0].vers(b, 0.86) };
            r.accent = p[1].vers(b, if t.sombre { 0.35 } else { 0.0 });
        }
        let l = l.map(|c| r.calmer(c));
        r.flottant = if t.sombre { l[0].vers(l[1], 0.35).vers(b, 0.13) } else { l[0].vers(b, 0.75) };
        // L'accent se lit partout où il est écrit.
        let pires: Vec<C> = l.iter().map(|c| r.sous_le_texte(*c)).collect();
        for _ in 0..40 {
            if pires.iter().all(|p| r.accent.contraste(*p) >= LISIBLE) {
                break;
            }
            r.accent = r.accent.vers(if t.sombre { b } else { n }, 0.08);
        }
        r.fond = peindre(&l);
        r
    }
    /// Le verre et le survol posés sur cette couleur : l'endroit le plus difficile à lire.
    pub fn sous_le_texte(&self, c: C) -> C {
        let v = self.verre.0.sur(c);
        if self.sombre { self.survol.sur(v) } else { self.survol.sur(self.verre.1.sur(c)) }
    }
    /// Assombrit (ou éclaircit) une lueur jusqu'à ce que le texte discret se lise dessus.
    fn calmer(&self, mut c: C) -> C {
        for _ in 0..60 {
            if self.discret.contraste(self.sous_le_texte(c)) >= LISIBLE {
                break;
            }
            c = c.vers(if self.sombre { C::NOIR } else { C::BLANC }, 0.06);
        }
        c
    }
}
fn peindre(l: &[C; 4]) -> Fond {
    let (w, h) = LUEURS;
    let taches = [(0.08f32, 0.05f32, 0.62f32), (0.98, 0.22, 0.58), (0.45, 1.08, 0.60)];
    (0..w * h).map(|i| {
        let (x, y) = ((i % w) as f32 / (w - 1) as f32, (i / w) as f32 / (h - 1) as f32);
        let mut c = l[0];
        for ((cx, cy, ray), t) in taches.iter().zip(&l[1..]) {
            let d = ((x - cx).powi(2) + (y - cy).powi(2)) / (ray * ray);
            c = c.vers(*t, (-d * 1.9).exp() * 0.92);
        }
        [c.0 * 255.0, c.1 * 255.0, c.2 * 255.0]
    }).collect()
}
/// Trois couleurs qui résument une image : les plus présentes, en préférant les vives, et différentes entre elles.
pub fn dominantes(i: &Image) -> [C; 3] {
    let mut cases = vec![[0u32; 4]; 512];
    let pas = (i.px.len() / 4000).max(1);
    for p in i.px.iter().step_by(pas) {
        let (r, g, b) = (p >> 16 & 255, p >> 8 & 255, p & 255);
        let c = &mut cases[(r >> 5 << 6 | g >> 5 << 3 | b >> 5) as usize];
        *c = [c[0] + r, c[1] + g, c[2] + b, c[3] + 1];
    }
    let mut v: Vec<(f32, C)> = cases.iter().filter(|c| c[3] > 0).map(|c| {
        let f = |i: usize| c[i] as f32 / c[3] as f32 / 255.0;
        let x = C(f(0), f(1), f(2), 1.0);
        let (haut, bas) = (x.0.max(x.1).max(x.2), x.0.min(x.1).min(x.2));
        ((c[3] as f32).sqrt() * (0.12 + (haut - bas) * 1.6) * if haut < 0.12 { 0.2 } else { 1.0 }, x)
    }).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let Some(premiere) = v.first().map(|x| x.1) else { return [rvb(0x3d424c); 3] };
    let mut r = vec![premiere];
    for (_, c) in &v {
        if r.len() < 3 && r.iter().all(|o| (o.0 - c.0).abs() + (o.1 - c.1).abs() + (o.2 - c.2).abs() > 0.42) {
            r.push(*c);
        }
    }
    while r.len() < 3 {
        r.push(premiere.vers(C::BLANC, 0.18 * r.len() as f32));
    }
    [r[0], r[1], r[2]]
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Chaque thème, et des pochettes difficiles : blanche, noire, jaune vif... Tout doit rester lisible.
    #[test]
    fn toujours_lisible() {
        let mut p = vec![None];
        p.extend([0xffffff, 0x000000, 0xffee00, 0xff0000, 0x00ffff, 0x808080].map(|c| Some([rvb(c), rvb(0xffffff), rvb(c)])));
        for t in &THEMES {
            for p in &p {
                let c = Teintes::nouvelles(t, *p);
                for x in &c.fond {
                    let f = C(x[0] / 255.0, x[1] / 255.0, x[2] / 255.0, 1.0);
                    let s = c.sous_le_texte(f);
                    let k = [c.texte, c.discret, c.accent].map(|e| e.contraste(s));
                    assert!(k.iter().all(|k| *k >= 4.4), "{:x} {p:?} {k:?}", t.accent);
                    assert!(c.verre.1.sur(f).clarte() >= f.clarte(), "le verre est plus clair que le fond");
                }
                assert!(c.discret.contraste(c.flottant) >= 4.5 && c.sur_pastille.contraste(c.pastille.sur(c.flottant)) > 7.0 && c.alerte.contraste(c.flottant) > 4.0, "{:x}", t.accent);
            }
        }
    }
    #[test]
    fn couleurs_d_une_image() {
        let mut px = vec![0xff202020; 600];
        px.extend(vec![0xffe03020; 300]);
        px.extend(vec![0xff2050d0; 100]);
        let d = dominantes(&Image { w: 100, h: 10, px });
        assert!(d[0].0 > 0.8 && d[1].2 > 0.7, "{d:?}");
        assert_eq!(dominantes(&Image::default())[0], rvb(0x3d424c));
    }
}
