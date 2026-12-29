//! Le panneau au-dessus d'un îlot : son détail au clic, et « Personnaliser la barre ».
use crate::avis::Clic;
use crate::barre::{en_rect, icone_batterie, pour_cent, Barre, Cible, COULEURS};
use crate::dessin::Ton;
use crate::donnees::*;
use crate::fenetres;
use crate::langue::{anglais, t, tf, virgule};
use crate::maintenant;
use crate::musique::Ordre;
use crate::reglages::{Champ, Cote, Genre, CHAMPS};
use crate::surface::{Plaquette, MARGE};
use crate::{T_FINIR, T_REGLAGE};
use smooth_compose::*;
use smooth_shapes::color::{rgb, Palette};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Ilot(Genre),
    Reglages,
    /// Les icônes que Windows range derrière sa flèche.
    Caches,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Avis(usize),
    Teinter(Genre),
    Musique(Ordre),
    OuvrirOpti,
    Personnaliser,
    Onglet(usize),
    Regler(Champ, i32),
    Glisser(Champ),
    Montrer(Genre),
    Deplacer(Genre, bool),
    Profil(usize),
    Remettre,
}

pub struct Panneau {
    pub p: Plaquette,
    pub ouvert: Option<Detail>,
    pub onglet: usize,
    /// Boutons, en unités de la plaque.
    pub zones: Vec<(Rect, Action)>,
    pub survol: Option<usize>,
    appui: Option<usize>,
    tenu: Option<(Champ, Rect)>,
    /// Un autre programme a déjà pris Ctrl + Alt + Maj + B : le panneau le dit.
    pub raccourci_pris: bool,
}
impl Panneau {
    pub fn nouveau(gfx: &Rc<Gfx>) -> Result<Panneau> {
        Ok(Panneau { p: Plaquette::nouvelle(gfx, w!("Barre Opti Monor - détail"), false)?, ouvert: None, onglet: 0, zones: vec![], survol: None, appui: None, tenu: None, raccourci_pris: false })
    }
}

impl Panneau {
    /// Une réglette est tenue.
    pub fn glisse(&self) -> bool {
        self.tenu.is_some()
    }
}

/// Place de la fenêtre du panneau : le plus grand qu'il puisse être.
const FENETRE: (f32, f32) = (420.0, 560.0);
pub const ONGLETS: [&str; 5] = ["Îlots", "Programmes", "Contenu", "Allure", "Écrans"];
const RANG: f32 = 32.0;
/// Côté d'une case dans le panneau des icônes rangées, et combien par ligne.
const CASE: f32 = 40.0;
const PAR_LIGNE: usize = 5;

