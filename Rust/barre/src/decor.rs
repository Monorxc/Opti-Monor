//! Le verre clair de la barre : le fond d'écran, dévié sur le bord de chaque îlot, avec un peu de fumée pour que le texte se lise.
//! Quand une fenêtre passe dessous, le verre s'épaissit : montrer le fond d'écran à travers une fenêtre n'aurait pas de sens.
//! Chaque verre prend la couleur de ce qu'il a derrière lui, en plus clair ; son écriture est foncée, ou pâle sur un fond très sombre.
use smooth_compose::glass::fade;
use smooth_compose::*;
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use verre::optique::{Forme, Image};
use verre::{Couche, Derriere, Lumiere, Matiere, Plaque, Travail};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Hauteur d'écran préparée : la barre la plus haute, ce qui l'entoure, et le plus grand panneau. Au-delà, le verre n'a que sa couleur unie.
pub const BANDE: f32 = 764.0;
const _: () = assert!(BANDE >= crate::panneau::FENETRE.1 + 72.0 + 24.0 + 8.0);
const BLEU: u32 = 0x4aa3ff;
/// Sans fond d'écran lisible.
const UNI: u32 = 0x3a4150;
/// Ce qu'il faut entre l'écriture la plus pâle et son verre.
const LISIBLE: f32 = 5.1;

/// La couleur d'un verre, et celle de son écriture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accord {
    /// Écriture pâle, sur un fond très sombre.
    pub nuit: bool,
    pub ton: Color,
}
impl Default for Accord {
    fn default() -> Accord {
        Accord { nuit: false, ton: rgb(0xe9edf5) }
    }
}
impl Accord {
    /// Pour un fond de cette couleur, en moyenne. `avant` : ce qu'il était, pour ne pas hésiter entre les deux.
    pub fn sur(moyenne: Color, avant: Option<bool>) -> Accord {
        let nuit = Accord { nuit: true, ton: moyenne.mix(Color::WHITE, 0.14) };
        let marge = match avant {
            Some(true) => 0.0,
            Some(false) => 0.9,
            None => 0.4,
        };
        if pale(&nuit.palette(rgb(BLEU))).contrast(nuit.ton) >= LISIBLE + marge {
            return nuit;
        }
        let mut ton = moyenne.mix(Color::WHITE, 0.70);
        while ton.luminance() < 0.66 {
            ton = ton.mix(Color::WHITE, 0.08);
        }
        Accord { nuit: false, ton }
    }
    /// Un verre teinté de cette couleur, toujours aussi lisible.
    pub fn teinter(mut self, c: Color) -> Accord {
        let but = if self.nuit { c.mix(Color::BLACK, 0.55) } else { c };
        self.ton = self.ton.mix(but, if self.nuit { 0.5 } else { 0.55 });
        while !self.nuit && self.ton.luminance() < 0.60 {
            self.ton = self.ton.mix(Color::WHITE, 0.06);
        }
        while self.nuit && pale(&self.palette(c)).contrast(self.ton) < LISIBLE + 0.2 {
            self.ton = self.ton.mix(Color::BLACK, 0.06);
        }
        self
    }
    pub fn palette(&self, accent: Color) -> Palette {
        let t = self.ton;
        let mut p = Palette { solid: t, tint: (t.alpha(0.6), t.alpha(0.6)), ..Palette::new(self.nuit, accent, 0.62) };
        if self.nuit {
            p.dim = Color::WHITE.alpha(0.80);
        } else {
            p.dim = Color::BLACK.alpha(0.70);
            p.raised = Color::WHITE.alpha(0.60);
            p.track = Color::BLACK.alpha(0.09);
            p.rim = Color::WHITE.alpha(0.75);
        }
        p
    }
}

