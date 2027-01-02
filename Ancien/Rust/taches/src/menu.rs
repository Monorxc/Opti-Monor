//! Le menu du clic droit : le nôtre, au même verre que le reste. Une petite fenêtre par niveau, qui ne prend jamais le clavier. Repris de `Rust/explorateur`.
use crate::appli::*;
use crate::toile::{police, r, Police, Toile};
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Ce niveau est à redessiner.
pub const M_PEINDRE: u32 = WM_APP + 1;
/// Autour du menu, dans sa petite fenêtre : la place de son ombre.
pub const OMBRE: f32 = 18.0;
const ROND: f32 = 14.0;
const LIGNE: f32 = 30.0;
const TRAIT: f32 = 9.0;
const BORD: f32 = 6.0;
/// La place des flèches quand le menu dépasse l'écran.
const FLECHE: f32 = 20.0;
const TEXTE: Police = police(13.0, 400);
const PETIT: Police = police(12.0, 400);
const SURVOL: Duration = Duration::from_millis(180);

/// Sans texte : un trait.
#[derive(Clone, Debug)]
pub struct Ligne {
    pub texte: String,
    pub touche: String,
    picto: Option<char>,
    pub fait: Geste,
    pub sous: Vec<Ligne>,
    pub permis: bool,
    pub coche: bool,
}
impl Ligne {
    pub fn trait_() -> Ligne {
        Ligne::nouvelle("", "", '\0', Geste::Rien)
    }
    pub fn nouvelle(texte: &str, touche: &str, picto: char, fait: Geste) -> Ligne {
        Ligne { texte: texte.into(), touche: touche.into(), picto: (picto != '\0').then_some(picto), fait, sous: vec![], permis: true, coche: false }
    }
    pub fn si(self, permis: bool) -> Ligne {
        Ligne { permis, ..self }
    }
    pub fn coche(self, coche: bool) -> Ligne {
        Ligne { coche, ..self }
    }
    pub fn avec(self, sous: Vec<Ligne>) -> Ligne {
        Ligne { sous, ..self }
    }
    fn est_trait(&self) -> bool {
        self.texte.is_empty()
    }
    fn h(&self) -> f32 {
        if self.est_trait() { TRAIT } else { LIGNE }
    }
}
/// Le menu, ou un de ses sous-menus : une petite fenêtre chacun.
pub struct Niveau {
    pub lignes: Vec<Ligne>,
    pub sur: Option<usize>,
    defile: f32,
    /// Gauche, haut, largeur, hauteur, en points de l'écran.
    pub place: [i32; 4],
    /// Celle du niveau d'avant qui l'a ouvert.
    ligne: usize,
    clavier: bool,
    pub fenetre: HWND,
    sale: Cell<bool>,
}
pub struct Menu {
    pub niveaux: Vec<Niveau>,
    coin: (i32, i32),
    /// La partie libre de l'écran : gauche, haut, droite, bas.
    ecran: [i32; 4],
    survol: Option<(usize, Option<usize>, Instant)>,
}
/// La petite fenêtre d'un menu : lui, et son ombre.
pub fn avec_ombre(p: [i32; 4], k: f32) -> [i32; 4] {
    let m = (OMBRE * k).round() as i32;
    [p[0] - m, p[1] - m, p[2] + 2 * m, p[3] + 2 * m]
}
/// Près de la souris, et toujours entier dans l'écran.
fn pres_de((x, y): (i32, i32), (w, h): (i32, i32), e: [i32; 4]) -> [i32; 4] {
    let (w, h) = (w.min(e[2] - e[0]), h.min(e[3] - e[1]));
    let gauche = if x + w > e[2] { x - w } else { x };
    let haut = if y + h > e[3] { y - h } else { y };
    [gauche.clamp(e[0], e[2] - w), haut.clamp(e[1], e[3] - h), w, h]
}
/// À côté de la ligne qui l'ouvre : à droite, sinon à gauche.
fn a_cote(p: [i32; 4], y: i32, (w, h): (i32, i32), e: [i32; 4]) -> [i32; 4] {
    let (w, h) = (w.min(e[2] - e[0]), h.min(e[3] - e[1]));
    let droite = p[0] + p[2] - 3;
    let x = if droite + w > e[2] { p[0] - w + 3 } else { droite };
    [x.clamp(e[0], e[2] - w), y.clamp(e[1], e[3] - h), w, h]
}
impl Niveau {
    fn nouveau(lignes: Vec<Ligne>, ligne: usize, clavier: bool) -> Niveau {
        let mut n = Niveau { lignes, sur: None, defile: 0.0, place: [0; 4], ligne, clavier, fenetre: HWND::default(), sale: Cell::new(false) };
        n.debut();
        n
    }
    fn debut(&mut self) {
        if self.clavier && self.sur.is_none() {
            self.sur = self.lignes.iter().position(|l| !l.est_trait());
        }
    }
    fn hauteur(&self) -> f32 {
        BORD * 2.0 + self.lignes.iter().map(Ligne::h).sum::<f32>()
    }
    /// Le haut de cette ligne, sans le défilement.
    fn y_de(&self, i: usize) -> f32 {
        BORD + self.lignes[..i].iter().map(Ligne::h).sum::<f32>()
    }
    fn deborde(&self, k: f32) -> bool {
        self.place[3] as f32 / k + 0.9 < self.hauteur()
    }
    fn max(&self, k: f32) -> f32 {
        if self.deborde(k) { self.hauteur() - self.place[3] as f32 / k } else { 0.0 }
    }
    fn a(&self, y: f32) -> Option<usize> {
        let mut haut = BORD - self.defile;
        self.lignes.iter().position(|l| {
            haut += l.h();
            y < haut && y >= haut - l.h()
        }).filter(|i| !self.lignes[*i].est_trait())
    }
    fn montrer(&mut self, k: f32) {
        let Some(i) = self.sur else { return };
        let (y, h) = (self.y_de(i), self.place[3] as f32 / k);
        let marge = if self.deborde(k) { FLECHE } else { 0.0 };
        self.defile = self.defile.max(y + LIGNE + marge - h).min((y - marge).max(0.0)).clamp(0.0, self.max(k));
    }
    fn redire(&self) {
        if !self.fenetre.is_invalid() && !self.sale.replace(true) {
            let _ = unsafe { PostMessageW(Some(self.fenetre), M_PEINDRE, WPARAM(0), LPARAM(0)) };
        }
    }
}

