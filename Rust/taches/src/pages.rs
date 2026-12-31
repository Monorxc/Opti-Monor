//! Ce qui se voit. Tout est redessiné d'un coup, et la liste des endroits où cliquer se fait en même temps.
use crate::appli::*;
use crate::demarrage::Source;
use crate::groupes::{Section, Total};
use crate::langue::{mot, t as l, tf};
use crate::perf::Perf;
use crate::reglages::RYTHMES;
use crate::remplacer::Etat as Place;
use crate::services::{Depart, Etat, Ordre};
use crate::themes::THEMES;
use crate::toile::{police, r, rvb, Image, Police, Toile, C, R};
use std::rc::Rc;
use windows::Win32::Foundation::RECT;

/// Le bandeau de la fenêtre, les boutons de la page, la ligne du bas.
pub const HAUT: f32 = 48.0;
const BARRE: f32 = 46.0;
const ETAT: f32 = 30.0;
const MARGE: f32 = 10.0;
const COTE: f32 = 178.0;
const TETE: f32 = 40.0;
pub const LIGNE: f32 = 32.0;
const TEXTE: Police = police(13.0, 400);
const FORT: Police = police(13.0, 600);
const PETIT: Police = police(12.0, 400);
const ROUGE: C = rvb(0xc42b1c);

pub fn noms_themes() -> [&'static str; 6] {
    [l("Nuit bleue"), l("Ultraviolet"), l("Braise"), l("Forêt"), l("Graphite"), l("Matin clair")]
}
fn nom_page(p: Page) -> (&'static str, char) {
    [(l("Programmes"), '\u{E71D}'), (l("Performances"), '\u{E9D9}'), (l("Démarrage"), '\u{E7E8}'), (l("Services"), '\u{E912}'), (l("Détails"), '\u{E8FD}')][p as usize]
}
/// Avec une espace tous les trois chiffres, et une virgule en français.
pub fn nombre(v: f64, decimales: usize) -> String {
    let s = format!("{:.*}", decimales, v);
    let (e, d) = s.split_once('.').unwrap_or((&s, ""));
    let (sep, virgule) = if crate::langue::anglais() { (',', '.') } else { ('\u{202f}', ',') };
    let mut o = String::new();
    let n = e.trim_start_matches('-').len();
    for (i, c) in e.chars().enumerate() {
        let i = i as i64 - e.starts_with('-') as i64;
        if i > 0 && (n as i64 - i) % 3 == 0 {
            o.push(sep);
        }
        o.push(c);
    }
    if d.is_empty() { o } else { format!("{o}{virgule}{d}") }
}
fn pour_cent(v: f32) -> String {
    if crate::langue::anglais() { format!("{}%", nombre(v as f64, 1)) } else { format!("{}\u{a0}%", nombre(v as f64, 1)) }
}
fn cent() -> String {
    if crate::langue::anglais() { "100%" } else { "100\u{a0}%" }.into()
}
/// Toujours la même unité et la même décimale : une colonne ne danse pas.
fn mo(v: f64) -> String {
    format!("{}\u{a0}{}", nombre(v / 1048576.0, 1), l("Mo"))
}
fn debit(v: f64) -> String {
    format!("{}\u{a0}{}", nombre(v / 1048576.0, 1), l("Mo/s"))
}
/// Pour un seul grand nombre : l'unité s'adapte.
pub fn taille(o: f64) -> String {
    let u = [l("Ko"), l("Mo"), l("Go"), l("To")];
    let (mut v, mut n) = (o / 1024.0, 0);
    while v >= 1000.0 && n < 3 {
        (v, n) = (v / 1024.0, n + 1);
    }
    format!("{}\u{a0}{}", nombre(v, if v >= 100.0 || n == 0 { 0 } else if v >= 10.0 { 1 } else { 2 }), u[n])
}
/// Le haut d'une échelle, sans virgule.
fn rond(o: f32) -> String {
    let (v, u) = if o < 1048576.0 { (o / 1024.0, l("Ko")) } else if o < 1073741824.0 { (o / 1048576.0, l("Mo")) } else { (o / 1073741824.0, l("Go")) };
    format!("{}\u{a0}{u}", nombre(v as f64, 0))
}
fn duree(s: u64) -> String {
    let (j, h, m) = (s / 86_400, s / 3600 % 24, s / 60 % 60);
    if j > 0 { tf("%1 j %2 h %3 min", &[&j, &h, &m]) } else { tf("%1 h %2 min", &[&h, &m]) }
}
/// Le haut d'une échelle : 100 Ko, 200, 500, 1 Mo, 2, 5, 10... jamais un nombre à virgule.
fn echelle(max: f32) -> f32 {
    let mut unite = 1024.0f32;
    let mut premier = 100.0;
    loop {
        for p in [1.0, 10.0, 100.0] {
            for m in [1.0, 2.0, 5.0] {
                if p * m >= premier && max <= unite * p * m {
                    return unite * p * m;
                }
            }
        }
        (unite, premier) = (unite * 1024.0, 1.0);
        if unite > 1e13 {
            return max;
        }
    }
}
fn mot_etat(e: Etat) -> &'static str {
    l(match e {
        Etat::EnMarche => mot("En marche"),
        Etat::Arrete => mot("Arrêté"),
        Etat::EnRoute => mot("Un instant..."),
        Etat::Pause => mot("En pause"),
    })
}
fn mot_depart(d: Depart) -> &'static str {
    l(match d {
        Depart::Auto => mot("Avec Windows"),
        Depart::AutoDiffere => mot("Un peu après"),
        Depart::Manuel => mot("Au besoin"),
        Depart::Coupe => mot("Désactivé"),
    })
}
fn mot_source(s: Source) -> &'static str {
    l(match s {
        Source::CU | Source::DossierCU => mot("Ton compte"),
        Source::LM | Source::LM32 | Source::DossierLM => mot("Tout le PC"),
        Source::Store => mot("Microsoft Store"),
    })
}

/// Où tout se trouve.
pub struct Parties {
    pub cote: R,
    pub barre: R,
    pub contenu: R,
    pub recherche: R,
    pub etroit: bool,
}
pub struct Colonne {
    /// Son numéro pour le tri.
    pub n: usize,
    pub titre: &'static str,
    pub x: f32,
    pub w: f32,
    pub droite: bool,
}
/// Une mesure de la page Performances.
pub struct Volet {
    pub cle: String,
    pub nom: String,
    pub dit: String,
    pub courbe: Vec<f32>,
}
/// Ce qu'une case montre : son texte, sa chaleur (de 0 à 1), et si elle compte moins.
struct Case(String, f32, bool);