/// La couleur du verre : d'après le fond d'écran, toujours claire, toujours sombre, ou celle de la personne.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Theme {
    #[default]
    Auto,
    Clair,
    Sombre,
    Sien(Color),
}
impl Theme {
    /// `moyenne` : ce qu'il y a derrière le verre. L'écriture se lit toujours : un ton entre les deux est poussé d'un côté.
    fn accorder(self, moyenne: Color, avant: Option<bool>) -> Accord {
        let (nuit, mut ton) = match self {
            Theme::Auto => return Accord::sur(moyenne, avant),
            Theme::Clair => (false, moyenne.mix(Color::WHITE, 0.70)),
            Theme::Sombre => (true, moyenne.mix(rgb(0x12151c), 0.72)),
            Theme::Sien(c) => (c.luminance() < 0.30, c),
        };
        while !nuit && ton.luminance() < if self == Theme::Clair { 0.66 } else { 0.60 } {
            ton = ton.mix(Color::WHITE, 0.06);
        }
        while nuit && pale(&Accord { nuit, ton }.palette(rgb(BLEU))).contrast(ton) < LISIBLE + 0.2 {
            ton = ton.mix(Color::BLACK, 0.06);
        }
        Accord { nuit, ton }
    }
}

type Cuits = Option<(Couche, Couche)>;

pub struct Decor {
    /// De 0 (clair) à 1 (teinté).
    pub v: f32,
    theme: Theme,
    /// Sans transparence : une couleur unie.
    uni: bool,
    bande: RECT,
    haut: bool,
    papiers: Cuits,
    arrive: Arc<Mutex<Option<(RECT, f32, Cuits)>>>,
    /// La bande du fond d'écran, telle quelle.
    brut: Arc<Mutex<Option<(RECT, Image)>>>,
    en_cours: bool,
    fil: Option<std::thread::JoinHandle<()>>,
    prevenir: (isize, u32),
    /// Change dès que quelque chose est différent derrière le verre.
    pub serie: u32,
}

