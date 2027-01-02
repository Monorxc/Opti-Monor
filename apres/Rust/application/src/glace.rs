//! Le verre des cartes, du menu et des petits panneaux.
//!
//! Une carte est une fenêtre sur une copie dépolie du fond, plus claire que lui et jamais trop pour le texte (`fond.rs`). Par-dessus,
//! seul le bord est peint : il dévie le fond net, prend la lumière en haut à gauche, et s'efface vers le milieu. Aucun cadre, aucune boîte sombre.
//!
//! La lumière qui descend du haut a sa propre image, d'un blanc pur. En HDR, Windows mélange les transparences autrement : dans la même
//! image que le bord, elle y devenait plus forte qu'au milieu, et la carte montrait un rectangle sombre mal cadré.
use crate::couleurs::Theme;
use crate::elements::Genre;
use crate::fond::{grain, lever};
use smooth_compose::*;
use smooth_shapes::color::Color;
use std::cell::Cell;
use std::rc::Rc;
use verre::optique::{reflet, Forme, Lentille};
use verre::{bvr, Derriere, Ombre, Plaque};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

/// Comment est peint le dessus d'une plaque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vernis {
    /// Une couleur posée partout : seulement pour ce qui passe au-dessus d'un texte.
    pub plein: Color,
    /// La lumière qui descend du haut.
    pub lueur: f32,
    /// La lumière sur le bord.
    pub eclat: f32,
    /// Le trait qui finit la plaque.
    pub filet: Color,
    /// Le bord rassemble la lumière : de combien elle y est plus vive.
    pub gain: f32,
    sombre: bool,
    v: f32,
}
impl Vernis {
    pub fn nouveau(g: Genre, t: &Theme, v: f32) -> Vernis {
        let volet = g == Genre::Volet;
        let n = Color::BLACK;
        let b = Color::WHITE;
        Vernis {
            plein: if volet { t.flottant.alpha(0.82 + 0.12 * v) } else { t.flottant.alpha(0.0) },
            lueur: match (t.sombre, g) {
                (true, Genre::Menu) => 0.0,
                (true, _) => 0.055,
                (false, _) => 0.0,
            },
            eclat: if t.sombre { if g == Genre::Menu { 0.0 } else { 0.52 } } else { 0.9 },
            filet: if t.sombre { b.alpha(if g == Genre::Menu { 0.10 } else { 0.085 }) } else { n.alpha(if volet { 0.12 } else { 0.075 }) },
            gain: if t.sombre { 1.5 } else { 1.0 },
            sombre: t.sombre,
            v,
        }
    }
}

