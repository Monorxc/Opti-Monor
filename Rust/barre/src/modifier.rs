//! « Modifier la barre » : tant que ce panneau est ouvert, les éléments se glissent d'un îlot à l'autre, d'un écran à l'autre, ou dehors.
use crate::barre::Barre;
use crate::noter;
use crate::langue::{self, t};
use crate::reglages::{Champ, Cote, Genre, Lieu, Reglages};
use crate::surface::Surface;
use smooth_compose::*;
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;

/// La souris a bougé de ça, en unités : on tire, ce n'est plus un clic.
pub const SEUIL: f32 = 6.0;
/// Combien de changements s'annulent.
const HISTOIRE: usize = 40;
const PASTILLE: (f32, f32) = (210.0, 40.0);

/// Un élément que la souris tient.
pub struct Tire {
    genre: Genre,
    /// La barre d'où il vient.
    de: usize,
    /// Pris dans le panneau : le relâcher ailleurs que sur une barre ne retire rien.
    du_panneau: bool,
    depart: POINT,
    avant: Reglages,
    parti: bool,
    vers: Option<(usize, Lieu)>,
    pastille: Option<Pastille>,
}

/// Le nom de l'élément, sous la souris.
pub struct Pastille {
    s: Surface,
    calque: Layer,
    k: f32,
}
impl Pastille {
    pub fn nouvelle(b: &Barre) -> Result<Pastille> {
        let s = Surface::nouvelle(&b.gfx, w!("Barre Opti Monor - élément"), false)?;
        let calque = b.gfx.layer()?;
        s.racine.Children()?.InsertAtTop(&calque.visual)?;
        s.prendre(&[]);
        Ok(Pastille { s, calque, k: b.k })
    }
    /// `g` : un élément de la barre ; sinon, `icone`.
    pub fn peindre(&self, nom: &str, g: Option<Genre>, icone: char, retire: bool, pal: &Palette) -> Result<()> {
        self.calque.paint(PASTILLE.0, PASTILLE.1, self.k, |p| {
            let r = p.area().inset(1.0, 1.0);
            let clair = if pal.dark { smooth_shapes::color::rgb(0x3a3d46) } else { smooth_shapes::color::Color::WHITE };
            p.fill(r, 19.0, clair.alpha(0.96));
            p.stroke(r, 19.0, 1.0, pal.rim);
            let d = rect(8.0, 0.0, 28.0, PASTILLE.1);
            if g.is_none() && !retire {
                p.icon(icone, d, 15.0, pal.text);
            } else {
                peindre_dessin(p, g.filter(|_| !retire), d, 15.0, pal);
            }
            let st = |size, weight, color| TextStyle { size, weight, align: Align::Left, color, wrap: false };
            if retire {
                p.text(nom, rect(40.0, 4.0, PASTILLE.0 - 50.0, 17.0), st(12.0, 600, pal.text));
                p.text(t("Relâcher pour retirer"), rect(40.0, 20.0, PASTILLE.0 - 50.0, 15.0), st(10.5, 450, pal.dim));
            } else {
                p.text(nom, rect(40.0, 0.0, PASTILLE.0 - 50.0, PASTILLE.1), st(12.5, 600, pal.text));
            }
        })
    }
    /// Près de la souris, sans sortir de l'écran où elle est.
    pub fn suivre(&self, x: i32, y: i32) {
        let (l, h) = ((PASTILLE.0 * self.k).ceil() as i32, (PASTILLE.1 * self.k).ceil() as i32);
        let e = crate::barre::infos(unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) }).rcMonitor;
        let (px, py) = place_du_nom((x, y), (l, h), e);
        self.s.placer(px, py, l, h);
        self.s.montrer(true);
    }
}
/// À droite et en dessous de la souris ; de l'autre côté quand l'écran s'arrête là.
fn place_du_nom(p: (i32, i32), dim: (i32, i32), e: RECT) -> (i32, i32) {
    let cote = |p: i32, d: i32, fin: i32| if p + 14 + d <= fin { p + 14 } else { p - 14 - d };
    (cote(p.0, dim.0, e.right).max(e.left), cote(p.1, dim.1, e.bottom).max(e.top))
}
/// Le dessin d'un élément ; rien : une corbeille.
pub fn peindre_dessin(p: &Painter, g: Option<Genre>, r: Rect, taille: f32, pal: &Palette) {
    match g {
        Some(Genre::Demarrer) => crate::dessin::logo(p, r, taille * 0.92, pal.text),
        Some(g) => p.icon(dessin(g), r, taille, pal.text),
        None => p.icon('\u{E74D}', r, taille, pal.text),
    }
}
pub fn dessin(g: Genre) -> char {
    match g {
        Genre::Demarrer => ' ',
        Genre::Recherche => '\u{E721}',
        Genre::Taches => '\u{E7C4}',
        Genre::Bureau => '\u{E7F4}',
        Genre::Mode => '\u{E821}',
        Genre::Programmes => '\u{E71D}',
        Genre::Musique => '\u{EC4F}',
        Genre::Systeme => '\u{E950}',
        Genre::Batteries => '\u{E83F}',
        Genre::Avis => '\u{E70E}',
        Genre::Cles => '\u{E88E}',
        Genre::Micro => '\u{E720}',
        Genre::Langue => '\u{F2B7}',
        Genre::Reseau => '\u{E701}',
        Genre::Son => '\u{E995}',
        Genre::Fenetre => '\u{E737}',
        Genre::Bureaux => '\u{F0E2}',
        Genre::Heure => '\u{E823}',
        Genre::Pilule => '\u{E9E9}',
        Genre::Reste => '\u{E712}',
    }
}

