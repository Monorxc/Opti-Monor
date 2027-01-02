//! Les thèmes. Le verre est toujours plus clair que le fond, et le fond toujours assez calme pour que les textes se lisent.
use crate::toile::{rvb, Fond, C, LUEURS};

pub struct Theme {
    pub sombre: bool,
    /// Le fond, puis trois lueurs : en haut à gauche, à droite, en bas.
    pub lueurs: [u32; 4],
    pub accent: u32,
}
/// Leurs noms sont dans `pages::noms_themes`.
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
    /// Le verre des menus : une seule couleur, nettement plus claire que ce qu'il y a derrière, et son liseré.
    pub menu: (C, C),
    pub lisere: (C, C),
    pub bord: (C, C),
    pub touche: C,
    pub survol: C,
    pub creux: C,
    pub flottant: C,
    pub alerte: C,
    /// Une ligne choisie.
    pub choisi: C,
}
const LISIBLE: f32 = 4.6;
/// Dans un menu, les raccourcis sont un peu moins forts que les noms : la part de la couleur du texte.
pub const DOUX: f32 = 0.92;

impl Teintes {
    pub fn nouvelles(t: &Theme) -> Teintes {
        let (b, n) = (C::BLANC, C::NOIR);
        let mut r = if t.sombre {
            Teintes { sombre: true, fond: vec![], texte: rvb(0xf6f7f9), discret: rvb(0xd9dde6), accent: rvb(t.accent), pastille: b.a(0.94), sur_pastille: rvb(0x0d0f14), verre: (b.a(0.135), b.a(0.075)), menu: (n, n), lisere: (b.a(0.62), b.a(0.34)), bord: (b.a(0.30), b.a(0.07)), touche: b.a(0.115), survol: b.a(0.075), creux: b.a(0.16), flottant: C::NOIR, alerte: rvb(0xf2c267), choisi: C::NOIR }
        } else {
            Teintes { sombre: false, fond: vec![], texte: rvb(0x14161b), discret: rvb(0x454a55), accent: rvb(t.accent), pastille: rvb(0x1b2030), sur_pastille: b, verre: (b.a(0.72), b.a(0.50)), menu: (n, n), lisere: (b, b), bord: (b.a(0.95), b.a(0.45)), touche: b.a(0.78), survol: n.a(0.05), creux: n.a(0.12), flottant: C::NOIR, alerte: rvb(0x744c00), choisi: C::NOIR }
        };
        let l = t.lueurs.map(rvb);
        let l = l.map(|c| r.calmer(c));
        r.flottant = if t.sombre { l[0].vers(l[1], 0.35).vers(b, 0.13) } else { l[0].vers(b, 0.75) };
        // Aussi clair que les textes le permettent, même sur la ligne survolée.
        let teinte = l[0].vers(l[1], 0.55);
        r.menu = if t.sombre {
            // Vers un blanc teinté : un verre, pas un gris.
            let clair = rvb(t.accent).vers(b, 0.35);
            let mut m = teinte;
            for _ in 0..60 {
                let plus = m.vers(clair, 0.02);
                if r.texte.a(DOUX).sur(plus).contraste(r.touche.sur(plus)) < 4.6 {
                    break;
                }
                m = plus;
            }
            (m, m.vers(n, 0.05))
        } else {
            (teinte.vers(b, 0.88), teinte.vers(b, 0.80))
        };
        // L'accent se lit partout où il est écrit.
        let pires: Vec<C> = l.iter().map(|c| r.sous_le_texte(*c)).collect();
        for _ in 0..40 {
            if pires.iter().all(|p| r.accent.contraste(*p) >= LISIBLE) {
                break;
            }
            r.accent = r.accent.vers(if t.sombre { b } else { n }, 0.08);
        }
        // Ce qui est choisi se voit bien, et son nom se lit encore.
        r.choisi = r.accent.a(0.34);
        while r.choisi.3 > 0.12 && !l.iter().all(|c| r.texte.contraste(r.choisi.sur(r.sous_le_texte(*c))) >= LISIBLE) {
            r.choisi.3 -= 0.02;
        }
        r.fond = peindre(&l);
        r
    }
    /// La couleur du verre à cet endroit de la fenêtre (x et y de 0 à 1), d'un seul ton : Windows ne sait pas écrire sur un dégradé.
    pub fn verre_uni(&self, x: f32, y: f32) -> C {
        let (w, h) = LUEURS;
        let ou = |v: f32, n: usize| (v.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize;
        let c = self.fond[ou(y, h) * w + ou(x, w)];
        self.verre.0.vers(self.verre.1, 0.5).sur(C(c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, 1.0))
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

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn toujours_lisible() {
        for t in &THEMES {
            let c = Teintes::nouvelles(t);
            for x in &c.fond {
                let f = C(x[0] / 255.0, x[1] / 255.0, x[2] / 255.0, 1.0);
                let s = c.sous_le_texte(f);
                let k = [c.texte, c.discret, c.accent].map(|e| e.contraste(s));
                assert!(k.iter().all(|k| *k >= 4.4), "{:x} {k:?}", t.accent);
                assert!(c.texte.contraste(c.choisi.sur(s)) >= 4.4, "ligne choisie : {:x}", t.accent);
                assert!(c.texte.contraste(c.verre.0.vers(c.verre.1, 0.5).sur(f)) >= 4.4, "le texte d'un champ se lit : {:x}", t.accent);
                assert!(c.verre.1.sur(f).clarte() >= f.clarte(), "le verre est plus clair que le fond");
            }
            // Le verre d'un menu : plus clair que le panneau qu'il couvre, presque partout, et lisible.
            let dessous: Vec<f32> = c.fond.iter().map(|x| c.verre.0.sur(C(x[0] / 255.0, x[1] / 255.0, x[2] / 255.0, 1.0)).clarte()).collect();
            let clairs = dessous.iter().filter(|d| c.menu.1.clarte() > **d).count() as f32 / dessous.len() as f32;
            assert!(clairs > 0.95, "{:x} : le menu n'est plus clair que sur {clairs}", t.accent);
            for m in [c.menu.0, c.menu.1] {
                let s = c.touche.sur(m);
                assert!(c.texte.a(DOUX).sur(s).contraste(s) >= 4.5, "{:x}", t.accent);
            }
            assert!(c.discret.contraste(c.flottant) >= 4.5 && c.sur_pastille.contraste(c.pastille.sur(c.flottant)) > 7.0 && c.alerte.contraste(c.flottant) > 4.0, "{:x}", t.accent);
        }
    }
}
