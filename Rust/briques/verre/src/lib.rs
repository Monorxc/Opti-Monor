//! Le verre clair d'Opti Monor, pour l'application et pour la barre.
//!
//! Les effets de transparence de Windows peuvent être coupés, et son flou ne sait pas dévier la lumière : ce verre est donc
//! calculé ici, à partir du fond d'écran. Seul le bord est calculé point par point ; tout le reste revient au compositeur de Windows.
pub mod optique;
pub mod papier;

use optique::*;
use smooth_compose::glass::ui_color;
use smooth_compose::*;
use smooth_shapes::color::Color;
use smooth_shapes::Rect;
use std::rc::Rc;
use std::sync::Arc;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub type Bvr = [f32; 3];
pub fn bvr(c: Color) -> Bvr {
    [c.b * 255.0, c.g * 255.0, c.r * 255.0]
}

/// Une image posée quelque part, avec des points plus gros que ceux de l'écran.
#[derive(Clone)]
pub struct Couche {
    pub image: Arc<Image>,
    /// Sa place, en pixels.
    pub place: Rect,
}

impl Couche {
    fn voir(&self, x: f32, y: f32) -> Bvr {
        self.image.lire((x - self.place.x) * self.image.l as f32 / self.place.w, (y - self.place.y) * self.image.h as f32 / self.place.h)
    }
    /// Un calque qui la montre à sa place.
    pub fn montrer(&self, gfx: &Rc<Gfx>) -> Result<Layer> {
        let c = gfx.layer()?;
        let (l, h) = (self.image.l as u32, self.image.h as u32);
        c.paint(l as f32, h as f32, 1.0, |p| p.raw(l, h, self.image.octets()))?;
        c.stretch()?;
        c.visual.SetSize(Vector2 { X: self.place.w, Y: self.place.h })?;
        c.visual.SetOffset(Vector3 { X: self.place.x, Y: self.place.y, Z: 0.0 })?;
        Ok(c)
    }
}

/// Une grande tache de lumière, forte à son centre (en parts de sa place) et éteinte à `taille` de lui.
#[derive(Clone, Copy, Debug)]
pub struct Lumiere {
    pub couleur: Color,
    pub centre: (f32, f32),
    pub taille: (f32, f32),
    pub place: Rect,
}

impl Lumiere {
    /// Sa force en un point de la fenêtre.
    fn force(&self, x: f32, y: f32) -> f32 {
        let (dx, dy) = (((x - self.place.x) / self.place.w - self.centre.0) / self.taille.0, ((y - self.place.y) / self.place.h - self.centre.1) / self.taille.1);
        let d = dx * dx + dy * dy;
        if d >= 1.0 {
            return 0.0;
        }
        (1.0 - d.sqrt()) * self.couleur.a
    }
    /// Une petite image de la même tache, à étirer.
    pub fn image(&self, l: usize, h: usize) -> Image {
        let c = bvr(self.couleur);
        let mut i = Image { l, h, px: Vec::with_capacity(l * h) };
        for y in 0..h {
            for x in 0..l {
                let a = self.force(self.place.x + (x as f32 + 0.5) / l as f32 * self.place.w, self.place.y + (y as f32 + 0.5) / h as f32 * self.place.h);
                // Un grain d'un demi-ton : sinon un dégradé sombre fait des marches.
                let grain = ((x * 7 + y * 13 + (x * y) % 11) % 16) as f32 / 16.0;
                i.px.push([c[0] * a, c[1] * a, c[2] * a, 255.0 * a].map(|v| (v + grain).min(255.0) as u8));
            }
        }
        i
    }
}

/// Tout ce qui est derrière le verre : une couleur, le fond d'écran (placé par rapport à l'écran), des lumières (placées par rapport à la fenêtre).
#[derive(Clone, Default)]
pub struct Derriere {
    pub uni: Bvr,
    pub papiers: Vec<Couche>,
    /// Coin de la fenêtre à l'écran.
    pub coin: (f32, f32),
    pub lumieres: Vec<Lumiere>,
}