/// Où tomberait un élément lâché à cet endroit. `iles` : les autres éléments, par îlot, avec leurs bords gauche et droit.
pub fn viser(iles: &[Vec<(Genre, f32, f32)>], x: f32, large: f32, k: f32, uni: bool, cotes: bool) -> Option<Lieu> {
    let bords = |i: &[(Genre, f32, f32)]| Some((i.first()?.1, i.last()?.2));
    let loin = |i: &[(Genre, f32, f32)]| bords(i).map_or(f32::MAX, |(g, d)| (g - x).max(x - d).max(0.0));
    let pres = iles.iter().min_by(|a, b| loin(a).total_cmp(&loin(b)));
    if let Some((i, (g, d))) = pres.and_then(|i| Some((i, bords(i)?))).filter(|(i, _)| !cotes || loin(i) <= 60.0 * k) {
        // Près du bout d'un îlot : à côté de lui. Au milieu : dedans.
        let bout = (10.0 * k).min((d - g) * 0.25);
        if uni || (x > g + bout && x < d - bout) {
            let e = i.iter().min_by(|a, b| ((a.1 - x).max(x - a.2)).total_cmp(&(b.1 - x).max(x - b.2)))?;
            return Some(Lieu::Contre(e.0, x > (e.1 + e.2) / 2.0));
        }
        let apres = x > (g + d) / 2.0;
        return Some(Lieu::Pres(if apres { i.last()?.0 } else { i.first()?.0 }, apres));
    }
    Some(Lieu::Cote(if x < large / 3.0 { Cote::Gauche } else if x < large * 2.0 / 3.0 { Cote::Milieu } else { Cote::Droite }))
}

impl Barre {
    pub fn modifiable(&self) -> bool {
        self.c.edition.get()
    }
    /// « Modifier la barre » s'ouvre ou se ferme : de quoi annuler, le temps qu'il est là.
    pub fn changer_d_edition(&self, oui: bool) {
        if self.c.edition.replace(oui) != oui {
            *self.c.histoire.borrow_mut() = vec![];
            *self.c.avenir.borrow_mut() = vec![];
            *self.c.garde.borrow_mut() = oui.then(|| self.reglages.clone());
        }
    }
    /// Retient l'état d'avant, si quelque chose a changé.
    pub fn retenir(&self) {
        let mut garde = self.c.garde.borrow_mut();
        if let Some(g) = garde.as_mut().filter(|g| g.texte() != self.reglages.texte()) {
            let mut h = self.c.histoire.borrow_mut();
            if h.len() == HISTOIRE {
                h.remove(0);
            }
            h.push(std::mem::replace(g, self.reglages.clone()));
            // Un nouveau changement : il n'y a plus rien à refaire.
            self.c.avenir.borrow_mut().clear();
        }
    }
    pub fn annulable(&self) -> bool {
        !self.c.histoire.borrow().is_empty()
    }
    pub fn refaisable(&self) -> bool {
        !self.c.avenir.borrow().is_empty()
    }
    pub fn annuler(&mut self) -> Result<()> {
        self.voyager(true)
    }
    pub fn refaire_le_geste(&mut self) -> Result<()> {
        self.voyager(false)
    }
    /// Un pas en arrière ou en avant : ce qui est là passe de l'autre côté.
    fn voyager(&mut self, arriere: bool) -> Result<()> {
        let (d_ou, vers) = if arriere { (&self.c.histoire, &self.c.avenir) } else { (&self.c.avenir, &self.c.histoire) };
        let Some(h) = d_ou.borrow_mut().pop() else { return Ok(()) };
        vers.borrow_mut().push(self.reglages.clone());
        let mut r = h.pour(self.numero);
        // Rendre ou prendre la place de la barre de Windows ne se fait pas en annulant.
        [Champ::Remplacer, Champ::Explorateur].iter().for_each(|c| r.mettre(*c, self.reglages.de(*c)));
        self.reglages = r;
        *self.c.garde.borrow_mut() = Some(self.reglages.clone());
        self.appliquer(true)?;
        self.lire_avis()
    }

