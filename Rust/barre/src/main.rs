//! Barre flottante d'Opti Monor. Posée à côté de celle de Windows, ou à sa place si on le lui demande.
//!
//! Sans cette demande, elle ne cache rien, ne réserve aucune place, et n'écrit que ses propres fichiers (voir `lieux`).
//! Pendant un jeu en plein écran sur son écran, la barre s'efface et ne lit plus rien ; elle ne se remet jamais de force
//! au premier plan (c'est ce qui fait sortir des jeux avec d'autres barres).
//!
//!   Barre.exe                         ouvre la barre, ou rien si elle est déjà ouverte
//!   Barre.exe --quitter               rend celle de Windows, ferme ; 0 une fois plus aucun Barre.exe d'ici ouvert, 1 au bout de 8 secondes
//!   Barre.exe --remplacer oui|non     garde ce choix et l'applique tout de suite
//!   Barre.exe --rendre                remet celle de Windows quoi qu'il arrive, même si aucune barre n'est ouverte ; 1 si l'Explorateur n'a pas répondu
//!   Barre.exe --etat                  0 fermée, 1 ouverte à côté, 2 ouverte à la place de celle de Windows
//!   Barre.exe --sans-explorateur      ouverte par `Depart.exe` à la place de l'Explorateur (voir `depart`) ; 20 si elle ne doit pas le remplacer, 21 si ses réglages sont tenus par un autre programme
//!   Barre.exe --veiller-l-ouverture    ouvre l'Explorateur si aucun bureau n'est là après l'ouverture de la session (voir `veilleur`)
//!   --langue fr|en, --donnees <dossier> avec chacune
//!   Barre.exe --remontrer             remontre les fenêtres des autres bureaux, si plus aucune barre ne les garde
//!   --aide, --bureau, --secours et --capture : pour elle-même (voir `aide`, `bureau`, `secours` et `capture`)
#![windows_subsystem = "windows"]
mod aide;
mod ancien;
mod ancrage;
mod annonces;
mod alttab;
mod apercu;
mod avis;
mod barre;
mod batterie;
mod bords;
mod bureau;
mod bureaux;
mod bureaux_ici;
mod bureaux_menu;
mod bureaux_windows;
mod cachette;
mod capture;
mod centre;
mod clavier;
mod commun;
mod coulisses;
mod decor;
mod demarrage;
#[allow(dead_code)] // le reste sert à `Depart.exe`
mod depart;
mod depart_panneau;
mod depot;
mod dessin;
mod diaporama;
mod dispositions;
mod donnees;
mod dossier;
mod droits;
mod encre;
mod emojis;
mod etats;
mod evenements;
mod explorateur;
mod fenetres;
mod fond;
mod grandeur;
mod guichet;
mod hdr;
mod icones;
mod index;
mod interface;
mod ejection;
mod environnement;
#[cfg(test)]
mod essai;
mod executer;
mod epingles;
mod jeu;
mod langue;
mod lieux;
mod magasin;
mod materiel;
mod memoire;
mod menu_x;
mod modifier;
mod musique;
mod notifications;
mod panneau;
mod pilule;
mod place;
mod plateau;
mod presse;
mod raccourcis;
mod ranger;
mod recherche;
mod reglages;
mod remplacer;
mod repere;
mod repli;
mod rythme;
mod saisie;
#[cfg(feature = "scenario")]
mod scenario;
mod secours;
mod son;
mod surface;
mod systeme;
mod taches;
mod toast;
mod toast_base;
mod toast_clic;
mod touches;
mod traycompact;
#[allow(dead_code)] // le reste sert à `Depart.exe`
mod veilleur;
mod widgets;

use aide::Demande;
use avis::{Clic, Registre};
use barre::{Barre, Cible, DEVANT, FLASH};
use commun::Commun;
use evenements::{bientot, Crochets, Dossiers};
use langue::{t, tf};
use panneau::Detail;
use reglages::{Champ, Genre};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use surface::{Surface, CLASSE};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const M_MESURES: u32 = WM_APP + 1;
pub const M_MUSIQUE: u32 = WM_APP + 2;
pub const M_PAPIER: u32 = WM_APP + 3;
pub const M_AVIS: u32 = WM_APP + 4;
pub const M_INDEX: u32 = WM_APP + 5;
pub const M_AIDE: u32 = WM_APP + 6;
pub const M_FICHIERS: u32 = WM_APP + 7;
pub const M_ETATS: u32 = WM_APP + 8;
/// Windows parle de la place réservée au bord de l'écran.
pub const M_PLACE: u32 = WM_APP + 9;
/// Le secours s'est arrêté.
pub const M_SECOURS: u32 = WM_APP + 10;
/// Prendre (1) ou rendre (0) la place de la barre de Windows ; 2 : seulement dire où on en est.
const M_REMPLACER: u32 = WM_APP + 11;
/// Le panneau du son a de nouvelles valeurs.
pub const M_SON: u32 = WM_APP + 12;
/// Notre bureau est prêt, il tient l'interface de Windows, ou il s'est arrêté (voir `bureau`).
pub const M_BUREAU: u32 = WM_APP + 13;
/// Le petit menu des clés USB (0) ou des claviers (1) ; à partir de deux, celui d'une tuile ; à partir de `DU_RESTE`, celui d'un programme.
pub const M_MENU: u32 = WM_APP + 14;
/// Un fichier est tiré au-dessus de la barre.
pub const M_DEPOT: u32 = WM_APP + 15;
/// Un programme derrière « … » a le même menu que sur la barre.
pub const DU_RESTE: usize = 1000;
/// Un programme change son avancement ou sa pastille (`taches`).
pub const M_TACHES: u32 = WM_APP + 18;
/// « Ouvrir Windows sans l'Explorateur » a fini de s'allumer, ou n'a pas pu (`depart_panneau`).
pub const M_DEPART: u32 = WM_APP + 22;
/// La souris est-elle encore là ? Vérifié après un menu.
pub const T_SOURIS_VIDE: usize = 1;
/// Relire les fenêtres : posée par `evenements::bientot`, une seule fois pour toute une rafale.
pub const T_FENETRES: usize = 2;
/// La prochaine minute, ou la prochaine seconde si on les montre.
pub const T_HEURE: usize = 3;
const T_FIN: usize = 4;
pub const T_VERRE: usize = 5;
pub const T_APERCU: usize = 6;
/// La souris reste sur un aperçu : montrer la fenêtre en vraie grandeur, puis la faire apparaître peu à peu.
pub const T_GRANDEUR: usize = 35;
/// La souris a quitté la pilule ouverte au survol.
pub const T_PILULE: usize = 36;
/// Alt + Tab est ouvert : Alt est-il encore tenu ?
pub const T_BASCULE: usize = 37;
/// Le menu est ouvert par-dessus un plein écran.
pub const T_JEU: usize = 38;
/// Une fenêtre a été demandée : est-elle vraiment devant ?
pub const T_CONFIRMER: usize = 39;
pub const T_FERMER: usize = 7;
pub const T_FINIR: usize = 8;
pub const T_REGLAGE: usize = 9;
pub const T_CONFIRME: usize = 11;
/// Seulement quand un panneau est ouvert : un clic ailleurs le ferme.
const T_AILLEURS: usize = 12;
pub const T_VOLUME: usize = 13;
/// Les écrans, le fond ou le thème ont changé : on attend que tout soit rangé.
const T_ECRANS: usize = 14;
/// Les écrans ont vraiment changé. Quand c'est l'autre barre qui a repris sa place, non : oublier alors les refus ferait redemander sans fin.
static ECRANS_CHANGES: AtomicBool = AtomicBool::new(false);
const T_FICHIERS: usize = 15;
const T_AVIS: usize = 16;
/// Rendre à Windows la mémoire qui n'a servi qu'un instant : au départ, puis après la recherche ou un panneau.
pub const T_MENAGE: usize = 17;
/// La barre de Windows n'a pas encore pu être remise : réessayer.
const T_RENDRE: usize = 18;
/// L'Explorateur vient de redémarrer : ses barres arrivent une à une.
const T_NEES: usize = 19;
/// Un jeu couvre toutes nos barres : le regarder de loin en loin, sans être réveillé par lui.
const T_COUVERTES: usize = 20;
/// Le PC se réveille, la session se rouvre ou les écrans se rallument : deux regards, tout ne revient pas d'un coup.
const T_REVEIL: usize = 21;
/// Les écrans ont changé il y a un instant : Windows a-t-il gardé la place de la barre ?
const T_PLACE: usize = 22;
/// Des programmes n'ont peut-être pas entendu qu'on leur demandait leurs icônes.
const T_ICONES: usize = 23;
/// Le bureau vient de passer devant (Windows + D) : le regarder encore, une fois levé.
const T_BUREAU: usize = 24;
/// Personne ne se sert plus de la barre : elle peut se cacher.
pub const T_RETRAIT: usize = 25;
/// Cachée, elle regarde si la souris est au bord.
pub const T_GUET: usize = 26;
/// Elle a fini de glisser hors de l'écran.
pub const T_PARTIE: usize = 27;
/// L'Explorateur s'en va ou revient : le pas suivant (voir `interface`).
pub const T_INTERFACE: usize = 28;
/// Un fichier attend au-dessus d'un programme : sa fenêtre va venir devant.
pub const T_DEPOT: usize = 45;
/// La barre a renoncé à remplacer celle de Windows : le panneau s'ouvre pour le dire.
const T_DIRE: usize = 31;
const T_ALLUMES: usize = 32;
/// La session devait se fermer : est-elle encore là ? Windows arrête un programme bien avant.
const T_ANNULE: usize = 46;
const ANNULE: u32 = 7000;
/// Une commande arrivée pendant que la barre faisait autre chose : elle est suivie dès qu'elle est libre.
const T_ORDRE: usize = 47;
/// Le secours ne s'est pas rouvert du premier coup, ou la session se ferme : à revoir bientôt.
pub const T_GARDE: usize = 48;
static ORDRE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);
/// Ce que Windows a dit des écrans en dernier.
static ETEINTS: AtomicBool = AtomicBool::new(false);
const REVEILS: [u32; 2] = [900, 5000];
/// En millisecondes après la prise de la place : à 3, 12 puis 40 secondes.
const DEMANDES: [u32; 3] = [3000, 9000, 28000];
/// Le message de Windows quand les écrans s'éteignent ou se rallument.
const ECRANS_ALLUMES: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
/// Après un redémarrage de l'Explorateur, en millisecondes : le temps jusqu'à chaque vérification.
const REGARDS: [u32; 5] = [300, 700, 1500, 3000, 6000];
const RACCOURCI: i32 = 1;
const TITRE: PCWSTR = w!("Barre Opti Monor");

thread_local! {
    /// Une par écran ; la première reçoit les nouvelles pour toutes.
    static BARRES: RefCell<Vec<Barre>> = const { RefCell::new(vec![]) };
    static OREILLES: RefCell<Oreilles> = RefCell::default();
}
/// Ce qui prévient la barre, à garder tant qu'elle vit.
#[derive(Default)]
struct Oreilles {
    crochets: Option<Crochets>,
    dossiers: Option<Dossiers>,
    registre: Option<Registre>,
    /// Dossiers qui viennent de changer.
    en_attente: Vec<usize>,
    /// Les programmes épinglés à la barre de Windows ont changé.
    epingles_vieilles: bool,
    /// Vérifications déjà faites depuis la naissance de l'Explorateur.
    regards: usize,
    /// Regards déjà faits depuis le réveil, et demandes d'icônes depuis la prise de la place.
    reveils: usize,
    demandes: usize,
    battue: Option<Instant>,
    /// Le dernier ménage de la mémoire.
    range: Option<Instant>,
}
/// Le message par lequel Windows raconte la vie des fenêtres, et celui de la naissance d'une barre.
static VIE: AtomicU32 = AtomicU32::new(0);
static NEE: AtomicU32 = AtomicU32::new(0);
static CHEF: AtomicIsize = AtomicIsize::new(0);
/// La session de Windows se ferme : ne plus rien reprendre.
static FINIE: AtomicBool = AtomicBool::new(false);
pub fn chef() -> HWND {
    HWND(CHEF.load(Ordering::Relaxed) as _)
}