/// Tout ce qui se calcule pour une plaque, sans rien de Windows : plusieurs peuvent se faire en même temps.
#[derive(Default)]
struct Calcul {
    lentille: Option<(Lentille, f32)>,
    masque: Vec<u8>,
    eclat: Vec<(u32, u8)>,
    px: Vec<u8>,
    /// La lumière du haut, à peindre si elle a changé : ses points, et sa hauteur.
    haut: Vec<u8>,
    haut_vu: Option<(Forme, f32)>,
}
/// Jusqu'où descend la lumière du haut, et sa force à cette hauteur, de 0 à 1.
fn portee(h: u32) -> f32 {
    (h as f32 * 0.6).max(60.0)
}
fn descente(y: usize, h: u32) -> f32 {
    (1.0 - y as f32 / portee(h)).max(0.0).powi(2)
}
impl Calcul {
    /// La lumière du haut d'une carte : du blanc plus ou moins transparent, le même sur le bord et au milieu.
    fn eclairer_haut(&mut self, f: Forme, lueur: f32) {
        if lueur <= 0.0 || self.haut_vu == Some((f, lueur)) {
            return;
        }
        self.haut_vu = Some((f, lueur));
        let (large, h) = (f.l as usize, (portee(f.h).ceil() as usize).min(f.h as usize));
        self.haut.resize(large * h * 4, 0);
        for (y, (rang, masque)) in self.haut.chunks_exact_mut(large * 4).zip(self.masque.chunks_exact(large)).enumerate() {
            let s = 255.0 * lueur * descente(y, f.h);
            // Avec un grain, pour qu'elle ne fasse pas de marches.
            rang.chunks_exact_mut(4).zip(masque).enumerate().for_each(|(x, (o, m))| o.fill(((s + grain(x, y)) * *m as f32 / 255.0) as u8));
        }
    }
    fn faire(&mut self, forme: Forme, coin: (f32, f32), net: &Derriere, m: &Vernis) {
        if self.lentille.as_ref().is_none_or(|l| l.0.forme != forme || l.1 != m.eclat) {
            let l = Lentille::nouvelle(forme);
            self.masque = l.masque();
            self.eclat = if m.eclat > 0.0 { reflet(forme, m.eclat).chunks_exact(4).enumerate().filter(|e| e.1[3] > 0).map(|(i, e)| (i as u32 * 4, e[3])).collect() } else { vec![] };
            self.lentille = Some((l, m.eclat));
        }
        // Sur une couleur pleine, la lumière s'y mélange ; sinon elle a son image à elle.
        let lueur = if m.plein.a > 0.0 {
            m.lueur
        } else {
            self.eclairer_haut(forme, m.lueur);
            0.0
        };
        let Some((l, _)) = &self.lentille else { return };
        let large = forme.l as usize;
        let p = bvr(m.plein);
        let a = m.plein.a;
        self.px.resize(self.masque.len() * 4, 0);
        for (y, (rang, masque)) in self.px.chunks_exact_mut(large * 4).zip(self.masque.chunks_exact(large)).enumerate() {
            let s = lueur * descente(y, forme.h);
            if s <= 0.0 && a <= 0.0 {
                rang.fill(0);
                continue;
            }
            // La lumière du haut, posée sur la couleur pleine, avec un grain pour qu'elle ne fasse pas de marches.
            let ton = p.map(|c| c * a * (1.0 - s) + 255.0 * s);
            let part = 255.0 * (a + s - a * s);
            for (x, (o, m)) in rang.chunks_exact_mut(4).zip(masque).enumerate() {
                let (n, m) = (grain(x, y), *m as f32 / 255.0);
                (0..3).for_each(|c| o[c] = (ton[c] * m + n * m) as u8);
                o[3] = (part * m + n * m) as u8;
            }
        }
        let px = &mut self.px;
        let mut poser = |o: usize, c: [f32; 3], a: f32| {
            (0..3).for_each(|i| px[o + i] = (px[o + i] as f32 * (1.0 - a) + c[i] * a + 0.5) as u8);
            px[o + 3] = (px[o + 3] as f32 * (1.0 - a) + 255.0 * a + 0.5) as u8;
        };
        let f = bvr(m.filet);
        // Le trait est le dernier point du bord.
        let fin = 1.0 - 1.3 / forme.bord.max(1.3);
        let fin = fin * fin * (3.0 - 2.0 * fin);
        l.rendre(
            |x, y| if forme.bord > 0.0 { net.papier(coin.0 + x, coin.1 + y) } else { [0.0; 3] },
            |p, c| {
                let o = p.ou as usize * 4;
                if forme.bord > 0.0 {
                    let c = lever(c.map(|x| (x * m.gain).min(255.0)), m.sombre, m.v);
                    // Le bord rassemble la lumière, il n'apporte jamais d'ombre : une couleur plus sombre que le verre s'efface.
                    let (x, y) = ((p.ou as usize % large) as f32, (p.ou as usize / large) as f32);
                    let ici = lever(net.papier(coin.0 + x, coin.1 + y), m.sombre, m.v);
                    let clair = |c: [f32; 3]| c[0] * 0.07 + c[1] * 0.72 + c[2] * 0.21 + 1.0;
                    let garde = ((clair(c) / clair(ici) - 0.92) / 0.30).clamp(0.0, 1.0);
                    poser(o, c, (p.t * 0.92 * p.a * garde).min(1.0));
                }
                if p.t >= fin {
                    poser(o, f, m.filet.a * p.a);
                }
            },
        );
        for (o, e) in &self.eclat {
            let (o, e) = (*o as usize, *e as u32);
            self.px[o..o + 4].iter_mut().for_each(|v| *v = (*v as u32 * (255 - e) / 255 + e).min(255) as u8);
        }
    }
}

