//! La liste des notifications récentes, derrière la cloche et Windows + N.
//! Ce sont celles que Windows garde encore, lues au moment d'ouvrir ; « Tout effacer » les retire d'ici, sans toucher à sa base.
use crate::barre::{en_rect, Barre};
use crate::jeu::{a_clique, donner_le_clavier};
use crate::langue::t;
use crate::notifications::{calme, ecart, eclairer, inscrire, place_des_cartes, teint, tuile, Etat, Mise, Teint, Zone, LARGE};
use crate::panneau::{entre, style, Leger};
use crate::reglages::Champ;
use crate::surface::{Plaquette, MARGE};
use smooth_compose::painter::Shared;
use smooth_compose::*;
use smooth_shapes::{rect, Rect};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TETE: f32 = 50.0;
const PIED: f32 = 10.0;
const JOUR: f32 = 6.0;
const VIDE: f32 = 76.0;
const MOT: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sur {
    Note(i64, bool),
    Effacer,
}
pub struct Centre {
    pub p: Plaquette,
    chez: HWND,
    mises: Vec<(i64, f32, Mise)>,
    /// Hauteur de toute la liste, et ce qui en est caché au-dessus.
    long: f32,
    cache: f32,
    dim: (f32, f32),
    sur: Option<Sur>,
    /// Choisie au clavier.
    choisie: Option<usize>,
    calme: bool,
    active: bool,
    /// La fenêtre qui a le clavier.
    devant: isize,
    teint: Teint,
    /// Du bord de l'écran à la plaque.
    ecart: f32,
}
impl Centre {
    fn tete(&self) -> f32 {
        TETE + if self.calme { MOT } else { 0.0 }
    }
    fn effacer(&self, sh: &Shared) -> Rect {
        let l = sh.measure(t("Tout effacer"), 12.5, 600, None).0 + 24.0;
        rect(LARGE - l - 10.0, 11.0, l, 28.0)
    }
    /// La place d'une note dans la plaque.
    fn note(&self, y: f32, h: f32) -> Rect {
        rect(8.0, self.tete() + y - self.cache, LARGE - 16.0, h)
    }
}