impl Derriere {
    /// Le fond d'écran seul, en un point de la fenêtre.
    pub fn papier(&self, x: f32, y: f32) -> Bvr {
        let (ex, ey) = (x + self.coin.0, y + self.coin.1);
        self.papiers.iter().find(|p| p.place.contains(ex, ey)).map_or(self.uni, |p| p.voir(ex, ey))
    }
    /// Les lumières, posées sur cette couleur.
    pub fn eclairer(&self, mut c: Bvr, x: f32, y: f32) -> Bvr {
        for l in &self.lumieres {
            let a = l.force(x, y);
            if a > 0.0 {
                let v = bvr(l.couleur);
                (0..3).for_each(|i| c[i] += (v[i] - c[i]) * a);
            }
        }
        c
    }
    /// La couleur en un point de la fenêtre.
    pub fn voir(&self, x: f32, y: f32) -> Bvr {
        self.eclairer(self.papier(x, y), x, y)
    }
}

/// Une ombre qui ne passe pas sous la plaque : le verre est transparent, on la verrait.
pub struct Ombre {
    pinceau: CompositionNineGridBrush,
    pub portee: f32,
    pub bas: f32,
    _calque: Layer,
}

impl Ombre {
    pub fn nouvelle(gfx: &Rc<Gfx>, rayon: f32, portee: f32, force: f32) -> Result<Ombre> {
        let (rayon, portee) = (rayon.round(), portee.round());
        let bas = (portee * 0.22).round();
        let marge = portee + rayon + bas;
        let n = (marge * 2.0) as u32 + 2;
        let m = n as f32 / 2.0;
        let dist = |x: f32, y: f32| {
            let (qx, qy) = ((x - m).abs() - (m - portee) + rayon, (y - m).abs() - (m - portee) + rayon);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rayon
        };
        let mut px = Vec::with_capacity((n * n * 4) as usize);
        for y in 0..n {
            for x in 0..n {
                let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = dist(x, y - bas);
                let douce = (1.0 - (d / (portee - bas)).clamp(0.0, 1.0)).powi(3) * 0.75;
                let pres = (1.0 - (dist(x, y) / (portee * 0.18)).clamp(0.0, 1.0)).powi(2) * 0.25;
                let dehors = (dist(x, y) + 0.5).clamp(0.0, 1.0);
                px.extend([0, 0, 0, ((douce + pres) * force * dehors * 255.0).clamp(0.0, 255.0) as u8]);
            }
        }
        let calque = gfx.layer()?;
        calque.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        calque.stretch()?;
        let pinceau = gfx.compositor.CreateNineGridBrush()?;
        pinceau.SetInsets(marge)?;
        pinceau.SetIsCenterHollow(true)?;
        pinceau.SetSource(calque.brush())?;
        Ok(Ombre { pinceau, portee, bas, _calque: calque })
    }
}

/// Comment est faite une plaque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matiere {
    /// La fumée posée dans le verre.
    pub teinte: Color,
    /// Ce qu'il y en a au moins ; il en est ajouté pour que le texte se lise.
    pub mini: f32,
    /// La fumée tout au bord, en part de celle du milieu : moins il y en a, plus on voit la lumière déviée.
    pub bord: f32,
    /// Le texte le plus pâle qui sera écrit dessus.
    pub texte: Color,
    pub contraste: f32,
    /// La lumière sur le bord.
    pub reflet: f32,
}

/// Tout ce qui se calcule pour une plaque, sans rien de Windows : plusieurs peuvent se faire en même temps.
#[derive(Default)]
pub struct Calcul {
    lentille: Option<Lentille>,
    masque: Vec<u8>,
    eclat: Vec<(u32, u8)>,
    px: Vec<u8>,
    /// Ce qu'il a fallu de fumée la dernière fois.
    pub fumee: f32,
    /// Le milieu reste vide : la fumée y est peinte par quelqu'un d'autre.
    pub creux: bool,
}
/// Une plaque à éclairer : sa forme, son coin dans la fenêtre et sa matière.
pub struct Travail<'a> {
    pub calcul: &'a mut Calcul,
    pub forme: Forme,
    pub coin: (f32, f32),
    pub matiere: Matiere,
}

