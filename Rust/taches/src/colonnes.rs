//! Les colonnes des listes : leur largeur, leur ordre, et celles qui se voient. Le nom reste toujours la première, et prend la place qui reste.
use crate::appli::*;
use crate::langue::{mot, t as l};
use crate::menu::Ligne;
use crate::pages::TETE;
use crate::reglages::Voulue;
use crate::toile::{r, Toile, R};

pub struct Colonne {
    /// Son numéro pour le tri.
    pub n: usize,
    pub titre: &'static str,
    pub x: f32,
    pub w: f32,
    pub droite: bool,
}
/// Ce que la souris tire.
pub enum Tire {
    /// Le bord entre deux colonnes : où il a été pris, et leurs places à ce moment-là. L'une cède à l'autre.
    Bord { x: f32, gauche: usize, avant: Vec<(usize, f32)>, depart: Vec<Voulue> },
    /// Un titre, pour changer l'ordre : la colonne devant laquelle il ira ; rien : à la fin.
    Titre { n: usize, devant: Option<usize> },
}
/// Une colonne de départ. Largeur zéro : ce qui reste, selon sa part. `des` : la largeur de la liste à partir de laquelle elle se voit.
#[derive(Clone, Copy)]
pub struct Depart {
    n: usize,
    titre: &'static str,
    w: f32,
    part: f32,
    droite: bool,
    des: f32,
}
const MINI: f32 = 48.0;
const MINI_NOM: f32 = 120.0;

