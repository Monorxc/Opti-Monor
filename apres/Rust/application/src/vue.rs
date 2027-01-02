//! Ce qui montre un dessin à l'écran : des plaques de verre, un calque de texte, des boutons qui s'enfoncent, une pastille qui glisse.
use crate::couleurs::Theme;
use crate::elements::*;
pub use crate::glace::Verre;
use crate::glace::{self, Carreau, Vernis};
use smooth_compose::glass::{fade, go, scale, span, ui_color};
use smooth_compose::*;
use smooth_motion::{Motion, Spring};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::Duration;
use verre::optique::Forme;
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// Une forme arrondie d'une seule couleur, qui se déplace toute seule.
pub struct Pastille {
    pub v: ShapeVisual,
    g: CompositionRoundedRectangleGeometry,
    fond: CompositionColorBrush,
    bord: CompositionColorBrush,
    trait_: f32,
    ou: Option<Rect>,
}
impl Pastille {
    pub fn nouvelle(c: &Compositor, trait_: f32) -> Result<Pastille> {
        let (v, g) = (c.CreateShapeVisual()?, c.CreateRoundedRectangleGeometry()?);
        let s = c.CreateSpriteShapeWithGeometry(&g)?;
        let (fond, bord) = (c.CreateColorBrush()?, c.CreateColorBrush()?);
        s.SetFillBrush(&fond)?;
        if trait_ > 0.0 {
            s.SetStrokeBrush(&bord)?;
            s.SetStrokeThickness(trait_)?;
        }
        v.Shapes()?.Append(&s)?;
        v.SetOpacity(0.0)?;
        Ok(Pastille { v, g, fond, bord, trait_, ou: None })
    }
    pub fn couleurs(&self, fond: Color, bord: Color, temps: Duration) -> Result<()> {
        for (p, c) in [(&self.fond, fond), (&self.bord, bord)] {
            if temps.is_zero() {
                p.SetColor(ui_color(c))?;
                continue;
            }
            let a = p.Compositor()?.CreateColorKeyFrameAnimation()?;
            a.InsertKeyFrame(1.0, ui_color(c))?;
            a.SetDuration(span(temps))?;
            p.StartAnimation(h!("Color"), &a)?;
        }
        Ok(())
    }
    /// En pixels. Avec un ressort, elle glisse depuis l'endroit où elle est.
    pub fn poser(&mut self, r: Rect, rayon: f32, ressort: Option<Spring>) -> Result<()> {
        let ressort = ressort.filter(|_| self.ou.is_some());
        self.ou = Some(r);
        let e = self.trait_;
        self.v.SetSize(Vector2 { X: r.w + 1.0, Y: r.h + 1.0 })?;
        self.g.SetSize(Vector2 { X: (r.w - e).max(1.0), Y: (r.h - e).max(1.0) })?;
        self.g.SetOffset(Vector2 { X: e / 2.0, Y: e / 2.0 })?;
        let q = (rayon - e / 2.0).max(0.0);
        self.g.SetCornerRadius(Vector2 { X: q, Y: q })?;
        go(&self.v, h!("Offset.X"), None, r.x, ressort, Duration::ZERO)?;
        go(&self.v, h!("Offset.Y"), None, r.y, ressort, Duration::ZERO)
    }
    pub fn montrer(&self, oui: bool, temps: Duration) -> Result<()> {
        fade(&self.v, None, if oui { 1.0 } else { 0.0 }, temps, Duration::ZERO)
    }
}

struct Interrupteur {
    piste: Pastille,
    bouton: Pastille,
    vu: Bascule,
}
impl Interrupteur {
    fn poser(&mut self, b: &Bascule, k: f32, t: &Theme, anime: Option<Spring>) -> Result<()> {
        let temps = if anime.is_some() { Duration::from_millis(160) } else { Duration::ZERO };
        let f = if b.actif { 1.0 } else { 0.45 };
        let r = b.r.scale(k);
        self.piste.poser(r, r.h / 2.0, None)?;
        let fond = if b.oui { b.accent } else { t.survol_fort };
        self.piste.couleurs(fond.alpha(fond.a * f), fond.alpha(0.0), temps)?;
        let d = r.h - 6.0 * k;
        let marge = (r.h - d) / 2.0;
        let x = if b.partiel { r.cx() - d / 2.0 } else if b.oui { r.right() - marge - d } else { r.x + marge };
        self.bouton.poser(rect(x, r.y + marge, d, d), d / 2.0, anime)?;
        self.bouton.couleurs(Color::WHITE.alpha(if b.actif { 1.0 } else { 0.55 }), Color::WHITE.alpha(0.0), temps)?;
        self.vu = b.clone();
        self.piste.montrer(true, Duration::ZERO)?;
        self.bouton.montrer(true, Duration::ZERO)
    }
}