impl Appli {
    pub fn parties(&self) -> Parties {
        let (w, h) = self.taille;
        let etroit = w < 860.0;
        let cote = r(MARGE, HAUT, if etroit { 48.0 } else { COTE }, h - HAUT - ETAT);
        let x = cote.droite() + MARGE;
        let droite = w - MARGE - x;
        let l = (w * 0.34).clamp(180.0, 380.0);
        Parties {
            cote,
            barre: r(x, HAUT, droite, BARRE - 8.0),
            contenu: r(x, HAUT + BARRE, droite, h - HAUT - BARRE - ETAT),
            recherche: r(((w - l) / 2.0).max(x), 8.0, l.min(w - 3.0 * 46.0 - 10.0 - ((w - l) / 2.0).max(x)), 32.0),
            etroit,
        }
    }
    /// Sous les titres des colonnes.
    pub fn zone_liste(&self) -> R {
        let z = self.parties().contenu;
        r(z.x + 6.0, z.y + TETE, z.w - 12.0, z.h - TETE - 6.0)
    }
    pub fn defile_max(&self) -> f64 {
        (self.rangs.len() as f64 * LIGNE as f64 - self.zone_liste().h as f64).max(0.0)
    }
    pub fn montrer_choix(&mut self) {
        let Some(i) = self.rang_choisi() else { return };
        let (h, y) = (self.zone_liste().h as f64, i as f64 * LIGNE as f64);
        let d = &mut self.defile[self.page as usize];
        // Le titre de la partie se voit aussi, quand il est juste au-dessus.
        let haut = if i > 0 && matches!(self.rangs[i - 1].id, Id::Section(_)) { y - LIGNE as f64 } else { y };
        *d = d.max(y + LIGNE as f64 - h).min(haut).max(0.0);
    }
    pub fn trouver(&self, x: f32, y: f32) -> Option<&Zone> {
        self.zones.iter().rev().find(|z| z.r.contient(x, y))
    }
    /// La ligne sous la souris, si rien n'est ouvert par-dessus.
    pub fn sous(&self, x: f32, y: f32) -> Option<usize> {
        let z = self.zone_liste();
        if self.page == Page::Performances || self.question.is_some() || self.panneau.is_some() || !z.contient(x, y) {
            return None;
        }
        if self.trouver(x, y).is_some_and(|z| !matches!(z.geste, Geste::Deplier(_) | Geste::Interrupteur(_))) {
            return None;
        }
        let i = ((y - z.y) as f64 + self.defile[self.page as usize]) / LIGNE as f64;
        Some(i as usize).filter(|i| *i < self.rangs.len())
    }
    pub fn place_du_rang(&self, i: usize) -> R {
        let z = self.zone_liste();
        r(z.x, (i as f64 * LIGNE as f64 - self.defile[self.page as usize]) as f32 + z.y, z.w, LIGNE)
    }
    pub fn colonnes(&self) -> Vec<Colonne> {
        let z = self.zone_liste();
        let w = z.w - 12.0;
        // Numéro, titre, largeur (zéro : ce qui reste, selon la part), à droite, à partir de quelle largeur.
        type Colonnes = Vec<(usize, &'static str, f32, f32, bool, f32)>;
        let v: Colonnes = match self.page {
            Page::Programmes => vec![(0, l("Nom"), 0.0, 1.0, false, 0.0), (1, l("Processeur"), 86.0, 0.0, true, 0.0), (2, l("Mémoire"), 104.0, 0.0, true, 0.0), (3, l("Disque"), 96.0, 0.0, true, 0.0), (4, l("Réseau"), 96.0, 0.0, true, 640.0), (5, l("Carte graphique"), 104.0, 0.0, true, 560.0)],
            Page::Details => vec![(0, l("Nom"), 0.0, 1.0, false, 0.0), (1, "PID", 66.0, 0.0, true, 0.0), (2, l("Compte"), 128.0, 0.0, false, 700.0), (3, l("Processeur"), 86.0, 0.0, true, 0.0), (4, l("Mémoire"), 104.0, 0.0, true, 0.0), (5, l("Fils"), 58.0, 0.0, true, 780.0), (6, l("Ligne de commande"), 0.0, 1.3, false, 620.0)],
            Page::Demarrage => vec![(0, l("Nom"), 0.0, 1.2, false, 0.0), (1, l("Éditeur"), 0.0, 1.0, false, 560.0), (2, l("Pour"), 128.0, 0.0, false, 640.0), (3, l("S'ouvre avec Windows"), 172.0, 0.0, true, 0.0)],
            Page::Services => vec![(0, l("Nom"), 0.0, 1.6, false, 0.0), (1, l("Nom court"), 0.0, 1.0, false, 640.0), (2, l("État"), 110.0, 0.0, false, 0.0), (3, l("Démarre"), 118.0, 0.0, false, 0.0), (4, "PID", 66.0, 0.0, true, 700.0)],
            Page::Performances => vec![],
        };
        let v: Colonnes = v.into_iter().filter(|c| z.w >= c.5).collect();
        let reste = w - v.iter().map(|c| c.2).sum::<f32>();
        let parts: f32 = v.iter().map(|c| c.3).sum();
        let mut x = z.x;
        v.into_iter().map(|c| {
            let w = if c.2 > 0.0 { c.2 } else { (reste * c.3 / parts).max(40.0) };
            x += w;
            Colonne { n: c.0, titre: c.1, x: x - w, w, droite: c.4 }
        }).collect()
    }

    // ---------------------------------------------------------------- Peindre ------
    pub fn peindre(&mut self, zone: RECT) -> windows::core::Result<()> {
        let mut toile = match self.toile.take() {
            Some(x) => x,
            None => Toile::nouvelle(self.k)?,
        };
        toile.echelle(self.k);
        let r = toile.commencer(zone);
        if r.is_ok() {
            self.zones.clear();
            toile.fond(&self.teintes.fond, self.taille.0, self.taille.1);
            self.dessiner(&mut toile);
        }
        self.toile = Some(toile);
        r
    }
    fn zone(&mut self, z: R, g: Geste, aide: &'static str) {
        self.zones.push(Zone { r: z, geste: g, aide });
    }
    fn verre(&self, t: &mut Toile, z: R, rayon: f32) {
        let c = &self.teintes;
        t.degrade(z, rayon, c.verre.0, c.verre.1);
        t.bord(z, rayon, 1.0, c.bord.0, c.bord.1);
    }
    fn dessus(&self, g: &Geste) -> bool {
        self.survol.as_ref() == Some(g)
    }
    /// Le tour de ce que Tab a atteint.
    fn viser(&self, t: &mut Toile, z: R, rayon: f32, g: &Geste) {
        if self.vise.as_ref() == Some(g) {
            t.bord(z.dedans(-2.0), rayon + 2.0, 2.0, self.teintes.accent, self.teintes.accent);
        }
    }
    /// Pâle, mais encore lisible : ce qui ne sert pas maintenant.
    fn eteint(&self) -> C {
        self.teintes.discret.a(0.62)
    }
    fn melange(&self, c: C) -> C {
        // Les textes n'ont pas d'opacité : la couleur est mêlée au fond.
        if c.3 >= 1.0 { c } else { c.sur(self.teintes.flottant) }
    }
    fn dessiner(&mut self, t: &mut Toile) {
        let p = self.parties();
        self.bandeau(t, &p);
        self.cote(t, &p);
        self.boutons(t, &p);
        self.verre(t, p.contenu, 14.0);
        if self.page == Page::Performances { self.performances(t, p.contenu) } else { self.liste(t, p.contenu) }
        self.etat(t, &p);
        self.par_dessus(t);
    }
    fn bandeau(&mut self, t: &mut Toile, p: &Parties) {
        let (w, _) = self.taille;
        let encre = if self.active { self.teintes.texte } else { self.teintes.discret };
        let place = r(MARGE + 10.0, 0.0, (p.recherche.x - MARGE - 20.0).max(0.0), HAUT);
        if place.w > 80.0 {
            t.texte(l("Gestionnaire des tâches"), place, FORT, encre);
            if self.admin {
                let x = place.x + t.largeur(l("Gestionnaire des tâches"), FORT) + 10.0;
                let lw = t.largeur(l("Administrateur"), police(11.0, 600)) + 16.0;
                if x + lw < p.recherche.x - 6.0 {
                    let z = r(x, HAUT / 2.0 - 10.0, lw, 20.0);
                    t.plein(z, 10.0, self.teintes.touche);
                    t.texte(l("Administrateur"), z, police(11.0, 600).centre(), self.teintes.accent);
                }
            }
        }
        if self.page != Page::Performances {
            let z = p.recherche;
            self.verre(t, z, 11.0);
            t.picto('\u{E721}', r(z.x + 6.0, z.y, 24.0, z.h), 13.0, self.teintes.discret);
            self.zone(z, Geste::Chercher, l("Chercher (Ctrl + F, ou commence à écrire)"));
            if self.champ.as_ref().is_none_or(|c| c.quoi != QuelChamp::Recherche) {
                let vide = self.cherche.is_empty();
                let s = if vide { l(match self.page { Page::Demarrage => mot("Chercher un programme"), Page::Services => mot("Chercher un service"), _ => mot("Nom, fenêtre ou numéro") }).to_string() } else { self.cherche.clone() };
                t.texte(&s, r(z.x + 34.0, z.y, z.w - 62.0, z.h), TEXTE, if vide { self.teintes.discret } else { self.teintes.texte });
            }
            self.viser(t, z, 11.0, &Geste::Chercher);
            if !self.cherche.is_empty() {
                let b = r(z.droite() - 30.0, z.y + 2.0, 28.0, 28.0);
                if self.dessus(&Geste::EffacerRecherche) {
                    t.plein(b.dedans(2.0), 9.0, self.teintes.touche);
                }
                t.picto('\u{E8BB}', b, 10.0, self.teintes.texte);
                self.zone(b, Geste::EffacerRecherche, l("Tout montrer (Échap)"));
            }
        }
        for (i, (p, g)) in [('\u{E921}', Geste::Reduire), (if self.grande { '\u{E923}' } else { '\u{E922}' }, Geste::Agrandir), ('\u{E8BB}', Geste::Fermer)].into_iter().enumerate() {
            let z = r(w - (3 - i) as f32 * 46.0, 0.0, 46.0, 34.0);
            let croix = g == Geste::Fermer;
            let mut c = encre;
            if self.dessus(&g) {
                t.plein(z, 0.0, if croix { ROUGE } else { self.teintes.touche });
                if croix {
                    c = C::BLANC;
                }
            }
            t.picto(p, z, 10.0, c);
            self.zone(z, g, "");
        }
    }
    fn cote(&mut self, t: &mut Toile, p: &Parties) {
        let z = p.cote;
        self.verre(t, z, 14.0);
        let un = |s: &mut Appli, t: &mut Toile, y: f32, (nom, picto): (&'static str, char), g: Geste, ici: bool| {
            let b = r(z.x + 6.0, y, z.w - 12.0, 36.0);
            if ici {
                t.plein(b, 10.0, s.teintes.choisi);
            } else if s.dessus(&g) {
                t.plein(b, 10.0, s.teintes.touche);
            }
            let c = s.teintes.texte;
            t.picto(picto, r(b.x, b.y, 36.0, b.h), 15.0, if ici { s.teintes.accent } else { c });
            if !p.etroit {
                t.texte(nom, r(b.x + 38.0, b.y, b.w - 44.0, b.h), if ici { FORT } else { TEXTE }, c);
            }
            s.viser(t, b, 10.0, &g);
            s.zone(b, g, if p.etroit { nom } else { "" });
        };
        for (i, page) in PAGES.into_iter().enumerate() {
            un(self, t, z.y + 6.0 + i as f32 * 40.0, nom_page(page), Geste::Page(page), self.page == page);
        }
        if z.h > 5.0 * 40.0 + 56.0 {
            un(self, t, z.bas() - 42.0, (l("Réglages"), '\u{E713}'), Geste::Options, self.options);
        }
    }
    /// Un bouton avec ses mots, posé contre `droite`. Rend sa place.
    fn bouton(&mut self, t: &mut Toile, droite: f32, y: f32, (nom, picto): (&'static str, char), g: Geste, aide: &'static str, permis: bool, fort: bool, mots: bool) -> f32 {
        let w = if mots { t.largeur(nom, FORT) + 46.0 } else { 36.0 };
        let z = r(droite - w, y, w, 34.0);
        let c = &self.teintes;
        let encre = if fort && permis {
            t.plein(z, 11.0, if self.dessus(&g) { c.pastille.vers(c.accent, 0.25) } else { c.pastille });
            c.sur_pastille
        } else {
            t.plein(z, 11.0, if permis && self.dessus(&g) { c.creux } else { c.touche });
            t.bord(z, 11.0, 1.0, c.bord.0.a(c.bord.0 .3 * 0.6), c.bord.1);
            if permis { c.texte } else { self.melange(self.eteint()) }
        };
        t.picto(picto, r(z.x + if mots { 8.0 } else { 0.0 }, z.y, if mots { 26.0 } else { z.w }, z.h), 14.0, encre);
        if mots {
            t.texte(nom, r(z.x + 34.0, z.y, w - 40.0, z.h), FORT, encre);
        }
        self.viser(t, z, 11.0, &g);
        self.zone(z, if permis { g } else { Geste::Rien }, if mots { aide } else { nom });
        z.x - 8.0
    }
    fn boutons(&mut self, t: &mut Toile, p: &Parties) {
        let z = p.barre;
        let titre = nom_page(self.page).0;
        t.texte(titre, r(z.x + 6.0, z.y, 260.0, z.h - 4.0), police(21.0, 600), self.teintes.texte);
        let libre = z.w - t.largeur(titre, police(21.0, 600)) - 30.0;
        let y = z.y;
        let mots = libre > 520.0;
        let court = libre > 250.0;
        let mut x = z.droite();
        x = self.bouton(t, x, y, (l("Autres actions"), '\u{E712}'), Geste::Plus, "", true, false, false);
        match self.page {
            Page::Programmes | Page::Details => {
                let v = self.choix.as_ref().is_some_and(|c| matches!(c, Id::Groupe(c) | Id::Proc(c) if self.par_cle.get(c).is_some_and(|n| !self.procs[*n].vital)));
                x = self.bouton(t, x, y, (l("Fin de tâche"), '\u{E711}'), Geste::Fin, l("Le ferme proprement (Suppr)"), v, v, court);
                x = self.bouton(t, x, y, (l("Exécuter"), '\u{E710}'), Geste::Executer, l("Exécuter une nouvelle tâche (Ctrl + N)"), true, false, mots);
            }
            Page::Demarrage => {
                let e = self.entree_choisie().map(|e| (e.actif, !e.verrou));
                let g = self.choix.clone().filter(|_| e.is_some()).map_or(Geste::Rien, Geste::Interrupteur);
                let (nom, picto) = if e.is_some_and(|e| !e.0) { (l("Activer"), '\u{E73E}') } else { (l("Désactiver"), '\u{E711}') };
                x = self.bouton(t, x, y, (nom, picto), g, "", e.is_some_and(|e| e.1), e.is_some_and(|e| e.1), court);
                x = self.bouton(t, x, y, (l("Ouvrir l'emplacement"), '\u{E838}'), Geste::Aide(crate::aide::Quoi::Emplacement), "", self.fichier_choisi().is_some(), false, mots);
            }
            Page::Services => {
                let s = self.service_choisi().map(|s| (s.demarrable(), s.peut_arreter())).unwrap_or((false, false));
                x = self.bouton(t, x, y, (l("Redémarrer"), '\u{E72C}'), Geste::Service(Ordre::Redemarrer), "", s.1, false, mots);
                x = self.bouton(t, x, y, (l("Arrêter"), '\u{E71A}'), Geste::Service(Ordre::Arreter), "", s.1, s.1, court);
                x = self.bouton(t, x, y, (l("Démarrer"), '\u{E768}'), Geste::Service(Ordre::Demarrer), "", s.0, s.0, court);
            }
            Page::Performances => {}
        }
        if !self.admin && libre > 420.0 && self.page != Page::Performances {
            self.bouton(t, x, y, (l("Relancer en administrateur"), '\u{EA18}'), Geste::Elever, "", true, false, false);
        }
    }

    // ----------------------------------------------------------------- La liste ------
    fn liste(&mut self, t: &mut Toile, z: R) {
        self.barre = None;
        let cherche = !self.cherche.trim().is_empty();
        let message = match self.page {
            Page::Programmes | Page::Details if self.releves == 0 => Some((l("Lecture..."), String::new())),
            Page::Demarrage if self.entrees.is_none() => Some((l("Lecture..."), String::new())),
            Page::Services if self.services.is_none() => Some((l("Lecture..."), String::new())),
            _ if self.rangs.is_empty() && cherche => Some((l("Rien trouvé"), tf("Rien ici ne contient « %1 ».", &[&self.cherche.trim()]))),
            Page::Demarrage if self.rangs.is_empty() => Some((l("Rien ne s'ouvre avec Windows"), String::new())),
            _ => None,
        };
        if let Some((a, b)) = message {
            let m = r(z.x + 24.0, z.y + z.h * 0.36, z.w - 48.0, 30.0);
            t.texte(a, m, police(18.0, 600).centre(), self.teintes.texte);
            t.texte(&b, r(m.x, m.bas() + 4.0, m.w, 40.0), TEXTE.centre().plusieurs(), self.teintes.discret);
            return;
        }
        let colonnes = self.colonnes();
        self.tetes(t, z, &colonnes);
        let place = self.zone_liste();
        t.decouper(place);
        let d = self.defile[self.page as usize];
        let (de, a) = ((d / LIGNE as f64) as usize, ((d + place.h as f64) / LIGNE as f64).ceil() as usize);
        for i in de..a.min(self.rangs.len()) {
            let c = self.place_du_rang(i);
            if t.visible(c) {
                self.rang(t, i, c, &colonnes);
            }
        }
        t.rendre();
        let max = self.defile_max();
        if max > 0.0 {
            let rail = r(z.droite() - 12.0, place.y, 10.0, place.h);
            let h = ((place.h as f64 / (self.rangs.len() as f64 * LIGNE as f64)) as f32 * rail.h).max(32.0).min(rail.h);
            let b = r(rail.x + 2.0, rail.y + (d / max) as f32 * (rail.h - h), 6.0, h);
            t.plein(b, 3.0, self.teintes.texte.a(if self.tenu.is_some() || self.dessus(&Geste::Defiler) { 0.55 } else { 0.28 }));
            self.barre = Some((rail, b));
            self.zone(rail, Geste::Defiler, "");
        }
    }
    fn tetes(&mut self, t: &mut Toile, z: R, colonnes: &[Colonne]) {
        let (tri, inverse) = self.tri();
        let programmes = self.page == Page::Programmes;
        for c in colonnes {
            let b = r(c.x, z.y + 4.0, c.w - 4.0, TETE - 7.0);
            let (g, actif) = (Geste::Trier(c.n), c.n == tri);
            if self.dessus(&g) {
                t.plein(b, 7.0, self.teintes.touche);
            }
            let encre = if actif { self.teintes.texte } else { self.teintes.discret };
            // Au-dessus du titre d'une mesure : ce que tout le PC prend.
            let total = if programmes { self.total(c.n) } else { String::new() };
            let place = r(b.x + 8.0, if total.is_empty() { b.y } else { b.y + 15.0 }, b.w - 12.0, if total.is_empty() { b.h } else { 17.0 });
            let p = police(if total.is_empty() { 12.0 } else { 11.0 }, if actif { 600 } else { 400 });
            if !total.is_empty() {
                t.texte(&total, r(b.x + 2.0, b.y + 1.0, b.w - 6.0, 17.0), FORT.droite(), self.teintes.texte);
            }
            t.texte(c.titre, place, if c.droite { p.droite() } else { p }, encre);
            if actif {
                let lw = t.largeur(c.titre, p).min(place.w);
                let x = if c.droite { place.droite() - lw - 15.0 } else { place.x + lw + 3.0 };
                if x >= b.x - 2.0 {
                    t.picto(if inverse { '\u{E70D}' } else { '\u{E70E}' }, r(x, place.y, 12.0, place.h), 8.0, encre);
                }
            }
            self.viser(t, b, 7.0, &g);
            let aide = match (self.page, c.n) {
                (Page::Programmes, 3) => l("Ce qu'il lit et écrit dans des fichiers"),
                (Page::Programmes, 4) => l("Ce qu'il reçoit et envoie"),
                (Page::Programmes, 5) => l("Sa partie la plus occupée"),
                (Page::Programmes, 2) => l("Ce qu'il occupe à lui seul"),
                _ => "",
            };
            self.zone(b, g, aide);
        }
        t.plein(r(z.x + 12.0, z.y + TETE - 2.0, z.w - 24.0, 1.0), 0.0, self.teintes.creux);
    }
    fn total(&self, n: usize) -> String {
        let p = &self.perf;
        match n {
            1 => pour_cent(p.cpu),
            2 => pour_cent(p.pris as f32 / p.total.max(1) as f32 * 100.0),
            3 => debit(p.disques.iter().map(|d| d.lu + d.ecrit).sum()),
            4 => debit(p.reseaux.iter().map(|r| r.recu + r.envoye).sum()),
            5 => pour_cent(p.cartes.iter().map(|c| c.usage).fold(0.0, f32::max)),
            _ => String::new(),
        }
    }
    fn mesure(&self, x: &Total, n: usize) -> Case {
        let racine = |v: f32| v.clamp(0.0, 1.0).sqrt();
        match n {
            1 => Case(pour_cent(x.cpu), racine(x.cpu / 100.0), x.cpu < 0.05),
            2 => Case(mo(x.memoire as f64), racine(x.memoire as f32 / self.perf.total.max(1) as f32 * 2.0), false),
            3 => Case(debit(x.disque), racine(x.disque as f32 / 200e6), x.disque < 52_429.0),
            4 => x.reseau.map_or(Case("—".into(), 0.0, true), |v| Case(debit(v), racine(v as f32 / 50e6), v < 52_429.0)),
            _ => Case(pour_cent(x.gpu), racine(x.gpu / 100.0), x.gpu < 0.05),
        }
    }
    fn image_de(&mut self, rang: &Rang) -> Option<Rc<Image>> {
        let (chemin, paquet) = match &rang.id {
            Id::Groupe(c) | Id::Proc(c) => {
                let p = &self.procs[*self.par_cle.get(c)?];
                (p.chemin.clone()?, p.paquet.clone())
            }
            Id::Entree(..) => (std::sync::Arc::new(self.entrees.as_ref()?.get(rang.n?)?.fichier.clone()?), None),
            _ => return None,
        };
        self.fiches.de(&self.messager, &chemin, &paquet)?.image.clone()
    }
    fn rang(&mut self, t: &mut Toile, i: usize, z: R, colonnes: &[Colonne]) {
        let rang = self.rangs[i].clone();
        if let Id::Section(s) = rang.id {
            let nom = l(match s {
                Section::Applis => mot("Applications"),
                Section::Fond => mot("En arrière-plan"),
                Section::Windows => mot("Windows"),
            });
            let n = self.rangs[i + 1..].iter().take_while(|r| !matches!(r.id, Id::Section(_))).filter(|r| matches!(r.id, Id::Groupe(_)) && r.n.is_some()).count();
            t.texte(nom, r(z.x + 10.0, z.y + 5.0, z.w - 20.0, z.h - 6.0), police(13.0, 700), self.teintes.accent);
            let x = z.x + 10.0 + t.largeur(nom, police(13.0, 700)) + 8.0;
            t.texte(&n.to_string(), r(x, z.y + 5.0, 60.0, z.h - 6.0), PETIT, self.teintes.discret);
            return;
        }
        let choisi = self.choix.as_ref() == Some(&rang.id);
        let ligne = r(z.x, z.y + 1.0, z.w - 10.0, z.h - 2.0);
        if choisi {
            t.plein(ligne, 8.0, self.teintes.choisi);
        } else if self.survole == Some(i) {
            t.plein(ligne, 8.0, self.teintes.survol);
        }
        let parti = rang.n.is_none();
        let encre = if parti { self.melange(self.eteint()) } else { self.teintes.texte };
        let discret = if parti { encre } else { self.teintes.discret };
        // Le nom, son icône, et de quoi déplier.
        let membre = self.page == Page::Programmes && matches!(rang.id, Id::Proc(_));
        let nom = &colonnes[0];
        let mut x = nom.x + 6.0;
        if self.page == Page::Programmes {
            if let Id::Groupe(c) = rang.id {
                let n = rang.n.map_or(1, |n| self.groupes[n].membres.len());
                if n > 1 {
                    let b = r(x - 2.0, z.y + 4.0, 24.0, 24.0);
                    let g = Geste::Deplier(c);
                    if self.dessus(&g) {
                        t.plein(b, 7.0, self.teintes.creux);
                    }
                    t.picto(if self.deplies.contains(&c) { '\u{E70D}' } else { '\u{E76C}' }, b, 9.0, discret);
                    self.zone(b, g, "");
                }
            }
            x += if membre { 48.0 } else { 24.0 };
        }
        if self.page != Page::Services {
            let ici = r(x, z.y + (z.h - 20.0) / 2.0, 20.0, 20.0);
            match self.image_de(&rang) {
                Some(m) => t.image(&m, ici, if parti { 0.4 } else { 1.0 }),
                None => t.picto('\u{ECAA}', ici, 15.0, discret),
            }
            x += 28.0;
        } else {
            let marche = rang.n.and_then(|n| self.services.as_ref()?.get(n)).is_some_and(|s| s.etat == Etat::EnMarche);
            t.plein(r(x + 2.0, z.y + z.h / 2.0 - 4.0, 8.0, 8.0), 4.0, if marche { self.teintes.accent } else { self.teintes.creux });
            x += 20.0;
        }
        let place = r(x, z.y, (nom.x + nom.w - 8.0 - x).max(10.0), z.h);
        let fini = l("fermé");
        let suite: String = match (&rang.id, rang.n) {
            (_, None) => fini.into(),
            (Id::Groupe(_), Some(n)) => {
                let g = &self.groupes[n];
                let f = g.membres.iter().flat_map(|m| &self.procs[*m].fenetres).collect::<Vec<_>>();
                let fige = f.iter().any(|f| f.figee);
                let veille = !fige && g.membres.iter().all(|m| self.procs[*m].suspendu);
                if fige { l("ne répond pas").into() } else if veille { l("en veille").into() } else if g.membres.len() > 1 { format!("({})", g.membres.len()) } else { String::new() }
            }
            (Id::Proc(_), Some(n)) if membre => self.procs[n].fenetres.first().map(|f| f.titre.clone()).unwrap_or_default(),
            _ => String::new(),
        };
        let lw = t.largeur(&rang.nom, TEXTE);
        t.texte(&rang.nom, place, TEXTE, encre);
        if !suite.is_empty() && lw + 30.0 < place.w {
            let alerte = rang.n.is_some() && suite == l("ne répond pas");
            t.texte(&suite, r(place.x + lw + 8.0, z.y, place.w - lw - 8.0, z.h), PETIT, if alerte { self.teintes.alerte } else { discret });
        }
        if parti {
            return;
        }
        let n = rang.n.unwrap_or(0);
        let total = match (&rang.id, self.page) {
            (Id::Groupe(_), _) => Some(self.groupes[n].total.clone()),
            (Id::Proc(_), _) => Some(Total::de(&self.procs[n])),
            _ => None,
        };
        for c in &colonnes[1..] {
            let b = r(c.x + 8.0, z.y, c.w - 16.0, z.h);
            let case = match self.page {
                Page::Programmes => self.mesure(total.as_ref().unwrap(), c.n),
                Page::Details => match c.n {
                    1 => Case(self.procs[n].cle.pid.to_string(), 0.0, false),
                    2 => Case(self.compte_de(n), 0.0, true),
                    3 => self.mesure(total.as_ref().unwrap(), 1),
                    4 => self.mesure(total.as_ref().unwrap(), 2),
                    5 => Case(self.procs[n].fils.to_string(), 0.0, true),
                    _ => Case(self.procs[n].ligne.as_deref().unwrap_or("").to_string(), 0.0, true),
                },
                Page::Demarrage => {
                    if c.n == 3 {
                        self.interrupteur(t, c, z, &rang, n);
                        continue;
                    }
                    if c.n == 1 { Case(self.nom_d_entree(n).1, 0.0, true) } else { Case(mot_source(self.entrees.as_ref().unwrap()[n].source).into(), 0.0, true) }
                }
                _ => {
                    let s = &self.services.as_ref().unwrap()[n];
                    match c.n {
                        1 => Case(s.nom.clone(), 0.0, true),
                        2 => Case(if self.en_route.contains(&rang.id) { l("Un instant...") } else { mot_etat(s.etat) }.into(), 0.0, s.etat != Etat::EnMarche),
                        3 => Case(mot_depart(s.depart).into(), 0.0, true),
                        _ => Case(if s.pid == 0 { String::new() } else { s.pid.to_string() }, 0.0, true),
                    }
                }
            };
            // Plus c'est occupé, plus la case se teinte.
            if case.1 > 0.03 {
                t.plein(r(c.x + 3.0, z.y + 3.0, c.w - 6.0, z.h - 6.0), 6.0, self.teintes.accent.a(case.1 * 0.30));
            }
            t.texte(&case.0, b, if c.droite { TEXTE.droite() } else { TEXTE }, if case.2 { discret } else { encre });
        }
    }
    fn bascule(&self, t: &mut Toile, i: R, allume: bool) {
        t.plein(i, 10.0, if allume { self.teintes.accent } else { self.teintes.creux });
        if !allume {
            t.bord(i, 10.0, 1.0, self.teintes.discret.a(0.5), self.teintes.discret.a(0.5));
        }
        let x = if allume { i.droite() - 17.0 } else { i.x + 3.0 };
        t.plein(r(x, i.y + 3.0, 14.0, 14.0), 7.0, if allume { self.teintes.flottant } else { self.teintes.texte });
    }
    fn interrupteur(&mut self, t: &mut Toile, c: &Colonne, z: R, rang: &Rang, n: usize) {
        let e = &self.entrees.as_ref().unwrap()[n];
        let (allume, verrou, admin) = (e.actif, e.verrou, e.source.admin() && !self.admin);
        let i = r(c.x + c.w - 48.0, z.y + 6.0, 36.0, 20.0);
        let attend = self.en_route.contains(&rang.id);
        t.texte(if attend { l("Un instant...") } else if verrou { l("Verrouillé") } else if allume { l("Oui") } else { l("Non") }, r(c.x + 30.0, z.y, c.w - 88.0, z.h), TEXTE.droite(), if allume { self.teintes.texte } else { self.teintes.discret });
        if admin && !attend {
            t.picto('\u{EA18}', r(c.x + 8.0, z.y, 20.0, z.h), 12.0, self.teintes.discret);
        }
        self.bascule(t, i, allume);
        if !verrou {
            self.zone(i.dedans(-4.0), Geste::Interrupteur(rang.id.clone()), if admin { l("Il vaut pour tout le PC : Windows demandera ton accord") } else { "" });
        }
    }

    // ------------------------------------------------------------- Performances ------
    pub fn volets(&self) -> Vec<Volet> {
        let p: &Perf = &self.perf;
        let un = |cle: String, nom: String, dit: String| {
            let courbe = self.histoire(&cle, 0, 100.0);
            Volet { cle, nom, dit, courbe }
        };
        let mut v = vec![
            un("cpu".into(), l("Processeur").into(), pour_cent(p.cpu)),
            un("memoire".into(), l("Mémoire").into(), tf("%1 sur %2", &[&taille(p.pris as f64), &taille(p.total as f64)])),
        ];
        for d in &p.disques {
            v.push(un(format!("disque{}", d.numero), if d.lettres.is_empty() { tf("Disque %1", &[&d.numero]) } else { tf("Disque %1", &[&d.lettres]) }, pour_cent(d.usage)));
        }
        for x in &p.reseaux {
            let cle = format!("reseau{}", x.id);
            let max = echelle(self.histoires.get(&cle).into_iter().flatten().fold(0.0, |m, v| m.max(v[0]).max(v[1])));
            v.push(Volet { courbe: self.histoire(&cle, 0, max), cle, nom: x.nom.clone(), dit: debit(x.recu + x.envoye) });
        }
        for (i, x) in p.cartes.iter().enumerate() {
            let nom = if p.cartes.len() > 1 { tf("Carte graphique %1", &[&(i + 1)]) } else { l("Carte graphique").into() };
            v.push(un(format!("carte{}", x.luid), nom, match x.degres {
                Some(d) => format!("{}   {}\u{a0}°C", pour_cent(x.usage), nombre(d as f64, 0)),
                None => pour_cent(x.usage),
            }));
        }
        v
    }
    fn histoire(&self, cle: &str, n: usize, max: f32) -> Vec<f32> {
        self.histoires.get(cle).map(|h| h.iter().map(|v| v[n] / max).collect()).unwrap_or_default()
    }
    fn performances(&mut self, t: &mut Toile, z: R) {
        let volets = self.volets();
        if !volets.iter().any(|v| v.cle == self.volet) {
            self.volet = "cpu".into();
        }
        let lw = (z.w * 0.32).clamp(150.0, 230.0);
        let h = ((z.h - 16.0) / volets.len() as f32).clamp(40.0, 62.0);
        for (i, v) in volets.iter().enumerate() {
            let b = r(z.x + 8.0, z.y + 8.0 + i as f32 * h, lw - 8.0, h - 4.0);
            let g = Geste::Volet(v.cle.clone());
            if v.cle == self.volet {
                t.plein(b, 10.0, self.teintes.choisi);
            } else if self.dessus(&g) {
                t.plein(b, 10.0, self.teintes.touche);
            }
            let dessin = if lw > 190.0 { 62.0 } else { 0.0 };
            if dessin > 0.0 {
                let c = r(b.x + 8.0, b.y + 8.0, dessin - 8.0, b.h - 16.0);
                t.plein(c, 5.0, self.teintes.survol);
                t.decouper(c);
                t.courbe(c, &v.courbe, c.w / (POINTS - 1) as f32, 1.4, self.teintes.accent, 0.28);
                t.rendre();
            }
            let x = b.x + dessin + 10.0;
            t.texte(&v.nom, r(x, b.y + b.h / 2.0 - 19.0, b.droite() - x - 6.0, 19.0), FORT, self.teintes.texte);
            t.texte(&v.dit, r(x, b.y + b.h / 2.0, b.droite() - x - 6.0, 18.0), PETIT, self.teintes.discret);
            self.viser(t, b, 10.0, &g);
            self.zone(b, g, "");
        }
        let d = r(z.x + lw + 16.0, z.y + 12.0, z.w - lw - 32.0, z.h - 24.0);
        t.plein(r(z.x + lw + 4.0, z.y + 12.0, 1.0, z.h - 24.0), 0.0, self.teintes.creux);
        self.volet_ouvert(t, d);
    }
    /// Une grande courbe, avec ses repères.
    fn courbe(&self, t: &mut Toile, z: R, series: &[Vec<f32>], haut: &str) {
        t.plein(z, 10.0, self.teintes.survol);
        for i in 1..4 {
            t.plein(r(z.x + 1.0, z.y + z.h * i as f32 / 4.0, z.w - 2.0, 1.0), 0.0, self.teintes.creux.a(self.teintes.creux.3 * 0.7));
        }
        t.decouper(z.dedans(1.0));
        let pas = z.w / (POINTS - 1) as f32;
        for (i, s) in series.iter().enumerate().rev() {
            t.courbe(z.dedans(1.0), s, pas, if i == 0 { 2.0 } else { 1.6 }, if i == 0 { self.teintes.accent } else { self.teintes.alerte }, if i == 0 { 0.30 } else { 0.0 });
        }
        t.rendre();
        t.bord(z, 10.0, 1.0, self.teintes.bord.0, self.teintes.bord.1);
        if !haut.is_empty() {
            // Une courbe tout en haut passe derrière.
            let lw = t.largeur(haut, police(11.0, 400));
            t.plein(r(z.droite() - lw - 14.0, z.y + 3.0, lw + 11.0, 17.0), 6.0, self.teintes.flottant.a(0.72));
            t.texte(haut, r(z.x + 8.0, z.y + 3.0, z.w - 16.0, 17.0), police(11.0, 400).droite(), self.teintes.texte);
        }
        if z.h > 90.0 {
            let s = (POINTS - 1) as f32 * self.reglages.rythme as f32 / 1000.0;
            t.texte(&if s < 120.0 { tf("%1 dernières secondes", &[&(s as u32)]) } else { tf("%1 dernières minutes", &[&(s as u32 / 60)]) }, r(z.x + 8.0, z.bas() - 19.0, z.w - 16.0, 16.0), police(11.0, 400), self.teintes.discret);
        }
    }
    /// Des nombres et leur nom, en colonnes de même largeur.
    fn faits(&self, t: &mut Toile, z: R, v: &[(&'static str, String)]) -> f32 {
        let n = ((z.w / 128.0) as usize).clamp(2, 5).min(v.len().max(1));
        let w = z.w / n as f32;
        for (i, (nom, x)) in v.iter().enumerate() {
            let b = r(z.x + (i % n) as f32 * w, z.y + (i / n) as f32 * 44.0, w - 8.0, 40.0);
            t.texte(nom, r(b.x, b.y, b.w, 17.0), police(11.5, 400), self.teintes.discret);
            t.texte(x, r(b.x, b.y + 16.0, b.w, 22.0), police(15.0, 600), self.teintes.texte);
        }
        v.len().div_ceil(n) as f32 * 44.0
    }
    fn legende(&self, t: &mut Toile, x: f32, y: f32, v: [&'static str; 2]) {
        let mut x = x;
        for (i, s) in v.into_iter().enumerate() {
            t.plein(r(x, y + 7.0, 14.0, 3.0), 1.5, if i == 0 { self.teintes.accent } else { self.teintes.alerte });
            t.texte(s, r(x + 20.0, y, 160.0, 17.0), police(11.5, 400), self.teintes.discret);
            x += 20.0 + t.largeur(s, police(11.5, 400)) + 18.0;
        }
    }
    fn volet_ouvert(&mut self, t: &mut Toile, z: R) {
        let p = self.perf.clone();
        let volet = self.volet.clone();
        let titre = |s: &Appli, t: &mut Toile, a: &str, b: &str, c: &str| {
            let grand = police(24.0, 600);
            let lw = t.largeur(c, grand);
            t.texte(a, r(z.x, z.y - 2.0, z.w - lw - 10.0, 24.0), police(17.0, 600), s.teintes.texte);
            t.texte(b, r(z.x, z.y + 21.0, z.w - lw - 10.0, 18.0), PETIT, s.teintes.discret);
            t.texte(c, r(z.x, z.y, z.w, 34.0), grand.droite(), s.teintes.texte);
        };
        let haut = z.y + 46.0;
        let numero = |s: &str| volet.strip_prefix(s).and_then(|n| n.parse::<u64>().ok());
        if volet == "memoire" {
            titre(self, t, l("Mémoire"), &taille(p.total as f64), &pour_cent(p.pris as f32 / p.total.max(1) as f32 * 100.0));
            let h = (z.bas() - haut - 100.0).max(60.0);
            self.courbe(t, r(z.x, haut, z.w, h), &[self.histoire("memoire", 0, 100.0)], &cent());
            self.faits(t, r(z.x, haut + h + 12.0, z.w, 90.0), &[(l("Occupée"), taille(p.pris as f64)), (l("Libre"), taille(p.total.saturating_sub(p.pris) as f64)), (l("Promise aux programmes"), taille(p.valide as f64)), (l("Promise au plus"), taille(p.limite as f64)), (l("Gardée pour aller vite"), taille(p.cache as f64))]);
        } else if let Some(d) = numero("disque").and_then(|n| p.disques.iter().find(|d| d.numero as u64 == n)) {
            titre(self, t, &if d.lettres.is_empty() { tf("Disque %1", &[&d.numero]) } else { tf("Disque %1", &[&d.lettres]) }, &d.nom, &pour_cent(d.usage));
            let h = ((z.bas() - haut - 104.0) / 2.0).max(40.0);
            self.courbe(t, r(z.x, haut, z.w, h), &[self.histoire(&volet, 0, 100.0)], &cent());
            let cle = format!("debit{}", d.numero);
            let max = echelle(self.histoires.get(&cle).into_iter().flatten().fold(0.0, |m, v| m.max(v[0]).max(v[1])));
            let y = haut + h + 22.0;
            self.legende(t, z.x, y - 20.0, [l("Lecture"), l("Écriture")]);
            self.courbe(t, r(z.x, y, z.w, h), &[self.histoire(&cle, 0, max), self.histoire(&cle, 1, max)], &format!("{}/s", rond(max)));
            self.faits(t, r(z.x, y + h + 12.0, z.w, 50.0), &[(l("Occupé"), pour_cent(d.usage)), (l("Lecture"), debit(d.lu)), (l("Écriture"), debit(d.ecrit)), (l("Taille"), taille(d.taille as f64))]);
        } else if let Some(x) = numero("reseau").and_then(|n| p.reseaux.iter().find(|d| d.id == n)) {
            titre(self, t, &x.nom, &x.materiel, &debit(x.recu + x.envoye));
            let max = echelle(self.histoires.get(&volet).into_iter().flatten().fold(0.0, |m, v| m.max(v[0]).max(v[1])));
            let h = (z.bas() - haut - 82.0).max(60.0);
            self.legende(t, z.x, haut - 2.0, [l("Reçu"), l("Envoyé")]);
            self.courbe(t, r(z.x, haut + 20.0, z.w, h), &[self.histoire(&volet, 0, max), self.histoire(&volet, 1, max)], &format!("{}/s", rond(max)));
            self.faits(t, r(z.x, haut + h + 32.0, z.w, 50.0), &[(l("Reçu"), debit(x.recu)), (l("Envoyé"), debit(x.envoye)), (l("Vitesse de la connexion"), if x.vitesse >= 1_000_000_000 { format!("{} Gbit/s", nombre(x.vitesse as f64 / 1e9, 1)) } else { format!("{} Mbit/s", nombre(x.vitesse as f64 / 1e6, 0)) })]);
        } else if let Some(x) = numero("carte").and_then(|n| p.cartes.iter().find(|d| d.luid == n)) {
            titre(self, t, l("Carte graphique"), &x.nom, &pour_cent(x.usage));
            let h = ((z.bas() - haut - 148.0) / 2.0).max(40.0);
            self.courbe(t, r(z.x, haut, z.w, h), &[self.histoire(&volet, 0, 100.0)], &cent());
            let y = haut + h + 22.0;
            t.texte(l("Mémoire de la carte"), r(z.x, y - 20.0, z.w, 17.0), police(11.5, 400), self.teintes.discret);
            self.courbe(t, r(z.x, y, z.w, h), &[self.histoire(&format!("video{}", x.luid), 0, 100.0)], &taille(x.total as f64));
            let mut f = vec![(l("Occupée"), pour_cent(x.usage)), (l("Mémoire de la carte"), tf("%1 sur %2", &[&taille(x.memoire as f64), &taille(x.total as f64)]))];
            if let Some(d) = x.degres {
                f.push((l("Température"), format!("{}\u{a0}°C", nombre(d as f64, 0))));
            }
            let occupe = |quoi: &[&str]| x.moteurs.iter().filter(|m| quoi.iter().any(|q| m.0.contains(q))).map(|m| m.1).fold(0.0, f32::max);
            f.extend([(l("Images 3D"), pour_cent(occupe(&["3D"]))), (l("Copie"), pour_cent(occupe(&["Copy"]))), (l("Lecture de vidéo"), pour_cent(occupe(&["Decode"]))), (l("Création de vidéo"), pour_cent(occupe(&["Encode"]))), (l("Calcul"), pour_cent(occupe(&["Compute"])))]);
            self.faits(t, r(z.x, y + h + 12.0, z.w, 90.0), &f);
        } else {
            let (nom, mhz, coeurs, logiques) = self.processeur.clone();
            titre(self, t, l("Processeur"), &nom, &pour_cent(p.cpu));
            let n = p.coeurs.len().max(1);
            let bas = 96.0;
            // Une petite courbe par cœur, toutes de la même taille.
            let colonnes = (1..=n).filter(|c| z.w / *c as f32 >= 58.0).min_by_key(|c| { let l = n.div_ceil(*c); ((l as f32 * 34.0 - (z.bas() - haut - bas) * 0.42).abs() as u32, *c) }).unwrap_or(1);
            let lignes = n.div_ceil(colonnes) as f32;
            let hc = ((z.bas() - haut - bas) * 0.5 / lignes).clamp(16.0, 46.0);
            let h = (z.bas() - haut - bas - lignes * hc - 24.0).max(50.0);
            self.courbe(t, r(z.x, haut, z.w, h), &[self.histoire("cpu", 0, 100.0)], &cent());
            t.texte(l("Cœur par cœur"), r(z.x, haut + h + 4.0, z.w, 17.0), police(11.5, 400), self.teintes.discret);
            let y = haut + h + 23.0;
            let w = z.w / colonnes as f32;
            for i in 0..n {
                let b = r(z.x + (i % colonnes) as f32 * w, y + (i / colonnes) as f32 * hc, w - 4.0, hc - 4.0);
                t.plein(b, 5.0, self.teintes.survol);
                t.decouper(b);
                t.courbe(b, &self.histoire(&format!("coeur{i}"), 0, 100.0), b.w / (POINTS - 1) as f32, 1.3, self.teintes.accent, 0.30);
                t.rendre();
            }
            let mut f = vec![(l("Programmes"), nombre(p.nombre as f64, 0)), (l("Fils"), nombre(p.fils as f64, 0)), (l("Poignées"), nombre(p.prises as f64, 0)), (l("Allumé depuis"), duree(p.depuis))];
            if coeurs > 0 {
                f.push((l("Cœurs"), tf("%1 (%2 logiques)", &[&coeurs, &logiques])));
            }
            if mhz > 0 {
                f.push((l("Vitesse de base"), format!("{} GHz", nombre(mhz as f64 / 1000.0, 2))));
            }
            self.faits(t, r(z.x, z.bas() - bas + 8.0, z.w, 90.0), &f);
        }
    }

    // ----------------------------------------------------------------- En bas ------
    fn etat(&mut self, t: &mut Toile, p: &Parties) {
        let (w, h) = self.taille;
        let y = h - ETAT;
        let droite = match self.page {
            Page::Programmes | Page::Details if self.fige => l("L'ordre ne bouge pas pendant que tu choisis").to_string(),
            Page::Programmes | Page::Details => tf("%1 programmes, %2 fils", &[&self.perf.nombre, &self.perf.fils]),
            Page::Demarrage => {
                let v = self.entrees.as_deref().unwrap_or(&[]);
                tf("%1 sur %2 s'ouvrent avec Windows", &[&v.iter().filter(|e| e.actif).count(), &v.len()])
            }
            Page::Services => {
                let v = self.services.as_deref().unwrap_or(&[]);
                tf("%1 en marche sur %2", &[&v.iter().filter(|e| e.etat == Etat::EnMarche).count(), &v.len()])
            }
            Page::Performances => tf("Allumé depuis %1", &[&duree(self.perf.depuis)]),
        };
        let ld = t.largeur(&droite, PETIT) + 2.0;
        let x = p.contenu.x + 8.0;
        t.texte(&droite, r(w - MARGE - 8.0 - ld, y, ld, ETAT), PETIT.droite(), self.teintes.discret);
        // Ce qu'on sait de plus sur la ligne choisie.
        let gauche = match &self.choix {
            Some(Id::Service(_)) => self.description.1.clone(),
            Some(Id::Entree(..)) => self.entree_choisie().map(|e| e.commande.clone()).unwrap_or_default(),
            Some(Id::Groupe(_) | Id::Proc(_)) if self.page.processus() => self.fichier_choisi().map(|p| p.display().to_string()).unwrap_or_default(),
            _ => String::new(),
        };
        t.texte(&gauche, r(x, y, (w - MARGE - ld - 24.0 - x).max(0.0), ETAT), PETIT, self.teintes.discret);
    }
    /// Ce qui s'ouvre par-dessus : toujours plein, jamais du verre sur du verre.
    fn plein(&self, t: &mut Toile, z: R, rayon: f32) {
        t.ombre(z, rayon, 18.0, 0.34);
        t.plein(z, rayon, self.teintes.flottant);
        t.bord(z, rayon, 1.0, self.teintes.bord.0, self.teintes.bord.1);
    }
    fn voile(&mut self, t: &mut Toile) {
        let (w, h) = self.taille;
        t.plein(r(0.0, 0.0, w, h), 0.0, C::NOIR.a(if self.teintes.sombre { 0.42 } else { 0.28 }));
        self.zones.clear();
        self.zone(r(0.0, 0.0, w, h), Geste::Rien, "");
    }
    fn reponses(&mut self, t: &mut Toile, z: R, oui: &str, danger: bool, sur_oui: Option<bool>) {
        let (lo, ln) = (t.largeur(oui, FORT) + 32.0, t.largeur(l("Annuler"), FORT) + 32.0);
        let y = z.bas() - 52.0;
        let accent = self.teintes.accent;
        let tour = |t: &mut Toile, b: R| t.bord(b.dedans(-3.0), 13.0, 2.0, accent, accent);
        let b = r(z.droite() - 20.0 - lo, y, lo, 34.0);
        let g = Geste::Reponse(true);
        let plein = if danger { ROUGE } else { self.teintes.pastille };
        t.plein(b, 10.0, if self.dessus(&g) { plein.vers(if danger { C::BLANC } else { accent }, 0.14) } else { plein });
        if sur_oui.unwrap_or(self.vise == Some(g.clone())) {
            tour(t, b);
        }
        t.texte(oui, b, FORT.centre(), if danger { C::BLANC } else { self.teintes.sur_pastille });
        self.zone(b, g, "");
        let b = r(b.x - 10.0 - ln, y, ln, 34.0);
        let g = Geste::Reponse(false);
        t.plein(b, 10.0, if self.dessus(&g) { self.teintes.creux } else { self.teintes.touche });
        t.bord(b, 10.0, 1.0, self.teintes.bord.0, self.teintes.bord.1);
        if sur_oui.map_or(self.vise == Some(g.clone()), |s| !s) {
            tour(t, b);
        }
        t.texte(l("Annuler"), b, FORT.centre(), self.teintes.texte);
        self.zone(b, g, "");
    }
    fn par_dessus(&mut self, t: &mut Toile) {
        let (w, h) = self.taille;
        if self.options {
            self.panneau_options(t);
        }
        if let Some(b) = self.bulle.clone() {
            let lb = t.largeur(&b, TEXTE).min(w - 120.0);
            // Une longue phrase passe à la ligne au lieu d'être coupée.
            let ht = t.hauteur(&b, TEXTE.plusieurs(), lb + 1.0);
            let z = r((w - lb - 36.0) / 2.0, h - ETAT - 24.0 - ht - 16.0, lb + 36.0, ht + 22.0);
            self.plein(t, z, 12.0);
            self.zone(z, Geste::Rien, "");
            t.texte(&b, r(z.x + 18.0, z.y + 11.0, lb + 2.0, ht + 2.0), TEXTE.plusieurs(), self.teintes.texte);
        }
        if let Some(q) = self.question.take() {
            self.voile(t);
            let lw = 460f32.min(w - 40.0);
            let ht = t.hauteur(&q.texte, TEXTE.plusieurs(), lw - 48.0).min(h - 200.0);
            let hq = t.hauteur(&q.titre, police(17.0, 600).plusieurs(), lw - 48.0).min(70.0);
            let z = r((w - lw) / 2.0, (h - ht - hq - 108.0) / 2.0, lw, ht + hq + 108.0);
            self.plein(t, z, 16.0);
            t.texte(&q.titre, r(z.x + 24.0, z.y + 20.0, z.w - 48.0, hq + 2.0), police(17.0, 600).plusieurs(), self.teintes.texte);
            t.texte(&q.texte, r(z.x + 24.0, z.y + 30.0 + hq, z.w - 48.0, ht + 4.0), TEXTE.plusieurs(), self.teintes.discret);
            self.reponses(t, z, &q.oui, q.danger, Some(q.sur_oui));
            self.question = Some(q);
        } else if let Some(p) = self.panneau.take() {
            self.voile(t);
            match &p {
                Panneau::Affinite { nom, masque, systeme, .. } => self.panneau_coeurs(t, nom, *masque, *systeme),
                Panneau::Executer { admin } => self.panneau_executer(t, *admin),
            }
            self.panneau = Some(p);
        }
        if let Some((s, x, y)) = self.bulle_aide.clone() {
            let lw = t.largeur(&s, PETIT).min(320.0);
            let lh = t.hauteur(&s, PETIT.plusieurs(), lw + 1.0);
            let z = r((x - lw / 2.0 - 10.0).clamp(6.0, (w - lw - 26.0).max(6.0)), (y + 22.0).min(h - lh - 20.0), lw + 20.0, lh + 12.0);
            self.plein(t, z, 8.0);
            t.texte(&s, r(z.x + 10.0, z.y + 6.0, lw + 2.0, lh + 2.0), PETIT.plusieurs(), self.teintes.texte);
        }
    }
    fn panneau_options(&mut self, t: &mut Toile) {
        let p = self.parties();
        let h = 344.0;
        let z = r(p.cote.droite() + 6.0, (self.taille.1 - ETAT - h).max(HAUT), 316.0, h);
        self.plein(t, z, 14.0);
        self.zone(z, Geste::Rien, "");
        t.texte(l("Couleurs"), r(z.x + 16.0, z.y + 12.0, 200.0, 20.0), FORT, self.teintes.texte);
        for (n, theme) in THEMES.iter().enumerate() {
            let b = r(z.x + 16.0 + n as f32 * 46.0, z.y + 38.0, 34.0, 34.0);
            t.degrade(b, 17.0, rvb(theme.lueurs[1]), rvb(theme.lueurs[2]));
            if n == self.reglages.theme {
                t.bord(b.dedans(-3.0), 20.0, 2.0, self.teintes.accent, self.teintes.accent);
            }
            self.viser(t, b, 17.0, &Geste::Theme(n));
            self.zone(b, Geste::Theme(n), noms_themes()[n]);
        }
        t.texte(l("Rafraîchir toutes les"), r(z.x + 16.0, z.y + 86.0, 260.0, 20.0), FORT, self.teintes.texte);
        for (n, ms) in RYTHMES.into_iter().enumerate() {
            let b = r(z.x + 16.0 + n as f32 * 72.0, z.y + 110.0, 66.0, 30.0);
            let (g, ici) = (Geste::Rythme(ms), self.reglages.rythme == ms);
            t.plein(b, 9.0, if ici { self.teintes.pastille } else if self.dessus(&g) { self.teintes.creux } else { self.teintes.touche });
            t.texte(&format!("{}\u{a0}s", if ms == 500 { nombre(0.5, 1) } else { nombre(ms as f64 / 1000.0, 0) }), b, FORT.centre(), if ici { self.teintes.sur_pastille } else { self.teintes.texte });
            self.viser(t, b, 9.0, &g);
            self.zone(b, g, "");
        }
        let nous = matches!(self.place, Place::Nous);
        for (i, (nom, dit, g, allume)) in [(l("Toujours devant"), l("Même devant un jeu en fenêtre"), Geste::ToujoursDevant, self.reglages.devant), (l("Remplacer celui de Windows"), l(mots_de_place(&self.place, self.place_vieille)), Geste::Remplacer, nous)].into_iter().enumerate() {
            let b = r(z.x + 8.0, z.y + 154.0 + i as f32 * 48.0, z.w - 16.0, 46.0);
            if self.dessus(&g) {
                t.plein(b, 9.0, self.teintes.touche);
            }
            t.texte(nom, r(b.x + 8.0, b.y + 4.0, b.w - 60.0, 20.0), FORT, self.teintes.texte);
            t.texte(dit, r(b.x + 8.0, b.y + 23.0, b.w - 60.0, 18.0), PETIT, self.teintes.discret);
            self.bascule(t, r(b.droite() - 44.0, b.y + 13.0, 36.0, 20.0), allume);
            self.viser(t, b, 9.0, &g);
            self.zone(b, g, "");
        }
        for (i, (nom, picto, g)) in [(l("Ouvrir celui de Windows"), '\u{E8A7}', Geste::CeluiDeWindows), (l("Relancer en administrateur"), '\u{EA18}', Geste::Elever)].into_iter().enumerate() {
            let b = r(z.x + 8.0, z.y + 258.0 + i as f32 * 38.0, z.w - 16.0, 36.0);
            let permis = g != Geste::Elever || !self.admin;
            if permis && self.dessus(&g) {
                t.plein(b, 9.0, self.teintes.touche);
            }
            let encre = if permis { self.teintes.texte } else { self.melange(self.eteint()) };
            t.picto(picto, r(b.x + 6.0, b.y, 26.0, b.h), 14.0, encre);
            t.texte(nom, r(b.x + 38.0, b.y, b.w - 46.0, b.h), TEXTE, encre);
            self.viser(t, b, 9.0, &g);
            self.zone(b, if permis { g } else { Geste::Rien }, "");
        }
    }
    fn panneau_coeurs(&mut self, t: &mut Toile, nom: &str, masque: usize, systeme: usize) {
        let (w, h) = self.taille;
        let v: Vec<usize> = (0..usize::BITS as usize).filter(|i| systeme >> i & 1 != 0).collect();
        let lw = 460f32.min(w - 40.0);
        let n = ((lw - 48.0) / 46.0) as usize;
        let lignes = v.len().div_ceil(n) as f32;
        let ht = 190.0 + lignes * 38.0;
        let z = r((w - lw) / 2.0, (h - ht) / 2.0, lw, ht);
        self.plein(t, z, 16.0);
        t.texte(&tf("Les cœurs de « %1 »", &[&nom]), r(z.x + 24.0, z.y + 18.0, z.w - 48.0, 28.0), police(17.0, 600), self.teintes.texte);
        t.texte(l("Il ne travaillera que sur ceux qui sont allumés. Windows l'oublie quand il se ferme."), r(z.x + 24.0, z.y + 50.0, z.w - 48.0, 40.0), TEXTE.plusieurs(), self.teintes.discret);
        for (i, c) in v.iter().enumerate() {
            let b = r(z.x + 24.0 + (i % n) as f32 * 46.0, z.y + 96.0 + (i / n) as f32 * 38.0, 40.0, 32.0);
            let (g, oui) = (Geste::Coeur(*c), masque >> c & 1 != 0);
            t.plein(b, 9.0, if oui { self.teintes.pastille } else if self.dessus(&g) { self.teintes.creux } else { self.teintes.touche });
            t.texte(&c.to_string(), b, FORT.centre(), if oui { self.teintes.sur_pastille } else { self.teintes.texte });
            self.viser(t, b, 9.0, &g);
            self.zone(b, g, "");
        }
        let b = r(z.x + 20.0, z.bas() - 52.0, t.largeur(l("Tous"), FORT) + 32.0, 34.0);
        t.plein(b, 10.0, if self.dessus(&Geste::TousLesCoeurs) { self.teintes.creux } else { self.teintes.touche });
        t.texte(l("Tous"), b, FORT.centre(), self.teintes.texte);
        self.viser(t, b, 10.0, &Geste::TousLesCoeurs);
        self.zone(b, Geste::TousLesCoeurs, "");
        self.reponses(t, z, l("Choisir"), false, None);
    }
    pub fn place_du_champ(&self, q: QuelChamp) -> R {
        let (w, h) = self.taille;
        match q {
            QuelChamp::Recherche => {
                let z = self.parties().recherche;
                r(z.x + 34.0, z.y + 6.0, z.w - 66.0, 20.0)
            }
            QuelChamp::Tache => {
                let lw = 460f32.min(w - 40.0);
                r((w - lw) / 2.0 + 36.0, (h - 226.0) / 2.0 + 85.0, lw - 72.0, 20.0)
            }
        }
    }
    fn panneau_executer(&mut self, t: &mut Toile, admin: bool) {
        let (w, h) = self.taille;
        let lw = 460f32.min(w - 40.0);
        let z = r((w - lw) / 2.0, (h - 226.0) / 2.0, lw, 226.0);
        self.plein(t, z, 16.0);
        t.texte(l("Exécuter une nouvelle tâche"), r(z.x + 24.0, z.y + 18.0, z.w - 48.0, 28.0), police(17.0, 600), self.teintes.texte);
        t.texte(l("Un programme, un dossier, un document ou une adresse."), r(z.x + 24.0, z.y + 46.0, z.w - 48.0, 20.0), TEXTE, self.teintes.discret);
        let b = r(z.x + 24.0, z.y + 78.0, z.w - 48.0, 34.0);
        t.plein(b, 10.0, self.teintes.survol);
        let accent = if self.champ.is_some() { self.teintes.accent } else { self.teintes.discret.a(0.5) };
        t.bord(b, 10.0, if self.champ.is_some() { 2.0 } else { 1.0 }, accent, accent);
        self.zone(b, Geste::Ecrire, "");
        let b = r(z.x + 16.0, z.y + 122.0, z.w - 32.0, 34.0);
        let g = Geste::Administrateur;
        if self.dessus(&g) {
            t.plein(b, 9.0, self.teintes.touche);
        }
        let case = r(b.x + 8.0, b.y + 8.0, 18.0, 18.0);
        t.plein(case, 5.0, if admin { self.teintes.accent } else { self.teintes.touche });
        if admin {
            t.picto('\u{E73E}', case, 11.0, self.teintes.flottant);
        } else {
            t.bord(case, 5.0, 1.5, self.teintes.discret, self.teintes.discret);
        }
        t.texte(l("Avec les droits d'administrateur"), r(b.x + 36.0, b.y, b.w - 44.0, b.h), TEXTE, self.teintes.texte);
        self.viser(t, b, 9.0, &g);
        self.zone(b, g, "");
        self.reponses(t, z, l("Ouvrir"), false, None);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn nombres() {
        assert_eq!((nombre(1234567.0, 0).as_str(), nombre(0.04, 1).as_str(), nombre(-1234.5, 1).as_str(), nombre(999.96, 1).as_str()), ("1\u{202f}234\u{202f}567", "0,0", "-1\u{202f}234,5", "1\u{202f}000,0"));
        assert_eq!((taille(512.0 * 1024.0), taille(1536.0 * 1048576.0), taille(2e12)), ("512\u{a0}Ko".into(), "1,50\u{a0}Go".into(), "1,82\u{a0}To".into()));
        assert_eq!((rond(echelle(0.0)), rond(echelle(3e7)), echelle(1e12) >= 1e12), ("100\u{a0}Ko".into(), "50\u{a0}Mo".into(), true));
    }
}
