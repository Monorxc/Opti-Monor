//! Le panneau : où est chaque ligne, comment elle se dessine, ce qui est sous la souris.
use crate::modele::*;
use crate::langue::tf;
use crate::toile::*;
use windows::core::w;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::*;

pub const LARGEUR: i32 = 408;
const BORD: i32 = 12;
const G0: i32 = 62;
const G1: i32 = LARGEUR - 102;
/// Le bouton du bout de ligne : la sortie d'une application, ou la fenêtre « Son » pour l'appareil par défaut.
const S0: i32 = LARGEUR - BORD - 38;
/// La ligne du bas, qui ne défile pas.
const PIED: i32 = 32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cible {
    Appareil(usize),
    /// La ligne d'un programme, désignée par sa première sortie.
    App(usize, usize),
    /// « Tout afficher », en bas.
    Pied,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Partie {
    Bouton,
    Glissiere,
    Droite,
    Reste,
}

/// Où sont la souris et le clavier.
#[derive(Clone, Copy, Default)]
pub struct Mains {
    pub survol: Option<(Cible, Partie)>,
    pub tenu: Option<Cible>,
    pub clavier: Option<Cible>,
    /// La barre de défilement est tenue.
    pub barre: bool,
}

pub struct Couleurs {
    pub fond: u32,
    carte: u32,
    bord: u32,
    texte: u32,
    doux: u32,
    piste: u32,
    survol: u32,
    pouce: u32,
    accent: u32,
}

impl Couleurs {
    pub fn new(clair: bool, accent: u32) -> Couleurs {
        if clair {
            Couleurs { fond: 0xF3F3F3, carte: 0xFFFFFF, bord: 0xE3E3E3, texte: 0x1A1A1A, doux: 0x5D5D5D, piste: 0xC4C4C4, survol: 0xEAEAEA, pouce: 0xFFFFFF, accent }
        } else {
            Couleurs { fond: 0x202020, carte: 0x2A2A2A, bord: 0x353535, texte: 0xFFFFFF, doux: 0xB4B4B4, piste: 0x555555, survol: 0x3A3A3A, pouce: 0x454545, accent: eclaircir(accent) }
        }
    }
}

/// Sur fond sombre, une couleur trop foncée ne se voit plus.
fn eclaircir(c: u32) -> u32 {
    let (r, g, b) = ((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32);
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let k = ((150.0 - lum) / 255.0).clamp(0.0, 0.6);
    let f = |x: f32| (x + (255.0 - x) * k) as u32;
    f(r) << 16 | f(g) << 8 | f(b)
}

struct Ligne {
    cible: Cible,
    y: i32,
    h: i32,
    droite: bool,
}

pub struct Panneau {
    lignes: Vec<Ligne>,
    cartes: Vec<(i32, i32)>,
    /// Tout le contenu, puis ce qu'on en voit ; sans la ligne du bas.
    contenu: i32,
    visible: i32,
    /// De combien le contenu est remonté.
    defil: i32,
    pub hauteur: i32,
    pub ech: f32,
    texte: HFONT,
    gras: HFONT,
    chiffre: HFONT,
    pub couleurs: Couleurs,
    signes: [Option<Icone>; 7],
    roue: Option<Icone>,
    /// Enceintes, casque, casque avec micro, écran : en gris (sortie par défaut), puis en couleur (sortie choisie).
    sorties: [[Option<Icone>; 4]; 2],
}

impl Drop for Panneau {
    fn drop(&mut self) {
        for f in [self.texte, self.gras, self.chiffre] {
            let _ = unsafe { DeleteObject(f.into()) };
        }
    }
}

impl Panneau {
    pub fn new(ech: f32, couleurs: Couleurs) -> Panneau {
        let p = |t: f32| (t * ech).round() as i32;
        let (nom, c) = (w!("Segoe UI Variable Text"), couleurs.texte);
        let signes = ['\u{E74F}', '\u{E993}', '\u{E994}', '\u{E995}', '\u{E720}', '\u{EC54}', '\u{E7F4}'].map(|s| signe(s, p(18.0), c));
        let sorties = [couleurs.doux, couleurs.accent].map(|c| ['\u{E7F5}', '\u{E7F6}', '\u{E95B}', '\u{E7F4}'].map(|s| signe(s, p(16.0), c)));
        let roue = signe('\u{E713}', p(16.0), couleurs.doux);
        Panneau { lignes: vec![], cartes: vec![], contenu: 0, visible: 0, defil: 0, hauteur: 0, ech, texte: police(nom, p(12.0), 400), gras: police(nom, p(13.0), 600), chiffre: police(nom, p(14.0), 400), couleurs, signes, roue, sorties }
    }

    fn p(&self, v: i32) -> i32 {
        (v as f32 * self.ech).round() as i32
    }
    pub fn cote_icone(&self) -> i32 {
        self.p(24)
    }

    /// Place les lignes. `max` : hauteur disponible à l'écran, en pixels. Au-delà, le contenu défile.
    pub fn ranger(&mut self, a: &[Appareil], vue: &Vue, max: i32) {
        let apps: i32 = vue.blocs.iter().map(|b| b.1.len() as i32).sum();
        let fixe = vue.blocs.len() as i32 * (58 + 8 + BORD) + BORD + PIED;
        let place = (max as f32 / self.ech) as i32;
        let h = if apps == 0 { 48 } else { ((place - fixe) / apps).clamp(34, 48) };
        (self.lignes, self.cartes) = (vec![], vec![]);
        let mut y = BORD;
        for (i, rangs) in &vue.blocs {
            let debut = y;
            self.lignes.push(Ligne { cible: Cible::Appareil(*i), y, h: 58, droite: *i == 0 && !a[*i].entree });
            y += 58;
            for r in rangs {
                let (i, j) = r.membres[0];
                self.lignes.push(Ligne { cible: Cible::App(i, j), y, h, droite: a[i].apps[j].dirigeable });
                y += h;
            }
            y += if rangs.is_empty() { 0 } else { 8 };
            self.cartes.push((debut, y - debut));
            y += BORD;
        }
        if vue.blocs.is_empty() {
            y = 72;
        }
        self.contenu = y;
        self.hauteur = (y + PIED).min(place);
        self.visible = self.hauteur - PIED;
        self.defiler(0);
    }

    pub fn deborde(&self) -> bool {
        self.contenu > self.visible
    }
    /// Remonte ou descend le contenu. Vrai s'il a bougé.
    pub fn defiler(&mut self, d: i32) -> bool {
        let but = (self.defil + d).clamp(0, (self.contenu - self.visible).max(0));
        std::mem::replace(&mut self.defil, but) != but
    }
    /// Amène une ligne à l'écran, pour le clavier.
    pub fn reveler(&mut self, c: Cible) -> bool {
        let Some((y, h)) = self.lignes.iter().find(|l| l.cible == c).map(|l| (l.y, l.h)) else { return false };
        let d = (y - BORD - self.defil).min(0) + (y + h + BORD - self.defil - self.visible).max(0);
        self.defiler(d)
    }
    /// Où est une ligne dans la fenêtre, en points : sert à la garder en place quand une autre arrive.
    pub fn repere(&self, c: Cible) -> Option<i32> {
        self.lignes.iter().find(|l| l.cible == c).map(|l| l.y - self.defil)
    }
    pub fn premiere(&self) -> Option<Cible> {
        self.lignes.iter().find(|l| l.y >= self.defil && matches!(l.cible, Cible::App(..))).map(|l| l.cible)
    }

    pub fn cibles(&self) -> Vec<Cible> {
        self.lignes.iter().map(|l| l.cible).chain([Cible::Pied]).collect()
    }

    /// La barre de défilement, dans la marge de droite : (haut, hauteur) de sa poignée, en points.
    fn poignee(&self) -> Option<(f32, f32)> {
        self.deborde().then(|| {
            let (v, c) = (self.visible as f32 - 2.0 * BORD as f32, self.contenu as f32);
            let h = (v * self.visible as f32 / c).max(28.0);
            (BORD as f32 + (v - h) * self.defil as f32 / (c - self.visible as f32), h)
        })
    }
    pub fn dans_barre(&self, x: i32, y: i32) -> bool {
        self.deborde() && x as f32 / self.ech >= (LARGEUR - BORD) as f32 && ((y as f32 / self.ech) as i32) < self.visible
    }
    /// Met le milieu de la poignée sous la souris.
    pub fn tirer_barre(&mut self, y: i32) -> bool {
        let Some((_, h)) = self.poignee() else { return false };
        let k = (y as f32 / self.ech - BORD as f32 - h / 2.0) / (self.visible as f32 - 2.0 * BORD as f32 - h).max(1.0);
        let but = (k.clamp(0.0, 1.0) * (self.contenu - self.visible) as f32).round() as i32;
        self.defiler(but - self.defil)
    }

    /// Ce qui est à cet endroit (en pixels).
    pub fn sous(&self, x: i32, y: i32) -> Option<(Cible, Partie)> {
        let (x, y) = ((x as f32 / self.ech) as i32, (y as f32 / self.ech) as i32);
        if !(BORD..LARGEUR - BORD).contains(&x) || y < 0 {
            return None;
        }
        if y >= self.visible {
            return (y < self.hauteur).then_some((Cible::Pied, Partie::Bouton));
        }
        let y = y + self.defil;
        let l = self.lignes.iter().find(|l| y >= l.y && y < l.y + l.h)?;
        let partie = match x {
            x if x < G0 - 12 => Partie::Bouton,
            x if x <= G1 + 12 => Partie::Glissiere,
            x if x >= S0 && l.droite => Partie::Droite,
            _ => Partie::Reste,
        };
        Some((l.cible, partie))
    }

    /// La place du bouton de droite d'une ligne, en pixels.
    pub fn bouton(&self, c: Cible) -> Option<RECT> {
        let l = self.lignes.iter().find(|l| l.cible == c && l.droite)?;
        let haut = l.y - self.defil + l.h / 2 - 16;
        Some(RECT { left: self.p(S0), top: self.p(haut), right: self.p(S0 + 32), bottom: self.p(haut + 32) })
    }

    /// La bande d'une ligne, en pixels ; rien si elle est hors de vue.
    pub fn bande(&self, c: Cible) -> Option<RECT> {
        let (haut, bas) = if c == Cible::Pied {
            (self.visible, self.hauteur)
        } else {
            let l = self.lignes.iter().find(|l| l.cible == c)?;
            ((l.y - self.defil).max(0), (l.y + l.h - self.defil).min(self.visible))
        };
        (haut < bas).then(|| RECT { left: 0, top: self.p(haut), right: self.p(LARGEUR), bottom: self.p(bas) })
    }

    pub fn valeur(&self, x: i32) -> f32 {
        ((x as f32 / self.ech - G0 as f32) / (G1 - G0) as f32).clamp(0.0, 1.0)
    }

    /// Dessine tout, ou seulement la bande d'une ligne : l'image est la même.
    pub fn dessiner(&self, t: &mut Toile, a: &[Appareil], vue: &Vue, m: &Mains, seule: Option<Cible>) {
        let (c, e) = (&self.couleurs, self.ech);
        let f = |v: f32| v * e;
        let zone = match seule {
            Some(s) => match self.bande(s) {
                Some(z) => z,
                None => return,
            },
            None => RECT { left: 0, top: 0, right: t.l, bottom: t.h },
        };
        t.limiter(Some(zone));
        t.fond(c.fond);
        if zone.bottom > self.p(self.visible) {
            self.dessiner_pied(t, vue, m);
        }
        t.limiter(Some(RECT { bottom: zone.bottom.min(self.p(self.visible)), ..zone }));
        if zone.top < self.p(self.visible) {
            self.dessiner_lignes(t, a, vue, m, seule);
            t.limiter(Some(RECT { bottom: zone.bottom.min(self.p(self.visible)), ..zone }));
            if let Some((y, h)) = self.poignee() {
                let l = if m.barre { 6.0 } else { 4.0 };
                t.rond(f(LARGEUR as f32 - 6.0 - l / 2.0), f(y), f(l), f(h), f(l / 2.0), c.piste, 1.0);
            }
        }
        t.limiter(None);
    }

    fn dessiner_pied(&self, t: &mut Toile, vue: &Vue, m: &Mains) {
        let (c, e) = (&self.couleurs, self.ech);
        let vif = m.survol.is_some_and(|s| s.0 == Cible::Pied) || m.clavier == Some(Cible::Pied);
        let r = RECT { left: self.p(BORD), top: self.p(self.visible), right: self.p(LARGEUR - BORD), bottom: self.p(self.hauteur - 8) };
        if vif {
            t.rond(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, 6.0 * e, c.survol, 1.0);
        }
        let texte = if vue.tout { crate::langue::t("Seulement ce qui joue") } else { crate::langue::t("Tout afficher") };
        t.texte(texte, self.texte, if vif { c.texte } else { c.doux }, r, DT_CENTER);
    }

    fn dessiner_lignes(&self, t: &mut Toile, a: &[Appareil], vue: &Vue, m: &Mains, seule: Option<Cible>) {
        let (e, c) = (self.ech, &self.couleurs);
        let (survol, tenu, clavier) = (m.survol, m.tenu, m.clavier);
        let f = |v: f32| v * e;
        let defil = self.defil as f32;
        if vue.blocs.is_empty() {
            let r = RECT { left: 0, top: 0, right: t.l, bottom: self.p(self.visible) };
            let texte = if a.is_empty() { crate::langue::t("Aucun appareil audio branché") } else { crate::langue::t("Aucune sortie audio") };
            t.texte(texte, self.gras, c.doux, r, DT_CENTER);
            return;
        }
        for (y, h) in &self.cartes {
            let y = *y as f32 - defil;
            t.rond(f(BORD as f32), f(y), f((LARGEUR - 2 * BORD) as f32), f(*h as f32), f(8.0), c.bord, 1.0);
            t.rond(f(BORD as f32) + 1.0, f(y) + 1.0, f((LARGEUR - 2 * BORD) as f32) - 2.0, f(*h as f32) - 2.0, f(7.0), c.carte, 1.0);
        }
        for l in &self.lignes {
            if seule.is_some_and(|s| s != l.cible) || l.y + l.h <= self.defil || l.y >= self.defil + self.visible {
                continue;
            }
            // Chaque ligne reste dans sa bande : aux tailles d'écran comme 125 %, un bord adouci mordrait sur la voisine.
            t.limiter(self.bande(l.cible));
            let nom;
            let (nom, vol, muet, pic, grand, la) = match l.cible {
                Cible::Appareil(i) => (court(&a[i].nom), a[i].vol, a[i].muet, a[i].pic, true, true),
                Cible::App(i, j) => {
                    let y = &a[i].apps[j];
                    let membres = vue.rang((i, j)).map_or(&[][..], |r| &r.membres[..]);
                    let pic = membres.iter().map(|(i, j)| a[*i].apps[*j].pic).fold(0.0, f32::max);
                    // Une ligne qui règle plusieurs sorties le dit.
                    nom = if membres.len() > 1 { tf("%1 · %2 sorties", &[&y.nom, &membres.len().to_string()]) } else { y.nom.clone() };
                    (nom.as_str(), y.vol, y.muet, pic, false, membres.iter().any(|(i, j)| a[*i].apps[*j].la))
                }
                Cible::Pied => continue,
            };
            let haut_ligne = l.y as f32 - defil;
            let milieu = haut_ligne + l.h as f32 / 2.0;
            if clavier == Some(l.cible) {
                t.rond(f(BORD as f32 + 3.0), f(haut_ligne + 3.0), f((LARGEUR - 2 * BORD) as f32 - 6.0), f(l.h as f32 - 6.0), f(6.0), c.survol, 0.7);
            }
            // Le bouton : l'image de l'application, ou le haut-parleur. Un clic coupe le son.
            let (bx, by) = (16.0, milieu - 18.0);
            if survol == Some((l.cible, Partie::Bouton)) {
                let cote = 36.0f32.min(l.h as f32);
                t.rond(f(bx + 18.0 - cote / 2.0), f(milieu - cote / 2.0), f(cote), f(cote), f(6.0), c.survol, 1.0);
            }
            let voile = if muet || !la { 0.35 } else { 1.0 };
            let image = match l.cible {
                Cible::Appareil(i) if a[i].entree => self.signes[if muet { 5 } else { 4 }].as_ref(),
                Cible::Appareil(_) => self.signes[if muet { 0 } else { crans(vol) }].as_ref(),
                Cible::App(i, j) if a[i].apps[j].systeme => self.signes[6].as_ref(),
                Cible::App(i, j) => a[i].apps[j].icone.as_deref(),
                Cible::Pied => None,
            };
            match image {
                Some(k) => t.icone(f(bx + 18.0) as i32 - k.cote / 2, f(by + 18.0) as i32 - k.cote / 2, k, if grand { 1.0 } else { voile }),
                None => t.rond(f(bx + 8.0), f(by + 8.0), f(20.0), f(20.0), f(5.0), c.piste, voile),
            }
            if muet && !grand {
                if let Some(k) = &self.signes[0] {
                    t.icone(f(bx + 18.0) as i32 - k.cote / 2, f(by + 18.0) as i32 - k.cote / 2, k, 1.0);
                }
            }
            // Le nom, au-dessus de la glissière.
            let haut = milieu - if grand { 20.0 } else { 17.0 };
            let r = RECT { left: f(G0 as f32) as i32, top: f(haut) as i32, right: f(G1 as f32 + 8.0) as i32, bottom: f(haut + 18.0) as i32 };
            t.texte(nom, if grand { self.gras } else { self.texte }, if grand { c.texte } else { c.doux }, r, DT_LEFT | DT_END_ELLIPSIS);
            // La glissière : piste, volume, niveau du son en train de jouer.
            let (gx, gl, gy) = (G0 as f32, (G1 - G0) as f32, milieu + if grand { 11.0 } else { 9.0 });
            t.rond(f(gx), f(gy - 2.0), f(gl), f(4.0), f(2.0), c.piste, 1.0);
            let plein = if muet || !la { c.doux } else { c.accent };
            t.rond(f(gx), f(gy - 2.0), f(gl * vol), f(4.0), f(2.0), plein, if muet || !la { 0.5 } else { 0.55 });
            if !muet {
                t.rond(f(gx), f(gy - 2.0), f(gl * vol * pic.min(1.0)), f(4.0), f(2.0), plein, 1.0);
            }
            let actif = tenu == Some(l.cible) || survol == Some((l.cible, Partie::Glissiere));
            let x = gx + gl * vol;
            t.rond(f(x - 8.0), f(gy - 8.0), f(16.0), f(16.0), f(8.0), c.bord, 1.0);
            t.rond(f(x - 7.5), f(gy - 7.5), f(15.0), f(15.0), f(7.5), c.pouce, 1.0);
            let d = if actif { 11.0 } else { 9.0 };
            t.rond(f(x - d / 2.0), f(gy - d / 2.0), f(d), f(d), f(d / 2.0), plein, 1.0);
            let r = RECT { left: f(G1 as f32 + 10.0) as i32, top: f(gy - 12.0) as i32, right: f(S0 as f32 - 10.0) as i32, bottom: f(gy + 11.0) as i32 };
            t.texte(&format!("{}", (vol * 100.0).round() as i32), self.chiffre, if muet || !la { c.doux } else { c.texte }, r, DT_RIGHT);
            // Le bouton de droite. Sortie d'une application : en couleur quand elle en a une à elle.
            if l.droite {
                let (sx, sy) = (S0 as f32, milieu - 16.0);
                if survol == Some((l.cible, Partie::Droite)) {
                    t.rond(f(sx), f(sy), f(32.0), f(32.0), f(6.0), c.survol, 1.0);
                }
                let image = match l.cible {
                    Cible::Appareil(_) | Cible::Pied => &self.roue,
                    Cible::App(i, j) => &self.sorties[a[i].apps[j].sortie.is_some() as usize][a[i].apps[j].forme],
                };
                if let Some(k) = image {
                    t.icone(f(sx + 16.0) as i32 - k.cote / 2, f(sy + 16.0) as i32 - k.cote / 2, k, 1.0);
                }
            }
        }
    }
}

/// « Haut-parleurs (HyperX Cloud II) » : le nom entre parenthèses est celui qu'on reconnaît.
pub fn court(n: &str) -> &str {
    n.strip_suffix(')').and_then(|n| n.split_once(" (")).map_or(n, |x| x.1)
}

/// Un, deux ou trois traits à côté du haut-parleur.
pub fn crans(v: f32) -> usize {
    match v {
        v if v < 0.34 => 1,
        v if v < 0.67 => 2,
        _ => 3,
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::modele::essais::capture;

    fn monter(ech: f32, tout: bool, max: i32) -> (Panneau, Vec<Appareil>, Vue, Toile) {
        let a = capture();
        let mut vue = Vue { tout, ..Default::default() };
        vue.refaire(&a);
        let mut p = Panneau::new(ech, Couleurs::new(false, 0x0078D4));
        p.ranger(&a, &vue, max);
        let t = Toile::new(p.p(LARGEUR), p.p(p.hauteur)).unwrap();
        (p, a, vue, t)
    }

    /// Redessiner une seule ligne donne exactement l'image d'un dessin complet, à toutes les tailles d'écran et à moitié défilé.
    #[test]
    fn une_ligne_seule_ne_laisse_pas_de_trace() {
        for ech in [1.0, 1.25, 1.5, 1.75, 2.0] {
            for (tout, max) in [(false, 2000), (true, 900)] {
                let (mut p, mut a, vue, mut t) = monter(ech, tout, (max as f32 * ech) as i32);
                p.defiler(37);
                p.dessiner(&mut t, &a, &vue, &Mains::default(), None);
                let survols = [(Cible::Appareil(0), Partie::Droite), (Cible::App(0, 1), Partie::Bouton), (Cible::App(0, 2), Partie::Glissiere), (Cible::App(0, 2), Partie::Droite), (Cible::Pied, Partie::Bouton)];
                for (n, s) in survols.into_iter().enumerate() {
                    let m = Mains { survol: Some(s), clavier: Some(s.0), ..Default::default() };
                    if let Cible::App(i, j) = s.0 {
                        (a[i].apps[j].vol, a[i].apps[j].pic, a[i].apps[j].muet) = (0.13 * n as f32, 0.7, n == 1);
                    }
                    let mut entier = Toile::new(t.l, t.h).unwrap();
                    p.dessiner(&mut entier, &a, &vue, &m, None);
                    p.dessiner(&mut t, &a, &vue, &m, Some(s.0));
                    assert!(t.px() == entier.px(), "échelle {ech}, tout {tout}, {s:?}");
                    // Et la ligne redevient comme avant.
                    p.dessiner(&mut entier, &a, &vue, &Mains::default(), None);
                    p.dessiner(&mut t, &a, &vue, &Mains::default(), Some(s.0));
                    assert!(t.px() == entier.px(), "retour, échelle {ech}, tout {tout}, {s:?}");
                }
            }
        }
    }
    #[test]
    fn jamais_plus_haut_que_l_ecran_et_tout_reste_accessible() {
        for (ech, ecran) in [(1.0, 1080), (1.0, 700), (1.5, 1040), (2.0, 1400)] {
            let (mut p, _, _, _) = monter(ech, true, ecran);
            assert!((p.hauteur as f32 * ech).round() as i32 <= ecran, "{} points à {ech}", p.hauteur);
            for c in p.cibles() {
                p.reveler(c);
                let b = p.bande(c).unwrap_or_else(|| panic!("{c:?} hors de vue"));
                assert_eq!(p.sous(p.p(100), (b.top + b.bottom) / 2).map(|s| s.0), Some(c));
            }
        }
        let (p, ..) = monter(1.0, false, 1080);
        assert!(!p.deborde(), "la vue simple tient sans défiler");
    }
}
