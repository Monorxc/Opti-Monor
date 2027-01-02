//! Les thèmes : pour chacun, ses couleurs, celles des modes Bureau et Jeu, et son dessin.
//! Les vingt derniers viennent des palettes de deux listes de dégradés choisies par l'utilisateur ; les dessins sont refaits ici, point par point.
use crate::fond::{c, doux, mele, Rvb};
use Trait::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Ambiance {
    /// Bleu et orange, les deux couleurs du M.
    #[default]
    Aube,
    Braise,
    Nuit,
    Aurore,
    Soie,
    Horizon,
    Ambre,
    Or,
    Cramoisi,
    Rubis,
    Rose,
    Reve,
    Sorbet,
    Elan,
    Ultraviolet,
    Cosmos,
    Cobalt,
    Givre,
    Vague,
    Glacier,
    Riviere,
    Eclipse,
    Neon,
    Lune,
    Satin,
    /// Le fond d'écran de Windows, net.
    Papier,
}

/// Une forme lumineuse. `u` va de 0 à 1 d'un bord à l'autre de la fenêtre ; les hauteurs et les longueurs sont en parts de sa hauteur.
pub enum Trait {
    Ruban(Ruban),
    /// Une ligne qui traverse la fenêtre (sa hauteur à gauche, au milieu, à droite), éclairée au-dessus ou au-dessous. `vif` : là où elle brille le plus.
    Horizon { y: (f32, f32, f32), dessus: bool, portee: f32, vif: f32, force: f32 },
    /// Un astre sombre et sa couronne, plus claire dans la direction `angle`.
    Disque { c: (f32, f32), r: f32, angle: f32, portee: f32, force: f32 },
    /// Un trait de lumière le long d'un cercle, vu depuis son centre. Il passe `par` ce point dans la direction `angle`, là où il est le plus large.
    Arc { par: (f32, f32), r: f32, large: f32, angle: f32, etendue: f32, encre: f32, force: f32 },
    /// L'intérieur d'un grand cercle, avec toutes les couleurs du bord vers le centre.
    Nappe { c: (f32, f32), r: f32, large: f32, force: f32 },
}
/// Sa ligne du milieu, sa largeur, et la façon dont il tourne.
#[derive(Clone, Copy)]
pub struct Ruban {
    pub y: f32,
    pub pente: f32,
    pub onde: (f32, f32, f32),
    pub large: f32,
    pub tour: (f32, f32),
    pub force: f32,
    pub couleur: (f32, f32),
}
const fn ruban(y: f32, pente: f32, onde: (f32, f32, f32), large: f32, tour: (f32, f32), force: f32, couleur: (f32, f32)) -> Trait {
    Ruban(Ruban { y, pente, onde, large, tour, force, couleur })
}
/// Le dessin de départ.
const RUBANS: &[Trait] = &[
    ruban(0.93, -0.46, (0.13, 3.1, 0.4), 0.30, (2.5, -0.55), 1.0, (0.0, 1.0)),
    ruban(1.02, -0.34, (0.17, 2.6, 1.3), 0.24, (3.1, 0.9), 0.55, (0.12, 0.95)),
    ruban(0.80, -0.52, (0.10, 3.6, 2.2), 0.15, (2.0, 1.9), 0.5, (0.05, 1.05)),
];