impl Appli {
    /// Ouvre ce menu à cet endroit de l'écran.
    pub fn ouvrir_menu(&mut self, lignes: Vec<Ligne>, coin: (i32, i32), ecran: [i32; 4], clavier: bool) {
        self.fermer_menu();
        self.bulle_aide = None;
        self.options = false;
        // Sans trait au début, à la fin, ni deux de suite.
        let mut v: Vec<Ligne> = vec![];
        for l in lignes {
            if !l.est_trait() || v.last().is_some_and(|d| !d.est_trait()) {
                v.push(l);
            }
        }
        if v.last().is_some_and(Ligne::est_trait) {
            v.pop();
        }
        if v.is_empty() {
            return;
        }
        self.menu = Some(Menu { niveaux: vec![Niveau::nouveau(v, 0, clavier)], coin, ecran, survol: None });
        self.placer_menu(0);
        self.minuteur(T_MENU, 60);
        self.tout();
    }
    pub fn fermer_menu(&mut self) {
        if self.menu.take().is_some() {
            self.minuteur(T_MENU, 0);
            self.apres.push(Apres::Bulles);
        }
    }

    // -------------------------------------------------------------- Où et comment ------
    /// Mesure ce niveau, lui donne sa place, et prévient la fenêtre.
    fn placer_menu(&mut self, n: usize) {
        let mut toile = self.toile.take().or_else(|| Toile::nouvelle(self.k).ok());
        let k = self.k;
        if let (Some(m), Some(o)) = (&mut self.menu, &mut toile) {
            o.echelle(k);
            let parent = n.checked_sub(1).map(|p| (m.niveaux[p].place, m.niveaux[p].y_de(m.niveaux[n].ligne) - m.niveaux[p].defile - BORD));
            let x = &mut m.niveaux[n];
            {
                let touche = x.lignes.iter().map(|l| if l.touche.is_empty() { 0.0 } else { o.largeur(&l.touche, PETIT) + 28.0 }).fold(0.0, f32::max);
                let texte = x.lignes.iter().map(|l| o.largeur(&l.texte, TEXTE)).fold(0.0, f32::max);
                let fleche = if x.lignes.iter().any(|l| !l.sous.is_empty()) { 22.0 } else { 0.0 };
                let w = (44.0 + texte + touche.max(fleche) + 20.0).clamp(200.0, 460.0);
                let t = ((w * k).ceil() as i32, (x.hauteur() * k).ceil() as i32);
                x.place = match parent {
                    None => pres_de(m.coin, t, m.ecran),
                    Some((p, y)) => a_cote(p, p[1] + (y * k).round() as i32, t, m.ecran),
                };
                x.montrer(k);
            }
        }
        self.toile = toile;
        self.apres.push(Apres::Bulles);
    }
    /// Peint ce niveau, son ombre autour, et rend la place de l'image : le coin du menu est en 0, 0.
    pub fn peindre_menu(&mut self, n: usize) -> windows::core::Result<RECT> {
        let Some(p) = self.menu.as_ref().and_then(|m| m.niveaux.get(n)).map(|x| {
            x.sale.set(false);
            x.place
        }) else { return Err(windows::core::Error::empty()) };
        let m = (OMBRE * self.k).round() as i32;
        let zone = RECT { left: -m, top: -m, right: p[2] + m, bottom: p[3] + m };
        let mut o = match self.toile.take() {
            Some(x) => x,
            None => Toile::nouvelle(self.k)?,
        };
        o.echelle(self.k);
        let fait = o.commencer(zone);
        if let (Ok(()), Some(m)) = (&fait, &self.menu) {
            if let Some(x) = m.niveaux.get(n) {
                self.dessiner_menu(&mut o, x);
                o.detourer(zone, r(0.0, 0.0, p[2] as f32 / self.k, p[3] as f32 / self.k), ROND, 14.0, if self.teintes.sombre { 0.42 } else { 0.26 });
            }
        }
        self.toile = Some(o);
        fait.map(|()| zone)
    }
    fn dessiner_menu(&self, o: &mut Toile, x: &Niveau) {
        let c = &self.teintes;
        let (w, h) = (x.place[2] as f32 / self.k, x.place[3] as f32 / self.k);
        // Un verre plus clair que tout ce qu'il couvre, d'une seule couleur, avec un fin liseré blanc.
        o.degrade(r(-2.0, -2.0, w + 4.0, h + 4.0), 0.0, c.menu.0, c.menu.1);
        let (deborde, max) = (x.deborde(self.k), x.max(self.k));
        let (haut, bas) = (deborde && x.defile > 0.5, deborde && x.defile < max - 0.5);
        o.decouper(r(0.0, if haut { FLECHE } else { 0.0 }, w, h - if haut { FLECHE } else { 0.0 } - if bas { FLECHE } else { 0.0 }));
        let mut y = BORD - x.defile;
        for (i, l) in x.lignes.iter().enumerate() {
            let z = r(BORD, y, w - BORD * 2.0, l.h());
            y += l.h();
            if !o.visible(z) {
                continue;
            }
            if l.est_trait() {
                o.plein(r(z.x + 8.0, z.y + 4.0, z.w - 16.0, 1.0), 0.0, c.creux);
                continue;
            }
            let encre = if l.permis { c.texte } else { c.texte.a(0.62).sur(c.menu.1) };
            if x.sur == Some(i) {
                o.plein(z.dedans(1.0), 8.0, if l.permis { c.touche } else { c.survol });
            }
            let icone = r(z.x + 4.0, z.y, 28.0, z.h);
            if l.coche {
                o.picto('\u{E73E}', icone, 13.0, encre);
            } else if let Some(p) = l.picto {
                o.picto(p, icone, 14.0, encre);
            }
            let droite = if !l.touche.is_empty() { o.largeur(&l.touche, PETIT) + 16.0 } else if l.sous.is_empty() { 0.0 } else { 22.0 };
            o.texte(&l.texte, r(z.x + 38.0, z.y, z.w - 48.0 - droite, z.h), TEXTE, encre);
            if !l.touche.is_empty() {
                o.texte(&l.touche, r(z.x + 38.0, z.y, z.w - 48.0, z.h), PETIT.droite(), c.texte.a(crate::themes::DOUX));
            } else if !l.sous.is_empty() {
                o.picto('\u{E76C}', r(z.droite() - 26.0, z.y, 20.0, z.h), 10.0, encre);
            }
        }
        o.rendre();
        o.bord(r(0.0, 0.0, w, h), ROND, 1.0, c.lisere.0, c.lisere.1);
        for (oui, p, y) in [(haut, '\u{E70E}', 0.0), (bas, '\u{E70D}', h - FLECHE)] {
            if oui {
                o.picto(p, r(0.0, y, w, FLECHE), 10.0, c.texte);
            }
        }
    }