/// La barre à qui est cette fenêtre, sinon la première. Rien si elle est déjà en train de travailler : Windows peut rappeler
/// la fenêtre au milieu d'un appel.
fn avec<T>(f: HWND, g: impl FnOnce(&mut Barre) -> T) -> Option<T> {
    BARRES.with(|b| {
        let mut b = b.try_borrow_mut().ok()?;
        let n = b.iter().position(|b| ou(b, f).is_some()).unwrap_or(0);
        b.get_mut(n).map(g)
    })
}
fn toutes(mut g: impl FnMut(&mut Barre) -> Result<()>) -> Option<Result<()>> {
    BARRES.with(|b| b.try_borrow_mut().ok().map(|mut b| b.iter_mut().try_for_each(&mut g)))
}
pub fn journal() -> PathBuf {
    lieux::donnees().join("barre.log")
}
pub fn noter(t: &str) {
    use std::io::Write;
    let f = journal();
    // Un fichier qui grossit depuis des mois ne sert à personne.
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 256 << 10) {
        let _ = std::fs::remove_file(&f);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let h = unsafe { GetLocalTime() };
        let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02} {t}", h.wDay, h.wMonth, h.wHour, h.wMinute, h.wSecond);
    }
}
fn verifier(quoi: &str, r: Result<()>) {
    if let Err(e) = r {
        noter(&format!("{quoi} : {e}"));
    }
}
pub fn maintenant() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Laquelle de nos fenêtres reçoit ce message.
#[derive(Clone, Copy, PartialEq)]
enum Ou {
    Barre,
    Panneau,
    Apercu,
    Recherche,
    Bascule,
}
fn ou(b: &Barre, f: HWND) -> Option<Ou> {
    if b.bascule.as_ref().is_some_and(|b| b.p.s.a_moi(f)) {
        return Some(Ou::Bascule);
    }
    [(&b.s, Ou::Barre), (&b.panneau.p.s, Ou::Panneau), (&b.apercu.p.s, Ou::Apercu), (&b.recherche.p.s, Ou::Recherche)].into_iter().find(|x| x.0.a_moi(f)).map(|x| x.1)
}

// ------------------------------------------------------------ Toutes les barres ------