impl Etat {
    pub fn basculer(&mut self, ici: HWND) -> Result<()> {
        if self.centre.as_ref().is_some_and(|c| c.p.ouverte) {
            return self.fermer_le_centre();
        }
        // Le clic sur la cloche vient de la fermer.
        if self.fermee.take().is_some_and(|t| t.elapsed() < Duration::from_millis(350)) {
            return Ok(());
        }
        self.fermer_les_cartes()?;
        crate::avec(ici, |b| -> Result<()> {
            b.fermer_panneau()?;
            b.fermer_apercu()?;
            b.fermer_recherche()
        });
        let calme = calme();
        crate::avec(ici, |b| self.placer_le_centre(b, calme)).unwrap_or(Ok(()))?;
        self.lire(true);
        let Some(c) = &mut self.centre else { return Ok(()) };
        // Demandée par la personne : elle a le clavier, pour Échap et les flèches.
        c.active = donner_le_clavier(c.p.s.saisie);
        let _ = unsafe { SetFocus(Some(c.p.s.saisie)) };
        c.devant = unsafe { GetForegroundWindow() }.0 as isize;
        self.ecouter_echap(true);
        a_clique();
        self.regarder_bientot(150);
        self.eclairer_bientot();
        Ok(())
    }
    fn placer_le_centre(&mut self, b: &mut Barre, calme: bool) -> Result<()> {
        let Some(st) = b.style.clone_leger() else { return Ok(()) };
        let k = b.k;
        let place = place_des_cartes(b);
        let mut c = match self.centre.take().filter(|c| c.chez == b.s.f) {
            Some(c) => c,
            None => {
                let p = Plaquette::nouvelle(&b.gfx, w!("Barre Opti Monor - liste des notifications"), true)?;
                inscrire(&p.s, true);
                Centre { p, chez: b.s.f, mises: vec![], long: 0.0, cache: 0.0, dim: (LARGE, TETE), sur: None, choisie: None, calme, active: false, devant: 0, teint: teint(b), ecart: 0.0 }
            }
        };
        let recolore = c.teint.1 != b.palette;
        (c.calme, c.teint) = (calme, teint(b));
        // Ouverte, elle se pousse si la barre revient dessous, et ne redescend pas.
        c.ecart = if c.p.ouverte { c.ecart.max(ecart(b)) } else { ecart(b) };
        let mut y = 0.0;
        c.mises = self
            .liste
            .iter()
            .map(|n| {
                let m = Mise::de(n, &b.gfx.shared, LARGE - 16.0, true);
                let ici = y;
                y += m.h + JOUR;
                (n.numero, ici, m)
            })
            .collect();
        c.long = if c.mises.is_empty() { VIDE } else { y - JOUR };
        let au_plus = ((place.h - c.ecart) / k - MARGE).min(en_rect(b.ecran).h / k * 0.75);
        c.dim = (LARGE, (c.tete() + c.long + PIED).min(au_plus).round());
        c.cache = entre(c.cache, 0.0, (c.tete() + c.long + PIED - c.dim.1).max(0.0));
        c.choisie = c.choisie.filter(|_| !c.mises.is_empty()).map(|n| n.min(c.mises.len() - 1));
        c.p.poser(place, &b.gfx, &b.decor, &st, &b.palette)?;
        if recolore {
            c.p.tapisser(&b.gfx, &b.decor, &st, &b.palette)?;
        }
        let haut = b.reglages.oui(Champ::Haut);
        let (l, h, marge) = ((c.dim.0 * k).round(), (c.dim.1 * k).round(), (MARGE * k).round());
        let but = rect(marge, if haut { c.ecart } else { place.h - c.ecart - h }, l, h);
        let depart = rect(but.x, if haut { but.y } else { but.bottom() - 60.0 * k }, l, 60.0 * k);
        c.p.aller(depart, Shape { rect: but, radius: 20.0 * k }, (0.5, if haut { 0.0 } else { 1.0 }), &b.mouvement)?;
        self.centre = Some(c);
        self.peindre_le_centre(b)
    }
    /// La liste vient de changer.
    pub fn refaire_le_centre(&mut self) -> Result<()> {
        let Some(c) = self.centre.as_ref().filter(|c| c.p.ouverte) else { return Ok(()) };
        let (chez, calme) = (c.chez, c.calme);
        crate::avec(chez, |b| self.placer_le_centre(b, calme)).unwrap_or(Ok(()))?;
        self.eclairer_bientot();
        Ok(())
    }
    pub fn repeindre_le_centre(&mut self) -> Result<()> {
        let Some((f, avant)) = self.centre.as_ref().filter(|c| c.p.ouverte).map(|c| (c.chez, (c.teint, c.ecart))) else { return Ok(()) };
        if crate::avec(f, |b| b.cachee).unwrap_or(false) {
            return self.fermer_le_centre();
        }
        if crate::avec(f, |b| teint(b) != avant.0 || ecart(b) > avant.1).unwrap_or(false) {
            return self.refaire_le_centre();
        }
        crate::avec(f, |b| self.peindre_le_centre(b)).unwrap_or(Ok(()))
    }
    fn peindre_le_centre(&self, b: &Barre) -> Result<()> {
        let Some(c) = &self.centre else { return Ok(()) };
        let pal = &b.palette;
        for n in &self.liste {
            b.c.icone(&n.cle, &n.chemin);
        }
        c.p.calque.paint(c.dim.0, c.dim.1, b.k, |p| {
            p.text(t("Notifications"), rect(20.0, 14.0, 200.0, 22.0), style(15.0, 700, pal.text, Align::Left));
            if !c.mises.is_empty() {
                let r = c.effacer(&b.gfx.shared);
                p.fill(r, 9.0, tuile(pal, c.sur == Some(Sur::Effacer)));
                p.text(t("Tout effacer"), r, style(12.5, 600, pal.text, Align::Center));
            }
            if c.calme {
                p.text(t("« Ne pas déranger » est activé dans Windows : elles arrivent ici sans s'afficher."), rect(20.0, TETE - 4.0, LARGE - 40.0, MOT - 4.0), TextStyle { wrap: true, ..style(12.0, 400, pal.dim, Align::Left) });
            }
            if c.mises.is_empty() {
                p.text(t("Rien de nouveau"), rect(20.0, c.tete(), LARGE - 40.0, VIDE - 20.0), style(13.0, 400, pal.dim, Align::Center));
            }
            p.clip(rect(0.0, c.tete() - 2.0, c.dim.0, c.dim.1 - c.tete() - PIED + 4.0));
            for (i, ((numero, y, m), n)) in c.mises.iter().zip(&self.liste).enumerate() {
                let r = c.note(*y, m.h);
                if r.bottom() < c.tete() || r.y > c.dim.1 {
                    continue;
                }
                let survol = match c.sur {
                    Some(Sur::Note(x, croix)) if x == *numero => Some(if croix { Zone::Croix } else { Zone::Corps }),
                    _ => None,
                };
                p.fill(r, 14.0, tuile(pal, survol.is_some() || c.choisie == Some(i)));
                if c.choisie == Some(i) {
                    p.stroke(r.inset(1.0, 1.0), 13.0, 2.0, pal.accent);
                }
                m.peindre(p, n, b, pal, (r.x, r.y), survol, true);
            }
            p.unclip();
        })
    }
    pub fn eclairer_le_centre(&mut self) -> Result<bool> {
        let Some(c) = &mut self.centre else { return Ok(false) };
        if !c.p.ouverte {
            // Elle s'efface : on la rend dès que c'est fini.
            if c.p.finir()? {
                return Ok(true);
            }
            inscrire(&c.p.s, false);
            let chez = c.chez;
            self.centre = None;
            crate::avec(chez, |b| b.gfx.trim());
            return Ok(false);
        }
        let coin = (c.p.fenetre.x, c.p.fenetre.y);
        crate::avec(c.chez, |b| eclairer(b, &c.p.verre, &mut c.p.bord, coin)).unwrap_or(Ok(true))
    }
    pub fn fermer_le_centre(&mut self) -> Result<()> {
        if let Some(c) = self.centre.as_mut().filter(|c| c.p.ouverte) {
            crate::avec(c.chez, |b| c.p.fermer(&b.mouvement)).unwrap_or(Ok(()))?;
            self.fermee = Some(Instant::now());
            self.ecouter_echap(false);
            self.eclairer_bientot();
        }
        Ok(())
    }
    /// Un clic ailleurs, ou une autre fenêtre devant : la liste se ferme.
    pub fn regarder_ailleurs(&mut self) -> Result<()> {
        let Some(c) = self.centre.as_mut().filter(|c| c.p.ouverte) else { return Ok(()) };
        #[cfg(feature = "scenario")]
        if crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(());
        }
        let mut p = POINT::default();
        let (dessous, f) = unsafe {
            let _ = GetCursorPos(&mut p);
            (WindowFromPoint(p), GetForegroundWindow())
        };
        let (dehors, devant) = (!c.p.s.a_moi(dessous), f == c.p.s.saisie);
        // Windows nous cache le clic au-dessus d'un programme administrateur : il vient alors devant, sous la souris.
        let venu = std::mem::replace(&mut c.devant, f.0 as isize) != f.0 as isize && !f.is_invalid() && f == unsafe { GetAncestor(dessous, GA_ROOT) };
        if (a_clique() || venu) && dehors || c.active && !devant {
            return self.fermer_le_centre();
        }
        c.active |= devant;
        self.regarder_bientot(120);
        Ok(())
    }
    fn viser_dans_le_centre(&self, (x, y): (f32, f32)) -> Option<Sur> {
        let c = self.centre.as_ref()?;
        let r = c.p.verre.target().rect;
        crate::avec(c.chez, |b| {
            let (x, y) = ((x - r.x) / b.k, (y - r.y) / b.k);
            if !c.mises.is_empty() && c.effacer(&b.gfx.shared).contains(x, y) {
                return Some(Sur::Effacer);
            }
            if y < c.tete() - 2.0 || y > c.dim.1 - PIED + 2.0 {
                return None;
            }
            c.mises.iter().find_map(|(n, ny, m)| {
                let r = c.note(*ny, m.h);
                r.contains(x, y).then(|| Sur::Note(*n, m.croix().contains(x - r.x, y - r.y)))
            })
        })?
    }
    pub fn souris_du_centre(&mut self, ou: Option<(f32, f32)>) -> Result<()> {
        let s = ou.and_then(|p| self.viser_dans_le_centre(p));
        match &mut self.centre {
            Some(c) if c.sur != s => c.sur = s,
            _ => return Ok(()),
        }
        self.repeindre_le_centre()
    }
    pub fn clic_du_centre(&mut self, ou: (f32, f32), fermer: bool) -> Result<()> {
        a_clique();
        match self.viser_dans_le_centre(ou) {
            Some(Sur::Effacer) if !fermer => {
                self.tout_effacer();
                self.refaire_le_centre()
            }
            Some(Sur::Note(n, croix)) if croix || fermer => {
                self.retirer(n);
                self.refaire_le_centre()
            }
            Some(Sur::Note(n, _)) => self.ouvrir_du_centre(n),
            _ => Ok(()),
        }
    }
    fn ouvrir_du_centre(&mut self, numero: i64) -> Result<()> {
        let Some(n) = self.liste.iter().find(|n| n.numero == numero).cloned() else { return Ok(()) };
        // Tant que la liste est devant, le programme a le droit de prendre sa place.
        self.ouvrir(n);
        self.fermer_le_centre()
    }
    pub fn defiler(&mut self, de: f32) -> Result<()> {
        let Some(c) = &mut self.centre else { return Ok(()) };
        let max = (c.tete() + c.long + PIED - c.dim.1).max(0.0);
        let y = entre(c.cache + de, 0.0, max);
        if y == c.cache {
            return Ok(());
        }
        (c.cache, c.sur) = (y, None);
        self.repeindre_le_centre()
    }
    pub fn touche_du_centre(&mut self, touche: VIRTUAL_KEY) -> Result<()> {
        let Some(c) = &mut self.centre else { return Ok(()) };
        let n = c.mises.len();
        let ici = c.choisie.and_then(|i| c.mises.get(i)).map(|m| m.0);
        match (touche, ici) {
            (VK_ESCAPE, _) => return self.fermer_le_centre(),
            (VK_RETURN | VK_SPACE, Some(i)) => return self.ouvrir_du_centre(i),
            (VK_DELETE, Some(i)) => {
                self.retirer(i);
                return self.refaire_le_centre();
            }
            (VK_DOWN | VK_TAB, _) if n > 0 => c.choisie = Some(c.choisie.map_or(0, |i| (i + 1).min(n - 1))),
            (VK_UP, _) if n > 0 => c.choisie = Some(c.choisie.map_or(0, |i| i.saturating_sub(1))),
            _ => return Ok(()),
        }
        // La note choisie reste dans ce qu'on voit.
        if let Some((_, y, m)) = c.choisie.and_then(|i| c.mises.get(i)) {
            let vue = c.dim.1 - c.tete() - PIED;
            c.cache = entre(c.cache, (y + m.h - vue).max(0.0), *y);
        }
        self.repeindre_le_centre()
    }
}