    // ----------------------------------------------------------- Souris et clavier ------
    /// Ferme les sous-menus au-delà de ce niveau.
    fn replier(&mut self, n: usize) {
        if let Some(m) = self.menu.as_mut().filter(|m| m.niveaux.len() > n + 1) {
            m.niveaux.truncate(n + 1);
            self.apres.push(Apres::Bulles);
        }
    }
    fn deplier(&mut self, n: usize, i: usize, clavier: bool) {
        self.replier(n);
        let Some(m) = &mut self.menu else { return };
        m.niveaux[n].sur = Some(i);
        m.niveaux[n].redire();
        let lignes = m.niveaux[n].lignes[i].sous.clone();
        m.niveaux.push(Niveau::nouveau(lignes, i, clavier));
        self.placer_menu(n + 1);
    }
    /// Un clic, ou Entrée, sur cette ligne.
    pub fn activer(&mut self, n: usize, i: usize, clavier: bool) {
        let Some(m) = &self.menu else { return };
        let Some(l) = m.niveaux.get(n).and_then(|x| x.lignes.get(i)).filter(|l| l.permis && !l.est_trait()) else { return };
        if !l.sous.is_empty() {
            return self.deplier(n, i, clavier);
        }
        let g = l.fait.clone();
        self.fermer_menu();
        self.faire(g);
    }
    /// La souris est là, dans la petite fenêtre `n`. `None` : elle en sort.
    pub fn menu_passer(&mut self, n: usize, y: Option<f32>) {
        let Some(m) = &mut self.menu else { return };
        let Some(x) = m.niveaux.get(n) else { return };
        let ici = y.and_then(|y| x.a(y));
        if m.survol.is_some_and(|s| (s.0, s.1) == (n, ici)) {
            return;
        }
        m.survol = Some((n, ici, Instant::now()));
        // Les lignes qui mènent ici restent allumées.
        for p in 0..n {
            m.niveaux[p].sur = Some(m.niveaux[p + 1].ligne);
            m.niveaux[p].redire();
        }
        let ouverte = m.niveaux.get(n + 1).map(|x| x.ligne);
        m.niveaux[n].sur = ici.or(ouverte);
        m.niveaux[n].redire();
    }
    pub fn menu_cliquer(&mut self, n: usize, y: f32) {
        let Some(x) = self.menu.as_ref().and_then(|m| m.niveaux.get(n)) else { return };
        let h = x.place[3] as f32 / self.k;
        if x.deborde(self.k) && (y < FLECHE && x.defile > 0.5 || y > h - FLECHE && x.defile < x.max(self.k) - 0.5) {
            return self.menu_roulette(n, if y < FLECHE { 1.0 } else { -1.0 });
        }
        if let Some(i) = x.a(y) {
            self.activer(n, i, false);
        }
    }
    pub fn menu_roulette(&mut self, n: usize, crans: f32) {
        let k = self.k;
        self.replier(n);
        if let Some(x) = self.menu.as_mut().and_then(|m| m.niveaux.get_mut(n)) {
            x.defile = (x.defile - crans * LIGNE * 3.0).clamp(0.0, x.max(k));
            x.redire();
        }
    }
    /// Régulièrement, tant qu'un menu est ouvert : ce qui est survolé s'ouvre, et c'est tout.
    pub fn menu_minuterie(&mut self) {
        if self.menu.is_none() {
            return self.minuteur(T_MENU, 0);
        }
        let Some((n, i, quand)) = self.menu.as_ref().and_then(|m| m.survol) else { return };
        if quand.elapsed() < SURVOL {
            return;
        }
        let Some(x) = self.menu.as_ref().and_then(|m| m.niveaux.get(n)) else { return };
        // Sorti du menu, ou sur un trait : ce qui est ouvert le reste.
        let Some(i) = i.filter(|i| *i < x.lignes.len()) else { return };
        let ouverte = self.menu.as_ref().and_then(|m| m.niveaux.get(n + 1)).map(|x| x.ligne);
        if !x.lignes[i].sous.is_empty() && x.lignes[i].permis {
            if ouverte != Some(i) {
                self.deplier(n, i, false);
            }
        } else if ouverte.is_some() {
            self.replier(n);
        }
    }
    /// Le clavier est au menu tant qu'il est ouvert.
    pub fn menu_touche(&mut self, v: VIRTUAL_KEY) {
        let k = self.k;
        let Some(m) = &mut self.menu else { return };
        let n = m.niveaux.iter().rposition(|x| x.sur.is_some()).unwrap_or(0);
        let x = &mut m.niveaux[n];
        let utiles: Vec<usize> = (0..x.lignes.len()).filter(|i| !x.lignes[*i].est_trait()).collect();
        let ici = x.sur.and_then(|s| utiles.iter().position(|u| *u == s));
        let u = utiles.len();
        match v {
            VK_DOWN | VK_UP | VK_HOME | VK_END | VK_TAB if u > 0 => {
                let p = match (v, ici) {
                    (VK_END, _) | (VK_UP, None) => u - 1,
                    (VK_HOME, _) | (_, None) => 0,
                    (VK_UP, Some(p)) => (p + u - 1) % u,
                    (_, Some(p)) => (p + 1) % u,
                };
                self.menu_aller(n, utiles[p]);
            }
            VK_RIGHT | VK_RETURN => {
                if let Some(i) = x.sur {
                    if v == VK_RETURN || !x.lignes[i].sous.is_empty() {
                        self.activer(n, i, true);
                    }
                }
            }
            VK_LEFT if m.niveaux.len() > 1 => {
                let p = n.saturating_sub(1);
                self.replier(p);
            }
            VK_ESCAPE if m.niveaux.len() > 1 => {
                let p = m.niveaux.len() - 2;
                self.replier(p);
            }
            VK_ESCAPE | VK_MENU | VK_F10 => self.fermer_menu(),
            _ => {}
        }
        if let Some(x) = self.menu.as_mut().and_then(|m| m.niveaux.last_mut()) {
            x.montrer(k);
            x.redire();
        }
    }
    /// Une lettre : la ligne suivante qui commence ainsi. Elle n'est pas lancée : Entrée le fait.
    pub fn menu_lettre(&mut self, c: &str) {
        let c = crate::appli::plat(c);
        let Some(m) = &self.menu else { return };
        let n = m.niveaux.iter().rposition(|x| x.sur.is_some()).unwrap_or(0);
        let x = &m.niveaux[n];
        let u = x.lignes.len();
        let depart = x.sur.map_or(0, |s| s + 1);
        let trouve = (0..u).map(|d| (depart + d) % u).find(|i| {
            x.lignes[*i].permis && crate::appli::plat(&x.lignes[*i].texte).starts_with(&c)
        });
        if let Some(i) = trouve {
            self.menu_aller(n, i);
        }
    }
    fn menu_aller(&mut self, n: usize, i: usize) {
        let k = self.k;
        self.replier(n);
        if let Some(m) = &mut self.menu {
            // La souris immobile ne reprend pas la main.
            m.survol = None;
            m.niveaux[n].sur = Some(i);
            m.niveaux[n].montrer(k);
            m.niveaux[n].redire();
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn jamais_hors_de_l_ecran() {
        let e = [0, 0, 1000, 800];
        assert_eq!(pres_de((990, 790), (200, 300), e), [790, 490, 200, 300]);
        assert_eq!(pres_de((10, 10), (200, 900), e), [10, 0, 200, 800]);
        assert_eq!(a_cote([790, 490, 200, 300], 700, (250, 200), e), [543, 600, 250, 200]);
        assert_eq!(a_cote([100, 100, 200, 300], 150, (250, 200), e), [297, 150, 250, 200]);
    }
}