/// Un fichier tiré vers la barre l'ouvre. Sans ça, elle marche quand même.
fn ecouter_les_fichiers(s: &Surface) {
    if let Err(e) = depot::ecouter(s.saisie) {
        noter(&format!("fichiers tirés vers la barre : {e}"));
    }
}
/// Une barre de plus, pour l'écran suivant.
fn ajouter(b: &mut Vec<Barre>) -> Result<()> {
    let (c, n) = (b[0].c.clone(), b.len());
    let titre = HSTRING::from(format!("Barre Opti Monor - {}", n + 1));
    let s = Surface::nouvelle(&c.gfx, PCWSTR(titre.as_ptr()), false)?;
    ecouter_les_fichiers(&s);
    let mut x = Barre::nouvelle(&c, s, n)?;
    x.reglages = b[0].reglages.pour(n);
    #[cfg(feature = "scenario")]
    {
        x.faux = b[0].faux.clone();
    }
    demarrer(&mut x)?;
    b.push(x);
    Ok(())
}
/// Remplit une barre neuve et la montre.
fn demarrer(b: &mut Barre) -> Result<()> {
    b.etats = b.c.etats.la();
    b.relire();
    b.relire_epingles();
    b.installer()?;
    b.fenetres()?;
    b.lire_musique()?;
    b.lire_avis()?;
    if !b.cachee {
        b.s.montrer(true);
    }
    Ok(())
}
/// Les écrans où il y a une barre à nous.
fn moniteurs(b: &[Barre]) -> Vec<isize> {
    b.iter().map(|b| b.moniteur).collect()
}
/// Met le nombre de barres et la barre de Windows d'accord avec les réglages.
fn accorder() -> Option<Result<()>> {
    if FINIE.load(Ordering::Relaxed) {
        return None;
    }
    // Windows arrête les programmes un par un, le secours parfois avant nous : en rouvrir un est alors impossible, et ce n'est pas une raison de
    // rendre la place, encore moins de l'écrire dans les réglages. Annulé, l'arrêt laisse tout reprendre.
    if unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 {
        unsafe { SetTimer(Some(chef()), T_GARDE, 2000, None) };
        return None;
    }
    // À l'ouverture, « une barre sur chaque écran » reste comme la personne l'a laissé.
    static OUVERTE: AtomicBool = AtomicBool::new(false);
    let vient_d_etre_choisi = OUVERTE.swap(true, Ordering::Relaxed);
    BARRES.with(|b| {
        let mut b = b.try_borrow_mut().ok()?;
        let premiere = b.first()?;
        let (voulu, haut, libre) = (premiere.reglages.oui(Champ::Remplacer), premiere.reglages.oui(Champ::Haut), b.iter().any(|b| b.sans_place()));
        // Sur un bureau d'essai, l'Explorateur n'est jamais touché.
        let seul = !premiere.reglages.oui(Champ::Explorateur) && interface::le_vrai_bureau();
        if !voulu || premiere.reglages.oui(Champ::Explorateur) {
            depart_panneau::rendre();
        }
        if !voulu {
            remplacer::redemander();
        }
        // Un écran a pu être branché ou débranché depuis.
        b.iter_mut().for_each(|b| b.moniteur = b.mon_ecran().0 as isize);
        let mut replacer = false;
        if voulu && !remplacer::actif() && remplacer::pas_cette_fois() {
            // La raison est dans le panneau. Les réglages restent allumés.
        } else if voulu && !remplacer::actif() {
            // Windows avait une barre sur chaque écran : la nôtre aussi.
            let partout = vient_d_etre_choisi && explorateur::barres().len() > 1;
            let accord = remplacer::prendre(chef(), haut, libre, seul, &moniteurs(&b));
            if accord == remplacer::Accord::Bientot {
                // Rien n'est décidé, ni écrit : cet essai-ci ne compte pas.
                OUVERTE.store(vient_d_etre_choisi, Ordering::Relaxed);
                unsafe { SetTimer(Some(chef()), T_GARDE, remplacer::REDEMANDER, None) };
            }
            let pris = accord == remplacer::Accord::Pris;
            if pris {
                // Refait à chaque fois : le dossier d'Opti Monor a pu changer de place.
                b[0].c.aide.demander(Demande::Raccourci(remplacer::raccourci().to_string_lossy().into_owned()));
            }
            let deja = remplacer::deja_tenue();
            if accord == remplacer::Accord::Jamais {
                renoncer(deja);
            }
            if let Some(oui) = accord.a_garder(deja) {
                for b in b.iter_mut() {
                    b.reglages.mettre(Champ::Remplacer, oui as i32);
                    if partout && pris {
                        b.reglages.mettre(Champ::Tous, 1);
                    }
                }
                if let Err(e) = b[0].reglages.garder() {
                    noter(&format!("réglages non gardés : {e}"));
                }
            }
            replacer = pris;
            if pris {
                demander_encore();
            }
        } else if !voulu && remplacer::actif() {
            rendre_bientot(&mut b);
            replacer = true;
        } else if voulu {
            let trop = interface::trop_d_arrets();
            match if trop { remplacer::Suite::Abandon } else { remplacer::verifier(haut, libre) } {
                remplacer::Suite::Rien => {}
                // L'Explorateur a redémarré : il a oublié la place réservée.
                remplacer::Suite::Neuves => {
                    b.iter_mut().for_each(|b| b.prise = Default::default());
                    replacer = true;
                }
                remplacer::Suite::Abandon => {
                    noter(if trop && interface::perdu() { "l'Explorateur ne revient pas, même relancé : la barre ne remplace plus celle de Windows" } else if trop { "l'Explorateur s'est arrêté deux fois de suite : la barre de Windows est rendue" } else { "le secours ne tient pas : la barre de Windows est rendue" });
                    if trop {
                        unsafe { SetTimer(Some(chef()), T_DIRE, 3000, None) };
                    } else {
                        renoncer(true);
                    }
                    b.iter_mut().for_each(|b| b.reglages.mettre(Champ::Remplacer, 0));
                    if let Err(e) = b[0].reglages.garder() {
                        noter(&format!("réglages non gardés : {e}"));
                    }
                    rendre_bientot(&mut b);
                    replacer = true;
                }
            }
        }
        // Elle est cachée, le secours est là : l'Explorateur peut maintenant laisser toute la place.
        if b[0].reglages.oui(Champ::Remplacer) && remplacer::actif() {
            interface::vouloir(chef(), seul);
        }
        let combien = if b[0].reglages.oui(Champ::Tous) { barre::ecrans().len().max(1) } else { 1 };
        replacer |= combien != b.len();
        if combien < b.len() {
            // Là où la nôtre s'en va, celle de Windows revient d'abord.
            remplacer::tenir(&moniteurs(&b[..combien]));
            b.truncate(combien);
        }
        Some((|| {
            while b.len() < combien {
                ajouter(&mut b)?;
            }
            // Et elle n'est cachée que là où la nôtre est posée.
            remplacer::tenir(&moniteurs(&b));
            if replacer {
                for b in b.iter_mut() {
                    b.installer()?;
                    b.lire_avis()?;
                    b.replacer_panneau()?;
                }
            }
            Ok(())
        })())
    })
}
/// La place ne se prend pas, ou ne se garde pas : la raison se montre. Déjà tenue, « Ouvrir Windows sans l'Explorateur » s'éteint aussi, et garde la sienne.
fn renoncer(deja: bool) {
    remplacer::renoncer(deja);
    if deja {
        depart_panneau::rendre_parce_que(depart::SECOURS_TOMBE);
    }
    unsafe { SetTimer(Some(chef()), T_DIRE, 3000, None) };
}
/// Un programme de Windows occupe la place du bureau : le panneau s'ouvre de lui-même pour le dire.
fn montrer_l_inconnu() {
    if interface::inconnu_a_dire() {
        unsafe { SetTimer(Some(chef()), T_DIRE, 1000, None) };
    }
}
/// L'Explorateur s'en va, ou revient : un pas de plus.
fn suivre_l_interface() -> Option<Result<()>> {
    let avant = (interface::etat(), interface::mot());
    let (encore, a_ouvrir) = interface::avancer();
    montrer_l_inconnu();
    if let Some(ms) = encore {
        unsafe { SetTimer(Some(chef()), T_INTERFACE, ms, None) };
    }
    if let Some(q) = a_ouvrir {
        avec(chef(), |b| b.c.ouvrir(&q));
    }
    if (interface::etat(), interface::mot()) == avant {
        return None;
    }
    // La place au bord de l'écran, les panneaux : tout suit.
    let r = accorder();
    toutes(|b| if b.panneau.ouvert == Some(Detail::Reglages) { b.replacer_panneau() } else { Ok(()) });
    r
}
/// Un raccourci de Windows que l'Explorateur ne tient plus.
fn faire(t: touches::Touche) -> Option<Result<()>> {
    use touches::Touche::*;
    match t {
        CePc => avec(chef(), |b| b.ouvrir_programme(dossier::CE_PC)).map(Ok),
        Bureau => {
            touches::montrer_le_bureau();
            None
        }
        Executer => {
            executer::ouvrir();
            None
        }
        Parametres => avec(chef(), |b| b.ouvrir_programme("ms-settings:")).map(Ok),
        Capture => avec(chef(), |b| b.ouvrir_programme("ms-screenclip:")).map(Ok),
        Rechercher => chercher_ici(),
        Ranger(f, ecran) => {
            ranger::fleche(f, ecran);
            None
        }
        Programme(n) => avec(sous_la_souris(), |b| b.programme_numero(n)),
        Autre(a) => raccourcis::faire(a),
    }
}
/// La barre de l'écran où est la souris.
fn sous_la_souris() -> HWND {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    barre_a(p)
}
/// Celle de l'écran où est ce point.
fn barre_a(p: POINT) -> HWND {
    let ecran = unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) }.0 as isize;
    BARRES.with(|b| b.try_borrow().ok().and_then(|b| b.iter().find(|b| b.moniteur == ecran).map(|b| b.s.f))).unwrap_or(chef())
}
/// La liste ouverte reçoit la suite, où qu'elle soit ; sinon elle s'ouvre sur l'écran de la souris.
fn basculer(arriere: bool) -> Option<Result<()>> {
    let f = BARRES.with(|b| b.try_borrow().ok().and_then(|b| b.iter().find(|b| b.bascule.is_some()).map(|b| b.s.f))).unwrap_or_else(sous_la_souris);
    avec(f, |b| b.basculer(arriere))
}
fn chercher_ici() -> Option<Result<()>> {
    avec(sous_la_souris(), |b| b.ouvrir_le_menu())
}
/// Les touches de volume et de lecture : sans l'Explorateur, elles arrivent ici quand aucun programme n'en veut.
fn touche_du_clavier(commande: u32) -> Option<Result<()>> {
    use windows::Win32::System::SystemServices::*;
    avec(chef(), |b| match APPCOMMAND_ID(commande & 0xfff) {
        APPCOMMAND_VOLUME_UP => b.regler_volume(1),
        APPCOMMAND_VOLUME_DOWN => b.regler_volume(-1),
        APPCOMMAND_VOLUME_MUTE => musique::couper(),
        APPCOMMAND_MEDIA_NEXTTRACK => b.agir(panneau::Action::Musique(musique::Ordre::Suivant)),
        APPCOMMAND_MEDIA_PREVIOUSTRACK => b.agir(panneau::Action::Musique(musique::Ordre::Precedent)),
        APPCOMMAND_MEDIA_PLAY_PAUSE => b.agir(panneau::Action::Musique(musique::Ordre::LecturePause)),
        _ => Err(Error::empty()),
    })
    // Les autres ouvrent un programme : fait une fois la barre rendue.
    .map(|r| if r.as_ref().is_err_and(|e| e.code().is_ok()) { raccourcis::du_clavier(commande & 0xfff) } else { r })
}
/// Quelques secondes après, les icônes qui manquent sont redemandées.
fn demander_encore() {
    OREILLES.with(|o| if let Ok(mut o) = o.try_borrow_mut() { o.demandes = 0 });
    unsafe { SetTimer(Some(chef()), T_ICONES, DEMANDES[0], None) };
}
/// Tout a pu bouger pendant que personne ne regardait.
fn se_reveiller() {
    OREILLES.with(|o| o.borrow_mut().reveils = 0);
    unsafe { SetTimer(Some(chef()), T_REVEIL, REVEILS[0], None) };
}
fn regarder_au_reveil() -> Option<Result<()>> {
    let n = OREILLES.with(|o| {
        let mut o = o.borrow_mut();
        o.reveils += 1;
        o.reveils
    });
    if let Some(ms) = REVEILS.get(n) {
        unsafe { SetTimer(Some(chef()), T_REVEIL, *ms, None) };
    }
    toutes(|b| {
        b.prise.oublier_les_refus();
        Ok(())
    });
    battre(true)
}
/// Rend la place, en attendant l'Explorateur `ms` au plus. Vrai si c'est fait.
fn rendre(b: &mut [Barre], ms: u64) -> bool {
    let fait = remplacer::rendre(ms);
    liberer_les_places(b) && fait
}
/// Faux si l'Explorateur n'a pas entendu : une bande vide resterait au bord de l'écran.
fn liberer_les_places(b: &mut [Barre]) -> bool {
    b.iter_mut().fold(true, |tout, b| remplacer::liberer(b.s.f, &mut b.prise) && tout)
}
/// La même chose sans figer la barre : si l'Explorateur est occupé, elle réessaie un peu plus tard.
/// `--remplacer` et `--rendre` demandent : 1, prendre la place ; 0, la rendre. La demande arrive parfois au milieu d'une prise de place :
/// oubliée, la barre et celle qui la commande se disputeraient l'Explorateur.
fn remplacer_ici(f: HWND, oui: usize) {
    if oui > 1 {
        return;
    }
    remplacer::redemander();
    let fait = avec(f, |b| {
        b.reglages.mettre(Champ::Remplacer, oui as i32);
        verifier("réglage", b.appliquer(true));
    });
    if fait.is_none() {
        ORDRE.store(oui, Ordering::Relaxed);
        unsafe { SetTimer(Some(f), T_ORDRE, 50, None) };
        return;
    }
    ORDRE.store(usize::MAX, Ordering::Relaxed);
    suivre_les_reglages();
}
fn rendre_bientot(b: &mut [Barre]) {
    if !rendre(b, 400) {
        unsafe { SetTimer(Some(chef()), T_RENDRE, 1000, None) };
    }
}
/// Ce qu'il restait à remettre : par cette barre, ou par une d'avant qui n'a pas pu.
fn finir_de_rendre() -> Option<Result<()>> {
    if remplacer::actif() {
        return accorder();
    }
    let libres = BARRES.with(|b| b.try_borrow_mut().is_ok_and(|mut b| liberer_les_places(&mut b)));
    if !libres || !secours::finir_le_travail(200) {
        unsafe { SetTimer(Some(chef()), T_RENDRE, 3000, None) };
    }
    montrer_l_inconnu();
    None
}
/// Après un réglage : les autres barres le suivent.
fn suivre_les_reglages() {
    let change = BARRES.with(|b| {
        let mut b = b.try_borrow_mut().ok()?;
        let n = b.iter().position(|b| b.change)?;
        b[n].change = false;
        let r = b[n].reglages.clone();
        for (_, b) in b.iter_mut().enumerate().filter(|x| x.0 != n) {
            b.reglages = r.pour(b.numero);
            verifier("réglage", b.appliquer(false));
        }
        Some(r)
    });
    if let Some(r) = change {
        demander_les_epingles(&r);
        verifier("réglage", accorder().unwrap_or(Ok(())));
        // Quelles fenêtres sur quelle barre : un réglage a pu changer ça aussi.
        verifier("fenêtres", fenetres().unwrap_or(Ok(())));
        prochaine_heure();
    }
}
fn demander_les_epingles(r: &reglages::Reglages) {
    if r.oui(Champ::Epingles) && r.epingles.is_none() {
        avec(chef(), |b| b.c.aide.demander(Demande::Epingles));
    }
}
/// Relit les fenêtres une seule fois, pour toutes les barres.
fn fenetres() -> Option<Result<()>> {
    evenements::relu();
    let _ = unsafe { KillTimer(Some(chef()), T_FENETRES) };
    remplacer::rester_devant();
    bureaux_ici::regarder();
    let r = BARRES.with(|b| {
        let mut b = b.try_borrow_mut().ok()?;
        Some((|| {
            for b in b.iter_mut() {
                b.ceder()?;
            }
            // Une liste ouverte finit chez nous, même si un jeu passe devant entre-temps.
            let ouverte = b.iter().any(|b| b.bascule.is_some());
            let jeu = b.iter().find(|b| b.jeu_devant()).map(|b| b.couverte);
            alttab::prendre(b[0].c.chef, b[0].veut_alt_tab() && (ouverte || jeu.is_none()));
            if let Some(j) = jeu {
                b.iter_mut().for_each(|b| b.arrivee_devant(j));
            }
            let devant = unsafe { GetForegroundWindow() };
            if fenetres::compte(devant) && !fenetres::a_nous(devant) {
                b[0].c.passee_devant(devant.0 as isize);
            }
            // Toujours retirée, elle n'a que faire des fenêtres ; si elle attend qu'une fenêtre s'écarte, si.
            if !ouverte && b.iter().all(|b| b.cachee || b.retiree && b.facon() == repli::TOUJOURS_CACHEE) {
                return Ok(());
            }
            bureaux_ici::tout_montrer(b[0].reglages.oui(Champ::ToutBureau));
            let p = b[0].c.programmes();
            b.iter_mut().try_for_each(|b| b.regarder(p.clone()))
        })())
    });
    ecouter_la_fenetre_de_devant();
    // Windows lève le bureau un instant après l'avoir annoncé.
    if fenetres::est_le_bureau(unsafe { GetForegroundWindow() }) && !toutes_cachees() {
        unsafe { SetTimer(Some(chef()), T_BUREAU, 450, None) };
    }
    r
}
/// Seulement remettre devant ce que le bureau a recouvert.
fn revenir_du_bureau() -> Option<Result<()>> {
    toutes(|b| b.ceder())
}
fn toutes_cachees() -> bool {
    BARRES.with(|b| b.try_borrow().is_ok_and(|b| !b.is_empty() && b.iter().all(|b| b.dort())))
}
/// Les déplacements de la fenêtre de devant intéressent la barre, sauf ceux d'un jeu en plein écran : le curseur qui bouge la réveillerait sans cesse.
fn ecouter_la_fenetre_de_devant() {
    let devant = unsafe { GetForegroundWindow() };
    let jeu = BARRES.with(|b| b.try_borrow().is_ok_and(|b| b.iter().any(|b| b.couverte_par(devant))));
    OREILLES.with(|o| {
        if let Some(c) = &mut o.borrow_mut().crochets {
            c.suivre(if jeu { HWND::default() } else { devant });
        }
    });
    unsafe {
        if jeu {
            // Un jeu qui repasse en fenêtre ne prévient alors plus : un coup d'œil toutes les cinq secondes.
            SetTimer(Some(chef()), T_COUVERTES, 5000, None);
        } else {
            let _ = KillTimer(Some(chef()), T_COUVERTES);
        }
    }
    if !toutes_cachees() {
        demander_les_vieilles_epingles();
    }
}
/// Se réveiller à la prochaine minute, pas avant.
fn prochaine_heure() {
    let secondes = BARRES.with(|b| b.try_borrow().is_ok_and(|b| b.iter().any(|b| b.reglages.oui(Champ::Secondes) && b.reglages.pose(Genre::Heure).montre && !b.dort())));
    let h = unsafe { GetLocalTime() };
    let reste = 1000 - h.wMilliseconds as u32 + if secondes { 0 } else { (59 - (h.wSecond as u32).min(59)) * 1000 };
    unsafe { SetTimer(Some(chef()), T_HEURE, reste + 15, None) };
}
/// L'heure a changé. Chaque minute, tout est aussi relu : le filet, si Windows a oublié de prévenir.
fn battre(tout: bool) -> Option<Result<()>> {
    let tout = tout || OREILLES.with(|o| o.borrow().battue.is_none_or(|b| b.elapsed() > Duration::from_secs(50)));
    let r = if tout {
        OREILLES.with(|o| o.borrow_mut().battue = Some(Instant::now()));
        let perdue = avec(chef(), |b| {
            // Une recherche fermée depuis un moment ne garde pas sa liste de fichiers.
            b.c.suivi_avis.relire();
            b.c.gfx.recover()
        })
        .unwrap_or(false);
        oublier_la_recherche();
        memoire::suivre();
        environnement::suivre();
        // Une journée de petits dessins (l'heure, la musique, les icônes) laisse des restes que rien d'autre ne rendrait.
        if OREILLES.with(|o| o.borrow().range.is_none_or(|r| r.elapsed() > Duration::from_secs(230))) {
            unsafe { SetTimer(Some(chef()), T_MENAGE, 1500, None) };
        }
        if remplacer::actif() {
            if interface::tenue() {
                bords::verifier();
                plateau::reperer();
            }
            plateau::verifier(false);
            plateau::redemander_les_manquantes(false);
        }
        fait_ou_note("barre de Windows", accorder());
        toutes(|b| {
            b.verifier_ecran()?;
            b.tenir_la_place();
            b.battre(perdue)
        })
        .and_then(|r| r.err().map(Err))
        .or_else(fenetres)
    } else {
        toutes(|b| if b.dort() { Ok(()) } else { b.refaire(true) })
    };
    prochaine_heure();
    r
}
fn oublier_la_recherche() {
    let vieille = BARRES.with(|b| {
        let Ok(mut b) = b.try_borrow_mut() else { return false };
        let vieille = b.iter().filter_map(|b| b.recherche.fermee).max().is_some_and(|t| t.elapsed() > Duration::from_secs(90)) && !b.iter().any(|b| b.recherche.p.ouverte);
        if vieille {
            b.iter_mut().for_each(|b| b.recherche.fermee = None);
        }
        vieille
    });
    if vieille {
        avec(chef(), |b| {
            b.c.index.borrow_mut().alleger();
            b.c.oublier_images();
        });
        // Ce qui vient d'être lâché est rendu à Windows un peu après.
        unsafe { SetTimer(Some(chef()), T_MENAGE, 1500, None) };
    }
}
/// Lire un fond d'écran ou des icônes demande un instant beaucoup de mémoire, que le programme garderait pour rien.
fn menage() {
    OREILLES.with(|o| o.borrow_mut().range = Some(Instant::now()));
    toutes(|b| {
        b.iles.iter_mut().for_each(|i| i.bord.oublier_les_calculs());
        Ok(())
    });
    avec(chef(), |b| if !b.recherche.p.ouverte && b.panneau.ouvert.is_none() { b.gfx.trim() });
    // La version de cette demande, puis ses options : aucune.
    let quoi = [1u32, 0];
    let _ = unsafe { HeapSetInformation(None, HeapOptimizeResources, Some(&quoi as *const _ as _), size_of_val(&quoi)) };
}
/// L'aide a répondu.
fn recevoir_aide() -> Option<Result<()>> {
    let mut a = avec(chef(), |b| b.c.recevoir())?;
    if let Some((e, nom, ou)) = a.fichier.take() {
        // Sur la barre qui montre les dispositions, sinon sur la première.
        fait_ou_note("dispositions", BARRES.with(|b| {
            let mut b = b.try_borrow_mut().ok()?;
            let n = b.iter().position(|b| b.panneau.ouvert == Some(Detail::Reglages)).unwrap_or(0);
            Some(b[n].fichier_choisi(e, &nom, &ou))
        }));
    }
    toutes(|b| {
        if a.epingles {
            b.relire_epingles();
            b.appliquer_entrees()?;
        }
        if !a.icones.is_empty() {
            b.icones_pretes(&a.icones)?;
            notifications::icones_arrivees();
            b.peindre_bascule()?;
            if b.panneau.ouvert == Some(Detail::Son) {
                b.repeindre_panneau()?;
            }
        }
        if a.applications {
            b.index_pret()?;
        }
        if a.images {
            b.images_pretes()?;
        }
        Ok(())
    })
}
fn fait_ou_note(quoi: &str, r: Option<Result<()>>) {
    verifier(quoi, r.unwrap_or(Ok(())));
}
/// Lire les programmes épinglés ouvre l'aide : seulement quand leur dossier a changé, et que la barre se voit.
fn demander_les_vieilles_epingles() {
    if OREILLES.with(|o| std::mem::take(&mut o.borrow_mut().epingles_vieilles)) {
        if let Some(r) = avec(chef(), |b| b.reglages.clone()) {
            demander_les_epingles(&r);
        }
    }
}
/// Des fichiers d'Opti Monor ou de TrayCompact ont changé.
fn relire_les_fichiers() -> Option<Result<()>> {
    OREILLES.with(|o| {
        let mut o = o.borrow_mut();
        let v = std::mem::take(&mut o.en_attente);
        if let Some(d) = &mut o.dossiers {
            v.iter().for_each(|n| d.encore(*n));
            o.epingles_vieilles |= v.iter().any(|n| d.est(*n, EPINGLES));
        }
    });
    if toutes_cachees() {
        return None; // tout sera relu au retour
    }
    demander_les_vieilles_epingles();
    toutes(|b| b.battre(false))
}
/// Là où Windows range les raccourcis épinglés à sa barre.
const EPINGLES: &str = "Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar";
/// Les dossiers à suivre : le mode, les batteries, les tailles de TrayCompact, les programmes épinglés.
fn dossiers(c: &Commun) -> Vec<PathBuf> {
    let de = |v: &str, suite: &str| std::env::var_os(v).map(|d| PathBuf::from(d).join(suite));
    let mut v: Vec<PathBuf> = c.opti.iter().flat_map(|d| [d.clone(), d.join("Application\\Donnees")]).collect();
    v.extend(de("LOCALAPPDATA", "Programs\\TrayCompact"));
    v.extend(de("APPDATA", EPINGLES));
    v
}

