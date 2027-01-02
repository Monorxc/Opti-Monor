//! Le menu du clic droit, dessiné par la fenêtre : l'essentiel d'abord, sans rien charger de Windows ni des autres programmes.
//! « Afficher plus d'options », « Ouvrir avec » et « Nouveau » sont lus par l'aide au moment où on les ouvre. Ici, rien n'attend : ce qui tarde se dit, et le menu se ferme quand même.
use crate::appli::*;
use crate::chemins;
use crate::chercher;
use crate::gestes::Avec;
use crate::langue::t;
use crate::lien::{Demande, LigneWin, Quoi};
use crate::liste::{Sorte, PARS, PARS_CORBEILLE};
use crate::reglages::Vue;
use crate::toile::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Cette petite fenêtre est à repeindre.
pub const M_PEINDRE: u32 = WM_APP + 1;
/// Autour de chaque menu, la place de son ombre.
pub const OMBRE: f32 = 18.0;
/// Le même arrondi que les panneaux de la fenêtre.
const ROND: f32 = 14.0;
const LIGNE: f32 = 30.0;
const TRAIT: f32 = 9.0;
const BORD: f32 = 6.0;
/// Les flèches du haut et du bas, quand tout ne tient pas dans l'écran.
const FLECHE: f32 = 20.0;
const TEXTE: Police = police(13.0, 400);
const FORT: Police = police(13.0, 600);
const PETIT: Police = police(12.0, 400);
/// Avant de dire qu'on attend, et avant d'ouvrir le sous-menu survolé.
const PATIENCE: Duration = Duration::from_millis(250);
const SURVOL: Duration = Duration::from_millis(180);

