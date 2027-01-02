//! Ce qui se voit. Un fond net, des panneaux de verre plus clairs que lui, jamais l'un sur l'autre ; ce qui s'ouvre par-dessus est plein.
use crate::appli::*;
use crate::chemins;
use crate::grille::Grille;
use crate::images::Cle;
use crate::langue::{anglais, mot, t, tf};
use crate::lien::Voulu;
use crate::liste::{Entree, Par, Sorte, Souci, PARS};
use crate::reglages::Vue;
use crate::themes::THEMES;
use crate::toile::*;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{FILETIME, RECT, SYSTEMTIME};
use windows::Win32::Globalization::*;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// Le bandeau des onglets : le tirer déplace la fenêtre.
pub const HAUT: f32 = 44.0;
const BARRE: f32 = 48.0;
const ETAT: f32 = 30.0;
const MARGE: f32 = 10.0;
const COTE: f32 = 218.0;
const APERCU: f32 = 290.0;
const TETE: f32 = 30.0;
/// Dans la Corbeille, la rangée de ses boutons.
const BANDE: f32 = 46.0;
const LIGNE: f32 = 30.0;
const TEXTE: Police = police(13.0, 400);
const FORT: Police = police(13.0, 600);
const PETIT: Police = police(12.0, 400);

pub fn noms_themes() -> [&'static str; 6] {
    [t("Nuit bleue"), t("Ultraviolet"), t("Braise"), t("Forêt"), t("Graphite"), t("Matin clair")]
}
/// Trop long pour sa place, un chemin garde sa fin : c'est elle qui dit où.
fn par_la_fin(d: &str, place: f32, largeur: &mut dyn FnMut(&str) -> f32) -> String {
    let mut s = d.to_string();
    let mut debut = 0;
    while largeur(&s) > place {
        let Some(n) = d[debut..].trim_start_matches('\\').find('\\') else { break };
        debut += d[debut..].len() - d[debut..].trim_start_matches('\\').len() + n;
        s = format!("…{}", &d[debut..]);
    }
    s
}
/// « 12 345 » ou « 12,345 ».
pub fn nombre(n: usize) -> String {
    let s = n.to_string();
    let mut r = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            r.push(if anglais() { ',' } else { '\u{202f}' });
        }
        r.push(c);
    }
    r
}
pub fn taille(o: u64) -> String {
    let unites = if anglais() { ["bytes", "KB", "MB", "GB", "TB"] } else { ["octets", "Ko", "Mo", "Go", "To"] };
    if o < 1024 {
        return format!("{o} {}", if o < 2 { unites[0].trim_end_matches('s') } else { unites[0] });
    }
    let (mut v, mut i) = (o as f64, 0);
    while v >= 1023.95 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    let s = if v >= 99.95 { format!("{v:.0}") } else { format!("{v:.1}").trim_end_matches(".0").to_string() };
    format!("{} {}", if anglais() { s } else { s.replace('.', ",") }, unites[i])
}
/// Le jour et l'heure d'ici, écrits comme Windows les écrit.
pub fn date(d: i64) -> String {
    if d <= 0 {
        return String::new();
    }
    let f = FILETIME { dwLowDateTime: d as u32, dwHighDateTime: (d >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let (mut a, mut b) = ([0u16; 40], [0u16; 40]);
    unsafe {
        if FileTimeToSystemTime(&f, &mut u).and_then(|_| SystemTimeToTzSpecificLocalTime(None, &u, &mut l)).is_err() {
            return String::new();
        }
        let n = GetDateFormatEx(None, DATE_SHORTDATE, Some(&l), None, Some(&mut a), None).max(1) as usize;
        let m = GetTimeFormatEx(None, TIME_NOSECONDS, Some(&l), None, Some(&mut b)).max(1) as usize;
        format!("{} {}", String::from_utf16_lossy(&a[..n - 1]), String::from_utf16_lossy(&b[..m - 1]))
    }
}
/// Ce qu'on dit d'un endroit qui ne s'ouvre pas : une phrase, puis quoi faire.
pub fn souci(s: &Souci) -> (&'static str, String) {
    match s {
        Souci::Introuvable => (t("Ce dossier n'est pas là"), t("Il a été déplacé, renommé ou supprimé.").into()),
        Souci::Ferme => (t("Windows garde ce dossier fermé"), t("Il est réservé à Windows, à un administrateur ou à une autre personne.").into()),
        Souci::Debranche => (t("Ce disque ne répond pas"), t("Vérifie qu'il est branché, ou que le réseau marche, puis appuie sur F5.").into()),
        Souci::Autre(m) => (t("Ce dossier ne s'ouvre pas"), m.clone()),
        Souci::Fichier | Souci::Arrete => (t("Ce dossier ne s'ouvre pas"), String::new()),
    }
}

/// Où est chaque partie de la fenêtre.
#[derive(Clone, Copy, Debug, Default)]
pub struct Parties {
    pub cote: Option<R>,
    pub contenu: R,
    pub apercu: Option<R>,
    pub adresse: R,
    pub recherche: R,
}
/// Les colonnes de la liste, de gauche à droite : ce qu'elles montrent, où elles commencent, leur largeur.
#[derive(Clone, Copy, PartialEq)]
pub enum Colonne {
    Par(Par),
    Ou,
}
impl Appli {
    pub fn parties(&self) -> Parties {
        let (w, h) = self.taille;
        let (y, bas) = (HAUT + BARRE, h - ETAT);
        let cote = (w >= 640.0).then(|| r(MARGE, y, COTE, bas - y));
        let g = cote.map_or(MARGE, |c| c.droite() + MARGE);
        let apercu = (self.reglages.apercu && w - g >= 640.0 && self.onglets.get(self.ici).is_some_and(|o| o.lieu != Lieu::Accueil)).then(|| r(w - MARGE - APERCU, y, APERCU, bas - y));
        let d = apercu.map_or(w - MARGE, |a| a.x - MARGE);
        // La barre : flèches, adresse, recherche, puis les boutons.
        let boutons = if w >= 760.0 { 6.0 * 36.0 + 14.0 } else { 36.0 };
        let recherche = (w * 0.2).clamp(130.0, 240.0);
        let (ga, ha) = (MARGE + 4.0 * 36.0 + 4.0, HAUT + 6.0);
        let dr = w - MARGE - boutons - 8.0 - recherche;
        Parties { cote, contenu: r(g, y, d - g, bas - y), apercu, adresse: r(ga, ha, dr - 8.0 - ga, 34.0), recherche: r(dr, ha, recherche, 34.0) }
    }
    /// Prépare la grille de la liste, à la taille de la fenêtre.
    pub fn mesurer(&mut self) {
        let c = self.parties().contenu;
        let o = self.onglet();
        let n = o.ordre.len();
        let bande = if o.lieu.corbeille() { BANDE } else { 0.0 };
        let dedans = r(c.x + 6.0, c.y + 6.0 + bande, c.w - 20.0, c.h - 12.0 - bande);
        self.grille = if o.lieu == Lieu::Accueil {
            Grille::cases(dedans, 250.0, 76.0, n)
        } else {
            match o.vue {
                Vue::Liste => Grille::lignes(r(dedans.x, dedans.y + TETE, dedans.w, dedans.h - TETE), LIGNE, n),
                Vue::Icones => Grille::cases(dedans, 118.0, 118.0, n),
                Vue::Grandes => Grille::cases(dedans, 196.0, 210.0, n),
            }
        };
        let m = self.grille.defile_max();
        let o = self.onglet_mut();
        o.defile = o.defile.clamp(0.0, m);
    }
    pub fn colonnes(&self) -> Vec<(Colonne, f32, f32)> {
        let z = self.grille.zone;
        if self.onglet().lieu.corbeille() {
            // Jamais sans le dossier d'avant : c'est ce qui dit où l'élément reviendra.
            let mut v = vec![(Par::Taille, 92.0)];
            if z.w >= 520.0 {
                v.push((Par::Date, 136.0));
            }
            v.push((Par::Ou, (z.w * 0.36).max(110.0)));
            let mut d = z.droite() - 8.0;
            let mut r: Vec<(Colonne, f32, f32)> = v.into_iter().map(|(p, w)| {
                d -= w;
                (Colonne::Par(p), d, w)
            }).collect();
            r.push((Colonne::Par(Par::Nom), z.x + 8.0, d - z.x - 8.0));
            r.reverse();
            return r;
        }
        let recherche = self.onglet().liste.sorte == Sorte::Recherche;
        let mut v = vec![(Colonne::Par(Par::Taille), 92.0)];
        if z.w >= 560.0 {
            v.push((Colonne::Par(Par::Genre), 170.0));
        }
        if z.w >= 430.0 {
            v.push((Colonne::Par(Par::Date), 136.0));
        }
        if recherche {
            v.retain(|c| c.0 != Colonne::Par(Par::Genre));
            v.push((Colonne::Ou, (z.w * 0.32).max(120.0)));
        }
        let mut d = z.droite() - 8.0;
        let mut r: Vec<(Colonne, f32, f32)> = v.into_iter().map(|(c, w)| {
            d -= w;
            (c, d, w)
        }).collect();
        r.push((Colonne::Par(Par::Nom), z.x + 8.0, d - z.x - 8.0));
        r.reverse();
        r
    }
    /// La place du nom d'un élément : ce qu'on tient pour le glisser, et où il se renomme.
    pub fn place_du_nom(&mut self, pos: usize) -> R {
        let z = self.grille.rect(pos, self.onglet().defile);
        let o = self.onglet();
        if o.lieu == Lieu::Accueil {
            return z;
        }
        if o.vue == Vue::Liste {
            let c = self.colonnes().into_iter().find(|c| c.0 == Colonne::Par(Par::Nom)).map_or((0.0, 0.0), |c| (c.1, c.2));
            return r(c.0 + 28.0, z.y + 2.0, c.1 - 36.0, z.h - 4.0);
        }
        let i = self.cote_icone();
        r(z.x + 5.0, z.y + 8.0 + i + 5.0, z.w - 10.0, 36.0)
    }
    /// Là où un glissement prend l'élément, et pas le cadre de choix.
    pub fn prise(&mut self, pos: usize, x: f32) -> bool {
        if self.onglet().vue != Vue::Liste || self.onglet().lieu == Lieu::Accueil {
            return true;
        }
        let n = self.place_du_nom(pos);
        let Some(i) = self.onglet().elem(pos) else { return false };
        let nom = self.onglet().liste.nom(i).into_owned();
        let l = self.toile.as_mut().map_or(0.0, |t| t.largeur(&nom, TEXTE));
        x < n.x + l.min(n.w) + 8.0
    }
    fn cote_icone(&self) -> f32 {
        match self.onglet().vue {
            Vue::Liste => 18.0,
            Vue::Icones => 60.0,
            Vue::Grandes => 150.0,
        }
    }
    pub fn trouver(&self, x: f32, y: f32) -> Option<&Zone> {
        self.zones.iter().rev().find(|z| z.r.contient(x, y))
    }
    /// L'élément sous la souris, si rien n'est ouvert par-dessus.
    pub fn sous(&self, x: f32, y: f32) -> Option<usize> {
        if self.question.is_some() || self.trouver(x, y).is_some() {
            return None;
        }
        self.grille.sous(x, y, self.onglet().defile)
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
            self.mesurer();
            let l = self.grille.zone;
            let tout = zone.top as f32 <= l.y * self.k && zone.bottom as f32 >= l.bas() * self.k - 1.0 && zone.left as f32 <= l.x * self.k && zone.right as f32 >= l.droite() * self.k - 1.0;
            if tout {
                self.images.nouveau_dessin();
            }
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
    /// Le verre sous un champ où l'on écrit : d'un seul ton, le même que celui du champ, pour qu'on ne voie pas son cadre.
    pub fn verre_du_champ(&self, z: R) -> C {
        self.teintes.verre_uni((z.x + z.w / 2.0) / self.taille.0.max(1.0), (z.y + z.h / 2.0) / self.taille.1.max(1.0))
    }
    fn sous_le_champ(&self, t: &mut Toile, z: R, quoi: QuelChamp) {
        if self.champ.as_ref().is_some_and(|c| c.quoi == quoi) {
            t.plein(z, 11.0, self.verre_du_champ(z));
            t.bord(z, 11.0, 1.0, self.teintes.bord.0, self.teintes.bord.1);
        } else {
            self.verre(t, z, 11.0);
        }
    }
    fn dessus(&self, g: &Geste) -> bool {
        self.survol.as_ref() == Some(g)
    }
    /// Un bouton rond avec un pictogramme.
    fn bouton(&mut self, t: &mut Toile, z: R, p: char, g: Geste, aide: &'static str, permis: bool, allume: bool) {
        let c = &self.teintes;
        if allume {
            t.plein(z.dedans(2.0), 9.0, c.pastille);
        } else if permis && self.dessus(&g) {
            t.plein(z.dedans(2.0), 9.0, if self.enfonce.as_ref() == Some(&g) { c.creux } else { c.touche });
        }
        t.picto(p, z, if p == '\u{E8BB}' { 10.0 } else { 15.0 }, if allume { c.sur_pastille } else if permis { c.texte } else { c.discret.vers(c.flottant, 0.6) });
        if permis {
            self.zone(z, g, aide);
        } else {
            self.zone(z, Geste::Rien, "");
        }
    }
    fn dessiner(&mut self, t: &mut Toile) {
        let p = self.parties();
        self.onglets_en_haut(t);
        self.barre_d_adresse(t, &p);
        if let Some(z) = p.cote {
            self.cote(t, z);
        }
        self.verre(t, p.contenu, 14.0);
        self.contenu(t, p.contenu);
        if let Some(z) = p.apercu {
            self.verre(t, z, 14.0);
            self.montrer_apercu(t, z);
        }
        self.etat(t);
        self.par_dessus(t);
    }
    fn onglets_en_haut(&mut self, t: &mut Toile) {
        let (w, _) = self.taille;
        let fin = w - 3.0 * 46.0;
        let n = self.onglets.len();
        let largeur = ((fin - MARGE - 90.0) / n as f32).clamp(44.0, 210.0);
        for i in 0..n {
            let z = r(MARGE + i as f32 * (largeur + 2.0), 8.0, largeur, 30.0);
            let (ici, g) = (i == self.ici, Geste::Onglet(i));
            let ferme = largeur > 90.0 || ici;
            if ici {
                self.verre(t, z, 10.0);
            } else if self.dessus(&g) || self.dessus(&Geste::FermerOnglet(i)) {
                t.plein(z, 10.0, self.teintes.survol);
            }
            let nom = self.onglets[i].lieu.nom();
            let c = if ici { self.teintes.texte } else { self.teintes.discret };
            t.texte(&nom, r(z.x + 12.0, z.y, z.w - if ferme { 38.0 } else { 18.0 }, z.h), if ici { FORT } else { TEXTE }, c);
            self.zone(z, g, "");
            if ferme && n > 1 {
                let x = r(z.droite() - 26.0, z.y + 4.0, 22.0, 22.0);
                let g = Geste::FermerOnglet(i);
                if self.dessus(&g) {
                    t.plein(x, 6.0, self.teintes.creux);
                }
                t.picto('\u{E8BB}', x, 9.0, c);
                self.zone(x, g, crate::langue::t("Fermer l'onglet (Ctrl + W)"));
            }
        }
        let x = MARGE + n as f32 * (largeur + 2.0) + 2.0;
        self.bouton(t, r(x, 7.0, 32.0, 32.0), '\u{E710}', Geste::NouvelOnglet, crate::langue::t("Nouvel onglet (Ctrl + T)"), true, false);
        for (i, (p, g)) in [('\u{E921}', Geste::Reduire), (if self.grande { '\u{E923}' } else { '\u{E922}' }, Geste::Agrandir), ('\u{E8BB}', Geste::Fermer)].into_iter().enumerate() {
            let z = r(fin + i as f32 * 46.0, 0.0, 46.0, 34.0);
            let croix = g == Geste::Fermer;
            let mut c = if self.active { self.teintes.texte } else { self.teintes.discret };
            if self.dessus(&g) {
                t.plein(z, 0.0, if croix { rvb(0xc42b1c) } else { self.teintes.touche });
                if croix {
                    c = C::BLANC;
                }
            }
            t.picto(p, z, 10.0, c);
            self.zone(z, g, "");
        }
    }
    fn barre_d_adresse(&mut self, t: &mut Toile, p: &Parties) {
        use crate::langue::t as l;
        let o = self.onglet();
        let (avant, apres, haut) = (!o.passe.is_empty(), !o.futur.is_empty(), o.lieu != Lieu::Accueil);
        let y = HAUT + 5.0;
        for (i, (c, g, a, oui)) in [('\u{E72B}', Geste::Precedent, l("Précédent (Alt + Gauche)"), avant), ('\u{E72A}', Geste::Suivant, l("Suivant (Alt + Droite)"), apres), ('\u{E74A}', Geste::Haut, l("Dossier parent (Alt + Haut)"), haut), ('\u{E72C}', Geste::Relire, l("Relire (F5)"), true)].into_iter().enumerate() {
            self.bouton(t, r(MARGE + i as f32 * 36.0, y, 36.0, 36.0), c, g, a, oui, false);
        }
        // L'adresse : chaque morceau mène à son dossier ; le reste de la place ouvre le chemin écrit.
        let z = p.adresse;
        self.sous_le_champ(t, z, QuelChamp::Adresse);
        let ecrit = self.champ.as_ref().map(|c| c.quoi);
        if ecrit != Some(QuelChamp::Adresse) {
            self.zone(z, Geste::Adresse, l("Écrire un chemin (Ctrl + L)"));
            let lieu = self.onglet().lieu.clone();
            let mut v: Vec<(String, Lieu)> = vec![(l("Ce PC").into(), Lieu::Accueil)];
            if let Some(d) = lieu.dossier() {
                v.extend(chemins::miettes(d).into_iter().map(|(n, p)| (n, Lieu::Dossier(p))));
            }
            match &lieu {
                Lieu::Recherche(..) => v.push((l("Recherche").into(), lieu.clone())),
                Lieu::Corbeille(m) => {
                    v.push((l("Corbeille").into(), Lieu::Corbeille(String::new())));
                    if !m.is_empty() {
                        v.push((l("Recherche").into(), lieu.clone()));
                    }
                }
                _ => {}
            }
            let larges: Vec<f32> = v.iter().map(|x| t.largeur(&x.0, TEXTE).min(220.0) + 16.0).collect();
            // Trop long : ce sont les premiers morceaux qui s'en vont.
            let (mut debut, place) = (0, z.w - 40.0);
            while debut + 1 < v.len() && larges[debut..].iter().sum::<f32>() + (v.len() - debut) as f32 * 14.0 > place {
                debut += 1;
            }
            let mut x = z.x + 6.0;
            if debut > 0 {
                t.texte("…", r(x + 4.0, z.y, 20.0, z.h), TEXTE, self.teintes.discret);
                x += 22.0;
            }
            let n = v.len();
            for (i, (nom, ou)) in v.into_iter().enumerate().skip(debut) {
                let b = r(x, z.y + 3.0, larges[i].min(z.droite() - x - 6.0), z.h - 6.0);
                let (g, dernier) = (Geste::Aller(ou), i + 1 == n);
                let vise = matches!((&self.cible, &g), (Some(Cible::Lieu(p)), Geste::Aller(Lieu::Dossier(q))) if p == q);
                if self.dessus(&g) || vise {
                    t.plein(b, 8.0, if vise { self.teintes.choisi } else { self.teintes.touche });
                }
                t.texte(&nom, r(b.x + 8.0, b.y, b.w - 10.0, b.h), if dernier { FORT } else { TEXTE }, if dernier { self.teintes.texte } else { self.teintes.discret });
                self.zone(b, g, "");
                x = b.droite();
                if !dernier {
                    t.picto('\u{E76C}', r(x, z.y, 14.0, z.h), 8.0, self.teintes.discret);
                    x += 14.0;
                }
            }
        }
        let z = p.recherche;
        self.sous_le_champ(t, z, QuelChamp::Recherche);
        if ecrit != Some(QuelChamp::Recherche) {
            self.zone(z, Geste::Chercher, if self.onglet().lieu.corbeille() { l("Chercher dans la Corbeille (Ctrl + F)") } else { l("Chercher dans ce dossier (Ctrl + F)") });
            let (s, c) = match &self.onglet().lieu {
                Lieu::Recherche(_, m) | Lieu::Corbeille(m) if !m.is_empty() => (m.clone(), self.teintes.texte),
                _ => (l("Rechercher").to_string(), self.teintes.discret),
            };
            t.texte(&s, r(z.x + 34.0, z.y, z.w - 62.0, z.h), TEXTE, c);
        }
        t.picto('\u{E721}', r(z.x + 6.0, z.y, 24.0, z.h), 13.0, self.teintes.discret);
        if matches!(&self.onglet().lieu, Lieu::Recherche(..)) || matches!(&self.onglet().lieu, Lieu::Corbeille(m) if !m.is_empty()) {
            self.bouton(t, r(z.droite() - 30.0, z.y + 3.0, 28.0, 28.0), '\u{E8BB}', Geste::EffacerRecherche, l("Quitter la recherche"), true, false);
        }
        // Les boutons de droite.
        let mut x = z.droite() + 8.0;
        let accueil = self.onglet().lieu == Lieu::Accueil;
        if self.taille.0 >= 760.0 {
            let v = self.onglet().vue;
            let dossier = matches!(self.onglet().lieu, Lieu::Dossier(_));
            self.bouton(t, r(x, y, 36.0, 36.0), '\u{E8F4}', Geste::NouveauDossier, l("Nouveau dossier (Ctrl + Maj + N)"), dossier, false);
            x += 36.0;
            // Un seul bouton pour la vue : il passe à la suivante.
            let (p, suite) = match v {
                Vue::Liste => ('\u{E8FD}', Vue::Icones),
                Vue::Icones => ('\u{F0E2}', Vue::Grandes),
                Vue::Grandes => ('\u{E8B9}', Vue::Liste),
            };
            self.bouton(t, r(x, y, 36.0, 36.0), p, Geste::Vue(suite), l("Changer la vue : liste, icônes, grandes images"), !accueil, false);
            x += 36.0;
            self.bouton(t, r(x, y, 36.0, 36.0), '\u{E8A0}', Geste::Apercu, l("Aperçu à droite (Alt + P)"), !accueil, self.reglages.apercu && !accueil);
            x += 36.0;
            let peut = self.peut_annuler();
            self.bouton(t, r(x, y, 36.0, 36.0), '\u{E7A7}', Geste::Annuler, l("Annuler (Ctrl + Z)"), peut, false);
            x += 36.0;
            self.bouton(t, r(x, y, 36.0, 36.0), '\u{EB05}', Geste::Carte, l("Voir ce qui remplit le disque, dans Opti Monor"), true, false);
        }
        self.bouton(t, r(self.taille.0 - MARGE - 36.0, y, 36.0, 36.0), '\u{E713}', Geste::Options, l("Réglages"), true, self.options);
    }
    fn cote(&mut self, t: &mut Toile, z: R) {
        self.verre(t, z, 14.0);
        t.decouper(z.dedans(1.0));
        let (x, w, mut y) = (z.x + 6.0, z.w - 12.0, z.y + 6.0);
        let ici = match &self.onglet().lieu {
            Lieu::Dossier(p) => Some(p.clone()),
            _ => None,
        };
        let une = |s: &mut Appli, t: &mut Toile, y: &mut f32, nom: &str, p: char, ou: Lieu, h: f32| -> R {
            let b = r(x, *y, w, h);
            *y += h;
            let g = Geste::Aller(ou);
            let vise = matches!((&s.cible, &g), (Some(Cible::Lieu(p)), Geste::Aller(Lieu::Dossier(q))) if p == q);
            let choisi = match &g {
                Geste::Aller(Lieu::Dossier(q)) => ici.as_ref().is_some_and(|i| chemins::meme(i, q)),
                Geste::Aller(Lieu::Corbeille(_)) => s.onglet().lieu.corbeille(),
                _ => s.onglet().lieu == Lieu::Accueil,
            };
            if vise || choisi {
                t.plein(b, 9.0, s.teintes.choisi);
            } else if s.dessus(&g) {
                t.plein(b, 9.0, s.teintes.touche);
            }
            // La Corbeille dit d'elle-même si elle est pleine : son nombre, et sa couleur.
            let plein = if matches!(g, Geste::Aller(Lieu::Corbeille(_))) { s.corbeille.map_or(0, |c| c.1.n) } else { 0 };
            let eteint = plein == 0 && matches!(g, Geste::Aller(Lieu::Corbeille(_)));
            t.picto(p, r(b.x + 6.0, b.y, 24.0, 30.0), 15.0, if eteint { s.teintes.discret } else { s.teintes.accent });
            let nombre = if plein > 0 { nombre(plein) } else { String::new() };
            let place = if plein > 0 { t.largeur(&nombre, PETIT) + 12.0 } else { 0.0 };
            t.texte(nom, r(b.x + 36.0, b.y, b.w - 44.0 - place, 30.0), TEXTE, s.teintes.texte);
            if plein > 0 {
                t.texte(&nombre, r(b.x + 36.0, b.y, b.w - 46.0, 30.0), PETIT.droite(), s.teintes.discret);
            }
            s.zone(b, g, "");
            b
        };
        une(self, t, &mut y, crate::langue::t("Ce PC"), '\u{E7F4}', Lieu::Accueil, 30.0);
        une(self, t, &mut y, crate::langue::t("Corbeille"), '\u{E74D}', Lieu::Corbeille(String::new()), 30.0);
        y += 6.0;
        for c in self.connus.clone() {
            une(self, t, &mut y, c.nom, c.picto, Lieu::Dossier(c.chemin), 30.0);
        }
        for p in self.reglages.epingles.clone() {
            une(self, t, &mut y, &chemins::nom(&p), '\u{E8B7}', Lieu::Dossier(p), 30.0);
        }
        y += 6.0;
        for d in self.disques.clone() {
            let p = picto_disque(d.genre);
            let b = une(self, t, &mut y, &d.nom, p, Lieu::Dossier(d.racine.clone()), if d.place.is_some() { 52.0 } else { 30.0 });
            if let Some((libre, total)) = d.place {
                self.jauge(t, r(b.x + 36.0, b.y + 30.0, b.w - 48.0, 4.0), libre, total);
                t.texte(&tf("%1 libres", &[&taille(libre)]), r(b.x + 36.0, b.y + 34.0, b.w - 44.0, 16.0), police(11.0, 400), self.teintes.discret);
            }
        }
        t.rendre();
    }
    /// La part prise d'un disque. Presque plein, elle change de couleur.
    fn jauge(&self, t: &mut Toile, z: R, libre: u64, total: u64) {
        let pris = 1.0 - libre as f32 / total.max(1) as f32;
        t.plein(z, z.h / 2.0, self.teintes.creux);
        t.plein(r(z.x, z.y, (z.w * pris).max(z.h), z.h), z.h / 2.0, if pris > 0.9 { self.teintes.alerte } else { self.teintes.accent });
    }

    // ------------------------------------------------------------- Le contenu ------
    fn contenu(&mut self, t: &mut Toile, z: R) {
        use crate::langue::t as l;
        self.barre = None;
        if self.onglet().lieu.corbeille() {
            self.bande(t, z);
        }
        let o = self.onglet();
        let vide = o.ordre.is_empty();
        let lent = matches!(o.etat, Etat::Lecture(d) if d.elapsed().as_millis() > 250);
        let message = match &o.etat {
            Etat::Souci(s) => Some(souci(s)).map(|(a, b)| (a.to_string(), b)),
            Etat::Lecture(_) if vide => lent.then(|| (if matches!(o.lieu, Lieu::Recherche(..)) { l("Recherche...") } else { l("Lecture...") }.to_string(), String::new())),
            Etat::Pret if vide => Some(match &o.lieu {
                Lieu::Corbeille(m) if m.is_empty() => (l("La Corbeille est vide").into(), l("Ce que tu supprimes arrive ici, et peut être repris.").into()),
                Lieu::Corbeille(m) => (l("Rien trouvé").into(), tf("Rien dans la Corbeille ne contient « %1 ».", &[m])),
                Lieu::Recherche(p, m) => (l("Rien trouvé").into(), tf("Aucun nom ne contient « %1 » dans « %2 ».", &[m, &chemins::nom(p)])),
                _ => (l("Ce dossier est vide").into(), if o.liste.v.is_empty() { String::new() } else { l("Il contient seulement des fichiers cachés.").into() }),
            }),
            _ => None,
        };
        if let Some((a, b)) = message {
            let m = r(z.x + 24.0, z.y + z.h * 0.36, z.w - 48.0, 30.0);
            t.texte(&a, m, police(18.0, 600).centre(), self.teintes.texte);
            t.texte(&b, r(m.x, m.bas() + 4.0, m.w, 60.0), TEXTE.centre().plusieurs(), self.teintes.discret);
            if vide || matches!(self.onglet().etat, Etat::Souci(_)) {
                return;
            }
        }
        if vide {
            return;
        }
        let accueil = self.onglet().lieu == Lieu::Accueil;
        let liste = self.onglet().vue == Vue::Liste && !accueil;
        if liste {
            self.tetes(t, z);
        }
        let g = self.grille;
        t.decouper(g.zone);
        let colonnes = if liste { self.colonnes() } else { vec![] };
        for pos in g.visibles(self.onglet().defile) {
            let c = g.rect(pos, self.onglet().defile);
            if !t.visible(c) {
                continue;
            }
            self.element(t, pos, c, &colonnes, accueil);
        }
        if let Some(c) = self.cadre() {
            let d = self.onglet().defile;
            let (x, y) = (c.de.0.min(c.a.0), (c.de.1.min(c.a.1) - d) as f32 + g.zone.y);
            let b = r(x, y, (c.de.0 - c.a.0).abs(), (c.de.1 - c.a.1).abs() as f32);
            t.plein(b, 3.0, self.teintes.accent.a(0.16));
            t.bord(b, 3.0, 1.0, self.teintes.accent.a(0.7), self.teintes.accent.a(0.7));
        }
        t.rendre();
        // La barre de défilement.
        let max = g.defile_max();
        if max > 0.0 {
            let rail = r(z.droite() - 12.0, g.zone.y, 10.0, g.zone.h);
            let h = ((g.zone.h as f64 / g.total()) as f32 * rail.h).max(32.0).min(rail.h);
            let y = rail.y + (self.onglet().defile / max) as f32 * (rail.h - h);
            let tenu = matches!(self.tenu, Some(Tenu::Defiler { .. }));
            let b = r(rail.x + 2.0, y, 6.0, h);
            t.plein(b, 3.0, self.teintes.texte.a(if tenu || self.dessus(&Geste::Defiler) { 0.55 } else { 0.28 }));
            self.barre = Some((rail, b));
            self.zone(rail, Geste::Defiler, "");
        }
    }
    /// Les boutons de la Corbeille : ce qui est choisi à gauche, tout vider à droite, loin des autres.
    fn bande(&mut self, t: &mut Toile, z: R) {
        use crate::langue::t as l;
        let o = self.onglet();
        let (choisi, tout) = (o.choix.n > 0, !o.ordre.is_empty() && matches!(o.etat, Etat::Pret) && o.lieu == Lieu::Corbeille(String::new()));
        let y = z.y + 9.0;
        let mut x = z.x + 12.0;
        for (nom, court, p, g, aide, permis) in [
            (l("Restaurer"), l("Restaurer"), '\u{E7A7}', Geste::Restaurer, l("Remettre à sa place ce qui est choisi"), choisi),
            (l("Supprimer pour toujours"), l("Supprimer"), '\u{E711}', Geste::Effacer, l("Effacer pour de bon ce qui est choisi (Suppr)"), choisi),
            (l("Vider la Corbeille"), l("Vider"), '\u{E74D}', Geste::Vider, l("Tout effacer pour de bon (Ctrl + Maj + Suppr)"), tout),
        ] {
            let nom = if z.w < 560.0 { court } else { nom };
            let w = t.largeur(nom, TEXTE) + 48.0;
            let b = r(if g == Geste::Vider { z.droite() - 12.0 - w } else { x }, y, w, 32.0);
            x = b.droite() + 6.0;
            let c = &self.teintes;
            if permis {
                t.plein(b, 9.0, if self.enfonce.as_ref() == Some(&g) { c.creux } else if self.dessus(&g) { c.survol } else { c.touche });
            }
            let encre = if permis { c.texte } else { c.discret.vers(c.flottant, 0.45) };
            t.picto(p, r(b.x + 8.0, b.y, 24.0, b.h), 13.0, if permis { c.accent } else { encre });
            t.texte(nom, r(b.x + 36.0, b.y, b.w - 40.0, b.h), TEXTE, encre);
            self.zone(b, if permis { g } else { Geste::Rien }, if permis { aide } else { "" });
        }
    }
    fn tetes(&mut self, t: &mut Toile, z: R) {
        use crate::langue::t as l;
        let tri = self.onglet().tri;
        let corbeille = self.onglet().lieu.corbeille();
        let y = self.grille.zone.y - TETE;
        for (c, x, w) in self.colonnes() {
            let (nom, par) = match c {
                Colonne::Par(Par::Ou) => (l("Emplacement d'origine"), Some(Par::Ou)),
                Colonne::Par(Par::Date) if corbeille => (l("Supprimé le"), Some(Par::Date)),
                Colonne::Par(p) => ([l("Nom"), l("Modifié le"), l("Type"), l("Taille")][PARS.iter().position(|x| *x == p).unwrap_or(0)], Some(p)),
                Colonne::Ou => (l("Dossier"), None),
            };
            let b = r(x, y, w - 4.0, TETE - 4.0);
            if let Some(p) = par {
                let g = Geste::Trier(p);
                if self.dessus(&g) {
                    t.plein(b, 7.0, self.teintes.touche);
                }
                self.zone(b, g, "");
            }
            let droite = c == Colonne::Par(Par::Taille);
            let actif = par == Some(tri.par);
            let police = if actif { police(12.0, 600) } else { PETIT };
            t.texte(nom, r(b.x + 8.0, b.y, b.w - 26.0, b.h), if droite { police.droite() } else { police }, if actif { self.teintes.texte } else { self.teintes.discret });
            if actif {
                let fx = if droite { b.droite() - 17.0 } else { b.x + 10.0 + t.largeur(nom, police) };
                t.picto(if tri.inverse { '\u{E70D}' } else { '\u{E70E}' }, r(fx, b.y, 14.0, b.h), 8.0, self.teintes.discret);
            }
        }
        t.plein(r(z.x + 12.0, y + TETE - 3.0, z.w - 24.0, 1.0), 0.0, self.teintes.creux);
    }
    /// L'icône ou la miniature d'un élément, demandée si elle n'est pas encore là.
    fn image_de(&mut self, i: u32, cote: f32, miniature: bool) -> Option<std::rc::Rc<Image>> {
        let o = self.onglet();
        let (e, l) = (o.liste.v[i as usize], o.liste.clone());
        let px = (cote * self.k).round() as u32;
        let genre = |e: &Entree| if e.dossier() { PathBuf::from("C:\\x") } else { PathBuf::from(format!("C:\\x.{}", l.ext(i))) };
        // Un genre, une icône : mille photos n'en demandent qu'une. Les programmes, raccourcis et dossiers habillés ont la leur.
        let propre = l.sorte == Sorte::Accueil || e.habille() || !e.en_ligne() && ["exe", "lnk", "ico", "url", "cur", "ani", "msc", "scr", "appref-ms", "library-ms"].contains(&l.ext(i));
        if miniature && !e.dossier() && !e.en_ligne() && !l.ext(i).is_empty() {
            let c = Cle { voulu: Voulu::Vignette, px, attributs: 0, date: e.date, chemin: l.chemin(i) };
            if let Some(x) = self.images.obtenir(c) {
                return Some(x);
            }
        }
        if propre {
            let c = Cle { voulu: Voulu::Icone, px, attributs: 0, date: e.date, chemin: l.chemin(i) };
            if let Some(x) = self.images.obtenir(c) {
                return Some(x);
            }
        }
        self.images.obtenir(Cle { voulu: Voulu::Genre, px, attributs: if e.dossier() { 16 } else { 128 }, date: 0, chemin: genre(&e) })
    }
    fn element(&mut self, t: &mut Toile, pos: usize, c: R, colonnes: &[(Colonne, f32, f32)], accueil: bool) {
        let o = self.onglet();
        let Some(i) = o.elem(pos) else { return };
        let (l, e) = (o.liste.clone(), o.liste.v[i as usize]);
        let choisi = o.choix.a(i);
        let vise = self.cible == Some(Cible::Element(pos));
        let foyer = o.foyer == pos && o.choix.n != 1 && self.active;
        let fond = c.dedans(if colonnes.is_empty() { 3.0 } else { 1.0 });
        let rayon = if colonnes.is_empty() { 11.0 } else { 8.0 };
        if choisi || vise {
            t.plein(fond, rayon, if vise { self.teintes.accent.a(0.45) } else { self.teintes.choisi });
        } else if self.survole == Some(pos) {
            t.plein(fond, rayon, self.teintes.survol);
        }
        if foyer && o.choix.n > 1 {
            t.bord(fond, rayon, 1.0, self.teintes.accent.a(0.8), self.teintes.accent.a(0.8));
        }
        let clair = if choisi { self.teintes.texte } else { self.teintes.discret };
        // Un fichier caché ou coupé est à demi effacé, comme dans l'Explorateur.
        let pale = if e.cache() || (!self.coupes.0.is_empty() && self.coupes.0.contains(&l.chemin(i))) { 0.55 } else { 1.0 };
        let texte = self.teintes.texte.a(1.0);
        let nom_c = if pale < 1.0 && !choisi { self.teintes.discret } else { texte };
        let renomme = self.champ.as_ref().is_some_and(|x| x.quoi == QuelChamp::Nom && x.element.as_deref() == Some(&*l.chemin(i)));
        let nom = l.nom(i);
        if accueil {
            let im = self.image_de(i, 40.0, false);
            if let Some(im) = im {
                t.image(&im, r(c.x + 12.0, c.y + 18.0, 40.0, 40.0), 1.0);
            }
            let x = c.x + 64.0;
            let place = self.disques.iter().find(|d| d.racine == l.chemin(i)).and_then(|d| d.place);
            if let Some((libre, total)) = place {
                t.texte(&nom, r(x, c.y + 11.0, c.w - 78.0, 20.0), FORT, texte);
                self.jauge(t, r(x, c.y + 35.0, c.w - 82.0, 5.0), libre, total);
                t.texte(&tf("%1 libres sur %2", &[&taille(libre), &taille(total)]), r(x, c.y + 43.0, c.w - 78.0, 18.0), PETIT, clair);
            } else {
                t.texte(&nom, r(x, c.y, c.w - 78.0, c.h), FORT, texte);
            }
            return;
        }
        if !colonnes.is_empty() {
            for (col, x, w) in colonnes {
                match col {
                    Colonne::Par(Par::Nom) => {
                        if let Some(im) = self.image_de(i, 18.0, false) {
                            t.image(&im, r(*x, c.y, 18.0, c.h), pale);
                        }
                        let nuage = if e.en_ligne() { 22.0 } else { 0.0 };
                        if !renomme {
                            t.texte(&nom, r(x + 28.0, c.y, w - 36.0 - nuage, c.h), TEXTE, nom_c);
                        }
                        if nuage > 0.0 {
                            t.picto('\u{E753}', r(x + w - 28.0, c.y, 20.0, c.h), 12.0, clair);
                        }
                    }
                    Colonne::Par(Par::Date) => t.texte(&date(e.date), r(x + 8.0, c.y, w - 12.0, c.h), PETIT, clair),
                    Colonne::Par(Par::Genre) => t.texte(&self.genre(&l, i), r(x + 8.0, c.y, w - 12.0, c.h), PETIT, clair),
                    Colonne::Par(Par::Ou) => {
                        let d = l.dossier_de(i).to_string_lossy();
                        let d = if d.is_empty() { crate::langue::t("Inconnu").into() } else { par_la_fin(&d, w - 12.0, &mut |s| t.largeur(s, PETIT)) };
                        t.texte(&d, r(x + 8.0, c.y, w - 12.0, c.h), PETIT, clair);
                    }
                    Colonne::Par(Par::Taille) if !e.dossier() || l.sorte == Sorte::Corbeille => t.texte(&taille(e.taille), r(x + 4.0, c.y, w - 22.0, c.h), PETIT.droite(), clair),
                    Colonne::Par(Par::Taille) => {}
                    Colonne::Ou => {
                        let base = self.onglet().lieu.dossier().unwrap_or(Path::new("")).to_path_buf();
                        let d = l.dossier_de(i);
                        let court = d.strip_prefix(&base).unwrap_or(d).to_string_lossy();
                        t.texte(if court.is_empty() { "." } else { &court }, r(x + 8.0, c.y, w - 12.0, c.h), PETIT, clair);
                    }
                }
            }
            return;
        }
        let cote = self.cote_icone();
        let place = r(c.x + (c.w - cote) / 2.0, c.y + 8.0, cote, cote);
        // Les petites icônes se voient mieux dans leur taille naturelle ; une photo prend toute la place.
        if let Some(im) = self.image_de(i, cote, true) {
            t.image(&im, place, pale);
        }
        if e.en_ligne() {
            t.picto('\u{E753}', r(place.droite() - 18.0, place.bas() - 18.0, 18.0, 18.0), 13.0, texte);
        }
        if !renomme {
            t.texte(&nom, r(c.x + 7.0, place.bas() + 5.0, c.w - 14.0, 34.0), PETIT.centre().plusieurs(), nom_c);
        }
    }
    pub fn genre(&self, l: &crate::liste::Liste, i: u32) -> String {
        let x = if l.v[i as usize].dossier() { "" } else { l.ext(i) };
        if let Some(g) = self.images.genres.get(x).filter(|_| l.v[i as usize].dossier() || !x.is_empty()) {
            return g.clone();
        }
        if l.v[i as usize].dossier() { t("Dossier").into() } else if x.is_empty() { t("Fichier").into() } else { tf("Fichier %1", &[&x.to_uppercase()]) }
    }

    // --------------------------------------------------------------- L'aperçu ------
    fn montrer_apercu(&mut self, t: &mut Toile, z: R) {
        use crate::langue::t as l;
        t.decouper(z.dedans(1.0));
        let d = z.dedans(16.0);
        let Some(i) = self.onglet().seul() else {
            let n = self.onglet().choix.n;
            let s = if n == 0 { l("Choisis un fichier pour le voir ici.").to_string() } else { tf("%1 éléments choisis", &[&nombre(n)]) };
            t.texte(&s, r(d.x, z.y + z.h * 0.4, d.w, 60.0), TEXTE.centre().plusieurs(), self.teintes.discret);
            return t.rendre();
        };
        let (li, e) = (self.onglet().liste.clone(), self.onglet().liste.v[i as usize]);
        let p = li.chemin(i);
        let mut y = d.y;
        let mut mesure = None;
        if !self.apercu.texte.is_empty() {
            // Une feuille pleine : le texte d'un fichier est long, il doit se lire comme du papier.
            let b = r(d.x, y, d.w, (d.h - 130.0).max(80.0));
            t.plein(b, 9.0, self.teintes.creux);
            t.decouper(b.dedans(8.0));
            t.texte(&self.apercu.texte, r(b.x + 10.0, b.y + 9.0, b.w - 20.0, b.h), police(11.0, 400).plusieurs(), self.teintes.texte);
            t.rendre();
            y = b.bas() + 14.0;
        } else {
            let px = (d.w * self.k).round() as u32;
            let c = Cle { voulu: Voulu::Grande, px, attributs: 0, date: e.date, chemin: p.clone() };
            let grande = if e.dossier() || e.en_ligne() { None } else { self.images.avec_taille(c) };
            let im = match grande {
                Some((im, vraie)) => {
                    mesure = Some(vraie).filter(|v| v.0 > 0);
                    Some(im)
                }
                None => self.image_de(i, 96.0, false),
            };
            let h = im.as_ref().map_or(96.0, |i| i.h as f32 / self.k).min(d.h - 130.0).max(60.0);
            if let Some(im) = im {
                t.decouper(r(d.x, y, d.w, h));
                t.image(&im, r(d.x, y, d.w, h), 1.0);
                t.rendre();
            }
            y += h + 14.0;
        }
        let nom = li.nom(i);
        let h = t.hauteur(&nom, police(14.0, 600).plusieurs(), d.w).min(60.0);
        t.texte(&nom, r(d.x, y, d.w, h + 2.0), police(14.0, 600).plusieurs(), self.teintes.texte);
        y += h + 8.0;
        let mut v = vec![self.genre(&li, i)];
        let corbeille = li.sorte == Sorte::Corbeille;
        if !e.dossier() || corbeille {
            v.push(taille(e.taille));
        }
        if let Some((w, h)) = mesure {
            v.push(tf("%1 × %2 points", &[&w, &h]));
        }
        if corbeille {
            if e.date > 0 {
                v.push(tf("Supprimé le %1", &[&date(e.date)]));
            }
            let d = li.dossier_de(i);
            v.push(if d.as_os_str().is_empty() { l("On ne sait plus d'où il vient.").into() } else { tf("Était dans %1", &[&d.display()]) });
        } else {
            v.push(tf("Modifié le %1", &[&date(e.date)]));
        }
        if e.en_ligne() {
            v.push(l("Seulement sur Internet : il ne sera pas téléchargé pour l'aperçu.").into());
        }
        for s in v {
            let h = t.hauteur(&s, PETIT.plusieurs(), d.w);
            t.texte(&s, r(d.x, y, d.w, h + 2.0), PETIT.plusieurs(), self.teintes.discret);
            y += h + 4.0;
        }
        t.rendre();
    }

    // ----------------------------------------------------------------- Le bas ------
    fn etat(&mut self, t: &mut Toile) {
        use crate::langue::t as l;
        let (w, h) = self.taille;
        let y = h - ETAT;
        let o = self.onglet();
        let n = o.ordre.len();
        let un = |n: usize, a: &'static str, b: &'static str| if n == 1 { l(a).to_string() } else { tf(b, &[&nombre(n)]) };
        let mut s = if o.lieu == Lieu::Accueil || matches!(o.etat, Etat::Souci(_)) { String::new() } else { un(n, mot("1 élément"), mot("%1 éléments")) };
        let corbeille = o.liste.sorte == Sorte::Corbeille;
        if corbeille && n > 0 {
            s += &format!(", {}", taille(o.liste.v.iter().map(|e| e.taille).sum()));
        }
        if o.choix.n > 0 && o.lieu != Lieu::Accueil {
            s += &format!("   ·   {}", un(o.choix.n, mot("1 choisi"), mot("%1 choisis")));
            let v = o.choisis();
            if corbeille || !v.iter().any(|i| o.liste.v[*i as usize].dossier()) {
                s += &format!(", {}", taille(v.iter().map(|i| o.liste.v[*i as usize].taille).sum()));
            }
        }
        if let Lieu::Recherche(..) = o.lieu {
            if matches!(o.etat, Etat::Lecture(_)) {
                s += &format!("   ·   {}", tf("Recherche... %1 dossiers lus", &[&nombre(o.avancee.dossiers)]));
            } else if o.avancee.trop {
                s += &format!("   ·   {}", l("Il y en a d'autres : précise ta recherche."));
            } else if o.avancee.fermes > 0 {
                s += &format!("   ·   {}", un(o.avancee.fermes, mot("1 dossier fermé par Windows n'a pas été lu"), mot("%1 dossiers fermés par Windows n'ont pas été lus")));
            }
        }
        if corbeille && o.avancee.fermes > 0 {
            s += &format!("   ·   {}", l("La Corbeille d'un disque n'a pas pu être lue"));
        }
        if self.operations_en_cours() {
            s += &format!("   ·   {}", l("Opération en cours..."));
        }
        // Le rond se remplit à mesure que tout est lu, puis que les images arrivent. Plein : tout est là.
        let images = self.images.part();
        let part = match (&o.lieu, &o.etat) {
            (Lieu::Accueil, _) | (_, Etat::Souci(_)) => None,
            (Lieu::Recherche(..), Etat::Lecture(_)) => Some(o.avancee.part * 0.9),
            (Lieu::Recherche(..), _) => Some(if o.avancee.trop { o.avancee.part.min(0.99) * 0.9 } else { 0.9 + 0.1 * images }),
            // Windows ne dit pas d'avance combien un dossier contient.
            (_, Etat::Lecture(_)) => Some(0.0),
            _ => Some(images),
        };
        // Windows a refusé des dossiers : tout n'a pas été lu.
        let entier = o.avancee.fermes == 0;
        let mut x = MARGE + 8.0;
        if let Some(part) = part {
            let z = r(x, y + (ETAT - 14.0) / 2.0, 14.0, 14.0);
            t.anneau(z, 2.0, part, self.teintes.accent, self.teintes.creux);
            if part >= 1.0 && entier {
                t.picto('\u{E73E}', z, 7.0, self.teintes.accent);
            }
            self.zone(z.dedans(-4.0), Geste::Rien, if part >= 1.0 && entier { l("Tout est lu et affiché") } else if matches!(self.onglet().etat, Etat::Lecture(_)) || images < 1.0 { l("Lecture en cours") } else { l("Une partie seulement est affichée") });
            x += 21.0;
        }
        t.texte(&s, r(x, y, w * 0.72 - x, ETAT), PETIT, self.teintes.discret);
        let ici = self.onglet().lieu.dossier().map(chemins::racine);
        if let Some((libre, _)) = ici.and_then(|p| self.disques.iter().find(|d| d.racine == p).and_then(|d| d.place)) {
            t.texte(&tf("%1 libres", &[&taille(libre)]), r(w * 0.75, y, w * 0.25 - MARGE - 8.0, ETAT), PETIT.droite(), self.teintes.discret);
        }
    }
    /// Ce qui s'ouvre par-dessus : toujours plein, jamais du verre sur du verre.
    fn plein(&self, t: &mut Toile, z: R, rayon: f32) {
        t.ombre(z, rayon, 18.0, 0.34);
        t.plein(z, rayon, self.teintes.flottant);
        t.bord(z, rayon, 1.0, self.teintes.bord.0, self.teintes.bord.1);
    }
    fn par_dessus(&mut self, t: &mut Toile) {
        use crate::langue::t as l;
        let (w, h) = self.taille;
        if self.options {
            let z = r(w - MARGE - 270.0, HAUT + BARRE - 2.0, 270.0, 280.0);
            self.plein(t, z, 14.0);
            self.zone(z, Geste::Rien, "");
            t.texte(l("Couleurs"), r(z.x + 16.0, z.y + 12.0, 200.0, 20.0), FORT, self.teintes.texte);
            for (n, theme) in THEMES.iter().enumerate() {
                let b = r(z.x + 14.0 + n as f32 * 41.0, z.y + 38.0, 34.0, 34.0);
                t.degrade(b, 17.0, rvb(theme.lueurs[1]), rvb(theme.lueurs[2]));
                if n == self.reglages.theme {
                    t.bord(b.dedans(-3.0), 20.0, 2.0, self.teintes.accent, self.teintes.accent);
                }
                self.zone(b, Geste::Theme(n), noms_themes()[n]);
            }
            for (n, (nom, g, allume, aide)) in [(l("Montrer les fichiers cachés"), Geste::Caches, self.caches(), ""), (l("Aperçu à droite"), Geste::Apercu, self.reglages.apercu, ""), (l("Ouvrir mes dossiers ici"), Geste::Dossiers, self.dossiers_ici, l("Au lieu de l'explorateur de Windows")), (l("Une fenêtre par dossier"), Geste::DePlus, self.reglages.de_plus, l("Pour ce que Windows ouvre ici. Sinon, un onglet s'ajoute à la fenêtre ouverte."))].into_iter().enumerate() {
                let b = r(z.x + 8.0, z.y + 86.0 + n as f32 * 36.0, z.w - 16.0, 34.0);
                if self.dessus(&g) {
                    t.plein(b, 9.0, self.teintes.touche);
                }
                t.texte(nom, r(b.x + 8.0, b.y, b.w - 60.0, b.h), TEXTE, self.teintes.texte);
                let i = r(b.droite() - 44.0, b.y + 7.0, 36.0, 20.0);
                t.plein(i, 10.0, if allume { self.teintes.accent } else { self.teintes.creux });
                let x = if allume { i.droite() - 17.0 } else { i.x + 3.0 };
                t.plein(r(x, i.y + 3.0, 14.0, 14.0), 7.0, if allume { self.teintes.flottant } else { self.teintes.texte });
                self.zone(b, g, aide);
            }
            t.texte(l("Clic droit sur un dossier pour le garder dans la colonne de gauche."), r(z.x + 16.0, z.y + 236.0, z.w - 32.0, 40.0), police(11.0, 400).plusieurs(), self.teintes.discret);
        }
        if let Some(b) = self.bulle.take() {
            let l1 = t.largeur(&b.texte, TEXTE).min(w - 160.0);
            let bouton = if b.annuler { t.largeur(l("Annuler (Ctrl + Z)"), FORT) + 24.0 } else { 0.0 };
            // Une longue phrase passe à la ligne au lieu d'être coupée.
            let lignes = t.hauteur(&b.texte, TEXTE.plusieurs(), l1 + 1.0);
            let z = r((w - l1 - bouton - 36.0) / 2.0, h - ETAT - 24.0 - lignes - 16.0, l1 + bouton + 36.0, lignes + 22.0);
            self.plein(t, z, 12.0);
            self.zone(z, Geste::Rien, "");
            t.texte(&b.texte, r(z.x + 18.0, z.y + 11.0, l1 + 2.0, lignes + 2.0), TEXTE.plusieurs(), self.teintes.texte);
            if b.annuler {
                let x = r(z.droite() - bouton - 8.0, z.y + 5.0, bouton, z.h - 10.0);
                if self.dessus(&Geste::Annuler) {
                    t.plein(x, 8.0, self.teintes.touche);
                }
                t.texte(l("Annuler (Ctrl + Z)"), x, FORT.centre(), self.teintes.accent);
                self.zone(x, Geste::Annuler, "");
            }
            self.bulle = Some(b);
        }
        if let Some(q) = self.question.take() {
            t.plein(r(0.0, 0.0, w, h), 0.0, C::NOIR.a(0.42));
            self.zones.clear();
            self.zone(r(0.0, 0.0, w, h), Geste::Rien, "");
            let lw = 440f32.min(w - 40.0);
            let ht = t.hauteur(&q.texte, TEXTE.plusieurs(), lw - 48.0).min(h - 200.0);
            let z = r((w - lw) / 2.0, (h - ht - 132.0) / 2.0, lw, ht + 132.0);
            self.plein(t, z, 16.0);
            t.texte(&q.titre, r(z.x + 24.0, z.y + 18.0, z.w - 48.0, 28.0), police(17.0, 600), self.teintes.texte);
            t.texte(&q.texte, r(z.x + 24.0, z.y + 54.0, z.w - 48.0, ht + 4.0), TEXTE.plusieurs(), self.teintes.discret);
            let oui = t.largeur(&q.oui, FORT) + 32.0;
            let non = t.largeur(l("Annuler"), FORT) + 32.0;
            let y = z.bas() - 52.0;
            let b = r(z.droite() - 20.0 - oui, y, oui, 34.0);
            let rouge = rvb(0xc42b1c);
            let accent = self.teintes.accent;
            let vise = |t: &mut Toile, b: R| t.bord(b.dedans(-3.0), 12.0, 2.0, accent, accent);
            t.plein(b, 10.0, if q.danger { rouge } else { self.teintes.pastille });
            if q.sur_oui {
                vise(t, b);
            }
            t.texte(&q.oui, b, FORT.centre(), if q.danger { C::BLANC } else { self.teintes.sur_pastille });
            self.zone(b, Geste::Reponse(true), "");
            let b = r(b.x - 8.0 - non, y, non, 34.0);
            t.plein(b, 10.0, if self.dessus(&Geste::Reponse(false)) { self.teintes.creux } else { self.teintes.touche });
            if !q.sur_oui {
                vise(t, b);
            }
            t.texte(l("Annuler"), b, FORT.centre(), self.teintes.texte);
            self.zone(b, Geste::Reponse(false), "");
            self.question = Some(q);
        }
        if let Some((s, x, y)) = self.bulle_aide.take() {
            let lw = t.largeur(&s, PETIT).min(320.0);
            let lh = t.hauteur(&s, PETIT.plusieurs(), lw + 1.0);
            let z = r((x - lw / 2.0 - 10.0).clamp(6.0, (w - lw - 26.0).max(6.0)), (y + 22.0).min(h - lh - 20.0), lw + 20.0, lh + 12.0);
            self.plein(t, z, 8.0);
            t.texte(&s, r(z.x + 10.0, z.y + 6.0, lw + 2.0, lh + 2.0), PETIT.plusieurs(), self.teintes.texte);
            self.bulle_aide = Some((s, x, y));
        }
    }
}
pub fn picto_disque(g: crate::disques::Genre) -> char {
    use crate::disques::Genre::*;
    match g {
        Fixe => '\u{EDA2}',
        Cle => '\u{E88E}',
        Reseau => '\u{E8CE}',
        Cd => '\u{E958}',
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn nombres_et_dates() {
        assert_eq!((nombre(5), nombre(1234), nombre(1234567)), ("5".into(), "1\u{202f}234".into(), "1\u{202f}234\u{202f}567".into()));
        assert_eq!((taille(0), taille(1), taille(1023), taille(1024), taille(1536), taille(150 << 20), taille((1 << 30) - 1)), ("0 octet".into(), "1 octet".into(), "1023 octets".into(), "1 Ko".into(), "1,5 Ko".into(), "150 Mo".into(), "1 Go".into()));
        let mut l = |s: &str| s.chars().count() as f32;
        assert_eq!(["C:\\a\\bcd\\é f", "C:\\un\\dossier\\Voyage", "\\\\serveur\\partage\\Voyage", "C:\\vraiment trop long", "C:\\"].map(|s| par_la_fin(s, 12.0, &mut l)), ["C:\\a\\bcd\\é f", "…\\Voyage", "…\\Voyage", "…\\vraiment trop long", "C:\\"]);
        assert_eq!(date(0), "");
        assert!(date(133_800_000_000_000_000).len() >= 12, "{}", date(133_800_000_000_000_000));
    }
}