const C_PERSONNALISER: usize = 1;
const C_TACHES: usize = 2;
const C_RETIRER: usize = 20;
/// Au-dessus des lettres de A à Z.
const C_EJECTER: usize = 40;
const C_TAILLE: usize = 21;
const C_FERMER: usize = 3;
const C_NOUVELLE: usize = 4;
const C_EPINGLER: usize = 5;
const C_FERMER_FENETRES: usize = 6;
const C_RENDRE: usize = 7;
const C_CLOCHE: usize = 8;
const C_LARGE: usize = 9;

/// Le menu du clic droit. La barre n'est pas empruntée pendant qu'il est ouvert : il fait tourner sa propre boucle.
fn menu(ici: HWND) -> Result<()> {
    let (mut element, mut cloche, mut vise) = (None, false, None);
    let Some((f, programme)) = avec(ici, |b| {
        let p = match b.vise {
            Some(Cible::Programme(n)) => b.entrees.get(n).cloned().map(|e| {
                let nom = b.nom_de(&e);
                let epingle = b.epingles.iter().any(|x| x.cle.eq_ignore_ascii_case(&e.cle) || (!x.chemin.is_empty() && x.chemin.eq_ignore_ascii_case(&e.chemin)));
                (n, e, nom, epingle)
            }),
            _ => None,
        };
        let _ = b.fermer_apercu();
        cloche = b.reglages.oui(Champ::Cloche);
        element = b.sous_la_souris().map(|g| (g, b.reglages.taille()));
        vise = b.vise;
        (b.s.saisie, p)
    }) else {
        return Ok(());
    };
    let bureaux = bureaux_menu::pour(vise, programme.as_ref().map_or(&[], |p| &p.1.fenetres));
    unsafe {
        let m = CreatePopupMenu()?;
        if let Some((_, e, nom, epingle)) = &programme {
            AppendMenuW(m, MF_STRING, C_NOUVELLE, &HSTRING::from(nom.replace('&', "&&")))?;
            AppendMenuW(m, MF_STRING, C_EPINGLER, &HSTRING::from(if *epingle { t("Désépingler de la barre") } else { t("Épingler à la barre") }))?;
            match e.fenetres.len() {
                0 => {}
                1 => AppendMenuW(m, MF_STRING, C_FERMER_FENETRES, &HSTRING::from(t("Fermer la fenêtre")))?,
                _ => AppendMenuW(m, MF_STRING, C_FERMER_FENETRES, &HSTRING::from(t("Fermer toutes les fenêtres")))?,
            }
            AppendMenuW(m, MF_SEPARATOR, 0, None)?;
        }
        bureaux.ajouter(m)?;
        if let Some((g, taille)) = element {
            if g == Genre::Heure {
                AppendMenuW(m, if cloche { MF_CHECKED } else { MF_STRING }, C_CLOCHE, &HSTRING::from(t("Cloche à côté de l'heure")))?;
            }
            AppendMenuW(m, MF_STRING, C_RETIRER, &HSTRING::from(tf("Retirer « %1 »", &[t(g.nom())])))?;
            AppendMenuW(m, MF_STRING, C_PERSONNALISER, &HSTRING::from(t("Déplacer…")))?;
            let s = CreatePopupMenu()?;
            for (n, (nom, _)) in reglages::TAILLES.iter().enumerate() {
                AppendMenuW(s, if taille == Some(n) { MF_CHECKED } else { MF_STRING }, C_TAILLE + n, &HSTRING::from(t(nom)))?;
            }
            AppendMenuW(m, MF_POPUP, s.0 as usize, &HSTRING::from(t("Taille")))?;
            AppendMenuW(m, MF_SEPARATOR, 0, None)?;
        }
        AppendMenuW(m, MF_STRING, C_PERSONNALISER, &HSTRING::from(t("Modifier la barre…")))?;
        AppendMenuW(m, MF_STRING, C_TACHES, &HSTRING::from(t("Gestionnaire des tâches")))?;
        AppendMenuW(m, MF_SEPARATOR, 0, None)?;
        if remplacer::actif() {
            AppendMenuW(m, MF_STRING, C_RENDRE, &HSTRING::from(t("Rendre la barre de Windows")))?;
        }
        AppendMenuW(m, MF_STRING, C_FERMER, &HSTRING::from(t("Fermer la barre")))?;
        let mut p = POINT::default();
        GetCursorPos(&mut p)?;
        let avant = GetForegroundWindow();
        let _ = SetForegroundWindow(f); // sans quoi le menu ne se fermerait pas au clic ailleurs
        avec(ici, |b| b.menu = true);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN, p.x, p.y, None, f, None).0 as usize;
        DestroyMenu(m)?;
        avec(ici, |b| b.menu = false);
        if GetForegroundWindow() == f {
            let _ = SetForegroundWindow(avant);
        }
        if c == C_FERMER {
            return DestroyWindow(chef());
        }
        avec(ici, |b| {
            b.compter(T_SOURIS_VIDE, 60);
            match (c, &programme) {
                (c, _) if bureaux.faire(c) => Ok(()),
                (C_PERSONNALISER, _) if b.panneau.ouvert == Some(Detail::Reglages) => Ok(()),
                (C_PERSONNALISER, _) => b.agir(panneau::Action::Personnaliser),
                (C_RETIRER, _) => element.map_or(Ok(()), |(g, _)| b.agir(panneau::Action::Montrer(g))),
                (c, _) if (C_TAILLE..C_TAILLE + reglages::TAILLES.len()).contains(&c) => b.agir(panneau::Action::Taille(c - C_TAILLE)),
                (C_CLOCHE, _) => b.agir(panneau::Action::Regler(Champ::Cloche, !cloche as i32)),
                (C_RENDRE, _) => b.agir(panneau::Action::Regler(Champ::Remplacer, 0)),
                (C_TACHES, _) => {
                    b.ouvrir_programme(dossier::GESTIONNAIRE);
                    Ok(())
                }
                (C_NOUVELLE, Some((_, e, ..))) => {
                    b.ouvrir_programme(&e.nouvelle_fenetre());
                    Ok(())
                }
                (C_EPINGLER, Some((n, ..))) => b.epingler(*n),
                (C_FERMER_FENETRES, Some((_, e, ..))) => {
                    e.fenetres.iter().for_each(|f| b.fermer_fenetre(*f));
                    Ok(())
                }
                _ => Ok(()),
            }
        })
        .unwrap_or(Ok(()))
    }
}

fn menu_du_reste(ici: HWND, n: usize) -> Result<()> {
    avec(ici, |b| b.vise = Some(Cible::Programme(n)));
    let r = menu(ici);
    avec(ici, |b| b.vise = None);
    r
}

/// Le clic droit sur une tuile de la pilule ouverte.
fn menu_tuile(ici: HWND, w: widgets::Widget) -> Result<()> {
    let Some((f, large)) = avec(ici, |b| {
        b.menu = true;
        (b.s.saisie, b.reglages.pilule.ouverte.iter().any(|x| x.0 == w && x.1))
    }) else {
        return Ok(());
    };
    unsafe {
        let m = CreatePopupMenu()?;
        AppendMenuW(m, MF_STRING, C_RETIRER, &HSTRING::from(tf("Retirer « %1 »", &[t(w.nom())])))?;
        AppendMenuW(m, if large { MF_CHECKED } else { MF_STRING }, C_LARGE, &HSTRING::from(t("Tuile large")))?;
        AppendMenuW(m, MF_SEPARATOR, 0, None)?;
        AppendMenuW(m, MF_STRING, C_PERSONNALISER, &HSTRING::from(t("Modifier la pilule…")))?;
        let mut p = POINT::default();
        GetCursorPos(&mut p)?;
        let avant = GetForegroundWindow();
        let _ = SetForegroundWindow(f);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, None, f, None).0 as usize;
        DestroyMenu(m)?;
        if GetForegroundWindow() == f {
            let _ = SetForegroundWindow(avant);
        }
        avec(ici, |b| {
            b.menu = false;
            b.quitter_pilule();
            match c {
                C_RETIRER => b.agir(panneau::Action::Tenir(true, w)),
                C_LARGE => b.agir(panneau::Action::Elargir(w)),
                C_PERSONNALISER => b.agir(panneau::Action::ModifierPilule),
                _ => Ok(()),
            }
        })
        .unwrap_or(Ok(()))
    }
}
/// « Photos (E:) ».
pub fn dire_cle(c: &(char, String)) -> String {
    if c.1.is_empty() { format!("{}:", c.0) } else { format!("{} ({}:)", c.1, c.0) }
}
/// Les clés USB, ou les claviers : quelques lignes, puis on repart.
fn petit_menu(ici: HWND, langue: bool, devant: isize) -> Result<()> {
    let Some((f, cles, place)) = avec(ici, |b| (b.s.saisie, b.etats.cles.clone(), b.place_de(if langue { Cible::Langue } else { Cible::Cles }))) else { return Ok(()) };
    let claviers = materiel::claviers();
    let noms: Vec<String> = if langue { claviers.iter().map(|c| materiel::en_entier(*c)).collect() } else { cles.iter().map(|c| tf("Ouvrir %1", &[&dire_cle(c)])).collect() };
    unsafe {
        let m = CreatePopupMenu()?;
        let choisi = langue.then(|| materiel::clavier_de(devant));
        for (n, nom) in noms.iter().enumerate() {
            AppendMenuW(m, if claviers.get(n).copied() == choisi && langue { MF_CHECKED } else { MF_STRING }, n + 1, &HSTRING::from(nom.replace('&', "&&")))?;
        }
        if !langue {
            AppendMenuW(m, MF_SEPARATOR, 0, None)?;
            for (n, c) in cles.iter().enumerate() {
                AppendMenuW(m, MF_STRING, C_EJECTER + n, &HSTRING::from(tf("Retirer %1", &[&dire_cle(c)]).replace('&', "&&")))?;
            }
        }
        let avant = GetForegroundWindow();
        let _ = SetForegroundWindow(f);
        avec(ici, |b| b.menu = true);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_CENTERALIGN, place.cx() as i32, place.y as i32 - 6, None, f, None).0 as usize;
        DestroyMenu(m)?;
        avec(ici, |b| b.menu = false);
        if GetForegroundWindow() == f {
            let _ = SetForegroundWindow(avant);
        }
        avec(ici, |b| {
            b.compter(T_SOURIS_VIDE, 60);
            match c {
                0 => {}
                n if (C_EJECTER..C_EJECTER + 26).contains(&n) && !langue => {
                    if let Some(k) = cles.get(n - C_EJECTER) {
                        ejection::retirer(k.0, dire_cle(k));
                    }
                }
                n if langue => {
                    if let Some(k) = claviers.get(n - 1) {
                        materiel::changer_de_clavier(devant, *k);
                    }
                }
                n => {
                    if let Some(k) = cles.get(n - 1) {
                        b.ouvrir_programme(&format!("{}:\\", k.0));
                    }
                }
            }
        });
    }
    Ok(())
}