    /// La souris vient d'appuyer sur un élément.
    pub fn prendre(&mut self, genre: Genre, du_panneau: bool) {
        let depart = self.pointeur();
        unsafe { SetCapture(if du_panneau { self.panneau.p.s.saisie } else { self.s.saisie }) };
        *self.c.tire.borrow_mut() = Some(Tire { genre, de: self.numero, du_panneau, depart, avant: self.reglages.clone(), parti: false, vers: None, pastille: None });
    }
    /// L'élément de cette barre qui est là.
    pub fn sous_la_souris(&self) -> Option<Genre> {
        let p = self.pointeur();
        let (x, y) = ((p.x - self.coin.0) as f32, (p.y - self.coin.1) as f32);
        self.ilots.iter().find(|i| i.place.w > 0.0 && self.prise_de(i.place).contains(x, y)).map(|i| i.genre).filter(|g| *g != Genre::Reste)
    }
    /// Où l'élément tomberait sur cette barre. Rien : la souris n'est pas dessus.
    fn lieu(&self, g: Genre, p: POINT, garde: Option<Lieu>) -> Option<Lieu> {
        if self.dort() {
            return None;
        }
        let r = self.place_barre();
        let zone = rect(self.ecran.left as f32, r.y - 36.0 * self.k, (self.ecran.right - self.ecran.left) as f32, r.h + 72.0 * self.k);
        if !zone.contains(p.x as f32, p.y as f32) {
            return None;
        }
        let x = (p.x - self.coin.0) as f32;
        // Sur lui-même : il est bien là.
        let lui = self.ilot(g).place;
        if garde.is_some() && lui.w > 0.0 && x >= lui.x && x <= lui.right() {
            // Au bout de son îlot, il en sort.
            if let (Some(Lieu::Contre(..)), Some(i)) = (garde, self.iles.iter().find(|i| i.genres.len() > 1 && i.genres.contains(&g)).filter(|_| !self.reglages.oui(Champ::Reunis) && !self.collee())) {
                let bout = 7.0 * self.k;
                if x > i.place.right() - bout {
                    return i.genres.iter().rfind(|x| **x != g).map(|v| Lieu::Pres(*v, true));
                }
                if x < i.place.x + bout {
                    return i.genres.iter().find(|x| **x != g).map(|v| Lieu::Pres(*v, false));
                }
            }
            return garde;
        }
        let iles: Vec<Vec<(Genre, f32, f32)>> = self.iles.iter().map(|i| i.genres.iter().filter(|x| **x != g && **x != Genre::Reste).map(|g| (*g, self.ilot(*g).place)).map(|(g, r): (Genre, Rect)| (g, r.x, r.right())).collect::<Vec<_>>()).filter(|i| !i.is_empty()).collect();
        viser(&iles, x, self.dim.0, self.k, self.reglages.oui(Champ::Reunis) || self.collee(), self.reglages.de(Champ::Centre) == 0)
    }
}

