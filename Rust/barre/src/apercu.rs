//! Ce qui s'affiche quand la souris passe sur la barre : les fenêtres d'un programme, en direct, ou le nom de ce qu'on survole.
use crate::barre::{en_rect, pour_cent, Barre, Cible};
use crate::fenetres;
use crate::panneau::{style, Leger};
use crate::reglages::{Champ, Genre};
use crate::surface::{Plaquette, MARGE};
use crate::langue::{t, tf, virgule};
use crate::{donnees::age, evenements, maintenant, T_APERCU, T_FERMER, T_FINIR};
use smooth_compose::thumbs::Thumbs;
use smooth_compose::*;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;

/// Hauteur gardée pour la fenêtre des aperçus, en unités.
const HAUT: f32 = 372.0;
const BORDURE: f32 = 8.0;
const TETE: f32 = 26.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Carte {
    pub f: isize,
    pub titre: String,
    pub r: Rect,
    pub image: Rect,
    pub croix: Rect,
}
#[derive(Clone, Debug, PartialEq)]
enum Contenu {
    /// Icône du programme, puis ses fenêtres.
    Fenetres(String, Vec<Carte>),
    /// Un nom, puis d'autres lignes.
    Mots(String, Vec<String>),
}

pub struct Apercu {
    pub p: Plaquette,
    pub de: Option<Cible>,
    contenu: Option<Contenu>,
    /// Carte survolée, et si c'est sa croix.
    survol: Option<(usize, bool)>,
    appui: Option<(usize, bool)>,
    pub miniatures: Thumbs,
}
impl Apercu {
    pub fn nouveau(gfx: &Rc<Gfx>) -> Result<Apercu> {
        let p = Plaquette::nouvelle(gfx, w!("Barre Opti Monor - aperçu"), false)?;
        Ok(Apercu { miniatures: Thumbs::new(p.s.f.0 as isize), p, de: None, contenu: None, survol: None, appui: None })
    }
    pub fn vider(&mut self) {
        self.miniatures.clear();
        (self.de, self.contenu, self.survol) = (None, None, None);
    }
    /// Les fenêtres montrées, avec leur place dans la plaque.
    pub fn cartes(&self) -> &[Carte] {
        match &self.contenu {
            Some(Contenu::Fenetres(_, c)) => c,
            _ => &[],
        }
    }
    #[cfg(feature = "scenario")]
    pub fn mots(&self) -> Option<(String, Vec<String>)> {
        match &self.contenu {
            Some(Contenu::Mots(t, l)) => Some((t.clone(), l.clone())),
            _ => None,
        }
    }
}

/// Range des fenêtres de ces dimensions sur une ou plusieurs lignes. Rend les places des cartes et la taille de la plaque.
/// Beaucoup de fenêtres : les images rapetissent, aucune n'est oubliée.
pub fn disposer(dims: &[(f32, f32)], large: f32, haut: f32) -> (Vec<Rect>, (f32, f32)) {
    let mut image = 126.0;
    loop {
        let l = |d: &(f32, f32)| (image * d.0 / d.1).clamp(image * 0.9, image * 1.78).round().max(96.0);
        let hc = TETE + image + BORDURE;
        let (mut v, mut x, mut y, mut bout) = (vec![], BORDURE, BORDURE, 0.0_f32);
        for d in dims {
            let lc = l(d) + 12.0;
            if x + lc + BORDURE > large && x > BORDURE {
                (x, y) = (BORDURE, y + hc + 4.0);
            }
            v.push(rect(x, y, lc, hc));
            x += lc + 4.0;
            bout = bout.max(x - 4.0);
        }
        let dim = (bout + BORDURE, y + hc + BORDURE);
        if dim.1 <= haut || image <= 34.0 {
            // Chaque ligne au milieu.
            let mut debut = 0;
            for n in 1..=v.len() {
                if n == v.len() || v[n].y != v[debut].y {
                    let vide = (dim.0 - BORDURE - v[n - 1].right()) / 2.0;
                    v[debut..n].iter_mut().for_each(|r| r.x += vide);
                    debut = n;
                }
            }
            return (v, dim);
        }
        image -= 6.0;
    }
}

