//! L'état de la fenêtre et ce que font les gestes. Rien ici n'attend Windows : ce qui peut durer part sur un autre fil, et revient par une `Nouvelle`.
use crate::actions::{self, Refus};
use crate::aide::{self, Quoi};
use crate::demarrage::{self, Entree, Source};
use crate::fiches::{Fiches, Lue, Qui};
use crate::groupes::{grouper, Groupe, Section};
use crate::langue::{mot, t, tf};
use crate::menu::{Ligne, Menu};
use crate::perf::Perf;
use crate::reglages::Reglages;
use crate::releve::{Cle, Consignes, Proc, Releve};
use crate::remplacer;
use crate::services::{self, Etat, Ordre, Rate, Service};
use crate::themes::{Teintes, THEMES};
use crate::toile::{Toile, R};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const M_NOUVELLE: u32 = WM_APP + 1;
pub const T_CHERCHE: usize = 1;
pub const T_AIDE: usize = 2;
pub const T_BULLE: usize = 3;
/// Rend l'image à Windows : rien n'a bougé depuis un moment.
pub const T_REPOS: usize = 4;
/// Des noms sont arrivés : la liste se range une fois pour tous.
pub const T_RANGER: usize = 5;
pub const T_MENU: usize = 6;
#[cfg(feature = "scenario")]
pub const T_SCENARIO: usize = 9;
/// Laissé à un programme pour se fermer lui-même.
const POLITESSE: Duration = Duration::from_secs(5);
/// Le clavier vient de servir : la liste ne bouge pas sous ses flèches.
const CLAVIER: Duration = Duration::from_secs(3);
/// Les points d'une courbe.
pub const POINTS: usize = 61;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Programmes,
    Performances,
    Demarrage,
    Services,
    Details,
}
pub const PAGES: [Page; 5] = [Page::Programmes, Page::Performances, Page::Demarrage, Page::Services, Page::Details];
impl Page {
    /// Tel qu'il s'écrit après `--page`.
    pub fn mot(self) -> &'static str {
        ["programmes", "performances", "demarrage", "services", "details"][self as usize]
    }
    pub fn de(s: &str) -> Option<Page> {
        PAGES.into_iter().find(|p| p.mot() == s)
    }
    pub fn processus(self) -> bool {
        matches!(self, Page::Programmes | Page::Details)
    }
}
/// Ce qu'une ligne montre. C'est lui qui est choisi, jamais une place dans la liste.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Section(Section),
    Groupe(Cle),
    Proc(Cle),
    Entree(&'static str, String),
    Service(String),
}
#[derive(Clone, Debug)]
pub struct Rang {
    pub id: Id,
    /// Sa place dans ce que la page montre. `None` : il vient de se fermer, et reste là, pâle, tant que la liste est figée.
    pub n: Option<usize>,
    pub nom: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copie {
    Nom,
    Chemin,
    Commande,
    Numero,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Geste {
    Rien,
    Reduire,
    Agrandir,
    Fermer,
    Page(Page),
    Chercher,
    EffacerRecherche,
    Options,
    Plus,
    Defiler,
    Trier(usize),
    /// Le bord droit de cette colonne.
    Largeur(usize),
    /// Montrer cette colonne, ou la cacher.
    Montrer(usize),
    ColonnesDepart,
    Relire,
    Executer,
    Fin,
    FinDeForce,
    FinArbre,
    Devant(isize),
    Explorateur,
    Elever,
    CeluiDeWindows,
    Aide(Quoi),
    Copier(Copie),
    Priorite(usize),
    Affinite,
    VoirDetails,
    Deplier(Cle),
    Interrupteur(Id),
    Service(Ordre),
    Volet(String),
    Theme(usize),
    ToujoursDevant,
    Rythme(u32),
    Remplacer,
    // Dans un panneau ouvert.
    Coeur(usize),
    TousLesCoeurs,
    Administrateur,
    Ecrire,
    Reponse(bool),
}
pub struct Zone {
    pub r: R,
    pub geste: Geste,
    pub aide: &'static str,
}
/// Ce qui attend que l'état soit rendu.
pub enum Apres {
    Reduire,
    Agrandir,
    Fermer,
    Habiller,
    AuDessus,
    Editer(QuelChamp),
    /// Ferme le champ ; vrai : ce qui est écrit compte.
    FinirChamp(bool),
    Copier(String),
    Bulles,
    Montrer(isize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuelChamp {
    Recherche,
    Tache,
}
pub struct Champ {
    pub quoi: QuelChamp,
    pub fenetre: HWND,
}
pub enum Nouvelle {
    Releve(Box<Releve>),
    Fiche(Qui, Lue),
    Compte(Arc<Vec<u8>>, String),
    Entrees(Vec<Entree>),
    Services(Vec<Service>),
    Description(String, String),
    /// À qui la fermeture a été demandée.
    Demande(Vise, actions::Fait<usize>),
    Arretes(String, usize, Vec<(String, Refus)>),
    Fait(actions::Fait, String, String),
    Aide(Quoi, String, u32),
    Entree(Id, bool, Result<(), Option<String>>),
    Service(String, Ordre, Result<(), Rate>),
    AvantArret(String, Ordre, Option<Vec<String>>),
    /// Sa place, si une version plus récente attend, et s'il faut le dire.
    Place(remplacer::Etat, bool, bool),
    Remplace(Option<u32>),
    Eleve(bool),
    CeluiDeWindows(bool),
}
/// Pour parler à la fenêtre depuis n'importe quel fil.
#[derive(Clone)]
pub struct Messager {
    vers: Sender<Nouvelle>,
    fenetre: isize,
}
impl Messager {
    pub fn nouveau(f: HWND) -> (Messager, Receiver<Nouvelle>) {
        let (vers, de) = channel();
        (Messager { vers, fenetre: f.0 as isize }, de)
    }
    pub fn dire(&self, n: Nouvelle) {
        if self.vers.send(n).is_ok() && self.fenetre != 0 {
            let _ = unsafe { PostMessageW(Some(HWND(self.fenetre as _)), M_NOUVELLE, WPARAM(0), LPARAM(0)) };
        }
    }
}
/// Un programme, avec ce qu'il faut pour agir dessus même si la liste a changé depuis.
#[derive(Clone, Debug, PartialEq)]
pub struct Vise {
    /// Le premier a lancé les autres.
    pub cles: Vec<(Cle, String)>,
    pub nom: String,
    pub exe: String,
    pub chemin: Option<Arc<PathBuf>>,
    pub fenetres: Vec<isize>,
    pub figee: bool,
    pub vital: bool,
}
/// Une question, au milieu de la fenêtre.
pub struct Question {
    pub titre: String,
    pub texte: String,
    pub oui: String,
    pub danger: bool,
    /// Le bouton que la touche Entrée presse. Quand c'est dangereux, il faut le vouloir.
    pub sur_oui: bool,
    /// Montrée depuis quand : une touche ou un clic déjà parti ne répond pas à sa place.
    pub depuis: Instant,
    pub suite: Suite,
}
impl Question {
    pub fn prete(&self) -> bool {
        self.depuis.elapsed() > Duration::from_millis(400)
    }
}
/// Ce que fait « oui ».
#[derive(Clone, Debug)]
pub enum Suite {
    Arreter(Vise),
    Arbre(Vise),
    /// La barre d'Opti Monor sait partir proprement, et rend celle de Windows.
    Barre(Vise),
    MeFermer,
    Explorateur,
    Priorite(Cle, String, usize),
    Elever,
    Service(String, Ordre),
    Remplacer(bool),
}
/// Un panneau posé sur la fenêtre, à la place d'une question.
pub enum Panneau {
    Affinite { cle: Cle, nom: String, masque: usize, systeme: usize },
    Executer { admin: bool },
}
struct Attendu {
    v: Vise,
    depuis: Instant,
}

pub struct Appli {
    pub f: HWND,
    pub k: f32,
    pub taille: (f32, f32),
    pub grande: bool,
    pub active: bool,
    pub cachee: bool,
    pub toile: Option<Toile>,
    pub teintes: Teintes,
    pub zones: Vec<Zone>,
    pub donnees: PathBuf,
    pub reglages: Reglages,
    pub admin: bool,
    /// Un jeu est en plein écran : la fenêtre reste devant lui, le temps de cette ouverture.
    pub devant_un_jeu: bool,
    pub place: remplacer::Etat,
    /// Celui de Program Files est plus ancien que celui d'Opti Monor.
    pub place_vieille: bool,
    /// Le dossier des réglages a existé depuis l'ouverture.
    pub dossier_vu: std::cell::Cell<bool>,

    pub page: Page,
    pub procs: Vec<Proc>,
    pub par_cle: HashMap<Cle, usize>,
    pub perf: Perf,
    pub groupes: Vec<Groupe>,
    pub entrees: Option<Vec<Entree>>,
    pub services: Option<Vec<Service>>,
    /// Le service choisi, et ce que Windows en dit.
    pub description: (String, String),
    pub releves: u32,
    pub rangs: Vec<Rang>,
    pub deplies: HashSet<Cle>,
    pub choix: Option<Id>,
    pub defile: [f64; 5],
    pub cherche: String,
    pub fige: bool,
    pub frappe: Option<Instant>,
    pub fiches: Fiches,
    pub histoires: HashMap<String, VecDeque<[f32; 2]>>,
    pub volet: String,
    /// La vitesse de base, le nombre de cœurs et le nom du processeur.
    pub processeur: (String, u32, u32, u32),

    pub souris: (f32, f32),
    pub survol: Option<Geste>,
    pub survole: Option<usize>,
    pub enfonce: Option<Geste>,
    /// Le bouton que Tab a atteint.
    pub vise: Option<Geste>,
    pub tenu: Option<f32>,
    /// Un bord ou un titre de colonne que la souris tire.
    pub tire: Option<crate::colonnes::Tire>,
    /// Où le bouton s'est enfoncé.
    pub presse: (f32, f32),
    pub barre: Option<(R, R)>,
    pub champ: Option<Champ>,
    pub question: Option<Question>,
    questions: VecDeque<Question>,
    pub panneau: Option<Panneau>,
    pub options: bool,
    pub menu: Option<Menu>,
    pub bulle: Option<String>,
    pub bulle_aide: Option<(String, f32, f32)>,
    attendus: Vec<Attendu>,
    pub en_route: HashSet<Id>,
    pub apres: Vec<Apres>,
    pub messager: Messager,
    pub consignes: Arc<Consignes>,
}
pub fn fil(f: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().stack_size(512 << 10).spawn(f).is_ok()
}
/// Sans majuscules ni accents : « memoire » trouve « Mémoire ».
pub fn plat(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        '’' => '\'',
        c => c,
    }).collect()
}
/// L'ancienne liste garde sa place ; ce qui n'est plus là y reste, pâle ; les nouveaux arrivent à la fin de leur partie.
/// `parti` : dit si cette ligne manque parce que son programme s'est fermé, et pas parce qu'elle a été repliée.
fn fusionner(avant: &[Rang], neuf: Vec<Rang>, parti: impl Fn(&Id) -> bool) -> Vec<Rang> {
    let mut r: Vec<Rang> = Vec::with_capacity(neuf.len());
    let place: HashMap<&Id, usize> = neuf.iter().enumerate().map(|(i, x)| (&x.id, i)).collect();
    for a in avant {
        match place.get(&a.id) {
            Some(i) => r.push(neuf[*i].clone()),
            None if parti(&a.id) => r.push(Rang { n: None, ..a.clone() }),
            None => {}
        }
    }
    let la: HashSet<Id> = r.iter().map(|x| x.id.clone()).collect();
    let mut section = None;
    for (i, x) in neuf.iter().enumerate() {
        if let Id::Section(s) = x.id {
            section = Some(s);
        }
        if la.contains(&x.id) {
            continue;
        }
        let apres = |v: &[Rang], id: &Id| v.iter().position(|y| y.id == *id).map(|p| p + 1);
        let ou = match (&x.id, section) {
            // Un membre suit celui d'avant ; il n'y a que lui qui se glisse au milieu, sous son application.
            (Id::Proc(_), Some(_)) => i.checked_sub(1).and_then(|j| apres(&r, &neuf[j].id)),
            (Id::Groupe(_), Some(s)) => apres(&r, &Id::Section(s)).map(|d| r[d..].iter().position(|y| matches!(y.id, Id::Section(_))).map_or(r.len(), |f| d + f)),
            (Id::Section(s), _) => r.iter().position(|y| matches!(y.id, Id::Section(z) if z > *s)),
            _ => None,
        };
        r.insert(ou.unwrap_or(r.len()), x.clone());
    }
    r
}

/// Un dossier qui était là et n'y est plus : « Retirer Opti Monor » est passé. Ne pas le remettre.
fn garder_les_reglages(r: &Reglages, donnees: &Path, vu: &std::cell::Cell<bool>) {
    if vu.get() && !donnees.is_dir() {
        return;
    }
    if r.garder(donnees).is_ok() {
        vu.set(true);
    }
}

impl Appli {
    pub fn nouvelle(f: HWND, k: f32, donnees: PathBuf, reglages: Reglages, messager: Messager, consignes: Arc<Consignes>, page: Option<Page>) -> windows::core::Result<Appli> {
        let teintes = Teintes::nouvelles(&THEMES[reglages.theme]);
        let page = page.unwrap_or(PAGES[reglages.page]);
        let mut a = Appli {
            f, k, taille: (1100.0, 700.0), grande: false, active: true, cachee: false, toile: Some(Toile::nouvelle(k)?), teintes, zones: vec![], donnees, reglages, admin: crate::droits::admin(), devant_un_jeu: false, place: remplacer::Etat::Windows, place_vieille: false, dossier_vu: Default::default(),
            page, procs: vec![], par_cle: HashMap::new(), perf: Perf::default(), groupes: vec![], entrees: None, services: None, description: Default::default(), releves: 0, rangs: vec![], deplies: HashSet::new(), choix: None, defile: [0.0; 5], cherche: String::new(), fige: false, frappe: None,
            fiches: Fiches::nouvelles((20.0 * k).round() as u32), histoires: HashMap::new(), volet: "cpu".into(), processeur: Default::default(),
            souris: (-1.0, -1.0), survol: None, survole: None, enfonce: None, vise: None, tenu: None, tire: None, presse: (-1.0, -1.0), barre: None, champ: None, question: None, questions: VecDeque::new(), panneau: None, options: false, menu: None, bulle: None, bulle_aide: None, attendus: vec![], en_route: HashSet::new(), apres: vec![], messager, consignes,
        };
        a.dossier_vu.set(a.donnees.is_dir());
        a.arriver();
        Ok(a)
    }

    // --------------------------------------------------------------- Redessiner ------
    pub fn redire(&self, z: Option<R>) {
        let r = z.map(|z| RECT { left: (z.x * self.k).floor() as i32, top: (z.y * self.k).floor() as i32, right: (z.droite() * self.k).ceil() as i32, bottom: (z.bas() * self.k).ceil() as i32 });
        let _ = unsafe { InvalidateRect(Some(self.f), r.as_ref().map(|r| r as *const _), false) };
    }
    pub fn tout(&self) {
        self.redire(None);
    }
    pub fn minuteur(&self, n: usize, ms: u32) {
        unsafe {
            if ms == 0 {
                let _ = KillTimer(Some(self.f), n);
            } else {
                SetTimer(Some(self.f), n, ms, None);
            }
        }
    }
    pub fn garder(&self) {
        garder_les_reglages(&self.reglages, &self.donnees, &self.dossier_vu);
    }
    pub fn dire(&mut self, texte: impl Into<String>) {
        self.bulle = Some(texte.into()).filter(|s| !s.is_empty());
        self.minuteur(T_BULLE, 6_000);
        self.tout();
    }

    // ----------------------------------------------------------------- Les pages ------
    pub fn aller(&mut self, p: Page) {
        if self.page == p {
            return;
        }
        // La recherche ne suit pas : elle parlait d'autre chose. Entre les programmes et les détails, si.
        if !(self.page.processus() && p.processus()) {
            self.cherche.clear();
            self.choix = None;
        }
        self.choix = match (p, self.choix.take()) {
            (Page::Details, Some(Id::Groupe(c) | Id::Proc(c))) => Some(Id::Proc(c)),
            (Page::Programmes, Some(Id::Proc(c))) => Some(if self.groupes.iter().any(|g| g.cle(&self.procs) == c) { Id::Groupe(c) } else { Id::Proc(c) }),
            (_, x) => x,
        };
        (self.page, self.bulle) = (p, None);
        self.reglages.page = p as usize;
        self.garder();
        self.apres.push(Apres::FinirChamp(false));
        (self.vise, self.survole, self.tenu, self.tire) = (None, None, None, None);
        self.arriver();
        self.ranger(true);
        self.montrer_choix();
        self.tout();
    }
    fn arriver(&mut self) {
        if self.page == Page::Details {
            self.consignes.details.store(true, Ordering::Relaxed);
            self.consignes.sonner();
        }
        self.relire_page();
        if self.page == Page::Performances && self.processeur.2 == 0 {
            self.processeur = lire_processeur();
        }
    }
    /// Ces deux listes ne se lisent que sur leur page.
    pub fn relire_page(&mut self) {
        let m = self.messager.clone();
        match self.page {
            Page::Demarrage => drop(fil(move || m.dire(Nouvelle::Entrees(lire_entrees())))),
            Page::Services => drop(fil(move || m.dire(Nouvelle::Services(lire_services())))),
            _ => {}
        }
    }
    pub fn tri(&self) -> (usize, bool) {
        self.reglages.tris[self.page as usize]
    }
    /// Le vrai nom, dès qu'il est connu. Un « svchost » dit ce qu'il fait tourner.
    pub fn nom_de(&mut self, n: usize) -> String {
        let p = &self.procs[n];
        if let Some(s) = p.services.first().filter(|_| p.nom.eq_ignore_ascii_case("svchost.exe")) {
            let reste = p.services.len() - 1;
            return if reste == 0 { tf("Service : %1", &[s]) } else { tf("Service : %1 (et %2 de plus)", &[s, &reste]) };
        }
        let nom = p.nom.clone();
        if let Some(c) = &p.chemin {
            if let Some(f) = self.fiches.de(&self.messager, c, &p.paquet).filter(|f| !f.nom.is_empty()) {
                return f.nom.clone();
            }
        }
        match &*nom {
            "System" => t("Système Windows").into(),
            "Registry" => t("Registre de Windows").into(),
            "Memory Compression" | "MemCompression" => t("Mémoire compressée").into(),
            n => n.strip_suffix(".exe").unwrap_or(n).to_string(),
        }
    }
    /// La souris est sur la liste, un menu est ouvert, ou les flèches viennent de servir : rien ne bouge.
    pub fn liste_tenue(&self) -> bool {
        let (x, y) = self.souris;
        self.page.processus() && (self.parties().contenu.contient(x, y) && self.question.is_none() || self.menu.is_some() || self.frappe.is_some_and(|q| q.elapsed() < CLAVIER) || self.tenu.is_some() || self.tire.is_some())
    }
    /// Refait les lignes de la page. `vraiment` : la personne l'a demandé (tri, recherche, page), l'ordre change tout de suite.
    pub fn ranger(&mut self, vraiment: bool) {
        let m = plat(self.cherche.trim());
        let (col, inverse) = self.tri();
        let sens = |o: std::cmp::Ordering| if inverse { o.reverse() } else { o };
        let mut v: Vec<Rang> = vec![];
        match self.page {
            Page::Performances => {}
            Page::Programmes => {
                let noms: Vec<String> = (0..self.groupes.len()).map(|g| self.nom_de(self.groupes[g].membres[0])).collect();
                let (gs, procs) = (&self.groupes, &self.procs);
                let mut o: Vec<usize> = (0..gs.len()).filter(|g| m.is_empty() || plat(&noms[*g]).contains(&m) || gs[*g].membres.iter().any(|x| convient(&procs[*x], &m))).collect();
                let cles: Vec<String> = noms.iter().map(|n| plat(n)).collect();
                o.sort_by(|a, b| {
                    let (x, y) = (&gs[*a].total, &gs[*b].total);
                    gs[*a].section.cmp(&gs[*b].section).then_with(|| match col {
                        1 => sens(x.cpu.total_cmp(&y.cpu)),
                        2 => sens(x.memoire.cmp(&y.memoire)),
                        3 => sens(x.disque.total_cmp(&y.disque)),
                        4 => sens(x.reseau.unwrap_or(-1.0).total_cmp(&y.reseau.unwrap_or(-1.0))),
                        5 => sens(x.gpu.total_cmp(&y.gpu)),
                        _ => sens(cles[*a].cmp(&cles[*b])),
                    }).then_with(|| cles[*a].cmp(&cles[*b])).then_with(|| gs[*a].cle(procs).cmp(&gs[*b].cle(procs)))
                });
                let mut section = None;
                let mut noms = noms;
                for g in o {
                    let (s, cle, membres) = (self.groupes[g].section, self.groupes[g].cle(&self.procs), self.groupes[g].membres.clone());
                    if section != Some(s) {
                        section = Some(s);
                        v.push(Rang { id: Id::Section(s), n: Some(0), nom: String::new() });
                    }
                    v.push(Rang { id: Id::Groupe(cle), n: Some(g), nom: std::mem::take(&mut noms[g]) });
                    if self.deplies.contains(&cle) && membres.len() > 1 {
                        for x in membres {
                            let nom = self.nom_de(x);
                            // Le chef est aussi un membre : sa propre ligne a son propre nom.
                            v.push(Rang { id: Id::Proc(self.procs[x].cle), n: Some(x), nom });
                        }
                    }
                }
            }
            Page::Details => {
                let noms: Vec<String> = (0..self.procs.len()).map(|p| self.nom_de(p)).collect();
                let comptes: Vec<String> = (0..self.procs.len()).map(|p| if col == 2 { self.compte_de(p) } else { String::new() }).collect();
                let p = &self.procs;
                let mut o: Vec<usize> = (0..p.len()).filter(|i| m.is_empty() || plat(&noms[*i]).contains(&m) || convient(&p[*i], &m)).collect();
                o.sort_by(|a, b| {
                    let (x, y) = (&p[*a], &p[*b]);
                    sens(match col {
                        1 => x.cle.pid.cmp(&y.cle.pid),
                        2 => comptes[*a].cmp(&comptes[*b]),
                        3 => x.cpu.total_cmp(&y.cpu),
                        4 => x.memoire.cmp(&y.memoire),
                        5 => x.fils.cmp(&y.fils),
                        6 => x.ligne.cmp(&y.ligne),
                        _ => x.nom.to_lowercase().cmp(&y.nom.to_lowercase()),
                    }).then_with(|| x.nom.cmp(&y.nom)).then_with(|| x.cle.cmp(&y.cle))
                });
                v.extend(o.into_iter().map(|i| Rang { id: Id::Proc(p[i].cle), n: Some(i), nom: p[i].nom.to_string() }));
            }
            Page::Demarrage => {
                let n = self.entrees.as_ref().map_or(0, Vec::len);
                let noms: Vec<(String, String)> = (0..n).map(|i| self.nom_d_entree(i)).collect();
                let e = self.entrees.as_deref().unwrap_or(&[]);
                let mut o: Vec<usize> = (0..n).filter(|i| m.is_empty() || plat(&noms[*i].0).contains(&m) || plat(&noms[*i].1).contains(&m) || plat(&e[*i].commande).contains(&m)).collect();
                o.sort_by(|a, b| {
                    sens(match col {
                        1 => plat(&noms[*a].1).cmp(&plat(&noms[*b].1)),
                        2 => (e[*a].source as u8).cmp(&(e[*b].source as u8)),
                        3 => e[*b].actif.cmp(&e[*a].actif),
                        _ => plat(&noms[*a].0).cmp(&plat(&noms[*b].0)),
                    }).then_with(|| plat(&noms[*a].0).cmp(&plat(&noms[*b].0))).then_with(|| e[*a].nom.cmp(&e[*b].nom))
                });
                v.extend(o.into_iter().map(|i| Rang { id: Id::Entree(e[i].source.mot(), e[i].nom.clone()), n: Some(i), nom: noms[i].0.clone() }));
            }
            Page::Services => {
                let s = self.services.as_deref().unwrap_or(&[]);
                let mut o: Vec<usize> = (0..s.len()).filter(|i| m.is_empty() || plat(&s[*i].affichage).contains(&m) || plat(&s[*i].nom).contains(&m) || s[*i].pid.to_string() == m).collect();
                o.sort_by(|a, b| {
                    let (x, y) = (&s[*a], &s[*b]);
                    sens(match col {
                        1 => x.nom.to_lowercase().cmp(&y.nom.to_lowercase()),
                        2 => (y.etat == Etat::EnMarche).cmp(&(x.etat == Etat::EnMarche)),
                        3 => x.depart.cmp(&y.depart),
                        4 => x.pid.cmp(&y.pid),
                        _ => plat(&x.affichage).cmp(&plat(&y.affichage)),
                    }).then_with(|| plat(&x.affichage).cmp(&plat(&y.affichage)))
                });
                v.extend(o.into_iter().map(|i| Rang { id: Id::Service(s[i].nom.clone()), n: Some(i), nom: s[i].affichage.clone() }));
            }
        }
        self.fige = !vraiment && self.liste_tenue() && !self.rangs.is_empty();
        if self.fige {
            let la = &self.par_cle;
            // Une application passée d'une partie à l'autre garde sa place jusqu'à ce que la souris s'en aille.
            v = fusionner(&self.rangs, v, |id| matches!(id, Id::Groupe(c) | Id::Proc(c) if !la.contains_key(c)));
        }
        self.rangs = v;
        let max = self.defile_max();
        let d = &mut self.defile[self.page as usize];
        *d = d.clamp(0.0, max);
        let (x, y) = self.souris;
        self.survole = self.sous(x, y);
    }
    pub fn compte_de(&mut self, n: usize) -> String {
        match &self.procs[n].sid {
            Some(s) => self.fiches.compte(&self.messager, s).to_string(),
            None => String::new(),
        }
    }
    /// Le nom d'un programme de démarrage, et son éditeur.
    pub fn nom_d_entree(&mut self, i: usize) -> (String, String) {
        let e = &self.entrees.as_ref().unwrap()[i];
        let court = |s: &str| s.rsplit_once('.').filter(|x| x.1.eq_ignore_ascii_case("lnk") || x.1.eq_ignore_ascii_case("url")).map_or(s.to_string(), |x| x.0.to_string());
        if let Some(f) = &e.fichier {
            let (f, court) = (Arc::new(f.clone()), court(&e.nom));
            return match self.fiches.de(&self.messager, &f, &None) {
                Some(x) => (if x.nom.is_empty() { court } else { x.nom.clone() }, x.editeur.clone()),
                None => (court, String::new()),
            };
        }
        if let Some(p) = &e.paquet {
            // « Editeur.Nom_8wekyb3d8bbwe »
            let nom = p.split('_').next().unwrap_or(p);
            return (nom.split_once('.').map_or(nom, |x| x.1).to_string(), nom.split_once('.').map_or("", |x| x.0).to_string());
        }
        (court(&e.nom), String::new())
    }

    // ----------------------------------------------------------------- Le choix ------
    pub fn rang_choisi(&self) -> Option<usize> {
        self.choix.as_ref().and_then(|c| self.rangs.iter().position(|r| r.id == *c))
    }
    /// Son application est repliée : c'est elle qui se voit.
    pub fn choisir(&mut self, id: Option<Id>) {
        let id = id.filter(|i| !matches!(i, Id::Section(_)));
        if let Some(Id::Service(n)) = &id {
            if self.description.0 != *n {
                self.description = (n.clone(), String::new());
                let (m, n) = (self.messager.clone(), n.clone());
                fil(move || {
                    let d = lire_description(&n);
                    m.dire(Nouvelle::Description(n, d));
                });
            }
        }
        self.choix = id;
        self.vise = None;
        self.tout();
    }
    pub fn vise_choisi(&mut self) -> Option<Vise> {
        let (membres, chef) = match self.choix.clone()? {
            Id::Groupe(c) => {
                let g = self.groupes.iter().find(|g| g.cle(&self.procs) == c)?;
                (g.membres.clone(), g.membres[0])
            }
            Id::Proc(c) => {
                let n = *self.par_cle.get(&c)?;
                (vec![n], n)
            }
            _ => return None,
        };
        let nom = self.nom_de(chef);
        let p = &self.procs;
        Some(Vise {
            cles: membres.iter().map(|m| (p[*m].cle, p[*m].nom.to_string())).collect(),
            nom,
            exe: p[chef].nom.to_string(),
            chemin: p[chef].chemin.clone(),
            fenetres: membres.iter().flat_map(|m| p[*m].fenetres.iter().map(|f| f.f)).collect(),
            figee: membres.iter().any(|m| p[*m].fige()),
            vital: p[chef].vital,
        })
    }
    /// Le fichier de ce qui est choisi, quelle que soit la page.
    pub fn fichier_choisi(&self) -> Option<PathBuf> {
        match self.choix.as_ref()? {
            Id::Groupe(c) | Id::Proc(c) => self.procs[*self.par_cle.get(c)?].chemin.as_ref().map(|p| p.to_path_buf()),
            Id::Entree(..) => self.entree_choisie().and_then(|e| e.fichier.clone()),
            _ => None,
        }
    }
    pub fn entree_choisie(&self) -> Option<&Entree> {
        let Some(Id::Entree(s, n)) = &self.choix else { return None };
        self.entrees.as_ref()?.iter().find(|e| e.source.mot() == *s && e.nom == *n)
    }
    pub fn service_choisi(&self) -> Option<&Service> {
        let Some(Id::Service(n)) = &self.choix else { return None };
        self.services.as_ref()?.iter().find(|s| s.nom == *n)
    }

    // ----------------------------------------------------------------- Questions ------
    pub fn questionner(&mut self, titre: String, texte: String, oui: &str, danger: bool, suite: Suite) {
        self.questions.push_back(Question { titre, texte, oui: oui.into(), danger, sur_oui: !danger, depuis: Instant::now(), suite });
        self.question_suivante();
    }
    pub fn question_suivante(&mut self) {
        if self.question.is_some() || self.panneau.is_some() || self.questions.is_empty() {
            return;
        }
        self.fermer_menu();
        self.question = self.questions.pop_front().map(|q| Question { depuis: Instant::now(), ..q });
        (self.enfonce, self.tenu, self.options, self.vise) = (None, None, false, None);
        self.tire = None;
        self.apres.push(Apres::FinirChamp(false));
        self.tout();
    }
    fn repondre(&mut self, oui: bool) {
        if let Some(q) = self.question.take() {
            if oui {
                self.suivre(q.suite);
            }
        } else if let Some(p) = self.panneau.take() {
            match p {
                Panneau::Affinite { cle, nom, masque, .. } if oui => {
                    let phrase = t("Ses cœurs sont choisis. Windows l'oublie quand il se ferme.").to_string();
                    self.sur_un_fil(nom, phrase, move || actions::donner_affinite(cle, masque));
                }
                Panneau::Executer { admin } if oui => {
                    // Rien d'écrit : le panneau reste.
                    self.panneau = Some(Panneau::Executer { admin });
                    self.apres.push(Apres::FinirChamp(true));
                    return;
                }
                _ => self.apres.push(Apres::FinirChamp(false)),
            }
        }
        self.tout();
        self.question_suivante();
    }
    fn sur_un_fil(&self, nom: String, phrase: String, f: impl FnOnce() -> actions::Fait + Send + 'static) {
        let m = self.messager.clone();
        fil(move || m.dire(Nouvelle::Fait(f(), nom, phrase)));
    }
    fn arreter(&self, v: Vise) {
        let m = self.messager.clone();
        fil(move || {
            let (n, r) = actions::arreter_ceux(&v.cles);
            m.dire(Nouvelle::Arretes(v.nom, n, r));
        });
    }
    fn suivre(&mut self, s: Suite) {
        let m = self.messager.clone();
        match s {
            Suite::Arreter(v) => self.arreter(v),
            Suite::Arbre(v) => drop(fil(move || {
                let (mut n, mut rates) = actions::arreter_ceux(&v.cles);
                // Ce qu'ils ont eu le temps de lancer pendant ce temps.
                let mut connus: Vec<Cle> = v.cles.iter().map(|c| c.0).collect();
                for _ in 0..3 {
                    let Some(r) = crate::releve::Releveur::nouveau(Default::default()).lire(false) else { break };
                    let neufs = actions::enfants_de(&r.procs, &connus);
                    if neufs.is_empty() {
                        break;
                    }
                    connus.extend(neufs.iter().map(|x| x.0));
                    let (k, r) = actions::arreter_ceux(&neufs);
                    n += k;
                    rates.extend(r);
                }
                m.dire(Nouvelle::Arretes(v.nom, n, rates));
            })),
            Suite::Barre(v) => {
                let attendu = Attendu { v: v.clone(), depuis: Instant::now() };
                self.attendus.push(attendu);
                fil(move || {
                    if let Some(p) = &v.chemin {
                        let _ = quitter_la_barre(p);
                    }
                });
            }
            Suite::MeFermer => self.apres.push(Apres::Fermer),
            Suite::Explorateur => {
                self.dire(t("L'Explorateur redémarre..."));
                self.sur_un_fil(t("Explorateur Windows").into(), t("L'Explorateur est revenu.").into(), actions::redemarrer_explorateur);
            }
            Suite::Priorite(c, nom, n) => self.sur_un_fil(nom, tf("Priorité : %1. Windows l'oublie quand il se ferme.", &[&t(actions::PRIORITES[n].1)]), move || actions::donner_priorite(c, n)),
            Suite::Elever => self.elever(),
            Suite::Service(n, o) => self.service(n, o),
            Suite::Remplacer(oui) => {
                fil(move || {
                    let Ok(exe) = std::env::current_exe() else { return };
                    let mots: Vec<String> = [if oui { "--installer" } else { "--retirer" }.to_string()].into_iter().chain(crate::chez_opti_monor()).collect();
                    let r = if cfg!(feature = "scenario") { noter_essai(&format!("droits : {}", mots[0])) } else { crate::droits::avec_les_droits(&exe, &mots, true).flatten() };
                    m.dire(Nouvelle::Remplace(r));
                });
            }
        }
    }
    fn elever(&mut self) {
        let (m, page) = (self.messager.clone(), self.page);
        self.garder();
        fil(move || {
            let Ok(exe) = std::env::current_exe() else { return };
            let mut mots: Vec<String> = vec!["--a-la-suite".into(), "--page".into(), page.mot().into()];
            mots.extend(crate::chez_opti_monor());
            let ok = if cfg!(feature = "scenario") { noter_essai("droits : relancer").is_some() } else { crate::droits::avec_les_droits(&exe, &mots, false).is_some() };
            m.dire(Nouvelle::Eleve(ok));
        });
    }
    fn demander_les_droits(&mut self, nom: &str) {
        self.questionner(t("Il faut les droits d'administrateur").into(), tf("Windows ne laisse pas toucher à « %1 » sans eux. Ce gestionnaire se ferme et s'ouvre de nouveau, en administrateur.", &[&nom]), t("Relancer en administrateur"), false, Suite::Elever);
    }

    // ----------------------------------------------------------------- Fin de tâche ------
    fn fin(&mut self, de_force: bool) {
        let Some(v) = self.vise_choisi() else {
            if self.choix.is_some() && self.page.processus() {
                self.dire(t("Ce programme est déjà fermé."));
            }
            return;
        };
        if v.vital {
            let s = Refus::Vital.dire(&v.nom);
            return self.dire(s);
        }
        let moi = v.cles.iter().any(|c| c.0.pid == std::process::id());
        // Tous ceux de la ligne, pas seulement le premier : « Fin de tâche » les emporte ensemble.
        let membres = v.cles.iter().filter_map(|c| self.par_cle.get(&c.0).map(|n| (&*self.procs[*n].nom, self.procs[*n].chemin.as_deref().map(PathBuf::as_path))));
        if let Some(pourquoi) = crate::vital::sensible_d_un(membres, moi) {
            let barre = v.exe.eq_ignore_ascii_case("barre.exe");
            let suite = if moi { Suite::MeFermer } else if barre && !de_force { Suite::Barre(v.clone()) } else { Suite::Arreter(v.clone()) };
            return self.questionner(tf("Arrêter « %1 » ?", &[&v.nom]), t(pourquoi).into(), if moi { t("Fermer") } else { t("Arrêter quand même") }, true, suite);
        }
        if de_force {
            return self.arreter(v);
        }
        if v.fenetres.is_empty() {
            return self.questionner(tf("Arrêter « %1 » ?", &[&v.nom]), if v.cles.len() > 1 { tf("Ce programme n'a pas de fenêtre à fermer : lui et ce qu'il a ouvert (%1 en tout) seront arrêtés de force. Ce qu'ils étaient en train de faire est perdu.", &[&v.cles.len()]) } else { t("Ce programme n'a pas de fenêtre à fermer : il sera arrêté de force. Ce qu'il était en train de faire est perdu.").into() }, t("Arrêter de force"), true, Suite::Arreter(v));
        }
        if v.figee {
            return self.questionner(tf("« %1 » ne répond plus", &[&v.nom]), t("Il ne peut pas se fermer lui-même. L'arrêter de force fait perdre ce qui n'est pas enregistré.").into(), t("Arrêter de force"), true, Suite::Arreter(v));
        }
        let m = self.messager.clone();
        let nom = v.nom.clone();
        fil(move || {
            let r = actions::fermer(&v.cles, &v.fenetres);
            m.dire(Nouvelle::Demande(v, r));
        });
        self.dire(tf("« %1 » se ferme...", &[&nom]));
    }
    fn fin_de_l_arbre(&mut self) {
        let Some(v) = self.vise_choisi() else { return };
        if v.vital {
            let s = Refus::Vital.dire(&v.nom);
            return self.dire(s);
        }
        let racine = v.cles[0].0;
        let mut tous = actions::arbre(&self.procs, racine);
        // Le groupe en entier, même un membre dont le père est déjà parti.
        for c in &v.cles {
            if let Some(n) = self.par_cle.get(&c.0) {
                if !tous.contains(n) {
                    tous.push(*n);
                }
            }
        }
        let moi = tous.iter().any(|n| self.procs[*n].cle.pid == std::process::id());
        let garde = actions::epargnes(&self.procs, std::process::id());
        tous.retain(|n| !self.procs[*n].vital && !garde.contains(n));
        let mut noms: Vec<String> = vec![];
        for n in &tous {
            let s = self.nom_de(*n);
            if !noms.contains(&s) {
                noms.push(s);
            }
        }
        let montres = noms.len().min(6);
        let mut texte = tf("%1 programmes seront arrêtés de force : %2.", &[&tous.len(), &noms[..montres].join(", ")]);
        if tous.len() == 1 {
            texte = t("Il n'a rien lancé d'autre : lui seul sera arrêté de force.").into();
        } else if noms.len() > montres {
            texte = tf("%1 programmes seront arrêtés de force : %2, et d'autres.", &[&tous.len(), &noms[..montres].join(", ")]);
        }
        texte += " ";
        texte += t("Ce qui n'est pas enregistré est perdu.");
        if let Some(s) = tous.iter().find_map(|n| crate::vital::sensible(&self.procs[*n].nom, self.procs[*n].chemin.as_deref().map(PathBuf::as_path), false)) {
            texte += "\n\n";
            texte += t(s);
        }
        if moi {
            texte += "\n\n";
            texte += t("Ce gestionnaire en fait partie : lui reste ouvert.");
        }
        let v = Vise { cles: tous.iter().map(|n| (self.procs[*n].cle, self.procs[*n].nom.to_string())).collect(), ..v };
        self.questionner(tf("Arrêter « %1 » et tout ce qu'il a lancé ?", &[&v.nom]), texte, t("Tout arrêter"), true, Suite::Arbre(v));
    }

    // ------------------------------------------------------------- Démarrage, services ------
    fn basculer(&mut self, id: Id) {
        let Id::Entree(s, nom) = id.clone() else { return };
        let Some(e) = self.entrees.as_ref().and_then(|v| v.iter().find(|e| e.source.mot() == s && e.nom == nom)) else { return };
        if e.verrou {
            return self.dire(t("Ce réglage est décidé par une organisation : Windows ne laisse pas le changer ici."));
        }
        let (source, actif) = (e.source, !e.actif);
        if !self.en_route.insert(id.clone()) {
            return;
        }
        let (m, admin) = (self.messager.clone(), self.admin);
        fil(move || {
            let r = regler_entree(source, &nom, actif, admin);
            m.dire(Nouvelle::Entree(id, actif, r));
        });
        self.tout();
    }
    fn service(&mut self, nom: String, o: Ordre) {
        if !self.en_route.insert(Id::Service(nom.clone())) {
            return;
        }
        let (m, admin) = (self.messager.clone(), self.admin);
        fil(move || {
            let r = regler_service(&nom, o, admin);
            m.dire(Nouvelle::Service(nom, o, r));
        });
        self.tout();
    }
    fn demander_service(&mut self, o: Ordre) {
        let Some(s) = self.service_choisi().cloned() else { return };
        if s.vital() && o != Ordre::Demarrer {
            return self.dire(Rate::Vital.dire());
        }
        if !(if o == Ordre::Demarrer { s.demarrable() } else { s.peut_arreter() }) {
            return self.dire(match (o, s.etat, s.depart) {
                (Ordre::Demarrer, Etat::Arrete, _) => Rate::Desactive.dire(),
                (Ordre::Demarrer, ..) => t("Ce service tourne déjà.").into(),
                (_, Etat::Arrete, _) => t("Ce service est déjà arrêté.").into(),
                _ => Rate::RefuseArret.dire(),
            });
        }
        if o == Ordre::Demarrer {
            return self.service(s.nom, o);
        }
        let m = self.messager.clone();
        fil(move || {
            let d = services::dependants(&s.nom);
            m.dire(Nouvelle::AvantArret(s.nom, o, d));
        });
    }

    // ----------------------------------------------------------------- Les gestes ------
    pub fn faire(&mut self, g: Geste) {
        match g {
            Geste::Rien | Geste::Defiler => {}
            Geste::Reduire => self.apres.push(Apres::Reduire),
            Geste::Agrandir => self.apres.push(Apres::Agrandir),
            Geste::Fermer => self.apres.push(Apres::Fermer),
            Geste::Page(p) => self.aller(p),
            Geste::Chercher if self.page != Page::Performances => self.apres.push(Apres::Editer(QuelChamp::Recherche)),
            Geste::Chercher => {}
            Geste::Ecrire => self.apres.push(Apres::Editer(QuelChamp::Tache)),
            Geste::EffacerRecherche => {
                self.apres.push(Apres::FinirChamp(false));
                self.cherche.clear();
                self.ranger(true);
                self.montrer_choix();
            }
            Geste::Options => {
                self.options = !self.options;
                if self.options {
                    let m = self.messager.clone();
                    fil(move || m.dire(place(false)));
                }
            }
            Geste::Plus | Geste::Largeur(_) => {}
            Geste::Montrer(n) => self.montrer_colonne(n),
            Geste::ColonnesDepart => {
                self.reglages.colonnes[self.page as usize] = vec![];
                self.garder();
                self.tout();
            }
            Geste::Trier(c) => {
                let n = self.page as usize;
                let (avant, inverse) = self.reglages.tris[n];
                // Un nombre : le plus grand d'abord. Un mot : de A à Z.
                let grand = matches!((self.page, c), (Page::Programmes, 1..) | (Page::Details, 3..=5) | (Page::Services, 4));
                self.reglages.tris[n] = (c, if avant == c { !inverse } else { grand });
                self.garder();
                self.defile[n] = 0.0;
                self.ranger(true);
            }
            Geste::Relire => {
                self.consignes.sonner();
                self.relire_page();
                (self.frappe, self.souris) = (None, (-1.0, -1.0));
                self.ranger(true);
            }
            Geste::Executer => {
                self.fermer_menu();
                self.options = false;
                self.panneau = Some(Panneau::Executer { admin: self.admin });
                self.apres.push(Apres::Editer(QuelChamp::Tache));
            }
            Geste::Fin => self.fin(false),
            Geste::FinDeForce => self.fin(true),
            Geste::FinArbre => self.fin_de_l_arbre(),
            Geste::Devant(f) => self.apres.push(Apres::Montrer(f)),
            Geste::Explorateur => {
                if actions::barre_a_nous() {
                    return self.dire(t("La barre d'Opti Monor tient la place de celle de Windows : ferme-la d'abord, et l'Explorateur reviendra."));
                }
                self.questionner(t("Redémarrer l'Explorateur ?").into(), t("Le bureau et la barre des tâches disparaissent quelques secondes, puis reviennent. Tes dossiers ouverts se ferment, et une copie de fichiers en cours s'arrête.").into(), t("Redémarrer"), false, Suite::Explorateur);
            }
            Geste::Elever => {
                if self.admin {
                    self.dire(t("Ce gestionnaire a déjà les droits d'administrateur."));
                } else {
                    self.elever();
                }
            }
            Geste::CeluiDeWindows => {
                let m = self.messager.clone();
                fil(move || m.dire(Nouvelle::CeluiDeWindows(if cfg!(feature = "scenario") { noter_essai("celui de Windows").is_some() } else { remplacer::celui_de_windows(&[]) })));
            }
            Geste::Aide(q) => {
                let sur = match q {
                    Quoi::Chercher => match &self.choix {
                        Some(Id::Groupe(c) | Id::Proc(c)) => self.par_cle.get(c).map(|n| self.procs[*n].nom.to_string()),
                        Some(Id::Entree(..)) => self.entree_choisie().map(|e| e.fichier.as_ref().and_then(|f| f.file_name()).map_or(e.nom.clone(), |f| f.to_string_lossy().into_owned())),
                        Some(Id::Service(n)) => Some(format!("{n} service Windows")),
                        _ => None,
                    },
                    _ => self.fichier_choisi().map(|p| p.display().to_string()),
                };
                match sur {
                    Some(s) => self.aide(q, s),
                    None => self.dire(t("Windows ne dit pas où est ce programme.")),
                }
            }
            Geste::Copier(c) => {
                let procs = match &self.choix {
                    Some(Id::Groupe(c) | Id::Proc(c)) => self.par_cle.get(c).copied(),
                    _ => None,
                };
                let rang = self.rang_choisi();
                let s = match c {
                    Copie::Nom => rang.map(|r| self.rangs[r].nom.clone()),
                    Copie::Chemin => self.fichier_choisi().map(|p| p.display().to_string()),
                    Copie::Numero => procs.map(|n| self.procs[n].cle.pid.to_string()),
                    Copie::Commande => procs.and_then(|n| self.procs[n].ligne.as_ref().map(|l| l.to_string())).or_else(|| self.entree_choisie().map(|e| e.commande.clone())),
                }.filter(|s| !s.is_empty());
                match s {
                    Some(s) => self.apres.push(Apres::Copier(s)),
                    None => self.dire(t("Windows ne le dit pas pour ce programme.")),
                }
            }
            Geste::Priorite(n) => {
                let Some(v) = self.vise_choisi() else { return };
                let (c, nom) = (v.cles[0].0, v.nom);
                if n == 0 {
                    return self.questionner(tf("« %1 » en temps réel ?", &[&nom]), t("Il passerait avant tout le reste, même la souris et le son : s'il travaille sans s'arrêter, le PC se bloque.").into(), t("Mettre en temps réel"), true, Suite::Priorite(c, nom, n));
                }
                self.suivre(Suite::Priorite(c, nom, n));
            }
            Geste::Affinite => {
                let Some(v) = self.vise_choisi() else { return };
                match lire_coeurs(v.cles[0].0) {
                    Ok((masque, systeme)) => {
                        self.fermer_menu();
                        self.panneau = Some(Panneau::Affinite { cle: v.cles[0].0, nom: v.nom, masque, systeme });
                        self.vise = None;
                    }
                    Err(r) => self.refuse(&v.nom, r),
                }
            }
            Geste::Coeur(n) => {
                if let Some(Panneau::Affinite { masque, .. }) = &mut self.panneau {
                    let neuf = *masque ^ 1 << n;
                    // Il lui en faut au moins un.
                    if neuf != 0 {
                        *masque = neuf;
                    }
                }
            }
            Geste::TousLesCoeurs => {
                if let Some(Panneau::Affinite { masque, systeme, .. }) = &mut self.panneau {
                    *masque = *systeme;
                }
            }
            Geste::Administrateur => {
                if let Some(Panneau::Executer { admin }) = &mut self.panneau {
                    *admin = !*admin || self.admin;
                }
            }
            Geste::VoirDetails => {
                if let Some(Id::Service(_)) = &self.choix {
                    let pid = self.service_choisi().map(|s| s.pid).unwrap_or(0);
                    let c = self.procs.iter().find(|p| p.cle.pid == pid && pid != 0).map(|p| Id::Proc(p.cle));
                    self.aller(Page::Details);
                    self.choix = c;
                } else {
                    self.aller(Page::Details);
                }
                self.cherche.clear();
                self.ranger(true);
                self.montrer_choix();
            }
            Geste::Deplier(c) => {
                if !self.deplies.remove(&c) {
                    self.deplies.insert(c);
                }
                self.ranger(false);
            }
            Geste::Interrupteur(id) => self.basculer(id),
            Geste::Service(o) => self.demander_service(o),
            Geste::Volet(v) => self.volet = v,
            Geste::Theme(n) => {
                self.reglages.theme = n.min(THEMES.len() - 1);
                self.teintes = Teintes::nouvelles(&THEMES[self.reglages.theme]);
                self.garder();
                self.apres.push(Apres::Habiller);
            }
            Geste::ToujoursDevant => {
                self.reglages.devant = !self.reglages.devant;
                self.devant_un_jeu = false;
                self.garder();
                self.apres.push(Apres::AuDessus);
            }
            Geste::Rythme(ms) => {
                self.reglages.rythme = ms;
                self.garder();
                self.consignes.rythme.store(ms, Ordering::Relaxed);
                self.consignes.sonner();
                // Les anciens points n'étaient pas au même rythme.
                self.histoires.clear();
            }
            Geste::Remplacer => match self.place.clone() {
                remplacer::Etat::Autre(p) => self.dire(tf("Un autre programme tient déjà cette place (%1) : son réglage n'est pas touché.", &[&p])),
                // Déjà administrateur, Windows copierait dans « Program Files » sans rien demander.
                ref e if copie_refusee(e, self.place_vieille, crate::droits::eleve_a_part()) => self.dire(t("Ce gestionnaire a les droits d'administrateur : Windows ne te demanderait rien. Rouvre-le sans eux, puis recommence.")),
                remplacer::Etat::Nous if self.place_vieille => self.questionner(t("Mettre à jour ?").into(), t("Opti Monor a une version plus récente de ce gestionnaire. Elle sera copiée à la place de celle que Ctrl + Maj + Échap ouvre. Windows demande ton accord.").into(), t("Mettre à jour"), false, Suite::Remplacer(true)),
                remplacer::Etat::Nous => self.questionner(t("Rendre la place à Windows ?").into(), t("Ctrl + Maj + Échap ouvrira de nouveau le Gestionnaire des tâches de Windows. Windows demande ton accord.").into(), t("Rendre la place"), false, Suite::Remplacer(false)),
                _ => self.questionner(t("Remplacer celui de Windows ?").into(), t("Ctrl + Maj + Échap et Ctrl + Alt + Suppr ouvriront ce gestionnaire. Celui de Windows n'est pas modifié : il reste dans le menu, et s'ouvre tout seul si celui-ci ne démarre pas. Une copie est rangée dans « Program Files ». Windows demande ton accord.").into(), t("Remplacer"), false, Suite::Remplacer(true)),
            },
            Geste::Reponse(oui) => self.repondre(oui),
        }
        self.tout();
    }
    fn aide(&mut self, q: Quoi, sur: String) {
        let m = self.messager.clone();
        fil(move || {
            let c = aide::demander(q, &sur);
            m.dire(Nouvelle::Aide(q, sur, c));
        });
    }
    fn refuse(&mut self, nom: &str, r: Refus) {
        if r == Refus::Droits && !self.admin {
            self.demander_les_droits(nom);
        } else {
            let s = r.dire(nom);
            self.dire(s);
        }
    }
    /// Un champ se ferme, et ce qui y est écrit compte.
    pub fn champ_valide(&mut self, q: QuelChamp, s: &str) {
        match q {
            QuelChamp::Recherche => {
                self.chercher(s);
                // Entrée : la première réponse est choisie, les flèches continuent.
                if self.rang_choisi().is_none() {
                    let id = self.rangs.iter().map(|r| r.id.clone()).find(|i| !matches!(i, Id::Section(_)));
                    self.choisir(id);
                }
            }
            QuelChamp::Tache => {
                let s = s.trim();
                if let Some(Panneau::Executer { admin }) = self.panneau {
                    if s.is_empty() {
                        self.apres.push(Apres::Editer(QuelChamp::Tache));
                        return;
                    }
                    self.panneau = None;
                    // Déjà administrateur : la case décochée rend au programme les droits ordinaires.
                    self.aide(if admin { Quoi::ExecuterAdmin } else { Quoi::Executer }, s.into());
                    self.question_suivante();
                }
            }
        }
    }
    pub fn chercher(&mut self, s: &str) {
        if self.cherche != s {
            self.cherche = s.into();
            self.defile[self.page as usize] = 0.0;
            self.ranger(true);
            self.tout();
        }
    }

    // ---------------------------------------------------------------- Les nouvelles ------
    fn retenir(&mut self, cle: String, v: [f32; 2]) {
        let h = self.histoires.entry(cle).or_default();
        if h.len() >= POINTS {
            h.pop_front();
        }
        h.push_back(v);
    }
    pub fn recevoir(&mut self, x: Nouvelle) {
        match x {
            Nouvelle::Releve(r) => self.releve(*r),
            Nouvelle::Fiche(q, l) => {
                self.fiches.arrivee(q, l);
                self.minuteur(T_RANGER, 60);
            }
            Nouvelle::Compte(s, n) => {
                self.fiches.compte_arrive(s, n);
                self.minuteur(T_RANGER, 60);
            }
            Nouvelle::Entrees(v) => {
                self.entrees = Some(v);
                self.ranger(true);
                self.tout();
            }
            Nouvelle::Services(v) => {
                self.services = Some(v);
                self.ranger(true);
                self.tout();
            }
            Nouvelle::Description(n, d) => {
                if self.description.0 == n {
                    self.description.1 = d.split_whitespace().collect::<Vec<_>>().join(" ");
                    self.tout();
                }
            }
            Nouvelle::Demande(v, r) => match r {
                Ok(n) if n > 0 => {
                    self.attendus.push(Attendu { v, depuis: Instant::now() });
                    self.consignes.sonner();
                }
                Ok(_) | Err(Refus::Parti) => {
                    let s = Refus::Parti.dire(&v.nom);
                    self.dire(s);
                }
                Err(e) => self.refuse(&v.nom, e),
            },
            Nouvelle::Arretes(nom, n, rates) => {
                self.consignes.sonner();
                if let Some((qui, r)) = rates.iter().find(|r| r.1 == Refus::Droits).or(rates.first()) {
                    let (qui, r) = (if rates.len() == 1 { nom.clone() } else { qui.clone() }, r.clone());
                    return self.refuse(&qui, r);
                }
                let s = match n {
                    0 => Refus::Parti.dire(&nom),
                    1 => tf("« %1 » est arrêté.", &[&nom]),
                    n => tf("« %1 » est arrêté, et tout ce qui allait avec (%2 en tout).", &[&nom, &n]),
                };
                self.dire(s);
            }
            Nouvelle::Fait(r, nom, phrase) => match r {
                Ok(()) => self.dire(phrase),
                Err(e) => self.refuse(&nom, e),
            },
            Nouvelle::Aide(q, sur, c) => match (q, c) {
                (_, 0) | (_, 1223) => {} // 1223 : la personne a dit non à Windows
                (Quoi::Executer | Quoi::ExecuterAdmin, 2 | 3) => self.dire(tf("Windows ne trouve pas « %1 ».", &[&sur])),
                (Quoi::Executer, 740) => self.dire(t("Ce programme veut les droits d'administrateur : coche la case.")),
                _ => self.dire(tf("Windows n'a pas pu l'ouvrir (erreur %1).", &[&c])),
            },
            Nouvelle::Entree(id, actif, r) => {
                self.en_route.remove(&id);
                match r {
                    Ok(()) => {
                        if let (Id::Entree(s, n), Some(v)) = (&id, &mut self.entrees) {
                            v.iter_mut().filter(|e| e.source.mot() == *s && e.nom == *n).for_each(|e| e.actif = actif);
                        }
                        self.dire(if actif { t("Il s'ouvrira avec Windows.") } else { t("Il ne s'ouvrira plus avec Windows. Rien n'est supprimé.") });
                    }
                    Err(Some(s)) => self.dire(s),
                    Err(None) => self.dire(t("Rien n'a changé : Windows n'a pas eu ton accord.")),
                }
                self.relire_page();
            }
            Nouvelle::Service(n, o, r) => {
                self.en_route.remove(&Id::Service(n.clone()));
                let nom = self.services.as_ref().and_then(|v| v.iter().find(|s| s.nom == n)).map_or(n, |s| s.affichage.clone());
                let s = match (&r, o) {
                    (Ok(()), Ordre::Arreter) => tf("« %1 » est arrêté.", &[&nom]),
                    (Ok(()), Ordre::Demarrer) => tf("« %1 » est démarré.", &[&nom]),
                    (Ok(()), Ordre::Redemarrer) => tf("« %1 » a redémarré.", &[&nom]),
                    (Err(e), _) => e.dire(),
                };
                self.dire(s);
                self.relire_page();
            }
            Nouvelle::AvantArret(n, o, d) => {
                if d.as_ref().is_some_and(Vec::is_empty) {
                    return self.service(n, o);
                }
                let nom = self.services.as_ref().and_then(|v| v.iter().find(|s| s.nom == n)).map_or(n.clone(), |s| s.affichage.clone());
                let texte = match d {
                    Some(d) => tf("D'autres services en ont besoin et s'arrêtent avec lui (%1) : %2.", &[&d.len(), &d.iter().take(6).cloned().collect::<Vec<_>>().join(", ")]),
                    None => t("Windows ne dit pas quels autres services en ont besoin. S'il y en a, ils s'arrêtent avec lui.").into(),
                };
                self.questionner(tf("Arrêter « %1 » ?", &[&nom]), texte, if o == Ordre::Arreter { t("Arrêter") } else { t("Redémarrer") }, true, Suite::Service(n, o));
            }
            Nouvelle::Place(e, vieux, dire) => {
                (self.place, self.place_vieille) = (e, vieux);
                if dire {
                    let s = if self.place == remplacer::Etat::Nous { t("C'est fait : Ctrl + Maj + Échap ouvre ce gestionnaire.") } else { t("C'est fait : Ctrl + Maj + Échap ouvre celui de Windows.") };
                    self.dire(s);
                }
                self.tout();
            }
            Nouvelle::Remplace(r) => {
                let m = self.messager.clone();
                match r {
                    Some(0) => drop(fil(move || m.dire(place(true)))),
                    None => self.dire(t("Rien n'a changé : Windows n'a pas eu ton accord.")),
                    Some(c) => {
                        self.dire(t(remplacer::phrase(c)));
                        fil(move || m.dire(place(false)));
                    }
                }
            }
            Nouvelle::Eleve(ok) => {
                if ok {
                    self.apres.push(Apres::Fermer);
                } else {
                    self.dire(t("Rien n'a changé : Windows n'a pas eu ton accord."));
                }
            }
            Nouvelle::CeluiDeWindows(ok) => {
                if !ok {
                    self.dire(t("Celui de Windows ne s'est pas ouvert."));
                }
            }
        }
    }
    fn releve(&mut self, r: Releve) {
        self.releves += 1;
        self.procs = r.procs;
        self.par_cle = self.procs.iter().enumerate().map(|(i, p)| (p.cle, i)).collect();
        self.perf = r.perf;
        self.groupes = grouper(&self.procs);
        self.deplies.retain(|c| self.par_cle.contains_key(c));
        if !r.premier {
            let p = self.perf.clone();
            self.retenir("cpu".into(), [p.cpu, 0.0]);
            for (i, c) in p.coeurs.iter().enumerate() {
                self.retenir(format!("coeur{i}"), [*c, 0.0]);
            }
            self.retenir("memoire".into(), [p.pris as f32 / p.total.max(1) as f32 * 100.0, 0.0]);
            for d in &p.disques {
                self.retenir(format!("disque{}", d.numero), [d.usage, 0.0]);
                self.retenir(format!("debit{}", d.numero), [d.lu as f32, d.ecrit as f32]);
            }
            for x in &p.reseaux {
                self.retenir(format!("reseau{}", x.id), [x.recu as f32, x.envoye as f32]);
            }
            for x in &p.cartes {
                self.retenir(format!("carte{}", x.luid), [x.usage, 0.0]);
                self.retenir(format!("video{}", x.luid), [x.memoire as f32 / x.total.max(1) as f32 * 100.0, 0.0]);
            }
        }
        let (procs, par) = (&self.procs, &self.par_cle);
        self.fiches.garder(|q| procs.iter().any(|p| p.chemin.as_ref() == Some(&q.0)));
        // Ceux à qui la fermeture a été demandée.
        let (partis, restent): (Vec<Attendu>, Vec<Attendu>) = std::mem::take(&mut self.attendus).into_iter().partition(|a| !par.contains_key(&a.v.cles[0].0));
        self.attendus = restent;
        for a in partis {
            self.dire(tf("« %1 » est fermé.", &[&a.v.nom]));
        }
        if let Some(i) = self.attendus.iter().position(|a| a.depuis.elapsed() > POLITESSE) {
            let v = self.attendus.remove(i).v;
            let cles: Vec<(Cle, String)> = v.cles.iter().filter(|c| self.par_cle.contains_key(&c.0)).cloned().collect();
            let fenetre = cles.iter().any(|c| !self.procs[self.par_cle[&c.0]].fenetres.is_empty());
            let texte = if fenetre { t("Il pose peut-être une question, ou il enregistre encore : regarde sa fenêtre. L'arrêter de force fait perdre ce qui n'est pas enregistré.") } else { t("Sa fenêtre est fermée, mais le programme tourne encore. L'arrêter de force fait perdre ce qui n'est pas enregistré.") };
            self.questionner(tf("« %1 » est toujours ouvert", &[&v.nom]), texte.into(), t("Arrêter de force"), true, Suite::Arreter(Vise { cles, ..v }));
        }
        if self.releves == 4 {
            let m = self.messager.clone();
            fil(move || m.dire(place(false)));
        }
        if self.page == Page::Services && self.releves.is_multiple_of(5) {
            self.relire_page();
        }
        if self.page.processus() {
            self.ranger(false);
        }
        if self.page.processus() || self.page == Page::Performances {
            self.tout();
        }
    }

    // ----------------------------------------------------------------- Le clavier ------
    pub fn clavier(&mut self, v: VIRTUAL_KEY, (ctrl, maj, alt): (bool, bool, bool)) -> bool {
        let lettre = |c: char| v.0 == c as u16;
        self.bulle_aide = None;
        if let Some(q) = &mut self.question {
            let (sur_oui, prete) = (q.sur_oui, q.prete());
            match v {
                VK_TAB | VK_LEFT | VK_RIGHT if prete => q.sur_oui = !sur_oui,
                VK_RETURN if prete => self.repondre(sur_oui),
                VK_ESCAPE if prete => self.repondre(false),
                _ => {}
            }
            self.tout();
            return true;
        }
        if self.menu.is_some() {
            self.menu_touche(v);
            return true;
        }
        if self.panneau.is_some() {
            match v {
                VK_ESCAPE => self.repondre(false),
                VK_TAB => self.suivant(maj),
                VK_LEFT | VK_UP => self.suivant(true),
                VK_RIGHT | VK_DOWN => self.suivant(false),
                VK_SPACE | VK_RETURN => match self.vise.clone() {
                    Some(g) if v == VK_SPACE || matches!(g, Geste::Reponse(_)) => self.faire(g),
                    _ if v == VK_RETURN => self.repondre(true),
                    _ => {}
                },
                _ => return false,
            }
            return true;
        }
        if alt {
            match v {
                VK_RETURN => self.faire(Geste::Aide(Quoi::Proprietes)),
                _ => return false,
            }
            return true;
        }
        if ctrl {
            let n = PAGES.len();
            let ici = self.page as usize;
            match v {
                VK_TAB => self.aller(PAGES[if maj { (ici + n - 1) % n } else { (ici + 1) % n }]),
                VK_NEXT => self.aller(PAGES[(ici + 1) % n]),
                VK_PRIOR => self.aller(PAGES[(ici + n - 1) % n]),
                VK_INSERT => self.faire(Geste::Copier(Copie::Nom)),
                _ if (0x31..=0x35).contains(&v.0) => self.aller(PAGES[v.0 as usize - 0x31]),
                _ if lettre('F') => self.faire(Geste::Chercher),
                _ if lettre('N') => self.faire(Geste::Executer),
                _ if lettre('R') => self.faire(Geste::Relire),
                _ if lettre('C') => self.faire(Geste::Copier(if maj { Copie::Chemin } else { Copie::Nom })),
                _ if lettre('W') => self.faire(Geste::Fermer),
                _ => return false,
            }
            return true;
        }
        match v {
            VK_TAB => self.suivant(maj),
            VK_ESCAPE => {
                // Une chose à la fois, de la plus récente à la plus ancienne ; puis la fenêtre reste.
                if self.options {
                    self.options = false;
                } else if self.vise.take().is_some() {
                } else if !self.cherche.is_empty() {
                    self.faire(Geste::EffacerRecherche);
                } else if self.bulle.take().is_none() {
                    self.choisir(None);
                }
            }
            VK_F5 => self.faire(Geste::Relire),
            VK_F3 => self.faire(Geste::Chercher),
            VK_RETURN | VK_SPACE if self.vise.is_some() => {
                if let Some(g) = self.vise.clone() {
                    self.faire(g);
                }
            }
            VK_DELETE if self.page.processus() => self.faire(if maj { Geste::FinDeForce } else { Geste::Fin }),
            _ if self.page == Page::Performances => {
                let v2 = self.volets();
                let i = v2.iter().position(|x| x.cle == self.volet).unwrap_or(0);
                match v {
                    VK_DOWN => self.volet = v2[(i + 1).min(v2.len() - 1)].cle.clone(),
                    VK_UP => self.volet = v2[i.saturating_sub(1)].cle.clone(),
                    VK_HOME => self.volet = v2[0].cle.clone(),
                    VK_END => self.volet = v2[v2.len() - 1].cle.clone(),
                    _ => return false,
                }
            }
            VK_UP => self.bouger(-1),
            VK_DOWN => self.bouger(1),
            VK_PRIOR | VK_NEXT => {
                let n = (self.zone_liste().h / crate::pages::LIGNE) as i64 - 1;
                self.bouger(if v == VK_NEXT { n.max(1) } else { -n.max(1) });
            }
            VK_HOME => self.bouger(i64::MIN / 2),
            VK_END => self.bouger(i64::MAX / 2),
            VK_LEFT | VK_RIGHT if self.page == Page::Programmes => {
                self.frappe = Some(Instant::now());
                match self.choix.clone() {
                    Some(Id::Groupe(c)) => {
                        let plusieurs = self.groupes.iter().any(|g| g.cle(&self.procs) == c && g.membres.len() > 1);
                        if plusieurs && self.deplies.contains(&c) != (v == VK_RIGHT) {
                            self.faire(Geste::Deplier(c));
                        }
                    }
                    // Depuis un membre, la gauche remonte à son application.
                    Some(Id::Proc(c)) if v == VK_LEFT => {
                        if let Some(g) = self.par_cle.get(&c).and_then(|n| self.groupes.iter().find(|g| g.membres.contains(n))) {
                            let id = Id::Groupe(g.cle(&self.procs));
                            self.choisir(Some(id));
                            self.montrer_choix();
                        }
                    }
                    _ => {}
                }
            }
            VK_RETURN | VK_SPACE => self.ouvrir_choisi(),
            _ => return false,
        }
        self.tout();
        true
    }
    /// Entrée, ou un double-clic.
    pub fn ouvrir_choisi(&mut self) {
        match self.choix.clone() {
            Some(Id::Groupe(c)) if self.groupes.iter().any(|g| g.cle(&self.procs) == c && g.membres.len() > 1) => self.faire(Geste::Deplier(c)),
            Some(id @ Id::Entree(..)) => self.faire(Geste::Interrupteur(id)),
            Some(Id::Groupe(c) | Id::Proc(c)) => {
                if let Some(f) = self.par_cle.get(&c).and_then(|n| self.procs[*n].fenetres.first()) {
                    self.apres.push(Apres::Montrer(f.f));
                }
            }
            _ => {}
        }
    }
    fn bouger(&mut self, d: i64) {
        self.vise = None;
        self.frappe = Some(Instant::now());
        let utiles: Vec<usize> = (0..self.rangs.len()).filter(|i| !matches!(self.rangs[*i].id, Id::Section(_))).collect();
        if utiles.is_empty() {
            return;
        }
        let ici = self.rang_choisi().and_then(|r| utiles.iter().position(|u| *u == r));
        let neuf = match ici {
            Some(i) => (i as i64 + d).clamp(0, utiles.len() as i64 - 1) as usize,
            None if d == -1 || d > 1 << 40 => utiles.len() - 1,
            None => 0,
        };
        let id = self.rangs[utiles[neuf]].id.clone();
        self.choisir(Some(id));
        self.montrer_choix();
    }
    /// Tab : d'un bouton à l'autre, puis retour à la liste.
    fn suivant(&mut self, arriere: bool) {
        let v: Vec<Geste> = self.zones.iter().map(|z| z.geste.clone()).filter(|g| !matches!(g, Geste::Rien | Geste::Defiler | Geste::Reduire | Geste::Agrandir | Geste::Fermer | Geste::Deplier(_) | Geste::Interrupteur(_)) && (self.panneau.is_none() || matches!(g, Geste::Coeur(_) | Geste::TousLesCoeurs | Geste::Administrateur | Geste::Ecrire | Geste::Reponse(_)))).collect();
        let ici = self.vise.as_ref().and_then(|g| v.iter().position(|x| x == g));
        self.vise = match (ici, arriere) {
            (None, false) => v.first(),
            (None, true) => v.last(),
            (Some(i), false) => v.get(i + 1),
            (Some(i), true) => i.checked_sub(1).and_then(|i| v.get(i)),
        }.cloned();
        self.tout();
    }
    /// Une lettre tapée sur la liste ouvre la recherche avec elle.
    pub fn frapper(&mut self, s: &str) {
        if self.menu.is_some() {
            return self.menu_lettre(s);
        }
        if self.question.is_none() && self.panneau.is_none() && self.page != Page::Performances && !s.trim().is_empty() {
            self.cherche.push_str(s);
            self.apres.push(Apres::Editer(QuelChamp::Recherche));
            self.ranger(true);
            self.tout();
        }
    }

    // ------------------------------------------------------------------- Le menu ------
    pub fn menu_du_choix(&mut self) -> Vec<Ligne> {
        let n = Ligne::nouvelle;
        let trait_ = Ligne::trait_;
        let fichier = self.fichier_choisi().is_some();
        let copier = |v: Vec<Ligne>| n(t("Copier"), "", '\u{E8C8}', Geste::Rien).avec(v);
        let fin = |fichier: bool| vec![
            n(t("Ouvrir l'emplacement"), "", '\u{E838}', Geste::Aide(Quoi::Emplacement)).si(fichier),
            n(t("Chercher en ligne"), "", '\u{E774}', Geste::Aide(Quoi::Chercher)),
        ];
        let proprietes = |fichier: bool| n(t("Propriétés"), t("Alt+Entrée"), '\u{E946}', Geste::Aide(Quoi::Proprietes)).si(fichier);
        match self.choix.clone() {
            Some(Id::Groupe(_) | Id::Proc(_)) => {
                let Some(v) = self.vise_choisi() else { return vec![] };
                let c = v.cles[0].0;
                let explorateur = v.exe.eq_ignore_ascii_case("explorer.exe");
                let priorite = actions::priorite(c);
                let mut m = vec![];
                if let Some(f) = v.fenetres.first() {
                    m.push(n(t("Passer sur sa fenêtre"), "", '\u{E8A7}', Geste::Devant(*f)));
                }
                if let Some(Id::Groupe(c)) = &self.choix {
                    if v.cles.len() > 1 {
                        let ouvert = self.deplies.contains(c);
                        m.push(n(if ouvert { t("Replier") } else { t("Montrer ce qu'il a ouvert") }, if ouvert { t("Gauche") } else { t("Droite") }, if ouvert { '\u{E70E}' } else { '\u{E70D}' }, Geste::Deplier(*c)));
                    }
                }
                m.push(trait_());
                m.push(n(t("Fin de tâche"), t("Suppr"), '\u{E711}', Geste::Fin).si(!v.vital));
                m.push(n(t("Arrêter de force"), t("Maj+Suppr"), '\u{E7BA}', Geste::FinDeForce).si(!v.vital));
                m.push(n(t("Arrêter avec tout ce qu'il a lancé"), "", '\u{EA39}', Geste::FinArbre).si(!v.vital));
                if explorateur {
                    m.push(n(t("Redémarrer l'Explorateur"), "", '\u{E72C}', Geste::Explorateur));
                }
                m.push(trait_());
                m.push(n(t("Priorité"), "", '\u{E9D9}', Geste::Rien).avec(actions::PRIORITES.iter().enumerate().map(|(i, p)| n(t(p.1), "", '\0', Geste::Priorite(i)).coche(priorite == Some(i))).collect()).si(!v.vital));
                m.push(n(t("Choisir ses cœurs..."), "", '\u{E950}', Geste::Affinite).si(!v.vital));
                m.push(trait_());
                m.extend(fin(fichier));
                let ligne = self.par_cle.get(&c).is_some_and(|n| self.procs[*n].ligne.is_some());
                m.push(copier(vec![n(t("Le nom"), "Ctrl+C", '\0', Geste::Copier(Copie::Nom)), n(t("Le chemin"), t("Ctrl+Maj+C"), '\0', Geste::Copier(Copie::Chemin)).si(fichier), n(t("Le numéro (PID)"), "", '\0', Geste::Copier(Copie::Numero)), n(t("La ligne de commande"), "", '\0', Geste::Copier(Copie::Commande)).si(ligne)]));
                if self.page == Page::Programmes {
                    m.push(n(t("Voir dans les détails"), "", '\u{E8FD}', Geste::VoirDetails));
                }
                m.push(trait_());
                m.push(proprietes(fichier));
                m
            }
            Some(id @ Id::Entree(..)) => {
                let Some(e) = self.entree_choisie() else { return vec![] };
                let mut m = vec![n(if e.actif { t("Désactiver") } else { t("Activer") }, t("Entrée"), if e.actif { '\u{E711}' } else { '\u{E73E}' }, Geste::Interrupteur(id)).si(!e.verrou), trait_()];
                m.extend(fin(fichier));
                m.push(copier(vec![n(t("Le nom"), "Ctrl+C", '\0', Geste::Copier(Copie::Nom)), n(t("Le chemin"), t("Ctrl+Maj+C"), '\0', Geste::Copier(Copie::Chemin)).si(fichier), n(t("La ligne de commande"), "", '\0', Geste::Copier(Copie::Commande)).si(!e.commande.is_empty())]));
                m.extend([trait_(), proprietes(fichier)]);
                m
            }
            Some(Id::Service(_)) => {
                let Some(s) = self.service_choisi() else { return vec![] };
                vec![
                    n(t("Démarrer"), "", '\u{E768}', Geste::Service(Ordre::Demarrer)).si(s.demarrable()),
                    n(t("Arrêter"), "", '\u{E71A}', Geste::Service(Ordre::Arreter)).si(s.peut_arreter()),
                    n(t("Redémarrer"), "", '\u{E72C}', Geste::Service(Ordre::Redemarrer)).si(s.peut_arreter()),
                    trait_(),
                    n(t("Voir dans les détails"), "", '\u{E8FD}', Geste::VoirDetails).si(s.pid != 0),
                    n(t("Chercher en ligne"), "", '\u{E774}', Geste::Aide(Quoi::Chercher)),
                    n(t("Copier le nom"), "Ctrl+C", '\u{E8C8}', Geste::Copier(Copie::Nom)),
                ]
            }
            _ => vec![],
        }
    }
    pub fn menu_plus(&self) -> Vec<Ligne> {
        let n = Ligne::nouvelle;
        vec![
            n(t("Exécuter une nouvelle tâche"), "Ctrl+N", '\u{E710}', Geste::Executer),
            n(t("Redémarrer l'Explorateur"), "", '\u{E72C}', Geste::Explorateur),
            Ligne::trait_(),
            n(t("Relancer en administrateur"), "", '\u{EA18}', Geste::Elever).si(!self.admin),
            n(t("Ouvrir celui de Windows"), "", '\u{E8A7}', Geste::CeluiDeWindows),
            Ligne::trait_(),
            n(t("Toujours devant"), "", '\u{E718}', Geste::ToujoursDevant).coche(self.reglages.devant),
            n(t("Rafraîchir"), "F5", '\u{E895}', Geste::Relire),
            n(t("Réglages"), "", '\u{E713}', Geste::Options),
        ]
    }
}
fn convient(p: &Proc, m: &str) -> bool {
    plat(&p.nom).contains(m) || p.cle.pid.to_string() == m || p.fenetres.iter().any(|f| plat(&f.titre).contains(m)) || p.services.iter().any(|s| plat(s).contains(m))
}
fn lire_entrees() -> Vec<Entree> {
    #[cfg(feature = "scenario")]
    if crate::scenario::invente() {
        return crate::faux::entrees();
    }
    demarrage::lire()
}
fn lire_coeurs(c: Cle) -> actions::Fait<(usize, usize)> {
    #[cfg(feature = "scenario")]
    if crate::scenario::invente() {
        return Ok((0x0fff, 0xffff));
    }
    actions::affinite(c)
}
fn lire_processeur() -> (String, u32, u32, u32) {
    #[cfg(feature = "scenario")]
    if crate::scenario::invente() {
        return crate::faux::processeur();
    }
    crate::perf::processeur()
}
fn lire_description(n: &str) -> String {
    #[cfg(feature = "scenario")]
    if crate::scenario::invente() {
        return "Garde les documents à imprimer et les envoie un par un à l'imprimante.".into();
    }
    services::description(n)
}
fn lire_services() -> Vec<Service> {
    #[cfg(feature = "scenario")]
    if crate::scenario::invente() {
        return crate::faux::services();
    }
    services::tous()
}
fn place(dire: bool) -> Nouvelle {
    if cfg!(feature = "scenario") {
        return Nouvelle::Place(remplacer::Etat::Windows, false, dire);
    }
    let e = remplacer::etat();
    let ici = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    let vieux = e == remplacer::Etat::Nous && remplacer::nouvelle_version(&remplacer::source(&ici, crate::CHEZ.get().map_or(&ici, |c| c)));
    Nouvelle::Place(e, vieux, dire)
}
/// Dans les essais, ce qui changerait le PC est seulement noté. Une version livrée n'arrive jamais ici.
fn noter_essai(_s: &str) -> Option<u32> {
    #[cfg(feature = "scenario")]
    crate::scenario::noter(_s);
    None
}
fn quitter_la_barre(p: &Path) -> bool {
    if cfg!(feature = "scenario") {
        noter_essai("barre --quitter");
        return false;
    }
    crate::droits::lancer(p, &["--quitter".into()]).is_some()
}
/// Sans les droits, un exemplaire de ce programme les demande, fait ce seul changement et s'en va. Il vérifie lui-même que l'entrée existe.
fn regler_entree(s: Source, nom: &str, actif: bool, admin: bool) -> Result<(), Option<String>> {
    if cfg!(feature = "scenario") {
        noter_essai(&format!("démarrage : {} {actif}", s.mot()));
        return Ok(());
    }
    if !s.admin() || admin {
        return demarrage::regler(s, nom, actif);
    }
    let exe = std::env::current_exe().map_err(|_| None)?;
    match crate::droits::avec_les_droits(&exe, &["--admin".into(), "demarrage".into(), s.mot().into(), aide::coder(nom), (actif as u8).to_string()], true) {
        Some(Some(0)) => Ok(()),
        Some(_) => Err(Some(t("Windows n'a pas laissé changer ce réglage.").into())),
        None => Err(None),
    }
}
fn regler_service(nom: &str, o: Ordre, admin: bool) -> Result<(), Rate> {
    if cfg!(feature = "scenario") {
        noter_essai(&format!("service : {} {nom}", o.mot()));
        return Ok(());
    }
    // Quelques services se laissent faire sans droits.
    match services::faire(nom, o) {
        Err(Rate::Droits) if !admin => {}
        r => return r,
    }
    let exe = std::env::current_exe().map_err(|_| Rate::Droits)?;
    match crate::droits::avec_les_droits(&exe, &["--admin".into(), "service".into(), o.mot().into(), aide::coder(nom)], true) {
        Some(Some(0)) => Ok(()),
        Some(Some(c)) => Err(Rate::de(c)),
        _ => Err(Rate::Droits),
    }
}
/// L'autre côté : ce programme, avec les droits, pour un seul changement. Tout est vérifié de nouveau ici.
pub fn servir_admin(mots: &[String]) -> u32 {
    match mots.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["demarrage", s, nom, actif] => match (Source::de(s), aide::decoder(nom)) {
            (Some(s), Some(n)) => demarrage::regler(s, &n, actif == "1").is_err() as u32,
            _ => 87,
        },
        ["service", o, nom] => match (Ordre::TOUS.iter().find(|x| x.1 == o), aide::decoder(nom)) {
            (Some(o), Some(n)) => services::faire(&n, o.0).err().map_or(0, |r| r.code()),
            _ => 87,
        },
        _ => 87,
    }
}
/// Tout ce qui copie dans « Program Files » doit passer par la question de Windows. Rendre la place ne copie rien.
fn copie_refusee(e: &remplacer::Etat, vieille: bool, eleve: bool) -> bool {
    eleve && match e {
        remplacer::Etat::Nous => vieille,
        remplacer::Etat::Autre(_) => false,
        remplacer::Etat::Windows | remplacer::Etat::Abime => true,
    }
}
/// Pour la phrase du panneau des réglages.
pub fn mots_de_place(e: &remplacer::Etat, vieille: bool) -> &'static str {
    match e {
        remplacer::Etat::Nous if vieille => mot("Une version plus récente est prête"),
        remplacer::Etat::Nous => mot("Ctrl + Maj + Échap ouvre celui-ci"),
        remplacer::Etat::Abime => mot("Abîmé : remets-le en place"),
        remplacer::Etat::Windows => mot("Avec Ctrl + Maj + Échap"),
        remplacer::Etat::Autre(_) => mot("Un autre programme tient la place"),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn rang(id: Id) -> Rang {
        Rang { id, n: Some(0), nom: String::new() }
    }
    fn g(n: u32) -> Id {
        Id::Groupe(Cle { pid: n, cree: 0 })
    }
    fn p(n: u32) -> Id {
        Id::Proc(Cle { pid: n, cree: 0 })
    }
    const A: Id = Id::Section(Section::Applis);
    const F: Id = Id::Section(Section::Fond);
    fn vers(v: &[Id]) -> Vec<Rang> {
        v.iter().cloned().map(rang).collect()
    }
    #[test]
    fn rien_ne_saute_sous_la_souris() {
        let avant = vers(&[A, g(1), p(1), p(5), g(2), F, g(3), g(4)]);
        // 2 est passé devant 1, 3 s'est fermé, 6 et 7 sont arrivés, 1 a lancé 8, et 5 s'est fermé.
        let neuf = vers(&[A, g(2), g(6), g(1), p(1), p(8), F, g(7), g(4)]);
        let r = fusionner(&avant, neuf, |i| [g(3), p(5)].contains(i));
        let ids: Vec<Id> = r.iter().map(|x| x.id.clone()).collect();
        assert_eq!(ids, [A, g(1), p(1), p(8), p(5), g(2), g(6), F, g(3), g(4), g(7)]);
        assert_eq!(r.iter().filter(|x| x.n.is_none()).map(|x| x.id.clone()).collect::<Vec<_>>(), [p(5), g(3)]);
        // Au-dessus de la ligne visée, rien ne bouge tant que rien ne s'ouvre au-dessus d'elle.
        let r = fusionner(&avant, vers(&[A, g(9), g(1), p(1), p(5), g(2), F, g(4), g(3)]), |_| false);
        assert_eq!(r[..5].iter().map(|x| x.id.clone()).collect::<Vec<_>>(), [A, g(1), p(1), p(5), g(2)]);
        // Repliée par la personne : ses membres s'en vont vraiment.
        assert_eq!(fusionner(&avant, vers(&[A, g(1), g(2), F, g(3), g(4)]), |_| false).len(), 6);
        // Une nouvelle partie se range avant la suivante.
        assert_eq!(fusionner(&vers(&[F, g(3)]), vers(&[A, g(1), F, g(3)]), |_| false).iter().map(|x| x.id.clone()).collect::<Vec<_>>(), [A, g(1), F, g(3)]);
    }
    #[test]
    fn pas_de_copie_deja_administrateur() {
        use remplacer::Etat::*;
        let v = |eleve| [(Windows, false), (Abime, false), (Nous, true), (Nous, false), (Autre("x".into()), false)].map(|(e, vieille)| copie_refusee(&e, vieille, eleve));
        assert_eq!(v(true), [true, true, true, false, false]);
        assert_eq!(v(false), [false; 5]);
    }
    #[test]
    fn un_dossier_retire_ne_revient_pas() {
        let d = std::env::temp_dir().join(format!("opti-taches-parti-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (r, vu) = (Reglages::default(), std::cell::Cell::new(false));
        // La première fois, il se crée.
        garder_les_reglages(&r, &d, &vu);
        assert!(d.join("taches.ini").is_file() && vu.get());
        std::fs::remove_dir_all(&d).unwrap();
        garder_les_reglages(&r, &d, &vu);
        assert!(!d.exists());
    }
    #[test]
    fn sans_accents() {
        assert_eq!(plat("Mémoire Été ÇA"), "memoire ete ca");
    }
    #[test]
    fn demandes_abimees() {
        let v = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for m in [v(&[]), v(&["demarrage", "CU"]), v(&["demarrage", "XX", "6161", "1"]), v(&["service", "effacer", "6161"]), v(&["service", "arreter", "zz"])] {
            assert_eq!(servir_admin(&m), 87);
        }
        // Un inconnu ne reçoit aucun réglage.
        assert_eq!(servir_admin(&v(&["demarrage", "CU", &aide::coder("Opti Monor, une entrée qui n'existe pas"), "0"])), 1);
    }
}
