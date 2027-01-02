//! L'état de la fenêtre : ses onglets, ce qui est choisi, et ce que chaque geste fait. Rien ici ne touche un disque : tout passe par un fil à part ou par l'aide.
use crate::chemins;
use crate::chercher::{self, Avancee, Mots};
use crate::corbeille;
use crate::disques::{self, Connu, Disque};
use crate::grille::Grille;
use crate::images::Images;
use crate::langue::{mot, t, tf};
use crate::lien::*;
use crate::liste::{self, Liste, Par, Sorte, Souci, Tri};
use crate::operations::{Bilan, Op, Trace};
use crate::reglages::{Reglages, Vue};
use crate::themes::{Teintes, THEMES};
use crate::toile::{Toile, R};
use crate::veille::Veille;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const M_NOUVELLE: u32 = WM_APP + 1;
/// Relire le dossier : il a changé.
pub const T_RELIRE: usize = 1;
/// Lancer la recherche : la personne a fini d'écrire.
pub const T_CHERCHE: usize = 2;
pub const T_AIDE: usize = 3;
pub const T_BULLE: usize = 4;
/// Rien n'a bougé depuis un moment : la mémoire du dessin est rendue.
pub const T_REPOS: usize = 5;
/// Le cadre de choix, tenu au bord, fait défiler.
pub const T_CADRE: usize = 6;
/// L'aide n'a plus servi depuis un moment : elle s'en va.
pub const T_CONGE: usize = 7;
/// Un onglet survolé pendant un glisser-déposer s'ouvre.
pub const T_ONGLET: usize = 8;
/// Un menu est ouvert.
pub const T_MENU: usize = 10;
#[cfg(feature = "scenario")]
pub const T_SCENARIO: usize = 9;

