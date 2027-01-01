//! Ce qu'une page contient, noté avant d'être peint : la page n'est repeinte que si quelque chose a changé, et ses textes peuvent être relus.
use crate::app::Action;
use crate::couleurs::Theme;
use crate::fond::Vignette;
use smooth_compose::painter::{Align, Painter, Shared, TextStyle, HEADING, SCRIPT};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};

/// Graisses et polices.
pub const NORMAL: u16 = 400;
pub const GRAS: u16 = 600;
pub const TITRE: u16 = HEADING + 600;
pub const PLUME: u16 = SCRIPT + 400;
const LOUPE: char = '\u{E721}';
/// Où commence le texte d'un champ.
pub const AVEC_LOUPE: f32 = 36.0;
pub const SANS_LOUPE: f32 = 13.0;
pub fn avant_champ(a: &Action) -> f32 {
    use crate::etat::Champ;
    if matches!(a, Action::Saisir(Champ::Recherche | Champ::Filtre)) { AVEC_LOUPE } else { SANS_LOUPE }
}
/// L'arrondi de ce qu'on touche. Une carte est plus ronde, ce qu'elle contient l'est moins.
pub const COIN: f32 = 11.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Texte(String, Rect, TextStyle),
    /// L'ombre d'un texte, en forme de lettres : le texte, sa place, sa teinte, son étalement et son nombre de couches.
    Ombre(String, Rect, TextStyle, f32, u32),
    /// Un paragraphe en plusieurs couleurs.
    Riche(Vec<(String, Color)>, Rect, TextStyle),
    Icone(char, Rect, f32, Color),
    Boite(Rect, f32, Color),
    Degrade(Rect, f32, Vec<(f32, Color)>, bool),
    Cadre(Rect, f32, f32, Color),
    Arc { x: f32, y: f32, rayon: f32, trait_: f32, a: f32, couleur: Color },
    /// Dessin, points par unité, place, couleur, largeur du trait (0 : plein).
    Chemin(&'static str, f32, (f32, f32), Color, f32),
    CheminDegrade(&'static str, f32, (f32, f32), [Color; 2], [(f32, f32); 2]),
    /// Elle couvre sa place, sans être déformée. En dernier : sa force.
    Image(Vignette, Rect, f32, f32),
}
/// Le même texte, mais un guillemet, un « : » ou une unité ne passe jamais seul à la ligne.
fn tenir(s: &str) -> std::borrow::Cow<'_, str> {
    let colle = |avant: Option<char>, apres: Option<char>| avant == Some('«') || matches!(apres, Some('»' | ':' | ';' | '?' | '!' | '%')) || (avant.is_some_and(|c| c.is_ascii_digit()) && apres.is_some_and(char::is_alphabetic));
    let mut sortie: Option<String> = None;
    for (n, c) in s.char_indices() {
        if c == ' ' && colle(s[..n].chars().next_back(), s[n + 1..].chars().next()) {
            sortie.get_or_insert_with(|| s[..n].into()).push('\u{a0}');
        } else if let Some(x) = &mut sortie {
            x.push(c);
        }
    }
    sortie.map_or(s.into(), Into::into)
}
impl Cmd {
    /// De quelle hauteur à quelle hauteur il peut laisser une trace.
    pub fn etendue(&self) -> (f32, f32) {
        let large = |r: &Rect, m: f32| (r.y - m, r.bottom() + m);
        match self {
            Cmd::Texte(_, r, t) | Cmd::Riche(_, r, t) => large(r, t.size),
            Cmd::Ombre(_, r, _, e, _) => large(r, e * 3.0),
            Cmd::Icone(_, r, t, _) => large(r, *t),
            Cmd::Boite(r, ..) | Cmd::Degrade(r, ..) | Cmd::Image(_, r, ..) => large(r, 1.0),
            Cmd::Cadre(r, _, e, _) => large(r, *e),
            Cmd::Arc { y, rayon, trait_, .. } => (y - rayon - trait_, y + rayon + trait_),
            Cmd::Chemin(d, k, o, _, e) => {
                let b = smooth_compose::svg::bounds(d);
                (o.1 + b.1 * k - e, o.1 + b.3 * k + e)
            }
            Cmd::CheminDegrade(d, k, o, ..) => {
                let b = smooth_compose::svg::bounds(d);
                (o.1 + b.1 * k, o.1 + b.3 * k)
            }
        }
    }
    pub fn peindre(&self, p: &mut Painter) {
        match self {
            Cmd::Texte(s, r, t) => p.text(&tenir(s), *r, *t),
            Cmd::Ombre(s, r, t, e, n) => p.text_shadow(&tenir(s), *r, *t, *e, *n),
            Cmd::Riche(v, r, t) => p.runs(&v.iter().map(|(s, c)| (tenir(s).into_owned(), *c)).collect::<Vec<_>>(), *r, *t),
            Cmd::Icone(g, r, t, c) => p.icon(*g, *r, *t, *c),
            Cmd::Boite(r, q, c) => p.fill(*r, *q, *c),
            Cmd::Degrade(r, q, s, h) => p.fill_gradient(*r, *q, s, *h),
            Cmd::Cadre(r, q, e, c) => p.stroke(*r, *q, *e, *c),
            Cmd::Arc { x, y, rayon, trait_, a, couleur } => p.arc(*x, *y, *rayon, *trait_, 0.0, *a, *couleur),
            Cmd::Chemin(d, k, o, c, e) if *e > 0.0 => p.stroke_path(d, *k, *o, *e, *c),
            Cmd::Chemin(d, k, o, c, _) => p.fill_path(d, *k, *o, *c),
            Cmd::CheminDegrade(d, k, o, c, [de, a]) => p.fill_path_gradient(d, *k, *o, &[(0.0, c[0]), (1.0, c[1])], *de, *a),
            Cmd::Image(i, r, q, f) => p.image(&i.0, *r, *q, *f),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Bouton,
    Onglet,
    Interrupteur,
    Choix,
    Lien,
    Champ,
    Curseur,
    /// Un rectangle d'une carte : il se touche, les flèches vont de l'un à l'autre, et sa bulle suit la souris.
    Case,
}

/// Un endroit qui réagit à la souris, au clavier et au lecteur d'écran.
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub r: Rect,
    pub rayon: f32,
    pub action: Action,
    pub role: Role,
    pub nom: String,
    /// Affichée quand la souris s'arrête dessus.
    pub aide: String,
    pub actif: bool,
    /// Choisi, allumé.
    pub etat: bool,
    /// Le calque qui s'enfonce avec le clic.
    pub groupe: Option<usize>,
    /// Le survol se voit.
    pub survol: bool,
    /// Ce que fait le bouton droit, ou la touche Menu.
    pub droit: Option<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Genre {
    Carte,
    Menu,
    Volet,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panneau {
    pub r: Rect,
    pub rayon: f32,
    pub genre: Genre,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bouton {
    Plein(Color),
    Simple,
}

/// Un choix d'une piste.
#[derive(Clone)]
pub struct Segment {
    pub icone: Option<char>,
    pub texte: String,
    /// Ce qu'en dit un lecteur d'écran.
    pub nom: String,
    pub choisi: bool,
    pub action: Action,
}
impl Segment {
    pub fn nouveau(texte: String, nom: String, choisi: bool, action: Action) -> Segment {
        Segment { icone: None, texte, nom, choisi, action }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bascule {
    pub r: Rect,
    pub oui: bool,
    /// Ni l'un ni l'autre : le bouton reste au milieu.
    pub partiel: bool,
    pub accent: Color,
    pub actif: bool,
}
impl Default for Bascule {
    fn default() -> Bascule {
        Bascule { r: Rect::default(), oui: false, partiel: false, accent: Color::BLACK, actif: false }
    }
}

#[derive(Default, Clone)]
pub struct Dessin {
    pub cmds: Vec<Cmd>,
    pub groupes: Vec<(Rect, Vec<Cmd>)>,
    pub zones: Vec<Zone>,
    pub panneaux: Vec<Panneau>,
    pub bascules: Vec<Bascule>,
    /// La pastille blanche de l'élément choisi.
    pub pastille: Option<(Rect, f32)>,
    pub taille: (f32, f32),
    /// Ce qui défile à l'intérieur d'un petit panneau, et sa place dans ce panneau.
    pub dedans: Option<Box<(Rect, Dessin)>>,
}
impl Dessin {
    /// Tout ce qui est écrit, dans l'ordre.
    #[cfg(feature = "scenario")]
    pub fn textes(&self) -> Vec<String> {
        let tous = self.cmds.iter().chain(self.groupes.iter().flat_map(|g| &g.1));
        tous.filter_map(|c| match c {
            Cmd::Texte(s, ..) => Some(s.clone()),
            Cmd::Riche(v, ..) => Some(v.iter().map(|x| x.0.as_str()).collect()),
            _ => None,
        })
        .filter(|s| !s.is_empty())
        .collect()
    }
}

pub struct Toile<'a> {
    pub d: Dessin,
    pub t: &'a Theme,
    sh: &'a Shared,
    /// Ce qui est pâle : un appareil en veille, une ligne éteinte.
    pub force: f32,
    groupe: Option<usize>,
}

pub fn style(taille: f32, graisse: u16, couleur: Color) -> TextStyle {
    TextStyle { size: taille, weight: graisse, align: Align::Left, color: couleur, wrap: false }
}

impl<'a> Toile<'a> {
    pub fn nouvelle(t: &'a Theme, sh: &'a Shared) -> Toile<'a> {
        Toile { d: Dessin::default(), t, sh, force: 1.0, groupe: None }
    }
    /// Une toile vide, avec les mêmes couleurs.
    pub fn autre(&self) -> Toile<'a> {
        Toile::nouvelle(self.t, self.sh)
    }
    pub fn large(&self, s: &str, taille: f32, graisse: u16) -> f32 {
        self.sh.measure(&tenir(s), taille, graisse, None).0
    }
    pub fn haut(&self, s: &str, taille: f32, graisse: u16, l: f32) -> f32 {
        // Une longue liste demande des centaines de hauteurs à chaque dessin : elles sont gardées.
        thread_local! { static HAUTEURS: std::cell::RefCell<std::collections::HashMap<(String, u32, u16, u32), f32>> = Default::default(); }
        HAUTEURS.with(|h| {
            let mut h = h.borrow_mut();
            if h.len() > 8000 {
                h.clear();
            }
            *h.entry((s.into(), (taille * 100.0) as u32, graisse, (l * 10.0) as u32)).or_insert_with(|| self.sh.measure(&tenir(s), taille, graisse, Some(l)).1)
        })
    }
    fn c(&self, c: Color) -> Color {
        c.alpha(c.a * self.force)
    }
    fn noter(&mut self, c: Cmd) {
        match self.groupe {
            Some(g) => self.d.groupes[g].1.push(c),
            None => self.d.cmds.push(c),
        }
    }
    /// Tout ce que `f` dessine s'enfonce ensemble sous le clic. `r` : la place du groupe.
    pub fn groupe(&mut self, r: Rect, f: impl FnOnce(&mut Self)) -> usize {
        self.d.groupes.push((r, vec![]));
        let n = self.d.groupes.len() - 1;
        let avant = self.groupe.replace(n);
        f(self);
        self.groupe = avant;
        n
    }
    pub fn texte(&mut self, s: &str, r: Rect, st: TextStyle) {
        self.noter(Cmd::Texte(s.into(), r, TextStyle { color: self.c(st.color), ..st }));
    }
    pub fn centre(&mut self, s: &str, r: Rect, taille: f32, graisse: u16, c: Color) {
        self.texte(s, r, TextStyle { align: Align::Center, ..style(taille, graisse, c) });
    }
    pub fn droite(&mut self, s: &str, r: Rect, taille: f32, graisse: u16, c: Color) {
        self.texte(s, r, TextStyle { align: Align::Right, ..style(taille, graisse, c) });
    }
    /// Un paragraphe qui revient à la ligne ; rend sa hauteur.
    #[allow(clippy::too_many_arguments)]
    pub fn para(&mut self, s: &str, x: f32, y: f32, l: f32, taille: f32, graisse: u16, c: Color, align: Align) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let h = self.haut(s, taille, graisse, l).ceil();
        self.texte(s, rect(x, y, l, h), TextStyle { wrap: true, align, ..style(taille, graisse, c) });
        h
    }
    pub fn riche(&mut self, v: Vec<(String, Color)>, x: f32, y: f32, l: f32, taille: f32) -> f32 {
        let tout: String = v.iter().map(|x| x.0.as_str()).collect();
        let h = self.haut(&tout, taille, NORMAL, l).ceil();
        let c = v.first().map_or(self.t.texte, |x| x.1);
        self.noter(Cmd::Riche(v, rect(x, y, l, h), TextStyle { wrap: true, ..style(taille, NORMAL, c) }));
        h
    }
    pub fn icone(&mut self, g: char, r: Rect, taille: f32, c: Color) {
        self.noter(Cmd::Icone(g, r, taille, self.c(c)));
    }
    pub fn boite(&mut self, r: Rect, rayon: f32, c: Color) {
        self.noter(Cmd::Boite(r, rayon, self.c(c)));
    }
    pub fn cadre(&mut self, r: Rect, rayon: f32, trait_: f32, c: Color) {
        self.noter(Cmd::Cadre(r, rayon, trait_, self.c(c)));
    }
    pub fn degrade(&mut self, r: Rect, rayon: f32, de: Color, a: Color, horizontal: bool) {
        self.noter(Cmd::Degrade(r, rayon, vec![(0.0, self.c(de)), (1.0, self.c(a))], horizontal));
    }
    pub fn arc(&mut self, x: f32, y: f32, rayon: f32, trait_: f32, a: f32, c: Color) {
        self.noter(Cmd::Arc { x, y, rayon, trait_, a, couleur: self.c(c) });
    }
    pub fn chemin(&mut self, d: &'static str, k: f32, o: (f32, f32), c: Color, trait_: f32) {
        self.noter(Cmd::Chemin(d, k, o, self.c(c), trait_));
    }
    /// Le même, d'une couleur en haut à une autre en bas.
    pub fn chemin_degrade(&mut self, d: &'static str, k: f32, o: (f32, f32), de: Color, a: Color, haut: f32) {
        let c = [self.c(de), self.c(a)];
        self.noter(Cmd::CheminDegrade(d, k, o, c, [(0.0, 0.0), (0.0, haut)]));
    }
    pub fn image(&mut self, i: Vignette, r: Rect, rayon: f32) {
        let f = self.force;
        self.noter(Cmd::Image(i, r, rayon, f));
    }
    pub fn signature(&mut self, r: Rect) {
        let b = smooth_compose::svg::bounds(crate::dessins::SIGNATURE);
        let k = r.h / (b.3 - b.1);
        self.noter(Cmd::CheminDegrade(crate::dessins::SIGNATURE, k, (r.x - b.0 * k, r.y - b.1 * k), [self.t.encre.0, self.t.encre.1], [(b.0, b.1 + (b.3 - b.1) * 0.35), (b.2, b.3)]));
    }
    pub fn large_signature(&self, h: f32) -> f32 {
        let b = smooth_compose::svg::bounds(crate::dessins::SIGNATURE);
        h * (b.2 - b.0) / (b.3 - b.1)
    }
    /// Un appareil en trait lumineux, dans un carré de `cote`.
    pub fn appareil(&mut self, genre: &str, o: (f32, f32), cote: f32, c: Color, lueur: bool) {
        let (t, p) = crate::dessins::appareil(genre);
        let k = cote / 24.0;
        if lueur {
            // La lueur : le même trait, plus large et très pâle, plusieurs fois.
            for (l, a) in [(7.0, 0.05), (5.2, 0.07), (3.6, 0.12)] {
                self.chemin(t, k, o, c.alpha(a), l * k);
            }
        }
        self.chemin(t, k, o, c, 1.75 * k);
        if !p.is_empty() {
            self.chemin(p, k, o, c, 0.0);
        }
    }
    pub fn plaque(&mut self, r: Rect, rayon: f32, genre: Genre) {
        self.d.panneaux.push(Panneau { r, rayon, genre });
    }
    pub fn zone(&mut self, r: Rect, rayon: f32, role: Role, nom: &str, action: Action) -> &mut Zone {
        self.d.zones.push(Zone { r, rayon, action, role, nom: nom.into(), aide: String::new(), actif: self.force >= 0.99, etat: false, groupe: self.groupe, survol: true, droit: None });
        self.d.zones.last_mut().unwrap()
    }
    /// Un peu de lumière en haut d'une surface pleine, sans rien coûter au texte blanc du thème clair.
    pub fn brillant(&mut self, r: Rect, rayon: f32) {
        let a = if self.t.sombre { 0.14 } else { 0.045 };
        self.degrade(r, rayon, Color::WHITE.alpha(a), Color::WHITE.alpha(0.0), false);
    }
    /// Le fond d'un bouton ordinaire.
    /// Un texte écrit à même le fond, sans verre dessous. Sur un thème sombre, une ombre très douce l'accompagne : il reste lisible sur les couleurs vives. Rend sa hauteur.
    pub fn note(&mut self, s: &str, x: f32, y: f32, l: f32, taille: f32, gras: u16, c: Color) -> f32 {
        let n = self.d.cmds.len();
        let h = self.para(s, x, y, l, taille, gras, c, Align::Left);
        if self.t.sombre && n < self.d.cmds.len() {
            let teinte = self.t.fond;
            // Une couche serrée contre les lettres, une autre plus large : jamais de cadre, l'ombre a la forme du texte.
            let ombre: Vec<Cmd> = self.d.cmds[n..].iter().filter_map(|c| match c {
                Cmd::Texte(s, r, t) => Some([(6.0, 2, 0.85), (2.0, 2, 0.8)].map(|(e, fois, a)| Cmd::Ombre(s.clone(), *r, TextStyle { color: teinte.alpha(a), ..*t }, e, fois))),
                _ => None,
            }).flatten().collect();
            self.d.cmds.splice(n..n, ombre);
        }
        h
    }
    pub fn touche(&mut self, r: Rect) {
        let t = *self.t;
        self.boite(r, COIN, t.touche);
        if t.bord_touche.a > 0.0 {
            self.cadre(r, COIN, 1.0, t.bord_touche);
        }
    }
    /// Un bouton avec son texte au milieu, et une icône devant si elle existe.
    pub fn bouton(&mut self, r: Rect, texte: &str, icone: Option<char>, genre: Bouton, taille: f32, action: Action) {
        let t = *self.t;
        let g = self.groupe(r, |p| {
            let c = match genre {
                Bouton::Plein(c) => {
                    p.boite(r, COIN, c);
                    p.brillant(r, COIN);
                    t.sur_accent
                }
                Bouton::Simple => {
                    p.touche(r);
                    t.texte
                }
            };
            let gras = if matches!(genre, Bouton::Plein(_)) { GRAS } else { NORMAL };
            let l = p.large(texte, taille, gras);
            let avant = if icone.is_none() { 0.0 } else if texte.is_empty() { 16.0 } else { 24.0 };
            let x = r.x + (r.w - l - avant) / 2.0;
            if let Some(i) = icone {
                p.icone(i, rect(x, r.y, 16.0, r.h), 15.0, c);
            }
            p.texte(texte, rect(x + avant, r.y, (r.right() - x - avant - 2.0).max(0.0), r.h), style(taille, gras, c));
        });
        self.zone(r, COIN, Role::Bouton, texte, action).groupe = Some(g);
    }
    /// Un menu fermé : le choix en cours et sa flèche.
    pub fn combo(&mut self, r: Rect, texte: &str, nom: &str, action: Action) {
        let t = *self.t;
        let g = self.groupe(r, |p| {
            p.touche(r);
            p.texte(texte, rect(r.x + 14.0, r.y, r.w - 46.0, r.h), style(14.0, NORMAL, t.texte));
            p.chemin(FLECHE, 1.0, (r.right() - 24.0, r.cy() - 2.0), t.discret, 1.6);
        });
        self.zone(r, COIN, Role::Choix, nom, action).groupe = Some(g);
    }
    /// Combien de colonnes et de rangs il faut à ces choix dans cette largeur, avec le moins de trous possible.
    pub fn rangs(&self, l: f32, mini: f32, textes: &[&str], icones: bool) -> (usize, usize) {
        let n = textes.len().max(1);
        let lb = textes.iter().map(|s| self.large(s, 14.0, GRAS)).fold(0.0, f32::max) + if icones { 50.0 } else { 22.0 };
        let c = (((l - 6.0) / lb.max(mini)) as usize).clamp(1, n);
        let rangs = n.div_ceil(c);
        (n.div_ceil(rangs), rangs)
    }
    /// Une valeur parmi d'autres, sur une même piste : la choisie porte la couleur. Rend le bas.
    pub fn segments(&mut self, x: f32, y: f32, l: f32, mini: f32, v: Vec<Segment>) -> f32 {
        let t = *self.t;
        let textes: Vec<&str> = v.iter().map(|s| &*s.texte).collect();
        let (colonnes, rangs) = self.rangs(l, mini, &textes, v.iter().any(|s| s.icone.is_some()));
        let force = self.force;
        let place = rect(x, y, l, rangs as f32 * 34.0 + 4.0);
        if t.sombre {
            // Un voile sous les mots : un fond très vif les pâlirait.
            self.boite(place, COIN + 2.0, t.fond.alpha(0.12));
        }
        self.boite(place, COIN + 2.0, t.creux);
        let lb = (l - 6.0) / colonnes as f32;
        for (i, s) in v.into_iter().enumerate() {
            let r = rect(x + 3.0 + (i % colonnes) as f32 * lb, y + 3.0 + (i / colonnes) as f32 * 34.0, lb, 32.0);
            // La valeur en place reste lisible, même quand rien ne répond.
            self.force = if s.choisi { 1.0 } else { force };
            let g = self.groupe(r, |p| {
                let c = if s.choisi {
                    p.boite(r, COIN - 1.0, t.vif);
                    p.brillant(r, COIN - 1.0);
                    t.sur_accent
                } else {
                    t.texte
                };
                let gras = if s.choisi { GRAS } else { NORMAL };
                let lt = p.large(&s.texte, 14.0, gras);
                let avant = if s.icone.is_some() { 24.0 } else { 0.0 };
                let tx = r.x + ((r.w - lt - avant) / 2.0).max(2.0);
                if let Some(i) = s.icone {
                    p.icone(i, rect(tx, r.y, 16.0, r.h), 15.0, c);
                }
                p.texte(&s.texte, rect(tx + avant, r.y, r.right() - tx - avant, r.h), style(14.0, gras, c));
            });
            self.force = force;
            let z = self.zone(r, COIN - 1.0, Role::Bouton, &s.nom, s.action);
            (z.groupe, z.etat) = (Some(g), s.choisi);
        }
        y + rangs as f32 * 34.0 + 4.0
    }
    /// Un petit texte souligné qui répond au clic ; rend sa largeur.
    pub fn lien(&mut self, s: &str, x: f32, y: f32, h: f32, action: Action) -> f32 {
        let c = self.t.texte;
        let (l, ht) = (self.large(s, 13.0, NORMAL).ceil() + 1.0, 18.0);
        self.texte(s, rect(x, y, l, h), style(13.0, NORMAL, c));
        self.boite(rect(x, y + h / 2.0 + ht / 2.0 - 1.0, l - 1.0, 1.0), 0.0, c.alpha(0.55));
        self.zone(rect(x - 6.0, y, l + 12.0, h), 7.0, Role::Lien, s, action);
        l
    }
    pub fn bascule(&mut self, r: Rect, oui: bool, nom: &str, accent: Color, action: Action) {
        self.d.bascules.push(Bascule { r, oui, partiel: false, accent, actif: self.force >= 0.99 });
        let z = self.zone(r, r.h / 2.0, Role::Interrupteur, nom, action);
        z.etat = oui;
        z.survol = false;
    }
    /// Une ligne de réglage. `droite` : la place gardée à droite. Rend sa hauteur.
    #[allow(clippy::too_many_arguments)]
    pub fn ligne(&mut self, x: f32, y: f32, l: f32, titre: &str, detail: &str, droite: f32, premiere: bool) -> f32 {
        let t = *self.t;
        if !premiere {
            self.boite(rect(x, y, l, 1.0), 0.0, t.trait_);
        }
        let place = l - droite;
        let h = self.para(titre, x, y + 14.0, place, 14.0, GRAS, t.texte, Align::Left);
        let d = if detail.is_empty() { 0.0 } else { 2.0 + self.para(detail, x, y + 16.0 + h, place, 13.0, NORMAL, t.discret, Align::Left) };
        (14.0 + h + d + 15.0).round()
    }
    pub fn champ(&mut self, r: Rect, texte: &str, vide: &str, curseur: Option<usize>, action: Action) {
        let t = *self.t;
        self.boite(r, COIN, t.creux);
        if curseur.is_some() {
            self.cadre(r, COIN, 1.5, t.accent);
        }
        let dx = avant_champ(&action);
        if dx == AVEC_LOUPE {
            self.icone(LOUPE, rect(r.x + 12.0, r.y, 14.0, r.h), 14.0, t.discret);
        }
        let ou = rect(r.x + dx, r.y, r.w - dx - 10.0, r.h);
        if texte.is_empty() {
            self.texte(vide, ou, style(14.0, NORMAL, t.discret));
        } else {
            self.texte(texte, ou, style(14.0, NORMAL, t.texte));
        }
        if let Some(n) = curseur.filter(|n| *n != usize::MAX) {
            let avant: String = texte.chars().take(n).collect();
            self.boite(rect(ou.x + self.large(&avant, 14.0, NORMAL), r.cy() - 9.0, 1.5, 18.0), 0.0, t.texte);
        }
        self.zone(r, COIN, Role::Champ, vide, action).survol = false;
    }
}
pub const FLECHE: &str = "M0,0 L4,4 L8,0";

#[cfg(test)]
mod essais {
    #[test]
    fn rien_ne_passe_seul_a_la_ligne() {
        assert_eq!(super::tenir("« Ne pas changer » : 10,9 Go, 72 %").replace('\u{a0}', "_"), "«_Ne pas changer_»_: 10,9_Go, 72_%");
        assert!(matches!(super::tenir("Rien à tenir ici"), std::borrow::Cow::Borrowed(_)));
    }
}