/// Un élément suit la souris.
fn tirer() -> Option<Result<()>> {
    BARRES.with(|b| modifier::tirer(&mut b.try_borrow_mut().ok()?))
}
/// La souris l'a lâché. `clic` : sans avoir bougé, c'était un clic.
fn lacher(clic: bool) -> Option<Result<()>> {
    BARRES.with(|b| {
        let mut b = b.try_borrow_mut().ok()?;
        let (de, genre, du_panneau, parti) = modifier::lacher(&mut b)?;
        Some((|| {
            if parti {
                let n = b.len();
                b[0].reglages.accueillir(n);
                return b.iter_mut().try_for_each(|b| {
                    b.lire_avis()?;
                    b.bouger()?;
                    b.replacer_panneau()
                });
            }
            let b = b.iter_mut().find(|b| b.numero == de).filter(|_| clic);
            b.map_or(Ok(()), |b| if du_panneau { b.agir(panneau::Action::Montrer(genre)) } else { b.regler_element(genre) })
        })())
    })
}

/// Un clic en dehors de la barre et de ses panneaux les ferme.
fn clic_ailleurs(b: &mut Barre) -> Result<()> {
    let ouvert = b.panneau.ouvert.is_some();
    if !ouvert {
        b.arreter(T_AILLEURS);
        return Ok(());
    }
    if b.c.tire.borrow().is_some() {
        return Ok(());
    }
    let appuye = [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
    let f = unsafe { WindowFromPoint(b.pointeur()) };
    // Pendant qu'on modifie, un clic sur la barre d'un autre écran compte aussi.
    let a_nous = b.modifiable() && unsafe { GetWindowThreadProcessId(f, None) == GetCurrentThreadId() };
    // Windows nous cache le bouton de la souris au-dessus d'un programme administrateur : il vient alors devant, sous la souris.
    let devant = unsafe { GetForegroundWindow() }.0 as isize;
    let passe = std::mem::replace(&mut b.panneau.devant, devant);
    let venu = passe != 0 && devant != passe && devant == unsafe { GetAncestor(f, GA_ROOT) }.0 as isize;
    if (appuye || venu) && !a_nous && ou(b, f).is_none() {
        return b.fermer_panneau();
    }
    Ok(())
}

/// Pendant ce temps, la barre n'a répondu à personne : de quoi retrouver pourquoi.
pub fn trop_long(debut: std::time::Instant, quoi: impl FnOnce() -> String) {
    let t = debut.elapsed().as_millis();
    if t > 1500 {
        noter(&format!("la barre n'a pas répondu pendant {t} ms : {} ; {}", quoi(), etapes()));
    }
}
/// Les quatre étapes les plus longues de ce message.
pub fn etapes() -> String {
    etape("");
    let mut v = ETAPES.with(|e| e.borrow().1.clone());
    v.sort_by_key(|e| std::cmp::Reverse(e.1));
    v.iter().take(4).map(|(nom, us, n)| format!("{nom} {} ms en {n} fois", us / 1000)).collect::<Vec<_>>().join(", ")
}
/// Une étape, le temps qu'elle a pris en microsecondes, et combien de fois.
type Etape = (&'static str, u64, u32);
thread_local! {
    static PROFONDEUR: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Ce que la barre fait et depuis quand, puis ce qu'ont pris les étapes de ce message.
    static ETAPES: std::cell::RefCell<((&'static str, Option<std::time::Instant>), Vec<Etape>)> = const { std::cell::RefCell::new((("", None), vec![])) };
}
/// Note l'étape qui commence : ça ne coûte presque rien, et un blocage dit alors où il était.
pub fn etape(nom: &'static str) {
    ETAPES.with(|e| {
        let e = &mut *e.borrow_mut();
        let la = std::time::Instant::now();
        if let (avant, Some(d)) = e.0 {
            let us = (la - d).as_micros() as u64;
            match e.1.iter_mut().find(|x| x.0 == avant) {
                Some(x) => (x.1, x.2) = (x.1 + us, x.2 + 1),
                None => e.1.push((avant, us, 1)),
            }
        }
        e.0 = (nom, Some(la));
    });
}
extern "system" fn fenetre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(r) = notifications::message(f, m, w, l) {
        return r;
    }
    let debut = std::time::Instant::now();
    // Un message reçu au milieu d'un autre ne remet pas le compte à zéro.
    let dehors = PROFONDEUR.replace(PROFONDEUR.get() + 1) == 0;
    if dehors {
        ETAPES.with(|e| {
            let e = &mut *e.borrow_mut();
            e.0 = ("message", Some(debut));
            e.1.clear();
        });
    }
    let r = traiter(f, m, w, l);
    suivre_les_reglages();
    // Un menu ouvert par un clic attend la personne ; une minuterie, jamais.
    PROFONDEUR.set(PROFONDEUR.get() - 1);
    if m == WM_TIMER && dehors {
        trop_long(debut, || format!("minuterie {}", w.0));
    }
    notifications::suivre();
    r
}
fn traiter(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let fait = |quoi: &str, r: Option<Result<()>>| {
        if let Some(r) = r {
            verifier(quoi, r);
        }
        LRESULT(0)
    };
    let ici = avec(f, |b| ou(b, f)).flatten();
    let barre = ici == Some(Ou::Barre);
    let premier = f == chef();
    if m == VIE.load(Ordering::Relaxed) && m != 0 {
        let quoi = w.0 as u32;
        const COMMANDE_DU_CLAVIER: u32 = 12;
        if quoi == COMMANDE_DU_CLAVIER {
            return if interface::tenue() { fait("touche", touche_du_clavier(l.0 as u32 >> 16)) } else { LRESULT(0) };
        }
        // Windows + Espace, vu sur Windows 11 : 4 en plus avec Maj.
        const CHANGER_DE_LANGUE: u32 = 0x38;
        if quoi == CHANGER_DE_LANGUE {
            if premier && interface::tenue() {
                raccourcis::langue(l.0 & 4 != 0);
            }
            return LRESULT(0);
        }
        if premier {
            taches::suivre(quoi, l.0);
        }
        toutes(|b| b.nouvelle_de_windows(quoi, l.0));
        // Le clavier a changé de langue, ou la fenêtre devant a la sienne.
        const LANGUE: u32 = 8;
        if quoi == LANGUE {
            return fait("langue", toutes(|b| b.refaire_la_langue()));
        }
        if DEVANT.contains(&quoi) {
            fait("fenêtres", fenetres());
            return fait("langue", toutes(|b| b.refaire_la_langue()));
        }
        if quoi != FLASH {
            bientot(40);
            // Un programme ouvert ou fermé : ses icônes près de l'heure ont pu changer.
            if matches!(quoi, 1 | 2) && !remplacer::actif() {
                unsafe { SetTimer(Some(chef()), T_AVIS, 1500, None) };
            }
        }
        return LRESULT(0);
    }
    if m == NEE.load(Ordering::Relaxed) && m != 0 && premier {
        // L'Explorateur vient de refaire sa barre.
        if remplacer::actif() {
            fait("barre de Windows", accorder());
            OREILLES.with(|o| o.borrow_mut().regards = 0);
            unsafe { SetTimer(Some(f), T_NEES, REGARDS[0], None) };
            demander_encore();
        }
        unsafe { SetTimer(Some(f), T_AVIS, 1500, None) };
        return LRESULT(0);
    }
    match m {
        // Pour essayer le secours : la barre se fige vraiment.
        #[cfg(feature = "scenario")]
        m if m == WM_APP + 99 => loop {
            std::thread::sleep(Duration::from_secs(60));
        },
        WM_MOUSEACTIVATE => return LRESULT(if ici == Some(Ou::Recherche) { MA_ACTIVATE } else { MA_NOACTIVATE } as isize),
        WM_SETCURSOR => {
            let quoi = avec(f, |b| modifier::curseur(b, barre)).unwrap_or(IDC_ARROW);
            let _ = unsafe { LoadCursorW(None, quoi).map(|c| SetCursor(Some(c))) };
            return LRESULT(1);
        }
        WM_TIMER if w.0 == T_FIN => {
            let _ = unsafe { DestroyWindow(f) };
            return LRESULT(0);
        }
        WM_TIMER if matches!(w.0, T_FENETRES | T_HEURE | T_ECRANS | T_FICHIERS | T_AVIS | T_MENAGE | T_RENDRE | T_NEES | T_COUVERTES | T_REVEIL | T_PLACE | T_ICONES | T_BUREAU | T_INTERFACE | T_DIRE | T_ALLUMES | T_ANNULE | T_ORDRE | T_GARDE) => {
            let _ = unsafe { KillTimer(Some(f), w.0) };
            return match w.0 {
                T_FENETRES | T_COUVERTES => fait("fenêtres", fenetres()),
                T_BUREAU => fait("bureau", revenir_du_bureau()),
                T_DIRE => {
                    avec(f, |b| {
                        b.panneau.onglet = panneau::ECRANS;
                        if b.panneau.ouvert == Some(Detail::Reglages) { b.replacer_panneau() } else { b.ouvrir(Detail::Reglages) }
                    });
                    LRESULT(0)
                }
                T_INTERFACE => fait("interface", suivre_l_interface()),
                T_REVEIL => fait("réveil", regarder_au_reveil()),
                T_ALLUMES => {
                    let eteints = ETEINTS.load(Ordering::Relaxed);
                    match avec(f, |b| {
                        let avant = b.c.eteint.get();
                        b.c.eteindre(eteints);
                        avant
                    }) {
                        Some(avant) if avant && !eteints => se_reveiller(),
                        Some(_) => {}
                        // Occupée à cet instant : sans ce nouvel essai, plus rien ne serait mesuré après le retour des écrans.
                        None => unsafe {
                            SetTimer(Some(f), T_ALLUMES, 50, None);
                        },
                    }
                    LRESULT(0)
                }
                T_PLACE => fait("place", toutes(|b| {
                    b.verifier_ecran()?;
                    b.tenir_la_place();
                    Ok(())
                })),
                T_ICONES => {
                    if remplacer::actif() {
                        plateau::redemander_les_manquantes(true);
                        let n = OREILLES.with(|o| {
                            let mut o = o.borrow_mut();
                            o.demandes += 1;
                            o.demandes
                        });
                        if let Some(ms) = DEMANDES.get(n) {
                            unsafe { SetTimer(Some(f), T_ICONES, *ms, None) };
                        } else {
                            plateau::comparer();
                        }
                    }
                    LRESULT(0)
                }
                T_RENDRE => fait("barre de Windows", finir_de_rendre()),
                T_GARDE => fait("secours", accorder()),
                T_ORDRE => {
                    remplacer_ici(f, ORDRE.swap(usize::MAX, Ordering::Relaxed));
                    LRESULT(0)
                }
                T_ANNULE => {
                    if unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 {
                        unsafe { SetTimer(Some(f), T_ANNULE, ANNULE, None) };
                        return LRESULT(0);
                    }
                    noter("la session devait se fermer, et elle continue : la barre reprend");
                    FINIE.store(false, Ordering::Relaxed);
                    fait("reprise", accorder())
                }
                T_NEES => {
                    let n = OREILLES.with(|o| {
                        let mut o = o.borrow_mut();
                        o.regards += 1;
                        o.regards
                    });
                    if let Some(ms) = REGARDS.get(n).filter(|_| remplacer::actif()) {
                        unsafe { SetTimer(Some(f), T_NEES, *ms, None) };
                    }
                    if remplacer::actif() { fait("barre de Windows", accorder()) } else { LRESULT(0) }
                }
                T_HEURE => fait("heure", battre(false)),
                T_FICHIERS => fait("fichiers", relire_les_fichiers()),
                T_MENAGE => {
                    menage();
                    LRESULT(0)
                }
                T_AVIS => fait("icônes près de l'heure", avec(f, |b| {
                    b.suivi_avis.relire();
                    Ok(())
                })),
                _ => {
                    fait("écrans", accorder());
                    unsafe { SetTimer(Some(f), T_PLACE, 2000, None) };
                    let changes = ECRANS_CHANGES.swap(false, Ordering::Relaxed);
                    fait("écrans", toutes(|b| {
                        if changes {
                            b.prise.oublier_les_refus();
                        }
                        b.relire();
                        b.installer()?;
                        b.replacer_panneau()
                    }));
                    fait("fenêtres", fenetres())
                }
            };
        }
        #[cfg(feature = "scenario")]
        WM_TIMER if w.0 == scenario::DUREE => return fait("scénario", BARRES.with(|b| b.try_borrow_mut().ok().map(|mut b| scenario::duree(&mut b)))),
        #[cfg(feature = "scenario")]
        WM_TIMER if w.0 == scenario::LENTE => return fait("scénario", BARRES.with(|b| b.try_borrow_mut().ok().map(|mut b| scenario::duree_lente(&mut b)))),
        #[cfg(feature = "scenario")]
        WM_TIMER if w.0 == scenario::REMPLACE => return fait("scénario", BARRES.with(|b| b.try_borrow_mut().ok().map(|mut b| scenario::remplace(&mut b)))),
        WM_TIMER => {
            return fait(
                "minuterie",
                avec(f, |b| match w.0 {
                    T_SOURIS_VIDE => b.verifier_souris(),
                    T_VERRE => b.eclairer(),
                    T_APERCU => b.apercevoir(),
                    T_FERMER => b.fermer_apercu(),
                    T_GRANDEUR => b.agrandir(),
                    T_PILULE => b.refermer_pilule(),
                    T_BASCULE => b.guetter_alt(),
                    T_JEU => b.regarder_le_jeu(),
                    T_CONFIRMER => b.confirmer_devant(),
                    T_FINIR => b.finir(),
                    T_VOLUME => b.oublier_volume(),
                    T_REGLAGE => {
                        b.essayer_la_reglette()
                    }
                    T_CONFIRME => b.oublier_confirmation(),
                    T_AILLEURS => clic_ailleurs(b),
                    T_RETRAIT => b.se_retirer(),
                    T_GUET => b.guetter(),
                    T_DEPOT => b.devant_pour_deposer(),
                    T_PARTIE => {
                        b.partie();
                        Ok(())
                    }
                    #[cfg(feature = "scenario")]
                    scenario::MINUTERIE => scenario::etape(b),
                    #[cfg(feature = "scenario")]
                    scenario::PHOTOS => scenario::poser(b),
                    #[cfg(feature = "scenario")]
                    scenario::EXPOSER => scenario::exposer(b),
                    #[cfg(feature = "scenario")]
                    scenario::ALLURES => scenario::allures(b),
                    #[cfg(feature = "scenario")]
                    scenario::DISPOSITIONS => scenario::dispositions(b),
                    #[cfg(feature = "scenario")]
                    scenario::LARGEURS => scenario::largeurs(b),
                    #[cfg(feature = "scenario")]
                    scenario::REPLI => scenario::replier(b),
                    #[cfg(feature = "scenario")]
                    scenario::MEMOIRE => scenario::memoire(b),
                    #[cfg(feature = "scenario")]
                    scenario::CARTES => scenario::cartes(b),
                    #[cfg(feature = "scenario")]
                    scenario::GLISSER => scenario::glisser(b),
                    _ => Ok(()),
                }),
            )
        }
        M_MESURES => return fait("mesures", toutes(|b| if b.dort() { Ok(()) } else { b.refaire(true) })),
        M_PAPIER => return fait("fond d'écran", avec(f, |b| {
            // L'image entière vient d'être lue et rétrécie : sa place est rendue un peu après.
            unsafe { SetTimer(Some(chef()), T_MENAGE, 3000, None) };
            if b.decor.recevoir() { b.tapisser() } else { Ok(()) }
        })),
        M_MUSIQUE => return fait("musique", toutes(|b| b.lire_musique())),
        M_ETATS => {
            return fait("son et réseau", toutes(|b| {
                b.etats = b.c.etats.la();
                b.joindre_pile();
                if b.dort() {
                    return Ok(());
                }
                b.refaire(true)?;
                b.revoir_les_doubles()
            }))
        }
        M_MENU => {
            verifier("menu", if w.0 == bureaux_menu::DEMANDE { bureaux_menu::ouvrir(f) } else if w.0 < 2 { petit_menu(f, w.0 == 1, l.0) } else if w.0 >= DU_RESTE { menu_du_reste(f, w.0 - DU_RESTE) } else { widgets::Widget::TOUS.get(w.0 - 2).map_or(Ok(()), |w| menu_tuile(f, *w)) });
            return LRESULT(0);
        }
        // Une clé USB arrive ou s'en va.
        WM_DEVICECHANGE if premier && matches!(w.0, 0x8000 | 0x8004) => {
            avec(f, |b| b.c.etats.cles());
            return LRESULT(1);
        }
        M_TACHES => {
            let v = taches::relever();
            return fait("avancement", toutes(|b| b.nouvelles_taches(&v)));
        }
        M_SON => return fait("son", avec(f, |b| b.lire_son())),
        M_AVIS => {
            if toutes_cachees() {
                return LRESULT(0); // relues au retour, d'un coup
            }
            let v = avec(f, |b| b.c.avis()).unwrap_or_default();
            return fait("icônes près de l'heure", toutes(|b| b.ranger_avis(&v)));
        }
        M_INDEX => return fait("recherche", toutes(|b| b.index_pret())),
        M_AIDE => return fait("icônes", recevoir_aide()),
        M_FICHIERS => {
            OREILLES.with(|o| {
                let mut o = o.borrow_mut();
                if w.0 == evenements::REGISTRE {
                    if let Some(r) = &mut o.registre {
                        r.encore(f, M_FICHIERS);
                    }
                    unsafe { SetTimer(Some(f), T_AVIS, 1500, None) };
                    if remplacer::actif() {
                        plateau::verifier(true);
                    }
                } else {
                    o.en_attente.push(w.0);
                    unsafe { SetTimer(Some(f), T_FICHIERS, 200, None) };
                }
            });
            return LRESULT(0);
        }
        M_PLACE => {
            // Une autre barre s'est posée ou retirée au même bord : la place est à revoir, une fois tout rangé.
            const PLACES_CHANGEES: usize = 1;
            if w.0 == PLACES_CHANGEES {
                unsafe { SetTimer(Some(chef()), T_ECRANS, 300, None) };
            }
            return LRESULT(0);
        }
        M_SECOURS if w.0 != 0 => {
            toutes(|b| {
                let pris = w.0 == secours::RACCOURCI_PRIS;
                if std::mem::replace(&mut b.panneau.raccourci_pris, pris) != pris { b.replacer_panneau() } else { Ok(()) }
            });
            return LRESULT(0);
        }
        M_SECOURS => return fait("secours", accorder()),
        M_DEPART => return fait("ouverture de Windows", toutes(|b| b.replacer_panneau())),
        M_BUREAU if premier => {
            if w.0 == bureau::PLUS_D_HOTE {
                magasin::mort();
                return LRESULT(0);
            }
            if interface::le_bureau_dit(w.0, l.0) {
                noter(if magasin::reprise() { "notre bureau a repris sa place" } else if ancien::la() { "l'Explorateur a laissé sa place, mais son programme tourne encore" } else { "l'Explorateur a laissé sa place : sa mémoire est rendue" });
                bureaux_ici::reprendre_ceux_de_windows();
                ECRANS_CHANGES.store(true, Ordering::Relaxed);
                unsafe { SetTimer(Some(f), T_ECRANS, 50, None) };
                demander_encore();
                depart_panneau::installee(f);
            }
            return LRESULT(0);
        }
        // La touche Windows seule, ou Ctrl + Échap.
        WM_SYSCOMMAND if premier && w.0 & 0xfff0 == SC_TASKLIST as usize => {
            return fait("menu", chercher_ici());
        }
        WM_SYSCOMMAND if premier && w.0 & 0xfff0 == SC_CLOSE as usize => return fait("menu", Some(menu_x::sortie(sous_la_souris()))),
        M_REMPLACER if premier => {
            if w.0 == 3 {
                // Où en est la mémoire : relevé dans un fichier, pour la commande qui le demande.
                return LRESULT(BARRES.with(|b| b.try_borrow().is_ok_and(|b| memoire::ecrire(&b))) as isize);
            }
            if w.0 < 2 {
                remplacer_ici(f, w.0);
            }
            return LRESULT(if remplacer::actif() { 2 } else { 1 });
        }
        M_DEPOT => return fait("fichier tiré", avec(f, |b| b.tiree(depot::point(w, l)))),
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            if m == WM_MOUSEMOVE {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: f, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut t) };
            }
            let dehors = m == WM_MOUSELEAVE;
            if let Some(r) = tirer() {
                return fait("glisser", Some(r));
            }
            return fait(
                "souris",
                avec(f, |b| match ici {
                    Some(Ou::Barre) => b.souris(dehors),
                    Some(Ou::Panneau) => {
                        // Le bouton a été relâché sans qu'on nous le dise.
                        if m == WM_MOUSEMOVE && w.0 & 1 == 0 {
                            b.lacher_la_reglette()?;
                        }
                        b.souris_panneau(dehors)
                    }
                    Some(Ou::Apercu) => b.souris_apercu(dehors),
                    Some(Ou::Recherche) => b.souris_recherche(dehors),
                    Some(Ou::Bascule) => b.souris_bascule(dehors),
                    None => Ok(()),
                }),
            );
        }
        WM_LBUTTONDOWN => {
            return fait(
                "appui",
                avec(f, |b| match ici {
                    Some(Ou::Barre) => b.appuyer(),
                    Some(Ou::Panneau) => b.appuyer_panneau(),
                    Some(Ou::Apercu) => b.appuyer_apercu(),
                    Some(Ou::Recherche) => b.appuyer_recherche(),
                    Some(Ou::Bascule) => Ok(()),
                    None => Ok(()),
                }),
            )
        }
        // La souris est prise par autre chose : l'élément reste où il est.
        WM_CAPTURECHANGED if l.0 != f.0 as isize => {
            // Windows a repris la souris au milieu d'une réglette : elle n'est plus tenue.
            if ici == Some(Ou::Panneau) {
                fait("réglette", avec(f, |b| b.lacher_la_reglette()));
            }
            return fait("glisser", lacher(false));
        }
        WM_LBUTTONUP => {
            if let Some(r) = lacher(true) {
                return fait("glisser", Some(r));
            }
            return fait(
                "clic",
                avec(f, |b| {
                    let r = match ici {
                        Some(Ou::Barre) => b.relacher(),
                        Some(Ou::Panneau) => b.relacher_panneau(),
                        Some(Ou::Apercu) => b.relacher_apercu(),
                        Some(Ou::Recherche) => b.relacher_recherche(),
                        Some(Ou::Bascule) => b.cliquer_bascule(false),
                        None => Ok(()),
                    };
                    if b.panneau.ouvert.is_some() {
                        b.compter(T_AILLEURS, 60);
                    }
                    r
                }),
            )
        }
        WM_MBUTTONUP => {
            return fait(
                "clic du milieu",
                avec(f, |b| match ici {
                    Some(Ou::Barre) => b.clic_milieu(),
                    Some(Ou::Apercu) => b.milieu_apercu(),
                    Some(Ou::Bascule) => b.cliquer_bascule(true),
                    _ => Ok(()),
                }),
            )
        }
        WM_RBUTTONUP if ici == Some(Ou::Panneau) => return fait("clic droit", avec(f, |b| b.droit_panneau())),
        WM_RBUTTONUP if barre => {
            // Une icône près de l'heure ouvre son propre menu.
            let mut demarrer = false;
            let passe = avec(f, |b| {
                let _ = b.souris(false);
                match b.vise {
                    Some(Cible::Avis(n)) => {
                        let _ = b.fermer_apercu();
                        if let Some(a) = b.avis.get(n) {
                            b.suivi_avis.cliquer(a, Clic::Droit, b.pointeur());
                        }
                        true
                    }
                    // Maj tenue : le menu de la barre elle-même.
                    Some(Cible::Demarrer) if !clavier::appuyee(VK_SHIFT) => {
                        demarrer = true;
                        true
                    }
                    _ => false,
                }
            });
            if demarrer {
                return fait("menu", Some(menu_x::ouvrir(f, false)));
            }
            if passe == Some(false) {
                verifier("menu", menu(f));
                avec(f, |b| if b.panneau.ouvert.is_some() { b.compter(T_AILLEURS, 60) });
            }
            return LRESULT(0);
        }
        WM_MOUSEWHEEL if barre => {
            // Une molette précise ou un pavé tactile envoie des fractions de cran.
            let delta = (w.0 >> 16) as i16 as i32;
            return fait("volume", avec(f, |b| match b.crans(delta) {
                0 => Ok(()),
                n => b.regler_volume(n),
            }));
        }
        WM_MOUSEWHEEL if ici == Some(Ou::Panneau) => {
            let delta = (w.0 >> 16) as i16 as i32;
            return fait("volume", avec(f, |b| match b.crans(delta) {
                0 => Ok(()),
                n => b.molette_panneau(n),
            }));
        }
        WM_MOUSEWHEEL if ici == Some(Ou::Recherche) => {
            let delta = (w.0 >> 16) as i16 as i32;
            return fait("molette", avec(f, |b| match b.crans(delta) {
                0 => Ok(()),
                n => b.molette_recherche(n),
            }));
        }
        WM_KEYDOWN if ici == Some(Ou::Panneau) => return fait("clavier", avec(f, |b| b.touche_panneau(VIRTUAL_KEY(w.0 as u16)))),
        WM_CHAR if ici == Some(Ou::Panneau) => return fait("clavier", avec(f, |b| char::from_u32(w.0 as u32).map_or(Ok(()), |c| b.lettre_panneau(c)))),
        WM_KEYDOWN if ici == Some(Ou::Recherche) => return fait("clavier", avec(f, |b| b.touche(VIRTUAL_KEY(w.0 as u16)))),
        WM_CHAR if ici == Some(Ou::Recherche) => {
            // Avec Ctrl, ce n'est pas une lettre ; un caractère hors du premier plan arrive en deux moitiés, on l'ignore.
            return fait("clavier", avec(f, |b| char::from_u32(w.0 as u32).map_or(Ok(()), |c| b.lettre(c))));
        }
        // Avec Alt tenu, les touches arrivent sous un autre nom. Aucune ne va plus loin : Alt + F4 fermerait la liste, Alt seul ouvrirait un menu.
        WM_KEYDOWN | WM_SYSKEYDOWN if ici == Some(Ou::Bascule) => return fait("Alt + Tab", avec(f, |b| b.touche_bascule(VIRTUAL_KEY(w.0 as u16)))),
        WM_KEYUP | WM_SYSKEYUP if ici == Some(Ou::Bascule) => return if w.0 == VK_MENU.0 as usize { fait("Alt + Tab", avec(f, |b| b.relacher_alt())) } else { LRESULT(0) },
        WM_SYSCHAR | WM_CHAR if ici == Some(Ou::Bascule) => return LRESULT(0),
        WM_ACTIVATE if ici == Some(Ou::Bascule) && w.0 & 0xffff == WA_INACTIVE as usize => return fait("Alt + Tab", avec(f, |b| b.quitter_bascule())),
        WM_ACTIVATE if ici == Some(Ou::Recherche) && w.0 & 0xffff == WA_INACTIVE as usize => return fait("recherche", avec(f, |b| b.menu_sans_clavier())),
        WM_HOTKEY if w.0 as i32 == RACCOURCI => {
            return fait("raccourci", chercher_ici());
        }
        WM_HOTKEY if matches!(w.0 as i32, alttab::AVANT | alttab::ARRIERE) => return fait("Alt + Tab", basculer(w.0 as i32 == alttab::ARRIERE)),
        WM_HOTKEY if w.0 as i32 == alttab::ECHAP => return fait("Alt + Tab", toutes(|b| b.fermer_bascule())),
        WM_HOTKEY => return touches::laquelle(w.0 as i32).map_or(LRESULT(0), |t| fait("raccourci", faire(t))),
        // Alt + F4 dans la recherche la ferme, sans la détruire ; seule la première barre ferme le programme.
        WM_CLOSE if !premier => return if ici == Some(Ou::Recherche) { fait("recherche", avec(f, |b| b.fermer_recherche())) } else { LRESULT(0) },
        // L'échelle d'un écran ne regarde que la barre qui y est ; le reste est dit à toutes nos fenêtres, une seule suffit.
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED if premier || barre && m == WM_DPICHANGED => {
            if m == WM_SETTINGCHANGE {
                environnement::change(l);
                coulisses::reglage();
            }
            // Les écrans mettent un instant à se ranger.
            let place = m == WM_SETTINGCHANGE && w.0 as u32 == SPI_SETWORKAREA.0;
            if remplacer::actif() {
                icones::remettre();
            }
            if place && remplacer::actif() {
                return LRESULT(0); // c'est nous qui venons de la réserver
            }
            toutes(|b| {
                b.papier_vieux |= !place;
                b.accorder_les_mouvements();
                if m != WM_SETTINGCHANGE {
                    b.style = None;
                }
                Ok(())
            });
            ECRANS_CHANGES.store(true, Ordering::Relaxed);
            unsafe { SetTimer(Some(chef()), T_ECRANS, 800, None) };
            return LRESULT(0);
        }
        // L'heure a été réglée, ou le PC se réveille.
        WM_TIMECHANGE if premier => return fait("heure", battre(true)),
        WM_POWERBROADCAST if premier => {
            match w.0 as u32 {
                // Le premier arrive toujours, le second quand quelqu'un est là : après une longue veille, un seul ne suffit pas.
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => se_reveiller(),
                PBT_POWERSETTINGCHANGE => {
                    let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) };
                    if l.0 != 0 && s.PowerSetting == ECRANS_ALLUMES {
                        ETEINTS.store(s.Data[0] == 0, Ordering::Relaxed);
                        unsafe { SetTimer(Some(f), T_ALLUMES, 10, None) };
                    } else if coulisses::energie(l) {
                        avec(f, |b| b.c.etats.pile());
                    }
                }
                _ => {
                    coulisses::energie(LPARAM(0));
                    avec(f, |b| b.c.etats.pile());
                }
            }
            return LRESULT(1);
        }
        // La session se rouvre, ou revient d'un autre écran.
        WM_WTSSESSION_CHANGE if premier => {
            if matches!(w.0 as u32, WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT) {
                se_reveiller();
            }
            return LRESULT(0);
        }
        // Un programme peut encore demander d'enregistrer : aucune fenêtre ne doit rester cachée à ce moment-là.
        WM_QUERYENDSESSION if premier => {
            bureaux_ici::tout_remontrer();
            return LRESULT(1);
        }
        // La session se ferme : tout est rendu avant, sinon Windows garderait « se cacher toute seule ».
        WM_ENDSESSION if premier && w.0 != 0 => {
            // Une installation veut seulement nous fermer : la session continue, et l'Explorateur doit revenir. C'est une fermeture ordinaire.
            if l.0 as u32 & ENDSESSION_CLOSEAPP != 0 {
                let _ = unsafe { PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                return LRESULT(0);
            }
            FINIE.store(true, Ordering::Relaxed);
            // L'arrêt du PC peut encore être annulé.
            unsafe { SetTimer(Some(f), T_ANNULE, ANNULE, None) };
            if interface::etat() != interface::Etat::Non {
                interface::finir_avec_la_session();
            }
            // Windows ne laisse que cinq secondes. Pas fini : le secours continue, ou la prochaine ouverture.
            BARRES.with(|b| b.try_borrow_mut().map(|mut b| rendre(&mut b, 2500)).ok());
            return LRESULT(0);
        }
        WM_DESTROY if premier => {
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(f, m, w, l) }
}