impl Decor {
    pub fn nouveau(v: f32) -> Decor {
        Decor { v, theme: Theme::Auto, uni: false, bande: RECT::default(), haut: false, papiers: None, arrive: Default::default(), brut: Default::default(), en_cours: false, fil: None, prevenir: (0, 0), serie: 0 }
    }
    /// Sa couleur, et s'il laisse voir ce qu'il a derrière lui.
    pub fn habiller(&mut self, theme: Theme, uni: bool) {
        if (theme, uni) != (self.theme, self.uni) {
            (self.theme, self.uni) = (theme, uni);
            self.serie += 1;
        }
    }
    /// Lit et prépare le fond d'écran de cette bande. `attendre` : avant la première image, pour ne pas montrer un verre vide.
    pub fn preparer(&mut self, bande: RECT, haut: bool, v: f32, relire: bool, prevenir: (isize, u32), attendre: bool) {
        if bande == self.bande && v == self.v && !relire {
            return;
        }
        (self.bande, self.haut, self.v) = (bande, haut, v);
        self.serie += 1;
        self.prevenir = prevenir;
        if relire {
            self.brut = Default::default();
        }
        // Un seul à la fois : pendant qu'on fait glisser une réglette, seul le dernier souhait compte.
        if !self.en_cours {
            self.lancer();
        }
        // S'il en finissait un pour une autre bande, `recevoir` lance le bon à sa suite.
        while attendre && self.en_cours {
            let Some(fil) = self.fil.take() else { break };
            let _ = fil.join();
            self.recevoir();
        }
    }
    fn lancer(&mut self) {
        self.en_cours = true;
        let (arrive, brut, bande, v, p) = (self.arrive.clone(), self.brut.clone(), self.bande, self.v, self.prevenir);
        self.fil = Some(std::thread::spawn(move || {
            let c = cuire(bande, v, &brut);
            *arrive.lock().unwrap_or_else(|e| e.into_inner()) = Some((bande, v, c));
            let _ = unsafe { PostMessageW(Some(HWND(p.0 as _)), p.1, WPARAM(0), LPARAM(0)) };
        }));
    }
    /// Vrai si un nouveau fond est arrivé.
    pub fn recevoir(&mut self) -> bool {
        let Some((b, v, c)) = self.arrive.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
        self.en_cours = false;
        let bon = b == self.bande;
        if bon {
            self.papiers = c;
            self.serie += 1;
        }
        if !bon || v != self.v {
            self.lancer();
        }
        bon
    }
    /// Le fond d'écran d'origine ne sert qu'à changer de verre : inutile de le garder ensuite.
    pub fn alleger(&mut self) {
        self.brut = Default::default();
    }
    /// Ce que ses images tiennent en mémoire.
    pub fn octets(&self) -> usize {
        let cuits = self.papiers.iter().flat_map(|p| [&p.0, &p.1]).map(|c| c.image.px.len()).sum::<usize>();
        (cuits + self.brut.lock().map_or(0, |b| b.as_ref().map_or(0, |b| b.1.px.len()))) * 4
    }
    /// Ce qu'il y a derrière une fenêtre posée à ce coin : adouci pour le milieu du verre, net pour son bord.
    pub fn vue(&self, coin: (f32, f32)) -> (Derriere, Derriere) {
        let b = self.bande;
        let place = rect(b.left as f32 - coin.0, b.top as f32 - coin.1, (b.right - b.left) as f32, (b.bottom - b.top) as f32);
        let y = if self.haut { 0.0 } else { 1.0 };
        // Une lumière blanche, d'un bout à l'autre : même sur un fond noir, le verre a quelque chose à dévier, sans prendre une couleur qui
        // n'est pas derrière lui.
        let lumieres = |a: f32| vec![Lumiere { couleur: Color::WHITE.alpha(a), centre: (0.5, y), taille: (4.0, 1.15), place }];
        let (d, n) = self.papiers.clone().unzip();
        let faire = |p: Option<Couche>, a: f32| Derriere { uni: verre::bvr(rgb(UNI)), papiers: p.into_iter().collect(), coin, lumieres: lumieres(a) };
        (faire(d, 0.04), faire(n, 0.20))
    }
    /// La part de l'écran préparée, en pixels.
    pub fn bande(&self) -> Rect {
        crate::barre::en_rect(self.bande)
    }
    /// Une image de ce qu'on voit au milieu du verre, à étirer sur toute la fenêtre.
    pub fn fond(&self, gfx: &Rc<Gfx>, coin: (f32, f32), dim: (f32, f32)) -> Result<Layer> {
        let d = self.vue(coin).0;
        // Déjà adouci : une grande fenêtre se contente d'une image quatre fois plus petite.
        let pas = if dim.0 * dim.1 > 400_000.0 { 4.0 } else { 2.0 };
        let (l, h) = ((dim.0 / pas).ceil().max(1.0) as u32, (dim.1 / pas).ceil().max(1.0) as u32);
        let mut px = Vec::with_capacity((l * h * 4) as usize);
        for y in 0..h {
            for x in 0..l {
                let c = d.voir((x as f32 + 0.5) / l as f32 * dim.0, (y as f32 + 0.5) / h as f32 * dim.1);
                // Un grain d'un ton : sinon un dégradé sombre fait des marches.
                let grain = verre::grain(x as usize, y as usize);
                px.extend(c.map(|v| (v + grain).clamp(0.0, 255.0) as u8));
                px.push(255);
            }
        }
        let c = gfx.layer()?;
        c.paint(l as f32, h as f32, 1.0, |p| p.raw(l, h, &px))?;
        c.stretch()?;
        Ok(c)
    }
    /// Les couleurs d'un verre posé là, `r` en pixels dans la fenêtre dont le coin est `coin`.
    pub fn accorder(&self, coin: (f32, f32), r: Rect, avant: Option<bool>) -> Accord {
        const N: i32 = 16;
        let d = self.vue(coin).0;
        let mut s = [0.0; 3];
        for i in 0..N * N {
            let c = d.voir(r.x + r.w * ((i % N) as f32 + 0.5) / N as f32, r.y + r.h * ((i / N) as f32 + 0.5) / N as f32);
            (0..3).for_each(|n| s[n] += c[n] / (N * N) as f32 / 255.0);
        }
        self.theme.accorder(Color { r: s[2], g: s[1], b: s[0], a: 1.0 }, avant)
    }
    /// La matière d'un îlot. `voile` : 0 sur le bureau, 1 au-dessus d'une fenêtre.
    pub fn matiere(&self, voile: f32, panneau: bool, pal: &Palette) -> Matiere {
        let v = self.v;
        // Tout en bas de la réglette, la barre n'est presque plus qu'un reflet ; le calcul du verre en remet là où le texte en a besoin.
        let mini = |depart: f32| if v < 0.1 { 0.08 + (depart + 0.05 - 0.08) * v * 10.0 } else if v > 0.8 { depart + 0.4 + (0.6 - depart) * (v - 0.8) * 5.0 } else { depart + 0.5 * v };
        let clair = if panneau { 0.66 + 0.26 * v } else { mini(0.30) };
        // Un thème choisi peut être à l'opposé de ce qu'il y a derrière : son bord garde assez de sa couleur pour ne pas paraître flou.
        let net = if self.theme == Theme::Auto { 0.0 } else { 0.7 };
        let mele = |a: f32, b: f32| if self.uni { 1.0 } else { a + (b - a).max(0.0) * voile };
        Matiere { teinte: pal.solid, mini: mele(clair, 0.95), bord: mele((if panneau { 0.3 + 0.5 * v } else { mini(0.3) }).max(net), 0.85), texte: pale(pal), contraste: if pal.dark { LISIBLE } else { LISIBLE + 0.5 }, reflet: if pal.dark { 0.72 } else { 1.0 }, filet: Color::BLACK.alpha(0.0) }
    }
    /// Celle du trait qui reste d'une barre repliée. Dessous, c'est une fenêtre dont on ne sait rien : il est toujours clair, avec un fin
    /// cerne, et se voit sur une page blanche comme sur une page noire.
    pub fn matiere_du_trait(accord: &Accord, appel: Option<Color>) -> Matiere {
        let mut a = Accord { nuit: false, ton: accord.ton };
        let eclaircir = |mut c: Color, jusque: f32| {
            while c.luminance() < jusque {
                c = c.mix(Color::WHITE, 0.08);
            }
            c
        };
        a.ton = eclaircir(a.ton, 0.82);
        let ton = appel.map_or(a.ton, |c| eclaircir(a.teinter(c).ton, 0.80));
        Matiere { teinte: ton, mini: 0.97, bord: 1.0, texte: ton, contraste: 1.0, reflet: 0.0, filet: Color::BLACK.alpha(0.52) }
    }
}
/// Le texte le plus pâle de la barre, tel qu'on le voit.
pub fn pale(pal: &Palette) -> Color {
    pal.solid.mix(pal.dim.alpha(1.0), pal.dim.a)
}