/// Ce que le verre laisse voir, et comment il est fait.
pub struct Verre {
    /// Ce que le bord dévie, placé dans la fenêtre.
    pub net: Derriere,
    /// La copie dépolie du fond, et de combien l'agrandir.
    pub givre: Layer,
    pub agrandi: (f32, f32),
    /// Son image, pour savoir ce qu'il y a sous un texte.
    #[cfg(any(test, feature = "scenario"))]
    pub image: verre::optique::Image,
    /// De 0 (clair) à 1 (teinté).
    pub v: f32,
    /// Change dès que le fond change.
    pub serie: u32,
    pub ombre: Ombre,
    pub ombre_volet: Ombre,
    /// Pour ce qui est trop petit pour les deux autres.
    pub ombre_bulle: Ombre,
    pub ombre_bouton: Ombre,
}
pub const ARRONDI: f32 = 20.0;
impl Verre {
    pub fn nouveau(gfx: &Rc<Gfx>, k: f32, t: &Theme) -> Result<Verre> {
        let [ombre, ombre_volet, ombre_bulle, ombre_bouton] = Self::ombres(gfx, k, t)?;
        Ok(Verre {
            net: Derriere::default(),
            givre: gfx.layer()?,
            agrandi: (1.0, 1.0),
            #[cfg(any(test, feature = "scenario"))]
            image: Default::default(),
            v: 0.2,
            serie: 0,
            ombre,
            ombre_volet,
            ombre_bulle,
            ombre_bouton,
        })
    }
    pub fn ombres(gfx: &Rc<Gfx>, k: f32, t: &Theme) -> Result<[Ombre; 4]> {
        let f = if t.sombre { 1.0 } else { 0.42 };
        Ok([Ombre::nouvelle(gfx, ARRONDI * k, 34.0 * k, 0.30 * f)?, Ombre::nouvelle(gfx, 18.0 * k, 48.0 * k, 0.60 * f)?, Ombre::nouvelle(gfx, 10.0 * k, 14.0 * k, 0.5 * f)?, Ombre::nouvelle(gfx, 10.0 * k, 8.0 * k, 0.26 * f)?])
    }
}

/// Où s'étire une très longue carte, de 0 (en haut) à 1.
pub const PLI: f32 = 0.7;

type Vu = (Forme, (f32, f32), u32, Vernis);
/// Une plaque à l'écran : son ombre, ce qu'on voit à travers, et son bord.
pub struct Carreau {
    pub plaque: Plaque,
    fond: SpriteVisual,
    /// Vers la copie dépolie. Absent : ce verre-là floute ce qui passe dessous.
    brosse: Option<CompositionSurfaceBrush>,
    coupe: CompositionRoundedRectangleGeometry,
    /// La lumière qui descend du haut.
    lueur: Layer,
    bord: Layer,
    /// Pour une très longue carte : le haut et le bas gardent leur forme, le milieu s'étire.
    etire: CompositionNineGridBrush,
    haut: Cell<(f32, f32, f32)>,
    calcul: Calcul,
    vu: Option<Vu>,
    place: Cell<Option<([f32; 7], u32)>>,
}
/// Un carreau à repeindre : sa forme, son coin dans la fenêtre et son vernis.
pub struct Travail<'a>(&'a mut Carreau, Vu);