#[derive(Clone, Debug, PartialEq)]
pub enum Lieu {
    Accueil,
    Dossier(PathBuf),
    Recherche(PathBuf, String),
    /// Avec ces mots seulement, ou entière.
    Corbeille(String),
}
impl Lieu {
    /// Ce qu'un autre programme demande d'ouvrir.
    pub fn de(p: &Path) -> Option<Lieu> {
        if corbeille::est_elle(p.as_os_str()) { Some(Lieu::Corbeille(String::new())) } else { chemins::net(p).map(Lieu::Dossier) }
    }
    pub fn corbeille(&self) -> bool {
        matches!(self, Lieu::Corbeille(_))
    }
    pub fn dossier(&self) -> Option<&Path> {
        match self {
            Lieu::Dossier(p) | Lieu::Recherche(p, _) => Some(p),
            Lieu::Accueil | Lieu::Corbeille(_) => None,
        }
    }
    pub fn nom(&self) -> String {
        match self {
            Lieu::Accueil => t("Ce PC").into(),
            Lieu::Dossier(p) => chemins::nom(p),
            Lieu::Recherche(_, m) => tf("« %1 »", &[m]),
            Lieu::Corbeille(_) => t("Corbeille").into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuelChamp {
    Adresse,
    Recherche,
    Nom,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Geste {
    Rien,
    Reduire,
    Agrandir,
    Fermer,
    Onglet(usize),
    FermerOnglet(usize),
    NouvelOnglet,
    Precedent,
    Suivant,
    Haut,
    Relire,
    Aller(Lieu),
    Adresse,
    Chercher,
    EffacerRecherche,
    NouveauDossier,
    Vue(Vue),
    Apercu,
    Carte,
    Options,
    Theme(usize),
    Caches,
    /// Les dossiers de Windows s'ouvrent ici, ou non.
    Dossiers,
    DePlus,
    Trier(Par),
    Defiler,
    Reponse(bool),
    Annuler,
    /// Dans la Corbeille : ce qui est choisi, ou tout.
    Restaurer,
    Effacer,
    Vider,
}
#[derive(Clone, Debug)]
pub struct Zone {
    pub r: R,
    pub geste: Geste,
    pub aide: &'static str,
}
/// Ce que la fenêtre fait une fois l'état rendu : Windows répond à ces appels par d'autres messages.
pub enum Apres {
    Reduire,
    Agrandir,
    Fermer,
    Editer(QuelChamp),
    FinirChamp,
    Glisser,
    Copier(Vec<PathBuf>, bool),
    /// Dans ce dossier.
    Coller(PathBuf),
    /// Vide le presse-papiers, s'il est encore celui-ci.
    OublierCoupe(u32),
    Habiller,
    Carte,
    /// Les petites fenêtres du menu suivent son état.
    Bulles,
    Aide(Demande),
}
pub enum Etat {
    Lecture(Instant),
    Pret,
    Souci(Souci),
}
/// Quels éléments sont choisis, un bit pour chacun.
#[derive(Clone, Default)]
pub struct Choix {
    v: Vec<u64>,
    pub n: usize,
}
impl Choix {
    pub fn a(&self, i: u32) -> bool {
        self.v.get(i as usize / 64).is_some_and(|m| m >> (i % 64) & 1 != 0)
    }
    pub fn mettre(&mut self, i: u32, oui: bool) {
        if self.a(i) == oui {
            return;
        }
        let m = i as usize / 64;
        if m >= self.v.len() {
            self.v.resize(m + 1, 0);
        }
        self.v[m] ^= 1 << (i % 64);
        self.n = if oui { self.n + 1 } else { self.n - 1 };
    }
    pub fn vider(&mut self) {
        *self = Choix::default();
    }
}
/// Une étape de l'historique : l'endroit, et où on en était.
#[derive(Clone)]
pub struct Etape {
    lieu: Lieu,
    foyer: Option<PathBuf>,
    defile: f64,
}
pub struct Onglet {
    pub id: u32,
    pub lieu: Lieu,
    pub passe: Vec<Etape>,
    pub futur: Vec<Etape>,
    pub liste: Arc<Liste>,
    pub ordre: Arc<Vec<u32>>,
    pub choix: Choix,
    /// Position, dans l'ordre montré, de celui qui a le pointillé.
    pub foyer: usize,
    ancre: usize,
    pub defile: f64,
    pub etat: Etat,
    pub vue: Vue,
    pub tri: Tri,
    pub avancee: Avancee,
    arret: Arc<AtomicBool>,
    numero: u32,
    /// À choisir dès qu'il apparaît : ce qui vient d'être créé ou collé.
    a_choisir: Vec<PathBuf>,
    /// Change quand la personne choisit autre chose.
    pub mouvements: u32,
    /// Le tri de la lecture en cours : il a pu changer depuis.
    tri_lu: Tri,
    a_montrer: bool,
    defile_voulu: Option<f64>,
    duree: Duration,
    /// Une pour un dossier, une par disque pour la Corbeille.
    pub veilles: Vec<Veille>,
    /// Ce disque ne prévient pas (certains réseaux) : F5 relit.
    sans_veille: bool,
}
impl Onglet {
    fn nouveau(id: u32, lieu: Lieu, r: &Reglages) -> Onglet {
        let (vue, tri) = Self::montrer_ainsi(&lieu, r);
        Onglet { id, lieu, passe: vec![], futur: vec![], liste: Arc::new(Liste::vide(Sorte::Dossier)), ordre: Default::default(), choix: Choix::default(), foyer: 0, ancre: 0, defile: 0.0, etat: Etat::Pret, vue, tri, avancee: Avancee::default(), arret: Default::default(), numero: 0, a_choisir: vec![], mouvements: 0, tri_lu: tri, a_montrer: false, defile_voulu: None, duree: Duration::ZERO, veilles: vec![], sans_veille: false }
    }
    /// La Corbeille s'ouvre toujours pareil : en liste, le dernier jeté d'abord. Ses choix ne changent pas ceux des dossiers.
    fn montrer_ainsi(lieu: &Lieu, r: &Reglages) -> (Vue, Tri) {
        if lieu.corbeille() { (Vue::Liste, Tri { par: Par::Date, inverse: false }) } else { (r.vue, r.tri) }
    }
    pub fn elem(&self, pos: usize) -> Option<u32> {
        self.ordre.get(pos).copied()
    }
    /// Les positions choisies, dans l'ordre montré.
    pub fn choisis(&self) -> Vec<u32> {
        if self.choix.n == 0 { vec![] } else { self.ordre.iter().copied().filter(|i| self.choix.a(*i)).collect() }
    }
    pub fn chemins_choisis(&self) -> Vec<PathBuf> {
        self.choisis().into_iter().map(|i| self.liste.chemin(i)).collect()
    }
    pub fn seul(&self) -> Option<u32> {
        if self.choix.n == 1 { self.choisis().first().copied() } else { None }
    }
    fn tout_lacher(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
        self.veilles.clear();
        (self.liste, self.ordre) = (Arc::new(Liste::vide(Sorte::Dossier)), Default::default());
        self.choix.vider();
        // Un tri ou une lecture d'avant ne parle plus de cette liste.
        self.numero = 0;
        self.mouvements += 1;
    }
}
impl Drop for Onglet {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
    }
}
pub type Contenu = (Arc<Liste>, Arc<Vec<u32>>);
pub enum Nouvelle {
    /// Onglet, numéro de lecture, contenu, fini, avancée.
    Lue(u32, u32, Contenu, bool, Avancee, Duration),
    Souci(u32, u32, Souci),
    /// La liste triée, et son nouvel ordre.
    Triee(u32, Tri, Arc<Liste>, Arc<Vec<u32>>),
    Change(u32, bool),
    Disque(Disque),
    /// Demande numéro, et ce que la Corbeille contient.
    Corbeille(u32, corbeille::Etat),
    Texte(PathBuf, String),
    Aide(u32, Option<Reponse>),
    CarteAbsente,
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
/// Une question, au milieu de la fenêtre.
pub struct Question {
    pub titre: String,
    pub texte: String,
    pub oui: String,
    pub danger: bool,
    /// Le bouton que la touche Entrée presse : « oui », ou « Annuler ». Quand c'est dangereux, il faut le vouloir.
    pub sur_oui: bool,
    /// Montrée depuis quand : une touche ou un clic déjà parti ne répond pas à sa place.
    pub depuis: Instant,
    pub suite: Suite,
}
/// Ce que fait « oui ».
pub enum Suite {
    Operer(Op, Sens3),
    PrendreDossiers,
}
pub struct Bulle {
    pub texte: String,
    /// Avec un bouton « Annuler ».
    pub annuler: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sens3 {
    Fait,
    Defait,
    Refait,
}
enum Attente {
    /// L'onglet d'où elle est partie, et où en était son choix.
    Operation(Op, Sens3, (u32, u32)),
    Menu(Clique),
    Ouvrir(u32),
}
#[derive(Clone)]
/// Sur quoi le menu a été ouvert : le choix peut changer pendant qu'il se prépare.
pub struct Clique {
    pub onglet: u32,
    pub v: Vec<PathBuf>,
    pub un_dossier: bool,
    /// Le dossier montré à ce moment-là.
    pub ici: Option<PathBuf>,
    /// Un menu est montré, ou va l'être. Non : une action directe, comme les propriétés.
    pub montre: bool,
}
/// Une étape à annuler ou à refaire, et quand elle a fini.
struct Pas {
    quand: i64,
    v: Vec<Trace>,
}
/// L'heure, comme les fichiers la portent.
pub fn maintenant() -> i64 {
    // En dixièmes de microseconde, depuis 1601.
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as i64) + 116_444_736_000_000_000
}
/// Le champ de Windows ouvert par-dessus le dessin.
pub struct Champ {
    pub quoi: QuelChamp,
    pub fenetre: HWND,
    /// Celui qui change de nom.
    pub element: Option<PathBuf>,
}
/// Le fichier montré à droite.
#[derive(Default)]
pub struct Apercu {
    pub chemin: Option<(PathBuf, i64)>,
    pub texte: String,
}
/// Un cadre tracé à la souris, en position absolue dans la liste.
#[derive(Clone)]
pub struct Cadre {
    pub de: (f32, f64),
    pub a: (f32, f64),
    avant: Choix,
}
pub enum Tenu {
    Defiler { prise: f32 },
    Cadre(Cadre),
    /// Un ou plusieurs éléments, pas encore déplacés. `seul` : au relâcher, ne garder que lui.
    Elements { x: f32, y: f32, seul: Option<usize> },
}
/// Où tomberait ce qui est glissé.
#[derive(Clone, Debug, PartialEq)]
pub enum Cible {
    Element(usize),
    Lieu(PathBuf),
    Ici,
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
    /// Ce que cette fenêtre a lu ou écrit en dernier : une autre a pu écrire depuis.
    reglages_lus: Reglages,
    /// Tel que lu dans Windows à l'ouverture des réglages.
    pub dossiers_ici: bool,
    /// Celui que Windows montre, dans sa barre et quand on passe d'une fenêtre à l'autre.
    titre: String,
    pub onglets: Vec<Onglet>,
    pub ici: usize,
    pub disques: Vec<Disque>,
    pub connus: Vec<Connu>,
    /// Ce que contient la Corbeille, et le numéro de la demande qui l'a dit. `None` : pas encore regardée.
    pub corbeille: Option<(u32, corbeille::Etat)>,
    regardee: Instant,
    caches_windows: bool,
    pub images: Images,
    pub aide: Aide,
    attentes: HashMap<u32, Attente>,
    numero: u32,
    pub messager: Messager,
    pub survol: Option<Geste>,
    pub survole: Option<usize>,
    pub enfonce: Option<Geste>,
    pub bulle_aide: Option<(String, f32, f32)>,
    pub souris: (f32, f32),
    pub tenu: Option<Tenu>,
    pub champ: Option<Champ>,
    pub question: Option<Question>,
    /// Celles qui attendent leur tour.
    questions: std::collections::VecDeque<Question>,
    pub bulle: Option<Bulle>,
    pub menu: Option<crate::menu::Menu>,
    pub options: bool,
    pub grille: Grille,
    pub barre: Option<(R, R)>,
    pub apercu: Apercu,
    annuler: Vec<Pas>,
    refaire: Vec<Pas>,
    /// Des fichiers coupés sont en train d'être collés : cette opération, et le presse-papiers de ce moment-là.
    pub colle: Option<(u32, u32)>,
    /// L'étape dont l'annulation vient de rater. Deux fois de suite : elle est laissée, sinon elle barrerait les autres.
    ratee: i64,
    /// Coupés, en attendant d'être collés ; et le numéro du presse-papiers de ce moment-là.
    pub coupes: (HashSet<PathBuf>, u32),
    pub cible: Option<Cible>,
    pub frappe: (Vec<u16>, Option<Instant>),
    pub apres: Vec<Apres>,
    relecture: bool,
    /// Un dossier qui vient d'être créé : son nom s'écrit dès qu'il est dans la liste.
    a_renommer: Option<PathBuf>,
    /// Dans les essais, les demandes restent ici au lieu de partir à l'aide.
    #[cfg(test)]
    pub demandes: Vec<Demande>,
}

pub fn fil(f: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().stack_size(256 << 10).spawn(f).is_ok()
}
impl Appli {
    pub fn nouvelle(f: HWND, k: f32, donnees: PathBuf, reglages: Reglages, messager: Messager, arguments: Vec<OsString>) -> windows::core::Result<Appli> {
        let teintes = Teintes::nouvelles(&THEMES[reglages.theme]);
        Ok(Appli {
            f, k, taille: (1100.0, 700.0), grande: false, active: true, cachee: false, toile: Some(Toile::nouvelle(k)?), teintes, zones: vec![], donnees, reglages_lus: reglages.clone(), reglages, dossiers_ici: false, titre: String::new(), onglets: vec![], ici: 0,
            disques: disques::lettres(), connus: disques::connus(), corbeille: None, regardee: Instant::now(), caches_windows: disques::caches_montres(), images: Images::default(), aide: Aide::nouvelle(arguments), attentes: HashMap::new(), numero: 0, messager,
            survol: None, survole: None, enfonce: None, bulle_aide: None, souris: (-1.0, -1.0), tenu: None, champ: None, question: None, questions: Default::default(), bulle: None, menu: None, options: false, grille: Grille::default(), barre: None, apercu: Apercu::default(),
            annuler: vec![], refaire: vec![], colle: None, ratee: 0, coupes: Default::default(), cible: None, frappe: (vec![], None), apres: vec![], relecture: false, a_renommer: None,
            #[cfg(test)]
            demandes: vec![],
        })
    }
    pub fn onglet(&self) -> &Onglet {
        &self.onglets[self.ici]
    }
    pub fn onglet_mut(&mut self) -> &mut Onglet {
        &mut self.onglets[self.ici]
    }
    pub fn caches(&self) -> bool {
        self.reglages.caches.unwrap_or(self.caches_windows)
    }
    fn un_numero(&mut self) -> u32 {
        self.numero += 1;
        self.numero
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
    pub fn garder(&mut self) {
        if self.reglages.garder_ce_qui_change(&self.reglages_lus, &self.donnees).is_ok() {
            self.reglages_lus = self.reglages.clone();
        }
    }
    pub fn dire(&mut self, texte: String, annuler: bool) {
        self.bulle = (!texte.is_empty()).then_some(Bulle { texte, annuler });
        self.minuteur(T_BULLE, if annuler { 10_000 } else { 6_000 });
        self.tout();
    }

    // ---------------------------------------------------------------- Les lieux ------
    pub fn regarder_disques(&mut self) {
        let v = disques::lettres();
        self.disques = v.into_iter().map(|n| self.disques.iter().find(|d| d.racine == n.racine && d.genre == n.genre).cloned().unwrap_or(n)).collect();
        for d in self.disques.clone() {
            let m = self.messager.clone();
            // Les essais ne dérangent pas les vrais disques.
            if !cfg!(test) {
                fil(move || m.dire(Nouvelle::Disque(disques::demander(&d))));
            }
        }
        if self.onglets.get(self.ici).is_some_and(|o| o.lieu == Lieu::Accueil) {
            self.charger(self.ici, true);
        }
        self.regarder_la_corbeille();
        self.tout();
    }
    /// Vide ou pleine ? Un coup d'œil à part, sans rien laisser derrière. Ouverte dans l'onglet montré, elle le dit déjà d'elle-même.
    pub fn regarder_la_corbeille(&mut self) {
        self.regardee = Instant::now();
        if self.onglets.get(self.ici).is_some_and(|o| o.lieu.corbeille()) {
            return;
        }
        let (n, m) = (self.un_numero(), self.messager.clone());
        fil(move || m.dire(Nouvelle::Corbeille(n, corbeille::compter(&corbeille::dossiers()))));
    }
    /// La personne revient à la fenêtre : la Corbeille a pu changer pendant ce temps.
    pub fn revenir(&mut self) {
        if self.regardee.elapsed() > Duration::from_secs(3) {
            self.regarder_la_corbeille();
        }
    }
    /// Un disque va être retiré : aucun dossier n'est plus tenu.
    pub fn lacher_les_disques(&mut self) {
        self.onglets.iter_mut().flat_map(|o| std::mem::take(&mut o.veilles)).for_each(Veille::lacher);
    }
    /// Relu avec sa surveillance, comme en y arrivant.
    pub fn reprendre(&mut self) {
        let n = self.ici;
        self.onglets[n].sans_veille = false;
        if self.onglets[n].lieu.corbeille() {
            // Un disque est peut-être arrivé avec la sienne.
            self.onglets[n].veilles.clear();
        }
        self.charger(n, true);
    }
    pub fn ouvrir_onglet(&mut self, lieu: Lieu, devant: bool) {
        let id = self.un_numero();
        let o = Onglet::nouveau(id, lieu, &self.reglages);
        let ou = if self.onglets.is_empty() { 0 } else { self.ici + 1 };
        self.onglets.insert(ou, o);
        if devant || self.onglets.len() == 1 {
            self.fermer_menu();
            if self.onglets.len() > 1 {
                self.mettre_de_cote(self.ici);
            }
            self.ici = ou;
            self.charger(ou, false);
        }
        self.tout();
    }
    /// Le nom du dossier montré, s'il a changé.
    pub fn titre_neuf(&mut self) -> Option<String> {
        let t = format!("{} · Opti Monor", self.onglet().lieu.nom());
        (t != self.titre).then(|| self.titre.clone_from(&t)).map(|_| t)
    }
    /// « Ouvrir l'emplacement du fichier » : ces fichiers, choisis dans leur dossier.
    pub fn montrer_ceux(&mut self, v: Vec<PathBuf>) {
        let Some(d) = v.first().and_then(|p| p.parent()).map(|d| Lieu::Dossier(d.into())) else { return };
        match self.onglets.iter().position(|o| o.lieu == d) {
            Some(n) => {
                self.choisir_onglet(n);
                (self.onglets[n].a_choisir, self.onglets[n].a_montrer) = (v, true);
                self.charger(n, true);
            }
            None => {
                self.ouvrir_onglet(d, true);
                let o = self.onglet_mut();
                (o.a_choisir, o.a_montrer) = (v, true);
            }
        }
    }
    /// Un onglet derrière ne garde ni sa liste ni sa veille : il sera relu en revenant. Sauf s'il a été long à lire.
    fn mettre_de_cote(&mut self, n: usize) {
        self.apres.push(Apres::FinirChamp);
        let o = &mut self.onglets[n];
        if (o.duree < Duration::from_millis(400) || o.lieu.corbeille()) && !matches!(o.lieu, Lieu::Recherche(..)) {
            o.a_choisir = if o.choix.n <= 1000 { o.chemins_choisis() } else { vec![] };
            (o.defile_voulu, o.a_montrer) = (Some(o.defile), false);
            o.tout_lacher();
        }
    }
    pub fn choisir_onglet(&mut self, n: usize) {
        if n == self.ici || n >= self.onglets.len() {
            return;
        }
        self.fermer_menu();
        self.mettre_de_cote(self.ici);
        self.ici = n;
        self.images.changer_de_dossier();
        self.apercu = Apercu::default();
        let o = &self.onglets[n];
        if o.liste.v.is_empty() || o.veilles.is_empty() && matches!(o.lieu, Lieu::Dossier(_) | Lieu::Corbeille(_)) {
            self.charger(n, true);
        }
        self.tout();
    }
    pub fn fermer_onglet(&mut self, n: usize) {
        if self.onglets.len() <= 1 {
            return self.apres.push(Apres::Fermer);
        }
        if n >= self.onglets.len() {
            return;
        }
        self.apres.push(Apres::FinirChamp);
        self.onglets.remove(n);
        if n < self.ici {
            self.ici -= 1;
        } else if n == self.ici {
            self.ici = self.ici.min(self.onglets.len() - 1);
            self.images.changer_de_dossier();
            self.apercu = Apercu::default();
            self.charger(self.ici, true);
        }
        self.tout();
    }
    fn etape(o: &Onglet) -> Etape {
        Etape { lieu: o.lieu.clone(), foyer: o.elem(o.foyer).filter(|i| o.choix.a(*i)).map(|i| o.liste.chemin(i)), defile: o.defile }
    }
    pub fn aller(&mut self, lieu: Lieu) {
        self.options = false;
        let o = self.onglet_mut();
        if o.lieu == lieu {
            return self.charger(self.ici, true);
        }
        // Une recherche affinée lettre par lettre ne remplit pas l'historique.
        if !matches!((&o.lieu, &lieu), (Lieu::Recherche(..), Lieu::Recherche(..)) | (Lieu::Corbeille(_), Lieu::Corbeille(_))) {
            // En remontant, le dossier d'où l'on vient est choisi.
            let vient = match (&o.lieu, &lieu) {
                (Lieu::Dossier(p), Lieu::Dossier(q)) if p.parent() == Some(q) => Some(p.clone()),
                _ => None,
            };
            let e = Self::etape(o);
            o.passe.push(e);
            o.futur.clear();
            o.a_choisir = vient.into_iter().collect();
            o.a_montrer = true;
        }
        self.arriver(lieu);
    }
    fn arriver(&mut self, lieu: Lieu) {
        self.fermer_menu();
        self.images.changer_de_dossier();
        self.apercu = Apercu::default();
        self.apres.push(Apres::FinirChamp);
        let (vue, tri) = Onglet::montrer_ainsi(&lieu, &self.reglages);
        let o = self.onglet_mut();
        if o.lieu.corbeille() != lieu.corbeille() {
            (o.vue, o.tri) = (vue, tri);
        }
        o.lieu = lieu;
        o.tout_lacher();
        (o.defile, o.foyer, o.ancre, o.duree, o.sans_veille) = (0.0, 0, 0, Duration::ZERO, false);
        self.charger(self.ici, false);
        self.tout();
    }
    pub fn historique(&mut self, arriere: bool) {
        let o = self.onglet_mut();
        let Some(e) = (if arriere { o.passe.pop() } else { o.futur.pop() }) else { return };
        let ici = Self::etape(o);
        if arriere { o.futur.push(ici) } else { o.passe.push(ici) }
        (o.a_choisir, o.a_montrer, o.defile_voulu) = (e.foyer.into_iter().collect(), false, Some(e.defile));
        self.arriver(e.lieu);
    }
    /// Relit l'endroit montré. `garder` : ce qui est choisi et l'endroit de la liste restent.
    pub fn charger(&mut self, n: usize, garder: bool) {
        let (caches, m) = (self.caches(), self.messager.clone());
        let numero = self.un_numero();
        if let Lieu::Accueil = self.onglets[n].lieu {
            let mut l = Liste::vide(Sorte::Accueil);
            self.connus.iter().for_each(|c| l.raccourci(c.nom, c.chemin.clone()));
            self.disques.iter().for_each(|d| l.raccourci(&d.nom, d.racine.clone()));
            let ordre = (0..l.v.len() as u32).collect();
            self.onglets[n].numero = numero;
            let id = self.onglets[n].id;
            return self.recue(id, numero, (Arc::new(l), Arc::new(ordre)), true, Avancee::default(), Duration::ZERO);
        }
        let o = &mut self.onglets[n];
        o.arret.store(true, Ordering::Relaxed);
        o.arret = Default::default();
        (o.numero, o.tri_lu) = (numero, o.tri);
        if !garder || matches!(o.etat, Etat::Souci(_)) {
            o.etat = Etat::Lecture(Instant::now());
        }
        let (id, tri, arret, lieu) = (o.id, o.tri, o.arret.clone(), o.lieu.clone());
        if let Lieu::Dossier(p) = &lieu {
            if o.veilles.is_empty() && !o.sans_veille {
                let m = m.clone();
                // Avant de lire : rien de ce qui change pendant la lecture n'est manqué.
                o.veilles = Veille::nouvelle(p, m.fenetre, move |x| m.dire(Nouvelle::Change(id, x))).into_iter().collect();
            }
        }
        if lieu.corbeille() && o.veilles.is_empty() && !o.sans_veille {
            // Celle de la personne sur chaque disque, sinon le dossier qui les contient.
            o.veilles = corbeille::dossiers().chunks(2).filter_map(|v| {
                let m = m.clone();
                Veille::le_premier(v.to_vec(), m.fenetre, move |x| m.dire(Nouvelle::Change(id, x)))
            }).collect();
        }
        fil(move || {
            let debut = Instant::now();
            let montrer = |l: Liste, fini: bool, a: Avancee| {
                let ordre = liste::trier(&l, tri, caches);
                let combien = debut.elapsed();
                m.dire(Nouvelle::Lue(id, numero, (Arc::new(l), Arc::new(ordre)), fini, a, combien));
            };
            match &lieu {
                Lieu::Dossier(p) => match liste::lire(p, &arret, &|l| montrer(l.clone(), false, Avancee::default())) {
                    Ok(l) => montrer(l, true, Avancee::default()),
                    Err(Souci::Arrete) => {}
                    Err(s) => m.dire(Nouvelle::Souci(id, numero, s)),
                },
                Lieu::Recherche(p, mots) => {
                    let (l, a) = chercher::chercher(p, &Mots::de(mots), caches, &arret, &|l, a| montrer(l.clone(), false, a));
                    if !arret.load(Ordering::Relaxed) {
                        montrer(l, true, a);
                    }
                }
                Lieu::Corbeille(mots) => {
                    let a = |e: corbeille::Etat| Avancee { fermes: e.fermes, ..Default::default() };
                    let (l, e) = corbeille::lire(&corbeille::dossiers(), &Mots::de(mots), &arret, &|l, e| montrer(l.clone(), false, a(e)));
                    if !arret.load(Ordering::Relaxed) {
                        montrer(l, true, a(e));
                        m.dire(Nouvelle::Corbeille(numero, e));
                    }
                }
                Lieu::Accueil => {}
            }
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn recue(&mut self, id: u32, numero: u32, (liste, ordre): Contenu, fini: bool, avancee: Avancee, duree: Duration) {
        let Some(n) = self.onglets.iter().position(|o| o.id == id && o.numero == numero) else { return };
        let o = &mut self.onglets[n];
        // Ce qui était choisi le reste, sous son nom. Dans une recherche, sous son chemin entier.
        let par_chemin = liste.sorte != Sorte::Dossier;
        let nommer = |l: &Liste, i: u32| -> OsString { if par_chemin { l.chemin(i).into() } else { l.nom_brut(i).into() } };
        let meme = o.liste.sorte == liste.sorte;
        let mut gardes: HashSet<OsString> = if meme && o.choix.n > 0 { o.choisis().iter().map(|i| nommer(&o.liste, *i)).collect() } else { HashSet::new() };
        let foyer = if meme { o.elem(o.foyer).map(|i| nommer(&o.liste, i)) } else { None };
        let neufs = !o.a_choisir.is_empty();
        // Ceux qui viennent d'arriver prennent la place des autres, dès qu'ils sont là.
        let voulus: HashSet<OsString> = o.a_choisir.iter().filter_map(|p| if par_chemin { Some(p.clone().into()) } else { p.file_name().map(Into::into) }).collect();
        let presents = neufs && ordre.iter().any(|i| if par_chemin { voulus.contains(&nommer(&liste, *i)) } else { voulus.contains(liste.nom_brut(*i)) });
        if presents {
            gardes = voulus;
            o.a_choisir.clear();
        } else if fini {
            o.a_choisir.clear();
        }
        o.choix.vider();
        let mut premier = None;
        if !gardes.is_empty() || foyer.is_some() {
            let mut ou = None;
            for (pos, i) in ordre.iter().enumerate() {
                let nom = nommer(&liste, *i);
                if gardes.contains(&nom) {
                    o.choix.mettre(*i, true);
                    premier = premier.or(Some(pos));
                }
                if foyer.as_ref() == Some(&nom) {
                    ou = Some(pos);
                }
            }
            o.foyer = if presents { premier } else { ou }.unwrap_or(o.foyer);
            o.ancre = o.foyer;
        }
        (o.liste, o.ordre, o.avancee) = (liste, ordre, avancee);
        o.foyer = o.foyer.min(o.ordre.len().saturating_sub(1));
        o.ancre = o.ancre.min(o.foyer.max(o.ancre)).min(o.ordre.len().saturating_sub(1));
        if fini {
            (o.etat, o.duree) = (Etat::Pret, duree.max(Duration::from_micros(1)));
        }
        if let Some(d) = o.defile_voulu.take_if(|_| fini) {
            o.defile = d;
        }
        let montrer = presents && std::mem::take(&mut o.a_montrer);
        if fini && o.tri != o.tri_lu {
            // L'ordre a été changé pendant la lecture.
            self.retrier(n);
        }
        if n == self.ici {
            self.mesurer();
            let g = self.grille;
            let o = self.onglet_mut();
            o.defile = if let (true, Some(p)) = (montrer, premier) { g.montrer(p, o.defile) } else { o.defile.clamp(0.0, g.defile_max()) };
            self.regarder_apercu();
            if let Some(p) = self.a_renommer.take_if(|_| fini) {
                if self.onglet().seul().is_some_and(|i| self.onglet().liste.chemin(i) == p) {
                    self.apres.push(Apres::Editer(QuelChamp::Nom));
                }
            }
            self.tout();
        }
    }
    pub fn recevoir(&mut self, x: Nouvelle) {
        match x {
            Nouvelle::Lue(id, n, c, fini, a, d) => self.recue(id, n, c, fini, a, d),
            Nouvelle::Souci(id, n, s) => {
                if let Some(o) = self.onglets.iter_mut().find(|o| o.id == id && o.numero == n) {
                    // C'est un fichier : on ouvre le dossier où il est, et il est choisi.
                    if let (Souci::Fichier, Lieu::Dossier(p)) = (&s, &o.lieu) {
                        if let Some(d) = p.parent().map(Path::to_path_buf) {
                            let p = p.clone();
                            (o.lieu, o.a_choisir, o.a_montrer) = (Lieu::Dossier(d), vec![p], true);
                            o.veilles.clear();
                            let n = self.onglets.iter().position(|o| o.id == id).unwrap_or(self.ici);
                            return self.charger(n, false);
                        }
                    }
                    o.tout_lacher();
                    o.etat = Etat::Souci(s);
                    self.tout();
                }
            }
            Nouvelle::Triee(id, tri, liste, ordre) => {
                // Trié deux fois de suite, ou relu entre-temps : seul le dernier compte.
                if let Some(o) = self.onglets.iter_mut().find(|o| o.id == id && o.tri == tri && Arc::ptr_eq(&o.liste, &liste)) {
                    let ici = o.elem(o.foyer);
                    o.ordre = ordre;
                    o.foyer = ici.and_then(|i| o.ordre.iter().position(|x| *x == i)).unwrap_or(0);
                    (o.ancre, o.defile) = (o.foyer, 0.0);
                    self.tout();
                }
            }
            Nouvelle::Change(id, encore) => {
                if let Some(o) = self.onglets.iter_mut().find(|o| o.id == id) {
                    if !encore {
                        o.veilles.clear();
                        o.sans_veille = true;
                        // Débranché ou supprimé : la lecture suivante dira quoi.
                        if matches!(o.etat, Etat::Souci(_)) {
                            return;
                        }
                    }
                    if self.onglets[self.ici].id == id {
                        // Un dossier qui change sans arrêt n'est pas relu sans arrêt : au plus un cinquième du temps.
                        let ms = (self.onglet().duree.as_millis() as u32 * 5).clamp(150, 10_000);
                        self.programmer(ms);
                    }
                }
            }
            Nouvelle::Disque(d) => {
                if let Some(x) = self.disques.iter_mut().find(|x| x.racine == d.racine) {
                    if *x != d {
                        *x = d;
                        if self.onglet().lieu == Lieu::Accueil {
                            self.charger(self.ici, true);
                        }
                        self.tout();
                    }
                }
            }
            Nouvelle::Corbeille(n, e) => {
                // Une réponse plus vieille ne compte plus.
                if self.corbeille.is_none_or(|c| c.0 < n) {
                    self.corbeille = Some((n, e));
                    self.tout();
                }
            }
            Nouvelle::Texte(p, s) => {
                if self.apercu.chemin.as_ref().is_some_and(|c| c.0 == p) {
                    self.apercu.texte = s;
                    self.tout();
                }
            }
            Nouvelle::Aide(tour, r) => self.reponse(tour, r),
            Nouvelle::CarteAbsente => self.dire(t("Opti Monor n'est pas à sa place : ouvre-le toi-même, puis va dans « Fichiers ».").into(), false),
        }
    }
    /// Trie de nouveau la liste d'un onglet, à part.
    pub fn retrier(&mut self, n: usize) {
        let (caches, m, o) = (self.caches(), self.messager.clone(), &self.onglets[n]);
        let (tri, l, id) = (o.tri, o.liste.clone(), o.id);
        fil(move || {
            let ordre = Arc::new(liste::trier(&l, tri, caches));
            m.dire(Nouvelle::Triee(id, tri, l, ordre));
        });
    }
    /// Sans repousser une relecture déjà prévue : sinon elle ne viendrait jamais.
    fn programmer(&mut self, ms: u32) {
        if !std::mem::replace(&mut self.relecture, true) {
            self.minuteur(T_RELIRE, ms);
        }
    }
    pub fn relire(&mut self) {
        self.relecture = false;
        self.minuteur(T_RELIRE, 0);
        // Pendant qu'un nom s'écrit ou qu'un élément est tenu, la liste ne bouge pas sous la main.
        if self.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Nom) || self.tenu.is_some() {
            return self.minuteur(T_RELIRE, 400);
        }
        if !matches!(self.onglet().lieu, Lieu::Recherche(..)) {
            self.charger(self.ici, true);
        }
    }

    // ------------------------------------------------------------------- L'aide ------
    #[cfg(test)]
    pub fn demander(&mut self, d: Demande) {
        self.demandes.push(d);
    }
    #[cfg(not(test))]
    pub fn demander(&mut self, d: Demande) {
        let m = self.messager.clone();
        self.minuteur(T_CONGE, 0);
        if let Err(e) = self.aide.demander(&d, move |tour, r| m.dire(Nouvelle::Aide(tour, r))) {
            let perdues: Vec<Attente> = self.attentes.drain().map(|a| a.1).collect();
            for a in perdues {
                if let Attente::Operation(op, sens, _) = a {
                    self.remettre(op, sens);
                }
            }
            self.colle = None;
            self.images.perdues();
            self.dire(tf("L'aide de l'explorateur ne s'ouvre pas : %1", &[&e]), false);
        }
    }
    /// Demande les images qui se voient et ne sont pas encore là.
    pub fn demander_images(&mut self) {
        loop {
            let id = self.numero + 1;
            let Some(c) = self.images.suivante(id) else { break };
            self.numero = id;
            self.demander(Demande::Image { id, voulu: c.voulu, px: c.px, attributs: c.attributs, chemin: c.chemin });
        }
    }
    /// Plus rien n'est attendu de l'aide : elle rendra sa mémoire dans un moment.
    fn conge(&self) {
        if self.aide.ouverte() && self.attentes.is_empty() && !self.images.attend() {
            self.minuteur(T_CONGE, 15_000);
        }
    }
    fn reponse(&mut self, tour: u32, r: Option<Reponse>) {
        if tour != self.aide.tour {
            return;
        }
        match r {
            None => {
                if self.aide.ouverte() {
                    // Partie sans qu'on le lui demande : un module d'un autre logiciel l'a fait tomber.
                    self.aide.quitter();
                    self.images.perdues();
                    let perdues: Vec<(u32, Attente)> = self.attentes.drain().collect();
                    let mut perdu = false;
                    for (id, a) in perdues {
                        if matches!(&a, Attente::Menu(c) if c.montre) {
                            self.menu_rate(id);
                        }
                        if let Attente::Operation(op, sens, _) = a {
                            perdu = true;
                            // Ce qui n'a pas été défait pourra l'être encore.
                            self.remettre(op, sens);
                        }
                    }
                    self.colle = None;
                    if perdu {
                        self.dire(t("L'opération s'est arrêtée en route : vérifie le dossier avant de recommencer.").into(), false);
                    }
                }
                return self.tout();
            }
            Some(Reponse::Image { id, image, nom, vraie }) => {
                self.images.arrivee(id, image, nom, vraie);
                self.tout();
            }
            Some(Reponse::Menu { id, verbe }) => {
                if let Some(Attente::Menu(c)) = self.attentes.remove(&id) {
                    if c.montre && self.menu.is_some() {
                        self.menu_rate(id);
                    } else {
                        self.verbe_sur(&verbe, c);
                    }
                }
            }
            Some(Reponse::Lignes { id, sous, lignes, manque }) => self.menu_lu(id, sous, lignes, manque),
            Some(Reponse::Ouvrir { id, dossier, souci }) => {
                let ici = matches!(self.attentes.remove(&id), Some(Attente::Ouvrir(o)) if o == self.onglet().id);
                if let Some(d) = dossier {
                    if ici {
                        self.aller(Lieu::Dossier(d));
                    } else {
                        self.ouvrir_onglet(Lieu::Dossier(d), true);
                    }
                } else if !souci.is_empty() {
                    self.dire(souci, false);
                }
            }
            Some(Reponse::Operation { id, bilan }) => {
                if let Some(Attente::Operation(op, sens, onglet)) = self.attentes.remove(&id) {
                    if let Some((_, presse)) = self.colle.take_if(|c| c.0 == id) {
                        // Coupé, donc collé une seule fois. Si le déplacement a raté, il reste à coller.
                        if !bilan.arrete && bilan.souci.is_empty() {
                            self.apres.push(Apres::OublierCoupe(presse));
                        }
                    }
                    self.fini(op, sens, onglet, bilan);
                }
            }
        }
        self.conge();
    }
    pub fn operations_en_cours(&self) -> bool {
        self.attentes.values().any(|a| matches!(a, Attente::Operation(..)))
    }
    pub fn operer(&mut self, op: Op) -> u32 {
        self.operer_sens(op, Sens3::Fait)
    }
    fn operer_sens(&mut self, op: Op, sens: Sens3) -> u32 {
        let (id, onglet) = (self.un_numero(), (self.onglet().id, self.onglet().mouvements));
        self.attentes.insert(id, Attente::Operation(op.clone(), sens, onglet));
        self.demander(Demande::Operation { id, op });
        id
    }
    pub fn attendue(&self, id: u32) -> bool {
        self.attentes.contains_key(&id)
    }
    /// Une annulation qui n'a pas eu lieu, ou pas entièrement, reste à faire.
    fn remettre(&mut self, op: Op, sens: Sens3) {
        if let Op::Annuler { v, quand, .. } = op {
            let pile = if sens == Sens3::Refait { &mut self.refaire } else { &mut self.annuler };
            if !v.is_empty() {
                pile.push(Pas { quand, v });
            }
        }
    }
    /// L'une après l'autre : une question n'en remplace jamais une autre sous la main.
    pub fn questionner(&mut self, q: Question) {
        self.questions.push_back(q);
        self.question_suivante();
    }
    /// Montre la suivante, si rien ne l'empêche : un nom en cours d'écriture se finit d'abord.
    pub fn question_suivante(&mut self) {
        if self.question.is_some() || self.questions.is_empty() || self.champ.as_ref().is_some_and(|c| c.quoi == QuelChamp::Nom) {
            return;
        }
        self.fermer_menu();
        self.question = self.questions.pop_front().map(|q| Question { depuis: Instant::now(), ..q });
        (self.enfonce, self.tenu, self.options) = (None, None, false);
        self.apres.push(Apres::FinirChamp);
        self.tout();
    }
    pub fn repondre(&mut self, oui: bool) {
        let Some(q) = self.question.take() else { return };
        match q.suite {
            Suite::Operer(op, sens) if oui => drop(self.operer_sens(op, sens)),
            Suite::Operer(op, sens) => self.remettre(op, sens),
            Suite::PrendreDossiers if oui => self.prendre_les_dossiers(),
            Suite::PrendreDossiers => {}
        }
        self.tout();
        self.question_suivante();
    }
    /// Dans une recherche, personne ne prévient de ce qui change : la liste suit ce qui vient d'être fait ici.
    fn suivre(&mut self, op: &Op, b: &Bilan) {
        for n in 0..self.onglets.len() {
            let o = &mut self.onglets[n];
            if o.liste.sorte != Sorte::Recherche || o.liste.v.is_empty() || b.traces.is_empty() && !(matches!(op, Op::Effacer { .. }) && b.question.is_empty()) {
                continue;
            }
            // Pas facile à dire, ou la recherche n'a pas fini : elle recommence.
            if matches!(op, Op::Annuler { .. }) || matches!(o.etat, Etat::Lecture(_)) || b.arrete && matches!(op, Op::Effacer { .. }) {
                self.charger(n, false);
                continue;
            }
            // Où chacun est parti. `None` : il n'est plus là.
            let partis: HashMap<String, Option<PathBuf>> = match op {
                Op::Effacer { v, .. } => v.iter().map(|p| (chemins::cle(p), None)).collect(),
                _ => b.traces.iter().filter_map(|t| match t {
                    Trace::Jete(a, _) => Some((chemins::cle(a), None)),
                    Trace::Bouge(a, z) => Some((chemins::cle(a), Some(z.clone()))),
                    Trace::Cree(_) => None,
                }).collect(),
            };
            let (mut l, mut ordre) = ((*o.liste).clone(), (*o.ordre).clone());
            let absents = l.suivre(&partis);
            ordre.retain(|i| !absents[*i as usize]);
            absents.iter().enumerate().filter(|x| *x.1).for_each(|(i, _)| o.choix.mettre(i as u32, false));
            (o.liste, o.ordre) = (Arc::new(l), Arc::new(ordre));
            o.foyer = o.foyer.min(o.ordre.len().saturating_sub(1));
            o.ancre = o.foyer;
            if n == self.ici {
                self.mesurer();
                let max = self.grille.defile_max();
                let o = self.onglet_mut();
                o.defile = o.defile.min(max);
                self.regarder_apercu();
            }
        }
    }
    fn fini(&mut self, op: Op, sens: Sens3, (onglet, mouvements): (u32, u32), b: Bilan) {
        let n = b.traces.len();
        // Ce qui est montré : ce que la personne vient de faire apparaître.
        if let Some(o) = self.onglets.iter_mut().find(|o| o.id == onglet) {
            if let Lieu::Dossier(ici) = &o.lieu {
                let v: Vec<PathBuf> = b.neufs.iter().filter(|p| p.parent().is_some_and(|d| chemins::meme(d, ici))).cloned().collect();
                // Si la personne a choisi autre chose entre-temps, son choix reste.
                if !v.is_empty() && (o.mouvements == mouvements || matches!(op, Op::NouveauDossier { .. })) {
                    (o.a_choisir, o.a_montrer) = (v, true);
                }
            }
        }
        self.suivre(&op, &b);
        if n > 0 {
            // Son bouton « Annuler » parlait de l'action d'avant.
            self.bulle = None;
            let pas = Pas { quand: maintenant(), v: b.traces.clone() };
            match sens {
                Sens3::Fait => {
                    self.annuler.push(pas);
                    self.refaire.clear();
                }
                Sens3::Defait => self.refaire.push(pas),
                Sens3::Refait => self.annuler.push(pas),
            }
            let trop = self.annuler.len().saturating_sub(50);
            self.annuler.drain(..trop);
        }
        let mut souci = b.souci.clone();
        if let (Op::Annuler { quand, .. }, true) = (&op, b.question.is_empty() || !b.definitifs.is_empty()) {
            if !b.reste.is_empty() && std::mem::replace(&mut self.ratee, *quand) == *quand {
                self.ratee = 0;
                souci = format!("{souci} {}", t("Cette étape est laissée de côté.")).trim_start().into();
            } else {
                self.remettre(Op::Annuler { v: b.reste.clone(), quand: *quand, sur: false }, sens);
            }
        }
        if !b.question.is_empty() {
            let adieu = || format!("{}\n{}", b.question, t("Tu ne pourras pas le reprendre."));
            let (titre, texte, oui, danger, suite) = match &op {
                Op::Restaurer { .. } => (t("La place est déjà prise"), b.question.clone(), t("Garder les deux"), false, Op::Restaurer { v: b.pris.clone(), cote: true }),
                // Seulement ceux que la question nomme : les autres sont déjà à la Corbeille.
                _ if !b.definitifs.is_empty() => (t("Supprimer pour toujours ?"), adieu(), t("Supprimer pour toujours"), true, Op::Effacer { v: b.definitifs.clone(), sur: true }),
                Op::Annuler { v, quand, .. } => (t("Annuler quand même ?"), b.question.clone(), t("Mettre à la Corbeille"), true, Op::Annuler { v: v.clone(), quand: *quand, sur: true }),
                Op::Jeter { v, .. } => (t("Mettre à la Corbeille ?"), b.question.clone(), t("Mettre à la Corbeille"), false, Op::Jeter { v: v.clone(), sur: true }),
                _ => return self.tout(),
            };
            self.questionner(Question { titre: titre.into(), texte, oui: oui.into(), danger, sur_oui: !danger, depuis: Instant::now(), suite: Suite::Operer(suite, if matches!(op, Op::Annuler { .. }) { sens } else { Sens3::Fait }) });
        }
        if !souci.is_empty() {
            self.dire(souci, false);
        } else {
            let un = b.neufs.first().or(match b.traces.first() { Some(Trace::Jete(a, _)) => Some(a), _ => None }).map(|p| chemins::nom(p)).unwrap_or_default();
            let phrase = |seul: &'static str, plusieurs: &'static str| if n == 1 { tf(seul, &[&un]) } else { tf(plusieurs, &[&n]) };
            let s = match (sens, &op) {
                _ if n == 0 => match (&op, b.arrete) {
                    (Op::Effacer { .. } | Op::Vider { .. }, false) => t("Supprimé pour toujours.").into(),
                    _ => String::new(),
                },
                (Sens3::Defait, _) => t("Annulé.").into(),
                (Sens3::Refait, _) => t("Refait.").into(),
                (_, Op::Copier { .. }) => phrase(mot("« %1 » copié."), mot("%1 éléments copiés.")),
                (_, Op::Deplacer { .. }) => phrase(mot("« %1 » déplacé."), mot("%1 éléments déplacés.")),
                (_, Op::Restaurer { .. }) => phrase(mot("« %1 » est revenu à sa place."), mot("%1 éléments sont revenus à leur place.")),
                (_, Op::Jeter { .. }) => phrase(mot("« %1 » est dans la Corbeille."), mot("%1 éléments sont dans la Corbeille.")),
                _ => String::new(),
            };
            let annulable = sens == Sens3::Fait && n > 0;
            if !s.is_empty() {
                self.dire(s, annulable);
            }
        }
        if let (Op::NouveauDossier { .. }, Some(p)) = (&op, b.neufs.first()) {
            // Comme dans l'Explorateur : le nom s'écrit tout de suite.
            self.a_renommer = Some(p.clone());
        }
        // Le dossier prévient de lui-même ; un disque réseau, pas toujours.
        self.relire();
        if n > 0 || matches!(op, Op::Effacer { .. } | Op::Vider { .. }) {
            self.regarder_disques();
        }
    }
}
impl Question {
    /// Le temps de la lire : ce qui était déjà en route ne compte pas.
    pub fn prete(&self) -> bool {
        self.depuis.elapsed() > Duration::from_millis(400)
    }
}
impl Onglet {
    pub fn ancre(&self) -> usize {
        self.ancre.min(self.ordre.len().saturating_sub(1))
    }
    pub fn ancrer(&mut self, pos: usize) {
        self.ancre = pos;
    }
    #[cfg(test)]
    pub fn numero(&self) -> u32 {
        self.numero
    }
}
impl Appli {
    /// Windows vient de créer ce fichier à la demande de la personne : son nom s'écrit, et Annuler le retire comme le reste.
    pub fn cree_par_windows(&mut self, p: PathBuf) {
        self.annuler.push(Pas { quand: maintenant(), v: vec![Trace::Cree(p.clone())] });
        self.refaire.clear();
        self.nommer(p);
    }
    /// Choisit cet élément dès que la liste le montre, et ouvre son nom.
    pub fn nommer(&mut self, p: PathBuf) {
        let o = self.onglet_mut();
        (o.a_choisir, o.a_montrer) = (vec![p.clone()], true);
        self.a_renommer = Some(p);
        self.relire();
    }
    /// Aucun menu ne survit à ce qu'il montrait.
    pub fn fermer_menu(&mut self) {
        let n = self.attentes.len();
        self.attentes.retain(|_, a| !matches!(a, Attente::Menu(c) if c.montre));
        if self.attentes.len() < n {
            // Après la ligne choisie, si elle est en route.
            self.apres.push(Apres::Aide(Demande::FermerMenu));
        }
        if self.menu.take().is_some() {
            self.minuteur(T_MENU, 0);
            self.apres.push(Apres::Bulles);
        }
        self.conge();
    }
    /// Une ligne de ce menu est choisie : il ne se ferme plus avec les autres.
    pub fn choisi_dans_le_menu(&mut self, id: u32) {
        if let Some(Attente::Menu(c)) = self.attentes.get_mut(&id) {
            c.montre = false;
        }
    }
    pub fn attendre_menu(&mut self, c: Clique) -> u32 {
        let id = self.un_numero();
        self.attentes.insert(id, Attente::Menu(c));
        id
    }
    pub fn ouvrir_fichier(&mut self, chemin: PathBuf) {
        let (id, onglet) = (self.un_numero(), self.onglet().id);
        self.attentes.insert(id, Attente::Ouvrir(onglet));
        self.apres.push(Apres::Aide(Demande::Ouvrir { id, chemin }));
    }
    /// Ctrl + Z et Ctrl + Y.
    pub fn defaire(&mut self, refaire: bool) {
        if self.operations_en_cours() {
            return self.dire(t("Une opération est encore en cours.").into(), false);
        }
        let (pile, sens) = if refaire { (&mut self.refaire, Sens3::Refait) } else { (&mut self.annuler, Sens3::Defait) };
        match pile.pop() {
            Some(p) => drop(self.operer_sens(Op::Annuler { v: p.v, quand: p.quand, sur: false }, sens)),
            None => self.dire(if refaire { t("Rien à refaire.") } else { t("Rien à annuler.") }.into(), false),
        }
    }
    pub fn peut_annuler(&self) -> bool {
        !self.annuler.is_empty() && !self.operations_en_cours()
    }
    pub fn cadre(&self) -> Option<&Cadre> {
        match &self.tenu {
            Some(Tenu::Cadre(c)) => Some(c),
            _ => None,
        }
    }
    /// La souris tient un cadre : tout ce qu'il touche est choisi.
    pub fn etirer(&mut self, x: f32, y: f32) {
        let g = self.grille;
        let o = &mut self.onglets[self.ici];
        let Some(Tenu::Cadre(c)) = &mut self.tenu else { return };
        // Tenu au-delà du bord, il fait avancer la liste.
        let dehors = if y < g.zone.y { y - g.zone.y } else { (y - g.zone.bas()).max(0.0) };
        o.defile = (o.defile + dehors as f64 * 0.5).clamp(0.0, g.defile_max());
        c.a = (x, (y - g.zone.y) as f64 + o.defile);
        let mut neuf = c.avant.clone();
        for p in g.dans((c.de.0.min(c.a.0), c.de.0.max(c.a.0)), (c.de.1.min(c.a.1), c.de.1.max(c.a.1))) {
            if let Some(i) = o.elem(p) {
                neuf.mettre(i, true);
                o.foyer = p;
            }
        }
        o.choix = neuf;
        o.mouvements += 1;
        self.minuteur(T_CADRE, if dehors != 0.0 { 40 } else { 0 });
        self.tout();
    }
    pub fn commencer_cadre(&mut self, x: f32, y: f32, garder: bool) {
        let o = self.onglet();
        let (de, avant) = ((x, (y - self.grille.zone.y) as f64 + o.defile), if garder { o.choix.clone() } else { Choix::default() });
        self.tenu = Some(Tenu::Cadre(Cadre { de, a: de, avant }));
    }
}
