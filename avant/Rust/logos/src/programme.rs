//! Le programme en arrière-plan : il lit ses choix, mesure les batteries, et tient les logos à leur place.
use crate::barre::{self, Icone, Logos};
use crate::base::{self, lire_json, mot};
use crate::dessin::Allure;
use crate::langue::{self, t, tf};
use crate::menu::{self, Geste, Ligne};
use crate::registre::Cle;
use crate::reperes::{self, Lecteur, Reperes, Temoins};
use crate::sources::{self, Batterie};
use crate::souris::{self, EtatSouris};
use crate::systeme::{self, Reveil};
use crate::win::{self, h, Fen};
use crate::{cachees, chercheur, icones, jeux, logitech, manettes, verrou};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::NIN_BALLOONUSERCLICK;
use windows::Win32::UI::WindowsAndMessaging::*;

// ---------------------------------------------------------------------------- Choix ------

/// Ce qui a été choisi dans l'application.
#[derive(Clone, Debug, Default, PartialEq)]
struct Choix {
    actif: bool,
    demarrage: bool,
    jeux: bool,
    icones: bool,
    /// Se passer de G HUB : la souris retrouve ses réglages chaque fois qu'elle se rallume.
    souris: bool,
    /// La recherche d'Opti Monor à la place de celle de Windows.
    recherche: bool,
    /// L'icône d'Opti Monor.
    raccourcis: bool,
    prevenir: bool,
    gauche: bool,
    toutes_cachees: bool,
    /// Les écrans sans logos, et ceux sans barre des tâches.
    masques: Vec<String>,
    sans_barre: Vec<String>,
    /// La place choisie sur un écran, et de combien les logos s'en éloignent.
    places: Vec<(String, String)>,
    decalages: Vec<(String, i32)>,
    taille: i32,
}
impl Choix {
    /// `None` : tout a été coupé, le programme n'a plus rien à faire. `a_garder` : une manette doit rester déconnectée.
    fn lire(v: &Value, a_garder: impl Fn() -> bool) -> Option<Choix> {
        let oui = |nom: &str, defaut: bool| v[nom].as_bool().unwrap_or(defaut);
        let ecrans = |nom: &str| v[nom].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
        let table = |nom: &str| v[nom].as_object().into_iter().flatten().map(|(k, x)| (k.clone(), x.clone()));
        let sans_barre = ecrans("BarresCachees");
        let autre = oui("Actif", false) || oui("Jeux", false) || oui("Icones", false) || oui("Souris", false) || oui("Recherche", false) || !sans_barre.is_empty() || a_garder();
        if !v.is_object() || !oui("Raccourcis", autre) && !autre {
            return None;
        }
        Some(Choix {
            actif: oui("Actif", false),
            demarrage: oui("Demarrage", true),
            jeux: oui("Jeux", false),
            icones: oui("Icones", false),
            souris: oui("Souris", false),
            recherche: oui("Recherche", false),
            raccourcis: oui("Raccourcis", autre),
            prevenir: oui("Prevenir", true),
            gauche: oui("Gauche", false),
            toutes_cachees: oui("ToutesCachees", false),
            masques: ecrans("Masques"),
            sans_barre,
            places: table("Places").filter(|x| x.1.is_string()).map(|(k, x)| (k, mot(&x))).collect(),
            decalages: table("Decalages").filter_map(|(k, x)| Some((k, x.as_i64()?.clamp(0, i32::MAX as i64) as i32))).collect(),
            taille: v["Taille"].as_i64().map_or(-1, |n| n as i32),
        })
    }
    fn place_sur(&self, ecran: &str) -> &str {
        self.places.iter().find(|p| pareil(&p.0, ecran)).map_or(if self.gauche { "debut" } else { "horloge" }, |p| &p.1)
    }
    fn decalage_sur(&self, ecran: &str) -> i32 {
        self.decalages.iter().find(|p| pareil(&p.0, ecran)).map_or(0, |p| p.1)
    }
    fn masque(&self, ecran: &str) -> bool {
        self.masques.iter().any(|m| pareil(m, ecran))
    }
}
/// Windows écrit les noms d'écran tantôt en majuscules, tantôt en minuscules.
fn pareil(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

// -------------------------------------------------------------------- Entre les fils ------

/// Où tout se trouve. Un essai a ses propres réglages, et n'ouvre jamais l'application.
struct Lieux {
    reglages: PathBuf,
    memoire: PathBuf,
    donnees: PathBuf,
    racine: PathBuf,
    essai: bool,
    memoire_seule: bool,
    lancement: Instant,
}
static LIEUX: OnceLock<Lieux> = OnceLock::new();
fn lieux() -> &'static Lieux {
    LIEUX.get().expect("lieux")
}
static AFFICHES: AtomicBool = AtomicBool::new(false);
static JEUX: AtomicBool = AtomicBool::new(false);
static ICONES: AtomicBool = AtomicBool::new(false);
/// Des logos suivent le bouton Démarrer.
static SUIVI: AtomicBool = AtomicBool::new(false);
/// Des icônes sortent de la zone de l'horloge annoncée par Windows.
static DEPASSE: AtomicBool = AtomicBool::new(false);
static BOUGE: Reveil = Reveil::neuf();
static RELIRE: Reveil = Reveil::neuf();
static BATTERIES: Mutex<Vec<Batterie>> = Mutex::new(vec![]);
static PLACES: Mutex<Option<HashMap<Fen, Reperes>>> = Mutex::new(None);
static ECOUTE: AtomicIsize = AtomicIsize::new(0);
fn pris<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ce que les autres fils envoient au fil des fenêtres.
enum Lettre {
    Annonce(String, String),
    Souris(EtatSouris, Option<(String, String)>),
    Manette { lignes: Vec<Ligne>, point: POINT, clair: bool },
    Quitter,
    Reste,
}
static COURRIER: Mutex<Vec<Lettre>> = Mutex::new(vec![]);
/// Envoyé par l'application quand un choix vient d'être gardé.
const REPLACER: u32 = 0x8001;
const LETTRE: u32 = 0x8002;
const ICONE: u32 = 0x8003;
/// Le titre que l'application cherche pour envoyer son signal.
const TITRE: &str = "Opti Monor Batteries Ecoute";
fn envoyer(l: Lettre) {
    pris(&COURRIER).push(l);
    win::envoyer(ECOUTE.load(Relaxed), LETTRE);
}

