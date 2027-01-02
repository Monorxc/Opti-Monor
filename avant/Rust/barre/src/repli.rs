//! Repliée : quand une fenêtre passe dessous, les îlots se rejoignent en un petit trait de verre au milieu du bord de l'écran.
//! La souris au bord, un clic sur le trait, la touche Windows, un fichier qu'on y tire ou un programme qui appelle les rouvrent.
//! Une fois repliée, aucune minuterie ne tourne : c'est la souris qui réveille, en touchant une bande de deux pixels.
use crate::barre::{Barre, Cible, ARRETEES, DEVANT_ELLE};
use crate::panneau::Croquis;
use crate::reglages::{Champ, Genre};
use crate::{fenetres, remplacer, T_DEPOT, T_GUET};
use smooth_compose::glass::{self, Shape};
use smooth_shapes::{rect, Rect};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::POINT;

/// Le trait, en unités : sa longueur, son épaisseur, et ce qui le sépare du bord.
const LONG: f32 = 132.0;
const EPAIS: f32 = 6.0;
const BORD: f32 = 4.0;
/// La bande qui réveille, en pixels, et le temps qu'il faut y rester : passer au bord ou cliquer en bas d'une fenêtre n'ouvre rien.
const BANDE: f32 = 2.0;
const ATTENTE: Duration = Duration::from_millis(110);
/// Ouverte par un programme qui appelle, elle le reste ce temps-là.
const APPEL: Duration = Duration::from_secs(5);

/// Ce que devient la barre quand une fenêtre passe dessous (`Champ::Cacher`).
pub const RESTE: i32 = 0;
pub const TOUJOURS_CACHEE: i32 = 1;
pub const S_EFFACE: i32 = 2;
pub const SE_REPLIE: i32 = 3;
/// Personne n'a choisi : elle se replie à la place de celle de Windows, et ne change rien à côté d'elle.
pub const AU_CHOIX: i32 = 4;

/// Les possibilités, dans l'ordre des réglages : croquis, nom, `Champ::Cacher`, `Champ::Fenetres`.
pub const FACONS: [(Croquis, &str, i32, i32); 6] = [
    (Croquis::Repliee, "Se replie", SE_REPLIE, 0),
    (Croquis::Flotte, "Reste devant", RESTE, 0),
    (Croquis::Arretee, "Arrête la fenêtre", RESTE, ARRETEES),
    (Croquis::Derriere, "Passe derrière", RESTE, DEVANT_ELLE),
    (Croquis::Effacee, "S'efface", S_EFFACE, 0),
    (Croquis::Cachee, "Toujours cachée", TOUJOURS_CACHEE, 0),
];

#[derive(Default)]
pub struct Repli {
    /// L'îlot devenu le trait, dans `Barre::iles`.
    pub trait_de: Option<usize>,
    /// Elle se rouvre : tous les îlots glissent, même de peu.
    pub ouvre: bool,
    /// La souris est au bord : on regarde si elle y reste.
    guette: bool,
    depuis: Option<Instant>,
    appel: Option<Instant>,
    /// Un fichier est tiré au-dessus de la barre, et ce qu'il survole.
    depot: Option<Option<Cible>>,
}

/// Ce qui est vraiment fait, d'après le choix et la barre de Windows.
fn facon(choix: i32, a_la_place: bool, fenetres: i32) -> i32 {
    match choix {
        AU_CHOIX if a_la_place && fenetres == 0 => SE_REPLIE,
        AU_CHOIX => RESTE,
        c => c,
    }
}