pub struct Fiche {
    pub ambiance: Ambiance,
    pub nom: &'static str,
    haut: u32,
    bas: u32,
    /// Bureau foncé, bureau, milieu, jeu, jeu foncé.
    encre: [u32; 5],
    /// En jeu, si ce n'est pas simplement l'autre bout du dégradé.
    encre_jeu: Option<[u32; 5]>,
    /// Sur le thème clair, si ce n'est pas simplement la même en pâle.
    encre_claire: Option<[u32; 5]>,
    /// Les couleurs des modes Bureau et Jeu.
    pub modes: (u32, u32),
    /// Les mêmes sur le thème clair, quand les assombrir ne suffit pas à les distinguer.
    pub modes_clairs: Option<(u32, u32)>,
    dessin: &'static [Trait],
}
const fn fiche(ambiance: Ambiance, nom: &'static str, base: (u32, u32), encre: [u32; 5], modes: (u32, u32), dessin: &'static [Trait]) -> Fiche {
    Fiche { ambiance, nom, haut: base.0, bas: base.1, encre, encre_jeu: None, encre_claire: None, modes, modes_clairs: None, dessin }
}
pub const FICHES: [Fiche; 26] = [
    Fiche { encre_claire: Some([0x86aefc, 0x6f9dff, 0xc3b4ee, 0xffb48c, 0xff9a6a]), ..fiche(Ambiance::Aube, "Aube", (0x070a13, 0x0b0b12), [0x0a3ae0, 0x2470ff, 0x7d6be0, 0xff6426, 0xe8380a], (0x4ea3ff, 0xff7d3f), RUBANS) },
    Fiche { encre_claire: Some([0x86aefc, 0x7ea2ff, 0xcdaef0, 0xffa0ab, 0xf98292]), ..fiche(Ambiance::Braise, "Braise", (0x070a13, 0x0b0b12), [0x0b3fd6, 0x3f78ff, 0x9a5fd8, 0xff3d55, 0xb8102e], (0x5c98ff, 0xff5068), RUBANS) },
    Fiche {
        encre_claire: Some([0x9dbcf7, 0x82acfb, 0xa6c6ff, 0x8ab2fb, 0xa3c1f8]),
        modes_clairs: Some((0x1a62d6, 0x6d3fe6)),
        encre_jeu: Some([0x2a2cb8, 0x5a54ff, 0x7d74ff, 0x3f7cff, 0x1448c4]),
        ..fiche(Ambiance::Nuit, "Nuit", (0x070a13, 0x0b0b12), [0x0a2f9c, 0x1c5fe0, 0x3f8cff, 0x1f62dc, 0x0c369e], (0x4a98ff, 0x9c84ff), RUBANS)
    },
    Fiche {
        encre_claire: Some([0x8fd0e6, 0x7fd8d2, 0xa5ebc9, 0x8fdcb8, 0x86cfc0]),
        // Une aurore a aussi du violet : c'est lui qui passe devant en jeu.
        encre_jeu: Some([0x4a2ad0, 0x8a55f5, 0x5c86e8, 0x1fb898, 0x2fcf8c]),
        ..fiche(Ambiance::Aurore, "Aurore", (0x060c12, 0x07130f), [0x0a5b86, 0x0fa3a8, 0x3fd6a0, 0x1fa874, 0x0c6a5c], (0x2fd6a8, 0xab8bff), RUBANS)
    },
    Fiche { encre_claire: Some([0xb09cfa, 0xc0a2ff, 0xe3b2f4, 0xffb5d2, 0xf5a0c4]), ..fiche(Ambiance::Soie, "Soie", (0x0b0814, 0x100915), [0x4a1fc8, 0x8447ff, 0xc862e8, 0xff6aa8, 0xd03a7c], (0x9d70ff, 0xff6aa8), RUBANS) },
    fiche(Ambiance::Horizon, "Horizon", (0x0d0608, 0x120709), [0xd94826, 0xff9a36, 0xff7430, 0xff4b2e, 0xa81e14], (0xffa94a, 0xff5a3c), &[Horizon { y: (0.86, 0.75, 0.50), dessus: true, portee: 0.75, vif: 0.72, force: 1.0 }]),
    Fiche {
        modes_clairs: Some((0x855700, 0xb8330a)),
        ..fiche(
            Ambiance::Ambre,
            "Ambre",
            (0x100803, 0x150a03),
            [0xb8600f, 0xff9410, 0xff8a1e, 0xff5f14, 0xb83c0a],
            (0xf5be4f, 0xff8436),
            &[
                Arc { par: (0.53, 0.73), r: 3.0, large: 0.075, angle: -0.42, etendue: 0.24, encre: 0.25, force: 1.0 },
                Arc { par: (0.79, 0.99), r: 3.15, large: 0.045, angle: -0.36, etendue: 0.16, encre: 0.62, force: 0.6 },
            ],
        )
    },
    fiche(Ambiance::Or, "Or", (0x0a0502, 0x0c0602), [0xb8640e, 0xffa02c, 0xff8a28, 0xf0500c, 0x8e2c06], (0xf2c569, 0xff7430), &[Horizon { y: (0.52, 0.66, 1.02), dessus: false, portee: 0.8, vif: 0.35, force: 1.0 }]),
    fiche(
        Ambiance::Cramoisi,
        "Cramoisi",
        (0x12030f, 0x1a0512),
        [0xf05442, 0xff9a62, 0xf0506a, 0xff3d6e, 0xa31b45],
        (0xffb27a, 0xff5a7c),
        &[
            ruban(0.74, -0.30, (0.13, 4.2, 0.9), 0.085, (1.2, 0.2), 1.0, (0.10, 0.55)),
            ruban(0.92, -0.32, (0.12, 4.0, 0.6), 0.10, (1.4, 0.1), 0.95, (0.50, 0.95)),
            ruban(1.12, -0.26, (0.08, 3.0, 1.9), 0.22, (1.8, 0.5), 0.5, (0.85, 1.0)),
        ],
    ),
    fiche(Ambiance::Rubis, "Rubis", (0x100607, 0x0e0608), [0x6a1fa8, 0xa83ee0, 0xe04488, 0xf0302c, 0x980f14], (0xc07aee, 0xff5f55), &[Disque { c: (1.02, 1.22), r: 0.86, angle: -2.3, portee: 0.9, force: 1.0 }]),
    fiche(
        Ambiance::Rose,
        "Rose",
        (0x110412, 0x16061a),
        [0xb83278, 0xff5c98, 0xf060c0, 0xc24df0, 0x7a22b0],
        (0xff8fb5, 0xd07bff),
        &[Horizon { y: (0.58, 0.60, 0.55), dessus: false, portee: 0.45, vif: 0.35, force: 0.85 }, ruban(1.10, -0.42, (0.03, 2.0, 0.4), 0.075, (0.8, 0.2), 0.7, (0.45, 0.8))],
    ),
    fiche(
        Ambiance::Reve,
        "Rêve",
        (0x120a16, 0x170b12),
        [0x5a3cc8, 0x8762f1, 0xe070c8, 0xff7c96, 0xc85058],
        (0xa88fff, 0xff98ab),
        &[
            ruban(0.70, -0.16, (0.05, 3.4, 0.2), 0.20, (1.1, -0.2), 0.75, (0.0, 0.6)),
            ruban(0.96, -0.22, (0.07, 3.0, 1.4), 0.17, (1.3, 0.4), 0.9, (0.45, 0.9)),
            ruban(1.20, -0.20, (0.05, 2.6, 2.6), 0.22, (1.0, 0.1), 0.7, (0.8, 1.0)),
        ],
    ),
    fiche(Ambiance::Sorbet, "Sorbet", (0x0b0a18, 0x120a18), [0x3fb0ff, 0x5468ff, 0xc050f0, 0xff4a8c, 0xff6a50], (0x69c8fe, 0xff6c9f), &[Nappe { c: (0.30, 1.75), r: 1.38, large: 1.05, force: 0.95 }]),
    fiche(
        Ambiance::Elan,
        "Élan",
        (0x0a0a18, 0x0e0a14),
        [0x1c2ac0, 0x3d50ff, 0xb141d7, 0xff6a48, 0xd0361c],
        (0x7484ff, 0xff8a6c),
        &[
            ruban(0.62, 0.20, (0.02, 2.2, 0.4), 0.065, (0.5, 0.1), 0.95, (0.72, 0.95)),
            ruban(0.71, 0.23, (0.02, 2.2, 0.5), 0.075, (0.5, 0.2), 0.95, (0.45, 0.68)),
            ruban(0.82, 0.26, (0.02, 2.2, 0.6), 0.085, (0.5, 0.0), 1.0, (0.02, 0.35)),
        ],
    ),
    fiche(
        Ambiance::Ultraviolet,
        "Ultraviolet",
        (0x0d041a, 0x12061e),
        [0x5a1fd0, 0x8d4bff, 0xc060f0, 0xff62cf, 0xb82a96],
        (0xa87dff, 0xff7fd6),
        &[
            ruban(0.42, 0.46, (0.015, 2.0, 0.3), 0.035, (0.5, 0.1), 1.0, (0.15, 0.6)),
            ruban(0.70, 0.46, (0.02, 2.0, 0.6), 0.16, (0.7, 0.9), 0.65, (0.0, 0.5)),
            ruban(0.92, 0.46, (0.02, 2.0, 0.5), 0.05, (0.6, 0.0), 0.9, (0.5, 0.9)),
        ],
    ),
    fiche(
        Ambiance::Cosmos,
        "Cosmos",
        (0x09070f, 0x0a0712),
        [0x401888, 0x7a48e8, 0xc050c0, 0xff5a5a, 0xa82438],
        (0x9f74f5, 0xff7672),
        &[Horizon { y: (0.84, 0.75, 0.62), dessus: false, portee: 0.85, vif: 0.25, force: 0.9 }, Horizon { y: (0.36, 0.22, 0.03), dessus: true, portee: 0.35, vif: 0.95, force: 0.55 }],
    ),
    fiche(
        Ambiance::Cobalt,
        "Cobalt",
        (0x060a14, 0x070b18),
        [0x1240d0, 0x2f86ff, 0x6fb4ff, 0x35d8d0, 0x128f9a],
        (0x4ba3ff, 0x3fd8cf),
        &[Horizon { y: (0.60, 0.66, 0.60), dessus: true, portee: 0.55, vif: 0.5, force: 0.9 }, ruban(1.25, -0.62, (0.03, 2.0, 0.3), 0.20, (0.9, 0.3), 0.75, (0.0, 0.35))],
    ),
    fiche(
        Ambiance::Givre,
        "Givre",
        (0x020612, 0x030814),
        [0x0a3eb7, 0x0f6cff, 0x22b8f0, 0x5fe8b8, 0x1a9c90],
        (0x3f9dff, 0x8af0c0),
        &[Horizon { y: (0.90, 0.80, 0.52), dessus: true, portee: 0.8, vif: 0.85, force: 0.95 }, Arc { par: (0.89, 0.61), r: 1.42, large: 0.05, angle: 1.05, etendue: 0.7, encre: 0.55, force: 0.5 }],
    ),
    fiche(
        Ambiance::Vague,
        "Vague",
        (0x0a0e1c, 0x0c0f20),
        [0x4a6ee0, 0x7fb0ff, 0x9eb6fe, 0x9a7cff, 0x5f48d8],
        (0x93c0ff, 0xb39bff),
        &[
            ruban(0.50, 0.14, (0.05, 2.6, 2.6), 0.16, (0.9, 0.5), 0.45, (0.0, 0.4)),
            ruban(0.78, 0.18, (0.05, 2.6, 2.4), 0.20, (0.9, 0.2), 0.70, (0.15, 0.55)),
            ruban(1.06, 0.16, (0.05, 2.6, 2.2), 0.18, (0.9, 0.0), 0.90, (0.45, 0.95)),
        ],
    ),
    fiche(
        Ambiance::Glacier,
        "Glacier",
        (0x051018, 0x06131c),
        [0x147a98, 0x3fd0ec, 0x5fb4ff, 0x6a86ff, 0x2c45c8],
        (0x6ce0f0, 0x8a9dff),
        &[
            Arc { par: (0.65, 0.94), r: 1.10, large: 0.06, angle: 0.02, etendue: 0.55, encre: 0.25, force: 1.0 },
            Arc { par: (0.35, 0.80), r: 1.24, large: 0.09, angle: -1.75, etendue: 0.5, encre: 0.55, force: 0.6 },
        ],
    ),
    fiche(
        Ambiance::Riviere,
        "Rivière",
        (0x07120c, 0x08140d),
        [0x2a6a9c, 0x3fa0e0, 0x4fb060, 0x9acc3c, 0x4f7a26],
        (0x6ab8ec, 0xa9d84c),
        &[
            ruban(0.40, 0.42, (0.09, 3.2, 0.5), 0.045, (0.8, 0.1), 0.95, (0.70, 0.78)),
            ruban(0.62, 0.40, (0.09, 3.2, 0.4), 0.15, (1.0, 0.3), 0.85, (0.0, 0.35)),
            ruban(0.92, 0.36, (0.08, 3.0, 0.3), 0.14, (1.2, 0.6), 0.6, (0.7, 1.0)),
        ],
    ),
    fiche(Ambiance::Eclipse, "Éclipse", (0x040d0d, 0x051110), [0x0d7a5c, 0x2fd89a, 0x4ce3c3, 0x39c8f5, 0x0f6f96], (0x4ce3a3, 0x55cdf7), &[Disque { c: (0.70, 0.78), r: 0.40, angle: -1.9, portee: 0.8, force: 1.0 }]),
    Fiche {
        modes_clairs: Some((0x00754f, 0x6f6600)),
        ..fiche(
            Ambiance::Neon,
            "Néon",
            (0x030f0a, 0x04120b),
            [0x128a48, 0x2be070, 0x5cf060, 0xb4f52e, 0x5c9c14],
            (0x3fe07f, 0xbdf244),
            &[
                Arc { par: (0.73, 0.83), r: 0.86, large: 0.085, angle: 0.25, etendue: 0.85, encre: 0.25, force: 1.0 },
                Arc { par: (0.89, 1.26), r: 1.22, large: 0.05, angle: 0.55, etendue: 0.35, encre: 0.7, force: 0.6 },
            ],
        )
    },
    fiche(Ambiance::Lune, "Lune", (0x080b12, 0x0c101b), [0x4c6594, 0x8fa9d8, 0xc4cde0, 0xe0c48c, 0x8a7040], (0x9ab0d4, 0xe3cfa0), &[Disque { c: (0.62, 1.36), r: 0.80, angle: -1.35, portee: 0.85, force: 0.8 }]),
    Fiche {
        modes_clairs: Some((0x5a6478, 0x1b1d22)),
        ..fiche(
            Ambiance::Satin,
            "Satin",
            (0x060607, 0x0a0b0d),
            [0x5d5f66, 0xa4aab8, 0xc8ccd6, 0xf0f1f5, 0x8e9097],
            (0xa9b1c2, 0xf1f2f5),
            &[
                ruban(0.55, 0.16, (0.04, 2.6, 2.4), 0.20, (1.0, 0.9), 0.45, (0.0, 0.3)),
                ruban(0.98, 0.20, (0.05, 2.4, 2.2), 0.13, (1.1, 0.2), 0.75, (0.2, 0.6)),
                ruban(1.16, -0.10, (0.05, 2.4, 0.6), 0.16, (1.6, 0.6), 0.4, (0.0, 0.3)),
            ],
        )
    },
    fiche(Ambiance::Papier, "Ton fond d'écran", (0x070a13, 0x0b0b12), [0x0a3ae0, 0x2470ff, 0x7d6be0, 0xff6426, 0xe8380a], (0x4ea3ff, 0xff7d3f), RUBANS),
];
impl Ambiance {
    pub fn fiche(self) -> &'static Fiche {
        static F: [Fiche; 26] = FICHES;
        F.iter().find(|f| f.ambiance == self).unwrap_or(&F[0])
    }
}