/// Éteint depuis plus de trois jours : on ne le montre plus.
fn montrables(lues: Vec<Batterie>) -> Vec<Batterie> {
    lues.into_iter().filter(|b| b.age() < 3 * 1440).take(8).collect()
}
fn mesurer() {
    loop {
        if AFFICHES.load(Relaxed) {
            let lues = montrables(sources::lire(&lieux().memoire, lieux().memoire_seule));
            *pris(&BATTERIES) = lues;
        }
        // Au démarrage de Windows, G HUB et les appareils arrivent peu à peu.
        RELIRE.attendre(Duration::from_secs(if lieux().lancement.elapsed().as_secs() < 90 { 5 } else { 30 }));
    }
}
/// Un nouveau programme arrive près de l'horloge : son icône sort de la flèche.
fn garder_icones() {
    let (endroit, note) = (icones::Endroit::default(), lieux().donnees.join("icones.tsv"));
    let mut connues = None;
    loop {
        let combien = ICONES.load(Relaxed).then(|| endroit.compter());
        if combien != connues && combien.is_some_and(|n| n > 0) {
            let _ = endroit.montrer(&note, false);
        }
        connues = combien;
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Ce que Windows doit montrer dans la barre. Quand ça change, ses boutons se déplacent sans qu'aucune fenêtre ne s'ouvre.
fn montre() -> Vec<Option<String>> {
    const ELEMENTS: [&str; 10] = ["ShowTaskViewButton", "TaskbarDa", "TaskbarAl", "TaskbarSd", "TaskbarGlomLevel", "MMTaskbarEnabled", "ShowSystrayDateTimeValueName", "ShowSecondsInSystemClock", "ShowNotificationIcon", "TaskbarBadges"];
    let lire = |cle: &str, noms: &[&str]| {
        let c = Cle::moi(&format!("Software\\Microsoft\\Windows\\CurrentVersion\\{cle}"), false);
        noms.iter().map(|n| c.as_ref().and_then(|c| c.nombre(n).map(|v| v.to_string()).or_else(|| c.texte(n)))).collect::<Vec<_>>()
    };
    let mut v = lire("Explorer\\Advanced", &ELEMENTS);
    v.extend(lire("Search", &["SearchboxTaskbarMode"]));
    v
}
/// Combien attendre avant la mesure suivante, en millisecondes, si rien ne prévient d'ici là : chacune fait travailler l'Explorateur.
/// `surveille` : un bouton peut bouger sans prévenir, et ce n'est pas pendant un plein écran. `sur` : le coup d'œil verrait tout ce qui bouge. `calme` : combien de mesures de suite n'ont rien vu bouger.
fn repos(surveille: bool, sur: bool, calme: u32) -> u64 {
    match calme {
        _ if !surveille || sur => 30_000,
        0..20 => COUP_D_OEIL,
        _ => 10_000,
    }
}
/// Entre deux mesures : quelques boutons seulement, bien plus légers à regarder que toute la barre.
const COUP_D_OEIL: u64 = 3000;
fn barres_vues() -> Vec<Fen> {
    win::barres().into_iter().filter(|b| win::visible(*b) && !win::vide(*b)).collect()
}
/// Une barre, telle qu'elle était à la dernière mesure.
struct Vue {
    ou: RECT,
    /// Une icône de plus arrive à gauche des autres sans les déplacer : seul ce bord le dit.
    zone: i32,
    temoins: Temoins,
    /// Un bouton de plus ne peut pas échapper au coup d'œil.
    sur: bool,
}
impl Vue {
    fn neuve(barre: Fen, zone: i32, lu: Option<&Reperes>, temoins: Temoins) -> Vue {
        Vue { ou: lu.map_or_else(|| win::place(barre).unwrap_or_default(), |r| r.barre), zone, sur: sur(lu, zone, temoins.aucun()), temoins }
    }
}
/// Pas sûr : aucun bouton vu, Démarrer au bout de la barre, ou un bord annoncé par Windows qui n'est pas celui de la première icône.
fn sur(lu: Option<&Reperes>, zone: i32, aucun: bool) -> bool {
    !aucun && lu.is_some_and(|r| !r.au_bord() && (zone == 0 || r.horloge.abs_diff(zone) <= 8))
}
/// Mêmes barres, au même endroit, et leurs témoins n'ont pas bougé.
fn immobile(lecteur: &Lecteur, vues: &HashMap<Fen, Vue>) -> bool {
    let barres = barres_vues();
    barres.len() == vues.len() && barres.iter().all(|b| vues.get(b).is_some_and(|v| win::place(*b) == Some(v.ou) && zone_horloge(*b) == v.zone && lecteur.immobiles(&v.temoins)))
}
/// Mesure les boutons de chaque barre. À part : l'Explorateur peut faire attendre sa réponse.
fn guetter() {
    unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut lecteur = None;
    let mut encore = 0; // les mesures qui restent à faire après un changement
    let mut calme = 0u32;
    let mut vues = HashMap::new();
    // Un coup d'œil a dit que quelque chose a bougé. Démenti plusieurs fois de suite par la mesure : sur ce PC il se trompe, on s'en passe jusqu'au prochain vrai changement.
    let (mut alerte, mut dementi) = (false, 0u32);
    let mut vu = montre();
    loop {
        // L'Explorateur refait sa barre : le laisser finir. L'interroger à ce moment-là pourrait le faire planter.
        loop {
            let neuf = montre();
            if neuf == vu {
                break;
            }
            vu = neuf;
            std::thread::sleep(Duration::from_secs(2));
        }
        let avant = pris(&PLACES).clone().unwrap_or_default();
        let mut lues = HashMap::new();
        vues.clear();
        if AFFICHES.load(Relaxed) {
            if lecteur.is_none() {
                lecteur = Lecteur::neuf().ok();
            }
            for b in barres_vues() {
                let ancien = avant.get(&b);
                // Explorateur occupé : ses boutons n'ont pas bougé pour autant.
                let zone = zone_horloge(b);
                let (lu, temoins) = lecteur.as_ref().and_then(|l| l.lire(b).ok()).unzip();
                vues.insert(b, Vue::neuve(b, zone, lu.as_ref(), temoins.unwrap_or_default()));
                if let Some(r) = lu.map(|r| r.garder(ancien)).or_else(|| ancien.cloned()) {
                    lues.insert(b, r);
                }
            }
        }
        let vite = SUIVI.load(Relaxed);
        let (change, aucune, partie) = (lues.iter().any(|(b, r)| avant.get(b).is_none_or(|a| !r.pareil(a))), lues.is_empty(), avant.keys().any(|b| !lues.contains_key(b)));
        *pris(&PLACES) = Some(lues);
        calme = if change || partie { 0 } else { calme.saturating_add(1) };
        dementi = if change || partie { 0 } else { dementi + alerte as u32 };
        alerte = false;
        let fiable = dementi < 3;
        if vite && change {
            win::envoyer(ECOUTE.load(Relaxed), REPLACER);
        }
        // Une fenêtre s'est ouverte ou la barre a changé : le temps que tout se place. Puis une deuxième mesure, car la barre glisse parfois plus longtemps.
        // Des logos qui suivent le bouton Démarrer sont replacés plus vite, et un bouton peut bouger sans qu'aucune fenêtre s'ouvre (une application épinglée).
        let attente = if encore > 0 {
            if vite { 350 } else { 1200 }
        } else if !AFFICHES.load(Relaxed) {
            30_000
        } else if aucune {
            if calme < 120 { 500 } else { 3000 }
        } else {
            repos((DEPASSE.load(Relaxed) || vite) && !win::plein_ecran(), fiable && vues.values().all(|v| v.sur), calme)
        };
        let fin = Instant::now() + Duration::from_millis(attente);
        let sonne = loop {
            let reste = fin.saturating_duration_since(Instant::now());
            if BOUGE.attendre(reste.min(Duration::from_millis(COUP_D_OEIL))) {
                break true;
            }
            if Instant::now() >= fin {
                break false;
            }
            // Pas pendant un jeu, ni quand Windows prévient toujours. Et si l'Explorateur refait sa barre, ne rien lui demander : la mesure attendra qu'il ait fini.
            let regarder = fiable && AFFICHES.load(Relaxed) && (DEPASSE.load(Relaxed) || SUIVI.load(Relaxed)) && !win::plein_ecran();
            if regarder && (montre() != vu || !lecteur.as_ref().is_some_and(|l| immobile(l, &vues))) {
                alerte = true;
                break false;
            }
        };
        if sonne {
            std::thread::sleep(Duration::from_millis(if vite { 120 } else { 400 }));
            encore = if vite { 3 } else { 1 };
        } else {
            encore = (encore - 1).max(0);
        }
    }
}

// ---------------------------------------------------------------- Les travaux de fond ------

/// Un travail qui dure autant que le programme. S'il s'arrête brusquement, il repart un peu plus tard, de plus en plus tard : sans lui, les logos resteraient figés sans rien dire. La raison est dans batteries.log.
/// Toujours sur un fil neuf : ce que l'ancien tenait (une fenêtre, des touches) est rendu avec lui.
fn tenir_bon(travail: fn(), attente: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(attente));
        if std::panic::catch_unwind(travail).is_err() {
            tenir_bon(travail, (attente * 2).clamp(5, 300));
        }
    });
}
/// Rendu quoi qu'il arrive : une demande ratée ne doit pas empêcher les suivantes.
struct Occupe(&'static AtomicBool);
impl Occupe {
    /// `None` : une autre est en cours.
    fn prendre(b: &'static AtomicBool) -> Option<Occupe> {
        (!b.swap(true, Relaxed)).then_some(Occupe(b))
    }
}
impl Drop for Occupe {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}
fn lire_souris() -> EtatSouris {
    std::panic::catch_unwind(souris::lire).unwrap_or_else(|_| EtatSouris { souci: "aucune, ou en veille", ..Default::default() })
}

// --------------------------------------------------------------------- L'application ------

/// La 1.11.x, si elle est restée dans le dossier.
fn exe_ancienne() -> PathBuf {
    lieux().racine.join("Opti Monor.exe")
}
fn exe_application() -> PathBuf {
    exe_du_dossier(&lieux().racine)
}
/// La version en Rust si elle est dans le dossier : elle se passe de la 1.11.x.
fn exe_du_dossier(racine: &Path) -> PathBuf {
    let v = ["OptiMonorRust.exe", "Opti Monor.exe"].map(|n| racine.join(n));
    v.iter().find(|f| f.is_file()).unwrap_or(&v[0]).clone()
}
/// La version en Rust, posée à côté, laisse son chemin en s'ouvrant : un clic sur les logos la ramène, elle. Partie, ou jamais ouverte : l'application habituelle.
fn exe_fenetre(donnees: &Path, habituelle: PathBuf) -> PathBuf {
    let autre = base::lire_texte(&donnees.join("fenetre.txt"), 0).map(|s| PathBuf::from(s.trim()));
    autre.filter(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("OptiMonorRust.exe")) && a.is_file()).unwrap_or(habituelle)
}
fn tourne(exe: &Path) -> bool {
    let voulu = exe.to_string_lossy();
    systeme::tous_les_programmes().unwrap_or_default().into_iter().filter_map(systeme::chemin_de).any(|c| c.eq_ignore_ascii_case(&voulu))
}
fn lancer(exe: &Path) {
    if !lieux().essai {
        systeme::demarrer(exe, &[]);
    }
}
/// Une demande du menu de l'icône (changer de mode, mises à jour) est lue par la 1.11.x si elle est ouverte : c'est elle qu'on montre.
fn ouvrir_application() {
    std::thread::spawn(|| {
        let (d, ancienne) = (&lieux().donnees, exe_ancienne());
        let elle = d.join("raccourci.json").is_file() && tourne(&ancienne);
        lancer(&if elle { ancienne } else { exe_fenetre(d, exe_application()) });
    });
}
/// « Quitter » dans le menu de l'icône : la fenêtre se ferme, puis l'icône et les logos. Tout revient en rouvrant Opti Monor, ou avec Windows.
fn quitter() {
    static DEPART: AtomicBool = AtomicBool::new(false);
    let Some(depart) = Occupe::prendre(&DEPART) else { return };
    std::thread::spawn(move || {
        let habituelle = exe_application();
        let mut exes = vec![exe_ancienne(), habituelle.clone(), exe_fenetre(&lieux().donnees, habituelle)];
        exes.dedup();
        let fermee = exes.iter().all(|exe| systeme::fermer_application(exe, || lancer(exe), 2500, 30_000));
        drop(depart);
        if fermee {
            envoyer(Lettre::Quitter);
        }
    });
}
/// Le menu d'une manette, juste au-dessus de son logo. Elle est cherchée sans faire attendre la barre des tâches.
fn menu_manette(logo: String, point: POINT, clair: bool) {
    std::thread::spawn(move || {
        let d = &lieux().donnees;
        let (Ok(toutes), Ok(revient)) = (manettes::toutes(d), manettes::revient(d)) else { return };
        let siennes: Vec<_> = toutes.iter().filter(|m| manettes::pareil(&logo, &m.nom)).cloned().collect();
        envoyer(Lettre::Manette { lignes: menu::manette(if siennes.is_empty() { &toutes } else { &siennes }, revient), point, clair });
    });
}
fn demander_manette(m: manettes::Manette, quoi: &'static str) {
    static OCCUPE: AtomicBool = AtomicBool::new(false); // une seule demande à la fois
    let Some(occupe) = Occupe::prendre(&OCCUPE) else { return };
    std::thread::spawn(move || {
        let d = &lieux().donnees;
        let revient = manettes::revient(d).unwrap_or(true);
        let mut mot = manettes::demander(d, quoi, &m.id).0;
        if mot == "occupee" || mot == "droits" {
            if mot == "occupee" {
                envoyer(Lettre::Annonce(t("Un programme se sert de la manette").into(), t("Windows demande ton autorisation pour la déconnecter quand même.").into()));
            }
            mot = manettes::avec_autorisation(if quoi == "couper" { "forcer" } else { quoi }, &m.id);
        }
        drop(occupe);
        manettes::VITE.sonner();
        let (titre, texte) = menu::phrase(m.lien, quoi, mot, revient);
        envoyer(Lettre::Annonce(titre.into(), texte.into()));
    });
}