/// Pendant un essai, le raccourci n'est pas pris : la personne qui se sert du PC en a peut-être besoin.
#[cfg(feature = "scenario")]
pub fn prendre_raccourci(_: HWND, _: bool) -> bool {
    true
}
/// Alt + Espace, seulement si on l'a demandé. Rend vrai si Windows l'a donné.
#[cfg(not(feature = "scenario"))]
pub fn prendre_raccourci(f: HWND, oui: bool) -> bool {
    unsafe {
        let _ = UnregisterHotKey(Some(f), RACCOURCI);
        !oui || RegisterHotKey(Some(f), RACCOURCI, MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32).is_ok()
    }
}

fn apres<'a>(args: &'a [String], nom: &str) -> Option<&'a str> {
    args.iter().position(|a| a == nom).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// `reste` : une barre d'avant n'a pas tout remis, et l'Explorateur ne répond pas encore.
fn lancer(args: &[String], reste: bool) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _file = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        let c = WNDCLASSW { lpfnWndProc: Some(fenetre), hInstance: GetModuleHandleW(None)?.into(), lpszClassName: CLASSE, ..Default::default() };
        if RegisterClassW(&c) == 0 {
            return Err(Error::from_thread());
        }
        #[cfg(feature = "scenario")]
        scenario::SOUS.store(args.iter().any(|a| a == "--photos" || a == "--dessous" || a == "--vitrine" || a == "--allures" || a == "--dispositions" || a == "--largeurs" || a == "--cartes"), Ordering::Relaxed);
        let gfx = smooth_compose::Gfx::new()?;
        let s = Surface::nouvelle(&gfx, TITRE, false)?;
        ecouter_les_fichiers(&s);
        let f = s.f;
        CHEF.store(f.0 as isize, Ordering::Relaxed);
        VIE.store(RegisterWindowMessageW(w!("SHELLHOOK")), Ordering::Relaxed);
        NEE.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        // Opti Monor peut avoir été ouvert en administrateur, et pas les autres : ces messages doivent passer quand même.
        for m in [WM_CLOSE, M_REMPLACER, NEE.load(Ordering::Relaxed)] {
            let _ = ChangeWindowMessageFilterEx(f, m, MSGFLT_ALLOW, None);
        }
        let c = Commun::nouveau(f, &gfx);
        let mut b = Barre::nouvelle(&c, s, 0)?;
        #[cfg(feature = "scenario")]
        scenario::preparer(&mut b, args)?;
        // Les programmes épinglés d'abord : la barre apparaît avec ses icônes à leur place.
        if b.reglages.oui(Champ::Epingles) && b.reglages.epingles.is_none() {
            c.aide.demander(Demande::Epingles);
            c.aide.attendre(Duration::from_millis(600));
            c.recevoir();
        }
        demarrer(&mut b)?;
        if !prendre_raccourci(f, b.reglages.oui(Champ::Raccourci)) {
            noter("Alt + Espace est déjà pris par un autre programme");
        }
        // La première ouverture de la recherche n'attendra rien.
        c.aide.demander(Demande::Applications);
        OREILLES.with(|o| {
            *o.borrow_mut() = Oreilles { crochets: Some(Crochets::poser(f)), dossiers: Some(Dossiers::suivre(f, &dossiers(&c))), registre: Registre::suivre(f, M_FICHIERS), battue: Some(Instant::now()), ..Default::default() };
        });
        BARRES.with(|x| x.borrow_mut().push(b));
        let _ = RegisterShellHookWindow(f);
        let _ = WTSRegisterSessionNotification(f, NOTIFY_FOR_THIS_SESSION);
        let allumes = RegisterPowerSettingNotification(HANDLE(f.0), &ECRANS_ALLUMES, DEVICE_NOTIFY_WINDOW_HANDLE);
        drop((c, gfx));
        verifier("ouverture", accorder().unwrap_or(Ok(())));
        prochaine_heure();
        memoire::suivre();
        dossier::veiller_sur_le_relais();
        SetTimer(Some(f), T_MENAGE, 5000, None);
        if reste {
            SetTimer(Some(f), T_RENDRE, 2000, None);
        }
        // Pour les essais : se fermer toute seule, ouvrir un panneau d'office.
        if let Some(s) = apres(args, "--secondes").and_then(|s| s.parse::<u32>().ok()) {
            SetTimer(Some(f), T_FIN, s * 1000, None);
        }
        let mut a_ouvrir = apres(args, "--panneau").and_then(|p| match p {
            "mode" => Some(Detail::Ilot(Genre::Mode)),
            "musique" => Some(Detail::Ilot(Genre::Musique)),
            "systeme" => Some(Detail::Ilot(Genre::Systeme)),
            "batteries" => Some(Detail::Ilot(Genre::Batteries)),
            "heure" => Some(Detail::Ilot(Genre::Heure)),
            "reglages" => Some(Detail::Reglages),
            "pilule" => Some(Detail::Ilot(Genre::Pilule)),
            "son" => Some(Detail::Son),
            _ => None,
        });
        #[cfg(feature = "scenario")]
        for (nom, t, ms) in [("--scenario", scenario::MINUTERIE, 700), ("--photos", scenario::PHOTOS, 900), ("--glisser", scenario::GLISSER, 30), ("--remplace", scenario::REMPLACE, 900), ("--vitrine", scenario::EXPOSER, 900), ("--allures", scenario::ALLURES, 900), ("--dispositions", scenario::DISPOSITIONS, 900), ("--largeurs", scenario::LARGEURS, 900), ("--repli", scenario::REPLI, 900), ("--memoire", scenario::MEMOIRE, 800), ("--cartes", scenario::CARTES, 100), ("--duree", scenario::DUREE, 30), ("--duree-lente", scenario::LENTE, 1000)] {
            if args.iter().any(|a| a == nom) {
                SetTimer(Some(f), t, ms, None);
            }
        }
        let depart = Instant::now();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            if a_ouvrir.is_some() && depart.elapsed() > Duration::from_millis(2500) {
                if let Some(d) = a_ouvrir.take() {
                    verifier("panneau", avec(f, |b| b.ouvrir(d)).unwrap_or(Ok(())));
                }
            }
        }
        notifications::fermer();
        let _ = DeregisterShellHookWindow(f);
        if let Ok(a) = allumes {
            let _ = UnregisterPowerSettingNotification(a);
        }
        // Rendre la barre de Windows d'abord, puis libérer dans l'ordre : ce qui dessine, la file de Windows ensuite.
        let mut fin = BARRES.with(|x| std::mem::take(&mut *x.borrow_mut()));
        if !rendre(&mut fin, 3000) {
            remplacer::laisser_au_secours();
        }
        OREILLES.with(|o| std::mem::take(&mut *o.borrow_mut()));
        drop(fin);
        Ok(())
    }
}