pub struct Vue {
    gfx: Rc<Gfx>,
    pub racine: ContainerVisual,
    pub contenu: ContainerVisual,
    decoupe: InsetClip,
    fonds: ContainerVisual,
    plaques: Vec<Carreau>,
    /// Pour une vue qui passe au-dessus d'une autre : de quoi flouter ce qui est dessous.
    flou: Option<CompositionBrush>,
    pastille: Pastille,
    survol: Pastille,
    focus: Pastille,
    repere: Pastille,
    /// Autour du rectangle d'une carte sous la souris : par-dessus, puisqu'il est plein.
    cerne: Pastille,
    /// Le texte de la page, en bandes empilées : une très longue liste ne tiendrait pas dans une seule image. Vrai : peinte.
    bandes: Vec<(Layer, bool)>,
    textes: ContainerVisual,
    dessus: ContainerVisual,
    /// Faits seulement quand ils approchent de ce qui se voit.
    groupes: Vec<(Option<Layer>, bool)>,
    interrupteurs: Vec<Option<Interrupteur>>,
    pub dessin: Dessin,
    /// Coin de la vue dans la fenêtre, et sa taille, en pixels.
    pub place: Rect,
    /// Le coin de la vue qui la porte, quand ce n'est pas la fenêtre.
    pub origine: (f32, f32),
    /// Ce qui a défilé, en pixels.
    pub defile: f32,
    pub k: f32,
    peint: Option<(f32, Theme)>,
    pub visible: bool,
}

const VITE: Duration = Duration::from_millis(90);
/// La hauteur d'une bande de texte, en pixels.
const BANDE: f32 = 1536.0;
/// Au-delà, le bord d'une carte n'est peint qu'en haut et en bas ; le milieu s'étire.
const HAUTE: f32 = 1400.0;

impl Vue {
    /// `flou` : cette vue passe au-dessus d'une autre, et la voit à travers elle.
    pub fn nouvelle(gfx: &Rc<Gfx>, flou: bool) -> Result<Vue> {
        let c = &gfx.compositor;
        let (racine, contenu, fonds, dessus) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let decoupe = c.CreateInsetClip()?;
        let textes = c.CreateContainerVisual()?;
        let (pastille, survol, focus, repere, cerne) = (Pastille::nouvelle(c, 0.0)?, Pastille::nouvelle(c, 0.0)?, Pastille::nouvelle(c, 2.0)?, Pastille::nouvelle(c, 2.0)?, Pastille::nouvelle(c, 2.0)?);
        let flou = if flou { Some(Self::flou(c)?) } else { None };
        for v in [&fonds.cast::<Visual>()?, &pastille.v.cast()?, &survol.v.cast()?, &textes.cast()?, &dessus.cast()?, &cerne.v.cast()?, &repere.v.cast()?, &focus.v.cast()?] {
            contenu.Children()?.InsertAtTop(v)?;
        }
        racine.Children()?.InsertAtTop(&contenu)?;
        Ok(Vue { gfx: gfx.clone(), racine, contenu, decoupe, fonds, plaques: vec![], flou, pastille, survol, focus, repere, cerne, bandes: vec![], textes, dessus, groupes: vec![], interrupteurs: vec![], dessin: Dessin::default(), place: Rect::default(), origine: (0.0, 0.0), defile: 0.0, k: 1.0, peint: None, visible: true })
    }
    /// Flouter ce que l'application montre dessous. Cela ne dépend pas des effets de transparence de Windows.
    fn flou(c: &Compositor) -> Result<CompositionBrush> {
        let source = CompositionEffectSourceParameter::Create(h!("dessous"))?;
        let usine = c.CreateEffectFactory(&effect::Effect::blur(effect::Effect::saturation(source.cast()?, 1.6).cast()?, 26.0))?;
        let p = usine.CreateBrush()?;
        p.SetSourceParameter(h!("dessous"), &c.CreateBackdropBrush()?)?;
        p.cast()
    }
    pub fn situer(&mut self, place: Rect, decouper: bool) -> Result<()> {
        self.place = place;
        self.racine.SetOffset(Vector3 { X: place.x - self.origine.0, Y: place.y - self.origine.1, Z: 0.0 })?;
        self.racine.SetSize(Vector2 { X: place.w, Y: place.h })?;
        if decouper {
            self.racine.SetClip(&self.decoupe)?;
        }
        Ok(())
    }
    pub fn montrer(&mut self, oui: bool) -> Result<()> {
        self.visible = oui;
        self.racine.SetIsVisible(oui)
    }