#[derive(Clone, Debug, PartialEq)]
pub enum Fait {
    Rien,
    Verbe(&'static str),
    Geste(Geste),
    /// Tout ce que Windows et les programmes ajoutent.
    Plus,
    /// Le menu de Windows, montré par lui.
    Original,
    /// Une ligne d'un menu ouvert dans l'aide.
    Windows(u32, u32),
}
#[derive(Clone, Debug)]
pub enum Sous {
    Non,
    Pret(Vec<Ligne>),
    /// À demander : à ce menu ouvert dans l'aide, ou à un des sous-menus de Windows.
    Windows(u32, u32),
    Quoi(Quoi),
}
/// Sans texte : un trait.
#[derive(Clone, Debug)]
pub struct Ligne {
    pub texte: String,
    pub touche: String,
    picto: Option<char>,
    image: Option<Rc<Image>>,
    pub fait: Fait,
    pub sous: Sous,
    pub permis: bool,
    pub coche: bool,
    fort: bool,
}
impl Ligne {
    fn trait_() -> Ligne {
        Ligne::nouvelle("", "", None, Fait::Rien)
    }
    fn nouvelle(texte: &str, touche: &str, picto: Option<char>, fait: Fait) -> Ligne {
        Ligne { texte: texte.into(), touche: touche.into(), picto, image: None, fait, sous: Sous::Non, permis: true, coche: false, fort: false }
    }
    fn si(self, permis: bool) -> Ligne {
        Ligne { permis, ..self }
    }
    fn avec(self, sous: Sous) -> Ligne {
        Ligne { sous, ..self }
    }
    fn est_trait(&self) -> bool {
        self.texte.is_empty()
    }
    fn h(&self) -> f32 {
        if self.est_trait() { TRAIT } else { LIGNE }
    }
    /// Une ligne lue par l'aide dans le menu `id`.
    fn de(id: u32, l: LigneWin) -> Ligne {
        let sous = if !l.dessous.is_empty() {
            Sous::Pret(l.dessous.into_iter().map(|l| Ligne::de(id, l)).collect())
        } else if l.sous > 0 {
            Sous::Windows(id, l.sous)
        } else {
            Sous::Non
        };
        // Les lignes de Windows que la fenêtre a aussi se présentent pareil.
        let (picto, touche) = match l.verbe.as_str() {
            "open" => ('\u{E8E5}', t("Entrée")),
            "cut" => ('\u{E8C6}', "Ctrl+X"),
            "copy" => ('\u{E8C8}', "Ctrl+C"),
            "paste" => ('\u{E77F}', ""),
            "rename" => ('\u{E8AC}', "F2"),
            "delete" => ('\u{E74D}', t("Suppr")),
            "properties" => ('\u{E946}', t("Alt+Entrée")),
            _ => ('\0', ""),
        };
        // Dites pareil aussi, quelle que soit la langue de Windows.
        let texte = match l.verbe.as_str() {
            "cut" => t("Couper").into(),
            "copy" => t("Copier").into(),
            "rename" => t("Renommer").into(),
            "delete" => t("Supprimer").into(),
            "properties" => t("Propriétés").into(),
            _ => l.texte,
        };
        Ligne { texte, touche: if l.touche.is_empty() { touche.into() } else { l.touche }, picto: (picto != '\0').then_some(picto), image: l.image.map(Rc::new), fait: if l.commande > 0 { Fait::Windows(id, l.commande) } else { Fait::Rien }, sous, permis: !l.gris, coche: l.coche, fort: l.fort }
    }
}
/// Sans trait au début, à la fin, ni deux de suite.
fn propres(v: Vec<Ligne>) -> Vec<Ligne> {
    let mut r: Vec<Ligne> = Vec::with_capacity(v.len());
    for l in v {
        if !l.est_trait() || r.last().is_some_and(|d| !d.est_trait()) {
            r.push(l);
        }
    }
    if r.last().is_some_and(Ligne::est_trait) {
        r.pop();
    }
    r
}
/// Le menu, ou un de ses sous-menus : une petite fenêtre chacun.
pub struct Niveau {
    pub lignes: Vec<Ligne>,
    pub sur: Option<usize>,
    defile: f32,
    /// Sur l'écran, en points : gauche, haut, largeur, hauteur. Vide tant qu'il n'y a rien à montrer.
    pub place: [i32; 4],
    /// La ligne du niveau d'avant qui l'a ouvert.
    ligne: usize,
    /// Ouvert au clavier : sa première ligne est choisie.
    clavier: bool,
    /// Ses lignes sont demandées depuis ce moment-là.
    attend: Option<Instant>,
    pub fenetre: HWND,
    /// Déjà à repeindre : inutile de le redemander.
    sale: Cell<bool>,
}
struct Demandee {
    id: u32,
    sous: u32,
    /// Les lignes ouvertes jusque-là. Vide : le menu entier.
    chemin: Vec<usize>,
    depuis: Instant,
}
pub struct Menu {
    pub niveaux: Vec<Niveau>,
    clique: Clique,
    coin: (i32, i32),
    /// La partie libre de l'écran : gauche, haut, droite, bas.
    ecran: [i32; 4],
    maj: bool,
    demandees: Vec<Demandee>,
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
        let mut n = Niveau { lignes, sur: None, defile: 0.0, place: [0; 4], ligne, clavier, attend: None, fenetre: HWND::default(), sale: Cell::new(false) };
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
    /// Ouvre le menu à cet endroit de l'écran, pour ce qui est choisi. `maj` : tout de suite le menu complet.
    pub fn ouvrir_menu(&mut self, coin: (i32, i32), ecran: [i32; 4], maj: bool, clavier: bool) {
        if self.question.is_some() {
            return;
        }
        self.fermer_menu();
        let lignes = self.premieres();
        let complet = maj && lignes.iter().any(|l| l.fait == Fait::Plus);
        let clique = Clique { montre: true, ..self.clique() };
        self.menu = Some(Menu { niveaux: vec![Niveau::nouveau(if complet { vec![] } else { lignes }, 0, clavier)], clique, coin, ecran, maj, demandees: vec![], survol: None });
        (self.survol, self.bulle_aide) = (None, None);
        if complet {
            self.demander_menu(Quoi::Tout, vec![]);
        }
        self.placer_menu(0);
        self.minuteur(T_MENU, 60);
    }
    /// L'essentiel, sans rien demander à personne.
    fn premieres(&self) -> Vec<Ligne> {
        let o = self.onglet();
        let c = self.clique();
        let accueil = o.liste.sorte == Sorte::Accueil;
        let v = |texte: &str, touche: &str, picto: char, verbe: &'static str| Ligne::nouvelle(texte, touche, Some(picto), Fait::Verbe(verbe));
        let g = |texte: &str, touche: &str, picto: char, g: Geste| Ligne::nouvelle(texte, touche, Some(picto), Fait::Geste(g));
        let plus = || Ligne::nouvelle(t("Afficher plus d'options"), "", Some('\u{E712}'), Fait::Plus);
        let mut r = vec![];
        let corbeille = o.lieu.corbeille();
        if corbeille && !c.v.is_empty() {
            r.push(Ligne { fort: true, ..v(t("Restaurer"), t("Entrée"), '\u{E7A7}', "restaurer") });
            r.push(Ligne::trait_());
            r.push(v(t("Supprimer pour toujours"), t("Suppr"), '\u{E711}', "delete"));
            return r;
        }
        if c.v.is_empty() {
            let (dossier, pret) = (matches!(o.lieu, Lieu::Dossier(_)), !matches!(o.etat, Etat::Souci(_)));
            if dossier {
                r.push(Ligne::nouvelle(t("Nouveau"), "", Some('\u{E710}'), Fait::Rien).avec(Sous::Quoi(Quoi::Nouveau)).si(pret));
                r.push(v(t("Coller"), "Ctrl+V", '\u{E77F}', "coller").si(pret && crate::glisser::a_coller()));
            }
            if corbeille {
                let plein = !o.ordre.is_empty() && matches!(o.etat, Etat::Pret) && o.lieu == Lieu::Corbeille(String::new());
                r.push(g(t("Vider la Corbeille"), t("Ctrl+Maj+Suppr"), '\u{E74D}', Geste::Vider).si(plein));
                r.push(Ligne::trait_());
            }
            r.push(g(t("Annuler l'action"), "Ctrl+Z", '\u{E7A7}', Geste::Annuler).si(self.peut_annuler()));
            r.push(Ligne::trait_());
            let vues = [(t("Liste"), Vue::Liste), (t("Icônes"), Vue::Icones), (t("Grandes icônes"), Vue::Grandes)].map(|(s, x)| Ligne { coche: o.vue == x, ..Ligne::nouvelle(s, "", None, Fait::Geste(Geste::Vue(x))) });
            let mut vues: Vec<Ligne> = vues.into();
            vues.push(Ligne::trait_());
            if !corbeille {
                vues.push(Ligne { coche: self.caches(), ..Ligne::nouvelle(t("Montrer les fichiers cachés"), "Ctrl+H", None, Fait::Geste(Geste::Caches)) });
            }
            vues.push(Ligne { coche: self.reglages.apercu, ..Ligne::nouvelle(t("Aperçu à droite"), "Alt+P", None, Fait::Geste(Geste::Apercu)) });
            r.push(Ligne::nouvelle(t("Affichage"), "", Some('\u{E8A9}'), Fait::Rien).avec(Sous::Pret(vues)));
            if !accueil {
                let noms = [t("Nom"), t("Modifié le"), t("Type"), t("Taille")];
                let (pars, noms) = if corbeille { (PARS_CORBEILLE, [t("Nom"), t("Emplacement d'origine"), t("Supprimé le"), t("Taille")]) } else { (PARS, noms) };
                let tris = pars.iter().zip(noms).map(|(p, s)| Ligne { coche: o.tri.par == *p, touche: if o.tri.par != *p { "" } else if o.tri.inverse { "\u{2193}" } else { "\u{2191}" }.into(), ..Ligne::nouvelle(s, "", None, Fait::Geste(Geste::Trier(*p))) }).collect();
                r.push(Ligne::nouvelle(t("Trier par"), "", Some('\u{E8CB}'), Fait::Rien).avec(Sous::Pret(tris)));
            }
            r.push(g(t("Actualiser"), "F5", '\u{E72C}', Geste::Relire));
            if dossier {
                r.extend([Ligne::trait_(), v(t("Propriétés"), t("Alt+Entrée"), '\u{E946}', "properties"), Ligne::trait_(), plus()]);
            }
            return propres(r);
        }
        let seul = (c.v.len() == 1).then(|| &c.v[0]);
        r.push(Ligne { fort: true, ..v(t("Ouvrir"), t("Entrée"), '\u{E8E5}', "ouvrir") });
        if seul.is_some() && !c.un_dossier {
            r.push(Ligne::nouvelle(t("Ouvrir avec"), "", Some('\u{E7AC}'), Fait::Rien).avec(Sous::Quoi(Quoi::Avec)));
        }
        if c.un_dossier {
            r.push(v(t("Ouvrir dans un nouvel onglet"), t("Ctrl+Entrée"), '\u{E78B}', "onglet"));
        }
        r.push(Ligne::trait_());
        if !accueil {
            r.push(v(t("Couper"), "Ctrl+X", '\u{E8C6}', "cut"));
            r.push(v(t("Copier"), "Ctrl+C", '\u{E8C8}', "copy"));
        }
        if c.un_dossier {
            r.push(v(t("Coller dans ce dossier"), "", '\u{E77F}', "paste").si(crate::glisser::a_coller()));
        }
        r.push(Ligne::trait_());
        if !accueil {
            r.push(v(t("Renommer"), "F2", '\u{E8AC}', "rename").si(seul.is_some()));
            r.push(v(t("Supprimer"), t("Suppr"), '\u{E74D}', "delete"));
            r.push(Ligne::trait_());
        }
        if seul.is_some() {
            r.push(epingler(Sous::Quoi(Quoi::Epingler)));
        }
        if seul.is_some_and(|p| !c.un_dossier && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))) {
            r.push(v(t("Extraire tout…"), "", '\u{E7B8}', "extraire"));
        }
        r.extend([Ligne::trait_(), v(t("Propriétés"), t("Alt+Entrée"), '\u{E946}', "properties"), Ligne::trait_(), plus()]);
        propres(r)
    }

    /// Où cet élément peut s'épingler. `lu` : ce que Windows en dit, et le numéro de son menu ; `None` tant qu'il ne l'a pas dit.
    fn epingles(&self, c: &Clique, lu: Option<(u32, &[LigneWin])>) -> Vec<Ligne> {
        let seul = (c.v.len() == 1).then(|| &c.v[0]);
        let deja = seul.is_some_and(|p| self.reglages.epingles.iter().any(|e| chemins::meme(e, p)));
        let nous = if deja { Ligne::nouvelle(t("Retirer de l'accès rapide"), "", Some('\u{E77A}'), Fait::Verbe("epingler")) } else { Ligne::nouvelle(t("À l'accès rapide"), "", Some('\u{E734}'), Fait::Verbe("epingler")) };
        let programme = c.v.iter().all(|p| p.extension().is_some_and(|e| ["exe", "lnk"].iter().any(|x| e.eq_ignore_ascii_case(x))));
        let non = |l: Ligne, pourquoi: &str| Ligne { touche: pourquoi.into(), ..l.si(false) };
        let mut v = vec![if c.un_dossier { nous } else { non(nous, if seul.is_some() { t("Dossiers seulement") } else { t("Un seul à la fois") }) }];
        // Notre barre aura sa ligne ici : elle a ses propres épingles.
        for (ou, mettre, retirer, picto, refus) in [
            (Epingle::Barre, t("À la barre des tâches"), t("Retirer de la barre des tâches"), '\u{E90E}', if programme { t("Réservé à l'Explorateur de Windows") } else { t("Programmes seulement") }),
            (Epingle::Demarrer, t("Au menu Démarrer"), t("Retirer du menu Démarrer"), '\u{F0E2}', t("Non proposé par Windows")),
        ] {
            let l = |s: &str, p: char| Ligne::nouvelle(s, "", Some(p), Fait::Rien);
            v.push(match lu {
                None => l(mettre, picto).si(false),
                Some((id, lignes)) => match lignes.iter().find_map(|x| epingle(&x.verbe).filter(|e| e.0 == ou && x.commande > 0).map(|e| (x, e.1))) {
                    Some((x, deja)) => Ligne { fait: Fait::Windows(id, x.commande), ..if deja { l(retirer, '\u{E77A}') } else { l(mettre, picto) } }.si(!x.gris),
                    None => non(l(mettre, picto), refus),
                },
            });
        }
        v
    }

    // ------------------------------------------------------------ Ce que l'aide lit ------
    /// Les lignes ouvertes jusqu'à ce niveau.
    fn chemin_du_menu(&self, n: usize) -> Vec<usize> {
        self.menu.iter().flat_map(|m| m.niveaux[1..=n].iter().map(|x| x.ligne)).collect()
    }
    fn demander_menu(&mut self, quoi: Quoi, chemin: Vec<usize>) {
        let Some(m) = &self.menu else { return };
        if m.demandees.iter().any(|d| d.chemin == chemin) {
            return;
        }
        let (coin, maj, c) = (m.coin, m.maj, m.clique.clone());
        let Some(clic) = self.clic_pour_windows(coin.0, coin.1, maj, "") else {
            return self.fermer_menu();
        };
        let id = self.attendre_menu(c);
        self.apres.push(Apres::Aide(Demande::Lister { id, quoi, clic }));
        if let Some(m) = &mut self.menu {
            m.demandees.push(Demandee { id, sous: 0, chemin, depuis: Instant::now() });
        }
    }
    /// Ce que l'aide a lu, à sa place dans le menu. Un menu fermé depuis n'en veut plus.
    pub fn menu_lu(&mut self, id: u32, sous: u32, lignes: Vec<LigneWin>, manque: bool) {
        let Some(m) = &mut self.menu else { return };
        let Some(ou) = m.demandees.iter().position(|d| d.id == id && d.sous == sous) else { return };
        let d = m.demandees.remove(ou);
        let clique = m.clique.clone();
        let Some((derniere, avant)) = d.chemin.split_last() else {
            // Tout ce qui épingle est sous une seule ligne, là où Windows mettait la première des siennes.
            let ici = lignes.iter().position(|l| epingle(&l.verbe).is_some());
            let sous = (!clique.v.is_empty() && (clique.v.len() == 1 || ici.is_some())).then(|| epingler(Sous::Pret(self.epingles(&clique, Some((id, &lignes))))));
            let mut v: Vec<Ligne> = vec![];
            for (n, l) in lignes.into_iter().enumerate() {
                if ici == Some(n) {
                    v.extend(sous.clone());
                }
                if sous.is_none() || epingle(&l.verbe).is_none() {
                    v.push(Ligne::de(id, l));
                }
            }
            if let (None, Some(l)) = (ici, sous) {
                let ou = v.iter().position(|l| l.fort).map_or(0, |n| n + 1);
                v.insert(ou, l);
            }
            let Some(m) = &mut self.menu else { return };
            if m.clique.un_dossier {
                // L'action de cette fenêtre que Windows ne connaît pas, juste après « Ouvrir ».
                let nous = self.premieres().into_iter().find(|l| l.fait == Fait::Verbe("onglet") && !v.iter().any(|x| x.texte == l.texte));
                let ou = v.iter().position(|l| l.fort).map_or(0, |n| n + 1);
                v.splice(ou..ou, nous);
            }
            if manque {
                v.extend([Ligne::trait_(), Ligne::nouvelle(t("Menu de Windows"), "", None, Fait::Original)]);
            }
            let Some(m) = &mut self.menu else { return };
            let clavier = m.niveaux[0].clavier || m.niveaux[0].sur.is_some_and(|i| m.niveaux[0].lignes[i].fait == Fait::Plus) && m.survol.is_none();
            m.niveaux = vec![Niveau { fenetre: m.niveaux[0].fenetre, ..Niveau::nouveau(propres(v), 0, clavier) }];
            m.demandees.clear();
            m.survol = None;
            return self.placer_menu(0);
        };
        let mut v: Vec<Ligne> = lignes.iter().cloned().map(|l| Ligne::de(id, l)).collect();
        let epingles = self.epingles(&clique, Some((id, &lignes)));
        let Some(m) = &mut self.menu else { return };
        let n = avant.len();
        if m.niveaux.len() <= n || !m.niveaux[1..=n].iter().map(|x| x.ligne).eq(avant.iter().copied()) {
            return;
        }
        let Some(l) = m.niveaux[n].lignes.get_mut(*derniere) else { return };
        if matches!(l.sous, Sous::Quoi(Quoi::Nouveau)) {
            v.insert(0, nouveau_dossier());
            v.insert(1, Ligne::trait_());
        }
        if matches!(l.sous, Sous::Quoi(Quoi::Epingler)) {
            v = epingles;
        }
        let mut v = propres(v);
        if v.is_empty() {
            v.push(Ligne::nouvelle(t("Rien à montrer ici"), "", None, Fait::Rien).si(false));
        }
        l.sous = Sous::Pret(v.clone());
        if let Some(x) = m.niveaux.get_mut(n + 1).filter(|x| x.ligne == *derniere) {
            (x.lignes, x.attend) = (v, None);
            x.debut();
            self.placer_menu(n + 1);
        }
    }
    /// L'aide est tombée, ou Windows a refusé : le menu reste, sans ce qui manque.
    pub fn menu_rate(&mut self, id: u32) {
        let Some(m) = &mut self.menu else { return };
        let ratees: Vec<(u32, bool)> = m.demandees.iter().filter(|d| d.id == id).map(|d| (d.sous, d.chemin.is_empty())).collect();
        for (sous, entier) in ratees {
            if entier {
                if let Some(m) = &mut self.menu {
                    m.demandees.retain(|d| d.id != id);
                }
                // Avec Majuscule, rien n'était encore montré : l'essentiel vaut mieux que rien.
                let v = self.premieres();
                if let Some(m) = self.menu.as_mut().filter(|m| m.niveaux[0].attend.is_some() || m.niveaux[0].lignes.is_empty()) {
                    m.niveaux = vec![Niveau { fenetre: m.niveaux[0].fenetre, ..Niveau::nouveau(v, 0, m.niveaux[0].clavier) }];
                    self.placer_menu(0);
                }
                self.dire(t("Windows n'a pas donné la suite du menu : un programme ajouté au clic droit l'a sans doute arrêté.").into(), false);
            } else {
                self.menu_lu(id, sous, vec![], false);
            }
        }
    }
    #[cfg(feature = "scenario")]
    pub fn menu_attend(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| !m.demandees.is_empty())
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
            if x.lignes.is_empty() {
                x.attend.get_or_insert_with(Instant::now);
            } else {
                let touche = x.lignes.iter().map(|l| if l.touche.is_empty() { 0.0 } else { o.largeur(&l.touche, PETIT) + 28.0 }).fold(0.0, f32::max);
                let texte = x.lignes.iter().map(|l| o.largeur(&l.texte, if l.fort { FORT } else { TEXTE })).fold(0.0, f32::max);
                let fleche = if x.lignes.iter().any(|l| !matches!(l.sous, Sous::Non)) { 22.0 } else { 0.0 };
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
                let tarde = m.demandees.iter().any(|d| d.chemin.is_empty() && d.depuis.elapsed() > PATIENCE);
                self.dessiner_menu(&mut o, x, tarde);
                o.detourer(zone, r(0.0, 0.0, p[2] as f32 / self.k, p[3] as f32 / self.k), ROND, 14.0, if self.teintes.sombre { 0.42 } else { 0.26 });
            }
        }
        self.toile = Some(o);
        fait.map(|()| zone)
    }
    fn dessiner_menu(&self, o: &mut Toile, x: &Niveau, tarde: bool) {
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
            } else if let Some(m) = &l.image {
                o.image(m, icone, if l.permis { 1.0 } else { 0.5 });
            } else if let Some(p) = l.picto {
                o.picto(p, icone, 14.0, encre);
            }
            let texte = if l.fait == Fait::Plus && tarde { t("Un instant…") } else { &l.texte };
            let droite = if !l.touche.is_empty() { o.largeur(&l.touche, PETIT) + 16.0 } else if matches!(l.sous, Sous::Non) { 0.0 } else { 22.0 };
            o.texte(texte, r(z.x + 38.0, z.y, z.w - 48.0 - droite, z.h), if l.fort { FORT } else { TEXTE }, encre);
            if !l.touche.is_empty() {
                o.texte(&l.touche, r(z.x + 38.0, z.y, z.w - 48.0, z.h), PETIT.droite(), c.texte.a(crate::themes::DOUX));
            } else if !matches!(l.sous, Sous::Non) {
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
        let mut chemin = self.chemin_du_menu(n);
        chemin.push(i);
        let Some(m) = &mut self.menu else { return };
        m.niveaux[n].sur = Some(i);
        m.niveaux[n].redire();
        let sous = m.niveaux[n].lignes[i].sous.clone();
        let clique = m.clique.clone();
        let lignes = match &sous {
            Sous::Pret(v) => v.clone(),
            // Ce qui est à nous n'attend pas le reste.
            Sous::Quoi(Quoi::Nouveau) => vec![nouveau_dossier()],
            Sous::Quoi(Quoi::Epingler) => self.epingles(&clique, None),
            _ => vec![],
        };
        let Some(m) = &mut self.menu else { return };
        m.niveaux.push(Niveau::nouveau(lignes, i, clavier));
        match sous {
            Sous::Quoi(q) => self.demander_menu(q, chemin),
            Sous::Windows(id, sous) if !m.demandees.iter().any(|d| d.id == id && d.sous == sous) => {
                m.demandees.push(Demandee { id, sous, chemin, depuis: Instant::now() });
                self.apres.push(Apres::Aide(Demande::Deplier { id, sous }));
            }
            _ => {}
        }
        if self.menu.is_some() {
            self.placer_menu(n + 1);
        }
    }
    /// Un clic, ou Entrée, sur cette ligne.
    pub fn activer(&mut self, n: usize, i: usize, clavier: bool) {
        let Some(m) = &self.menu else { return };
        let Some(l) = m.niveaux.get(n).and_then(|x| x.lignes.get(i)).filter(|l| l.permis && !l.est_trait()) else { return };
        if !matches!(l.sous, Sous::Non) {
            return self.deplier(n, i, clavier);
        }
        let (fait, c, coin, maj) = (l.fait.clone(), Clique { montre: false, ..m.clique.clone() }, m.coin, m.maj);
        match fait {
            Fait::Rien => {}
            Fait::Plus => {
                self.replier(n);
                self.demander_menu(Quoi::Tout, vec![]);
            }
            Fait::Verbe(v) => {
                self.fermer_menu();
                self.verbe_sur(v, c);
            }
            Fait::Geste(g) => {
                self.fermer_menu();
                self.faire(g);
            }
            Fait::Original => {
                self.fermer_menu();
                self.menu_de_windows(coin.0, coin.1, maj, "");
            }
            Fait::Windows(id, commande) => {
                // Celui-ci n'est plus « montré » : il finit son travail pendant que les autres se ferment.
                self.choisi_dans_le_menu(id);
                self.apres.push(Apres::Aide(Demande::Choisir { id, commande }));
                self.fermer_menu();
            }
        }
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
    /// Régulièrement, tant qu'un menu est ouvert : ce qui est survolé s'ouvre, et ce qui tarde se dit.
    pub fn menu_minuterie(&mut self) {
        let Some(m) = &mut self.menu else { return self.minuteur(T_MENU, 0) };
        if m.demandees.iter().any(|d| d.chemin.is_empty() && d.depuis.elapsed() > PATIENCE) {
            m.niveaux[0].redire();
        }
        let n = m.niveaux.len() - 1;
        if m.niveaux[n].lignes.is_empty() && m.niveaux[n].attend.is_some_and(|a| a.elapsed() > PATIENCE) {
            m.niveaux[n].lignes = vec![Ligne::nouvelle(t("Un instant…"), "", None, Fait::Rien).si(false)];
            self.placer_menu(n);
        }
        let Some((n, i, quand)) = self.menu.as_ref().and_then(|m| m.survol) else { return };
        if quand.elapsed() < SURVOL {
            return;
        }
        let Some(x) = self.menu.as_ref().and_then(|m| m.niveaux.get(n)) else { return };
        // Sorti du menu, ou sur un trait : ce qui est ouvert le reste.
        let Some(i) = i.filter(|i| *i < x.lignes.len()) else { return };
        let ouverte = self.menu.as_ref().and_then(|m| m.niveaux.get(n + 1)).map(|x| x.ligne);
        if !matches!(x.lignes[i].sous, Sous::Non) && x.lignes[i].permis {
            if ouverte != Some(i) {
                self.deplier(n, i, false);
            }
        } else if ouverte.is_some() {
            self.replier(n);
        }
    }
    /// Le clavier est au menu tant qu'il est ouvert.
    pub fn menu_touche(&mut self, v: VIRTUAL_KEY, _: Avec) {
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
                    if v == VK_RETURN || !matches!(x.lignes[i].sous, Sous::Non) {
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
    pub fn menu_lettre(&mut self, c: &[u16]) {
        let Some(m) = &self.menu else { return };
        let n = m.niveaux.iter().rposition(|x| x.sur.is_some()).unwrap_or(0);
        let x = &m.niveaux[n];
        let u = x.lignes.len();
        let depart = x.sur.map_or(0, |s| s + 1);
        let trouve = (0..u).map(|d| (depart + d) % u).find(|i| {
            let t: Vec<u16> = x.lignes[*i].texte.encode_utf16().take(c.len()).collect();
            x.lignes[*i].permis && !t.is_empty() && chercher::commence(&t, c)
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
fn epingler(sous: Sous) -> Ligne {
    Ligne::nouvelle(t("Épingler"), "", Some('\u{E718}'), Fait::Rien).avec(sous)
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Epingle {
    Acces,
    Barre,
    Demarrer,
}
/// Ce que cette commande de Windows épingle, et si elle le retire. « Ajouter aux Favoris » (`pintohomefile`) n'en est pas : c'est la liste des fichiers favoris.
fn epingle(verbe: &str) -> Option<(Epingle, bool)> {
    Some(match verbe {
        "pintohome" => (Epingle::Acces, false),
        "unpinfromhome" => (Epingle::Acces, true),
        "taskbarpin" => (Epingle::Barre, false),
        "taskbarunpin" => (Epingle::Barre, true),
        "pintostartscreen" | "startpin" => (Epingle::Demarrer, false),
        "unpinfromstartscreen" | "startunpin" => (Epingle::Demarrer, true),
        _ => return None,
    })
}
fn nouveau_dossier() -> Ligne {
    Ligne::nouvelle(t("Dossier"), t("Ctrl+Maj+N"), Some('\u{E8B7}'), Fait::Verbe("newfolder"))
}

#[cfg(test)]
mod essais {
    use super::*;
    const E: [i32; 4] = [0, 0, 1920, 1032];
    #[test]
    fn jamais_hors_de_l_ecran() {
        assert_eq!(pres_de((100, 50), (260, 400), E), [100, 50, 260, 400]);
        assert_eq!(pres_de((1900, 1000), (260, 400), E), [1640, 600, 260, 400], "vers la gauche et vers le haut");
        assert_eq!(pres_de((900, 500), (260, 900), E), [900, 0, 260, 900]);
        assert_eq!(pres_de((900, 500), (260, 3000), E), [900, 0, 260, 1032], "trop haut : il défile");
        let gauche = [-1280, 0, 0, 1024];
        assert_eq!(pres_de((-10, 10), (260, 400), gauche), [-270, 10, 260, 400], "un écran à gauche");
        assert_eq!(a_cote([100, 50, 260, 400], 80, (200, 300), E), [357, 80, 200, 300]);
        assert_eq!(a_cote([1700, 50, 220, 400], 900, (200, 300), E), [1503, 732, 200, 300], "sans place à droite, à gauche");
    }
    #[test]
    fn traits() {
        let l = |s: &str| Ligne::nouvelle(s, "", None, Fait::Rien);
        let v = propres(vec![l(""), l("a"), l(""), l(""), l("b"), l("")]);
        assert_eq!(v.iter().map(|l| l.texte.as_str()).collect::<Vec<_>>(), ["a", "", "b"]);
    }
}