/// Une ligne de « Personnaliser ».
#[derive(Clone, Debug, PartialEq)]
pub enum Ligne {
    Titre(&'static str),
    Note(&'static str),
    Ilot(Genre),
    Bascule(&'static str, Champ),
    Choix(&'static str, Champ, Vec<(&'static str, i32)>),
    Reglette(&'static str, Champ, &'static str),
    Couleurs,
    Profils,
    Remettre,
}
impl Ligne {
    fn haut(&self) -> f32 {
        match self {
            Ligne::Titre(_) => 25.0,
            Ligne::Note(m) => if t(m).chars().count() > 125 { 54.0 } else { 40.0 },
            Ligne::Remettre => 46.0,
            _ => RANG,
        }
    }
}

impl Barre {
    pub fn lignes(&self, onglet: usize) -> Vec<Ligne> {
        use Ligne::*;
        match onglet {
            0 => {
                let mut v = vec![];
                for (c, t) in [(Cote::Gauche, "À gauche"), (Cote::Milieu, "Au milieu"), (Cote::Droite, "À droite")] {
                    v.push(Titre(t));
                    v.extend(self.reglages.ilots.iter().filter(|p| p.cote == c).map(|p| Ilot(p.genre)));
                }
                v
            }
            1 => vec![
                Choix("Titres des fenêtres", Champ::Noms, vec![("Non", 0), ("Devant", 1), ("Toujours", 2)]),
                Reglette("Longueur des titres", Champ::Large, "px"),
                Bascule("Aperçu des fenêtres au survol", Champ::Apercus),
                Reglette("Attente avant l'aperçu", Champ::Delai, "ms"),
                Bascule("Programmes épinglés", Champ::Epingles),
                Bascule("Bouton Démarrer", Champ::Demarrer),
                Bascule("Bouton Rechercher", Champ::Rechercher),
                Bascule("Bouton Vue des tâches", Champ::Taches),
                Bascule("Bouton Afficher le bureau", Champ::Bureau),
                Choix("Rechercher ouvre", Champ::Recherche, vec![("La barre", 0), ("Windows", 1)]),
                Choix("Sur le Web avec", Champ::Web, vec![("Google", 0), ("Duck", 1), ("Brave", 2), ("Bing", 3)]),
                Bascule("Alt + Espace ouvre la recherche", Champ::Raccourci),
            ],
            2 => vec![
                Bascule("Processeur", Champ::Processeur),
                Bascule("Carte graphique", Champ::Graphique),
                Bascule("Mémoire", Champ::Memoire),
                Bascule("Fréquence de l'écran", Champ::Hertz),
                Choix("Mesures", Champ::Mesures, vec![("Chiffres", 0), ("Anneaux", 1), ("Complet", 2)]),
                Choix("Batteries", Champ::Piles, vec![("Anneaux", 0), ("Chiffres", 1), ("Complet", 2)]),
                Choix("Musique", Champ::Morceau, vec![("Pochette", 0), ("Titre", 1), ("Tout", 2)]),
                Bascule("Écrire « Jeu » ou « Bureautique »", Champ::Etat),
                Bascule("Date", Champ::Jourdate),
                Bascule("Secondes", Champ::Secondes),
                Bascule("Bouton des réglages rapides", Champ::Rapides),
                Bascule("Son et réseau sur ce bouton", Champ::Etats),
                Bascule("Notifications à côté de l'heure", Champ::Cloche),
                Choix("Clic du milieu", Champ::Milieu, vec![("Rien", 0), ("Bureau", 1), ("Muet", 2), ("Tâches", 3)]),
            ],
            4 => {
                let mut v = vec![Bascule("Remplacer la barre de Windows", Champ::Remplacer)];
                v.push(Note(if self.panneau.raccourci_pris { "Celle de Windows revient dès que celle-ci se ferme. Ctrl + Alt + Maj + B est déjà pris par un autre programme." } else { "Celle de Windows revient dès que celle-ci se ferme. Ctrl + Alt + Maj + B la rend à tout moment." }));
                v.push(Note("Si plus rien ne répond : Ctrl + Maj + Échap, puis Explorateur Windows et Redémarrer."));
                let ecrans = crate::barre::ecrans().len();
                if ecrans > 1 {
                    v.push(Bascule("Une barre sur chaque écran", Champ::Tous));
                    v.push(if self.reglages.oui(Champ::Tous) {
                        Bascule("Chaque écran montre ses fenêtres", Champ::Siennes)
                    } else {
                        Choix("Écran", Champ::Ecran, [("First", 0), ("Second", 1), ("Third", 2), ("Fourth", 3)].into_iter().take(ecrans).collect())
                    });
                    if self.reglages.oui(Champ::Remplacer) && !self.reglages.oui(Champ::Tous) {
                        v.push(Note("Les autres écrans gardent la barre de Windows."));
                    }
                }
                v.push(Bascule("En haut de l'écran", Champ::Haut));
                v
            }
            _ => {
                let mut v = vec![Reglette("Hauteur", Champ::Hauteur, "px")];
                if !self.profils.is_empty() {
                    v.push(Profils);
                }
                v.extend([Reglette("Icônes", Champ::Icones, "%"), Reglette("Arrondi", Champ::Rond, "%"), Reglette("Écart entre les îlots", Champ::Jour, "px"), Reglette("Verre teinté", Champ::Verre, "%"), Couleurs]);
                v.push(Bascule("Tout regrouper au milieu", Champ::Centre));
                v.push(Remettre);
                v
            }
        }
    }
    fn dim_detail(&self, d: Detail) -> (f32, f32) {
        let (l, h) = match d {
            Detail::Reglages => (400.0, 66.0 + self.lignes(self.panneau.onglet).iter().map(Ligne::haut).sum::<f32>() + 12.0),
            Detail::Caches => {
                let n = self.caches.len().max(1);
                (24.0 + n.min(PAR_LIGNE) as f32 * CASE, 24.0 + n.div_ceil(PAR_LIGNE) as f32 * CASE)
            }
            Detail::Ilot(Genre::Mode) => (300.0, if self.opti.is_some() { 178.0 } else { 134.0 }),
            Detail::Ilot(Genre::Musique) => (320.0, 176.0),
            Detail::Ilot(Genre::Systeme) => (320.0, 226.0 + 26.0 * self.suivi.mesures.lock().map_or(1, |m| m.ecrans.len()) as f32),
            Detail::Ilot(Genre::Batteries) => (320.0, 62.0 + 46.0 * self.batteries.len().max(1) as f32),
            Detail::Ilot(_) => {
                let d = unsafe { GetLocalTime() };
                let cases = jour_semaine(d.wYear as i32, d.wMonth as u32, 1) + jours_du_mois(d.wYear as i32, d.wMonth as u32) as usize;
                (320.0, 86.0 + 36.0 * cases.div_ceil(7) as f32)
            }
        };
        (l, h.min(FENETRE.1))
    }

    pub fn ouvrir(&mut self, d: Detail) -> Result<()> {
        if self.panneau.ouvert == Some(d) {
            return self.fermer_panneau();
        }
        self.panneau.ouvert = Some(d);
        self.panneau.survol = None;
        self.dire_vue();
        self.replacer_panneau()
    }
    /// Le met au-dessus de ce qui l'a ouvert, à la bonne taille.
    pub fn replacer_panneau(&mut self) -> Result<()> {
        let Some(d) = self.panneau.ouvert else { return Ok(()) };
        let Some(style) = self.style.clone_leger() else { return Ok(()) };
        let k = self.k;
        let ancre = match d {
            Detail::Ilot(g) if self.ilot(g).place.w > 0.0 => self.place_de(Cible::Ilot(g)),
            Detail::Caches if self.ilot(Genre::Avis).place.w > 0.0 && !self.caches.is_empty() => self.place_de(Cible::Caches),
            Detail::Caches => return self.fermer_panneau(),
            Detail::Ilot(_) => return self.fermer_panneau(),
            // « Personnaliser » se met au bout de la barre, pour qu'on voie les îlots changer.
            Detail::Reglages => {
                let e = en_rect(self.ecran);
                rect(e.right() - 60.0 * k, self.place_barre().y, 40.0 * k, self.place_barre().h)
            }
        };
        let (l, h) = self.dim_detail(d);
        let haut = self.reglages.oui(Champ::Haut);
        let jour = 8.0 * k;
        let (fl, fh) = ((FENETRE.0 + 2.0 * MARGE) * k, (FENETRE.1 + 2.0 * MARGE) * k);
        let e = en_rect(self.ecran);
        let bord = (MARGE - 10.0) * k;
        let x = entre(ancre.cx() - fl / 2.0, e.x - bord, e.right() - fl + bord).round();
        let y = if haut { ancre.bottom() + jour - MARGE * k } else { ancre.y - jour - fh + MARGE * k }.round();
        self.panneau.p.poser(rect(x, y, fl.round(), fh.round()), &self.gfx, &self.decor, &style, &self.palette)?;
        // Dans sa fenêtre, au plus près de son îlot.
        let (pl, ph) = ((l * k).round(), (h * k).round());
        let px = entre(ancre.cx() - x - pl / 2.0, MARGE * k, fl - MARGE * k - pl).round();
        let py = if haut { MARGE * k } else { fh - MARGE * k - ph }.round();
        let but = rect(px, py, pl, ph);
        let large = ancre.w.min(but.w);
        let cx = entre(ancre.cx() - x, but.x + large / 2.0, but.right() - large / 2.0);
        let depuis = rect(cx - large / 2.0, if haut { but.y } else { but.bottom() - ancre.h }, large, ancre.h);
        self.peindre_panneau()?;
        self.panneau.p.aller(depuis, Shape { rect: but, radius: 20.0 * k }, (0.5, if haut { 0.0 } else { 1.0 }), &self.mouvement)?;
        self.eclairer()
    }
    /// Où est la barre à l'écran.
    pub fn place_barre(&self) -> Rect {
        let i = self.ilots.iter().find(|i| i.place.w > 0.0).map(|i| i.place).unwrap_or(rect(0.0, MARGE * self.k, 1.0, self.taille.barre * self.k));
        rect(self.coin.0 as f32, self.coin.1 as f32 + i.y, self.dim.0, i.h)
    }
    pub fn fermer_panneau(&mut self) -> Result<()> {
        if self.panneau.ouvert.take().is_some() {
            self.panneau.tenu = None;
            self.dire_vue();
            self.panneau.p.fermer(&self.mouvement)?;
            self.compter(T_FINIR, 100);
        }
        Ok(())
    }
    pub fn repeindre_panneau(&mut self) -> Result<()> {
        // Pendant qu'on fait glisser une réglette, elle se repeint déjà toute seule.
        if self.panneau.ouvert.is_some() && self.panneau.tenu.is_none() {
            self.peindre_panneau()?;
        }
        Ok(())
    }

    pub fn souris_panneau(&mut self, dehors: bool) -> Result<()> {
        let (x, y) = self.panneau.p.dedans(self.pointeur(), self.k);
        if let Some((c, r)) = self.panneau.tenu {
            return self.glisser(c, (x - r.x) / r.w);
        }
        let s = if dehors { None } else { self.panneau.zones.iter().position(|z| z.0.contains(x, y)) };
        if s != self.panneau.survol {
            self.panneau.survol = s;
            self.peindre_panneau()?;
        }
        Ok(())
    }
    pub fn appuyer_panneau(&mut self) -> Result<()> {
        self.souris_panneau(false)?;
        self.panneau.appui = self.panneau.survol;
        if let Some((r, Action::Glisser(c))) = self.panneau.survol.and_then(|n| self.panneau.zones.get(n)).copied() {
            unsafe { SetCapture(self.panneau.p.s.saisie) };
            self.panneau.tenu = Some((c, r));
            return self.souris_panneau(false);
        }
        Ok(())
    }
    pub fn relacher_panneau(&mut self) -> Result<()> {
        let appui = self.panneau.appui.take();
        if self.panneau.tenu.take().is_some() {
            let _ = unsafe { ReleaseCapture() };
            self.arreter(T_REGLAGE);
            return self.appliquer(true);
        }
        self.souris_panneau(false)?;
        match appui.filter(|a| Some(*a) == self.panneau.survol).and_then(|n| self.panneau.zones.get(n)).copied() {
            Some((_, a)) => self.agir(a),
            None => Ok(()),
        }
    }
    /// Un clic droit : seulement pour les icônes rangées, qui ouvrent alors leur menu.
    pub fn droit_panneau(&mut self) -> Result<()> {
        self.souris_panneau(false)?;
        if let Some((_, Action::Avis(n))) = self.panneau.survol.and_then(|n| self.panneau.zones.get(n)).copied() {
            if let Some(a) = self.caches.get(n) {
                self.suivi_avis.cliquer(a, Clic::Droit, self.pointeur());
            }
        }
        Ok(())
    }
    fn glisser(&mut self, c: Champ, part: f32) -> Result<()> {
        let (mini, maxi) = bornes(c);
        let pas = if c == Champ::Delai { 50.0 } else { 1.0 };
        let v = ((mini as f32 + part.clamp(0.0, 1.0) * (maxi - mini) as f32) / pas).round() * pas;
        if v as i32 != self.reglages.de(c) {
            self.reglages.mettre(c, v as i32);
            self.peindre_panneau()?;
            self.compter(T_REGLAGE, 30);
        }
        Ok(())
    }

    pub fn agir(&mut self, a: Action) -> Result<()> {
        match a {
            Action::Musique(o) => self.musique.ordre(o),
            Action::Avis(n) => {
                if let Some(a) = self.caches.get(n) {
                    self.suivi_avis.cliquer(a, Clic::Gauche, self.pointeur());
                }
                return self.fermer_panneau();
            }
            Action::Teinter(g) => {
                self.reglages.teinter(g, COULEURS.len() as u8);
                return self.appliquer(true);
            }
            Action::OuvrirOpti => {
                if let Some(d) = &self.opti {
                    self.ouvrir_programme(&d.join("Opti Monor.exe").to_string_lossy());
                }
                return self.fermer_panneau();
            }
            Action::Personnaliser => return self.ouvrir(Detail::Reglages),
            Action::Onglet(n) => {
                self.panneau.onglet = n;
                self.panneau.survol = None;
                return self.replacer_panneau();
            }
            Action::Glisser(_) => {}
            Action::Regler(c, v) => {
                self.reglages.mettre(c, v);
                return self.appliquer(true);
            }
            Action::Montrer(g) => {
                let oui = self.reglages.pose(g).montre;
                // Il en faut un pour rouvrir le menu.
                if !oui || self.reglages.ilots.iter().filter(|p| p.montre).count() > 1 {
                    self.reglages.montrer(g, !oui);
                }
                self.appliquer(true)?;
                return self.lire_avis();
            }
            Action::Deplacer(g, droite) => {
                self.reglages.deplacer(g, droite);
                return self.appliquer(true);
            }
            Action::Profil(n) => {
                self.reglages.profil = n.checked_sub(1).and_then(|n| self.profils.get(n)).map(|p| p.nom.clone());
                self.reglages.mettre(Champ::Hauteur, 0);
                return self.appliquer(true);
            }
            Action::Remettre => {
                self.reglages.remettre();
                return self.appliquer(true);
            }
        }
        Ok(())
    }

    fn peindre_panneau(&mut self) -> Result<()> {
        let Some(d) = self.panneau.ouvert else { return Ok(()) };
        let (l, h) = self.dim_detail(d);
        let mut zones = vec![];
        self.panneau.p.calque.paint(l, h, self.k, |p| match d {
            Detail::Reglages => self.peindre_reglages(p, l, &mut zones),
            Detail::Caches => self.peindre_caches(p, &mut zones),
            Detail::Ilot(g) => self.peindre_detail(p, g, l, h, &mut zones),
        })?;
        self.panneau.zones = zones;
        Ok(())
    }

    fn peindre_caches(&self, p: &Painter, zones: &mut Vec<(Rect, Action)>) {
        for (n, a) in self.caches.iter().enumerate() {
            let z = rect(12.0 + (n % PAR_LIGNE) as f32 * CASE, 12.0 + (n / PAR_LIGNE) as f32 * CASE, CASE, CASE);
            if self.panneau.survol == Some(n) {
                p.fill(z.inset(2.0, 2.0), 11.0, self.palette.raised);
            }
            match self.image_avis(&a.id) {
                Some(b) => p.image_fit(&b, z.center(18.0, 18.0), 1.0),
                None => p.icon('\u{ECAA}', z, 15.0, self.palette.dim),
            }
            zones.push((z, Action::Avis(n)));
        }
    }

    fn peindre_reglages(&self, p: &Painter, l: f32, zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let b = 18.0;
        let vise = |z: &[(Rect, Action)]| self.panneau.survol == Some(z.len());
        // Les onglets.
        let bande = rect(b - 4.0, 14.0, l - 2.0 * b + 8.0, 34.0);
        p.fill(bande, 17.0, pal.well);
        for (n, (r, nom)) in bande.inset(3.0, 3.0).columns(ONGLETS.len(), 2.0).into_iter().zip(ONGLETS).enumerate() {
            let ici = n == self.panneau.onglet;
            if ici || vise(zones) {
                p.fill(r, 14.0, if ici { pal.raised } else { pal.glow });
            }
            p.text(t(nom), r, style(11.5, if ici { 650 } else { 500 }, if ici { pal.text } else { pal.dim }, Align::Center));
            zones.push((r, Action::Onglet(n)));
        }
        let mut y = 58.0;
        for ligne in self.lignes(self.panneau.onglet) {
            let r = rect(b, y, l - 2.0 * b, ligne.haut());
            y += ligne.haut();
            let nom = |m: &str, l: f32| p.text(t(m), rect(r.x, r.y, l, r.h), style(12.5, 500, pal.text, Align::Left));
            match ligne {
                Ligne::Note(m) => p.text(t(m), rect(r.x, r.y, r.w, r.h - 6.0), TextStyle { wrap: true, ..style(11.0, 400, pal.dim, Align::Left) }),
                Ligne::Titre(m) => p.text(t(m), rect(r.x, r.y + 5.0, r.w, r.h - 5.0), style(11.0, 600, pal.dim, Align::Left)),
                Ligne::Ilot(g) => {
                    nom(g.nom(), r.w - 160.0);
                    // Sa couleur : un clic passe à la suivante. Un simple cercle : la même que la barre.
                    let z = rect(r.right() - 132.0, r.y + 3.0, 26.0, 26.0);
                    if vise(zones) {
                        p.fill(z, 13.0, pal.track);
                    }
                    match COULEURS[self.reglages.pose(g).couleur as usize].1 {
                        0 => p.stroke(z.center(14.0, 14.0), 7.0, 1.5, pal.dim),
                        c => p.fill(z.center(14.0, 14.0), 7.0, rgb(c)),
                    }
                    zones.push((z, Action::Teinter(g)));
                    for (droite, x, i) in [(false, r.right() - 100.0, '\u{E76B}'), (true, r.right() - 70.0, '\u{E76C}')] {
                        let z = rect(x, r.y + 3.0, 26.0, 26.0);
                        p.fill(z, 13.0, if vise(zones) { pal.raised } else { pal.track });
                        p.icon(i, z, 9.5, pal.text);
                        zones.push((z, Action::Deplacer(g, droite)));
                    }
                    let z = rect(r.right() - 36.0, r.y, 36.0, r.h);
                    interrupteur(p, pal, z, self.reglages.pose(g).montre);
                    zones.push((z, Action::Montrer(g)));
                }
                Ligne::Bascule(m, c) => {
                    nom(m, r.w - 44.0);
                    let oui = self.reglages.oui(c);
                    interrupteur(p, pal, rect(r.right() - 36.0, r.y, 36.0, r.h), oui);
                    zones.push((r, Action::Regler(c, !oui as i32)));
                }
                Ligne::Choix(m, c, options) => {
                    let larges: Vec<f32> = options.iter().map(|o| p.measure(t(o.0), 11.5, 600) + 18.0).collect();
                    let mut x = r.right() - larges.iter().sum::<f32>() - 4.0;
                    nom(m, x - r.x - 6.0);
                    p.fill(rect(x - 2.0, r.y + 3.0, r.right() - x + 2.0, 26.0), 13.0, pal.well);
                    for ((o, v), large) in options.into_iter().zip(larges) {
                        let z = rect(x, r.y + 5.0, large, 22.0);
                        let ici = self.reglages.de(c) == v;
                        if ici || vise(zones) {
                            p.fill(z, 11.0, if ici { pal.accent } else { pal.glow });
                        }
                        p.text(t(o), z, style(11.5, if ici { 650 } else { 500 }, if ici { pal.on_accent } else { pal.text }, Align::Center));
                        zones.push((z, Action::Regler(c, v)));
                        x += large + 1.0;
                    }
                }
                Ligne::Reglette(m, c, unite) => {
                    nom(m, 150.0);
                    let z = rect(r.x + 156.0, r.y, r.w - 156.0 - 52.0, r.h);
                    let (mini, maxi) = bornes(c);
                    // La hauteur suit TrayCompact tant qu'on n'y a pas touché.
                    let v = if c == Champ::Hauteur && self.reglages.de(c) < mini { self.taille.barre as i32 } else { self.reglages.de(c) };
                    let part = (v - mini) as f32 / (maxi - mini) as f32;
                    let rail = rect(z.x, z.cy() - 2.0, z.w, 4.0);
                    p.fill(rail, 2.0, pal.raised);
                    p.fill(rect(rail.x, rail.y, (rail.w * part).max(4.0), 4.0), 2.0, pal.accent);
                    let (x, tenu) = (rail.x + rail.w * part, self.panneau.tenu.is_some_and(|t| t.0 == c));
                    p.circle(x, rail.cy(), if tenu || vise(zones) { 8.0 } else { 7.0 }, smooth_shapes::color::Color::WHITE);
                    let ecart = if unite == "%" && anglais() { "" } else { " " };
                    p.text(&format!("{v}{ecart}{unite}"), rect(r.right() - 50.0, r.y, 50.0, r.h), style(11.5, 600, pal.dim, Align::Right));
                    zones.push((z, Action::Glisser(c)));
                }
                Ligne::Couleurs => {
                    nom("Couleur", 90.0);
                    let d = 22.0;
                    let mut x = r.right() - COULEURS.len() as f32 * (d + 4.0) + 4.0;
                    for (n, (_, c)) in COULEURS.iter().enumerate() {
                        let z = rect(x, r.y + 5.0, d, d);
                        let ici = self.reglages.de(Champ::Couleur) == n as i32;
                        if ici {
                            p.stroke(z, d / 2.0, 2.0, pal.text);
                        }
                        if n == 0 {
                            // Moitié bleue, moitié orange : elle suit le mode.
                            p.fill_gradient(z.inset(3.5, 3.5), 7.5, &[(0.0, rgb(0x6fb1ea)), (0.49, rgb(0x6fb1ea)), (0.51, rgb(0xff8a5b)), (1.0, rgb(0xff8a5b))], true);
                        } else {
                            p.fill(z.inset(3.5, 3.5), 7.5, rgb(*c));
                        }
                        zones.push((z, Action::Regler(Champ::Couleur, n as i32)));
                        x += d + 4.0;
                    }
                }
                Ligne::Profils => {
                    nom("Profil TrayCompact", 130.0);
                    let suit = self.reglages.de(Champ::Hauteur) < 32;
                    let noms: Vec<(usize, &str)> = std::iter::once((0, t("En cours"))).chain(self.profils.iter().enumerate().map(|(n, p)| (n + 1, p.nom.as_str()))).collect();
                    let mut x = r.right();
                    // Autant de profils qu'il en tient, le choisi compris.
                    let choisi = self.reglages.profil.as_ref().and_then(|n| self.profils.iter().position(|p| p.nom == *n)).map_or(0, |n| n + 1);
                    let mut montres: Vec<(usize, &str, f32)> = vec![];
                    let mut reste = r.w - 134.0;
                    for (n, t) in noms.iter().filter(|x| x.0 == choisi).chain(noms.iter().filter(|x| x.0 != choisi)) {
                        let l = (p.measure(t, 11.5, 600) + 18.0).min(120.0);
                        if l > reste {
                            break;
                        }
                        reste -= l + 4.0;
                        montres.push((*n, t, l));
                    }
                    montres.sort_by_key(|m| m.0);
                    for (n, t, l) in montres.into_iter().rev() {
                        x -= l;
                        let z = rect(x, r.y + 5.0, l, 22.0);
                        let ici = suit && n == choisi;
                        p.fill(z, 11.0, if ici { pal.accent } else if vise(zones) { pal.raised } else { pal.track });
                        p.text(t, z.inset(6.0, 0.0), style(11.5, if ici { 650 } else { 500 }, if ici { pal.on_accent } else { pal.text }, Align::Center));
                        zones.push((z, Action::Profil(n)));
                        x -= 4.0;
                    }
                }
                Ligne::Remettre => {
                    let z = rect(r.x, r.y + 10.0, r.w, 32.0);
                    p.fill(z, 16.0, if vise(zones) { pal.raised } else { pal.track });
                    p.text(t("Tout remettre comme au début"), z, style(12.0, 600, pal.text, Align::Center));
                    zones.push((z, Action::Remettre));
                }
            }
        }
    }

    fn peindre_detail(&self, p: &Painter, g: Genre, l: f32, h: f32, zones: &mut Vec<(Rect, Action)>) {
        let pal = self.palette;
        let b = 20.0;
        let texte = |size: f32, weight: u16, color| style(size, weight, color, Align::Left);
        let droite = |size: f32, weight: u16, color| style(size, weight, color, Align::Right);
        let titre = |m: &str| p.text(m, rect(b, 16.0, l - 2.0 * b, 22.0), texte(15.0, 650, pal.text));
        match g {
            Genre::Mode => {
                titre(t(if self.jeu { "Mode Jeu en cours" } else { "Mode Bureautique en cours" }));
                let boutons: &[(&str, Action)] = if self.opti.is_some() { &[("Ouvrir Opti Monor", Action::OuvrirOpti), ("Personnaliser la barre", Action::Personnaliser)] } else { &[("Personnaliser la barre", Action::Personnaliser)] };
                p.text(t(if self.opti.is_some() { "Le mode se change dans Opti Monor." } else { "Opti Monor n'a pas été trouvé à côté de la barre." }), rect(b, 42.0, l - 2.0 * b, 20.0), texte(12.0, 400, pal.dim));
                for (n, (m, a)) in boutons.iter().rev().enumerate() {
                    let z = rect(b, h - 54.0 - n as f32 * 44.0, l - 2.0 * b, 36.0);
                    let premier = *a == Action::OuvrirOpti;
                    p.fill(z, 18.0, if premier { pal.accent } else if self.panneau.survol == Some(zones.len()) { pal.raised } else { pal.track });
                    p.text(t(m), z, style(13.0, 650, if premier { pal.on_accent } else { pal.text }, Align::Center));
                    zones.push((z, *a));
                }
            }
            Genre::Musique => {
                let Some(m) = &self.piste else { return };
                let c = rect(b, b, 88.0, 88.0);
                match &self.pochette {
                    Some((_, i)) => p.image(i, c, 14.0, 1.0),
                    None => {
                        p.fill(c, 14.0, pal.card);
                        p.icon('\u{EC4F}', c, 34.0, pal.accent);
                    }
                }
                let x = c.right() + 16.0;
                p.text(&m.titre, rect(x, 34.0, l - x - b, 24.0), texte(15.0, 650, pal.text));
                p.text(&m.artiste, rect(x, 60.0, l - x - b, 20.0), texte(12.5, 400, pal.dim));
                let boutons = [('\u{E892}', Ordre::Precedent), (if m.joue { '\u{E769}' } else { '\u{E768}' }, Ordre::LecturePause), ('\u{E893}', Ordre::Suivant)];
                for (n, (g, o)) in boutons.into_iter().enumerate() {
                    let z = rect(l / 2.0 - 78.0 + n as f32 * 56.0, h - 54.0, 44.0, 36.0);
                    let milieu = o == Ordre::LecturePause;
                    p.fill(z, 18.0, if milieu { pal.accent } else if self.panneau.survol == Some(zones.len()) { pal.raised } else { pal.track });
                    p.icon(g, z, 14.0, if milieu { pal.on_accent } else { pal.text });
                    zones.push((z, Action::Musique(o)));
                }
            }
            Genre::Systeme => {
                titre(t("Ton PC en ce moment"));
                let m = self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let ram = tf("%1 sur %2 Go", &[&virgule(format!("{:.1}", m.ram_go.0)), &format!("{:.0}", m.ram_go.1)]);
                let lignes = [(t("Processeur"), pour_cent(m.cpu), &m.suite_cpu, m.cpu), (t("Carte graphique"), m.gpu.map_or(t("non lue").into(), pour_cent), &m.suite_gpu, m.gpu.unwrap_or(0.0)), (t("Mémoire"), ram, &m.suite_ram, m.ram)];
                let mut y = 48.0;
                for (nom, v, suite, x) in lignes {
                    p.text(nom, rect(b, y, 130.0, 18.0), texte(12.0, 500, pal.dim));
                    p.text(&v, rect(l - b - 150.0, y, 150.0, 18.0), droite(12.0, 650, pal.text));
                    if suite.len() > 1 {
                        p.chart(rect(b, y + 20.0, l - 2.0 * b, 30.0), suite, 1.6, Ton::charge(x).couleur(&pal), true);
                    }
                    y += 58.0;
                }
                for (nom, hz) in &m.ecrans {
                    p.text(nom, rect(b, y, 160.0, 20.0), texte(12.0, 500, pal.dim));
                    p.text(&format!("{hz} Hz"), rect(l - b - 120.0, y, 120.0, 20.0), droite(12.0, 650, pal.text));
                    y += 26.0;
                }
            }
            Genre::Batteries => {
                titre(t("Batteries"));
                let la = maintenant();
                for (n, x) in self.batteries.iter().enumerate() {
                    let y = 48.0 + n as f32 * 46.0;
                    let ton = Ton::batterie(x.pourcent, x.charge);
                    p.icon(icone_batterie(&x.genre), rect(b, y, 24.0, 34.0), 18.0, pal.dim);
                    p.text(&x.nom, rect(b + 34.0, y, 175.0, 18.0), texte(12.5, 600, pal.text));
                    let etat = if x.charge { t("en charge").into() } else { age(la - x.mesure) };
                    p.text(&etat, rect(b + 34.0, y + 17.0, 175.0, 16.0), texte(11.0, 400, pal.dim));
                    p.text(&pour_cent(x.pourcent as f32 / 100.0), rect(l - b - 70.0, y, 70.0, 18.0), droite(13.0, 650, ton.couleur(&pal)));
                    let jauge = rect(l - b - 60.0, y + 23.0, 60.0, 4.0);
                    p.fill(jauge, 2.0, pal.track);
                    p.fill(rect(jauge.x, jauge.y, jauge.w * x.pourcent as f32 / 100.0, 4.0), 2.0, if ton == Ton::Texte { pal.accent } else { ton.couleur(&pal) });
                }
                if self.batteries.is_empty() {
                    p.text(t("Aucune batterie lue par Opti Monor."), rect(b, 48.0, l - 2.0 * b, 20.0), texte(12.0, 400, pal.dim));
                }
            }
            Genre::Heure | Genre::Programmes | Genre::Avis => {
                let d = unsafe { GetLocalTime() };
                let (a, m, j) = (d.wYear as i32, d.wMonth as u32, d.wDay as u32);
                titre(&format!("{} {j} {} {a}", t(JOURS[jour_semaine(a, m, j)]), t(MOIS[m as usize - 1])));
                let c = (l - 2.0 * b) / 7.0;
                for (n, jour) in JOURS.iter().enumerate() {
                    p.text(&t(jour)[..1].to_uppercase(), rect(b + n as f32 * c, 48.0, c, 20.0), style(11.0, 600, pal.dim, Align::Center));
                }
                let debut = jour_semaine(a, m, 1);
                for n in 1..=jours_du_mois(a, m) {
                    let q = debut + n as usize - 1;
                    let z = rect(b + (q % 7) as f32 * c, 72.0 + (q / 7) as f32 * 36.0, c, 32.0);
                    if n == j {
                        p.fill(z.center(30.0, 30.0), 15.0, pal.accent);
                    }
                    p.text(&n.to_string(), z, style(12.5, if n == j { 700 } else { 500 }, if n == j { pal.on_accent } else { pal.text }, Align::Center));
                }
            }
        }
    }

    /// Épingle ou désépingle. La première fois, on part de ce que Windows a épinglé.
    pub fn epingler(&mut self, n: usize) -> Result<()> {
        let Some(e) = self.entrees.get(n).cloned() else { return Ok(()) };
        let mut l: Vec<String> = self.epingles.iter().map(cle_gardee).collect();
        let meme = |x: &fenetres::Epingle| x.cle.eq_ignore_ascii_case(&e.cle) || (!x.chemin.is_empty() && x.chemin.eq_ignore_ascii_case(&e.chemin));
        match self.epingles.iter().position(meme) {
            Some(n) => {
                l.remove(n);
            }
            None => l.push(if e.cle.eq_ignore_ascii_case(&e.chemin) { e.chemin.clone() } else { e.cle.clone() }),
        }
        self.reglages.epingles = Some(l);
        self.reglages.mettre(Champ::Epingles, 1);
        self.appliquer(true)
    }
}
/// Un chemin quand on en a un (il marche même sans raccourci), sinon l'identité de l'application.
fn cle_gardee(e: &fenetres::Epingle) -> String {
    if e.chemin.is_empty() || !e.cle.eq_ignore_ascii_case(&e.chemin) && !e.cle.eq_ignore_ascii_case("Microsoft.Windows.Explorer") {
        e.cle.clone()
    } else {
        e.chemin.clone()
    }
}

/// Le plus près possible de `v` entre deux bords. Sur un écran trop étroit pour les deux, le premier l'emporte (`clamp`, lui, s'arrête net).
pub fn entre(v: f32, a: f32, b: f32) -> f32 {
    v.min(b).max(a)
}
/// Les bornes que montre une réglette.
fn bornes(c: Champ) -> (i32, i32) {
    let b = CHAMPS[c as usize];
    (if c == Champ::Hauteur { 32 } else { b.3 }, b.4)
}
pub fn style(size: f32, weight: u16, color: smooth_shapes::color::Color, align: Align) -> TextStyle {
    TextStyle { size, weight, align, color, wrap: false }
}
fn interrupteur(p: &Painter, pal: &Palette, r: Rect, oui: bool) {
    let z = rect(r.right() - 36.0, r.cy() - 10.0, 36.0, 20.0);
    p.fill(z, 10.0, if oui { pal.accent } else { pal.raised });
    p.circle(if oui { z.right() - 10.0 } else { z.x + 10.0 }, z.cy(), 7.5, if oui { pal.on_accent } else { smooth_shapes::color::Color::WHITE });
}

/// Une copie du style pour habiller une autre fenêtre pendant que la barre est empruntée.
pub trait Leger {
    fn clone_leger(&self) -> Option<GlassStyle>;
}
impl Leger for Option<GlassStyle> {
    fn clone_leger(&self) -> Option<GlassStyle> {
        self.as_ref().map(|s| GlassStyle { backdrop: s.backdrop.clone(), shadow: s.shadow.clone(), shadow_reach: s.shadow_reach })
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn entre_deux_bords() {
        assert_eq!((entre(5.0, 0.0, 10.0), entre(-5.0, 0.0, 10.0), entre(15.0, 0.0, 10.0)), (5.0, 0.0, 10.0));
        assert_eq!(entre(300.0, 12.0, -80.0), 12.0, "un écran plus étroit que le panneau : collé à gauche, sans s'arrêter");
    }
}
