//! Les couleurs, pour les deux thèmes. Le verre, lui, est dans `glace.rs`.
use crate::fond::Rvb;
use crate::themes::Ambiance;
use smooth_shapes::color::{rgb, Color};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub sombre: bool,
    /// Montrée le temps que le vrai fond arrive.
    pub fond: Color,
    pub flottant: Color,
    /// Là où on écrit ou choisit : un champ, une piste.
    pub creux: Color,
    /// Un bouton ordinaire.
    pub touche: Color,
    /// Le trait d'un bouton ordinaire : seulement s'il en a besoin pour se voir.
    pub bord_touche: Color,
    pub survol: Color,
    pub survol_fort: Color,
    pub trait_: Color,
    pub texte: Color,
    pub discret: Color,
    pub sur_accent: Color,
    /// Celle du mode en cours : pour écrire et dessiner.
    pub accent: Color,
    pub bureau: Color,
    pub jeu: Color,
    /// Les mêmes en plus vif, pour remplir un bouton.
    pub vif: Color,
    pub vif_bureau: Color,
    pub vif_jeu: Color,
    pub alerte: Color,
    pub haute: Color,
    pub charge: Color,
    pub moyenne: Color,
    pub basse: Color,
    pub critique: Color,
    pub encre: (Color, Color),
    /// La pastille de l'élément choisi, et ce qui est écrit dessus.
    pub pastille: Color,
    pub sur_pastille: Color,
}

impl Theme {
    /// Un texte discret posé directement sur le fond, sans verre : un peu plus fort, pour rester lisible sur les couleurs vives.
    pub fn sur_fond(&self) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * 0.75;
        let (a, b) = (self.discret, self.texte);
        Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: 1.0 }
    }
    pub fn nouveau(sombre: bool, a: Ambiance) -> Theme {
        let f = a.fiche();
        let (bureau, jeu) = if sombre { f.modes } else { f.modes_clairs.unwrap_or(f.modes) };
        // Chaque thème a ses deux couleurs de mode, ramenées à une clarté où tout se lit.
        let (texte, plein) = if sombre { ((0.46, 0.80), (0.30, 0.62)) } else { ((0.03, 0.098), (0.02, 0.150)) };
        let vers = |c: u32, k: (f32, f32)| ajuster(rgb(c), k.0, k.1);
        let (vif_bureau, vif_jeu, bureau, jeu) = (vers(bureau, plein), vers(jeu, plein), vers(bureau, texte), vers(jeu, texte));
        let (b, n) = (Color::WHITE, Color::BLACK);
        if sombre {
            Theme {
                sombre,
                fond: rgb(0x080a12),
                flottant: rgb(0x22252e),
                creux: b.alpha(0.075),
                touche: b.alpha(0.115),
                bord_touche: b.alpha(0.0),
                survol: b.alpha(0.07),
                survol_fort: b.alpha(0.20),
                trait_: b.alpha(0.085),
                texte: rgb(0xf6f7f9),
                discret: rgb(0xc3c8d2),
                sur_accent: rgb(0x0d0f14),
                accent: bureau,
                bureau,
                jeu,
                vif: vif_bureau,
                vif_bureau,
                vif_jeu,
                alerte: rgb(0xf2c267),
                haute: rgb(0x4cc4ff),
                charge: rgb(0x84e078),
                moyenne: rgb(0xffe23c),
                basse: rgb(0xffb54a),
                critique: rgb(0xff8f86),
                encre: (vif_bureau, vif_jeu),
                pastille: b.alpha(0.94),
                sur_pastille: rgb(0x0d0f14),
            }
        } else {
            Theme {
                sombre,
                fond: rgb(0xe9eef7),
                flottant: rgb(0xfbfcfe),
                creux: n.alpha(0.055),
                touche: b.alpha(0.78),
                bord_touche: n.alpha(0.10),
                survol: n.alpha(0.045),
                survol_fort: n.alpha(0.16),
                trait_: n.alpha(0.08),
                texte: rgb(0x14161b),
                discret: rgb(0x454a55),
                sur_accent: b,
                accent: bureau,
                bureau,
                jeu,
                vif: vif_bureau,
                vif_bureau,
                vif_jeu,
                alerte: rgb(0x744c00),
                haute: rgb(0x005c9c),
                charge: rgb(0x1f6325),
                moyenne: rgb(0x665400),
                basse: rgb(0x8a4900),
                critique: rgb(0xb3221a),
                encre: (vif_bureau, vif_jeu),
                pastille: b.alpha(0.96),
                sur_pastille: rgb(0x14161b),
            }
        }
    }
    /// Une couleur par profondeur, pour des rectangles l'un dans l'autre. La clarté suit la profondeur, et la teinte tourne à peine : deux niveaux voisins se distinguent même sans voir les couleurs, et `texte` se lit sur tous.
    pub fn niveaux(&self) -> [Color; 6] {
        let [_, _, h] = oklch([self.vif.r, self.vif.g, self.vif.b]);
        std::array::from_fn(|i| {
            let i = i as f32;
            let [r, g, b] = rvb(if self.sombre { [0.340 + 0.037 * i, 0.052 + 0.011 * i, h + 0.16 * i] } else { [0.925 - 0.040 * i, 0.030 + 0.014 * i, h + 0.16 * i] });
            Color { r, g, b, a: 1.0 }
        })
    }
    /// Une couleur claire, un jaune ou un vert vif, éclaire plus le verre qu'un bleu : elle y est posée plus légèrement, pour que les textes gardent leur contraste.
    pub fn dose(&self, c: Color) -> f32 {
        (0.30 / verre::optique::clarte(verre::bvr(c))).min(1.0)
    }
    pub fn teinte(&self, t: crate::batteries::Teinte) -> Color {
        use crate::batteries::Teinte::*;
        match t {
            Charge => self.charge,
            Critique => self.critique,
            Basse => self.basse,
            Moyenne => self.moyenne,
            Haute => self.haute,
            Texte => self.texte,
        }
    }
}