impl Barre {
    pub fn facon(&self) -> i32 {
        facon(self.reglages.de(Champ::Cacher), remplacer::actif(), self.reglages.de(Champ::Fenetres))
    }
    pub fn repliee(&self) -> bool {
        self.retiree && self.repli.trait_de.is_some()
    }
    /// Le trait, dans la fenêtre de la barre.
    pub fn le_trait(&self) -> Shape {
        let k = self.k;
        let (l, h, d) = ((LONG * k).round(), (EPAIS * k).round().max(5.0), (BORD * k).round());
        let y = if self.reglages.oui(Champ::Haut) { d } else { self.dim.1 - d - h };
        Shape { rect: rect(((self.dim.0 - l) / 2.0).round(), y, l, h), radius: h / 2.0 }
    }
    /// Là où un clic l'ouvre, puis la bande du bord.
    pub fn prises_du_trait(&self) -> Vec<(Rect, f32)> {
        let (t, k) = (self.le_trait().rect, self.k);
        let haut = self.reglages.oui(Champ::Haut);
        let bas_du_trait = if haut { t.bottom() + 4.0 * k } else { self.dim.1 };
        let y = if haut { 0.0 } else { t.y - 4.0 * k };
        let mut v = vec![(rect(t.x - 10.0 * k, y, t.w + 20.0 * k, bas_du_trait - y), 0.0)];
        // Dès que la souris touche la bande, elle s'enlève : un clic va toujours à la fenêtre d'en dessous.
        if !self.repli.guette || self.repli.depot.is_some() {
            v.push((rect(0.0, if haut { 0.0 } else { self.dim.1 - BANDE }, self.dim.0, BANDE), 0.0));
        }
        v
    }
    fn au_trait(&self, p: POINT) -> bool {
        let (x, y) = ((p.x - self.coin.0) as f32 + 0.5, (p.y - self.coin.1) as f32 + 0.5);
        let haut = self.reglages.oui(Champ::Haut);
        let bande = rect(0.0, if haut { 0.0 } else { self.dim.1 - BANDE }, self.dim.0, BANDE);
        bande.contains(x, y) || self.prises_du_trait()[0].0.contains(x, y)
    }
    /// Une fenêtre passe-t-elle sous un îlot ?
    pub fn un_ilot_couvert(&self) -> bool {
        let coin = (self.coin.0 as f32, self.coin.1 as f32);
        self.iles.iter().filter(|i| !i.genres.is_empty()).any(|i| Barre::couvert(&self.dessous, i.place.inset(0.0, 2.0), coin))
    }
    /// On s'en sert encore : la souris est sur un îlot ou au bord, un programme vient d'appeler, un fichier passe.
    pub fn trait_occupe(&self, p: POINT) -> bool {
        let (x, y) = ((p.x - self.coin.0) as f32, (p.y - self.coin.1) as f32);
        let marge = 14.0 * self.k;
        self.repli.depot.is_some()
            || self.repli.appel.is_some_and(|a| a.elapsed() < APPEL)
            || self.au_trait(p)
            || self.iles.iter().filter(|i| !i.genres.is_empty()).any(|i| self.prise_de(i.place).inset(-marge, -marge).contains(x, y))
    }

    /// Les îlots se rejoignent. L'un d'eux devient le trait, les autres s'effacent en allant vers lui : jamais de verre sur du verre.
    pub fn replier(&mut self, doux: bool) -> Result<()> {
        let but = self.le_trait();
        let milieu = but.rect.cx();
        let ecart = |i: &crate::barre::Ile| (i.place.cx() - milieu).abs();
        let Some(t) = (0..self.iles.len()).filter(|n| !self.iles[*n].genres.is_empty()).min_by(|a, b| ecart(&self.iles[*a]).total_cmp(&ecart(&self.iles[*b]))) else { return Ok(()) };
        self.repli.trait_de = Some(t);
        let ressort = self.mouvement.retreat().filter(|_| doux);
        let vite = |ms: u64| Duration::from_millis(if ressort.is_some() { ms } else { 0 });
        for i in &self.ilots {
            glass::fade(&i.verre.root, None, 0.0, vite(90), Duration::ZERO)?;
        }
        let haut = self.reglages.oui(Champ::Haut);
        for (n, i) in self.iles.iter_mut().enumerate().filter(|(_, i)| !i.genres.is_empty()) {
            i.verre.lift(0.0, ressort)?;
            if n == t {
                i.verre.set_anchor(0.5, if haut { 0.0 } else { 1.0 })?;
                i.bord.oublier();
                i.verre.move_to(but, ressort)?;
                continue;
            }
            i.bord.effacer()?;
            let (l, h) = ((i.place.w * 0.4).round().max(but.rect.h), (but.rect.h * 2.0).round());
            let x = i.place.cx() + (milieu - i.place.cx()) * 0.45;
            let y = if haut { but.rect.y } else { but.rect.bottom() - h };
            i.verre.move_to(Shape { rect: rect((x - l / 2.0).round(), y, l, h), radius: h / 2.0 }, ressort)?;
            glass::fade(&i.verre.root, None, 0.0, vite(140), Duration::ZERO)?;
        }
        self.eclairer()
    }
    /// Chaque îlot repart de là où il est, même au milieu du repli.
    pub fn deplier(&mut self, doux: bool) -> Result<()> {
        if self.repli.trait_de.take().is_none() {
            return Ok(());
        }
        (self.repli.guette, self.repli.depuis) = (false, None);
        let doux = doux && !self.mouvement.reduced;
        self.repli.ouvre = true;
        let r = self.ranger(doux);
        self.repli.ouvre = false;
        r?;
        let temps = |ms: u64| Duration::from_millis(if doux { ms } else { 0 });
        for i in &self.iles {
            if !i.genres.is_empty() {
                if !doux {
                    i.verre.move_to(i.verre.target(), None)?;
                }
                glass::fade(&i.verre.root, None, 1.0, temps(110), Duration::ZERO)?;
            }
        }
        // Le contenu arrive quand son verre est presque en place ; d'un bord à l'autre de l'écran, le verre y est déjà.
        let (vite, apres) = if self.collee() { (80, 0) } else { (140, 70) };
        for i in self.ilots.iter().filter(|i| i.place.w > 0.0) {
            glass::fade(&i.verre.root, None, 1.0, temps(vite), temps(apres))?;
        }
        Ok(())
    }