    /// La même vue, peinte d'un seul coup et sans le verre : pour la petite image de la fenêtre endormie. En unités de la fenêtre.
    pub fn esquisser(&self, p: &mut Painter, t: &Theme) {
        if !self.visible {
            return;
        }
        let (k, d) = (self.k, &self.dessin);
        let ici = rect(self.place.x / k, self.place.y / k, self.place.w / k, self.place.h / k);
        p.clip(ici);
        p.inner(rect(ici.x, ici.y - self.defile / k, d.taille.0, d.taille.1), |p| {
            for x in &d.panneaux {
                let c = match (x.genre, t.sombre) {
                    (Genre::Volet, _) => t.flottant,
                    (_, true) => Color::WHITE.alpha(0.07),
                    _ => Color::WHITE.alpha(0.5),
                };
                p.fill(x.r, x.rayon, c);
            }
            if let Some((r, q)) = d.pastille {
                p.fill(r, q, t.pastille);
            }
            d.cmds.iter().for_each(|c| c.peindre(p));
            d.groupes.iter().flat_map(|g| &g.1).for_each(|c| c.peindre(p));
            for b in &d.bascules {
                let (rond, x) = (b.r.h / 2.0, if b.oui { b.r.right() } else { b.r.x });
                p.fill(b.r, rond, if b.oui { b.accent } else { t.survol_fort });
                p.circle(if b.partiel { b.r.cx() } else if b.oui { x - rond } else { x + rond }, b.r.y + rond, rond - 3.0, Color::WHITE);
            }
        });
        p.unclip();
    }
    /// Rend toutes ses images. Ce qu'elle montre reste connu, et le prochain `poser` les refait.
    pub fn endormir(&mut self) -> Result<()> {
        self.textes.Children()?.RemoveAll()?;
        self.dessus.Children()?.RemoveAll()?;
        self.fonds.Children()?.RemoveAll()?;
        (self.bandes, self.groupes, self.interrupteurs, self.plaques, self.peint) = (vec![], vec![], vec![], vec![], None);
        Ok(())
    }
    /// Prend un nouveau dessin : seul ce qui a changé est repeint.
    pub fn poser(&mut self, d: Dessin, k: f32, t: &Theme, m: &Motion) -> Result<()> {
        let neuf = self.peint != Some((k, *t)) || self.bandes.iter().any(|b| b.1 && b.0.stale());
        (self.k, self.peint) = (k, Some((k, *t)));
        let taille = |v: f32| (v * k).ceil();
        let haut = taille(d.taille.1).max(1.0);
        let nombre = (haut / BANDE).ceil().max(1.0) as usize;
        let large = d.taille.0 != self.dessin.taille.0;
        let avant = self.bandes.len();
        for b in self.bandes.drain(nombre.min(avant)..) {
            self.textes.Children()?.Remove(&b.0.visual)?;
        }
        while self.bandes.len() < nombre {
            let c = self.gfx.layer()?;
            self.textes.Children()?.InsertAtTop(&c.visual)?;
            self.bandes.push((c, false));
        }
        if neuf || large || d.taille != self.dessin.taille || d.cmds != self.dessin.cmds {
            // Une bande dont rien n'a changé reste telle quelle.
            let hauteur = |total: f32, i: usize| (taille(total) - i as f32 * BANDE).min(BANDE);
            for (i, b) in self.bandes.iter_mut().enumerate() {
                let (y0, y1) = (i as f32 * BANDE / k, (i + 1) as f32 * BANDE / k);
                let ici = |c: &&Cmd| {
                    let (a, b) = c.etendue();
                    b >= y0 && a <= y1
                };
                if neuf || large || hauteur(d.taille.1, i) != hauteur(self.dessin.taille.1, i) || !d.cmds.iter().filter(ici).eq(self.dessin.cmds.iter().filter(ici)) {
                    b.1 = false;
                }
            }
        }
        // Les boutons : un calque chacun.
        for c in self.groupes.drain(d.groupes.len().min(self.groupes.len())..) {
            if let Some(c) = c.0 {
                self.dessus.Children()?.Remove(&c.visual)?;
            }
        }
        self.groupes.resize_with(d.groupes.len(), || (None, false));
        for (i, g) in self.groupes.iter_mut().enumerate() {
            if neuf || self.dessin.groupes.get(i) != Some(&d.groupes[i]) {
                g.1 = false;
            }
        }
        for i in self.interrupteurs.drain(d.bascules.len().min(self.interrupteurs.len())..).flatten() {
            self.dessus.Children()?.Remove(&i.piste.v)?;
            self.dessus.Children()?.Remove(&i.bouton.v)?;
        }
        self.interrupteurs.resize_with(d.bascules.len(), || None);
        match d.pastille {
            Some((r, q)) => {
                let glisse = !neuf && self.dessin.pastille.is_some_and(|p| p.0.x == r.x && p.0.w == r.w);
                self.pastille.couleurs(t.pastille, t.pastille.alpha(0.0), Duration::ZERO)?;
                self.pastille.poser(r.scale(k), q * k, if glisse { m.follow() } else { None })?;
                self.pastille.montrer(true, Duration::ZERO)?;
            }
            None => self.pastille.montrer(false, Duration::ZERO)?,
        }
        self.survol.couleurs(t.survol, t.survol.alpha(0.0), Duration::ZERO)?;
        self.focus.couleurs(t.texte.alpha(0.0), t.texte, Duration::ZERO)?;
        self.cerne.couleurs(t.texte.alpha(if t.sombre { 0.10 } else { 0.05 }), t.texte, Duration::ZERO)?;
        while self.plaques.len() < d.panneaux.len() {
            let p = Carreau::nouveau(&self.gfx, self.flou.as_ref())?;
            self.fonds.Children()?.InsertAtTop(&p.plaque.racine)?;
            self.plaques.push(p);
        }
        for p in self.plaques.drain(d.panneaux.len()..) {
            self.fonds.Children()?.Remove(&p.plaque.racine)?;
        }
        self.contenu.SetSize(Vector2 { X: taille(d.taille.0), Y: taille(d.taille.1) })?;
        self.dessin = d;
        self.peindre(Some((t, m, neuf)))
    }
    /// Peint ce qui se voit, et un peu autour. `refait` : le dessin vient de changer ; sinon la page a seulement défilé.
    fn peindre(&mut self, refait: Option<(&Theme, &Motion, bool)>) -> Result<()> {
        if refait.is_none() && self.peint.is_none() {
            return Ok(()); // en veille : elle n'a plus d'images, et le prochain `poser` peindra tout
        }
        let k = self.k;
        let (haut, bas) = (self.defile - self.place.h.max(200.0), self.defile + 2.0 * self.place.h.max(200.0));
        let vu = |y: f32, b: f32| b * k >= haut && y * k <= bas;
        let (large, total) = (self.dessin.taille.0, (self.dessin.taille.1 * k).ceil().max(1.0));
        for (i, (c, fait)) in self.bandes.iter_mut().enumerate() {
            let y = i as f32 * BANDE;
            let h = (total - y).min(BANDE);
            if *fait {
                continue;
            }
            if !vu(y / k, (y + h) / k) {
                c.visual.SetIsVisible(false)?; // ce qu'elle montrait ne vaut plus
                continue;
            }
            let cmds = &self.dessin.cmds;
            c.paint(large, h / k, k, |p| p.inner(rect(0.0, -y / k, large, (y + h) / k), |p| cmds.iter().for_each(|c| c.peindre(p))))?;
            c.visual.SetOffset(Vector3 { X: 0.0, Y: y, Z: 0.0 })?;
            c.visual.SetIsVisible(true)?;
            *fait = true;
        }
        for (i, (r, cmds)) in self.dessin.groupes.iter().enumerate() {
            let Some((c, fait)) = self.groupes.get_mut(i) else { break };
            if *fait {
                continue;
            }
            if !vu(r.y, r.bottom()) {
                if let Some(c) = c {
                    c.visual.SetIsVisible(false)?;
                }
                continue;
            }
            if c.is_none() {
                let n = self.gfx.layer()?;
                self.dessus.Children()?.InsertAtTop(&n.visual)?;
                *c = Some(n);
            }
            let Some(c) = c else { continue };
            // Posé sur un pixel entier : sinon le texte bave.
            let (x, y) = ((r.x * k).floor(), (r.y * k).floor());
            let (dx, dy) = (r.x - x / k, r.y - y / k);
            c.paint(r.w + dx + 1.0 / k, r.h + dy + 1.0 / k, k, |p| p.inner(rect(-x / k, -y / k, r.right(), r.bottom()), |p| cmds.iter().for_each(|c| c.peindre(p))))?;
            c.visual.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
            c.visual.SetCenterPoint(Vector3 { X: r.w * k / 2.0, Y: r.h * k / 2.0, Z: 0.0 })?;
            scale(&c.visual, None, 1.0, None, Duration::ZERO)?;
            c.visual.SetIsVisible(true)?;
            *fait = true;
        }
        let Some(t) = refait.map(|r| *r.0).or(self.peint.map(|p| p.1)) else { return Ok(()) };
        let neuf = refait.is_some_and(|r| r.2);
        for (i, b) in self.dessin.bascules.iter().enumerate() {
            let Some(x) = self.interrupteurs.get_mut(i) else { break };
            if !vu(b.r.y, b.r.bottom()) {
                if let Some(x) = x.as_mut().filter(|x| neuf || x.vu != *b) {
                    x.piste.montrer(false, Duration::ZERO)?;
                    x.bouton.montrer(false, Duration::ZERO)?;
                    x.vu = Bascule::default();
                }
                continue;
            }
            if x.is_none() {
                let c = &self.gfx.compositor;
                let n = Interrupteur { piste: Pastille::nouvelle(c, 0.0)?, bouton: Pastille::nouvelle(c, 0.0)?, vu: Bascule::default() };
                self.dessus.Children()?.InsertAtTop(&n.piste.v)?;
                self.dessus.Children()?.InsertAtTop(&n.bouton.v)?;
                *x = Some(n);
            }
            let Some(x) = x else { continue };
            if neuf || x.vu != *b {
                let glisse = !neuf && x.vu.r == b.r && (x.vu.oui, x.vu.partiel) != (b.oui, b.partiel);
                x.poser(b, k, &t, refait.filter(|_| glisse).and_then(|r| r.1.feedback()))?;
            }
        }
        Ok(())
    }