// ---------------------------------------------------------------- Le fil des fenêtres ------

struct Programme {
    fen: Fen,
    choix: Choix,
    date: Option<SystemTime>,
    absences: u8,
    /// Ouvert avec Windows, et aucun choix n'a encore été fait depuis.
    au_demarrage: bool,
    langue: langue::Suivi,
    logos: Vec<Logos>,
    vues: (u64, Allure),
    /// L'écran de chaque barre, là où elle était, et jusqu'à quand le croire.
    ecrans: Vec<Connu>,
    /// etat.json au dernier regard, et ce qu'il disait.
    jeu: (Option<SystemTime>, bool),
    prevenus: HashSet<String>,
    icone: Icone,
    fin_annonce: Instant,
    souris: Option<EtatSouris>,
    lue: Option<Instant>,
    /// Une lecture ou un réglage de la souris est en cours.
    lecture: bool,
    /// Le menu de l'icône attend que la souris réponde.
    menu_voulu: bool,
    periode: u32,
    coquille: u32,
    barre_neuve: u32,
}
thread_local!(static ICI: RefCell<Option<Programme>> = const { RefCell::new(None) });
/// Occupé ailleurs, ou déjà parti : rien. Aucun menu ne doit s'ouvrir là-dedans, il ferait revenir ici.
fn avec<T: Default>(f: impl FnOnce(&mut Programme) -> T) -> T {
    ICI.with(|i| i.try_borrow_mut().ok().and_then(|mut i| i.as_mut().map(f)).unwrap_or_default())
}
const RYTHME: usize = 1;
const MENU: usize = 2;