impl Calcul {
    /// `doux` : le fond tel qu'il est montré sous la plaque ; `net` : ce que son bord dévie.
    fn faire(&mut self, forme: Forme, coin: (f32, f32), doux: &Derriere, net: &Derriere, m: &Matiere) {
        if forme.l == 0 || forme.h == 0 {
            return;
        }
        if self.lentille.as_ref().is_none_or(|l| l.forme != forme) {
            let l = Lentille::nouvelle(forme);
            self.masque = l.masque();
            self.eclat = reflet(forme, m.reflet).chunks_exact(4).enumerate().filter(|e| e.1[3] > 0).map(|(i, e)| (i as u32 * 4, e[3])).collect();
            self.lentille = Some(l);
        }
        let Some(l) = &self.lentille else { return };
        let t = bvr(m.teinte);
        let sous = |x: f32, y: f32| doux.voir(coin.0 + x, coin.1 + y);
        let pire = genant(sous, (0.0, 0.0, forme.l as f32, forme.h as f32), clarte(t) < 0.4);
        let f = teinte(pire, t, bvr(m.texte), m.contraste, m.mini);
        self.fumee = f;
        // Le milieu : rien que la fumée. Le fond est déjà là, dessous.
        let plein = if self.creux { [0; 4] } else { [t[0] * f, t[1] * f, t[2] * f, 255.0 * f].map(|v| v as u8) };
        let large = forme.l as usize;
        let ligne = plein.repeat(large);
        self.px.resize(self.masque.len() * 4, 0);
        for (y, (rang, masque)) in self.px.chunks_exact_mut(large * 4).zip(self.masque.chunks_exact(large)).enumerate() {
            rang.copy_from_slice(&ligne);
            let coins = forme.rayon as usize + 2;
            if y < coins || y + coins >= forme.h as usize {
                for (p, a) in rang.chunks_exact_mut(4).zip(masque).filter(|x| *x.1 < 255) {
                    p.iter_mut().for_each(|v| *v = (*v as u32 * *a as u32 / 255) as u8);
                }
            }
        }
        // Le bord : la lumière déviée prend peu à peu la place du fond, avec de moins en moins de fumée. Aucune couture avec le milieu.
        let px = &mut self.px;
        l.rendre(
            |x, y| net.papier(coin.0 + x, coin.1 + y),
            |p, c| {
                let (x, y) = (coin.0 + p.x, coin.1 + p.y);
                let c = net.eclairer(c, x + p.dx, y + p.dy);
                let s = if p.t < 0.98 { doux.voir(x, y) } else { c };
                let k = f * (1.0 - (1.0 - m.bord) * p.t);
                let o = p.ou as usize * 4;
                (0..3).for_each(|i| px[o + i] = (((s[i] + (c[i] - s[i]) * p.t) * (1.0 - k) + t[i] * k) * p.a) as u8);
                px[o + 3] = (255.0 * p.a) as u8;
            },
        );
        for (o, e) in &self.eclat {
            let (o, e) = (*o as usize, *e as u32);
            px[o..o + 4].iter_mut().for_each(|v| *v = (*v as u32 * (255 - e) / 255 + e).min(255) as u8);
        }
    }
}
/// Éclaire plusieurs plaques d'un coup, sur quatre cœurs au plus.
pub fn eclairer(mut v: Vec<Travail>, doux: &Derriere, net: &Derriere) {
    let tour = |t: &Travail| t.forme.l + t.forme.h;
    if v.iter().map(tour).sum::<u32>() < 700 {
        return v.iter_mut().for_each(|t| t.calcul.faire(t.forme, t.coin, doux, net, &t.matiere));
    }
    // Les plus grandes d'abord, chacune à celui qui a le moins à faire.
    v.sort_by_key(|t| std::cmp::Reverse(tour(t)));
    let mut parts: [(u32, Vec<Travail>); 4] = Default::default();
    for t in v {
        let p = parts.iter_mut().min_by_key(|p| p.0).unwrap();
        p.0 += tour(&t);
        p.1.push(t);
    }
    std::thread::scope(|s| {
        for (_, p) in parts.into_iter().filter(|p| !p.1.is_empty()) {
            s.spawn(move || p.into_iter().for_each(|t| t.calcul.faire(t.forme, t.coin, doux, net, &t.matiere)));
        }
    });
}