// ----------------------------------------------------------- Les commandes ------

/// La première fenêtre d'une barre déjà ouverte sur ce bureau, et son programme.
fn ouverte() -> Option<(HWND, u32)> {
    let f = unsafe { FindWindowW(CLASSE, TITRE) }.ok()?;
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
    (pid != 0 && pid != std::process::id()).then_some((f, pid))
}
/// Demande à la barre ouverte : 0 rendre, 1 remplacer, 2 où en est-elle, 3 écrire où en est sa mémoire ? Réponse : 1 à côté, 2 à la place de celle de Windows.
fn demander(f: HWND, quoi: usize, ms: u32) -> Option<usize> {
    let mut r = 0usize;
    let ok = unsafe { SendMessageTimeoutW(f, M_REMPLACER, WPARAM(quoi), LPARAM(0), SMTO_ABORTIFHUNG, ms, Some(&mut r)) };
    (ok.0 != 0 && r != 0).then_some(r)
}
/// Au plus, pour chaque commande.
const DELAI: Duration = Duration::from_secs(8);
/// Le temps laissé à ceux qui finissent après la barre : le secours, les icônes, une copie du bureau.
const FINIR: Duration = Duration::from_secs(20);
/// Rouverte juste après une fermeture : l'ancienne n'a plus de fenêtre, mais rend encore l'interface à Windows. Faux : une autre est déjà là.
fn attendre_la_precedente(seule: HANDLE) -> bool {
    (0..100).any(|_| ouverte().is_none() && matches!(unsafe { WaitForSingleObject(seule, 100) }, WAIT_OBJECT_0 | WAIT_ABANDONED)) && ouverte().is_none()
}
fn quitter() -> i32 {
    let debut = Instant::now();
    let mut dit: Option<(u32, Instant)> = None;
    let icones = icones::Presse::nouveau().ok();
    if let Some(i) = &icones {
        i.presser();
    }
    loop {
        // Une barre en train de s'ouvrir n'a pas encore sa fenêtre : elle est cherchée à chaque tour.
        if let Some((f, pid)) = ouverte() {
            if dit.is_none_or(|d| d.0 != pid || d.1.elapsed() > Duration::from_secs(2)) {
                secours::prevenir_du_depart(pid);
                let _ = unsafe { PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                dit = Some((pid, Instant::now()));
            }
        }
        // Le secours et l'aide aussi : à zéro, le fichier est libre, une mise à jour peut le remplacer.
        if !fenetres::autres_exemplaires(COMMANDE) {
            return 0;
        }
        if let Some(i) = icones.as_ref().filter(|_| debut.elapsed() + Duration::from_millis(700) > DELAI) {
            i.finir();
        }
        // La barre est fermée, et le reste finit : sur un PC très occupé, c'est seulement plus long. Une barre figée, elle, ne se fermera pas.
        if debut.elapsed() > if ouverte().is_none() { FINIR } else { DELAI } {
            return 1;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}
/// Ce qui distingue une commande en cours d'une barre ouverte : deux « --quitter » à la fois ne s'attendent pas l'un l'autre.
const COMMANDE: &str = "Local\\OptiMonor.Barre.Commande.";
/// Demande à la barre d'être à la place de celle de Windows (2) ou à côté (1), et attend qu'elle le soit vraiment.
fn obtenir(f: HWND, voulu: usize, au_plus: Duration) -> Option<bool> {
    let debut = Instant::now();
    let mut r = demander(f, voulu - 1, au_plus.as_millis() as u32)?;
    while r != voulu && debut.elapsed() < au_plus {
        std::thread::sleep(Duration::from_millis(100));
        r = demander(f, 2, 1000)?;
    }
    Some(r == voulu)
}
/// Remet la barre de Windows quoi qu'il arrive. La nôtre reste ouverte à côté si elle répond ; figée, elle est arrêtée.
pub fn rendre_de_force() -> i32 {
    let debut = Instant::now();
    reglages::ecrire_remplacer(false, false);
    if let Some((f, pid)) = ouverte() {
        let elle = |c: String| std::env::current_exe().is_ok_and(|e| e.as_os_str().eq_ignore_ascii_case(&c));
        if obtenir(f, 1, Duration::from_secs(3)).is_none() && fenetres::chemin(pid).is_some_and(elle) {
            noter("--rendre : la barre ne répond pas, elle est arrêtée");
            unsafe {
                if let Ok(p) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                    let _ = TerminateProcess(p, 3);
                    WaitForSingleObject(p, 3000);
                    let _ = CloseHandle(p);
                }
            }
        }
    }
    // Quoi qu'ait dit la nôtre, c'est la barre de Windows elle-même qui est regardée.
    loop {
        if secours::remettre_tout(1500) {
            return 0;
        }
        // Revenue mais figée : le temps de trouver ce qui la retient, ou d'en ouvrir une autre.
        if debut.elapsed() > if interface::muette() { DELAI * 5 } else { DELAI } {
            return 1;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
fn remplacer_ou_non(oui: bool) -> i32 {
    if !oui {
        return rendre_de_force();
    }
    if let Some((f, _)) = ouverte() {
        return (obtenir(f, 2, DELAI) != Some(true)) as i32;
    }
    if !reglages::ecrire_remplacer(true, explorateur::barres().len() > 1) {
        return 1;
    }
    secours::relancer();
    let debut = Instant::now();
    while debut.elapsed() < DELAI {
        std::thread::sleep(Duration::from_millis(100));
        if ouverte().and_then(|(f, _)| demander(f, 2, 1000)) == Some(2) {
            return 0;
        }
        if !reglages::Reglages::lire(lieux::reglages()).oui(Champ::Remplacer) {
            return 1; // elle a essayé, et y a renoncé
        }
    }
    1
}
fn ou_en_est_elle() -> i32 {
    match ouverte() {
        // Figée, elle ne répond pas : sa fenêtre d'icônes dit quand même si elle tient la place.
        Some((f, _)) => match demander(f, 2, 2000) {
            Some(r) => {
                if demander(f, 3, 3000).is_some() {
                    memoire::montrer();
                }
                r as i32
            }
            None => 1 + remplacer::tenue() as i32,
        },
        // Pas encore de fenêtre, mais elle arrive.
        None => unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &nom_de_la_seule()).map(|m| CloseHandle(m)).is_ok() as i32 },
    }
}
/// Une seule barre par bureau : un essai sur un bureau à part ne gêne pas celle de la personne.
fn nom_de_la_seule() -> HSTRING {
    let b = explorateur::bureau();
    HSTRING::from(if b.eq_ignore_ascii_case("Default") { "Local\\OptiMonor.Barre".into() } else { format!("Local\\OptiMonor.Barre.{b}") })
}

fn main() {
    std::panic::set_hook(Box::new(|p| noter(&format!("arrêt imprévu : {p}"))));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let demande = |nom: &str| args.iter().any(|a| a == nom);
    // Dit aussi dans le manifeste. Le secours et les commandes mesurent les barres de Windows : sans ça, leurs tailles seraient fausses sur un écran agrandi.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if demande("--aide") {
        return aide::aider();
    }
    // Avant tout le reste : l'intermédiaire du secours dit au gardien où sont les notes.
    lieux::choisir(apres(&args, "--donnees"));
    langue::choisir(apres(&args, "--langue"), std::env::current_exe().ok().and_then(|e| donnees::dossier_opti(&e)).as_deref());
    if let Some(quoi) = apres(&args, capture::COMMANDE) {
        std::process::exit(capture::tenir(quoi));
    }
    // Demandé par le gardien de Windows quand plus aucun de nos programmes ne tourne : les fenêtres des autres bureaux reviennent.
    if demande("--remontrer") {
        if !remplacer::tenue() {
            cachette::tout_remontrer();
        }
        return;
    }
    // Demandé par la tâche planifiée, un peu après l'ouverture de la session.
    if demande(veilleur::VEILLER) {
        std::process::exit(veilleur::veiller(&veilleur::Lieux::ici(Some(lieux::donnees()))));
    }
    if demande("--ouvrir-secours") {
        std::process::exit(secours::ouvrir(&args));
    }
    if let Some(n) = args.iter().position(|a| a == "--bureau") {
        let lire = |i: usize| args.get(n + i).and_then(|a| a.parse::<isize>().ok()).unwrap_or(0);
        if let Err(e) = bureau::tenir(lire(1) as u32, lire(2)) {
            noter(&format!("le bureau n'a pas pu s'ouvrir : {e}"));
        }
        std::process::exit(bureau::FIN_VOULUE);
    }
    if let Some(f) = apres(&args, "--icones") {
        std::process::exit(icones::commande(f));
    }
    if let Some(n) = args.iter().position(|a| a == "--secours") {
        let lire = |i: usize| args.get(n + i).and_then(|a| a.parse::<isize>().ok()).unwrap_or(0);
        secours::garder(lire(1) as u32, lire(2), lire(3) as u32);
        depart_panneau::finir(Duration::from_secs(9));
        return;
    }
    let _commande = ["--quitter", "--rendre", "--etat", "--remplacer"].iter().any(|c| demande(c)).then(|| unsafe { CreateMutexW(None, false, &HSTRING::from(format!("{COMMANDE}{}", std::process::id()))) });
    let code = if demande("--quitter") {
        Some(quitter())
    } else if demande("--rendre") {
        Some(rendre_de_force())
    } else if demande("--etat") {
        Some(ou_en_est_elle())
    } else {
        apres(&args, "--remplacer").map(|v| match v {
            "oui" => remplacer_ou_non(true),
            "non" => remplacer_ou_non(false),
            _ => 2,
        })
    };
    if let Some(c) = code {
        // La tâche planifiée de « Ouvrir Windows sans l'Explorateur » se retire à part : ce programme finit ça avant de se fermer.
        depart_panneau::finir(Duration::from_secs(9));
        std::process::exit(c);
    }
    let sans_lui = demande("--sans-explorateur");
    if sans_lui && !depart_panneau::reglages_lisibles() {
        std::process::exit(21);
    }
    if sans_lui && !interface::place_vide() {
        std::process::exit(20);
    }
    // Ouverte en administrateur, elle ouvrirait tous les programmes avec ces droits.
    if explorateur::bureau().eq_ignore_ascii_case("Default") && cfg!(not(feature = "scenario")) && !sans_lui && droits::trop() && droits::rouvrir(&args) {
        return;
    }
    unsafe {
        let Ok(seule) = CreateMutexW(None, true, &nom_de_la_seule()) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS && cfg!(not(feature = "scenario")) && !attendre_la_precedente(seule) {
            return;
        }
        // Une barre arrêtée avec la session, ou en même temps que son secours, n'a pas pu tout remettre : c'est fait maintenant.
        if sans_lui {
            // Arrêtée d'un coup avec son secours, puis rouverte par `Depart.exe` : les fenêtres de ses autres bureaux sont encore cachées.
            cachette::tout_remontrer();
        }
        let reste = !sans_lui && !secours::finir_le_travail(1500);
        if let Err(e) = lancer(&args, reste) {
            noter(&format!("la barre n'a pas pu s'ouvrir : {e}"));
            BARRES.with(|b| b.take());
            if !remplacer::rendre(3000) {
                remplacer::laisser_au_secours();
            }
        }
    }
}