// ------------------------------------------- Une couleur, plus claire ou plus sombre ------

/// Clarté, vivacité, teinte : trois nombres qui suivent l'œil (OKLCH). Assombrir un jaune y donne un ambre, pas un vert.
fn oklch(c: Rvb) -> [f32; 3] {
    let [r, g, b] = c.map(|x| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let (a, b) = (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s);
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, a.hypot(b), b.atan2(a)]
}
/// Retour ; une couleur que l'écran ne sait pas montrer perd de la vivacité, jamais sa teinte.
fn rvb([l, mut c, h]: [f32; 3]) -> Rvb {
    loop {
        let (a, b) = (c * h.cos(), c * h.sin());
        let (x, y, z) = ((l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3), (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3), (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3));
        let v = [4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z, -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z, -0.004_196_086 * x - 0.703_418_6 * y + 1.707_614_7 * z];
        if c < 0.004 || v.iter().all(|x| (-0.0005..=1.0005).contains(x)) {
            return v.map(|x| x.clamp(0.0, 1.0)).map(|x| if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 });
        }
        c *= 0.96;
    }
}
/// La même teinte, avec une clarté entre `mini` et `maxi`.
fn ajuster(c: Color, mini: f32, maxi: f32) -> Color {
    let depart = [c.r, c.g, c.b];
    let mut o = oklch(depart);
    let mut v = depart;
    let k = |v: Rvb| verre::optique::clarte([v[2] * 255.0, v[1] * 255.0, v[0] * 255.0]);
    while k(v) < mini && o[0] < 1.0 {
        o[0] += 0.005;
        v = rvb(o);
    }
    while k(v) > maxi && o[0] > 0.0 {
        o[0] -= 0.005;
        v = rvb(o);
    }
    Color { r: v[0], g: v[1], b: v[2], a: 1.0 }
}
/// Une encre sur du papier clair.
pub fn pale(c: Rvb) -> Rvb {
    let [l, v, h] = oklch(c);
    rvb([0.76 + 0.08 * l, (v * 0.66).min(0.125), h])
}
/// Le papier lui-même, à peine teinté.
pub fn papier(c: Rvb) -> Rvb {
    let [_, v, h] = oklch(c);
    rvb([0.958, v.min(0.09) * 0.13, h])
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Le pire fond que `fond.rs` laisse passer derrière un texte.
    #[test]
    fn textes_lisibles() {
        use crate::fond::{PLAFOND, PLANCHER};
        let mut proches: Vec<String> = vec![];
        for (sombre, a) in crate::themes::FICHES.iter().flat_map(|f| [(true, f.ambiance), (false, f.ambiance)]) {
            let t = Theme::nouveau(sombre, a);
            let pire = if sombre { PLAFOND } else { PLANCHER };
            let contre = |c: Color, k: f32| {
                let v = verre::optique::clarte(verre::bvr(c)) + 0.05;
                v.max(k + 0.05) / v.min(k + 0.05)
            };
            for c in [t.texte, t.discret, t.bureau, t.jeu, t.charge, t.haute, t.moyenne, t.basse, t.alerte] {
                assert!(contre(c, pire) >= 4.5, "{a:?} {sombre} {c:?} : {}", contre(c, pire));
            }
            // Les rectangles d'une carte : le texte s'y lit, et chaque niveau se voit sur celui d'avant.
            for vif in [t.vif_bureau, t.vif_jeu] {
                let n = Theme { vif, ..t }.niveaux();
                assert!(n.iter().all(|c| t.texte.contrast(*c) >= 4.6), "{a:?} {sombre} : {:?}", n.map(|c| t.texte.contrast(c)));
                let clarte = |c: &Color| oklch([c.r, c.g, c.b])[0];
                assert!(n.windows(2).all(|x| (clarte(&x[0]) - clarte(&x[1])).abs() > 0.03), "{a:?} {sombre}");
            }
            // Celle-là n'est écrite qu'en gros.
            assert!(contre(t.critique, pire) >= 4.0, "{}", contre(t.critique, pire));
            for v in [t.vif_bureau, t.vif_jeu] {
                assert!(t.sur_accent.contrast(v) >= 4.8, "{a:?} {sombre}, texte d'un bouton plein : {}", t.sur_accent.contrast(v));
            }
            // Les deux modes ne se confondent jamais.
            let (x, y) = (oklch([t.vif_bureau.r, t.vif_bureau.g, t.vif_bureau.b]), oklch([t.vif_jeu.r, t.vif_jeu.g, t.vif_jeu.b]));
            let ecart = ((x[0] - y[0]).powi(2) + (x[1] * x[2].cos() - y[1] * y[2].cos()).powi(2) + (x[1] * x[2].sin() - y[1] * y[2].sin()).powi(2)).sqrt();
            if ecart < 0.07 {
                proches.push(format!("{a:?} {sombre} {ecart:.3}"));
            }
        }
        assert!(proches.is_empty(), "Bureau et Jeu trop proches : {proches:?}");
    }
}