fn cuire(bande: RECT, v: f32, brut: &Mutex<Option<(RECT, Image)>>) -> Cuits {
    let pas = verre::papier::PAS;
    let mut garde = brut.lock().unwrap_or_else(|e| e.into_inner());
    if garde.as_ref().is_none_or(|g| g.0 != bande) {
        let p = papiers()?.into_iter().find(|p| p.ecran.left <= bande.left && p.ecran.right >= bande.right && p.ecran.top <= bande.top && p.ecran.bottom >= bande.bottom)?;
        let bout = |a: i32| (a / pas) as usize;
        *garde = Some((bande, couper(&p.image, (bout(bande.left - p.ecran.left), bout(bande.top - p.ecran.top)), (bout(bande.right - bande.left), bout(bande.bottom - bande.top)))));
    }
    let mut net = garde.as_ref()?.1.clone();
    drop(garde);
    let mut doux = net.clone();
    doux.flouter((5.0 + 34.0 * v) / pas as f32);
    doux.aviver(1.25);
    net.flouter((1.6 + 9.0 * v) / pas as f32);
    net.aviver(1.35);
    let place = rect(bande.left as f32, bande.top as f32, (bande.right - bande.left) as f32, (bande.bottom - bande.top) as f32);
    let c = |i: Image| Couche { image: Arc::new(i), place };
    Some((c(doux), c(net)))
}
/// Les fonds d'écran de la personne ; pour les photos à montrer, un dégradé qui n'est à personne.
pub fn papiers() -> Option<Vec<verre::papier::Papier>> {
    #[cfg(feature = "scenario")]
    if crate::scenario::VITRINE.load(std::sync::atomic::Ordering::Relaxed) {
        return Some(crate::scenario::degrades());
    }
    // Sans l'Explorateur, ce qu'il a dit en dernier : sinon le verre n'aurait plus que sa couleur.
    if crate::interface::tenue() {
        return Some(crate::fond::petits());
    }
    verre::papier::lire().ok()
}
fn couper(i: &Image, de: (usize, usize), dim: (usize, usize)) -> Image {
    let (l, h) = (dim.0.min(i.l - de.0), dim.1.min(i.h - de.1));
    Image { l, h, px: (de.1..de.1 + h).flat_map(|y| i.px[y * i.l + de.0..][..l].iter().copied()).collect() }
}