impl Carreau {
    /// `vivant` : de quoi flouter ce qui est dessous.
    pub fn nouveau(gfx: &Rc<Gfx>, vivant: Option<&CompositionBrush>) -> Result<Carreau> {
        let c = &gfx.compositor;
        let (plaque, fond, lueur, bord) = (Plaque::nouvelle(gfx)?, c.CreateSpriteVisual()?, gfx.layer()?, gfx.layer()?);
        let coupe = c.CreateRoundedRectangleGeometry()?;
        fond.SetClip(&c.CreateGeometricClipWithGeometry(&coupe)?)?;
        let brosse = match vivant {
            Some(b) => {
                fond.SetBrush(b)?;
                None
            }
            None => {
                let b = c.CreateSurfaceBrush()?;
                b.SetStretch(CompositionStretch::None)?;
                b.SetHorizontalAlignmentRatio(0.0)?;
                b.SetVerticalAlignmentRatio(0.0)?;
                fond.SetBrush(&b)?;
                Some(b)
            }
        };
        plaque.racine.Children()?.InsertAtTop(&fond)?;
        plaque.racine.Children()?.InsertAtTop(&lueur.visual)?;
        plaque.racine.Children()?.InsertAtTop(&bord.visual)?;
        Ok(Carreau { plaque, fond, brosse, coupe, etire: c.CreateNineGridBrush()?, haut: Cell::new((0.0, 0.0, 0.0)), lueur, bord, calcul: Calcul::default(), vu: None, place: Cell::new(None) })
    }
    /// Met la plaque à sa place, dans ce que `vue` et `contenu` déplacent. Le fond qu'elle montre reste immobile pendant que la page défile ou arrive.
    #[allow(clippy::too_many_arguments)]
    pub fn situer(&self, x: f32, y: f32, l: f32, h: f32, rayon: f32, vue: &ContainerVisual, contenu: &ContainerVisual, v: &Verre) -> Result<()> {
        let ici = Some(([x, y, l, h, rayon, v.agrandi.0, v.agrandi.1], v.serie));
        if self.place.replace(ici) == ici {
            return Ok(());
        }
        self.plaque.place(x, y)?;
        self.fond.SetSize(Vector2 { X: l, Y: h })?;
        self.coupe.SetSize(Vector2 { X: l, Y: h })?;
        self.coupe.SetCornerRadius(Vector2 { X: rayon, Y: rayon })?;
        let Some(b) = &self.brosse else { return Ok(()) };
        if let Ok(s) = v.givre.brush().Surface() {
            b.SetSurface(&s)?;
        }
        b.SetScale(Vector2 { X: v.agrandi.0, Y: v.agrandi.1 })?;
        let e = vue.Compositor()?.CreateExpressionAnimationWithExpression(h!("Vector2(-p.X - v.Offset.X - c.Offset.X, -p.Y - v.Offset.Y - c.Offset.Y)"))?;
        e.SetVector2Parameter(h!("p"), Vector2 { X: x, Y: y })?;
        e.SetReferenceParameter(h!("v"), vue)?;
        e.SetReferenceParameter(h!("c"), contenu)?;
        b.StartAnimation(h!("Offset"), &e)
    }
    /// `peint` : la hauteur de l'image du bord ; `h` : celle de la carte.
    pub fn etirer(&self, l: f32, peint: f32, h: f32) -> Result<()> {
        if self.haut.replace((l, peint, h)) == (l, peint, h) {
            return Ok(());
        }
        self.tendre()
    }
    fn tendre(&self) -> Result<()> {
        let (l, peint, h) = self.haut.get();
        if h > peint {
            let haut = (peint * PLI).round();
            self.bord.brush().SetStretch(CompositionStretch::Fill)?;
            self.etire.SetSource(self.bord.brush())?;
            self.etire.SetInsetsWithValues(0.0, haut, 0.0, peint - haut - 2.0)?;
            self.bord.visual.SetBrush(&self.etire)?;
            self.bord.visual.SetSize(Vector2 { X: l, Y: h })
        } else {
            self.bord.brush().SetStretch(CompositionStretch::None)?;
            self.bord.visual.SetBrush(self.bord.brush())?;
            self.bord.visual.SetSize(Vector2 { X: l, Y: h })
        }
    }
    /// Ce qu'il y a à repeindre, si quelque chose a changé.
    pub fn a_faire(&mut self, voulu: Vu) -> Option<Travail<'_>> {
        if self.vu == Some(voulu) && !self.bord.stale() {
            return None;
        }
        self.vu = Some(voulu);
        if self.lueur.stale() {
            self.calcul.haut_vu = None;
        }
        Some(Travail(self, voulu))
    }
    fn montrer(&mut self, f: Forme, m: &Vernis) -> Result<()> {
        self.lueur.visual.SetIsVisible(m.plein.a <= 0.0 && m.lueur > 0.0)?;
        let haut = std::mem::take(&mut self.calcul.haut);
        if !haut.is_empty() {
            let h = haut.len() as u32 / 4 / f.l;
            self.lueur.paint(f.l as f32, h as f32, 1.0, |p| p.raw(f.l, h, &haut))?;
        }
        self.bord.paint(f.l as f32, f.h as f32, 1.0, |p| p.raw(f.l, f.h, &self.calcul.px))?;
        if self.haut.get().2 > self.haut.get().1 { self.tendre() } else { Ok(()) }
    }
}