impl Barre {
    /// Ce qu'on dit de ce qui est survolé.
    fn mots_de(&mut self, c: Cible) -> Option<(String, Vec<String>)> {
        let seul = |m: &str| Some((t(m).to_string(), vec![]));
        match c {
            Cible::Demarrer => seul("Démarrer"),
            Cible::Rechercher => seul("Rechercher"),
            Cible::Taches => seul("Vue des tâches"),
            Cible::Bureau => seul("Afficher le bureau"),
            Cible::Rapides => Some((t(if self.reglages.oui(Champ::Etats) { "Réglages rapides" } else { "Son, réseau et réglages rapides" }).into(), self.dire_etats())),
            Cible::Son => Some((self.dire_son(), vec![])),
            Cible::Caches => seul("Autres icônes"),
            Cible::Programme(n) => {
                let e = self.entrees.get(n)?.clone();
                Some((self.nom_de(&e), vec![]))
            }
            Cible::Avis(n) => {
                let a = self.avis.get(n)?;
                let mut l = a.texte.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
                let premier = l.next().unwrap_or_else(|| fenetres::nom("", &a.chemin));
                Some((premier, l.take(4).collect()))
            }
            Cible::Ilot(Genre::Mode) => seul(if self.jeu { "Mode Jeu en cours" } else { "Mode Bureautique en cours" }),
            Cible::Ilot(Genre::Systeme) => {
                let m = self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner());
                let mut l = vec![tf("Processeur : %1", &[&pour_cent(m.cpu)])];
                l.extend(m.gpu.map(|g| tf("Carte graphique : %1", &[&pour_cent(g)])));
                l.push(tf("Mémoire : %1 sur %2 Go", &[&virgule(format!("{:.1}", m.ram_go.0)), &format!("{:.0}", m.ram_go.1)]));
                l.extend(m.ecrans.iter().map(|e| tf("%1 : %2 Hz", &[&e.0, &e.1.to_string()])));
                Some((t("Ton PC").into(), l))
            }
            Cible::Ilot(Genre::Batteries) => {
                let la = maintenant();
                let l = self.batteries.iter().map(|b| format!("{}{}", tf("%1 : %2", &[&b.nom, &pour_cent(b.pourcent as f32 / 100.0)]), if b.charge { format!(", {}", t("en charge")) } else if la - b.mesure > 900 { format!(" ({})", age(la - b.mesure)) } else { String::new() })).collect();
                Some((t("Batteries").into(), l))
            }
            Cible::Ilot(Genre::Musique) => self.piste.as_ref().map(|p| (p.titre.clone(), if p.artiste.is_empty() { vec![] } else { vec![p.artiste.clone()] })),
            Cible::Ilot(_) => None,
        }
    }

    /// Le son, le réseau et la batterie en toutes lettres.
    fn dire_etats(&self) -> Vec<String> {
        let e = self.etats;
        // Quand le son a sa propre icône, elle le dit elle-même.
        let mut v = if self.reglages.oui(Champ::Etats) { vec![] } else { vec![self.dire_son()] };
        v.push(match e.reseau {
            crate::etats::Reseau::Aucun => t("Pas de réseau"),
            crate::etats::Reseau::Cable => t("Réseau par câble"),
            crate::etats::Reseau::SansFil => "Wi-Fi",
        }.into());
        v.extend(e.pile.map(|(p, c)| tf("Batterie : %1", &[&pour_cent(p as f32 / 100.0)]) + &if c { format!(", {}", t("en charge")) } else { String::new() }));
        v
    }

    /// Montre ce qui va avec la cible survolée, ou se referme s'il n'y a rien à dire.
    pub fn apercevoir(&mut self) -> Result<()> {
        self.arreter(T_APERCU);
        let Some(c) = self.vise else { return Ok(()) };
        let large = (self.dim.0 / self.k - 24.0).min(1500.0);
        let fenetres: Vec<isize> = match c {
            Cible::Programme(n) if self.reglages.oui(Champ::Apercus) => self.entrees.get(n).map(|e| e.fenetres.clone()).unwrap_or_default(),
            _ => vec![],
        };
        let (contenu, dim) = if fenetres.is_empty() {
            let Some((titre, lignes)) = self.mots_de(c) else { return self.fermer_apercu() };
            let m = |t: &str, s: f32, g: u16| self.gfx.shared.measure(t, s, g, None).0.ceil();
            let l = lignes.iter().map(|l| m(l, 11.5, 400)).fold(m(&titre, 12.5, 600), f32::max).min(360.0) + 26.0;
            let h = 32.0 + if lignes.is_empty() { 0.0 } else { lignes.len() as f32 * 18.0 + 4.0 };
            (Contenu::Mots(titre, lignes), (l, h))
        } else {
            let dims: Vec<_> = fenetres.iter().map(|f| fenetres::dimensions(*f)).collect();
            let (places, dim) = disposer(&dims, large, HAUT);
            let cartes = fenetres.iter().zip(places).map(|(f, r)| Carte { f: *f, titre: fenetres::titre(*f), r, image: rect(r.x + 6.0, r.y + TETE + 2.0, r.w - 12.0, r.h - TETE - BORDURE), croix: rect(r.right() - 24.0, r.y + 3.0, 21.0, 21.0) }).collect();
            let cle = match c {
                Cible::Programme(n) => self.entrees[n].cle.clone(),
                _ => String::new(),
            };
            (Contenu::Fenetres(cle, cartes), dim)
        };
        if self.apercu.p.ouverte && self.apercu.contenu.as_ref() == Some(&contenu) && self.apercu.de == Some(c) {
            return Ok(());
        }
        self.apercu.contenu = Some(contenu);
        self.apercu.de = Some(c);
        self.apercu.survol = None;
        self.poser_apercu(c, dim)
    }

    fn poser_apercu(&mut self, c: Cible, dim: (f32, f32)) -> Result<()> {
        let Some(style) = self.style.clone_leger() else { return Ok(()) };
        let k = self.k;
        let ancre = self.place_de(c);
        let haut = self.reglages.oui(Champ::Haut);
        let mots = matches!(self.apercu.contenu, Some(Contenu::Mots(..)));
        // Le nom reste tout près ; les images laissent un peu d'air.
        let jour = if mots { 6.0 } else { 8.0 } * k;
        let e = en_rect(self.ecran);
        let fh = ((HAUT + 2.0 * MARGE) * k).round();
        // Sa fenêtre prend toute la largeur : d'une icône à l'autre, seule la plaque change de place.
        let f = rect(e.x, if haut { ancre.bottom() + jour - MARGE * k } else { ancre.y - jour - fh + MARGE * k }.round(), e.w, fh);
        let deja = self.apercu.p.ouverte;
        self.apercu.p.poser(f, &self.gfx, &self.decor, &style, &self.palette)?;
        let (l, h) = ((dim.0 * k).round(), (dim.1 * k).round());
        let x = (ancre.cx() - e.x - l / 2.0).clamp(12.0 * k, (e.w - 12.0 * k - l).max(12.0 * k)).round();
        let but = rect(x, if haut { MARGE * k } else { fh - MARGE * k - h }.round(), l, h);
        self.peindre_apercu(dim)?;
        let p = &mut self.apercu.p;
        // Tout de suite à sa place : au survol, une animation se verrait cent fois par jour.
        p.verre.set_anchor(0.5, if haut { 0.0 } else { 1.0 })?;
        p.verre.move_to(Shape { rect: but, radius: if mots { 12.0_f32.min(dim.1 / 2.0) } else { 16.0 } * k }, None)?;
        p.verre.pin(&p.boite, but.w, but.h)?;
        // Un simple nom laisse passer la souris.
        let prise = [(but, 16.0 * k)];
        p.s.prendre(if mots { &[] } else { &prise });
        if !deja {
            p.verre.show()?;
            glass::fade(&p.verre.root, Some(0.0), 1.0, if self.mouvement.reduced { Duration::ZERO } else { Duration::from_millis(90) }, Duration::ZERO)?;
            p.ouverte = true;
            p.s.montrer(true);
        }
        let liste: Vec<(isize, Rect)> = self.apercu.cartes().iter().map(|c| (c.f, c.image.scale(k).offset(but.x, but.y))).collect();
        if liste.is_empty() {
            self.apercu.miniatures.clear();
        } else {
            self.apercu.miniatures.show(&liste, 6.0 * k);
        }
        self.eclairer()
    }

    fn peindre_apercu(&mut self, dim: (f32, f32)) -> Result<()> {
        let pal = self.palette;
        let (contenu, survol) = (self.apercu.contenu.clone(), self.apercu.survol);
        let icone = match &contenu {
            Some(Contenu::Fenetres(cle, _)) => self.c.icones.borrow().get(cle).cloned().flatten(),
            _ => None,
        };
        let devant = self.devant;
        self.apercu.p.calque.paint(dim.0, dim.1, self.k, |p| match &contenu {
            Some(Contenu::Mots(t, lignes)) => {
                p.text(t, rect(13.0, 0.0, dim.0 - 20.0, 32.0), style(12.5, 600, pal.text, Align::Left));
                for (n, l) in lignes.iter().enumerate() {
                    p.text(l, rect(13.0, 29.0 + n as f32 * 18.0, dim.0 - 20.0, 18.0), style(11.5, 400, pal.dim, Align::Left));
                }
            }
            Some(Contenu::Fenetres(_, cartes)) => {
                for (n, c) in cartes.iter().enumerate() {
                    let ici = survol.is_some_and(|s| s.0 == n);
                    if ici || c.f == devant {
                        p.fill(c.r, 10.0, if ici { pal.raised } else { pal.track });
                    }
                    let mut x = c.r.x + 8.0;
                    if let Some(i) = &icone {
                        p.image_fit(i, rect(x, c.r.y + 6.0, 15.0, 15.0), 1.0);
                        x += 21.0;
                    }
                    p.text(&c.titre, rect(x, c.r.y + 1.0, c.croix.x - x - 3.0, TETE - 1.0), style(11.5, 550, pal.text, Align::Left));
                    // L'image se pose par-dessus ; ce fond se voit si Windows n'en a pas encore.
                    p.fill(c.image, 6.0, pal.card);
                    if ici {
                        if survol == Some((n, true)) {
                            p.fill(c.croix, 7.0, pal.bad);
                        }
                        p.icon('\u{E8BB}', c.croix, 9.0, if survol == Some((n, true)) { smooth_shapes::color::rgb(0x101014) } else { pal.text });
                    }
                }
            }
            None => {}
        })
    }

    pub fn fermer_apercu(&mut self) -> Result<()> {
        self.arreter(T_APERCU);
        self.arreter(T_FERMER);
        if self.apercu.p.ouverte {
            self.apercu.vider();
            self.apercu.p.fermer(&self.mouvement)?;
            self.compter(T_FINIR, 100);
        }
        Ok(())
    }
    /// Une fenêtre s'est ouverte, fermée ou a changé de titre pendant qu'on regarde.
    pub fn suivre_apercu(&mut self) -> Result<()> {
        if !self.apercu.p.ouverte || self.apercu.cartes().is_empty() {
            return Ok(());
        }
        // La souris est sur la barre ou sur les aperçus : on montre toujours le même programme.
        let Some(Contenu::Fenetres(cle, _)) = &self.apercu.contenu else { return Ok(()) };
        let premiere = self.apercu.cartes()[0].f;
        let n = self.entrees.iter().position(|e| e.fenetres.contains(&premiere)).or_else(|| self.entrees.iter().position(|e| e.cle == *cle && !e.fenetres.is_empty()));
        match n {
            Some(n) => {
                let garde = self.vise.replace(Cible::Programme(n));
                let survol = self.apercu.survol;
                let r = self.apercevoir();
                self.vise = garde;
                if self.apercu.survol != survol && survol.is_some_and(|s| s.0 < self.apercu.cartes().len()) {
                    self.apercu.survol = survol;
                    self.repeindre_apercu()?;
                }
                r
            }
            None => self.fermer_apercu(),
        }
    }
    fn repeindre_apercu(&mut self) -> Result<()> {
        let r = self.apercu.p.verre.target().rect;
        self.peindre_apercu((r.w / self.k, r.h / self.k))
    }

    pub fn souris_apercu(&mut self, dehors: bool) -> Result<()> {
        if dehors {
            self.quitter_apercu();
        } else {
            self.arreter(T_FERMER);
        }
        let (x, y) = self.apercu.p.dedans(self.pointeur(), self.k);
        let s = if dehors { None } else { self.apercu.cartes().iter().position(|c| c.r.contains(x, y)).map(|n| (n, self.apercu.cartes()[n].croix.contains(x, y))) };
        if s != self.apercu.survol {
            self.apercu.survol = s;
            self.repeindre_apercu()?;
        }
        Ok(())
    }
    pub fn appuyer_apercu(&mut self) -> Result<()> {
        self.souris_apercu(false)?;
        self.apercu.appui = self.apercu.survol;
        Ok(())
    }
    pub fn relacher_apercu(&mut self) -> Result<()> {
        self.souris_apercu(false)?;
        let Some(s) = self.apercu.appui.take().filter(|a| Some(*a) == self.apercu.survol) else { return Ok(()) };
        let Some(f) = self.apercu.cartes().get(s.0).map(|c| c.f) else { return Ok(()) };
        if s.1 {
            self.fermer_fenetre(f);
            return Ok(());
        }
        self.fermer_apercu()?;
        self.mettre_devant(f)
    }
    /// Clic du milieu sur un aperçu : fermer cette fenêtre, comme dans Windows.
    pub fn milieu_apercu(&mut self) -> Result<()> {
        self.souris_apercu(false)?;
        if let Some(f) = self.apercu.survol.and_then(|s| self.apercu.cartes().get(s.0)).map(|c| c.f) {
            self.fermer_fenetre(f);
        }
        Ok(())
    }
    pub fn fermer_fenetre(&mut self, f: isize) {
        #[cfg(feature = "scenario")]
        crate::scenario::noter_ouverture(&format!("fermer {f}"));
        #[cfg(not(feature = "scenario"))]
        fenetres::fermer(f);
        evenements::bientot(120);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn une_ligne() {
        let (v, d) = disposer(&[(1920.0, 1080.0), (800.0, 1200.0)], 1500.0, HAUT);
        assert_eq!(v.len(), 2);
        assert!(v[0].y == v[1].y && v[1].x > v[0].right() && v[0].w > v[1].w, "{v:?}");
        assert!(d.0 >= v[1].right() && d.1 < 190.0, "{d:?}");
    }
    #[test]
    fn beaucoup_de_fenetres() {
        for n in [7, 12, 30, 60] {
            let (v, d) = disposer(&vec![(1920.0, 1080.0); n], 1500.0, HAUT);
            assert_eq!(v.len(), n, "aucune oubliée");
            assert!(d.0 <= 1500.0 && d.1 <= HAUT, "{n} fenêtres : {d:?}");
            for (i, a) in v.iter().enumerate() {
                assert!(a.x >= 0.0 && a.right() <= d.0 + 0.5 && a.bottom() <= d.1);
                assert!(v[i + 1..].iter().all(|b| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y), "deux cartes se couvrent");
            }
        }
    }
}