/// Les couleurs d'un fond, du début du dégradé à sa fin.
pub struct Teintes {
    pub haut: Rvb,
    pub bas: Rvb,
    encre: [Rvb; 5],
    pub dessin: &'static [Trait],
}
impl Teintes {
    pub fn nouvelles(a: Ambiance, sombre: bool, jeu: bool) -> Teintes {
        use crate::couleurs::{pale, papier};
        let f = a.fiche();
        let mut v = match (sombre, f.encre_claire) {
            (true, _) => f.encre.map(c),
            (false, Some(e)) => e.map(c),
            (false, None) => f.encre.map(|x| pale(c(x))),
        };
        if jeu {
            // Le dégradé est pris de l'autre bout : la couleur du jeu passe devant.
            v = match f.encre_jeu {
                Some(e) => e.map(|x| if sombre { c(x) } else { pale(c(x)) }),
                None => [v[4], v[3], v[3], v[2], v[1]],
            };
        }
        let (haut, bas) = match (sombre, a) {
            (true, Ambiance::Aube | Ambiance::Braise | Ambiance::Papier) if jeu => (c(0x0d0a0e), c(0x120a0a)),
            (true, _) => (c(f.haut), c(f.bas)),
            (false, _) if f.encre_claire.is_some() || a == Ambiance::Papier => (c(0xeef2fa), c(0xf4f1f3)),
            (false, _) => (papier(v[1]), papier(v[3])),
        };
        Teintes { haut, bas, encre: v, dessin: f.dessin }
    }
    fn encre(&self, s: f32) -> Rvb {
        let s = s.clamp(0.0, 1.0) * 4.0;
        let i = (s as usize).min(3);
        mele(self.encre[i], self.encre[i + 1], doux(0.0, 1.0, s - i as f32))
    }
}