    /// Refait la lumière dans les plaques visibles.
    pub fn eclairer(&mut self, v: &Verre, t: &Theme) -> Result<()> {
        let k = self.k;
        let mut travaux = vec![];
        for (p, d) in self.plaques.iter_mut().zip(&self.dessin.panneaux) {
            let r = d.r.scale(k);
            let (x, y, l, h) = (r.x.round(), r.y.round(), r.w.round().max(2.0), r.h.round().max(2.0));
            p.situer(x, y, l, h, d.rayon * k, &self.racine, &self.contenu, v)?;
            // Une très longue liste : le bord peint suit ce qui se voit, son milieu s'étire.
            let peint = h.min(HAUTE);
            let coin = if h > HAUTE { (self.place.h / 2.0 - glace::PLI * HAUTE).clamp((y - self.defile).min(y - self.defile + h - HAUTE), y - self.defile + h - HAUTE) } else { y - self.defile };
            p.etirer(l, peint, h)?;
            if d.genre == Genre::Carte && (y - self.defile > self.place.h + 80.0 || y + h - self.defile < -80.0) {
                continue;
            }
            // Une ombre plus large que sa plaque se replie sur elle-même : les petites ont la leur.
            let ombre = match d.genre {
                Genre::Menu => None,
                Genre::Carte => Some(if h < 50.0 * k { &v.ombre_bouton } else { &v.ombre }),
                Genre::Volet => Some(if h < 70.0 * k { &v.ombre_bulle } else { &v.ombre_volet }),
            };
            p.plaque.ombrer(ombre, l, h)?;
            let (bord, force) = match d.genre {
                Genre::Carte => (18.0, 30.0),
                Genre::Menu => (16.0, 34.0),
                Genre::Volet => (0.0, 0.0),
            };
            let forme = Forme { l: l as u32, h: peint as u32, rayon: d.rayon * k, bord: bord * k, force: force * k };
            travaux.extend(p.a_faire((forme, (self.place.x + x, self.place.y + coin), v.serie, Vernis::nouveau(d.genre, t, v.v))));
        }
        glace::eclairer(travaux, &v.net)
    }

