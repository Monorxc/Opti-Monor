//! Ce qui s'affiche quand la souris passe sur la barre : les fenêtres d'un programme, en direct, ou le nom de ce qu'on survole.
use crate::barre::{en_rect, pour_cent, Barre, Cible};
use crate::fenetres;
use crate::panneau::{style, Leger};
use crate::reglages::{Champ, Genre};
use crate::surface::{Plaquette, MARGE};
use crate::langue::{t, tf, virgule};
use crate::grandeur::Grandeur;
use crate::{donnees::age, evenements, maintenant, T_APERCU, T_FERMER, T_FINIR, T_GRANDEUR};
use smooth_compose::thumbs::Thumbs;
use smooth_compose::*;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;

/// Hauteur gardée pour la fenêtre des aperçus, en unités.
const HAUT: f32 = 600.0;
const BORDURE: f32 = 4.0;
/// Sous l'image, dans sa carte.
pub const BAS: f32 = 8.0;
pub const TETE: f32 = 30.0;
/// La place d'une image : hauteur, puis largeur au moins et au plus. Les tailles de Windows 11, mesurées sur sa barre : une plaque de
/// 216 sur 159 pour une fenêtre, 1080 sur 159 pour cinq, et des cartes de 100 pour des fenêtres hautes.
const IMAGE: (f32, f32, f32) = (112.0, 84.0, 200.0);
/// Avant de montrer une fenêtre en vraie grandeur, en millisecondes.
const REGARD: u32 = 450;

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
    /// La fenêtre survolée, en vraie grandeur.
    pub grandeur: Option<Grandeur>,
}
impl Apercu {
    pub fn nouveau(gfx: &Rc<Gfx>) -> Result<Apercu> {
        let p = Plaquette::nouvelle(gfx, w!("Barre Opti Monor - aperçu"), false)?;
        Ok(Apercu { miniatures: Thumbs::new(p.s.f.0 as isize), p, de: None, contenu: None, survol: None, appui: None, grandeur: None })
    }
    pub fn vider(&mut self) {
        self.miniatures.clear();
        (self.de, self.contenu, self.survol, self.grandeur) = (None, None, None, None);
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
/// `taille` : celle choisie dans les réglages. Beaucoup de fenêtres : les images rapetissent, aucune n'est oubliée.
pub fn disposer(dims: &[(f32, f32)], large: f32, haut: f32, taille: f32) -> (Vec<Rect>, (f32, f32)) {
    disposer_en(IMAGE, dims, large, haut, taille)
}
/// Pareil, avec d'autres tailles d'images.
pub fn disposer_en((h, mini, maxi): (f32, f32, f32), dims: &[(f32, f32)], large: f32, haut: f32, taille: f32) -> (Vec<Rect>, (f32, f32)) {
    let mut part = taille;
    loop {
        let image = (h * part).round();
        let l = |d: &(f32, f32)| (h * d.0 / d.1).clamp(mini, maxi).min((large - 2.0 * BORDURE - 12.0) / part) * part;
        let l = |d: &(f32, f32)| l(d).round();
        let hc = TETE + image + BAS;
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
        if (dim.1 <= haut && dim.0 <= large) || image <= 20.0 {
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
        part -= 0.02;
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
            Cible::Virtuels => seul("Bureaux virtuels"),
            Cible::Virtuel(n) => Some((crate::bureaux_menu::nom(n), crate::bureaux_menu::dessus(n))),
            Cible::Rapides => Some((t("Réglages rapides").into(), vec![t(match self.etats.reseau {
                crate::etats::Reseau::Aucun => "Pas de réseau",
                crate::etats::Reseau::Cable => "Réseau par câble",
                crate::etats::Reseau::SansFil => "Wi-Fi",
            }).into()])),
            Cible::Cles => Some((t("Clés USB").into(), self.etats.cles.iter().map(crate::dire_cle).collect())),
            Cible::Micro => Some((t("Micro utilisé").into(), self.etats.micro.clone())),
            Cible::Langue => Some((crate::materiel::en_entier(crate::materiel::clavier_de(self.devant)), vec![])),
            Cible::Son => Some((self.dire_son(), vec![])),
            Cible::Musique(crate::musique::Ordre::Suivant) => seul("Suivant"),
            Cible::Musique(_) => self.mots_de(Cible::Ilot(Genre::Musique)),
            Cible::Caches => seul("Autres icônes"),
            Cible::Reste => seul("Le reste de la barre"),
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
            Cible::Ilot(Genre::Fenetre) => self.titre_de_devant().map(|(nom, titre)| (nom, if titre.is_empty() { vec![] } else { vec![titre] })),
            Cible::Ilot(Genre::Pilule) => Some((t("Commandes").into(), self.dire_pilule())),
            Cible::Ilot(_) => None,
        }
    }

    /// Montre ce qui va avec la cible survolée, ou se referme s'il n'y a rien à dire.
    pub fn apercevoir(&mut self) -> Result<()> {
        self.arreter(T_APERCU);
        let Some(c) = self.vise else { return Ok(()) };
        if let Cible::Ilot(g) = c {
            if self.vivant(g) {
                return self.survoler(g);
            }
        }
        let large = self.dim.0 / self.k - 24.0;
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
            // Entre la barre et le bout de l'écran, sans dépasser le fond d'écran préparé.
            let (a, e) = (self.place_de(c), en_rect(self.ecran));
            let pris = if self.reglages.oui(Champ::Haut) { a.bottom() - e.y } else { e.bottom() - a.y } / self.k + 8.0;
            let haut = (e.h / self.k - 12.0).min(crate::decor::BANDE) - pris;
            let (places, dim) = disposer(&dims, large, haut.min(HAUT), self.reglages.de(Champ::Vue) as f32 / 100.0);
            let cartes = fenetres.iter().zip(places).map(|(f, r)| Carte { f: *f, titre: fenetres::titre(*f), r, image: rect(r.x + 6.0, r.y + TETE + 2.0, r.w - 12.0, r.h - TETE - BAS), croix: rect(r.right() - 28.0, r.y + 4.0, 24.0, 24.0) }).collect();
            let cle = match c {
                Cible::Programme(n) => self.entrees.get(n).map(|e| e.cle.clone()).unwrap_or_default(),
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
        // Celle qu'on montre en grand reste si elle est encore là.
        if self.apercu.grandeur.as_ref().is_some_and(|g| !self.apercu.cartes().iter().any(|c| c.f == g.de)) {
            self.apercu.grandeur = None;
        }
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
                        p.image_fit(&crate::encre::pour(i, pal.dark), rect(x, c.r.y + 7.0, 16.0, 16.0), 1.0);
                        x += 23.0;
                    }
                    p.text(&c.titre, rect(x, c.r.y + 1.0, if ici { c.croix.x } else { c.r.right() - 4.0 } - x - 3.0, TETE - 1.0), style(12.5, 550, pal.text, Align::Left));
                    // L'image se pose par-dessus ; ce fond se voit si Windows n'en a pas encore.
                    p.fill(c.image, 6.0, pal.card);
                    if ici {
                        if survol == Some((n, true)) {
                            p.fill(c.croix, 7.0, pal.bad);
                        }
                        p.icon('\u{E8BB}', c.croix, 10.0, if survol == Some((n, true)) { smooth_shapes::color::rgb(0x101014) } else { pal.text });
                    }
                }
            }
            None => {}
        })
    }

    pub fn fermer_apercu(&mut self) -> Result<()> {
        self.arreter(T_APERCU);
        self.arreter(T_FERMER);
        self.arreter(T_GRANDEUR);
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
                self.suivre_survol();
                r
            }
            None => self.fermer_apercu(),
        }
    }
    pub fn repeindre_apercu(&mut self) -> Result<()> {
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
            self.suivre_survol();
        }
        Ok(())
    }
    /// La souris a changé d'aperçu : sa fenêtre en vraie grandeur, après un instant, ou tout de suite si une autre se montrait déjà.
    fn suivre_survol(&mut self) {
        let vue = self.apercu.survol.and_then(|s| self.apercu.cartes().get(s.0)).map(|c| c.f).filter(|_| self.reglages.oui(Champ::Grandeur));
        if self.apercu.grandeur.as_ref().map(|g| g.de) == vue {
            return;
        }
        match vue {
            Some(_) => self.compter(T_GRANDEUR, if self.apercu.grandeur.is_some() { 60 } else { REGARD }),
            None => {
                self.arreter(T_GRANDEUR);
                self.apercu.grandeur = None;
            }
        }
    }
    /// Montre en vraie grandeur la fenêtre survolée, puis la fait apparaître en un dixième de seconde.
    pub fn agrandir(&mut self) -> Result<()> {
        self.arreter(T_GRANDEUR);
        let Some(f) = self.apercu.survol.and_then(|s| self.apercu.cartes().get(s.0)).map(|c| c.f) else { return Ok(()) };
        let encore = match &mut self.apercu.grandeur {
            Some(g) if g.de == f => g.apparaitre(),
            g => {
                let suite = g.is_some() || self.mouvement.reduced;
                let nous = [self.s.f, self.apercu.p.s.f];
                // La nouvelle arrive avant que l'autre ne parte : rien ne clignote.
                *g = Some(Grandeur::nouvelle(f, &nous, suite)?);
                !suite
            }
        };
        if encore {
            self.compter(T_GRANDEUR, 16);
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
        // Montrée en grand jusqu'à ce que la vraie soit devant.
        let _grande = self.apercu.grandeur.take();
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
        let (v, d) = disposer(&[(1920.0, 1080.0), (800.0, 1200.0)], 1500.0, HAUT, 1.0);
        assert_eq!(v.len(), 2);
        assert!(v[0].y == v[1].y && v[1].x > v[0].right() && v[0].w > v[1].w, "{v:?}");
        assert!(d.0 >= v[1].right(), "{d:?}");
    }
    #[test]
    fn a_la_taille_de_windows() {
        // Mesuré sur la barre de Windows 11 à 100 % : le nombre de fenêtres, leur taille, et celle de la plaque.
        for (n, f, l, h) in [(1, (1600.0, 900.0), 216.0, 159.0), (2, (1600.0, 900.0), 432.0, 159.0), (3, (500.0, 900.0), 300.0, 159.0), (5, (1600.0, 900.0), 1080.0, 159.0)] {
            let (_, d) = disposer(&vec![f; n], 1896.0, HAUT, 1.0);
            assert!((d.0 - l).abs() <= 14.0 && (d.1 - h).abs() <= 3.0, "{n} : {d:?}");
        }
    }
    #[test]
    fn beaucoup_de_fenetres() {
        for (n, large, haut, taille) in [1, 2, 7, 12, 30, 60].into_iter().flat_map(|n| [(n, 1500.0, HAUT, 1.0), (n, 1056.0, 500.0, 1.6), (n, 2536.0, HAUT, 0.6), (n, 700.0, 420.0, 1.0)]) {
            let (v, d) = disposer(&vec![(1920.0, 1080.0); n], large, haut, taille);
            assert_eq!(v.len(), n, "aucune oubliée");
            assert!(d.0 <= large && d.1 <= haut, "{n} fenêtres : {d:?}");
            for (i, a) in v.iter().enumerate() {
                assert!(a.x >= 0.0 && a.right() <= d.0 + 0.5 && a.bottom() <= d.1);
                assert!(v[i + 1..].iter().all(|b| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y), "deux cartes se couvrent");
            }
        }
    }
}