impl Programme {
    /// Faux : tout a été coupé dans l'application, le programme s'arrête.
    fn relire(&mut self) -> bool {
        let f = &lieux().reglages;
        let Ok(date) = std::fs::metadata(f).and_then(|m| m.modified()) else {
            // L'application le remplace : il peut manquer un instant.
            self.absences += 1;
            return self.date.is_some() && self.absences < 3;
        };
        self.absences = 0;
        if self.date == Some(date) {
            return true;
        }
        // En cours d'écriture : on réessaie à la seconde suivante.
        let Some(v) = lire_json(f) else { return true };
        let Some(c) = Choix::lire(&v, || manettes::a_garder(&lieux().donnees)) else { return false };
        if self.date.is_some() {
            self.au_demarrage = false; // un choix vient d'être fait dans l'application
        }
        self.date = Some(date);
        JEUX.store(c.jeux, Relaxed);
        ICONES.store(c.icones, Relaxed);
        if logitech::VOULU.swap(c.souris, Relaxed) != c.souris {
            logitech::CHANGE.sonner();
        }
        chercheur::changer(c.recherche);
        let affiches = c.actif && (!self.au_demarrage || c.demarrage);
        if affiches && !AFFICHES.swap(affiches, Relaxed) {
            RELIRE.sonner();
            BOUGE.sonner();
        }
        AFFICHES.store(affiches, Relaxed);
        self.choix = c;
        true
    }
    /// Change quand une fenêtre s'ouvre ou se ferme, ou quand une barre apparaît ou bouge. Presque gratuit : les boutons ne sont remesurés qu'à ce moment-là.
    fn regarder(&mut self, barres: &[(Fen, String)], allure: &Allure) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let melange = |x: &dyn Fn(&mut DefaultHasher)| {
            let mut m = DefaultHasher::new();
            x(&mut m);
            m.finish()
        };
        let mut somme = 0u64;
        win::chaque_fenetre(|f| {
            if win::visible(f) && unsafe { GetWindowTextLengthW(h(f)) } > 0 {
                somme ^= melange(&|m| f.hash(m));
            }
        });
        for (b, _) in barres {
            let r = win::place(*b).unwrap_or_default();
            somme ^= melange(&|m| (*b, r.left, r.right, r.top, zone_horloge(*b)).hash(m));
        }
        somme ^= melange(&|m| montre().hash(m));
        // Les icônes changent de taille : la place de l'horloge aussi.
        if self.vues.0 != somme || self.vues.1 != *allure {
            self.vues = (somme, allure.clone());
            BOUGE.sonner();
        }
    }
    /// Les barres et leur écran.
    fn barres(&mut self) -> Vec<(Fen, String)> {
        let (barres, maintenant) = (win::barres(), Instant::now());
        self.ecrans.retain(|x| barres.contains(&x.0));
        barres.into_iter().map(|b| (b, ecran_connu(&mut self.ecrans, b, win::place(b).unwrap_or_default(), maintenant, cachees::ecran_de))).collect()
    }
    /// Le fichier n'est relu que s'il vient de changer.
    fn en_jeu(&mut self) -> bool {
        let f = lieux().racine.join("etat.json");
        let date = std::fs::metadata(&f).and_then(|m| m.modified()).ok();
        // Tout frais, il est peut-être encore en cours d'écriture : ce qui vient d'être lu ne vaut que pour cette fois.
        let frais = date.is_some_and(|d| d.elapsed().map_or(true, |e| e.as_secs() < 5));
        if frais || date != self.jeu.0 {
            self.jeu = (date, date.is_some() && menu::en_jeu(&f));
        }
        self.jeu.1
    }
    fn actualiser(&mut self) {
        if !self.relire() {
            unsafe { PostQuitMessage(0) };
            return;
        }
        self.langue.change(&lieux().racine);
        let affiches = AFFICHES.load(Relaxed);
        let clair = win::clair();
        // Aucune barre à suivre : les logos s'enlèvent, et la place des fenêtres n'est plus touchée. Tout revient dès que celle de Windows revient.
        let ecrans: Vec<(Fen, String)> = if win::remplacee() { vec![] } else if affiches || !self.choix.sans_barre.is_empty() || cachees::une() { self.barres() } else { vec![] };
        cachees::suivre(&ecrans, &self.choix.sans_barre, self.choix.toutes_cachees, &lieux().donnees);
        cachees::secourir(&lieux().donnees);
        let barres: Vec<(Fen, String)> = ecrans.into_iter().filter(|(b, e)| affiches && !self.choix.masque(e) && !cachees::est_cachee(*b)).collect();
        let mut batteries = pris(&BATTERIES).clone();
        for b in &mut batteries {
            b.coupee = b.genre == "manette" && manettes::est_coupee(&b.nom);
        }
        // Écran débranché ou masqué, Explorateur relancé.
        self.logos.retain(|l| barres.iter().any(|b| b.0 == l.barre) && win::existe(l.fen));
        let suit = barres.iter().any(|(_, e)| self.choix.place_sur(e) == "demarrer");
        if SUIVI.swap(suit, Relaxed) != suit {
            BOUGE.sonner();
        }
        let titre = win::dedans(Some(HWND_MESSAGE), 0, "TrayCompact.Host").map(win::titre);
        let allure = Allure::calculer(titre.as_deref(), self.choix.taille);
        self.regarder(&barres, &allure);
        let places = pris(&PLACES).clone().unwrap_or_default();
        for (b, e) in &barres {
            if !self.logos.iter().any(|l| l.barre == *b) {
                self.logos.extend(Logos::neufs(*b, repondre_logos));
            }
            let Some(l) = self.logos.iter_mut().find(|l| l.barre == *b) else { continue };
            let vide = Reperes::default();
            let r = places.get(b).unwrap_or(&vide);
            let horloge = bord_horloge(*b, r);
            l.placer(&batteries, r, bord_voisin(*b, horloge).min(r.meteo), horloge, self.choix.place_sur(e), self.choix.decalage_sur(e), clair, &allure);
        }
        if self.choix.raccourcis {
            let jeu = self.en_jeu();
            self.icone.montrer(t(if jeu { "Opti Monor, mode Jeu" } else { "Opti Monor, mode Bureautique" }));
        } else if Instant::now() > self.fin_annonce {
            self.icone.cacher();
        }
        if affiches {
            for (nom, n) in a_prevenir(&mut self.prevenus, &batteries, self.choix.prevenir) {
                self.annoncer(&tf("Batterie faible : %1 %", &[&n]), &tf("Pense à recharger : %1.", &[&langue::lire(&nom)]));
            }
        }
        if let Some((titre, texte)) = self.choix.jeux.then(|| jeux::annonce(&lieux().donnees)).flatten() {
            self.annoncer(&titre, &texte);
        }
    }
    fn annoncer(&mut self, titre: &str, texte: &str) {
        self.fin_annonce = Instant::now() + Duration::from_secs(20);
        self.icone.annoncer(titre, texte);
    }
    /// Lit la souris sans bloquer, si la dernière lecture date : le menu s'ouvrira avec les bonnes valeurs.
    fn relire_souris(&mut self, secondes: u64) {
        if self.lecture || self.lue.is_some_and(|l| l.elapsed().as_secs() < secondes) {
            return;
        }
        self.lecture = true;
        std::thread::spawn(|| envoyer(Lettre::Souris(lire_souris(), None)));
    }
    fn regler_souris(&mut self, dpi: bool, valeur: i32) {
        let Some(s) = self.souris.clone().filter(|_| !self.lecture) else { return };
        let (avant, unite) = if dpi { (s.dpi, "DPI") } else { (s.hz, "Hz") };
        if avant == valeur {
            return;
        }
        self.lecture = true;
        std::thread::spawn(move || {
            let fait = std::panic::catch_unwind(|| souris::regler(&lieux().donnees, &s, dpi, valeur)).unwrap_or_else(|_| Err(String::new()));
            let annonce = match fait {
                Ok(()) => (tf("Souris : %1", &[&format!("{avant} {unite} → {valeur} {unite}")]), t("Jusqu'au prochain changement de profil. Pour le garder, règle-le dans l'onglet Souris.").into()),
                Err(e) => (t("La souris n'a pas changé").into(), e),
            };
            envoyer(Lettre::Souris(lire_souris(), Some(annonce)));
        });
    }
    fn battre(&mut self, ms: u32) {
        if self.periode != ms {
            self.periode = ms;
            unsafe { SetTimer(Some(h(self.fen)), RYTHME, ms, None) };
        }
    }
    /// Vite au début, puis chaque seconde.
    fn au_rythme(&mut self) {
        let depuis = lieux().lancement.elapsed().as_secs_f64();
        if pris(&PLACES).as_ref().is_none_or(|p| p.is_empty()) && depuis < 2.0 {
            return; // l'horloge n'est pas encore trouvée : ils apparaîtraient au mauvais endroit
        }
        self.battre(if depuis > 20.0 { 1000 } else if depuis > 2.0 { 250 } else { 60 });
        self.actualiser();
    }
}
/// Une barre, sa place, depuis quand Windows donne cet écran, jusqu'à quand le croire, et son nom.
type Connu = (Fen, RECT, Instant, Instant, String);
/// Demander l'écran d'une barre dérange l'Explorateur : la réponse sert une demi-minute, tant que la barre n'a pas bougé.
/// Elle doit d'abord être restée la même deux secondes : pendant qu'un écran s'allume, les premières peuvent être fausses.
fn ecran_connu(connus: &mut Vec<Connu>, barre: Fen, ou: RECT, maintenant: Instant, demander: impl Fn(Fen) -> String) -> String {
    let i = connus.iter().position(|x| x.0 == barre && x.1 == ou);
    if let Some(x) = i.map(|i| &connus[i]).filter(|x| maintenant < x.3) {
        return x.4.clone();
    }
    let e = demander(barre);
    let depuis = i.map(|i| &connus[i]).filter(|x| x.4 == e).map_or(maintenant, |x| x.2);
    let sure = !e.is_empty() && maintenant - depuis >= Duration::from_secs(2);
    connus.retain(|x| x.0 != barre);
    connus.push((barre, ou, depuis, if sure { maintenant + Duration::from_secs(30) } else { maintenant }, e.clone()));
    e
}
/// Une seule notification par décharge. Deux manettes identiques ont le même nom : l'une ne doit pas relancer le message de l'autre.
fn a_prevenir(prevenus: &mut HashSet<String>, liste: &[Batterie], prevenir: bool) -> Vec<(String, i32)> {
    prevenus.retain(|nom| !liste.iter().any(|b| b.nom == *nom) || liste.iter().any(|b| b.nom == *nom && !b.charge && b.pourcent < 20));
    liste.iter().filter(|b| prevenir && !b.charge && !b.veille() && b.pourcent < 15 && prevenus.insert(b.nom.clone())).map(|b| (b.nom.clone(), b.pourcent)).collect()
}
/// Le début de la zone de l'horloge d'après Windows. 0 : inconnu, comme sur les autres écrans.
fn zone_horloge(barre: Fen) -> i32 {
    win::dedans(Some(h(barre)), 0, "TrayNotifyWnd").and_then(win::place).map_or(0, |r| r.left)
}
fn bord_horloge(barre: Fen, r: &Reperes) -> i32 {
    let ici = win::place(barre).unwrap_or_default();
    let zone = zone_horloge(barre);
    if zone > ici.left {
        DEPASSE.store(r.horloge < zone, Relaxed); // Windows ne dit pas la vérité ici : on regarde plus souvent
    }
    reperes::bord(ici, zone, r.horloge, (100.0 * win::echelle(barre)) as i32)
}
/// BatteryHub a déjà ses logos près de l'horloge : les nôtres se mettent à côté, pas dessus.
fn bord_voisin(barre: Fen, horloge: i32) -> i32 {
    let (Some(r), Some(z)) = (win::place(barre), win::dedans(Some(h(barre)), 0, "WirelessBatteryWidget").filter(|v| win::visible(*v)).and_then(win::place)) else { return horloge };
    if z.right > z.left && z.left > r.left { horloge.min(z.left) } else { horloge }
}

