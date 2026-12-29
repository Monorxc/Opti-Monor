//! Ce que le lecteur sait et décide. Aucun dessin ici (`pages.rs`), et presque rien de Windows (`fenetre.rs`).
use crate::catalogue::*;
use crate::file::{File, Repeter};
use crate::images::{self, Images};
use crate::langue::{t, tf};
use crate::lecteur::{self, Demande, Dit, Quoi};
use crate::obtenir::{self, Version};
use crate::paroles::{self, Paroles};
use crate::reglages::{Module, Reglages};
use crate::soloist::{self, Cle, Etape, Officiel, Ordre, Panne};
use crate::son::{Reglage, Voix};
use crate::spotify::Lien;
use crate::themes::{dominantes, Teintes, THEMES};
use crate::toile::{r, Image, Toile, C, R};
use crate::touches::Touches;
use crate::travail::{Messager, Ouvriers};
use crate::{demo, fichiers};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Connexion,
    Accueil,
    Recherche,
    Liste(Mot),
    Fichiers,
    Modules,
    Egaliseur,
    /// La mise en route du moteur officiel de Spotify.
    Soloist,
}
/// Ce qui se demande sur cette page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pas {
    Prendre,
    Arreter,
    /// Une archive déjà téléchargée.
    Fichier,
    PageOfficielle,
    PageCle,
    Coller,
    Valider,
    Demarrer,
    Oublier,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panneau {
    File,
    Paroles,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forme {
    Normale,
    Mini,
    Cinema,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sommeil {
    Jamais,
    Dans(u32),
    FinDuTitre,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Geste {
    Rien,
    Reduire,
    Agrandir,
    Fermer,
    Retour,
    Champ,
    Effacer,
    Aller(Page),
    Montrer(Panneau),
    Forme(Forme),
    Lire,
    /// Les deux boutons distincts de Windows : chacun ne fait qu'une chose.
    Reprise,
    Pause,
    Suivant,
    Precedent,
    Hasard,
    Repeter,
    Muet,
    Position,
    Volume,
    /// Un titre de la page.
    Jouer(usize),
    Enfiler(usize),
    MenuTitre(usize),
    ToutJouer(bool),
    /// Un titre de la suite, puis un titre ajouté à la main.
    Sauter(usize),
    Retirer(usize),
    ViderFile,
    Module(Module),
    Economie,
    Theme(usize),
    Bande(usize),
    Egalisation(usize),
    Fondu(u32),
    Qualite(u32),
    StyleCinema(u8),
    MenuSommeil,
    Sommeil(Sommeil),
    Connecter,
    /// Avec le jeton de la dernière fois.
    Reprendre,
    Annuler,
    Deconnecter,
    Demo,
    ChoisirDossier,
    Defiler,
    DefilerPanneau,
    /// Vrai : le moteur officiel.
    Moteur(bool),
    Soloist(Pas),
    /// Le champ de la clé personnelle.
    Cle,
    FermerAvis,
    /// La page de Spotify de ce titre, de cet album ou de cette playlist, dans le navigateur.
    DansSpotify(Mot),
    /// Le menu d'une carte ou d'une playlist.
    MenuCarte(Mot),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Compte {
    Aucun,
    /// Le jeton de la dernière fois est là, mais rien n'est encore parti sur Internet.
    Garde,
    /// La personne est dans son navigateur.
    Navigateur,
    EnCours,
    Connecte(String),
    Souci(String),
}
/// Ce qui arrive d'ailleurs que de la fenêtre.
pub enum Nouvelle {
    Son(u64, Dit),
    /// Le titre se termine bientôt : on peut préparer le suivant.
    Bientot(u64),
    Image(images::Cle, Option<Image>),
    Paroles(Mot, std::result::Result<Paroles, String>),
    /// Le numéro de la lecture du dossier, ce qu'elle a trouvé, et si elle est finie.
    Fichiers(u32, Vec<Titre>, bool),
    Compte(Compte),
    /// Le nom affiché du compte.
    Nom(String),
    Playlists(Vec<Carte>),
    Liste(Liste),
    Titres(Vec<Titre>),
    Geste(Geste),
    Soloist(Etape, Option<Version>),
    /// Ce titre a été choisi dans l'application Spotify, pour qu'on le joue ici.
    Ailleurs(Titre),
    /// Le volume a été changé dans l'application Spotify.
    Volume(f32),
    /// La qualité que Soloist annonce.
    Qualite(String),
}
/// Ce que la fenêtre doit faire une fois l'état rendu : ces appels envoient aussitôt d'autres messages.
#[derive(Clone, Debug, PartialEq)]
pub enum Apres {
    Reduire,
    Agrandir,
    Fermer,
    Forme(Forme),
    ChoisirDossier,
    ChoisirArchive,
    /// Une page du site de Spotify, dans le navigateur de la personne.
    Ouvrir(String),
    CollerCle,
    /// Le cadre de Windows doit suivre le thème.
    Habiller,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etat {
    Arret,
    Charge,
    Joue,
    Pause,
}
pub struct Zone {
    pub r: R,
    pub geste: Geste,
    pub aide: &'static str,
}
/// Ce qui demande une décision : il reste là jusqu'à ce qu'on le ferme.
pub struct Avis {
    pub texte: String,
    pub boutons: Vec<(&'static str, Geste)>,
}
pub struct Menu {
    pub coin: (f32, f32),
    pub lignes: Vec<(String, Geste, bool)>,
}

pub const T_SECONDE: usize = 1;
pub const T_PAROLE: usize = 2;
pub const T_FONDU: usize = 3;
pub const T_REPOS: usize = 4;
pub const T_SOMMEIL: usize = 5;
pub const T_BULLE: usize = 6;
pub const T_CHERCHE: usize = 7;
pub const T_GARDER: usize = 8;
pub const T_HORLOGE: usize = 9;
pub const T_AIDE: usize = 10;
pub const T_FIN: usize = 11;

/// Une fin annoncée plus tôt que ça avant la vraie : c'est Internet qui a manqué, pas la chanson qui est finie.
const LOIN_DE_LA_FIN: u32 = 5000;
/// La file, quand le titre a été choisi dans l'application Spotify : la suite est chez elle.
const AILLEURS: &str = "spotify:ailleurs";

pub struct Appli {
    pub f: HWND,
    pub toile: Option<Toile>,
    pub k: f32,
    pub taille: (f32, f32),
    pub cachee: bool,
    pub grande: bool,
    pub active: bool,
    pub forme: Forme,
    pub page: Page,
    pub avant: Vec<(Page, f32)>,
    pub panneau: Option<Panneau>,
    pub defile: f32,
    pub defile_max: f32,
    pub defile_panneau: f32,
    pub defile_panneau_max: f32,
    pub zones: Vec<Zone>,
    pub souris: (f32, f32),
    pub survol: Option<(Geste, R)>,
    pub tenu: Option<(Geste, R)>,
    pub enfonce: Option<Geste>,
    pub focus: Option<Geste>,
    /// Le nom d'un bouton sans texte, quand la souris s'y arrête.
    pub aide: Option<(&'static str, R)>,
    pub menu: Option<Menu>,
    pub bulle: String,
    pub avis: Option<Avis>,
    pub champ: String,
    pub champ_tout: bool,
    pub cherche: Mot,
    pub apres: Vec<Apres>,

    pub reglages: Reglages,
    pub donnees: PathBuf,
    pub teintes: Teintes,
    /// La pochette d'où viennent les couleurs en ce moment.
    couleurs_de: Mot,
    pub compte: Compte,
    pub demo: bool,
    pub playlists: Vec<Carte>,
    pub listes: Vec<Rc<Liste>>,
    /// Les titres dont on a déjà demandé la fiche pour cette page.
    demandes: HashSet<Mot>,
    pub fichiers: Rc<Liste>,
    /// Le numéro de la dernière lecture du dossier : une plus ancienne s'arrête d'elle-même.
    tour: Arc<AtomicU32>,
    /// La recherche en cours se fait dans les fichiers de ce PC.
    cherche_ici: bool,
    /// Quand on a cliqué sur « Se connecter ».
    clic: Option<Instant>,
    pub images: Images,
    pub paroles: Option<(Mot, std::result::Result<Paroles, String>)>,
    paroles_demandees: Mot,

    pub file: File,
    pub etat: Etat,
    base: u32,
    depuis: Instant,
    pub numero: u64,
    voix: Option<Arc<Voix>>,
    /// Le titre en cours vient de Spotify.
    par_spotify: bool,
    /// Et c'est Soloist qui le joue.
    par_soloist: bool,
    /// Le fichier qui s'éteint pendant un fondu.
    partante: Option<Arc<Voix>>,
    /// Pendant ce fondu, c'est un titre de Spotify qui s'éteint, et un fichier de ce PC qui commence.
    /// Mis en pause avant de s'entendre : il se chargera encore à la reprise.
    pas_encore: bool,
    /// Le titre dont on laisse finir la réserve.
    fin_de: u64,
    /// Le titre qui s'est arrêté trop tôt la dernière fois, et où.
    coupe_a: Option<(Mot, u32)>,
    ratees: u32,
    volume_avant: f32,
    pub sommeil: Sommeil,
    pub son: Arc<Reglage>,
    pub lien: Option<Lien>,
    pub officiel: Option<Officiel>,
    pub etape: Etape,
    pub version: Option<Version>,
    /// Les trois étapes de la mise en route, déjà faites ou non.
    pub jalons: [bool; 3],
    /// Ce qui n'a pas marché la dernière fois.
    pub souci_soloist: String,
    /// La clé pendant qu'on l'écrit. Jamais montrée, effacée dès qu'elle est donnée.
    pub cle: Vec<u8>,
    pub qualite_soloist: String,
    /// La fin proche de cette version n'est dite qu'une fois par ouverture.
    fin_dite: bool,
    pub touches: Option<Touches>,
    pub messager: Messager<Nouvelle>,
    pub ouvriers: Ouvriers,
    /// Ce qui se redessine à chaque seconde.
    pub z_progres: R,
    /// Les photos des essais : tout se charge sur place.
    pub sur_place: bool,
    pub sans_touches: bool,
}

impl Appli {
    pub fn nouvelle(f: HWND, k: f32, donnees: PathBuf, reglages: Reglages, messager: Messager<Nouvelle>) -> windows::core::Result<Appli> {
        let file = file_neuve(&reglages);
        let son = Arc::new(Reglage::default());
        son.volume(reglages.volume);
        let (etape, version) = soloist::sur_place(&donnees);
        let jalons = soloist::jalons(&donnees);
        let mut a = Appli {
            f, toile: Some(Toile::nouvelle(k)?), k, taille: (1180.0, 760.0), cachee: false, grande: false, active: true, forme: Forme::Normale,
            page: if crate::SPOTIFY { Page::Connexion } else { Page::Accueil }, avant: vec![], panneau: None, defile: 0.0, defile_max: 0.0, defile_panneau: 0.0, defile_panneau_max: 0.0,
            zones: vec![], souris: (-1.0, -1.0), survol: None, tenu: None, enfonce: None, focus: None, aide: None, menu: None, bulle: String::new(), avis: None, champ: String::new(), champ_tout: false, cherche: "".into(), apres: vec![],
            teintes: Teintes::nouvelles(&THEMES[reglages.theme], None), couleurs_de: "".into(), reglages, donnees, compte: Compte::Aucun, demo: false, playlists: vec![], listes: vec![], demandes: HashSet::new(),
            fichiers: Rc::new(Liste { genre: Genre::Fichiers, uri: "fichiers".into(), ..Default::default() }), tour: Arc::default(), cherche_ici: false, clic: None, images: Images::default(), paroles: None, paroles_demandees: "".into(),
            file, etat: Etat::Arret, base: 0, depuis: Instant::now(), numero: 0, voix: None, par_spotify: false, par_soloist: false, partante: None, pas_encore: false, fin_de: 0, coupe_a: None, ratees: 0, volume_avant: 0.6, sommeil: Sommeil::Jamais, son, lien: None, officiel: None, etape, version, jalons, souci_soloist: String::new(), cle: Vec::with_capacity(soloist::MAX_CLE), qualite_soloist: String::new(), fin_dite: false, touches: None,
            messager, ouvriers: Ouvriers::default(), z_progres: R::default(), sur_place: false, sans_touches: false,
        };
        a.budgets();
        a.regler_son();
        Ok(a)
    }

    // ------------------------------------------------------------- La fenêtre ------
    pub fn tout(&self) {
        self.redire(None);
    }
    /// Tout le dessin est-il à refaire, ou seulement une partie ? `z` en points de l'écran.
    pub fn entiere(&self, z: &RECT) -> bool {
        z.left <= 0 && z.top <= 0 && z.right as f32 >= self.taille.0 * self.k - 1.0 && z.bottom as f32 >= self.taille.1 * self.k - 1.0
    }
    pub fn redire(&self, z: Option<R>) {
        if self.f.is_invalid() || self.cachee {
            return;
        }
        let p = z.map(|z| {
            let k = self.k;
            RECT { left: (z.x * k).floor() as i32 - 3, top: (z.y * k).floor() as i32 - 3, right: (z.droite() * k).ceil() as i32 + 3, bottom: (z.bas() * k).ceil() as i32 + 3 }
        });
        let _ = unsafe { InvalidateRect(Some(self.f), p.as_ref().map(|p| p as *const RECT), false) };
    }
    /// Dans `ms` ; 0 : plus jamais.
    pub fn minuteur(&self, n: usize, ms: u32) {
        if self.f.is_invalid() {
            return;
        }
        unsafe {
            if ms == 0 {
                let _ = KillTimer(Some(self.f), n);
            } else {
                SetTimer(Some(self.f), n, ms, None);
            }
        }
    }
    pub fn dire(&mut self, s: impl Into<String>) {
        self.bulle = s.into();
        self.minuteur(T_BULLE, 5000);
        self.tout();
    }
    pub fn trouver(&self, x: f32, y: f32) -> Option<&Zone> {
        self.zones.iter().rev().find(|z| z.r.contient(x, y))
    }
    /// Ce qu'ouvre un clic droit à cet endroit : le menu d'un titre, d'un album ou d'une playlist.
    pub fn menu_sous(&self, (x, y): (f32, f32)) -> Option<Geste> {
        self.zones.iter().rev().filter(|z| z.r.contient(x, y)).find_map(|z| match &z.geste {
            Geste::Jouer(n) => Some(Geste::MenuTitre(*n)),
            Geste::Aller(Page::Liste(uri)) => Some(Geste::MenuCarte(uri.clone())),
            _ => None,
        })
    }
    fn budgets(&mut self) {
        self.images.budget = if self.reglages.economie { 1 << 20 } else { 6 << 20 };
    }
    fn max_listes(&self) -> usize {
        if self.reglages.economie { 2 } else { 8 }
    }
    /// Une pochette, à la taille où elle se voit. L'économie de mémoire limite les grandes.
    pub fn image(&mut self, uri: &Mot, cote: f32) -> Option<Rc<Image>> {
        let max = if self.reglages.economie { 160 } else { 640 };
        let px = ((cote * self.k).round() as u16).clamp(16, max);
        self.images.obtenir(uri, px)
    }
    /// Lance ce que la dernière image a demandé. Rend vrai s'il faut repeindre tout de suite (essais).
    pub fn charger_images(&mut self) -> bool {
        let v = std::mem::take(&mut self.images.a_demander);
        let oui = !v.is_empty();
        for c in v {
            if self.sur_place {
                let i = images::charger(&c.0, c.1);
                self.nouvelle_image(c, i);
            } else {
                let m = self.messager.clone();
                self.ouvriers.faire_si_vu(move || {
                    let i = images::charger(&c.0, c.1);
                    m.dire(Nouvelle::Image(c, i));
                });
            }
        }
        oui && self.sur_place
    }
    fn nouvelle_image(&mut self, c: images::Cle, i: Option<Image>) {
        if self.cachee {
            return;
        }
        self.images.arrivee(c, i);
        self.couleurs();
        self.tout();
    }
    /// La fenêtre est cachée : les images partent, et les pages qu'on peut redemander.
    pub fn cacher(&mut self, oui: bool) {
        if self.cachee == oui {
            return;
        }
        self.cachee = oui;
        if oui {
            self.ouvriers.oublier();
            self.images.vider();
            if let Some(t) = &mut self.toile {
                t.tout_liberer();
            }
            // La page ouverte reste, et une recherche avec ses résultats.
            let garde = self.liste_page().map(|l| l.uri.clone());
            self.listes.retain(|l| Some(&l.uri) == garde.as_ref());
            self.zones = vec![];
            [T_SECONDE, T_PAROLE, T_REPOS, T_HORLOGE].iter().for_each(|m| self.minuteur(*m, 0));
            crate::fenetre::rendre_la_memoire();
        } else {
            // Le titre a pu changer entre-temps.
            self.couleurs();
            self.chercher_paroles();
            self.battre();
            self.tout();
        }
    }

    // ------------------------------------------------------------ Les couleurs ------
    /// Prend les couleurs du titre en cours, si ce module est allumé. Une petite image suffit.
    pub fn couleurs(&mut self) {
        if self.cachee {
            return;
        }
        let voulue = if self.reglages.allume(Module::Couleurs) { self.file.actuel().map(|t| t.pochette.clone()).unwrap_or_default() } else { "".into() };
        if voulue == self.couleurs_de {
            return;
        }
        let trois: Option<[C; 3]> = if voulue.is_empty() {
            None
        } else {
            match self.images.obtenir(&voulue, 48) {
                Some(i) => Some(dominantes(&i)),
                None => {
                    self.charger_images();
                    match self.images.obtenir(&voulue, 48) {
                        Some(i) => Some(dominantes(&i)),
                        // Pas de pochette : les couleurs du thème, pas celles du titre d'avant.
                        None if self.images.ratee(&voulue, 48) => None,
                        None => return,
                    }
                }
            }
        };
        self.couleurs_de = voulue;
        self.teintes = Teintes::nouvelles(&THEMES[self.reglages.theme], trois);
        self.tout();
    }
    fn refaire_couleurs(&mut self) {
        self.apres.push(Apres::Habiller);
        self.couleurs_de = "\0".into();
        self.teintes = Teintes::nouvelles(&THEMES[self.reglages.theme], None);
        self.couleurs();
        self.tout();
    }

    // --------------------------------------------------------------- La lecture ------
    pub fn position(&self) -> u32 {
        let p = self.base + if self.etat == Etat::Joue { self.depuis.elapsed().as_millis() as u32 } else { 0 };
        match self.file.actuel() {
            Some(t) if t.duree > 0 => p.min(t.duree),
            _ => p,
        }
    }
    pub fn duree(&self) -> u32 {
        self.file.actuel().map_or(0, |t| t.duree)
    }
    /// Coupe la voix en cours : tout de suite, ou en fondu.
    fn couper(&mut self, fondu: Duration) {
        self.taire_la_partante();
        if let Some(v) = self.voix.take() {
            if fondu.is_zero() {
                v.dire(|o| o.arret = true);
            } else {
                v.partir(fondu);
                self.partante = Some(v);
            }
        }
        if self.par_spotify {
            self.au_moteur(Demande::Arreter(Duration::ZERO));
            self.par_spotify = false;
        }
    }
    /// À celui des deux moteurs qui joue ce titre de Spotify.
    fn au_moteur(&self, d: Demande) {
        if self.par_soloist {
            self.a_soloist(Ordre::Lecture(d));
        } else if let Some(l) = &self.lien {
            l.dire(d);
        }
    }
    fn a_soloist(&self, o: Ordre) {
        if let Some(s) = &self.officiel {
            s.dire(o);
        }
    }
    /// Le titre qui s'éteignait en fondu se tait tout de suite.
    fn taire_la_partante(&mut self) {
        if let Some(v) = self.partante.take() {
            v.dire(|o| o.arret = true);
        }
    }
    fn lancer(&mut self, debut: u32, en_pause: bool, fondu: Duration) {
        let Some(titre) = self.file.actuel().cloned() else { return };
        let spotify = titre.uri.starts_with("spotify:");
        let officiel = self.reglages.officiel;
        // Spotify l'interdit : rien ne se mélange à un de ses titres, ni à celui qui part, ni à celui qui arrive.
        let fondu = if spotify || self.par_spotify { Duration::ZERO } else { fondu };
        // Deux titres de Spotify à la suite : c'est lui qui passe de l'un à l'autre, sans trou.
        if spotify && self.par_spotify && self.par_soloist == officiel { self.taire_la_partante() } else { self.couper(fondu) }
        self.numero += 1;
        let n = self.numero;
        // Les titres inventés de la démonstration se jouent en silence.
        self.son.muet.store(titre.uri.starts_with("demo:"), std::sync::atomic::Ordering::Relaxed);
        (self.etat, self.base, self.depuis, self.pas_encore) = (if en_pause { Etat::Pause } else { Etat::Charge }, debut, Instant::now(), true);
        if spotify {
            // Lui-même fait taire ses propres titres.
            (self.par_spotify, self.par_soloist) = (true, officiel);
            match &self.lien {
                _ if officiel && !self.etape.en_route() => {
                    (self.par_spotify, self.etat) = (false, Etat::Arret);
                    self.proposer();
                }
                _ if officiel => {
                    self.ouvrir_soloist();
                    self.a_soloist(Ordre::Lecture(Demande::Jouer { numero: n, uri: titre.uri.clone(), debut, en_pause, fondu: Duration::ZERO }));
                }
                Some(l) => l.dire(Demande::Jouer { numero: n, uri: titre.uri.clone(), debut, en_pause, fondu }),
                None => {
                    self.etat = Etat::Arret;
                    self.dire(t("Connecte-toi à Spotify pour écouter ce titre."));
                }
            }
        } else {
            let quoi = match titre.uri.strip_prefix("fichier:") {
                Some(f) => Quoi::Fichier(f.into()),
                None => Quoi::Note(196.0 + (n % 5) as f32 * 32.0, titre.duree),
            };
            let m = self.messager.clone();
            if !self.sur_place {
                self.voix = Some(lecteur::jouer(quoi, debut, en_pause, fondu, self.son.clone(), move |d| m.dire(Nouvelle::Son(n, d))));
            }
        }
        self.titre_change();
    }
    fn titre_change(&mut self) {
        let manque = self.file.inconnus(12);
        if let Some(l) = self.lien.as_ref().filter(|_| !manque.is_empty()) {
            l.dire(Demande::Titres(manque));
        }
        self.defile_panneau = 0.0;
        self.couleurs();
        self.chercher_paroles();
        self.montrer_touches();
        self.battre();
        self.tout();
    }
    fn montrer_touches(&mut self) {
        let (joue, pos) = (matches!(self.etat, Etat::Joue | Etat::Charge), self.position());
        if let Some(m) = &mut self.touches {
            match self.file.actuel() {
                Some(titre) => m.montrer(titre, joue, pos),
                None => m.cacher(),
            }
        }
    }
    /// Remet les réveils à l'heure : la seconde suivante, la phrase suivante, le fondu. Aucun en pause ou fenêtre cachée.
    pub fn battre(&mut self) {
        let (joue, p, d) = (self.etat == Etat::Joue, self.position(), self.duree());
        let vue = joue && !self.cachee;
        self.minuteur(T_SECONDE, if vue && (d == 0 || p < d) { 1010 - p % 1000 } else { 0 });
        let phrase = match (&self.paroles, vue && self.paroles_visibles()) {
            (Some((_, Ok(Paroles::Calees(v)))), true) => paroles::prochain(v, p).map_or(0, |ms| ms.max(1) + 5),
            _ => 0,
        };
        self.minuteur(T_PAROLE, phrase);
        let f = self.fondu();
        let reste = d.saturating_sub(p + f);
        self.minuteur(T_FONDU, if joue && f > 0 && d > f * 2 && reste > 0 { reste } else { 0 });
        let horloge = !self.cachee && self.forme == Forme::Cinema && self.reglages.cinema == 2;
        self.minuteur(T_HORLOGE, if horloge { 60_050 - heure().2 * 1000 } else { 0 });
    }
    fn fondu(&self) -> u32 {
        let spotify = |t: Option<&Titre>| t.is_some_and(|t| t.uri.starts_with("spotify:"));
        // Seulement entre deux fichiers de ce PC, quel que soit le moteur.
        if !self.reglages.allume(Module::Fondu) || spotify(self.file.actuel()) || spotify(self.file.prochain(false)) {
            return 0;
        }
        self.reglages.fondu * 1000
    }
    pub fn paroles_visibles(&self) -> bool {
        self.reglages.allume(Module::Paroles) && match self.forme {
            Forme::Normale => self.panneau == Some(Panneau::Paroles),
            Forme::Cinema => self.reglages.cinema == 1,
            Forme::Mini => false,
        }
    }
    /// Demande les paroles du titre en cours : seulement si le module est allumé et qu'on les regarde, fenêtre ouverte.
    pub fn chercher_paroles(&mut self) {
        if self.cachee || !self.paroles_visibles() {
            return;
        }
        let Some(x) = self.file.actuel().filter(|x| !x.nom.is_empty()).cloned() else { return };
        if self.paroles_demandees == x.uri {
            return;
        }
        self.paroles_demandees = x.uri.clone();
        self.paroles = None;
        if x.uri.starts_with("demo:") {
            self.paroles = Some((x.uri, Ok(Paroles::Calees(demo::paroles(x.duree)))));
            return;
        }
        // Un fichier sans étiquette n'a que son nom : il ne regarde que la personne, et ne trouverait rien.
        if x.artistes.trim().is_empty() {
            self.paroles = Some((x.uri, Err(t("Ce titre n'a pas de nom d'artiste : ses paroles ne sont pas cherchées.").into())));
            return;
        }
        let m = self.messager.clone();
        self.ouvriers.faire(move || {
            let premier = x.artistes.split(", ").next().unwrap_or("");
            let r = paroles::demander(&x.nom, premier, &x.album, x.duree);
            m.dire(Nouvelle::Paroles(x.uri, r));
        });
    }
    pub fn lire_ou_pause(&mut self) {
        match self.etat {
            Etat::Joue | Etat::Charge => {
                self.pas_encore = self.etat == Etat::Charge;
                (self.base, self.etat) = (self.position(), Etat::Pause);
                self.taire_la_partante();
                self.ordonner(true);
            }
            Etat::Pause if self.voix.is_some() || self.par_spotify => {
                (self.depuis, self.etat) = (Instant::now(), if self.pas_encore { Etat::Charge } else { Etat::Joue });
                self.ordonner(false);
            }
            _ if self.sur_place && !self.file.vide() => (self.depuis, self.etat) = (Instant::now(), Etat::Joue),
            _ if !self.file.vide() => self.lancer(self.base, false, Duration::ZERO),
            _ => self.jouer(0),
        }
        self.montrer_touches();
        self.battre();
        self.tout();
    }
    fn ordonner(&self, pause: bool) {
        if let Some(v) = &self.voix {
            v.dire(|o| o.pause = pause);
        } else if self.par_spotify {
            self.au_moteur(Demande::Pause(pause));
        }
    }
    pub fn aller_a(&mut self, ms: u32) {
        let ms = ms.min(self.duree().saturating_sub(500));
        (self.base, self.depuis) = (ms, Instant::now());
        if let Some(v) = &self.voix {
            v.dire(|o| (o.aller, o.vider) = (Some(ms), false));
        } else if self.par_spotify {
            self.au_moteur(Demande::Aller(ms));
        }
        self.montrer_touches();
        self.battre();
        self.tout();
    }
    pub fn volume(&mut self, v: f32) {
        self.reglages.volume = v.clamp(0.0, 1.0);
        self.son.volume(self.reglages.volume);
        if let Some(v) = &self.voix {
            v.reveiller();
        }
        if let Some(l) = &self.lien {
            l.reveiller();
        }
        self.a_soloist(Ordre::Volume((self.reglages.volume * 100.0).round() as u8));
        self.garder();
        self.tout();
    }
    /// Le titre vient de l'application Spotify, et rien n'a été ajouté ici.
    fn suite_ailleurs(&self) -> bool {
        self.par_spotify && self.par_soloist && self.file.source == AILLEURS && self.file.ajoutes().is_empty()
    }
    pub fn suivant(&mut self) {
        if self.suite_ailleurs() {
            return self.a_soloist(Ordre::Passer(true));
        }
        if self.file.avancer(true) { self.lancer(0, false, Duration::ZERO) } else { self.arreter() }
    }
    pub fn precedent(&mut self) {
        if self.suite_ailleurs() && self.position() <= 3000 {
            return self.a_soloist(Ordre::Passer(false));
        }
        // Comme partout : après trois secondes, on revient d'abord au début.
        if self.position() > 3000 || !self.file.reculer() { self.aller_a(0) } else { self.lancer(0, false, Duration::ZERO) }
    }
    fn arreter(&mut self) {
        self.arreter_a(0);
    }
    fn arreter_a(&mut self, ms: u32) {
        self.couper(Duration::ZERO);
        // Ce que l'ancien titre dit encore ne compte plus.
        self.numero += 1;
        (self.etat, self.base) = (Etat::Arret, ms);
        self.montrer_touches();
        self.battre();
        self.tout();
    }
    /// Arrêté par la connexion, pas par le titre : on reste dessus, et « Lecture » reprendra là.
    fn coupe(&mut self, raison: String) {
        self.arreter_a(self.position());
        self.dire(raison);
    }
    /// Met en pause, si ce n'est pas déjà fait.
    pub fn en_pause(&mut self) {
        if matches!(self.etat, Etat::Joue | Etat::Charge) {
            self.lire_ou_pause();
        }
    }
    fn titre_fini(&mut self) {
        let ici = self.position();
        if self.par_spotify && !self.par_soloist && self.duree() > 0 && ici + LOIN_DE_LA_FIN < self.duree() {
            let uri = self.file.actuel().map(|t| t.uri.clone()).unwrap_or_default();
            // Deux fois au même endroit : la durée annoncée était fausse, il finit vraiment là.
            let encore = self.coupe_a.take().is_some_and(|(u, ms)| u == uri && ici.abs_diff(ms) < 3000);
            if !encore {
                self.coupe_a = Some((uri, ici));
                return self.coupe(t("La connexion à Spotify s'est coupée. « Lecture » reprendra ici.").into());
            }
        }
        (self.ratees, self.coupe_a) = (0, None);
        self.voix = None;
        // Entre deux titres de Spotify, la réserve se joue pendant que le suivant se prépare. Sinon, on la laisse finir : c'est la dernière demi-seconde.
        let enchaine = self.sommeil != Sommeil::FinDuTitre && self.file.prochain(false).is_some_and(|x| x.uri.starts_with("spotify:"));
        if self.par_spotify && !self.par_soloist && !enchaine {
            self.fin_de = self.numero;
            return self.minuteur(T_FIN, 550);
        }
        self.apres_la_fin();
    }
    fn apres_la_fin(&mut self) {
        if self.sommeil == Sommeil::FinDuTitre {
            self.sommeil = Sommeil::Jamais;
            return self.arreter();
        }
        if self.file.avancer(false) { self.lancer(0, self.etat == Etat::Pause, Duration::ZERO) } else { self.arreter() }
    }
    /// Joue la liste de la page, à partir du titre `n`.
    pub fn jouer(&mut self, n: usize) {
        if let Some(l) = self.liste_page() {
            self.jouer_liste(&l, Some(n));
        }
    }
    fn jouer_liste(&mut self, l: &Liste, n: Option<usize>) {
        if l.titres.is_empty() {
            return;
        }
        self.ratees = 0;
        self.file.poser(&l.uri, &l.nom, l.titres.clone(), n);
        self.lancer(0, false, Duration::ZERO);
    }

    // ----------------------------------------------------------------- Les pages ------
    pub fn liste_page(&self) -> Option<Rc<Liste>> {
        match &self.page {
            Page::Liste(u) => self.listes.iter().find(|l| l.uri == *u).cloned(),
            Page::Recherche => self.listes.iter().find(|l| l.uri.strip_prefix("recherche:") == Some(&self.cherche)).cloned(),
            Page::Fichiers => Some(self.fichiers.clone()),
            _ => None,
        }
    }
    pub fn aller(&mut self, p: Page) {
        if self.page != p {
            let d = self.defile;
            if self.page != Page::Connexion {
                self.avant.push((std::mem::replace(&mut self.page, p), d));
                if self.avant.len() > 30 {
                    self.avant.remove(0);
                }
            } else {
                self.page = p;
            }
            self.defile = 0.0;
        }
        self.focus = None;
        self.preparer();
        self.tout();
    }
    fn preparer(&mut self) {
        if self.page == Page::Soloist {
            // Ce qui est sur ce PC a pu changer depuis.
            self.jalons = soloist::jalons(&self.donnees);
            self.avis = None;
        } else {
            self.oublier_cle();
        }
        self.demandes = HashSet::new();
        if self.compte == Compte::Garde && matches!(&self.page, Page::Liste(u) if u.starts_with("spotify:")) {
            self.connecter(false);
        }
        match self.page.clone() {
            Page::Liste(u) => self.demander_liste(&u),
            Page::Recherche => self.chercher(),
            Page::Fichiers if self.fichiers.titres.is_empty() && !self.fichiers.attend => self.regarder_fichiers(),
            _ => {}
        }
    }
    fn demander_liste(&mut self, u: &Mot) {
        if self.listes.iter().any(|l| l.uri == *u && l.souci.is_empty()) {
            return;
        }
        if u.starts_with("demo:") {
            let l = if &**u == "demo:aimes" { Liste { uri: u.clone(), genre: Genre::Aimes, nom: t("Titres aimés").into(), titres: demo::aimes(), ..Default::default() } } else { demo::liste(u) };
            return self.ranger(l);
        }
        let genre = match u.split(':').nth(1) {
            Some("album") => Genre::Album,
            Some("artist") => Genre::Artiste,
            Some("playlist") => Genre::Playlist,
            _ => Genre::Aimes,
        };
        let connue = self.playlists.iter().chain(self.listes.iter().flat_map(|l| &l.cartes)).find(|c| c.uri == *u).cloned().unwrap_or_default();
        let nom = if genre == Genre::Aimes { t("Titres aimés").into() } else { connue.nom };
        self.ranger(Liste { sous: connue.sous, pochette: connue.pochette, ..Liste::en_route(u, &nom, genre) });
        if let Some(l) = &self.lien {
            l.dire(Demande::Liste(u.clone(), genre));
        }
    }
    /// Les titres montrés dont on n'a encore que l'adresse, et quelques-uns après. Une seule fois chacun.
    pub fn demander_titres(&mut self, l: &Liste, de: usize, a: usize) {
        let Some(lien) = &self.lien else { return };
        if !l.titres[de..a].iter().any(|t| t.nom.is_empty() && !self.demandes.contains(&t.uri)) {
            return;
        }
        let v: Vec<String> = l.titres[de..(a + 40).min(l.titres.len())].iter().filter(|t| t.nom.is_empty() && self.demandes.insert(t.uri.clone())).map(|t| t.uri.to_string()).collect();
        lien.dire(Demande::Titres(v));
    }
    pub fn ranger(&mut self, l: Liste) {
        self.listes.retain(|x| x.uri != l.uri);
        self.listes.push(Rc::new(l));
        self.elaguer();
    }
    /// Jette les listes les plus anciennes. Jamais celle qui se voit, ni la dernière arrivée.
    fn elaguer(&mut self) {
        let vue = self.liste_page().map(|l| l.uri.clone());
        while self.listes.len() > self.max_listes() {
            let n = self.listes.len() - 1;
            let Some(i) = self.listes[..n].iter().position(|l| Some(&l.uri) != vue.as_ref()) else { break };
            self.listes.remove(i);
        }
    }
    pub fn aimes(&self) -> Mot {
        if self.demo { "demo:aimes".into() } else { "spotify:collection".into() }
    }
    pub fn a_une_source(&self) -> bool {
        self.demo || matches!(self.compte, Compte::Connecte(_) | Compte::Garde)
    }
    pub fn regarder_fichiers(&mut self) {
        let Some(d) = self.reglages.dossier.clone().or_else(fichiers::dossier) else { return };
        let nom: Mot = d.file_name().unwrap_or(d.as_os_str()).to_string_lossy().as_ref().into();
        self.fichiers = Rc::new(Liste { sous: d.to_string_lossy().as_ref().into(), nom, attend: true, uri: "fichiers".into(), genre: Genre::Fichiers, ..Default::default() });
        let (m, tour) = (self.messager.clone(), self.tour.clone());
        let n = tour.fetch_add(1, Relaxed) + 1;
        self.ouvriers.faire(move || {
            let v = fichiers::trouver(&d);
            for p in v.chunks(40) {
                // Un autre dossier a été choisi : celui-ci n'intéresse plus personne.
                if tour.load(Relaxed) != n {
                    return;
                }
                m.dire(Nouvelle::Fichiers(n, p.iter().map(|f| fichiers::lire(f)).collect(), false));
            }
            m.dire(Nouvelle::Fichiers(n, vec![], true));
        });
    }
    pub fn lancer_recherche(&mut self) {
        let q = self.champ.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.cherche = q.as_str().into();
        self.defile = 0.0;
        if self.page == Page::Recherche { self.chercher() } else { self.aller(Page::Recherche) }
        self.tout();
    }
    /// Cherche `cherche`, si ses résultats ne sont pas déjà là : sur Spotify quand on y est connecté, sinon dans les fichiers de ce PC.
    fn chercher(&mut self) {
        let q = self.cherche.clone();
        if q.is_empty() {
            return;
        }
        if self.compte == Compte::Garde {
            self.connecter(false);
        }
        let uri = format!("recherche:{q}");
        self.cherche_ici = !self.demo && !(self.reglages.compte && self.lien.is_some());
        if self.cherche_ici {
            // Toujours refaite : le dossier a pu être lu entre-temps, ou ne pas l'être encore.
            if self.fichiers.titres.is_empty() && !self.fichiers.attend {
                self.regarder_fichiers();
            }
            let titres = trouves(&self.fichiers.titres, &q);
            return self.ranger(Liste { titres, attend: self.fichiers.attend, ..Liste::en_route(&uri, &q, Genre::Recherche) });
        }
        if self.listes.iter().any(|l| *l.uri == *uri && l.souci.is_empty()) {
            return;
        }
        if self.demo {
            return self.ranger(demo::chercher(&q));
        }
        self.ranger(Liste::en_route(&uri, &q, Genre::Recherche));
        if let Some(l) = &self.lien {
            l.dire(Demande::Chercher(q.to_string()));
        }
    }

    // ---------------------------------------------------------------- Les gestes ------
    pub fn garder(&self) {
        self.minuteur(T_GARDER, 1200);
    }
    pub fn garder_maintenant(&self) {
        self.minuteur(T_GARDER, 0);
        if !self.sur_place {
            let _ = self.reglages.garder(&self.donnees);
        }
    }
    fn regler_son(&mut self) {
        self.son.egaliseur(self.reglages.allume(Module::Egaliseur).then_some(self.reglages.bandes));
    }
    pub fn module(&mut self, m: Module, oui: bool) {
        self.reglages.allumes[m as usize] = oui;
        match m {
            Module::Paroles => {
                if !oui {
                    (self.paroles, self.paroles_demandees) = (None, "".into());
                    if self.panneau == Some(Panneau::Paroles) {
                        self.panneau = None;
                    }
                }
            }
            Module::Touches => {
                self.touches = if oui && !self.demo && !self.sans_touches { Touches::nouvelles(self.f, &self.messager) } else { None };
                self.montrer_touches();
            }
            Module::Couleurs => self.refaire_couleurs(),
            Module::Egaliseur => self.regler_son(),
            Module::Fondu | Module::Cinema => {}
        }
        self.battre();
        self.garder();
        self.tout();
    }
    pub fn faire(&mut self, g: Geste) {
        if self.menu.take().is_some() {
            self.tout();
        }
        match g {
            Geste::Rien | Geste::Cle | Geste::Position | Geste::Volume | Geste::Bande(_) | Geste::Defiler | Geste::DefilerPanneau => {}
            Geste::Moteur(officiel) => self.moteur(officiel),
            Geste::Soloist(p) => self.pas(p),
            Geste::FermerAvis => {
                self.avis = None;
                self.tout();
            }
            Geste::Champ => self.champ_tout = !self.champ.is_empty(),
            Geste::Effacer => {
                self.champ.clear();
                self.focus = Some(Geste::Champ);
                self.tout();
            }
            Geste::Reduire => self.apres.push(Apres::Reduire),
            Geste::Agrandir => self.apres.push(Apres::Agrandir),
            Geste::Fermer => self.apres.push(Apres::Fermer),
            Geste::Retour => {
                if let Some((p, d)) = self.avant.pop() {
                    (self.page, self.focus) = (p, None);
                    self.preparer();
                    (self.defile, self.defile_max) = (d, d);
                    self.tout();
                }
            }
            Geste::Aller(p) => self.aller(p),
            Geste::Montrer(p) => {
                self.panneau = if self.panneau == Some(p) { None } else { Some(p) };
                self.defile_panneau = 0.0;
                self.chercher_paroles();
                self.battre();
                self.tout();
            }
            Geste::Forme(f) => self.apres.push(Apres::Forme(if self.forme == f { Forme::Normale } else { f })),
            Geste::Lire => self.lire_ou_pause(),
            Geste::Pause => self.en_pause(),
            Geste::Reprise => {
                if !matches!(self.etat, Etat::Joue | Etat::Charge) {
                    self.lire_ou_pause();
                }
            }
            Geste::Suivant => self.suivant(),
            Geste::Precedent => self.precedent(),
            Geste::Hasard => {
                let oui = !self.file.hasard;
                self.file.hasard(oui);
                self.reglages.hasard = oui;
                self.garder();
                self.tout();
            }
            Geste::Repeter => {
                self.file.repeter = self.file.repeter.suivant();
                self.reglages.repeter = self.file.repeter as u8;
                self.garder();
                self.tout();
            }
            Geste::Muet => {
                if self.reglages.volume > 0.0 {
                    self.volume_avant = self.reglages.volume;
                    self.volume(0.0);
                } else {
                    self.volume(self.volume_avant.max(0.05));
                }
            }
            Geste::Jouer(n) => self.jouer(n),
            Geste::Enfiler(n) => {
                if let Some(x) = self.liste_page().and_then(|l| l.titres.get(n).cloned()) {
                    self.dire(tf("« %1 » passera ensuite.", &[&x.nom]));
                    self.file.ajouter(x);
                    if self.file.vide() {
                        self.suivant();
                    }
                }
            }
            Geste::MenuTitre(n) => {
                if let Some(x) = self.liste_page().and_then(|l| l.titres.get(n).cloned()) {
                    let mut v = vec![(t("Lire").to_string(), Geste::Jouer(n), false), (t("Lire ensuite").to_string(), Geste::Enfiler(n), false)];
                    if !x.album_uri.is_empty() {
                        v.push((t("Voir l'album").to_string(), Geste::Aller(Page::Liste(x.album_uri)), false));
                    }
                    if !x.artiste_uri.is_empty() {
                        v.push((t("Voir l'artiste").to_string(), Geste::Aller(Page::Liste(x.artiste_uri)), false));
                    }
                    if page_spotify(&x.uri).is_some() {
                        v.push((t("Ouvrir dans Spotify").to_string(), Geste::DansSpotify(x.uri), false));
                    }
                    self.menu = Some(Menu { coin: self.souris, lignes: v });
                    self.tout();
                }
            }
            Geste::MenuCarte(uri) => {
                if page_spotify(&uri).is_some() {
                    let v = vec![(t("Ouvrir ici").to_string(), Geste::Aller(Page::Liste(uri.clone())), false), (t("Ouvrir dans Spotify").to_string(), Geste::DansSpotify(uri), false)];
                    self.menu = Some(Menu { coin: self.souris, lignes: v });
                    self.tout();
                }
            }
            Geste::DansSpotify(uri) => self.apres.extend(page_spotify(&uri).map(Apres::Ouvrir)),
            Geste::ToutJouer(hasard) => {
                if let Some(l) = self.liste_page() {
                    // Déjà cette liste : le bouton met en pause ou reprend.
                    if !hasard && self.file.source == *l.uri && !self.file.vide() && self.etat != Etat::Arret {
                        return self.lire_ou_pause();
                    }
                    if hasard {
                        self.file.hasard = true;
                        self.reglages.hasard = true;
                        self.garder();
                    }
                    self.jouer_liste(&l, None);
                }
            }
            Geste::Sauter(n) => {
                if self.file.sauter(n) {
                    self.lancer(0, false, Duration::ZERO);
                }
            }
            Geste::Retirer(n) => {
                self.file.retirer(n);
                self.tout();
            }
            Geste::ViderFile => {
                self.file.vider_ajoutes();
                self.tout();
            }
            Geste::Module(m) => self.module(m, !self.reglages.allume(m)),
            Geste::Economie => {
                self.reglages.economie = !self.reglages.economie;
                self.budgets();
                self.images.vider();
                self.elaguer();
                self.garder();
                self.tout();
            }
            Geste::Theme(n) => {
                self.reglages.theme = n.min(THEMES.len() - 1);
                self.refaire_couleurs();
                self.garder();
            }
            Geste::Egalisation(n) => {
                self.reglages.bandes = crate::egaliseur::FORMES[n].1;
                self.regler_son();
                self.garder();
                self.tout();
            }
            Geste::Fondu(s) => {
                self.reglages.fondu = s;
                self.battre();
                self.garder();
                self.tout();
            }
            Geste::Qualite(q) => {
                self.reglages.qualite = q;
                if let Some(l) = &self.lien {
                    l.dire(Demande::Qualite(q));
                }
                self.dire(t("La nouvelle qualité s'entendra au prochain titre."));
                self.garder();
            }
            Geste::StyleCinema(s) => {
                self.reglages.cinema = s;
                self.chercher_paroles();
                self.battre();
                self.garder();
                self.tout();
            }
            Geste::MenuSommeil => {
                let mut v = vec![(t("Fin de ce titre").to_string(), Geste::Sommeil(Sommeil::FinDuTitre), self.sommeil == Sommeil::FinDuTitre)];
                v.extend([15u32, 30, 45, 60, 90].map(|m| (tf("Dans %1 minutes", &[&m]), Geste::Sommeil(Sommeil::Dans(m)), self.sommeil == Sommeil::Dans(m))));
                if self.sommeil != Sommeil::Jamais {
                    v.push((t("Annuler la minuterie").to_string(), Geste::Sommeil(Sommeil::Jamais), false));
                }
                self.menu = Some(Menu { coin: self.souris, lignes: v });
                self.tout();
            }
            Geste::Sommeil(s) => {
                self.sommeil = s;
                self.minuteur(T_SOMMEIL, if let Sommeil::Dans(m) = s { m * 60_000 } else { 0 });
                match s {
                    Sommeil::Jamais => self.dire(t("Minuterie annulée.")),
                    Sommeil::Dans(m) => self.dire(tf("La musique s'arrêtera dans %1 minutes.", &[&m])),
                    Sommeil::FinDuTitre => self.dire(t("La musique s'arrêtera à la fin de ce titre.")),
                }
            }
            Geste::Connecter => {
                self.clic = Some(Instant::now());
                self.connecter(true);
            }
            Geste::Reprendre => self.connecter(false),
            Geste::Annuler => {
                // « Annuler » apparaît sous la souris : le deuxième clic d'un double clic n'est pas pour lui.
                if self.clic.is_some_and(|c| c.elapsed() < Duration::from_millis(700)) {
                    return;
                }
                if let Some(l) = &self.lien {
                    l.dire(Demande::Annuler);
                }
                self.compte = if self.reglages.compte { Compte::Garde } else { Compte::Aucun };
                self.tout();
            }
            Geste::Deconnecter => self.deconnecter(),
            Geste::Demo => {
                self.demo = true;
                self.playlists = demo::playlists();
                self.aller(Page::Accueil);
            }
            Geste::ChoisirDossier => self.apres.push(Apres::ChoisirDossier),
        }
    }
    /// `demander` : la personne a cliqué, le navigateur peut s'ouvrir. Sinon, seulement avec le jeton déjà rangé.
    pub fn connecter(&mut self, demander: bool) {
        if self.lien.is_none() {
            self.lien = Lien::nouveau(self.messager.clone(), self.son.clone(), &self.donnees, self.reglages.qualite);
        }
        match &self.lien {
            Some(l) => {
                l.dire(Demande::Connecter(demander));
                self.compte = Compte::EnCours;
            }
            None => self.compte = Compte::Souci(t("Cette version du lecteur est faite sans Spotify.").into()),
        }
        self.tout();
    }
    fn deconnecter(&mut self) {
        // Un fichier de ce PC continue de jouer, avec ses commandes sous les yeux. Tout ce qui vient de Spotify s'en va.
        let local = self.etat != Etat::Arret && self.file.actuel().is_some_and(|t| t.uri.starts_with("fichier:"));
        if local {
            self.taire_la_partante();
            self.file.oublier_spotify();
        } else {
            self.arreter();
            self.file = file_neuve(&self.reglages);
            (self.paroles, self.paroles_demandees) = (None, "".into());
        }
        // Le lâcher attend qu'il ait fini : il ne peut plus rien ranger ensuite.
        if let Some(l) = self.lien.take() {
            l.dire(Demande::Deconnecter);
        }
        // Soloist aussi : arrêté d'abord, puis sa clé et sa connexion effacées.
        self.officiel = None;
        let soloist = soloist::effacer(&self.donnees);
        self.revoir_soloist();
        self.avis = None;
        let efface = crate::coffre::effacer(&self.donnees).map_err(|e| e.to_string()).and(soloist);
        (self.compte, self.playlists, self.listes) = (Compte::Aucun, vec![], vec![]);
        self.images.vider();
        self.champ.clear();
        self.cherche = "".into();
        self.reglages.compte = false;
        self.garder();
        self.avant.clear();
        (self.page, self.defile, self.focus) = (if local || !crate::SPOTIFY { Page::Accueil } else { Page::Connexion }, 0.0, None);
        self.couleurs();
        self.montrer_touches();
        match efface {
            Ok(()) => self.dire(t("Déconnecté. Le jeton gardé sur ce PC est effacé.")),
            Err(e) => self.dire(tf("Déconnecté, mais le jeton n'a pas pu être effacé : %1", &[&e])),
        }
    }
    /// Une réglette bouge : `x` et `y`, de 0 à 1 dans sa place. `fini` : le bouton de la souris est relâché.
    pub fn glisser(&mut self, g: &Geste, x: f32, y: f32, fini: bool) {
        match g {
            Geste::Volume => self.volume(x),
            Geste::Position => {
                if fini {
                    self.aller_a((x.clamp(0.0, 1.0) * self.duree() as f32) as u32);
                } else {
                    self.redire(Some(self.z_progres));
                }
            }
            Geste::Bande(n) => {
                let v = (12.0 - y.clamp(0.0, 1.0) * 24.0).round();
                if self.reglages.bandes[*n] != v {
                    self.reglages.bandes[*n] = v;
                    self.regler_son();
                    self.garder();
                    self.tout();
                }
            }
            Geste::Defiler => {
                self.defile = (y * self.defile_max).clamp(0.0, self.defile_max);
                self.tout();
            }
            Geste::DefilerPanneau => {
                self.defile_panneau = (y * self.defile_panneau_max).clamp(0.0, self.defile_panneau_max);
                self.tout();
            }
            _ => {}
        }
    }
    pub fn defiler(&mut self, x: f32, d: f32) {
        let a_droite = self.panneau.is_some() && self.forme == Forme::Normale && x > self.x_panneau();
        let (v, max) = if a_droite { (&mut self.defile_panneau, self.defile_panneau_max) } else { (&mut self.defile, self.defile_max) };
        let n = (*v + d).clamp(0.0, max.max(0.0));
        if n != *v {
            *v = n;
            self.menu = None;
            self.tout();
        }
    }

    // ------------------------------------------------------------- Les nouvelles ------
    pub fn recevoir(&mut self, n: Nouvelle) {
        // Déconnecté entre-temps : ce qui arrivait encore de Spotify ne compte plus.
        if self.lien.is_none() && matches!(n, Nouvelle::Compte(_) | Nouvelle::Nom(_) | Nouvelle::Playlists(_) | Nouvelle::Liste(_)) || self.lien.is_none() && self.officiel.is_none() && matches!(n, Nouvelle::Titres(_)) {
            return;
        }
        if self.officiel.is_none() && matches!(n, Nouvelle::Soloist(..) | Nouvelle::Ailleurs(_) | Nouvelle::Volume(_) | Nouvelle::Qualite(_)) {
            return;
        }
        match n {
            Nouvelle::Son(n, d) if n == self.numero => match d {
                Dit::Joue(ms) => {
                    (self.base, self.depuis, self.ratees, self.pas_encore) = (ms, Instant::now(), 0, false);
                    if self.etat != Etat::Pause {
                        self.etat = Etat::Joue;
                    }
                    self.montrer_touches();
                    self.battre();
                    self.tout();
                }
                Dit::Attend(ms) => {
                    (self.base, self.pas_encore) = (ms, true);
                    if self.etat != Etat::Pause {
                        self.etat = Etat::Charge;
                    }
                    self.battre();
                    self.tout();
                }
                Dit::Pause(ms) => {
                    (self.base, self.etat, self.pas_encore) = (ms, Etat::Pause, false);
                    self.montrer_touches();
                    self.battre();
                    self.tout();
                }
                Dit::Reprend(ms) => {
                    (self.base, self.depuis, self.etat, self.pas_encore) = (ms, Instant::now(), Etat::Joue, false);
                    self.montrer_touches();
                    self.battre();
                    self.tout();
                }
                Dit::Fini => self.titre_fini(),
                // La mise en route a quelque chose à demander : elle le dit elle-même, avec ses boutons.
                Dit::Coupe(_) if self.par_soloist && !self.etape.en_route() => {
                    self.arreter_a(self.position());
                    self.proposer();
                }
                Dit::Coupe(s) => self.coupe(s),
                Dit::Refus => {
                    self.arreter_a(self.position());
                    self.avis = Some(Avis {
                        texte: t("Spotify a refusé la clé de ce titre à ce lecteur. Il le fait de plus en plus avec les moteurs non officiels, même sur un compte Premium. Son moteur officiel, Soloist, est fait pour ça.").into(),
                        boutons: vec![(t("Passer à Soloist"), Geste::Moteur(true))],
                    });
                    self.tout();
                }
                Dit::Souci(s) => {
                    self.ratees += 1;
                    let nom = self.file.actuel().map(|t| t.nom.clone()).unwrap_or_default();
                    self.voix = None;
                    // Trois d'affilée : ce n'est plus le titre qui est en cause.
                    if self.ratees < 3 && self.file.avancer(true) { self.lancer(0, false, Duration::ZERO) } else { self.arreter() }
                    self.dire(tf("« %1 » ne peut pas être lu : %2", &[&nom, &s]));
                }
            },
            Nouvelle::Son(..) => {}
            Nouvelle::Bientot(n) => {
                let suite = if self.par_soloist && self.file.source == AILLEURS { self.file.ajoutes().front() } else { self.file.prochain(false) };
                if let Some(x) = suite.filter(|x| n == self.numero && self.par_spotify && self.sommeil != Sommeil::FinDuTitre && x.uri.starts_with("spotify:")) {
                    self.au_moteur(Demande::Preparer(x.uri.clone()));
                }
            }
            Nouvelle::Image(c, i) => self.nouvelle_image(c, i),
            Nouvelle::Paroles(u, r) => {
                if u == self.paroles_demandees {
                    self.paroles = Some((u, r));
                    self.battre();
                    self.tout();
                }
            }
            Nouvelle::Fichiers(n, v, fini) => {
                if n != self.tour.load(Relaxed) {
                    return;
                }
                // Une recherche attend peut-être ces fichiers.
                let uri = format!("recherche:{}", self.cherche);
                if let Some(l) = self.listes.iter_mut().find(|l| self.cherche_ici && *l.uri == *uri) {
                    let l = Rc::make_mut(l);
                    l.titres.extend(trouves(&v, &self.cherche));
                    l.titres.truncate(TROUVES);
                    l.attend = !fini;
                }
                let l = Rc::make_mut(&mut self.fichiers);
                l.titres.extend(v);
                l.attend = !fini;
                if matches!(self.page, Page::Fichiers | Page::Recherche) {
                    self.tout();
                }
            }
            // On n'attend plus de connexion : elle a été annulée.
            Nouvelle::Compte(_) if !matches!(self.compte, Compte::Navigateur | Compte::EnCours) => {}
            Nouvelle::Compte(c) => {
                if matches!(c, Compte::Aucun | Compte::Souci(_)) && self.reglages.compte && !crate::coffre::existe(&self.donnees) {
                    // Spotify n'a plus voulu du jeton : il est effacé.
                    self.reglages.compte = false;
                    self.garder();
                }
                if let Compte::Connecte(_) = &c {
                    self.demo = false;
                    if !self.reglages.compte {
                        self.reglages.compte = true;
                        self.garder();
                    }
                    if self.page == Page::Connexion {
                        self.page = Page::Accueil;
                    }
                    // Perdue puis revenue : la page ouverte est redemandée.
                    self.preparer();
                }
                self.compte = c;
                self.tout();
            }
            Nouvelle::Nom(n) => {
                if let Compte::Connecte(c) = &mut self.compte {
                    *c = n;
                    self.tout();
                }
            }
            Nouvelle::Playlists(v) => {
                if let Compte::Connecte(_) = self.compte {
                    self.playlists = v;
                    self.tout();
                }
            }
            Nouvelle::Liste(l) => {
                self.ranger(l);
                self.tout();
            }
            Nouvelle::Titres(v) => {
                for x in &v {
                    self.file.completer(x);
                }
                for l in &mut self.listes {
                    if l.titres.iter().any(|t| t.nom.is_empty()) {
                        for x in Rc::make_mut(l).titres.iter_mut().filter(|t| t.nom.is_empty()) {
                            if let Some(y) = v.iter().find(|y| y.uri == x.uri) {
                                *x = y.clone();
                            }
                        }
                    }
                }
                self.couleurs();
                self.chercher_paroles();
                self.montrer_touches();
                self.tout();
            }
            Nouvelle::Geste(g) => self.faire(g),
            Nouvelle::Soloist(e, v) => self.nouvelle_etape(e, v),
            Nouvelle::Ailleurs(x) => {
                if self.voix.is_some() || self.partante.is_some() {
                    self.couper(Duration::ZERO);
                }
                self.numero += 1;
                let uri = x.uri.clone();
                self.file.poser(AILLEURS, t("Choisi dans Spotify"), vec![x], Some(0));
                (self.par_spotify, self.par_soloist, self.ratees) = (true, true, 0);
                (self.etat, self.base, self.depuis, self.pas_encore, self.avis) = (Etat::Charge, 0, Instant::now(), true, None);
                self.a_soloist(Ordre::Suivre(self.numero, uri));
                self.titre_change();
            }
            Nouvelle::Volume(v) => {
                self.reglages.volume = v.clamp(0.0, 1.0);
                self.son.volume(self.reglages.volume);
                self.garder();
                self.tout();
            }
            Nouvelle::Qualite(q) => {
                if q != self.qualite_soloist {
                    self.qualite_soloist = q;
                    self.tout();
                }
            }
        }
    }

    // -------------------------------------------------------- Le moteur officiel ------
    fn ouvrir_soloist(&mut self) {
        if self.officiel.is_none() && !self.sur_place {
            self.officiel = Officiel::nouveau(self.messager.clone(), &self.donnees, (self.reglages.volume * 100.0).round() as u8);
        }
    }
    /// Relit ce qui est sur ce PC.
    fn revoir_soloist(&mut self) {
        (self.etape, self.version) = soloist::sur_place(&self.donnees);
        self.jalons = soloist::jalons(&self.donnees);
        self.souci_soloist.clear();
        self.qualite_soloist.clear();
    }
    /// Une archive choisie par la personne : contrôlée comme l'autre.
    pub fn archive(&mut self, p: PathBuf) {
        self.ouvrir_soloist();
        self.a_soloist(Ordre::Fichier(p));
    }
    pub fn oublier_cle(&mut self) {
        // Toute la place, même ce qui a été effacé à la main.
        self.cle.resize(soloist::MAX_CLE, 0);
        soloist::oublier(&mut self.cle);
        self.cle.clear();
    }
    /// Combien de jours il reste à cette version, quand c'est bientôt fini.
    pub fn bientot_finie(&self) -> Option<i64> {
        self.version.as_ref().and_then(|v| v.jours()).filter(|j| (1..=soloist::BIENTOT).contains(j))
    }
    /// Ce qui manque pour écouter Spotify, et les boutons pour s'en occuper.
    fn proposer(&mut self) {
        if self.page == Page::Soloist {
            return self.tout();
        }
        let page = Geste::Aller(Page::Soloist);
        let (texte, premier) = match &self.etape {
            Etape::Souci(Panne::Expire, s) => (s.clone(), (t("Prendre la nouvelle version"), Geste::Soloist(Pas::Prendre))),
            Etape::Souci(_, s) => (s.clone(), (t("Voir"), page)),
            Etape::Jumelage => (t("Choisis « Opti Monor » dans l'application Spotify, puis relance ce titre.").into(), (t("Voir comment"), page)),
            _ => (t("Pour écouter Spotify ici, il reste à mettre en route Soloist, son moteur officiel. Trois petites étapes.").into(), (t("Mettre en route"), page)),
        };
        let mut boutons = vec![premier];
        if cfg!(feature = "spotify") {
            boutons.push((t("Utiliser librespot (non officiel)"), Geste::Moteur(false)));
        }
        self.avis = Some(Avis { texte, boutons });
        self.tout();
    }
    fn nouvelle_etape(&mut self, e: Etape, v: Option<Version>) {
        let avant = std::mem::replace(&mut self.etape, e);
        self.version = v;
        self.jalons = soloist::jalons(&self.donnees);
        match &self.etape {
            Etape::Souci(p, s) => {
                self.souci_soloist = s.clone();
                // Sans titre en attente, personne ne l'a encore dit.
                if !(self.par_spotify && self.par_soloist) || *p == Panne::Expire {
                    self.proposer();
                }
            }
            Etape::Telecharge(..) | Etape::Demarre | Etape::Jumelage => self.souci_soloist.clear(),
            // Une nouvelle version pas arrivée ne se tait pas : seule une vraie reprise efface la phrase.
            Etape::Pret if matches!(avant, Etape::Demarre | Etape::Jumelage) => {
                self.souci_soloist.clear();
                self.avis = None;
                // Sur la page de Soloist, c'est déjà écrit.
                if let Some(j) = self.bientot_finie().filter(|_| !self.fin_dite && self.page != Page::Soloist) {
                    self.fin_dite = true;
                    self.avis = Some(Avis {
                        texte: soloist::fin_proche(j),
                        boutons: vec![(t("Prendre la nouvelle version"), Geste::Soloist(Pas::Prendre))],
                    });
                }
            }
            _ => {}
        }
        self.tout();
    }
    fn moteur(&mut self, officiel: bool) {
        let demande = self.avis.take().is_some();
        if self.reglages.officiel != officiel {
            // Le titre s'arrête là : l'autre moteur le reprend au même endroit.
            if self.par_spotify {
                self.arreter_a(self.position());
            }
            self.reglages.officiel = officiel;
            self.regler_son();
            self.garder();
        }
        if !officiel {
            self.officiel = None;
            self.revoir_soloist();
        }
        if officiel && !self.etape.en_route() {
            self.aller(Page::Soloist);
        } else if demande && self.etat == Etat::Arret && self.file.actuel().is_some_and(|t| t.uri.starts_with("spotify:")) {
            self.lancer(self.base, false, Duration::ZERO);
        }
        self.battre();
        self.tout();
    }
    fn pas(&mut self, p: Pas) {
        match p {
            Pas::PageOfficielle => self.apres.push(Apres::Ouvrir(obtenir::PAGE.into())),
            Pas::PageCle => self.apres.push(Apres::Ouvrir(obtenir::PAGE_CLE.into())),
            Pas::Fichier => self.apres.push(Apres::ChoisirArchive),
            Pas::Coller => self.apres.push(Apres::CollerCle),
            Pas::Prendre => {
                self.avis = None;
                self.ouvrir_soloist();
                self.a_soloist(Ordre::Telecharger);
                self.aller(Page::Soloist);
            }
            Pas::Arreter => {
                if let Some(s) = &self.officiel {
                    s.annuler();
                }
            }
            Pas::Valider => {
                let cle = Cle::nouvelle(&self.cle);
                self.oublier_cle();
                match cle {
                    Some(c) => {
                        self.souci_soloist.clear();
                        self.ouvrir_soloist();
                        self.a_soloist(Ordre::Cle(c));
                    }
                    None => self.souci_soloist = t("Ce n'est pas une clé : elle tient en un seul mot, sans espace ni accent.").into(),
                }
                self.focus = None;
            }
            Pas::Demarrer => {
                self.souci_soloist.clear();
                self.ouvrir_soloist();
                self.a_soloist(Ordre::Demarrer);
            }
            Pas::Oublier => {
                if self.par_spotify && self.par_soloist {
                    self.arreter_a(self.position());
                }
                self.officiel = None;
                let r = soloist::effacer(&self.donnees);
                self.revoir_soloist();
                match r {
                    Ok(()) => self.dire(t("La clé et la connexion de Soloist sont effacées de ce PC.")),
                    Err(e) => self.dire(tf("Soloist n'a pas pu tout effacer : %1", &[&e])),
                }
            }
        }
        self.tout();
    }
    pub fn minuterie(&mut self, n: usize) {
        self.minuteur(n, 0);
        match n {
            T_SECONDE => {
                self.redire(Some(self.z_progres));
                self.battre();
            }
            T_PAROLE | T_HORLOGE => {
                self.tout();
                self.battre();
            }
            T_FONDU => {
                let f = Duration::from_millis(self.fondu() as u64);
                // Pas pendant la dernière demi-seconde d'un titre déjà fini.
                if self.etat == Etat::Joue && self.fin_de != self.numero && !f.is_zero() && self.sommeil != Sommeil::FinDuTitre && self.file.avancer(false) {
                    self.lancer(0, false, f);
                }
            }
            T_FIN if self.fin_de == self.numero => self.apres_la_fin(),
            T_SOMMEIL => {
                self.sommeil = Sommeil::Jamais;
                self.en_pause();
            }
            T_BULLE => {
                self.bulle.clear();
                self.tout();
            }
            T_AIDE => {
                let (x, y) = self.souris;
                self.aide = self.trouver(x, y).filter(|z| !z.aide.is_empty()).map(|z| (z.aide, z.r));
                self.tout();
            }
            T_CHERCHE => self.lancer_recherche(),
            T_GARDER => self.garder_maintenant(),
            T_REPOS => {
                if let Some(t) = &mut self.toile {
                    t.liberer();
                }
            }
            _ => {}
        }
    }
    pub fn jouer_titres(&mut self, source: &str, nom: &str, v: Vec<Titre>) {
        self.file.poser(source, nom, v, Some(0));
        self.lancer(0, false, Duration::ZERO);
    }
    /// La fenêtre s'en va : plus un son, plus rien dans le petit lecteur de Windows.
    pub fn se_taire(&mut self) {
        self.couper(Duration::ZERO);
        self.touches = None;
    }
    /// Et Spotify raccroche : une seconde au plus.
    pub fn fermer(&mut self) {
        self.se_taire();
        self.oublier_cle();
        (self.lien, self.officiel) = (None, None);
    }
    /// Une page de la démonstration, prête à être photographiée : le titre « joue » sans aucun son.
    pub fn poser_scene(&mut self, l: Liste, n: usize, position: u32) {
        self.file.poser(&l.uri.clone(), &l.nom.clone(), l.titres, Some(n));
        self.numero += 1;
        (self.etat, self.base) = (Etat::Pause, position);
        self.titre_change();
        self.etat = Etat::Joue;
        self.depuis = Instant::now();
    }
    pub fn x_panneau(&self) -> f32 {
        self.taille.0 - if self.taille.0 >= 1000.0 { 310.0 } else { 340.0 }
    }
    pub fn dessus(&self, z: R) -> bool {
        self.menu.is_none() && self.tenu.is_none() && z.contient(self.souris.0, self.souris.1)
    }
    pub fn fenetre(&self) -> R {
        r(0.0, 0.0, self.taille.0, self.taille.1)
    }
}
/// Combien de fichiers une recherche montre.
const TROUVES: usize = 50;
fn trouves(v: &[Titre], q: &str) -> Vec<Titre> {
    let m = mots(q);
    v.iter().filter(|t| trouve(t, &m)).take(TROUVES).cloned().collect()
}
/// Une file vide, avec les choix de la personne pour le hasard et la répétition.
fn file_neuve(r: &Reglages) -> File {
    let mut f = File::nouvelle(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));
    f.hasard = r.hasard;
    f.repeter = [Repeter::Non, Repeter::Tout, Repeter::Un][r.repeter as usize];
    f
}
#[cfg(test)]
#[path = "appli_essais.rs"]
mod essais;
/// Heure, minute, seconde, ici.
pub fn heure() -> (u32, u32, u32) {
    let h = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (h.wHour as u32, h.wMinute as u32, h.wSecond as u32)
}