/// Une plaque de verre.
pub struct Plaque {
    pub racine: ContainerVisual,
    ombre: SpriteVisual,
    calque: Layer,
    pub calcul: Calcul,
}

impl Plaque {
    pub fn nouvelle(gfx: &Rc<Gfx>) -> Result<Plaque> {
        let c = &gfx.compositor;
        let (racine, ombre, calque) = (c.CreateContainerVisual()?, c.CreateSpriteVisual()?, gfx.layer()?);
        racine.Children()?.InsertAtTop(&ombre)?;
        racine.Children()?.InsertAtTop(&calque.visual)?;
        Ok(Plaque { racine, ombre, calque, calcul: Calcul::default() })
    }
    /// La carte graphique a été remplacée : l'image est perdue.
    pub fn a_refaire(&self) -> bool {
        self.calque.stale()
    }
    pub fn place(&self, x: f32, y: f32) -> Result<()> {
        self.racine.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })
    }
    pub fn ombrer(&self, o: Option<&Ombre>, l: f32, h: f32) -> Result<()> {
        self.ombre.SetIsVisible(o.is_some())?;
        let Some(o) = o else { return Ok(()) };
        self.ombre.SetBrush(&o.pinceau)?;
        self.ombre.SetOffset(Vector3 { X: -o.portee, Y: -o.portee, Z: 0.0 })?;
        self.ombre.SetSize(Vector2 { X: l + 2.0 * o.portee, Y: h + 2.0 * o.portee })
    }
    /// Rend ses images et ses calculs. La prochaine fois, tout est refait.
    pub fn alleger(&mut self) {
        self.calque.drop_pixels();
        self.oublier_les_calculs();
    }
    /// Garde l'image à l'écran, et rend ce qui a servi à la calculer.
    pub fn oublier_les_calculs(&mut self) {
        self.calcul = Calcul { fumee: self.calcul.fumee, creux: self.calcul.creux, ..Default::default() };
    }
    /// Montre ce qui vient d'être calculé.
    pub fn montrer(&self) -> Result<()> {
        let Some(f) = self.calcul.lentille.as_ref().map(|l| l.forme) else { return Ok(()) };
        self.calque.paint(f.l as f32, f.h as f32, 1.0, |p| p.raw(f.l, f.h, &self.calcul.px))
    }
}

/// Une surface d'une seule couleur.
pub fn uni(gfx: &Gfx, c: Color) -> Result<SpriteVisual> {
    let v = gfx.compositor.CreateSpriteVisual()?;
    v.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(c))?)?;
    Ok(v)
}

#[cfg(test)]
mod essais {
    use super::*;
    use smooth_shapes::color::rgb;
    use smooth_shapes::rect;
    #[test]
    fn derriere_suit_la_fenetre() {
        let mut im = Image::unie(100, 50, [0; 3]);
        (0..im.px.len()).for_each(|n| im.px[n] = [(n % 100) as u8, 0, 0, 255]);
        let mut d = Derriere { uni: [9.0; 3], papiers: vec![Couche { image: Arc::new(im), place: rect(-200.0, 0.0, 200.0, 100.0) }], coin: (-100.0, 10.0), lumieres: vec![] };
        assert!((d.voir(20.0, 20.0)[0] - 59.5).abs() < 0.6, "{:?}", d.voir(20.0, 20.0));
        d.coin.0 = 50.0;
        assert_eq!(d.voir(20.0, 20.0), [9.0; 3], "hors de tout fond d'écran : la couleur unie");
        d.lumieres.push(Lumiere { couleur: rgb(0xff0000).alpha(0.5), centre: (0.0, 0.0), taille: (1.0, 1.0), place: rect(0.0, 0.0, 400.0, 400.0) });
        assert!(d.voir(5.0, 5.0)[2] > 120.0 && d.voir(390.0, 390.0)[2] < 11.0, "{:?}", d.voir(5.0, 5.0));
        // L'image montrée et le calcul point par point disent la même chose.
        let i = d.lumieres[0].image(40, 40);
        assert!((i.lire(1.0, 1.0)[2] - 127.0 * (1.0 - 0.025f32.hypot(0.025))).abs() < 3.0, "{:?}", i.lire(1.0, 1.0));
    }
}