fn poser(l: &mut Rvb, e: Rvb, k: f32) {
    (0..3).for_each(|c| l[c] += e[c] * k);
}
/// La même couleur, presque blanche : le cœur d'une lumière.
fn coeur(e: Rvb, blanc: f32) -> Rvb {
    e.map(|x| x * (1.0 - blanc) + blanc)
}
impl Trait {
    /// Ajoute sa lumière en ce point. Rend la force d'un trait très fin, qui a le droit d'être plus vif que le reste.
    pub fn eclairer(&self, t: &Teintes, u: f32, y: f32, large: f32, pas: f32, l: &mut Rvb) -> f32 {
        match *self {
            Ruban(r) => {
                r.eclairer(t, u, y, large, pas, l);
                0.0
            }
            Horizon { y: (g, m, d), dessus, portee, vif, force } => {
                let ici = g * (1.0 - u) * (1.0 - 2.0 * u) + m * 4.0 * u * (1.0 - u) + d * u * (2.0 * u - 1.0);
                let penche = (g * (4.0 * u - 3.0) + m * (4.0 - 8.0 * u) + d * (4.0 * u - 1.0)) / large;
                let e = (ici - y) / (1.0 + penche * penche).sqrt() * if dessus { 1.0 } else { -1.0 };
                let k = force * (0.50 + 0.50 * (-((u - vif) / 0.42).powi(2)).exp());
                let pres = t.encre(0.25 + 0.30 * (u - vif).abs());
                if e >= 0.0 {
                    let loin = 1.0 - (-e / (0.20 * portee)).exp();
                    poser(l, mele(pres, t.encre(0.02), loin), k * (0.62 * (-e / (0.07 * portee)).exp() + 0.46 * (-e / (0.30 * portee)).exp()));
                } else {
                    poser(l, pres, k * (0.40 * (e / 0.016).exp() + 0.07 * (e / 0.14).exp()));
                }
                let fil = k * (-(e / 0.0042).powi(2)).exp();
                poser(l, coeur(pres, 0.45), fil * 0.9);
                fil
            }
            Disque { c: (cx, cy), r, angle, portee, force } => {
                let (dx, dy) = ((u - cx) * large, y - cy);
                let e = (dx * dx + dy * dy).sqrt() - r;
                let a = dy.atan2(dx) - angle;
                let k = force * (0.16 + 0.84 * (0.5 + 0.5 * a.cos()).powi(2));
                let pres = t.encre(0.25 + 0.26 * (0.5 - 0.5 * a.cos()));
                if e >= 0.0 {
                    let loin = 1.0 - (-e / (0.22 * portee)).exp();
                    poser(l, mele(pres, t.encre(0.02), loin), k * (0.60 * (-e / (0.06 * portee)).exp() + 0.42 * (-e / (0.30 * portee)).exp()));
                } else {
                    // L'astre cache ce qu'il y a derrière lui.
                    let cache = (e / (pas * 1.5)).exp();
                    l.iter_mut().for_each(|c| *c *= cache);
                    poser(l, pres, k * 0.34 * (e / 0.020).exp());
                }
                let fil = k * (-(e / 0.0045).powi(2)).exp();
                poser(l, coeur(pres, 0.55), fil * 1.1);
                fil
            }
            Arc { par: (px, py), r, large: w, angle, etendue, encre, force } => {
                let (dx, dy) = ((u - px) * large + r * angle.cos(), y - py + r * angle.sin());
                let mut a = dy.atan2(dx) - angle;
                a -= (a / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                let plein = (-(a / etendue).powi(2)).exp();
                if plein < 0.004 {
                    return 0.0;
                }
                let d = ((dx * dx + dy * dy).sqrt() - r).abs();
                let w = w * (0.25 + 0.75 * plein);
                let pres = t.encre(encre);
                poser(l, pres, force * plein * 0.80 * (-(d / w).powi(2)).exp());
                poser(l, t.encre((encre - 0.22).max(0.0)), force * plein * 0.34 * (-d / (w * 2.6)).exp());
                let fil = force * plein * (-(d / (w * 0.20)).powi(2)).exp();
                poser(l, coeur(pres, 0.45), fil * 0.45);
                fil * 0.5
            }
            Nappe { c: (cx, cy), r, large: w, force } => {
                // Dans une fenêtre plus large, un cercle plus grand, au même sommet.
                let plus = r * (large / 1.32 - 1.0).max(0.0);
                let r = r + plus;
                let (dx, dy) = ((u - cx) * large, y - cy - plus);
                let e = r - (dx * dx + dy * dy).sqrt();
                let dedans = doux(-pas, pas, e);
                let q = e / w;
                poser(l, t.encre(q), force * dedans * (0.42 + 0.20 * (-(q * 5.0)).exp()));
                let bord = t.encre(0.0);
                poser(l, bord, force * (1.0 - dedans) * 0.20 * (e.min(0.0) / 0.10).exp());
                let fil = force * 0.6 * (-(e / 0.0040).powi(2)).exp();
                poser(l, coeur(bord, 0.5), fil * 0.6);
                fil
            }
        }
    }
}
impl Ruban {
    fn eclairer(&self, t: &Teintes, u: f32, y: f32, large: f32, pas: f32, l: &mut Rvb) {
        let r = self;
        let (a, f, p) = r.onde;
        let (s, co) = (u * f + p).sin_cos();
        let centre = r.y + r.pente * u + a * s;
        let penche = (r.pente + a * f * co) / large;
        let angle = u * r.tour.0 + r.tour.1;
        let (sa, ca) = angle.sin_cos();
        let demi = r.large * (ca * ca + 0.012).sqrt();
        let d = (y - centre) / (1.0 + penche * penche).sqrt();
        let v = d / demi;
        let encre = t.encre(r.couleur.0 + (r.couleur.1 - r.couleur.0) * (u + 0.10 * v));
        // Dedans : la soie. La lumière glisse d'un bord à l'autre, avec de fins plis.
        let bord = pas * 0.9;
        let dedans = doux(-demi - bord, -demi + bord, d) * (1.0 - doux(demi - bord, demi + bord, d));
        if dedans > 0.0 {
            let courbe = angle + v * 1.1;
            let face = 0.5 + 0.5 * (courbe * 1.15 + 0.5).sin();
            let pli = 0.5 + 0.5 * (v * 5.0 + u * 4.0 + sa * 2.0).sin();
            poser(l, encre, (0.10 + 0.70 * face * face + 0.15 * pli * face) * r.force * dedans);
            // Le bord du ruban prend la lumière.
            let tranche = (-(demi - d.abs()) / 0.0045).exp() * (0.25 + 0.75 * face);
            (0..3).for_each(|c| l[c] += (encre[c] * 0.6 + 0.4) * tranche * 0.55 * r.force * dedans);
        }
        // Dehors : une lueur qui s'éteint.
        let loin = (d.abs() - demi).max(0.0);
        poser(l, encre, (-loin / 0.16).exp() * 0.13 * r.force * (1.0 - dedans));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn chaque_theme_a_sa_fiche() {
        for f in &FICHES {
            assert_eq!(f.ambiance.fiche().nom, f.nom);
            assert_eq!(FICHES.iter().filter(|g| g.ambiance == f.ambiance || g.nom == f.nom).count(), 1);
        }
    }
}