fn depart(page: Page) -> Vec<Depart> {
    let c = |n, titre, w, part, droite, des| Depart { n, titre, w, part, droite, des };
    match page {
        Page::Programmes => vec![c(0, mot("Nom"), 0.0, 1.0, false, 0.0), c(1, mot("Processeur"), 86.0, 0.0, true, 0.0), c(2, mot("Mémoire"), 104.0, 0.0, true, 0.0), c(3, mot("Lu et écrit"), 96.0, 0.0, true, 0.0), c(4, mot("Réseau"), 96.0, 0.0, true, 640.0), c(5, mot("Carte graphique"), 104.0, 0.0, true, 560.0)],
        Page::Details => vec![c(0, mot("Nom"), 0.0, 1.0, false, 0.0), c(1, "PID", 66.0, 0.0, true, 0.0), c(2, mot("Compte"), 128.0, 0.0, false, 700.0), c(3, mot("Processeur"), 86.0, 0.0, true, 0.0), c(4, mot("Mémoire"), 104.0, 0.0, true, 0.0), c(5, mot("Fils"), 58.0, 0.0, true, 780.0), c(6, mot("Ligne de commande"), 0.0, 1.3, false, 620.0)],
        Page::Demarrage => vec![c(0, mot("Nom"), 0.0, 1.2, false, 0.0), c(1, mot("Éditeur"), 0.0, 1.0, false, 560.0), c(2, mot("Pour"), 128.0, 0.0, false, 640.0), c(3, mot("S'ouvre avec Windows"), 172.0, 0.0, true, 0.0)],
        Page::Services => vec![c(0, mot("Nom"), 0.0, 1.6, false, 0.0), c(1, mot("Nom court"), 0.0, 1.0, false, 640.0), c(2, mot("État"), 110.0, 0.0, false, 0.0), c(3, mot("Démarre"), 118.0, 0.0, false, 0.0), c(4, "PID", 66.0, 0.0, true, 700.0)],
        Page::Performances => vec![],
    }
}
/// Toutes les colonnes de la page, dans l'ordre voulu : le nom d'abord, puis celles qu'un fichier ancien ne connaît pas, à la fin.
fn completer(base: &[Depart], voulues: &[Voulue]) -> Vec<Voulue> {
    let mut v: Vec<Voulue> = vec![];
    let nom = Voulue { n: 0, w: 0.0, montre: true, force: false };
    for c in [nom].iter().chain(voulues).copied().chain(base.iter().map(|b| Voulue { n: b.n, w: 0.0, montre: true, force: false })) {
        if base.iter().any(|b| b.n == c.n) && !v.iter().any(|x| x.n == c.n) {
            v.push(c);
        }
    }
    v
}
/// Où va chaque colonne, dans une liste large de `w`. Une fenêtre trop étroite les resserre toutes, sans oublier la largeur choisie.
fn disposer(base: &[Depart], voulues: &[Voulue], x: f32, w: f32, large: f32) -> Vec<Colonne> {
    let v: Vec<(Depart, f32)> = completer(base, voulues).iter().filter(|c| c.montre).filter_map(|c| {
        let b = *base.iter().find(|b| b.n == c.n)?;
        (c.force || large >= b.des).then_some((b, if c.w > 0.0 { c.w.max(MINI) } else { b.w }))
    }).collect();
    let fixe: f32 = v.iter().map(|c| c.1).sum();
    let souples = v.iter().filter(|c| c.1 == 0.0).count().saturating_sub(1) as f32;
    let place = w - MINI_NOM - souples * MINI;
    // Aucune sous son minimum tant qu'il y a la place : celles qui y sont ne cèdent plus rien, les autres se resserrent.
    let fixes: Vec<f32> = v.iter().map(|c| c.1).filter(|w| *w > 0.0).collect();
    let tient = place >= fixes.len() as f32 * MINI;
    let mut serre = (place / fixe.max(1.0)).clamp(0.1, 1.0);
    while tient && serre < 1.0 {
        let (bloquees, libres): (Vec<f32>, Vec<f32>) = fixes.iter().partition(|w| **w * serre <= MINI);
        let neuf = ((place - bloquees.len() as f32 * MINI) / libres.iter().sum::<f32>().max(1.0)).clamp(0.0, 1.0);
        if neuf >= serre - 0.0001 {
            break;
        }
        serre = neuf;
    }
    let large_de = |voulu: f32| if tient { (voulu * serre).max(MINI) } else { voulu * serre };
    let reste = w - fixes.iter().map(|w| large_de(*w)).sum::<f32>();
    let parts: f32 = v.iter().filter(|c| c.1 == 0.0).map(|c| c.0.part).sum();
    let part_nom = v.iter().find(|c| c.0.n == 0).map_or(0.0, |c| c.0.part);
    // Le nom garde son minimum, même quand une autre colonne sans largeur à elle demande sa part.
    let nom = (reste * part_nom / parts.max(0.1)).max(MINI_NOM.min(reste));
    let mut x = x;
    v.into_iter().map(|(b, voulu)| {
        let w = if voulu > 0.0 { large_de(voulu) } else if b.n == 0 { nom } else { ((reste - nom) * b.part / (parts - part_nom).max(0.1)).max(40.0) };
        x += w;
        Colonne { n: b.n, titre: l(b.titre), x: x - w, w, droite: b.droite }
    }).collect()
}
/// Les largeurs quand le bord droit de la colonne `i` a bougé de `d` : ce que l'une gagne, sa voisine le cède.
fn tirer(avant: &[(usize, f32)], i: usize, d: f32) -> Vec<(usize, f32)> {
    let mut v = avant.to_vec();
    if i + 1 < v.len() {
        let mini = |n: usize| if n == 0 { MINI_NOM } else { MINI };
        // Une fenêtre étroite peut les avoir mises sous le minimum : elles ne sautent pas.
        let (a, b) = ((mini(v[i].0) - v[i].1).min(0.0), (v[i + 1].1 - mini(v[i + 1].0)).max(0.0));
        let d = d.clamp(a, b);
        (v[i].1, v[i + 1].1) = (v[i].1 + d, v[i + 1].1 - d);
    }
    v
}
/// Ce que la personne veut après avoir tiré un bord : seules les deux colonnes touchées changent. `avant`, `neuves` : les largeurs vues.
fn retenir(base: &[Depart], depart: &[Voulue], avant: &[(usize, f32)], neuves: &[(usize, f32)]) -> Vec<Voulue> {
    // Une largeur choisie est celle d'une fenêtre large : dans une étroite, elle se voit resserrée d'autant.
    let voulu = |n: usize| depart.iter().find(|c| c.n == n).map_or(0.0, |c| if c.w > 0.0 { c.w.max(MINI) } else { base.iter().find(|b| b.n == n).map_or(0.0, |b| b.w) });
    let serre = avant.iter().filter(|c| c.0 != 0 && voulu(c.0) > 0.0).map(|c| c.1 / voulu(c.0)).fold(1.0f32, f32::min).max(0.1);
    let mut v = depart.to_vec();
    for (a, b) in avant.iter().zip(neuves).filter(|(a, b)| a.0 != 0 && (a.1 - b.1).abs() >= 0.5) {
        let w = voulu(a.0);
        v.iter_mut().filter(|c| c.n == a.0).for_each(|c| c.w = if w > 0.0 { w * b.1 / a.1.max(1.0) } else { b.1 / serre }.round());
    }
    v
}
/// Pose la colonne `n` devant une autre, ou à la fin.
fn deplacer(v: &mut Vec<Voulue>, n: usize, devant: Option<usize>) {
    if n == 0 || devant == Some(n) {
        return;
    }
    let Some(i) = v.iter().position(|c| c.n == n) else { return };
    let c = v.remove(i);
    let ou = devant.and_then(|d| v.iter().position(|c| c.n == d)).unwrap_or(v.len()).max(1);
    v.insert(ou, c);
}