type Cle = (Forme, (i32, i32), u32, u32);

/// Le bord d'une plaque : il n'est montré que quand elle ne bouge plus.
pub struct Bord {
    pub plaque: Plaque,
    pub voile: f32,
    /// Une fenêtre est dessous.
    pub couvert: bool,
    fait: Option<(Cle, Matiere)>,
    montre: bool,
}

impl Bord {
    pub fn nouveau(gfx: &Rc<Gfx>, g: &Glass) -> Result<Bord> {
        // Posée, elle cache la plaque de Smooth, qui ne se voit que pendant un mouvement.
        let plaque = Plaque::nouvelle(gfx)?;
        g.under(&plaque.racine)?;
        fade(&plaque.racine, None, 0.0, Duration::ZERO, Duration::ZERO)?;
        Ok(Bord { plaque, voile: 0.0, couvert: false, fait: None, montre: false })
    }
    /// Tout sera recalculé, même si rien n'a bougé.
    pub fn oublier(&mut self) {
        self.fait = None;
    }
    /// Le dessin reste, ce qui a servi à le faire est rendu.
    pub fn oublier_les_calculs(&mut self) {
        self.plaque.oublier_les_calculs();
    }
    /// Rien n'est montré : ses images sont rendues.
    pub fn alleger(&mut self) {
        self.oublier();
        self.plaque.alleger();
    }
    /// Plus de bord à cette plaque, jusqu'à ce qu'elle soit calculée de nouveau.
    pub fn effacer(&mut self) -> Result<()> {
        self.fait = None;
        if std::mem::take(&mut self.montre) {
            fade(&self.plaque.racine, None, 0.0, Duration::ZERO, Duration::ZERO)?;
        }
        Ok(())
    }
    /// Se rapproche un peu de la fumée voulue. Vrai s'il en reste.
    pub fn voiler(&mut self, doux: bool) -> bool {
        let but = self.couvert as u8 as f32;
        self.voile = if doux { self.voile + (but - self.voile).clamp(-0.1, 0.1) } else { but };
        (self.voile - but).abs() > 0.001
    }
    /// Ce qu'il faut calculer, s'il y a du neuf.
    pub fn travail(&mut self, r: Rect, rayon: f32, k: f32, serie: u32, matiere: Matiere) -> Option<Travail<'_>> {
        let petit = r.h.min(r.w);
        if petit < 4.0 {
            return None; // pas encore ouvert
        }
        let bord = (petit * 0.34).min(16.0 * k);
        let forme = Forme { l: r.w as u32, h: r.h as u32, rayon: rayon.min(petit / 2.0), bord, force: bord * 2.3 };
        let coin = (r.x as i32, r.y as i32);
        let cle = (forme, coin, serie, (self.voile * 1000.0) as u32);
        // La matière compte aussi : de même taille et au même endroit, une barre rouverte n'a plus la couleur de son trait.
        if self.fait == Some((cle, matiere)) && !self.plaque.a_refaire() {
            return None;
        }
        self.fait = Some((cle, matiere));
        Some(Travail { calcul: &mut self.plaque.calcul, forme, coin: (r.x, r.y), matiere })
    }
    /// Pose ce qui vient d'être calculé.
    pub fn poser(&self, g: &Glass, r: Rect, m: &Matiere) -> Result<()> {
        g.smoke(m.teinte.alpha(self.plaque.calcul.fumee))?;
        self.plaque.place(r.x, r.y)?;
        self.plaque.montrer()
    }
    /// Montre le bord si le verre est arrivé, le cache s'il bouge. Vrai s'il bouge encore.
    pub fn suivre(&mut self, g: &Glass, doux: bool) -> Result<bool> {
        let pose = g.left(Instant::now()).is_zero();
        if pose != self.montre {
            self.montre = pose;
            fade(&self.plaque.racine, None, pose as u8 as f32, if pose && doux { Duration::from_millis(170) } else { Duration::ZERO }, Duration::ZERO)?;
        }
        Ok(!pose)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use verre::optique::{contraste, genant, teinte};
    #[test]
    fn bande_coupee() {
        let mut i = Image::unie(10, 8, [0; 3]);
        (0..80).for_each(|n| i.px[n] = [n as u8, 0, 0, 255]);
        let c = couper(&i, (2, 5), (4, 9));
        assert_eq!((c.l, c.h, c.px[0][0], c.px[11][0]), (4, 3, 52, 75));
    }
    const ORANGE: u32 = 0xff7a45;
    fn de(c: [f32; 3]) -> Color {
        Color { r: c[2] / 255.0, g: c[1] / 255.0, b: c[0] / 255.0, a: 1.0 }
    }
    const FONDS: [[f32; 3]; 9] = [[0.0; 3], [24.0, 16.0, 14.0], [60.0; 3], [128.0; 3], [255.0; 3], [40.0, 200.0, 250.0], [200.0, 90.0, 20.0], [255.0, 0.0, 0.0], [0.0, 0.0, 255.0]];
    /// L'écriture se lit sur n'importe quel fond, clair, sombre ou très coloré, même à moitié d'une autre couleur, avec ou sans fenêtre dessous.
    #[test]
    fn texte_toujours_lisible() {
        for (fond, autre) in FONDS.iter().flat_map(|a| FONDS.iter().map(move |b| (*a, *b))) {
            // Un quart de l'îlot est d'une autre couleur que le reste.
            let voir = |x: f32, _: f32| if x < 2.25 { autre } else { fond };
            let a = Accord::sur(de([0, 1, 2].map(|i| fond[i] * 0.75 + autre[i] * 0.25)), None);
            for a in [a, a.teinter(rgb(0x6fb1ea)), a.teinter(rgb(0xf58a8a)), a.teinter(rgb(0xf2cc60))] {
                let pal = a.palette(rgb(0xff8a5b));
                for (v, voile, panneau) in [0.0, 0.2, 0.5, 1.0].into_iter().flat_map(|v| [(v, 0.0, false), (v, 0.5, false), (v, 1.0, false), (v, 0.0, true)]) {
                    let m = Decor::nouveau(v).matiere(voile, panneau, &pal);
                    let t = verre::bvr(m.teinte);
                    let f = teinte(genant(voir, (0.0, 0.0, 9.0, 9.0), a.nuit), t, verre::bvr(m.texte), m.contraste, m.mini);
                    for c in [fond, autre] {
                        let vu = [0, 1, 2].map(|i| c[i] * (1.0 - f) + t[i] * f);
                        let pire = contraste(vu, verre::bvr(m.texte));
                        assert!(pire >= 4.5, "{fond:?} {autre:?} {a:?} verre {v} voile {voile} : {pire}");
                    }
                }
            }
        }
    }
    /// Quelle que soit la couleur choisie, l'écriture se lit, avec ou sans transparence.
    #[test]
    fn chaque_theme_se_lit() {
        let siens = (0..360).step_by(30).flat_map(|t| [0.0, 0.5, 1.0].into_iter().flat_map(move |s| (0..=10).map(move |l| Theme::Sien(Color::from_hsl(t as f32, s, l as f32 / 10.0)))));
        for theme in [Theme::Clair, Theme::Sombre].into_iter().chain(siens) {
            for fond in FONDS {
                let a = theme.accorder(de(fond), None);
                let pal = a.palette(rgb(0xff8a5b));
                for (v, uni) in [(0.0, false), (0.2, false), (1.0, false), (0.2, true)] {
                    let mut d = Decor::nouveau(v);
                    d.habiller(theme, uni);
                    let m = d.matiere(0.0, false, &pal);
                    let t = verre::bvr(m.teinte);
                    let f = teinte(genant(|_, _| fond, (0.0, 0.0, 9.0, 9.0), a.nuit), t, verre::bvr(m.texte), m.contraste, m.mini);
                    let vu = [0, 1, 2].map(|i| fond[i] * (1.0 - f) + t[i] * f);
                    let pire = contraste(vu, verre::bvr(m.texte));
                    assert!(pire >= 4.5, "{theme:?} sur {fond:?}, verre {v}, uni {uni} : {pire}");
                    assert!(!uni || f == 1.0);
                }
            }
        }
    }
    /// Jamais de boîte sombre : le verre est toujours plus clair que ce qu'il a derrière lui, sauf sur du blanc.
    #[test]
    fn verre_plus_clair_que_le_fond() {
        for f in FONDS {
            let a = Accord::sur(de(f), None);
            assert!(a.ton.luminance() >= de(f).luminance() * 0.98, "{f:?} {a:?}");
            assert!(a.nuit || verre::optique::clarte(f) > 0.02, "{f:?} {a:?}");
            assert!(!a.nuit || verre::optique::clarte(f) < 0.08, "{f:?} {a:?}");
        }
    }
    /// Le trait d'une barre repliée se voit sur n'importe quelle fenêtre : son milieu ou son cerne s'en détache. Avec `TRAIT=<fichier.bmp>`,
    /// il est dessiné sur une page blanche, grise, bleue et noire, puis pendant qu'un programme appelle.
    #[test]
    fn trait_toujours_visible() {
        const PAGES: [[f32; 3]; 6] = [[255.0; 3], [246.0; 3], [128.0; 3], [200.0, 110.0, 40.0], [31.0; 3], [0.0; 3]];
        let (l, h) = (400usize, 40usize);
        let mut planche: Vec<u8> = vec![];
        for (fond, appel) in [[24.0, 16.0, 14.0], [190.0, 110.0, 214.0], [250.0; 3]].into_iter().flat_map(|f| [None, Some(rgb(BLEU)), Some(rgb(ORANGE))].map(|a| (f, a))) {
            let m = Decor::matiere_du_trait(&Accord::sur(de(fond), None), appel);
            for k in [1.0f32, 1.5, 2.0] {
                let (tl, th) = ((132.0 * k) as u32, ((6.0 * k).round() as u32).max(5));
                let bord = th as f32 * 0.34;
                let mut c = verre::Calcul::default();
                let d = Derriere { uni: fond, ..Default::default() };
                verre::eclairer(vec![Travail { calcul: &mut c, forme: Forme { l: tl, h: th, rayon: th as f32 / 2.0, bord, force: bord * 2.3 }, coin: (0.0, 0.0), matiere: m }], &d, &d);
                for page in PAGES {
                    let vu = |x: u32, y: u32| {
                        let p = &c.image()[((y * tl + x) * 4) as usize..][..4];
                        [0, 1, 2].map(|i| p[i] as f32 + page[i] * (1.0 - p[3] as f32 / 255.0))
                    };
                    let (milieu, cerne) = (de(vu(tl / 2, th / 2)), de(vu(tl / 2, 0)));
                    let net = milieu.contrast(de(page)).max(cerne.contrast(de(page)));
                    assert!(net >= 3.0, "{page:?} fond {fond:?} appel {appel:?} : {net}");
                    if k == 1.0 && fond[0] == 190.0 {
                        for y in 0..h {
                            for x in 0..l {
                                let (x, y) = (x as i32 - 134, y as i32 - 24);
                                let p = if (0..tl as i32).contains(&x) && (0..th as i32).contains(&y) { vu(x as u32, y as u32) } else { page };
                                planche.extend(p.map(|v| v as u8).into_iter().chain([255]));
                            }
                        }
                    }
                }
            }
        }
        if let Ok(f) = std::env::var("TRAIT") {
            let mut o = b"BM".to_vec();
            [54 + planche.len() as u32, 0, 54, 40, l as u32, (planche.len() / 4 / l) as u32 as i32 as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0].iter().for_each(|v| o.extend(v.to_le_bytes()));
            o.extend(planche);
            std::fs::write(f, o).unwrap();
        }
    }
}