// ------------------------------------------------------------------------- Messages ------

fn curseur() -> POINT {
    let mut c = POINT::default();
    unsafe { _ = GetCursorPos(&mut c) };
    c
}
fn faire(g: Geste) {
    match g {
        Geste::Ouvrir => ouvrir_application(),
        Geste::Demander(action) => {
            let _ = base::poser(&lieux().donnees.join("raccourci.json"), serde_json::json!({ "Action": action }).to_string().as_bytes());
            ouvrir_application();
        }
        Geste::Souris { dpi, valeur } => avec(|p| p.regler_souris(dpi, valeur)),
        Geste::Quitter => quitter(),
        Geste::Manette(m, quoi) => demander_manette(m, quoi),
        Geste::Revient(oui) => _ = std::thread::spawn(move || manettes::demander(&lieux().donnees, "revient", if oui { "1" } else { "0" })),
    }
}
/// Le menu de l'icône. Rien n'est emprunté pendant qu'il est ouvert : les logos continuent de suivre.
fn menu_principal() {
    let (fen, voulu, souris) = avec(|p| {
        unsafe { _ = KillTimer(Some(h(p.fen)), MENU) };
        (p.fen, std::mem::take(&mut p.menu_voulu), p.souris.clone())
    });
    if !voulu {
        return;
    }
    let l = lieux();
    let lignes = menu::principal(menu::en_jeu(&l.racine.join("etat.json")), &menu::profils(&l.donnees.join("profils.json")), souris.as_ref());
    let point = curseur();
    // Dans la barre : le menu se met à côté d'elle. Dans la petite fenêtre des icônes cachées : juste au-dessus de la souris.
    let barre = win::barres().into_iter().filter_map(win::place).find(|r| point.x >= r.left && point.x < r.right && point.y >= r.top && point.y < r.bottom);
    if let Some(g) = menu::montrer(&lignes, fen, point, barre, win::clair()) {
        faire(g);
    }
}
fn courrier() {
    // Un par un : un menu ouvert ici laisse arriver les suivants.
    loop {
        let l = {
            let mut c = pris(&COURRIER);
            if c.is_empty() { Lettre::Reste } else { c.remove(0) }
        };
        match l {
            Lettre::Annonce(titre, texte) => avec(|p| p.annoncer(&titre, &texte)),
            Lettre::Souris(s, annonce) => {
                avec(|p| {
                    (p.lecture, p.lue, p.souris) = (false, Some(Instant::now()), Some(s));
                    if let Some((titre, texte)) = annonce {
                        p.annoncer(&titre, &texte);
                    }
                });
                menu_principal();
            }
            Lettre::Manette { lignes, point, clair } => {
                if let Some(g) = menu::montrer(&lignes, ECOUTE.load(Relaxed), point, None, clair) {
                    faire(g);
                }
            }
            Lettre::Quitter => unsafe { PostQuitMessage(0) },
            Lettre::Reste => return,
        }
    }
}
/// Un clic ou un passage de la souris sur l'icône.
fn sur_icone(quoi: u32) {
    match quoi {
        WM_LBUTTONUP | NIN_BALLOONUSERCLICK => ouvrir_application(),
        WM_MOUSEMOVE => avec(|p| {
            if p.choix.raccourcis {
                p.relire_souris(5);
            }
        }),
        WM_RBUTTONUP => {
            let attendre = avec(|p| {
                p.menu_voulu = p.choix.raccourcis;
                p.relire_souris(2);
                if p.lecture {
                    unsafe { SetTimer(Some(h(p.fen)), MENU, 250, None) };
                }
                p.lecture
            });
            if !attendre {
                menu_principal();
            }
        }
        _ => {}
    }
}
unsafe extern "system" fn repondre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if w.0 == MENU => menu_principal(),
        WM_TIMER => avec(|p| p.au_rythme()),
        REPLACER => avec(|p| p.actualiser()),
        LETTRE => courrier(),
        ICONE => sur_icone(l.0 as u32),
        WM_DISPLAYCHANGE => avec(|p| p.ecrans.clear()),
        _ => {
            let (coquille, barre_neuve) = avec(|p| (p.coquille, p.barre_neuve));
            if m != 0 && m == coquille {
                // Une fenêtre s'ouvre, une autre se ferme.
                if matches!(w.0 & 0x7FFF, 1 | 2) && SUIVI.load(Relaxed) {
                    BOUGE.sonner();
                }
            } else if m != 0 && m == barre_neuve {
                avec(|p| p.icone.visible = false); // l'Explorateur a été relancé : l'icône est à remettre
            } else {
                return DefWindowProcW(f, m, w, l);
            }
        }
    }
    LRESULT(0)
}
unsafe extern "system" fn repondre_logos(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    const PRENDRE_LE_CLIC_SANS_LA_MAIN: isize = 3;
    let x = l.0 as i16 as i32;
    let ici = |quoi: &mut dyn FnMut(&mut Logos)| avec(|p| p.logos.iter_mut().filter(|l| l.fen == win::n(f)).for_each(|l| quoi(l)));
    match m {
        WM_MOUSEACTIVATE => return LRESULT(PRENDRE_LE_CLIC_SANS_LA_MAIN), // un clic ne prend pas la main sur le jeu ou la fenêtre en cours
        WM_LBUTTONUP => ouvrir_application(),
        WM_MOUSEMOVE => ici(&mut |l| l.survoler(Some(x))),
        windows::Win32::UI::Controls::WM_MOUSELEAVE => ici(&mut |l| l.survoler(None)),
        // Clic droit sur une manette : son menu. Ailleurs, celui de la barre des tâches.
        WM_RBUTTONDOWN | WM_RBUTTONUP => {
            let mut sur = None;
            ici(&mut |l| {
                sur = l.manette(x).map(|nom| (nom.to_string(), win::place(l.barre).unwrap_or_default().top, l.est_clair()));
                if sur.is_some() && m == WM_RBUTTONUP {
                    l.survoler(None);
                }
            });
            let Some((nom, haut, clair)) = sur else { return DefWindowProcW(f, m, w, l) };
            if m == WM_RBUTTONUP {
                menu_manette(nom, POINT { x: curseur().x, y: haut - 4 }, clair);
            }
        }
        _ => return DefWindowProcW(f, m, w, l),
    }
    LRESULT(0)
}