    /// La souris vient de toucher le trait ou la bande du bord.
    pub fn frolee(&mut self) -> Result<()> {
        if !std::mem::replace(&mut self.repli.guette, true) {
            self.repli.depuis = Some(Instant::now());
            self.prendre_la_souris();
            self.compter(T_GUET, 30);
        }
        Ok(())
    }
    /// Y est-elle encore ? Ne tourne que pendant qu'elle y est.
    pub fn guetter_au_trait(&mut self) -> Result<()> {
        let p = self.pointeur();
        if !self.au_trait(p) {
            (self.repli.guette, self.repli.depuis) = (false, None);
            self.arreter(T_GUET);
            self.prendre_la_souris();
            return Ok(());
        }
        // Un bouton tenu : on choisit du texte, ou on tire une fenêtre ou un ascenseur.
        if self.repli.depot.is_none() && self.bouton_tenu() {
            self.repli.depuis = None;
            return Ok(());
        }
        if self.repli.depuis.get_or_insert_with(Instant::now).elapsed() >= ATTENTE { self.revenir_au_bord(true) } else { Ok(()) }
    }
    /// Un programme réclame l'attention : elle s'ouvre un moment, s'il est dans cette barre.
    pub fn appelee_par(&mut self, f: isize) -> Result<()> {
        if self.repliee() && self.entrees.iter().any(|e| e.fenetres.contains(&f)) {
            self.repli.appel = Some(Instant::now());
            return self.revenir_au_bord(true);
        }
        Ok(())
    }

    /// Un fichier est tiré au-dessus de la barre, ou n'y est plus. Repliée, elle s'ouvre ; sur un programme, sa fenêtre vient devant pour le recevoir.
    pub fn tiree(&mut self, p: Option<POINT>) -> Result<()> {
        let Some(p) = p else {
            self.repli.depot = None;
            self.arreter(T_DEPOT);
            return Ok(());
        };
        if self.repliee() {
            self.repli.depot = Some(None);
            return self.frolee();
        }
        let c = self.programme_sous(p);
        if self.repli.depot != Some(c) {
            self.repli.depot = Some(c);
            match c {
                Some(_) => self.compter(T_DEPOT, 500),
                None => self.arreter(T_DEPOT),
            }
        }
        Ok(())
    }
    fn programme_sous(&self, p: POINT) -> Option<Cible> {
        let (x, y) = ((p.x - self.coin.0) as f32, (p.y - self.coin.1) as f32);
        let i = self.ilot(Genre::Programmes).place;
        if i.w == 0.0 || !self.prise_de(i).contains(x, y) {
            return None;
        }
        let x = (x - i.x) / self.k;
        self.plan.cases.iter().position(|c| x >= c.0 && x < c.0 + c.1).map(Cible::Programme)
    }
    pub fn devant_pour_deposer(&mut self) -> Result<()> {
        self.arreter(T_DEPOT);
        if let Some(Some(Cible::Programme(n))) = self.repli.depot {
            if let Some(f) = self.entrees.get(n).and_then(|e| e.fenetres.first().copied()) {
                return self.mettre_devant(f);
            }
        }
        Ok(())
    }
}

/// Le bureau est levé devant les fenêtres (Windows + D) : aucune ne compte.
pub fn sans_fenetre(devant: windows::Win32::Foundation::HWND, s: &crate::surface::Surface) -> bool {
    fenetres::est_le_bureau(devant) && s.bureau_leve()
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn le_choix_de_chacun() {
        assert_eq!(facon(AU_CHOIX, true, 0), SE_REPLIE, "à la place de celle de Windows, sans rien avoir choisi");
        assert_eq!(facon(AU_CHOIX, false, 0), RESTE, "à côté d'elle, comme avant");
        assert_eq!(facon(AU_CHOIX, true, 1), RESTE, "les fenêtres s'arrêtent à elle : rien à replier");
        for c in [RESTE, TOUJOURS_CACHEE, S_EFFACE, SE_REPLIE] {
            assert!([true, false].iter().all(|a| facon(c, *a, 0) == c), "un choix reste un choix");
        }
    }
}