/// La souris a bougé avec un élément. Faux s'il n'y en a pas.
pub fn tirer(b: &mut [Barre]) -> Option<Result<()>> {
    let c = b.first()?.c.clone();
    let mut t = c.tire.borrow_mut().take()?;
    let r = suivre(b, &mut t);
    *c.tire.borrow_mut() = Some(t);
    Some(r)
}
fn suivre(b: &mut [Barre], t: &mut Tire) -> Result<()> {
    let Some(source) = b.iter().position(|b| b.numero == t.de) else { return Ok(()) };
    let p = b[source].pointeur();
    if !t.parti {
        if ((p.x - t.depart.x).abs().max((p.y - t.depart.y).abs()) as f32) < SEUIL * b[source].k {
            return Ok(());
        }
        t.parti = true;
        t.vers = (!t.du_panneau).then(|| (t.de, Lieu::Contre(t.genre, false)));
        let pastille = Pastille::nouvelle(&b[source])?;
        pastille.peindre(langue::t(t.genre.nom()), Some(t.genre), ' ', false, &b[source].palette)?;
        t.pastille = Some(pastille);
    }
    let avant = t.vers;
    let vers = b.iter().find_map(|b| Some((b.numero, b.lieu(t.genre, p, avant.filter(|v| v.0 == b.numero).map(|v| v.1))?)));
    if let Some(s) = &t.pastille {
        s.suivre(p.x, p.y);
    }
    if vers == avant {
        return Ok(());
    }
    t.vers = vers;
    if let Some(s) = &t.pastille {
        s.peindre(langue::t(t.genre.nom()), Some(t.genre), ' ', vers.is_none() && !t.du_panneau, &b[source].palette)?;
    }
    let neuf = if vers.is_none() && t.du_panneau { t.avant.clone() } else { t.avant.glisser(t.genre, t.de, vers, b.len()) };
    donner(b, &neuf)
}
/// Chaque barre prend la sienne ; seules celles qui changent bougent.
fn donner(b: &mut [Barre], r: &Reglages) -> Result<()> {
    for b in b {
        let sien = r.pour(b.numero);
        let bouge = sien.ilots != b.reglages.ilots;
        b.reglages = sien;
        if bouge {
            b.bouger()?;
        }
    }
    Ok(())
}
/// La souris lâche l'élément. Sans avoir bougé, c'était un clic : le genre, et s'il venait du panneau.
pub fn lacher(b: &mut [Barre]) -> Option<(usize, Genre, bool, bool)> {
    let c = b.first()?.c.clone();
    let t = c.tire.borrow_mut().take()?;
    let _ = unsafe { ReleaseCapture() };
    if t.parti {
        b[0].retenir();
        if let Err(e) = b[0].reglages.garder() {
            noter(&format!("réglages non gardés : {e}"));
        }
    }
    Some((t.de, t.genre, t.du_panneau, t.parti))
}
/// Le curseur pendant qu'on modifie.
pub fn curseur(b: &Barre, sur_la_barre: bool) -> PCWSTR {
    if b.c.tire.borrow().as_ref().is_some_and(|t| t.parti) || sur_la_barre && b.modifiable() { IDC_SIZEALL } else { IDC_ARROW }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn le_nom_reste_sur_l_ecran() {
        let e = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert_eq!(place_du_nom((-900, 500), (210, 40), e), (-886, 514));
        assert_eq!(place_du_nom((-20, 1060), (210, 40), e), (-244, 1006), "au coin : de l'autre côté de la souris");
        assert_eq!(place_du_nom((-1919, 3), (210, 40), e), (-1905, 17));
    }
    #[test]
    fn viser_un_ilot() {
        use Genre::*;
        // Deux îlots : [Recherche Mode] de 0 à 80, [Heure] de 900 à 1000.
        let i = vec![vec![(Recherche, 0.0, 40.0), (Mode, 40.0, 80.0)], vec![(Heure, 900.0, 1000.0)]];
        let v = |x| viser(&i, x, 1000.0, 1.0, false, true).unwrap();
        assert_eq!([v(2.0), v(15.0), v(35.0), v(45.0), v(65.0), v(78.0)], [Lieu::Pres(Recherche, false), Lieu::Contre(Recherche, false), Lieu::Contre(Recherche, true), Lieu::Contre(Mode, false), Lieu::Contre(Mode, true), Lieu::Pres(Mode, true)]);
        assert_eq!([v(200.0), v(500.0), v(700.0), v(870.0)], [Lieu::Cote(Cote::Gauche), Lieu::Cote(Cote::Milieu), Lieu::Cote(Cote::Droite), Lieu::Pres(Heure, false)]);
        assert_eq!(viser(&i, 500.0, 1000.0, 1.0, false, false), Some(Lieu::Pres(Heure, false)), "tout d'un côté : au bout du plus proche");
        assert_eq!(viser(&i, 78.0, 1000.0, 1.0, true, true), Some(Lieu::Contre(Mode, true)), "réunis : toujours dedans");
        assert_eq!(viser(&[], 500.0, 1000.0, 1.0, false, true), Some(Lieu::Cote(Cote::Milieu)));
    }
}