/// Peint plusieurs bords d'un coup, sur quatre cœurs au plus.
pub fn eclairer(mut v: Vec<Travail>, net: &Derriere) -> Result<()> {
    let mut parts: [(u32, Vec<(&mut Calcul, Vu)>); 4] = Default::default();
    for Travail(c, vu) in &mut v {
        let p = parts.iter_mut().min_by_key(|p| p.0).unwrap();
        p.0 += vu.0.l * vu.0.h / 40 + vu.0.l + vu.0.h;
        p.1.push((&mut c.calcul, *vu));
    }
    let peu = parts.iter().map(|p| p.0).sum::<u32>() < 3000;
    std::thread::scope(|s| {
        for (_, mut p) in parts.into_iter().filter(|p| !p.1.is_empty()) {
            let mut tour = move || p.iter_mut().for_each(|(c, vu)| c.faire(vu.0, vu.1, net, &vu.3));
            if peu {
                tour();
            } else {
                s.spawn(tour);
            }
        }
    });
    v.iter_mut().try_for_each(|t| t.0.montrer(t.1 .0, &t.1 .3))
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::themes::Ambiance;
    /// En HDR, Windows mélange de la lumière et non des valeurs : là où le bord s'arrête, une transparence encore forte se verrait comme un
    /// rectangle au milieu de la carte. Ici le milieu est transparent, et le bord doit s'y éteindre tout à fait.
    /// Un volet n'a pas de bord : rien à raccorder.
    #[test]
    fn aucun_rectangle_en_hdr() {
        let lumiere = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let valeur = |l: f32| if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 };
        for (sombre, genre, fond, v) in [true, false].into_iter().flat_map(|s| [Genre::Carte, Genre::Menu].into_iter().flat_map(move |g| [[20.0, 14.0, 12.0], [140.0, 70.0, 60.0], [235.0, 240.0, 245.0]].into_iter().flat_map(move |f| [0.0, 0.2, 1.0].map(|v| (s, g, f, v))))) {
            let m = Vernis::nouveau(genre, &Theme::nouveau(sombre, Ambiance::default()), v);
            let forme = Forme { l: 360, h: 200, rayon: 20.0, bord: if genre == Genre::Carte { 18.0 } else { 16.0 }, force: if genre == Genre::Carte { 30.0 } else { 34.0 } };
            let mut c = Calcul::default();
            c.faire(forme, (0.0, 0.0), &Derriere { uni: fond, ..Default::default() }, &m);
            let dessous = lever(fond, sombre, v);
            // Une ligne, de gauche à droite, puis une colonne, de haut en bas.
            let lignes: [Vec<usize>; 2] = [(0..360).map(|x| 100 * 360 + x).collect(), (0..200).map(|y| y * 360 + 180).collect()];
            let vu = |o: usize, i: usize, hdr: bool| {
                let p = &c.px[o * 4..o * 4 + 4];
                let a = p[3] as f32 / 255.0;
                let (dessus, d) = (if a > 0.0 { (p[i] as f32 / 255.0 / a).min(1.0) } else { 0.0 }, dessous[i] / 255.0);
                255.0 * if hdr { valeur(lumiere(dessus) * a + lumiere(d) * (1.0 - a)) } else { dessus * a + d * (1.0 - a) }
            };
            let cas = format!("{genre:?} sombre {sombre} fond {fond:?} verre {v}");
            for (l, i) in lignes.iter().flat_map(|l| (0..3).map(move |i| (l, i))) {
                let milieu = vu(l[l.len() / 2], i, true);
                // Là où le bord finit, il a déjà la couleur du milieu.
                for n in 16..l.len() - 16 {
                    let ici = vu(l[n], i, true);
                    assert!((ici - milieu).abs() <= 3.0, "{cas} : {ici:.1} au point {n}, {milieu:.1} au milieu");
                }
                // Et le HDR n'ajoute aucune marche à la pente du bord.
                for n in 3..l.len() - 4 {
                    let marche = |hdr| (vu(l[n + 1], i, hdr) - vu(l[n], i, hdr)).abs();
                    assert!(marche(true) - marche(false) <= 1.5, "{cas} : le HDR ajoute une marche au point {n}, {:.1} au lieu de {:.1}", marche(true), marche(false));
                }
            }
        }
    }
}