    /// Le point de la fenêtre, dans les unités de la page.
    pub fn dedans(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        (self.visible && self.place.contains(x, y)).then(|| ((x - self.place.x) / self.k, (y - self.place.y + self.defile) / self.k))
    }
    pub fn viser(&self, x: f32, y: f32) -> Option<usize> {
        let (x, y) = self.dedans(x, y)?;
        self.dessin.zones.iter().rposition(|z| z.r.contains(x, y))
    }
    pub fn survoler(&mut self, n: Option<usize>) -> Result<()> {
        let z = n.and_then(|n| self.dessin.zones.get(n));
        // Sur une carte, la réponse est tout de suite là : la souris y passe vite.
        match z.filter(|z| z.role == Role::Case) {
            Some(z) => {
                self.cerne.poser(z.r.inset(1.0, 1.0).scale(self.k), (z.rayon - 1.0).max(0.0) * self.k, None)?;
                self.cerne.montrer(true, Duration::ZERO)?;
            }
            None => self.cerne.montrer(false, Duration::ZERO)?,
        }
        match z.filter(|z| z.survol && z.actif) {
            Some(z) => {
                self.survol.poser(z.r.scale(self.k), z.rayon * self.k, None)?;
                self.survol.montrer(true, VITE)
            }
            None => self.survol.montrer(false, VITE),
        }
    }
    pub fn encadrer(&mut self, n: Option<usize>) -> Result<()> {
        match n.and_then(|n| self.dessin.zones.get(n)) {
            Some(z) => {
                let r = z.r.inset(-3.0, -3.0).scale(self.k);
                self.focus.poser(r, (z.rayon + 3.0) * self.k, None)?;
                self.focus.montrer(true, Duration::ZERO)
            }
            None => self.focus.montrer(false, Duration::ZERO),
        }
    }
    /// Un cadre autour d'une ligne trouvée par la recherche, qui s'efface tout seul.
    pub fn reperer(&mut self, r: Rect, t: &Theme) -> Result<()> {
        self.repere.couleurs(t.accent.alpha(0.10), t.accent, Duration::ZERO)?;
        self.repere.poser(r.scale(self.k), 11.0 * self.k, None)?;
        fade(&self.repere.v, Some(1.0), 0.0, Duration::from_millis(900), Duration::from_millis(1500))
    }
    pub fn enfoncer(&self, n: usize, oui: bool, m: &Motion) -> Result<()> {
        let Some(g) = self.dessin.zones.get(n).and_then(|z| z.groupe).and_then(|g| self.groupes.get(g)).and_then(|g| g.0.as_ref()) else { return Ok(()) };
        scale(&g.visual, None, if oui && !m.reduced { 0.97 } else { 1.0 }, m.feedback(), Duration::ZERO)
    }
    pub fn defiler(&mut self, y: f32, ressort: Option<Spring>) -> Result<()> {
        self.defile = y;
        self.peindre(None)?;
        go(&self.contenu, h!("Offset.Y"), None, -y.round(), ressort, Duration::ZERO)
    }
    /// L'arrivée d'une page : elle monte un peu en apparaissant.
    pub fn entrer(&self, m: &Motion) -> Result<()> {
        if m.reduced {
            return fade(&self.racine, None, 1.0, Duration::ZERO, Duration::ZERO);
        }
        let c = &self.gfx.compositor;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, self.place.y + 8.0 * self.k)?;
        a.InsertKeyFrameWithEasingFunction(1.0, self.place.y, &glass::ease(c)?)?;
        a.SetDuration(span(Duration::from_millis(220)))?;
        self.racine.StartAnimation(h!("Offset.Y"), &a)?;
        fade(&self.racine, Some(0.0), 1.0, Duration::from_millis(180), Duration::ZERO)
    }
    /// Un petit panneau s'ouvre depuis son bouton.
    pub fn eclore(&mut self, depuis: (f32, f32), m: &Motion) -> Result<()> {
        self.montrer(true)?;
        self.racine.SetCenterPoint(Vector3 { X: depuis.0, Y: depuis.1, Z: 0.0 })?;
        if m.reduced {
            return fade(&self.racine, None, 1.0, Duration::ZERO, Duration::ZERO);
        }
        glass::zoom(&self.racine, Some(0.95), 1.0, Duration::from_millis(170))?;
        fade(&self.racine, Some(0.0), 1.0, Duration::from_millis(120), Duration::ZERO)
    }
    pub fn rect_ecran(&self, r: Rect) -> RECT {
        let r = r.scale(self.k).offset(self.place.x, self.place.y - self.defile);
        RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 }
    }
}