/// `reglages` : un essai, avec un autre fichier et, s'il le demande, seulement les mesures déjà prises.
pub fn tenir(reglages: Option<(PathBuf, bool)>, au_demarrage: bool) {
    let racine = base::ici().join("..\\..");
    let racine = std::path::absolute(&racine).unwrap_or(racine);
    let essai = reglages.is_some();
    let (reglages, memoire_seule) = reglages.unwrap_or_else(|| (racine.join("Application\\Donnees\\batteries.json"), false));
    let donnees = reglages.parent().map(Path::to_path_buf).unwrap_or_default();
    let l = LIEUX.get_or_init(|| Lieux { memoire: reglages.with_extension("tsv"), donnees, reglages, racine, essai, memoire_seule, lancement: Instant::now() });
    // Un essai peut tourner à côté du vrai.
    let Some(_seul) = verrou::prendre(if essai { "OptiMonor.Batteries.Essai" } else { "OptiMonor.Batteries" }) else { return };
    // Avant tout le reste : même s'il n'a plus rien à montrer, il remet les barres qu'un arrêt forcé aurait laissées cachées.
    if !essai {
        cachees::reprendre(&l.donnees);
    }
    let Some(fen) = barre::fenetre("OptiMonor.Ecoute", TITRE, None, WS_EX_TOOLWINDOW, repondre) else { return };
    let mut p = Programme {
        fen,
        choix: Choix::default(),
        date: None,
        absences: 0,
        au_demarrage,
        langue: Default::default(),
        logos: vec![],
        vues: (0, Allure::calculer(None, 0)),
        ecrans: vec![],
        jeu: (None, false),
        prevenus: HashSet::new(),
        icone: Icone::neuve(fen, ICONE),
        fin_annonce: Instant::now(),
        souris: None,
        lue: None,
        lecture: false,
        menu_voulu: false,
        periode: 0,
        coquille: unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) },
        barre_neuve: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
    };
    if !p.relire() {
        return;
    }
    langue::choisir(&l.racine);
    ECOUTE.store(fen, Relaxed);
    // Les dernières mesures connues s'affichent tout de suite, en pâle si elles datent. Les nouvelles arrivent juste après.
    *pris(&BATTERIES) = montrables(sources::lire(&l.memoire, true));
    unsafe { _ = RegisterShellHookWindow(h(fen)) };
    p.battre(60);
    ICI.set(Some(p));
    // Tout ce qui peut attendre (G HUB, horloge) reste hors du fil des fenêtres : la barre des tâches ne doit jamais attendre.
    tenir_bon(guetter, 0);
    tenir_bon(mesurer, 0);
    if !essai {
        tenir_bon(garder_icones, 0);
        tenir_bon(|| logitech::tenir(&lieux().donnees), 0);
        tenir_bon(|| chercheur::tenir(&lieux().donnees), 0);
        let revenues = || {
            manettes::surveiller(&lieux().donnees, |nom| {
                let nom = langue::lire(&nom);
                envoyer(Lettre::Annonce(t("Ta manette est revenue").into(), tf("Un programme s'en sert : %1 n'a pas pu rester déconnectée.", &[&nom])));
            })
        };
        tenir_bon(revenues, 0);
    }
    tenir_bon(|| jeux::surveiller(lieux().donnees.clone(), if lieux().essai { PathBuf::new() } else { exe_application() }, || JEUX.load(Relaxed)), 0);
    let mut m = MSG::default();
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    cachees::rendre_tout(&l.donnees);
    // Les logos et l'icône partent avec lui.
    drop(ICI.take());
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::dessin::essais::batterie;
    #[test]
    fn choix() {
        let lu = |s: &str, garde: bool| Choix::lire(&serde_json::from_str(s).unwrap(), || garde);
        assert!(lu("{}", false).is_none() && lu("null", true).is_none() && lu(r#"{"Actif":false,"Jeux":false}"#, false).is_none(), "tout est coupé");
        assert!(lu("{}", true).is_some_and(|c| c.raccourcis && !c.actif), "une manette à garder déconnectée");
        assert!(lu(r#"{"Souris":true,"Raccourcis":false}"#, false).is_some_and(|c| c.souris && !c.raccourcis), "une souris à garder réglée");
        assert!(lu(r#"{"Recherche":true,"Raccourcis":false}"#, false).is_some_and(|c| c.recherche && !c.raccourcis), "la recherche seule");
        assert!(lu(r#"{"Raccourcis":true}"#, false).is_some() && lu(r#"{"Actif":true,"Raccourcis":false}"#, false).is_some_and(|c| !c.raccourcis && c.prevenir && c.demarrage && c.taille == -1));
        let c = lu(r#"{"Actif":true,"Gauche":true,"Masques":["\\\\?\\DISPLAY#A"],"BarresCachees":["B"],"ToutesCachees":true,"Places":{"\\\\?\\display#b":"demarrer","C":3},"Decalages":{"C":-5,"D":40,"E":"x"},"Taille":24}"#, false).unwrap();
        assert!(c.masque("\\\\?\\display#a") && !c.masque("B") && c.toutes_cachees && c.sans_barre == ["B"]);
        assert_eq!([c.place_sur("\\\\?\\DISPLAY#B"), c.place_sur("C")], ["demarrer", "debut"]);
        assert_eq!((c.decalage_sur("c"), c.decalage_sur("d"), c.decalage_sur("e"), c.taille), (0, 40, 0, 24));
    }
    #[test]
    fn rythme_des_mesures() {
        assert_eq!([repos(true, true, 0), repos(true, true, 500)], [30_000; 2], "le coup d'œil suffit");
        assert_eq!([repos(false, false, 0), repos(false, true, 500)], [30_000; 2], "pendant un jeu, ou si Windows prévient toujours");
        assert_eq!([repos(true, false, 0), repos(true, false, 19), repos(true, false, 20), repos(true, false, u32::MAX)], [3000, 3000, 10_000, 10_000]);
        // Le coup d'œil verrait-il tout ? Démarrer au milieu, première icône au bord annoncé.
        let r = |demarrer, horloge| Reperes { demarrer, horloge, barre: RECT { right: 1920, ..Default::default() }, ..Default::default() };
        let (milieu, bout) = (r(Some((800, 845)), 1620), r(Some((6, 51)), 1620));
        assert_eq!([sur(Some(&milieu), 1620, false), sur(Some(&milieu), 0, false), sur(Some(&milieu), 1650, false), sur(Some(&bout), 1620, false), sur(Some(&r(None, 1620)), 1620, false), sur(Some(&milieu), 1620, true), sur(None, 0, false)], [true, true, false, false, false, false, false]);
    }
    #[test]
    fn ecran_dune_barre() {
        let (t0, demandes) = (Instant::now(), std::cell::Cell::new(0));
        let (mut c, ici, ailleurs) = (vec![], RECT { right: 1920, ..Default::default() }, RECT { left: 1920, right: 3840, ..Default::default() });
        let mut a = |s: u64, ou: RECT, reponse: &str| {
            let avant = demandes.get();
            let e = ecran_connu(&mut c, 7, ou, t0 + Duration::from_secs(s), |_| {
                demandes.set(avant + 1);
                reponse.into()
            });
            (e, demandes.get() > avant)
        };
        let dit = |e: &str, demande| (e.to_string(), demande);
        // Fausse pendant que l'écran s'allume, puis juste pendant deux secondes : alors seulement elle est gardée.
        assert_eq!([a(0, ici, "B"), a(1, ici, "B"), a(2, ici, "A"), a(3, ici, "A"), a(4, ici, "A")].map(|x| x.1), [true; 5], "pas encore sûre");
        assert_eq!([a(5, ici, "?"), a(33, ici, "?"), a(34, ici, "A"), a(35, ici, "?")], [dit("A", false), dit("A", false), dit("A", true), dit("A", false)], "vérifiée toutes les trente secondes");
        assert_eq!([a(36, ailleurs, "C"), a(37, ailleurs, "C")], [dit("C", true), dit("C", true)], "elle a bougé");
        assert_eq!([a(38, ailleurs, ""), a(39, ailleurs, ""), a(45, ailleurs, "")], [dit("", true), dit("", true), dit("", true)], "sans nom, on redemande");
    }
    #[test]
    fn travail_relance() {
        static FOIS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        static FILS: Mutex<Vec<std::thread::ThreadId>> = Mutex::new(vec![]);
        tenir_bon(|| {
            pris(&FILS).push(std::thread::current().id());
            if FOIS.fetch_add(1, Relaxed) == 0 {
                panic!("panne voulue par cet essai");
            }
        }, 0);
        assert!(systeme::attendre(8000, || pris(&FILS).len() == 2), "il repart");
        std::thread::sleep(Duration::from_millis(300));
        let f = pris(&FILS);
        assert!(f.len() == 2 && f[0] != f[1], "sur un fil neuf, et une fois fini il ne repart pas");
    }
    #[test]
    fn une_demande_a_la_fois() {
        static B: AtomicBool = AtomicBool::new(false);
        let un = Occupe::prendre(&B);
        assert!(un.is_some() && Occupe::prendre(&B).is_none());
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _un = un;
            panic!("panne voulue par cet essai");
        }));
        assert!(Occupe::prendre(&B).is_some(), "rendue malgré la panne");
    }
    #[test]
    fn faibles() {
        let mut p = HashSet::new();
        let mut dire = |l: &[Batterie]| a_prevenir(&mut p, l, true).len();
        let m = |n, charge, age| Batterie { nom: "Manette DualSense".into(), ..batterie("manette", n, charge, age) };
        let (faible, pleine) = (m(9, false, 0), m(80, false, 0));
        assert_eq!([dire(&[faible.clone()]), dire(&[faible.clone()]), dire(&[pleine.clone()]), dire(&[faible.clone()])], [1, 0, 0, 1], "une fois par décharge");
        assert_eq!([dire(&[pleine.clone()]), dire(&[pleine.clone(), faible.clone()]), dire(&[pleine.clone(), faible.clone()]), dire(&[faible.clone(), pleine.clone()])], [0, 1, 0, 0], "deux manettes identiques : pas de message en boucle");
        assert_eq!([dire(&[]), dire(&[m(9, false, 60)]), dire(&[m(9, true, 0)]), dire(&[m(15, false, 0)])], [0; 4], "en veille, en charge, 15 %");
        assert!(a_prevenir(&mut HashSet::new(), &[faible], false).is_empty(), "coupé dans l'application");
    }
    #[test]
    fn quelle_application() {
        let d = std::env::temp_dir().join(format!("opti-logos-fenetre-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["OptiMonorRust.exe", "autre.exe"] {
            std::fs::write(d.join(f), "faux").unwrap();
        }
        let ouvre = |texte: String| {
            std::fs::write(d.join("fenetre.txt"), texte).unwrap();
            exe_fenetre(&d, "C:\\habituelle.exe".into())
        };
        let h = PathBuf::from("C:\\habituelle.exe");
        assert_eq!(exe_du_dossier(&d), d.join("OptiMonorRust.exe"), "sans la 1.11.x");
        assert_eq!(exe_du_dossier(&d.join("vide")), d.join("vide\\OptiMonorRust.exe"));
        assert_eq!(exe_fenetre(&d, h.clone()), h);
        assert_eq!(ouvre(format!("{}\r\n", d.join("OptiMonorRust.exe").display())), d.join("OptiMonorRust.exe"));
        for x in [d.join("partie\\OptiMonorRust.exe").display().to_string(), d.join("autre.exe").display().to_string(), "<|>".into(), String::new()] {
            assert_eq!(ouvre(x), h, "jamais un autre programme, ni un chemin abîmé");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