impl Appli {
    pub fn colonnes(&self) -> Vec<Colonne> {
        let z = self.zone_liste();
        disposer(&depart(self.page), &self.reglages.colonnes[self.page as usize], z.x, z.w - 12.0, z.w)
    }
    fn voulues(&self) -> Vec<Voulue> {
        completer(&depart(self.page), &self.reglages.colonnes[self.page as usize])
    }
    fn vouloir(&mut self, v: Vec<Voulue>) {
        self.reglages.colonnes[self.page as usize] = v;
        self.tout();
    }
    /// De quoi tirer chaque bord, et où tombera le titre qu'on déplace. Peint après les titres : le bord passe devant eux.
    pub fn bords(&mut self, t: &mut Toile, z: R, colonnes: &[Colonne]) {
        let prise = match &self.tire { Some(Tire::Bord { gauche, avant, .. }) => avant.get(*gauche).map(|a| a.0), _ => None };
        for c in &colonnes[..colonnes.len().saturating_sub(1)] {
            let x = c.x + c.w - 2.0;
            let g = Geste::Largeur(c.n);
            let vif = prise == Some(c.n) || prise.is_none() && self.survol.as_ref() == Some(&g);
            t.plein(r(x - vif as u8 as f32 * 0.5, z.y + 10.0, if vif { 2.0 } else { 1.0 }, TETE - 20.0), 0.5, if vif { self.teintes.accent } else { self.teintes.creux });
            self.zones.push(Zone { r: r(x - 5.0, z.y + 4.0, 10.0, TETE - 7.0), geste: g, aide: l("Tire pour changer la largeur. Double-clic : comme au départ.") });
        }
        if let Some(Tire::Titre { n, devant }) = &self.tire {
            if let Some(c) = colonnes.iter().find(|c| c.n == *n) {
                t.plein(r(c.x, z.y + 4.0, c.w - 4.0, TETE - 7.0), 7.0, self.teintes.accent.a(0.22));
            }
            let x = match devant.and_then(|d| colonnes.iter().find(|c| c.n == d)) {
                Some(c) => c.x - 2.0,
                None => colonnes.last().map_or(0.0, |c| c.x + c.w - 2.0),
            };
            t.plein(r(x - 1.5, z.y + 4.0, 3.0, TETE - 7.0), 1.5, self.teintes.accent);
        }
    }
    /// Le bord droit de la colonne `n` est pris. Deux clics : elle reprend sa largeur de départ ; à droite du nom, c'est sa voisine.
    pub fn prendre_bord(&mut self, n: usize, x: f32, double: bool) {
        let c = self.colonnes();
        let Some(gauche) = c.iter().position(|c| c.n == n) else { return };
        if double {
            let n = if n == 0 { c.get(1).map_or(0, |c| c.n) } else { n };
            let mut v = self.voulues();
            v.iter_mut().filter(|c| c.n == n).for_each(|c| c.w = 0.0);
            self.vouloir(v);
            return self.garder();
        }
        self.tire = Some(Tire::Bord { x, gauche, avant: c.iter().map(|c| (c.n, c.w)).collect(), depart: self.voulues() });
        self.tout();
    }
    /// Vrai si la souris tire une colonne : rien d'autre ne la suit.
    pub fn tirer_colonne(&mut self, x: f32) -> bool {
        if let Some(Geste::Trier(n @ 1..)) = self.enfonce {
            if self.tire.is_none() && (x - self.presse.0).abs() > 8.0 {
                self.enfonce = None;
                self.tire = Some(Tire::Titre { n, devant: Some(n) });
            }
        }
        match &self.tire {
            None => false,
            Some(Tire::Bord { x: de, gauche, avant, depart: d }) => {
                let v = retenir(&depart(self.page), d, avant, &tirer(avant, *gauche, x - de));
                self.vouloir(v);
                true
            }
            Some(Tire::Titre { n, .. }) => {
                let n = *n;
                let c = self.colonnes();
                let mut devant = c.iter().skip(1).find(|c| x < c.x + c.w / 2.0).map(|c| c.n);
                // Juste après elle-même, c'est sa place.
                if let Some(i) = c.iter().position(|c| c.n == n) {
                    if devant == c.get(i + 1).map(|c| c.n) {
                        devant = Some(n);
                    }
                }
                self.tire = Some(Tire::Titre { n, devant });
                self.tout();
                true
            }
        }
    }
    pub fn lacher_colonne(&mut self) -> bool {
        match self.tire.take() {
            None => return false,
            Some(Tire::Bord { .. }) => {}
            Some(Tire::Titre { n, devant }) => {
                let mut v = self.voulues();
                deplacer(&mut v, n, devant);
                self.reglages.colonnes[self.page as usize] = v;
            }
        }
        self.garder();
        self.tout();
        true
    }
    /// Cocher montre une colonne même dans une fenêtre étroite ; décocher la cache.
    pub fn montrer_colonne(&mut self, n: usize) {
        let vue = self.colonnes().iter().any(|c| c.n == n);
        let mut v = self.voulues();
        v.iter_mut().filter(|c| c.n == n && n != 0).for_each(|c| (c.montre, c.force) = (!vue, !vue));
        self.vouloir(v);
        self.garder();
    }
    /// Clic droit sur les titres : quelles colonnes montrer.
    pub fn menu_des_colonnes(&self, x: f32, y: f32) -> Option<Vec<Ligne>> {
        let base = depart(self.page);
        let (z, liste) = (self.parties().contenu, self.zone_liste());
        if base.is_empty() || !r(z.x, z.y, z.w, liste.y - z.y).contient(x, y) {
            return None;
        }
        let vues = self.colonnes();
        // La case dit ce qui se voit. Une de plus doit pouvoir tenir à côté du nom, au plus serré.
        let tient = liste.w - 12.0 >= MINI_NOM + vues.len() as f32 * MINI;
        let mut v: Vec<Ligne> = self.voulues().iter().filter_map(|c| {
            let b = base.iter().find(|b| b.n == c.n)?;
            let vue = vues.iter().any(|x| x.n == c.n);
            let raison = if vue || tient { "" } else { l("Fenêtre trop étroite") };
            Some(Ligne::nouvelle(l(b.titre), raison, '\0', Geste::Montrer(c.n)).coche(vue).si(c.n != 0 && (vue || tient)))
        }).collect();
        v.extend([Ligne::trait_(), Ligne::nouvelle(l("Remettre comme au départ"), "", '\0', Geste::ColonnesDepart).si(!self.reglages.colonnes[self.page as usize].is_empty())]);
        Some(v)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    const PAGES: [Page; 4] = [Page::Programmes, Page::Details, Page::Demarrage, Page::Services];
    fn voulue(n: usize, w: f32, montre: bool) -> Voulue {
        Voulue { n, w, montre, force: false }
    }
    /// Cochée exprès : elle se voit à toute largeur, et le nom garde sa place.
    #[test]
    fn cochee_se_voit() {
        for p in PAGES {
            let base = depart(p);
            let v: Vec<Voulue> = base.iter().map(|b| Voulue { n: b.n, w: 0.0, montre: true, force: true }).collect();
            // Juste assez large pour toutes au plus serré.
            let mini = MINI_NOM + (base.len() - 1) as f32 * MINI;
            for w in [mini, mini + 30.0, 560.0, 800.0, 1200.0f32] {
                let c = disposer(&base, &v, 0.0, w, w + 12.0);
                assert_eq!(c.len(), base.len(), "{w}");
                let fin = c.last().unwrap();
                assert!((fin.x + fin.w - w).abs() < 1.0, "{w} : {}", fin.x + fin.w);
                assert!(c[0].w >= MINI_NOM - 1.0 && c.iter().all(|c| c.w >= 39.0), "{w} : {:?}", c.iter().map(|c| c.w).collect::<Vec<_>>());
            }
        }
        // Sans l'avoir cochée, une fenêtre étroite la cache toujours.
        assert!(disposer(&depart(Page::Programmes), &[], 0.0, 500.0, 512.0).iter().all(|c| c.n != 4));
    }
    #[test]
    fn tirer_dans_une_fenetre_etroite() {
        let base = depart(Page::Details);
        let d = completer(&base, &[]);
        let largeurs = |v: &[Voulue]| disposer(&base, v, 0.0, 340.0, 352.0).iter().map(|c| (c.n, c.w)).collect::<Vec<_>>();
        let avant = largeurs(&d);
        assert!(avant.iter().any(|c| c.0 == 1 && c.1 < 66.0), "resserrées : {avant:?}");
        // Le bord entre « Processeur » et « Mémoire ».
        let i = avant.iter().position(|c| c.0 == 3).unwrap();
        let neuves = tirer(&avant, i, 10.0);
        let v = retenir(&base, &d, &avant, &neuves);
        assert_eq!(v.iter().filter(|c| c.w > 0.0).map(|c| c.n).collect::<Vec<_>>(), [3, 4]);
        let apres = largeurs(&v);
        for (a, b) in apres.iter().zip(&neuves) {
            assert!((a.1 - b.1).abs() < 1.5, "{apres:?} {neuves:?}");
        }
        // Revenu au point de départ : rien n'est retenu.
        assert_eq!(retenir(&base, &d, &avant, &tirer(&avant, i, 0.0)), d);
    }
    #[test]
    fn tout_tient_a_toutes_les_largeurs() {
        for p in PAGES {
            let base = depart(p);
            let grandes: Vec<Voulue> = base.iter().rev().map(|b| voulue(b.n, 900.0, true)).collect();
            for v in [vec![], grandes, vec![voulue(1, 1.0, true)]] {
                for w in [420.0, 560.0, 700.0, 1000.0, 2500.0f32] {
                    let c = disposer(&base, &v, 10.0, w, w + 12.0);
                    let fin = c.last().unwrap();
                    assert!((fin.x + fin.w - 10.0 - w).abs() < 1.0, "{w} : {}", fin.x + fin.w);
                    assert!(c[0].n == 0 && c[0].w >= MINI_NOM - 1.0, "{w} : nom {}", c[0].w);
                    assert!(c.windows(2).all(|c| (c[0].x + c[0].w - c[1].x).abs() < 0.1));
                }
            }
        }
    }
    #[test]
    fn un_bord_ne_bouge_que_ses_voisines() {
        let avant = [(0, 400.0), (1, 86.0), (2, 104.0), (3, 96.0)];
        assert_eq!(tirer(&avant, 1, 20.0), [(0, 400.0), (1, 106.0), (2, 84.0), (3, 96.0)]);
        assert_eq!(tirer(&avant, 1, 500.0)[2], (2, MINI));
        assert_eq!(tirer(&avant, 0, -900.0)[..2], [(0, MINI_NOM), (1, 366.0)]);
        assert_eq!(tirer(&avant, 3, 50.0), avant);
    }
    #[test]
    fn ordre_et_colonnes_inconnues() {
        let base = depart(Page::Services);
        let mut v = completer(&base, &[voulue(3, 0.0, false), voulue(9, 5.0, true), voulue(3, 70.0, true)]);
        assert_eq!(v.iter().map(|c| c.n).collect::<Vec<_>>(), [0, 3, 1, 2, 4]);
        assert!(!v[1].montre && !disposer(&base, &v, 0.0, 1000.0, 1012.0).iter().any(|c| c.n == 3));
        deplacer(&mut v, 4, Some(3));
        deplacer(&mut v, 1, None);
        deplacer(&mut v, 0, None);
        deplacer(&mut v, 2, Some(0));
        assert_eq!(v.iter().map(|c| c.n).collect::<Vec<_>>(), [0, 2, 4, 3, 1]);
    }
}
