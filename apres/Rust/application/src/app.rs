//! La fenêtre vue de l'intérieur : ce qui est montré, et ce que font la souris, le clavier et chaque bouton.
use crate::batteries::{self, Choix, EssaiRig, TAILLE};
use crate::manettes::{self, Geste};
use crate::donnees::*;
use crate::elements::*;
use crate::etat::*;
use crate::langue::{t, tf};
use crate::pages::{self, menu, volets};
use crate::vue::*;
use crate::affichage::{self, Demande};
use crate::choix::{Partie, Valeur};
use crate::fond::{self, Ambiance, Decor, Demande as Voulu, Photo};
use crate::{maj, recherche, souris, systeme};
use serde_json::json;
use smooth_compose::*;
use smooth_motion::Motion;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use verre::{bvr, Couche, Derriere};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

#[path = "appliquer.rs"]
mod appliquer;
pub use appliquer::OUVERTE;
use appliquer::{Apres, Etape, Passage};
#[path = "passer.rs"]
mod passer;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Aller(Page),
    AllerA(usize),
    /// Une ligne précise d'une page, par son titre en français.
    AllerVers(Page, &'static str),
    Retour,
    Avancer,
    Reduire,
    Agrandir,
    Fermer,
    Apparence,
    Theme(ChoixTheme),
    Fond(Ambiance),
    Verre,
    Ouverture(bool),
    ApparenceDepart,
    ListeProfils(Option<Mode>),
    ChoisirProfil(Mode, String),
    Passer(Mode),
    /// La fenêtre d'un changement de mode, celle des lanceurs, le dernier compte rendu : voir passer.rs.
    Mode(&'static str, Value),
    /// Applique un profil, qui devient aussi celui de son mode.
    EmployerProfil(String),
    ModifierListe,
    DemarrerGHub,
    GHub(crate::sans_ghub::Geste),
    ReglageWindows(&'static str),
    VueBatteries(bool),
    Actualiser,
    Logos(Choix),
    Manette(Geste),
    TailleLogos,
    EssayerRig,
    RigFaux,
    DetailRig,
    /// Le quel, ouvrir maintenant (sinon : avec Windows), oui ou non.
    Autre(usize, bool, bool),
    Saisir(Champ),
    ChercherPartout,
    /// Le menu des résolutions d'un écran, par son rang.
    ListeResolutions(usize),
    /// Prépare un changement. `None` : le retirer du profil.
    Choisir(Partie, String, Option<Valeur>),
    RetirerEcran(String),
    AutreDpi,
    Habituelle(String),
    RemettreHabituelles,
    /// Allume ou éteint un seul écran, tout de suite.
    Allumer(String, bool),
    SurMesure,
    VoirProfil(String),
    RetourVue,
    UtiliserVu,
    AnnulerAttente,
    /// Puis ceci, si tout a marché.
    Appliquer(Option<Box<Action>>),
    /// Pareil, ce qui va changer dans Windows ayant déjà été montré.
    AppliquerVu(Option<Box<Action>>),
    /// Applique un profil au PC.
    AppliquerProfil(String),
    /// Change tout de suite ces réglages de Windows : la personne vient de dire oui.
    ReglerWindows(Vec<crate::moteur::Demande>),
    Abandonner(Box<Action>),
    GarderEssai,
    RevenirEssai,
    Sauver,
    SauverDans(String),
    OublierResultat,
    FermerVolet,
    /// Demande quelque chose à un onglet.
    Faire(Page, String, Value),
    /// Ouvre un menu avec ces choix.
    Menu(Vec<crate::onglets::Choix>),
    Curseur(crate::onglets::Glissiere),
    /// Montre une autre feuille de la petite fenêtre.
    Feuille(usize),
}
impl Action {
    pub fn faire(p: Page, quoi: &str, v: impl Into<Value>) -> Action {
        Action::Faire(p, quoi.into(), v.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quoi {
    Page,
    Menu,
    Bandeau,
    Pied,
    Volet,
    /// Ce qui défile dans la petite fenêtre du milieu.
    Dedans,
    /// Un menu ouvert, par-dessus tout le reste.
    Liste,
}
pub const TOUTES: [Quoi; 7] = [Quoi::Page, Quoi::Menu, Quoi::Bandeau, Quoi::Pied, Quoi::Volet, Quoi::Dedans, Quoi::Liste];
/// D'un travail à part : ce qui est en train de changer.
pub struct Phrase(pub String);
/// D'un travail à part : le changement est fini, les boutons répondent de nouveau.
pub struct Libre;
/// D'un travail à part, à la place de ce qu'il devait rendre : il s'est arrêté brusquement.
pub struct Arret;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volet {
    Apparence,
    Profils(Option<Mode>),
    Resolutions(usize),
    /// Au milieu, par-dessus tout le reste.
    Fiche,
}

/// Ce que les lectures à part rapportent.
pub enum Nouvelle {
    /// Le fond peint à la bonne taille, et le fond d'écran s'il a fallu le lire.
    Cuit(u32, Decor, Option<Photo>),
    Photo(Option<Photo>),
    /// Les allumés, puis les éteints.
    Ecrans(Vec<affichage::Ecran>, Vec<crate::eteints::Eteint>),
    Souris(souris::Souris),
    Maj(maj::Maj),
    Batteries(std::result::Result<Vec<batteries::Batterie>, String>),
    Autres(Vec<batteries::Autre>),
    Rig(EssaiRig),
    RigConnu(bool),
    Index(Vec<recherche::Entree>),
    /// Un travail à part s'est arrêté brusquement : la raison est dans le journal, à côté du programme.
    Perdue,
    /// La suite d'un travail à part, à faire dans la fenêtre.
    Suite(Box<dyn FnOnce(&mut App) -> Result<()> + Send>),
    /// Une phrase à montrer ; les fichiers ont pu changer.
    Dit(String),
    /// Pour un onglet : ce qu'il a demandé est prêt.
    Onglet(Page, String, crate::onglets::Resultat),
}
impl Nouvelle {
    fn ecrans() -> Nouvelle {
        Nouvelle::Ecrans(affichage::lire(), crate::eteints::lire())
    }
}
pub const M_NOUVELLE: u32 = WM_APP + 1;
pub const M_REFAIRE: u32 = WM_APP + 2;
pub const T_FICHIERS: usize = 1;
pub const T_BATTERIES: usize = 2;
pub const T_LUMIERE: usize = 3;
pub const T_MESSAGE: usize = 4;
pub const T_AIDE: usize = 5;
pub const T_CURSEUR: usize = 6;
pub const T_FIN: usize = 7;
const T_ESSAI: usize = 8;
const T_GHUB: usize = 9;
const T_TAILLE: usize = 10;
const T_FONDU: usize = 11;
pub const T_ONGLETS: usize = 12;
const T_MANETTES: usize = 14;
const T_SOMMEIL: usize = 15;
/// Réduite depuis ce temps-là, en millisecondes, elle rend ses images. Un aller-retour rapide ne coûte donc rien.
const SOMMEIL: u32 = 5000;
pub const T_AUTO: usize = 13;

/// `None` : ce travail s'est arrêté brusquement. Celui qui l'attend doit le savoir, sinon il l'attendrait toujours.
fn prudent<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

#[derive(Clone)]
pub struct Messager(Sender<Nouvelle>, isize);
impl Messager {
    /// Pour les tests : personne n'écoute.
    #[cfg(test)]
    pub fn muet() -> Messager {
        Messager(std::sync::mpsc::channel().0, 0)
    }
    /// Fait un travail à part ; la fenêtre reste vive.
    fn faire(&self, f: impl FnOnce() -> Nouvelle + Send + 'static) {
        let m = self.clone();
        std::thread::spawn(move || m.dire(prudent(f).unwrap_or(Nouvelle::Perdue)));
    }
    /// Fait un travail à part, puis la suite dans la fenêtre. Rien (`None`) : il s'est arrêté brusquement.
    pub fn puis<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static, ensuite: impl FnOnce(&mut App, Option<T>) -> Result<()> + Send + 'static) {
        let m = self.clone();
        std::thread::spawn(move || {
            let r = prudent(f);
            m.suite(move |a| ensuite(a, r));
        });
    }
    /// À faire dans la fenêtre dès qu'elle peut.
    pub fn suite(&self, f: impl FnOnce(&mut App) -> Result<()> + Send + 'static) {
        self.dire(Nouvelle::Suite(Box::new(f)));
    }
    /// Ce qui est dit pendant un changement.
    pub fn phrase(&self, s: String) {
        self.suite(move |a| {
            a.e.phrase_occupe = s;
            a.refaire()
        });
    }
    pub fn fenetre(&self) -> HWND {
        HWND(self.1 as _)
    }
    pub fn dire(&self, n: Nouvelle) {
        let _ = self.0.send(n);
        let _ = unsafe { PostMessageW(Some(HWND(self.1 as _)), M_NOUVELLE, WPARAM(0), LPARAM(0)) };
    }
}

const BANDE: f32 = 34.0;

/// Une souris qui pourrait répondre d'un instant à l'autre : en veille, éteinte, ou G HUB pas encore ouvert.
/// Le même bouton, un dessin plus tard ? Ce qu'il fait n'a pas changé, même si ce qu'il porte avec lui (une taille qui monte pendant une lecture, un nom de menu) a bougé entre-temps.
fn meme_action(a: &Action, b: &Action) -> bool {
    match (a, b) {
        (Action::Faire(p, x, v), Action::Faire(q, y, w)) => p == q && x == y && match (v.get("chemin"), w.get("chemin")) {
            (Some(c), Some(d)) => c == d,
            _ => v == w,
        },
        (Action::Menu(v), Action::Menu(w)) => v.len() == w.len() && v.iter().zip(w).all(|(x, y)| meme_action(&x.action, &y.action)),
        _ => a == b,
    }
}
/// La souris remonte dans une petite fenêtre : est-ce toujours le bouton sur lequel elle s'était enfoncée ? Le même endroit ne suffit pas, ni le même bouton dans une autre petite fenêtre.
fn meme_bouton(avant: Option<&(u32, Action)>, volet: u32, ici: Option<&Action>) -> bool {
    avant.is_some_and(|(v, a)| *v == volet && ici == Some(a))
}
fn muette(s: &souris::Souris) -> bool {
    matches!(s, souris::Souris::Absente | souris::Souris::Muette(_) | souris::Souris::Ferme)
}
/// Le temps de lire une phrase, en millisecondes.
fn duree(phrase: &str) -> u32 {
    6000 + (phrase.chars().count() as u32).saturating_sub(60) * 40
}
/// Combien attendre avant de lui reparler : de plus en plus longtemps, mais jamais plus de huit secondes sur son onglet.
fn patience(rates: u32, regardee: bool) -> Duration {
    Duration::from_secs((2u64 << rates.min(5)).min(if regardee { 8 } else { 60 }))
}

pub struct App {
    pub f: HWND,
    pub gfx: Rc<Gfx>,
    pub k: f32,
    /// Taille et coin de l'intérieur de la fenêtre, en pixels.
    pub dim: (f32, f32),
    pub coin: (f32, f32),
    pub e: Etat,
    pub m: Motion,
    racine: ContainerVisual,
    fond: CompositionColorBrush,
    /// Le fond peint, et celui d'avant le temps d'un fondu.
    decor: ContainerVisual,
    fonds: Vec<Layer>,
    /// En haut de la page, ce qui défile s'efface dans le fond au lieu d'être coupé net.
    ourlet: Layer,
    ourle: Option<(u32, Rect)>,
    pub page: Vue,
    pub menu: Vue,
    pub bandeau: Vue,
    pub pied: Vue,
    voile: SpriteVisual,
    pub volet: Vue,
    pub dedans: Vue,
    pub liste: Vue,
    /// Le bouton du menu ouvert, s'il y en a un.
    menu_de: Option<Rect>,
    /// Où était le clavier avant ce menu.
    avant_liste: Option<(Quoi, usize)>,
    /// Où s'ouvre le menu que demande un onglet : là où la personne vient d'appuyer.
    appel: Rect,
    /// L'onglet qui a ouvert la petite fenêtre.
    fiche_de: Page,
    message: Vue,
    aide: Vue,
    ascenseur: Pastille,
    ascenseur_dedans: Pastille,
    pub verre: Verre,
    photo: Option<Photo>,
    voulu: Option<Voulu>,
    cuisson: u32,
    en_cuisson: bool,
    lecture_windows: bool,
    pub ouvert: Option<Volet>,
    ancre: Rect,
    pub survol: Option<(Quoi, usize)>,
    /// La page défile : rien ne s'éclaire sous la souris tant qu'elle n'a pas bougé d'elle-même. Où elle était, et quand.
    roule: Option<((f32, f32), std::time::Instant)>,
    /// De quoi parle la bulle, et si c'est le clavier qui l'a demandée.
    aide_de: Option<((Quoi, usize), bool)>,
    appui: Option<(Quoi, usize)>,
    /// Ce que faisait ce bouton quand la souris s'est enfoncée, et dans quelle petite fenêtre : la page a pu changer dessous avant qu'elle ne remonte.
    appui_sur: Option<(u32, Action)>,
    /// Chaque petite fenêtre a son numéro.
    volet_numero: u32,
    /// Une question arrivée pendant qu'un menu était ouvert : elle est posée quand il se referme.
    question_attend: Option<(Page, crate::choix::Fiche)>,
    pub focus: Option<(Quoi, usize)>,
    /// La barre de défilement tenue par la souris : laquelle, d'où, et ce qui avait défilé.
    tire: Option<(Quoi, f32, f32)>,
    souris: (f32, f32),
    messager: Messager,
    recu: Receiver<Nouvelle>,
    pub texte_message: String,
    pub actif: bool,
    /// Quelque chose a changé depuis la dernière fois qu'un lecteur d'écran a été prévenu.
    pub change: bool,
    relu: Instant,
    /// Le curseur des logos : une écriture est en route, et il a été lâché.
    glisse_en_cours: bool,
    glisse_fin: bool,
    batteries_lues: Instant,
    /// Réduite dans la barre des tâches : rien n'est redessiné ni relu.
    reduite: bool,
    /// Ses images ont été rendues : elles se refont au retour.
    endormie: bool,
    /// Endormie, une seule image d'elle, deux fois plus petite : c'est elle que montre la barre des tâches quand la souris passe sur l'icône.
    apercu: Option<Layer>,
    a_refaire: bool,
    a_relire: bool,
    decor_change: bool,
    /// Dit pendant qu'elle était réduite : la bulle attend le retour pour être lue.
    message_attend: bool,
    /// L'endroit de la page à retrouver quand elle sera de nouveau assez longue.
    a_retrouver: Option<f32>,
    /// La ligne où aller dès que la page l'aura lue.
    a_rejoindre: Option<(String, Instant)>,
    /// Une lecture de la souris à la fois. `relire_souris` : ce qui est en route date d'avant un changement.
    lit_souris: bool,
    relire_souris: bool,
    /// La prochaine lecture d'une souris qui ne répond pas, et combien de fois elle n'a pas répondu.
    souris_dans: Instant,
    souris_rates: u32,
    lit_manettes: bool,
    relire_manettes: bool,
    avant_recherche: Page,
    passage: Option<Passage>,
    etape: Option<Etape>,
    a_remettre: VecDeque<(String, String, Demande)>,
    soucis: Vec<String>,
    /// Le changement de mode qui se prépare, et les lanceurs montrés dans leur fenêtre.
    prepare: Option<passer::Prepare>,
    lanceurs: Vec<crate::modes::Lanceur>,
    ne: Instant,
}

impl App {
    pub fn nouvelle(f: HWND, gfx: Rc<Gfx>, racine: ContainerVisual, e: Etat) -> Result<App> {
        let c = &gfx.compositor;
        gfx.shared.set_extra(&["Segoe UI Variable Display", "Segoe UI"], &["Gabriola", "Segoe Script", "Segoe UI"]);
        let fond = c.CreateColorBrush()?;
        let plein = c.CreateSpriteVisual()?;
        plein.SetBrush(&fond)?;
        plein.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        let (decor, ourlet) = (c.CreateContainerVisual()?, gfx.layer()?);
        ourlet.visual.SetOpacity(0.0)?;
        let vues = [false, false, false, false, true, true, true, false, true].map(|flou| Vue::nouvelle(&gfx, flou));
        let [page, menu, bandeau, pied, volet, message, aide, dedans, liste] = vues;
        let (page, menu, bandeau, mut pied, mut volet, mut message, mut aide, mut dedans, mut liste) = (page?, menu?, bandeau?, pied?, volet?, message?, aide?, dedans?, liste?);
        // Derrière la petite fenêtre du milieu : le reste s'assombrit et ne répond plus.
        let voile = c.CreateSpriteVisual()?;
        voile.SetBrush(&c.CreateColorBrushWithColor(glass::ui_color(Color::BLACK.alpha(0.42)))?)?;
        voile.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        voile.SetIsVisible(false)?;
        let (ascenseur, ascenseur_dedans) = (Pastille::nouvelle(c, 0.0)?, Pastille::nouvelle(c, 0.0)?);
        volet.racine.Children()?.InsertAtTop(&dedans.racine)?;
        volet.racine.Children()?.InsertAtTop(&ascenseur_dedans.v)?;
        for v in [&plein.cast::<Visual>()?, &decor.cast()?, &page.racine.cast()?, &ourlet.visual.cast()?, &ascenseur.v.cast()?, &menu.racine.cast()?, &pied.racine.cast()?, &bandeau.racine.cast()?, &voile.cast()?, &volet.racine.cast()?, &liste.racine.cast()?, &message.racine.cast()?, &aide.racine.cast()?] {
            racine.Children()?.InsertAtTop(v)?;
        }
        for v in [&mut pied, &mut volet, &mut message, &mut aide, &mut dedans, &mut liste] {
            v.montrer(false)?;
        }
        let k = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(f) } as f32 / 96.0;
        let verre = Verre::nouveau(&gfx, k, &e.t)?;
        let (tx, recu) = std::sync::mpsc::channel();
        let anime = windows::UI::ViewManagement::UISettings::new().and_then(|u| u.AnimationsEnabled()).unwrap_or(true);
        let mut a = App {
            f,
            k,
            dim: (1.0, 1.0),
            coin: (0.0, 0.0),
            m: Motion { reduced: !anime, ..Default::default() },
            racine,
            fond,
            decor,
            fonds: vec![],
            ourlet,
            ourle: None,
            page,
            menu,
            bandeau,
            pied,
            voile,
            volet,
            dedans,
            liste,
            menu_de: None,
            avant_liste: None,
            appel: Rect::default(),
            fiche_de: Page::Accueil,
            message,
            aide,
            ascenseur,
            ascenseur_dedans,
            verre,
            photo: None,
            voulu: None,
            cuisson: 0,
            en_cuisson: false,
            lecture_windows: false,
            ouvert: None,
            ancre: Rect::default(),
            survol: None,
            roule: None,
            aide_de: None,
            appui: None,
            appui_sur: None,
            volet_numero: 0,
            question_attend: None,
            focus: None,
            tire: None,
            souris: (-1.0, -1.0),
            messager: Messager(tx, f.0 as isize),
            recu,
            texte_message: String::new(),
            actif: true,
            change: true,
            relu: Instant::now(),
            batteries_lues: Instant::now(),
            glisse_en_cours: false,
            glisse_fin: false,
            reduite: false,
            endormie: false,
            apercu: None,
            a_refaire: false,
            a_relire: false,
            decor_change: false,
            message_attend: false,
            a_retrouver: None,
            a_rejoindre: None,
            lit_souris: false,
            relire_souris: false,
            souris_dans: Instant::now(),
            souris_rates: 0,
            lit_manettes: false,
            relire_manettes: false,
            avant_recherche: Page::Accueil,
            passage: None,
            etape: None,
            a_remettre: VecDeque::new(),
            soucis: vec![],
            prepare: None,
            lanceurs: vec![],
            ne: Instant::now(),
            e,
            gfx,
        };
        a.eclairage()?;
        a.demarrer_onglets()?;
        Ok(a)
    }
    fn demarrer_onglets(&mut self) -> Result<()> {
        self.lire_tout();
        for p in self.e.onglets.iter().map(|o| o.0).collect::<Vec<_>>() {
            self.onglet(p, |o, c| o.demarrer(c))?;
        }
        self.ouvrir_page()
    }
    /// La langue vient de changer : comme à l'ouverture, tout est relu et redit.
    pub fn tout_refaire(&mut self) -> Result<()> {
        self.e.relire();
        self.e.onglets = crate::onglets::tous().into_iter().map(|(p, o)| (p, Some(o))).collect();
        self.demarrer_onglets()?;
        self.refaire()
    }

    // ------------------------------------------------------------ Onglets ------

    /// Confie la main à un onglet, puis fait ce qu'il a demandé. Ne redessine pas la page.
    fn onglet(&mut self, p: Page, f: impl FnOnce(&mut dyn crate::onglets::Onglet, &mut crate::onglets::Ctx)) -> Result<()> {
        use crate::onglets::Suite;
        let Some(n) = self.e.onglets.iter().position(|o| o.0 == p) else { return Ok(()) };
        let Some(mut o) = self.e.onglets[n].1.take() else { return Ok(()) };
        let mut c = crate::onglets::Ctx::nouveau(&mut self.e, p, &self.messager);
        f(&mut *o, &mut c);
        let suites = std::mem::take(&mut c.suites);
        if o.vivant() {
            self.armer(T_ONGLETS, 1000);
        }
        self.e.onglets[n].1 = Some(o);
        for s in suites {
            match s {
                Suite::Dire(s) => self.dire(&s)?,
                Suite::Fiche(f) => {
                    self.montrer_fiche(*f)?;
                    self.fiche_de = p;
                }
                Suite::Question(f) if self.e.page == p && self.ouvert.is_none() => {
                    self.question_attend = Some((p, *f));
                    if self.menu_de.is_none() {
                        self.poser_question()?;
                    }
                }
                Suite::Question(f) if self.e.page == p => self.laisser_question(&f)?,
                Suite::Question(_) => {}
                Suite::FermerVolet => self.fermer_volet()?,
                Suite::Agir(a) => self.agir(a, self.appel)?,
                Suite::Ouvrir(quoi, cible, arguments, phrase) => self.ouvrir(&quoi, cible, arguments, phrase),
                Suite::Copier(s) => {
                    crate::fenetre::copier(self.f, &s);
                }
            }
        }
        Ok(())
    }
    /// La page montrée relit ce qui a pu changer.
    fn ouvrir_page(&mut self) -> Result<()> {
        self.onglet(self.e.page, |o, c| o.ouvrir(c))
    }

    // ----------------------------------------------------------- Lectures ------

    fn lire_tout(&mut self) {
        if crate::automatique::sans_fenetre() {
            return; // le profil relit lui-même ce qu'il change
        }
        let m = self.messager.clone();
        m.faire(|| Nouvelle::ecrans());
        self.lire_souris();
        let Some(d) = self.e.dossier.clone() else { return };
        self.lire_batteries();
        let (d2, d3) = (d.clone(), d.clone());
        std::thread::spawn(move || {
            crate::onglets::barre::demarquer_programmes(&d3);
            batteries::revenir(&d3);
        });
        m.faire(move || Nouvelle::Maj(maj::lire(&d2)));
        m.faire(move || Nouvelle::Index(recherche::index(&d)));
        m.faire(|| Nouvelle::Autres(batteries::autres()));
        m.faire(|| Nouvelle::RigConnu(batteries::rig_connu()));
        // Les conseils tiennent compte de ce PC : Wi-Fi, imprimante, portable...
        let d4 = self.e.dossier.clone();
        m.puis(move || crate::conseilles::lire(d4.as_ref()), |a, lu| {
            if let Some(l) = lu {
                a.e.poser(l.materiel);
                a.e.poser(l.gpu);
                a.e.poser(l.etat);
                a.e.poser(l.pieces);
                if let Some(x) = l.conseils.filter(|_| a.e.lu::<crate::onglets::conseils::Conseils>().is_none()) {
                    a.e.poser(x);
                }
            }
            a.refaire()?;
            a.conseiller()
        });
        self.lire_windows();
    }
    /// L'alimentation et les réglages de Windows : ils servent à plusieurs onglets, à l'accueil et aux profils.
    pub fn lire_windows(&mut self) {
        let Some(d) = self.e.dossier.clone().filter(|_| !self.lecture_windows) else { return };
        self.lecture_windows = true;
        let catalogue = self.e.lu::<crate::moteur::Reglages>().map(|r| r.catalogue.clone());
        self.messager.puis(move || std::thread::scope(|s| {
            let a = s.spawn(|| crate::energie::lire().ok());
            let r = crate::moteur::lire(&d, catalogue);
            (a.join().unwrap_or_default(), r)
        }), |a, lu| {
            a.lecture_windows = false;
            // Pendant un changement, la lecture qui le suit fera foi.
            if let Some((alimentation, reglages)) = lu.filter(|_| !a.e.occupe) {
                if let Some(x) = alimentation {
                    a.e.poser(x);
                }
                a.e.poser(reglages);
            }
            a.refaire()?;
            a.conseiller()
        });
    }
    /// Au premier lancement sur un PC, la fenêtre des réglages conseillés s'ouvre d'elle-même. Rien ne change sans un clic.
    fn conseiller(&mut self) -> Result<()> {
        let pret = self.e.lu::<crate::conseilles::Pieces>().is_some_and(|p| p.premiere) && self.e.lu::<crate::moteur::Reglages>().is_some();
        if pret && self.e.page == Page::Accueil && self.ouvert.is_none() && self.e.libre() {
            return self.agir(Action::faire(Page::Reglages, "voir conseils", serde_json::Value::Null), Rect::default());
        }
        Ok(())
    }
    pub fn lire_batteries(&mut self) {
        let Some(d) = self.e.dossier.clone().filter(|_| !self.e.lecture) else { return };
        self.e.lecture = true;
        self.batteries_lues = Instant::now();
        self.messager.faire(move || Nouvelle::Batteries(prudent(|| batteries::lire(&d)).unwrap_or_else(|| Err(t("Ce travail s'est arrêté avant la fin.")))));
        self.lire_manettes();
    }
    /// La souris, une lecture à la fois : sans G HUB, chacune lance un programme, et une souris en veille le fait attendre.
    pub fn lire_souris(&mut self) {
        if self.lit_souris {
            self.relire_souris = true;
            return;
        }
        self.lit_souris = true;
        self.messager.faire(|| Nouvelle::Souris(prudent(souris::lire).unwrap_or_else(|| souris::Souris::Muette(t("Ce travail s'est arrêté avant la fin.")))));
    }
    fn recevoir_souris(&mut self, s: souris::Souris) {
        self.lit_souris = false;
        self.souris_rates = if muette(&s) { self.souris_rates + 1 } else { 0 };
        self.souris_dans = Instant::now() + patience(self.souris_rates, self.e.page == Page::Souris);
        if std::mem::take(&mut self.relire_souris) {
            return self.lire_souris();
        }
        // Pendant un changement, la lecture qui le suit fera foi.
        if !self.e.occupe {
            self.e.souris = s;
        }
    }
    /// Les manettes à déconnecter ou à remettre. Une lecture ratée garde la précédente.
    fn lire_manettes(&mut self) {
        let Some(d) = self.e.dossier.clone().filter(|_| self.e.sait_couper && !self.lit_manettes) else { return };
        self.lit_manettes = true;
        self.messager.puis(move || manettes::lire(&d), |a, lues| {
            a.lit_manettes = false;
            if std::mem::take(&mut a.relire_manettes) {
                a.lire_manettes();
                return Ok(());
            }
            if let Some(Ok(m)) = lues {
                // Une manette coupée peut revenir d'un instant à l'autre : tant que l'onglet est montré, il suit.
                if m.liste.iter().any(|x| !x.la()) {
                    a.armer(T_MANETTES, 3000);
                } else {
                    a.arreter(T_MANETTES);
                }
                if a.e.manettes.as_ref() != Some(&m) {
                    a.e.manettes = Some(m);
                    return a.refaire();
                }
            }
            Ok(())
        });
    }
    /// Déconnecte une manette, ou la remet.
    fn manette(&mut self, g: Geste) -> Result<()> {
        let Some(d) = self.e.dossier.clone() else { return self.sans_dossier() };
        if self.ouvert == Some(Volet::Fiche) {
            self.fermer_volet()?;
        }
        (self.e.occupe, self.e.phrase_occupe) = (true, g.attente());
        let g2 = g.clone();
        self.messager.puis(move || manettes::faire(&d, &g2), move |a, r| {
            (a.e.occupe, a.e.phrase_occupe) = (false, String::new());
            // Une lecture en route peut dater d'avant ce geste.
            a.relire_manettes = a.lit_manettes;
            a.lire_batteries();
            a.lire_manettes();
            a.refaire()?;
            let revient = a.e.manettes.as_ref().is_none_or(|m| m.revient);
            match (r, &g) {
                (Some(Ok((mot, steam))), Geste::Couper(m)) if mot == "occupee" => a.montrer_fiche(manettes::question(m, steam)),
                (Some(Ok((mot, _))), _) => a.dire(&manettes::phrase(&g, &mot, revient)),
                (Some(Err(e)), _) => a.dire(&tf("La manette n'a pas pu être changée : %1", &[&e])),
                (None, _) => a.dire(&manettes::phrase(&g, "rate", revient)),
            }
        });
        self.refaire()
    }
    fn sans_ghub(&mut self, g: crate::sans_ghub::Geste) -> Result<()> {
        use crate::sans_ghub::{self, Geste};
        let Some(d) = self.e.dossier.clone() else { return self.sans_dossier() };
        if g == Geste::Demander {
            return self.montrer_fiche(sans_ghub::question());
        }
        if self.ouvert == Some(Volet::Fiche) {
            self.fermer_volet()?;
        }
        (self.e.occupe, self.e.phrase_occupe) = (true, g.attente());
        let travail = move || if g == Geste::Quitter { sans_ghub::quitter(&d).map(|dit| (dit, false)) } else { sans_ghub::reprendre(&d).map(|rouvrir| (t("Opti Monor ne redonne plus ses réglages à la souris."), rouvrir)) };
        self.messager.puis(travail, move |a, r| {
            (a.e.occupe, a.e.phrase_occupe) = (false, String::new());
            a.e.relire();
            a.lire_souris();
            a.refaire()?;
            match r {
                Some(Ok((_, true))) => a.demarrer_ghub(),
                Some(Ok((dit, _))) => a.dire(&dit),
                Some(Err(e)) => a.dire(&sans_ghub::rate(&e)),
                None => a.dire(&t("Ce travail s'est arrêté avant la fin.")),
            }
        });
        self.refaire()
    }
    /// Le fond d'écran a pu changer.
    pub fn relire_decor(&mut self) -> Result<()> {
        if self.reduite {
            self.decor_change = true;
            return Ok(());
        }
        self.photo = None;
        self.messager.faire(|| Nouvelle::ecrans());
        self.habiller()
    }
    /// Pour les essais : comme réduite depuis un moment, mais encore visible.
    #[cfg(feature = "scenario")]
    pub fn veiller(&mut self) -> Result<()> {
        self.reduite = true;
        self.endormir()
    }
    #[cfg(feature = "scenario")]
    pub fn oublier_lecture(&mut self) {
        self.relu -= Duration::from_secs(60);
    }
    /// Elle vient d'être réduite dans la barre des tâches.
    pub fn reduire(&mut self) {
        if !self.reduite && !crate::automatique::sans_fenetre() {
            self.reduite = true;
            self.armer(T_SOMMEIL, SOMMEIL);
        }
    }
    /// Rend les images : elles ne servent à personne tant qu'elle est réduite. Le fond et les ombres restent, pour un retour sans attente.
    pub fn endormir(&mut self) -> Result<()> {
        self.endormie = true;
        let c = self.gfx.layer()?;
        let (t, voile) = (self.e.t, self.ouvert == Some(Volet::Fiche));
        let App { page, menu, bandeau, pied, volet, dedans, liste, message, .. } = &*self;
        c.paint(self.dim.0 / self.k, self.dim.1 / self.k, self.k / 2.0, |p| {
            [page, menu, pied, bandeau].into_iter().for_each(|v| v.esquisser(p, &t));
            if voile {
                p.fill(p.area(), 0.0, Color::BLACK.alpha(0.42));
            }
            [volet, dedans, liste, message].into_iter().for_each(|v| v.esquisser(p, &t));
        })?;
        c.stretch()?;
        c.visual.SetSize(Vector2 { X: self.dim.0, Y: self.dim.1 })?;
        self.racine.Children()?.InsertAtTop(&c.visual)?;
        self.apercu = Some(c);
        self.voile.SetIsVisible(false)?;
        for q in [&mut self.page, &mut self.menu, &mut self.bandeau, &mut self.pied, &mut self.volet, &mut self.dedans, &mut self.liste, &mut self.message, &mut self.aide] {
            q.endormir()?;
        }
        fond::alleger();
        Ok(())
    }
    /// Elle est de nouveau montrée : ce qui a attendu se fait maintenant, d'un coup.
    pub fn reveiller(&mut self) -> Result<()> {
        if !std::mem::take(&mut self.reduite) {
            return Ok(());
        }
        self.arreter(T_SOMMEIL);
        // D'abord : si la suite rate, l'aperçu flou ne doit pas rester par-dessus.
        if let Some(c) = self.apercu.take() {
            self.voile.SetIsVisible(self.ouvert == Some(Volet::Fiche))?;
            self.racine.Children()?.Remove(&c.visual)?;
        }
        self.a_jour();
        let refaire = std::mem::take(&mut self.endormie) | std::mem::take(&mut self.a_refaire);
        if std::mem::take(&mut self.decor_change) {
            self.relire_decor()?;
        } else if refaire {
            self.refaire()?;
        }
        if std::mem::take(&mut self.message_attend) {
            self.armer(T_MESSAGE, duree(&self.texte_message));
        }
        Ok(())
    }
    /// Relit les fichiers, si leur tour a été sauté.
    pub(crate) fn a_jour(&mut self) {
        if std::mem::take(&mut self.a_relire) {
            self.e.relire();
        }
    }
    /// Au retour dans la fenêtre : ce que la 1.11.3 a pu changer entre-temps.
    pub fn revenir(&mut self, actif: bool) -> Result<()> {
        self.actif = actif;
        if !actif {
            self.aider(None)?;
            return Ok(());
        }
        self.a_relire = false; // c'est fait plus bas
        self.souris_rates = 0;
        if self.relu.elapsed() > Duration::from_secs(5) {
            self.relu = Instant::now();
            // Leur niveau bouge lentement : pas la peine de relancer la lecture à chaque passage.
            if self.batteries_lues.elapsed() > Duration::from_secs(30) {
                self.lire_batteries();
            }
            self.lire_souris();
            self.messager.faire(|| Nouvelle::ecrans());
            self.messager.faire(|| Nouvelle::Autres(batteries::autres()));
            self.lire_windows();
            if let Some(d) = self.e.dossier.clone() {
                self.messager.faire(move || Nouvelle::Maj(maj::lire(&d)));
            }
            self.e.relire();
            self.ouvrir_page()?;
            return self.refaire();
        }
        self.e.relire();
        self.refaire()
    }
    pub fn minuterie(&mut self, n: usize) -> Result<()> {
        match n {
            // Personne ne regarde : les fichiers seront relus au retour.
            T_FICHIERS if self.reduite => self.a_relire = true,
            T_FICHIERS => {
                if self.actif && muette(&self.e.souris) && !self.e.occupe && !self.lit_souris && Instant::now() >= self.souris_dans {
                    self.lire_souris();
                }
                let etat = |e: &Etat| (e.situation.clone(), e.logos.clone(), e.profils.0.clone(), e.habituelles.clone());
                let avant = etat(&self.e);
                self.e.relire();
                if avant != etat(&self.e) {
                    return self.refaire();
                }
            }
            T_BATTERIES if self.actif => self.lire_batteries(),
            T_MANETTES if self.e.page != Page::Batteries || !self.actif => self.arreter(T_MANETTES),
            T_MANETTES if self.e.libre() => self.lire_manettes(),
            T_SOMMEIL => {
                self.arreter(T_SOMMEIL);
                if self.reduite && !self.endormie {
                    self.endormir()?;
                    // Windows ne lâche les images qu'un instant après : la place se rend au passage suivant.
                    self.armer(T_SOMMEIL, 1000);
                } else if self.reduite {
                    self.gfx.trim();
                }
            }
            T_LUMIERE => {
                self.arreter(T_LUMIERE);
                return self.eclairer();
            }
            T_TAILLE => {
                self.arreter(T_TAILLE);
                self.cuire();
            }
            T_FONDU => {
                // Le fondu est fini : l'ancien fond ne sert plus.
                self.arreter(T_FONDU);
                let n = self.fonds.len().saturating_sub(1);
                for c in self.fonds.drain(..n) {
                    self.decor.Children()?.Remove(&c.visual)?;
                }
            }
            T_MESSAGE if self.message_attend => self.arreter(T_MESSAGE),
            T_MESSAGE => {
                self.arreter(T_MESSAGE);
                return self.taire();
            }
            T_ONGLETS => {
                let v: Vec<Page> = self.e.onglets.iter().filter(|o| o.1.as_ref().is_some_and(|o| o.vivant())).map(|o| o.0).collect();
                if v.is_empty() {
                    self.arreter(T_ONGLETS);
                    return Ok(());
                }
                for p in &v {
                    self.onglet(*p, |o, c| o.seconde(c))?;
                }
                return self.refaire();
            }
            T_AUTO => return self.seconde_auto(),
            T_ESSAI => return self.seconde_essai(),
            T_GHUB => return self.seconde_ghub(),
            T_AIDE => {
                self.arreter(T_AIDE);
                let n = self.survol;
                return self.aider(n);
            }
            T_CURSEUR => {
                if self.e.saisie.is_none() {
                    self.arreter(T_CURSEUR);
                } else if self.actif || self.e.clignote {
                    // Dans une autre fenêtre, le trait s'efface et attend.
                    self.e.clignote = self.actif && !self.e.clignote;
                    return self.refaire();
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn armer(&self, n: usize, ms: u32) {
        unsafe { SetTimer(Some(self.f), n, ms, None) };
    }
    fn arreter(&self, n: usize) {
        let _ = unsafe { KillTimer(Some(self.f), n) };
    }

    pub fn nouvelles(&mut self) -> Result<()> {
        let mut refaire = false;
        while let Ok(n) = self.recu.try_recv() {
            refaire = true;
            match n {
                Nouvelle::Cuit(n, d, photo) => {
                    self.en_cuisson = false;
                    if let Some(p) = photo {
                        self.photo = Some(p.clone());
                        fond::retenir(p);
                    }
                    if n != self.cuisson {
                        self.cuire(); // un choix a changé entre-temps
                    }
                    self.tapisser(d)?;
                    refaire = false;
                }
                Nouvelle::Photo(p) => {
                    if let Some(p) = p {
                        fond::retenir(p);
                    }
                }
                Nouvelle::Perdue => {
                    // Le seul qui en fasse attendre un autre : le fond se repeindra à la prochaine demande.
                    self.en_cuisson = false;
                    refaire = false;
                }
                // Pendant un changement, la lecture qui le suit fera foi.
                Nouvelle::Ecrans(v, eteints) if !self.e.occupe => {
                    self.e.recevoir_ecrans(v);
                    self.e.eteints = eteints;
                }
                Nouvelle::Ecrans(..) => {}
                Nouvelle::Souris(s) => self.recevoir_souris(s),
                Nouvelle::Suite(f) => f(self)?,
                Nouvelle::Maj(m) => self.e.maj = Some(m),
                Nouvelle::Batteries(r) => {
                    self.e.lecture = false;
                    match r {
                        Ok(v) => {
                            self.e.erreur_batteries.clear();
                            self.e.batteries = Some(v);
                        }
                        Err(x) => {
                            self.e.erreur_batteries = x;
                            self.e.batteries.get_or_insert_default();
                        }
                    }
                }
                Nouvelle::Autres(v) => self.e.autres = v,
                Nouvelle::Rig(r) => self.e.rig = r,
                Nouvelle::RigConnu(o) => self.e.rig_connu = o,
                Nouvelle::Index(i) => {
                    self.e.ecrites = i;
                    self.indexer();
                    self.e.trouves = recherche::chercher(&self.e.index, &self.e.recherche);
                }
                Nouvelle::Onglet(p, cle, r) => {
                    if r.is::<Libre>() {
                        (self.e.occupe, self.e.phrase_occupe) = (false, String::new());
                    } else if let Some(s) = r.downcast_ref::<Phrase>() {
                        self.e.phrase_occupe = s.0.clone();
                    } else {
                        self.onglet(p, |o, c| o.recevoir(&cle, r, c))?;
                    }
                }
                Nouvelle::Dit(s) => {
                    self.e.relire();
                    self.dire(&s)?;
                    if self.e.page == Page::Batteries {
                        self.messager.faire(|| Nouvelle::Autres(batteries::autres()));
                    }
                }
            }
        }
        if !refaire {
            return Ok(());
        }
        self.refaire()?;
        if let Some((titre, quand)) = self.a_rejoindre.take_if(|x| x.1.elapsed() < Duration::from_secs(5)) {
            if !self.rejoindre(&titre)? {
                self.a_rejoindre = Some((titre, quand));
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ Lumière ------

    /// Les couleurs et les ombres : quand le thème ou l'échelle changent.
    fn eclairage(&mut self) -> Result<()> {
        let t = self.e.t;
        let [a, b, c, d] = Verre::ombres(&self.gfx, self.k, &t)?;
        (self.verre.ombre, self.verre.ombre_volet, self.verre.ombre_bulle, self.verre.ombre_bouton) = (a, b, c, d);
        self.verre.net.uni = bvr(t.fond);
        self.fond.SetColor(glass::ui_color(t.fond))?;
        self.verre.serie += 1;
        Ok(())
    }
    fn demande(&self) -> Voulu {
        let p = &self.e.prefs;
        Voulu { ambiance: p.ambiance, sombre: self.e.t.sombre, jeu: self.e.situation.en_jeu, taille: (self.dim.0 as usize, self.dim.1 as usize), verre: p.verre as f32 / 100.0, k: self.k, coin: (self.coin.0 as i32, self.coin.1 as i32) }
    }
    /// Peint le fond à part, à la vraie taille de la fenêtre.
    pub fn cuire(&mut self) {
        self.cuisson += 1;
        if self.en_cuisson || self.dim.0 < 2.0 {
            return; // la suivante partira à la fin de celle-ci
        }
        self.en_cuisson = true;
        let (n, d) = (self.cuisson, self.demande());
        self.voulu = Some(d);
        let photo = self.photo.clone().filter(|p| (p.l, p.h) == d.taille);
        self.messager.faire(move || {
            let lue = if d.ambiance == Ambiance::Papier && photo.is_none() { verre::papier::remplir(d.taille.0, d.taille.1, d.coin).ok().map(Arc::new) } else { None };
            Nouvelle::Cuit(n, fond::preparer(d, lue.as_ref().or(photo.as_ref()).map(|p| &**p), false), lue)
        });
    }
    fn tapisser(&mut self, d: Decor) -> Result<()> {
        let v = self.demande();
        if (d.demande.ambiance, d.demande.sombre, d.demande.jeu) != (v.ambiance, v.sombre, v.jeu) {
            return Ok(()); // le choix a changé pendant ce temps : le bon arrive
        }
        let montrer = |c: &Layer, i: &verre::optique::Image| c.paint(i.l as f32, i.h as f32, 1.0, |p| p.raw(i.l as u32, i.h as u32, i.octets()));
        let c = self.gfx.layer()?;
        montrer(&c, &d.net)?;
        c.stretch()?;
        c.visual.SetSize(Vector2 { X: self.dim.0, Y: self.dim.1 })?;
        self.decor.Children()?.InsertAtTop(&c.visual)?;
        if !self.fonds.is_empty() {
            glass::fade(&c.visual, Some(0.0), 1.0, Duration::from_millis(if self.m.reduced { 1 } else { 220 }), Duration::ZERO)?;
            self.armer(T_FONDU, 300);
        }
        self.fonds.push(c);
        montrer(&self.verre.givre, &d.givre)?;
        self.verre.agrandi = (self.dim.0 / d.givre.l as f32, self.dim.1 / d.givre.h as f32);
        #[cfg(any(test, feature = "scenario"))]
        {
            self.verre.image = d.givre;
        }
        self.verre.net = Derriere { uni: bvr(self.e.t.fond), papiers: vec![Couche { image: Arc::new(d.demi), place: rect(0.0, 0.0, self.dim.0, self.dim.1) }], ..Default::default() };
        self.verre.v = d.demande.verre;
        self.verre.serie += 1;
        self.ourler()?;
        self.eclairer()
    }
    /// Une bande du fond, posée en haut de la page et de plus en plus transparente vers le bas.
    fn ourler(&mut self) -> Result<()> {
        let p = self.page.place;
        let (l, h) = ((p.w - 20.0 * self.k).round().max(1.0), (22.0 * self.k).round());
        let ici = Some((self.verre.serie, rect(p.x, p.y, l, h)));
        if self.ourle == ici || p.w < 2.0 {
            return Ok(());
        }
        self.ourle = ici;
        let (nl, nh) = (l as usize, h as usize);
        let mut px = Vec::with_capacity(nl * nh * 4);
        for y in 0..nh {
            let a = 1.0 - (y as f32 + 0.5) / h;
            let a = a * a * (3.0 - 2.0 * a);
            for x in 0..nl {
                let c = self.verre.net.papier(p.x + x as f32 + 0.5, p.y + y as f32 + 0.5);
                px.extend([c[0] * a, c[1] * a, c[2] * a, 255.0 * a].map(|v| (v + fond::grain(x, y)) as u8));
            }
        }
        self.ourlet.paint(l, h, 1.0, |p| p.raw(nl as u32, nh as u32, &px))?;
        self.ourlet.visual.SetOffset(Vector3 { X: p.x, Y: p.y, Z: 0.0 })
    }
    pub fn eclairer(&mut self) -> Result<()> {
        let App { page, menu, pied, volet, liste, message, aide, verre, e, .. } = self;
        for v in [page, menu, pied, volet, liste, message, aide].into_iter().filter(|v| v.visible) {
            v.eclairer(verre, &e.t)?;
        }
        Ok(())
    }
    /// Un nouveau thème, ou les couleurs de Windows ont changé.
    fn habiller(&mut self) -> Result<()> {
        let avant = self.e.t.sombre;
        self.e.t = self.e.prefs.couleurs();
        crate::fenetre::bordure(self.f, self.e.t.sombre);
        self.eclairage()?;
        if avant != self.e.t.sombre {
            self.esquisser()?;
        }
        self.cuire();
        self.refaire()
    }

    /// Un fond en tout petit, tout de suite : jamais de texte clair sur l'ancien fond clair, ni de fenêtre vide.
    fn esquisser(&mut self) -> Result<()> {
        let d = fond::preparer(self.demande(), self.photo.as_deref(), true);
        self.fonds.clear();
        self.decor.Children()?.RemoveAll()?;
        self.tapisser(d)
    }

    // ---------------------------------------------------------- Mise en place ------

    pub fn bouger(&mut self, x: f32, y: f32) -> Result<()> {
        self.coin = (x, y);
        Ok(()) // le fond est attaché à la fenêtre : rien d'autre ne change
    }
    pub fn tailler(&mut self, l: f32, h: f32, k: f32) -> Result<()> {
        if l < 2.0 || h < 2.0 {
            return Ok(()); // réduite dans la barre des tâches
        }
        let echelle = k != self.k;
        self.k = k;
        self.dim = (l, h);
        self.racine.SetSize(Vector2 { X: l, Y: h })?;
        self.racine.SetClip(&self.gfx.compositor.CreateInsetClip()?)?;
        if echelle {
            self.eclairage()?;
        }
        if self.fonds.is_empty() {
            self.fermer_volet()?;
            self.refaire()?;
            self.esquisser()?;
            self.cuire();
            return Ok(());
        }
        // Pendant qu'on tire le bord : le même fond, étiré. Le bon arrive dès que la main s'arrête.
        for c in &self.fonds {
            c.visual.SetSize(Vector2 { X: l, Y: h })?;
        }
        if let Some(c) = self.verre.net.papiers.first_mut() {
            let (gl, gh) = (c.image.l as f32, c.image.h as f32);
            self.verre.agrandi = (l / gl, h / gh);
            c.place = rect(0.0, 0.0, l, h);
        }
        self.verre.serie += 1;
        self.armer(T_TAILLE, 90);
        self.fermer_volet()?;
        self.refaire()
    }
    fn toile(&self) -> Toile<'_> {
        Toile::nouvelle(&self.e.t, &self.gfx.shared)
    }
    /// Redessine ce qui a changé. Réduite, elle attend le retour.
    pub fn refaire(&mut self) -> Result<()> {
        if self.reduite {
            self.a_refaire = true;
            return Ok(());
        }
        (self.e.t.accent, self.e.t.vif) = if self.e.situation.en_jeu { (self.e.t.jeu, self.e.t.vif_jeu) } else { (self.e.t.bureau, self.e.t.vif_bureau) };
        // Le fond change de couleur avec le mode.
        if self.voulu.is_some_and(|v| v.jeu != self.e.situation.en_jeu) {
            self.cuire();
        }
        let (k, t, m) = (self.k, self.e.t, self.m);
        let (l, h) = (self.dim.0 / k, self.dim.1 / k);
        self.e.etroit = l < 1060.0;
        self.e.haut = h - BANDE;
        let colonne = if self.e.etroit { menu::ETROIT } else { menu::LARGE };
        // Au pixel près : le texte reste net.
        let px = |v: f32| (v * k).round();

        let mut p = self.toile();
        menu::dessiner(&self.e, &mut p, h);
        let d = p.d;
        self.menu.situer(rect(0.0, 0.0, px(colonne), px(h)), false)?;
        self.menu.poser(d, k, &t, &m)?;

        let mut p = self.toile();
        menu::bandeau(&self.e, &mut p, l - colonne, unsafe { IsZoomed(self.f) }.as_bool());
        let d = p.d;
        self.bandeau.situer(rect(px(colonne), 0.0, px(l - colonne), px(BANDE)), false)?;
        self.bandeau.poser(d, k, &t, &m)?;

        // Le bandeau du bas prend sa place sur la page : rien n'est caché derrière lui.
        let mut bas = 0.0;
        let pied = self.e.pied();
        let nouveau = pied.is_some() && !self.pied.visible;
        if let Some(x) = &pied {
            let mut p = self.toile();
            // Aligné sur les cartes de la page.
            let (gauche, lp) = pages::colonne(l - colonne);
            let hp = volets::pied(&mut p, x, lp);
            let d = p.d;
            self.pied.situer(rect(px(colonne + gauche), px(h - 16.0 - hp), px(lp), px(hp)), false)?;
            self.pied.poser(d, k, &t, &m)?;
            bas = hp + 28.0;
        }
        if pied.is_none() != !self.pied.visible {
            self.pied.montrer(pied.is_some())?;
        }

        let mut p = self.toile();
        pages::dessiner(&self.e, &mut p, l - colonne);
        let d = p.d;
        self.page.situer(rect(px(colonne), px(BANDE), px(l - colonne), px(h - BANDE - bas)), true)?;
        self.page.poser(d, k, &t, &m)?;
        self.ourler()?;
        // Une page qui raccourcit un instant, le temps d'une lecture, ne perd pas l'endroit regardé : elle y revient en rallongeant.
        let voulu = self.a_retrouver.unwrap_or(self.page.defile);
        self.defiler(voulu, false)?;
        self.a_retrouver = (voulu > self.page.defile + 1.0).then_some(voulu);

        self.poser_volet()?;
        self.poser_liste()?;
        if self.message.visible {
            self.poser_message()?;
        }
        self.eclairer()?;
        if nouveau {
            let p = self.pied.place;
            self.pied.eclore((p.w / 2.0, p.h), &m)?;
        }
        self.viser()?;
        self.montrer_focus()
    }
    fn poser_volet(&mut self) -> Result<()> {
        let Some(v) = self.ouvert else { return Ok(()) };
        let (k, t, m) = (self.k, self.e.t, self.m);
        let mut p = self.toile();
        match v {
            Volet::Apparence => volets::apparence(&self.e, &mut p),
            Volet::Profils(q) => volets::profils(&self.e, &mut p, q, (self.ancre.w / k).max(224.0), self.dim.1 / k),
            Volet::Resolutions(n) => volets::resolutions(&self.e, &mut p, n, self.dim.1 / k),
            Volet::Fiche => volets::fiche(&self.e, &mut p, self.dim.0 / k, self.dim.1 / k),
        }
        let mut d = p.d;
        let dedans = d.dedans.take();
        let (l, h) = (d.taille.0 * k, d.taille.1 * k);
        let marge = 8.0 * k;
        let x = (if v == Volet::Apparence { self.ancre.right() - l } else { self.ancre.x }).clamp(marge, (self.dim.0 - l - marge).max(marge));
        let mut y = self.ancre.bottom() + 5.0 * k;
        if y + h > self.dim.1 - marge {
            y = (self.ancre.y - h - 5.0 * k).max(marge).min(y);
        }
        let (x, y) = if v == Volet::Fiche { ((self.dim.0 - l) / 2.0, ((self.dim.1 - h) / 2.0).max(marge)) } else { (x, y) };
        let (x, y) = (x.round(), y.round());
        self.volet.situer(rect(x, y, l, h), false)?;
        self.volet.poser(d, k, &t, &m)?;
        self.dedans.montrer(dedans.is_some())?;
        if let Some((r, d)) = dedans.map(|x| *x) {
            self.dedans.origine = (x, y);
            self.dedans.situer(rect(x, (y + r.y * k).round(), l, (r.h * k).round()), true)?;
            self.dedans.poser(d, k, &t, &m)?;
        }
        self.defiler_vue(Quoi::Dedans, self.dedans.defile, false)
    }
    /// Le menu ouvert, sous son bouton.
    fn poser_liste(&mut self) -> Result<()> {
        let Some(a) = self.menu_de else { return Ok(()) };
        let (k, t, m) = (self.k, self.e.t, self.m);
        let mut p = self.toile();
        volets::liste(&mut p, &self.e.menu, a.w / k, self.dim.1 / k);
        let d = p.d;
        let (l, h) = (d.taille.0 * k, d.taille.1 * k);
        let marge = 8.0 * k;
        let x = (a.right() - l).max(a.x.min(self.dim.0 - l - marge)).max(marge);
        let mut y = a.bottom() + 5.0 * k;
        if y + h > self.dim.1 - marge {
            y = (a.y - h - 5.0 * k).max(marge).min(y);
        }
        self.liste.situer(rect(x.round(), y.round(), l, h), false)?;
        self.liste.poser(d, k, &t, &m)
    }
    fn ouvrir_liste(&mut self, v: Vec<crate::onglets::Choix>, ancre: Rect) -> Result<()> {
        if self.menu_de == Some(ancre) {
            return self.fermer_liste();
        }
        (self.e.menu, self.menu_de) = (v, Some(ancre));
        self.poser_liste()?;
        self.liste.visible = true;
        self.liste.eclairer(&self.verre, &self.e.t)?;
        let p = self.liste.place;
        self.liste.eclore(((ancre.cx() - p.x).clamp(0.0, p.w), if p.y > ancre.y { 0.0 } else { p.h }), &self.m)?;
        self.avant_liste = self.focus.take();
        self.montrer_focus()?;
        self.viser()
    }
    /// La question qui attendait, si la personne est toujours là où elle l'a demandée.
    fn poser_question(&mut self) -> Result<()> {
        let Some((p, f)) = self.question_attend.take().filter(|x| x.0 == self.e.page && self.ouvert.is_none()) else { return Ok(()) };
        // « Je regarde... » n'est plus vrai.
        self.taire()?;
        self.montrer_fiche(f)?;
        self.fiche_de = p;
        Ok(())
    }
    fn laisser_question(&mut self, f: &crate::choix::Fiche) -> Result<()> {
        self.dire(&tf("Question laissée de côté : %1", &[&f.titre]))
    }
    fn fermer_liste(&mut self) -> Result<()> {
        self.fermer_menu()?;
        self.poser_question()
    }
    /// Le menu seul : autre chose va s'ouvrir, ou se faire.
    fn fermer_menu(&mut self) -> Result<()> {
        if self.menu_de.take().is_some() {
            self.liste.montrer(false)?;
            self.focus = self.avant_liste.take();
            self.montrer_focus()?;
            return self.viser();
        }
        Ok(())
    }
    pub fn ouvrir_volet(&mut self, v: Volet, ancre: Rect) -> Result<()> {
        if self.ouvert == Some(v) {
            return self.fermer_volet();
        }
        (self.ouvert, self.ancre) = (Some(v), ancre);
        self.volet_numero += 1;
        self.poser_volet()?;
        self.volet.visible = true;
        self.volet.eclairer(&self.verre, &self.e.t)?;
        let p = self.volet.place;
        let fiche = v == Volet::Fiche;
        self.voile.SetIsVisible(fiche)?;
        let depuis = if fiche { (p.w / 2.0, p.h / 2.0) } else { ((ancre.cx() - p.x).clamp(0.0, p.w), if p.y > ancre.y { 0.0 } else { p.h }) };
        self.volet.eclore(depuis, &self.m)?;
        self.focus = None;
        self.montrer_focus()?;
        self.viser()
    }
    pub fn fermer_volet(&mut self) -> Result<()> {
        self.fermer_menu()?;
        self.question_attend = None;
        if self.ouvert == Some(Volet::Fiche) && matches!(self.e.saisie, Some(Champ::Libre(_))) {
            self.e.saisie = None;
            self.arreter(T_CURSEUR);
        }
        if self.ouvert.take().is_some() {
            self.volet.montrer(false)?;
            self.dedans.montrer(false)?;
            self.voile.SetIsVisible(false)?;
            self.focus = None;
            self.montrer_focus()?;
            return self.viser();
        }
        Ok(())
    }
    pub fn dire(&mut self, s: &str) -> Result<()> {
        if s.is_empty() {
            return Ok(());
        }
        self.texte_message = s.into();
        self.change = true;
        self.message.visible = true;
        self.poser_message()?;
        self.message.eclairer(&self.verre, &self.e.t)?;
        let p = self.message.place;
        self.message.eclore((p.w / 2.0, p.h), &self.m)?;
        self.message_attend = self.reduite;
        self.armer(T_MESSAGE, duree(s));
        Ok(())
    }
    /// Ce que disait la bulle ne vaut plus.
    pub fn taire(&mut self) -> Result<()> {
        self.arreter(T_MESSAGE);
        self.message_attend = false;
        self.texte_message.clear();
        self.change = true;
        self.message.montrer(false)
    }
    fn poser_message(&mut self) -> Result<()> {
        let (k, t, m) = (self.k, self.e.t, self.m);
        let mut p = self.toile();
        let page = self.page.place;
        volets::bulle(&mut p, &self.texte_message, 14.0, (page.w / k - 120.0).min(620.0));
        let d = p.d;
        let (l, h) = (d.taille.0 * k, d.taille.1 * k);
        self.message.situer(rect((page.cx() - l / 2.0).round(), (page.bottom() - h - if self.pied.visible { 6.0 } else { 22.0 } * k).round(), l, h), false)?;
        self.message.poser(d, k, &t, &m)
    }
    fn aider(&mut self, n: Option<(Quoi, usize)>) -> Result<()> {
        self.aider_pour(n, false)
    }
    /// `clavier` : la bulle se pose sous l'élément, et tout de suite ; sinon, sous la souris.
    fn aider_pour(&mut self, n: Option<(Quoi, usize)>, clavier: bool) -> Result<()> {
        self.aide_de = None;
        let s = n.and_then(|(q, n)| self.vue(q).dessin.zones.get(n)).map(|z| z.aide.clone()).filter(|s| !s.is_empty() && self.appui.is_none());
        let Some(s) = s else {
            self.arreter(T_AIDE);
            return if self.aide.visible { self.aide.montrer(false) } else { Ok(()) };
        };
        let (k, t, m) = (self.k, self.e.t, self.m);
        let mut p = self.toile();
        volets::bulle(&mut p, &s, 12.5, 340.0);
        let d = p.d;
        let (l, h) = (d.taille.0 * k, d.taille.1 * k);
        self.aide_de = n.map(|n| (n, clavier));
        let (cx, dessous, dessus) = match self.zone(n).filter(|_| clavier).map(|z| z.r).zip(n) {
            Some((r, (q, _))) => {
                let r = self.vue(q).rect_ecran(r);
                ((r.left + r.right) as f32 / 2.0, r.bottom as f32 + 6.0 * k, r.top as f32 - 6.0 * k)
            }
            None => (self.souris.0, self.souris.1 + 22.0 * k, self.souris.1 - 12.0 * k),
        };
        let x = (cx - l / 2.0).clamp(6.0, (self.dim.0 - l - 6.0).max(6.0));
        let y = if dessous + h > self.dim.1 - 6.0 { (dessus - h).max(6.0) } else { dessous };
        let suit = self.aide.visible;
        self.aide.visible = true;
        self.aide.situer(rect(x.round(), y.round(), l, h), false)?;
        self.aide.poser(d, k, &t, &m)?;
        self.aide.eclairer(&self.verre, &t)?;
        match (suit, clavier) {
            (true, _) => Ok(()),
            (false, true) => self.aide.montrer(true),
            _ => self.aide.eclore((l / 2.0, 0.0), &m),
        }
    }

    // -------------------------------------------------------- Défilement ------

    fn course(&self, q: Quoi) -> f32 {
        let v = self.vue(q);
        (v.dessin.taille.1 * self.k - v.place.h).max(0.0)
    }
    /// La barre de défilement : sa hauteur, et celle où elle se promène.
    fn barre(&self, q: Quoi) -> (f32, f32) {
        let v = self.vue(q).place;
        let h = (v.h * v.h / (v.h + self.course(q))).max(36.0 * self.k).min(v.h);
        (h, v.h - h)
    }
    pub fn defiler(&mut self, y: f32, doux: bool) -> Result<()> {
        self.defiler_vue(Quoi::Page, y, doux)
    }
    fn defiler_vue(&mut self, q: Quoi, y: f32, doux: bool) -> Result<()> {
        let c = self.course(q);
        let y = y.clamp(0.0, c).round();
        let change = y != self.vue(q).defile;
        let ressort = if doux && !self.m.reduced { self.m.follow() } else { None };
        self.vue_mut(q).defiler(y, ressort)?;
        if q == Quoi::Page {
            self.a_retrouver = None;
        }
        let (v, (h, reste)) = (self.vue(q).place, self.barre(q));
        // Dans la petite fenêtre, la barre bouge avec elle.
        let o = self.vue(q).origine;
        let r = rect(v.right() - 13.0 * self.k - o.0, v.y - o.1 + (reste - 6.0 * self.k).max(0.0) * y / c.max(1.0), 6.0 * self.k, h);
        let teinte = self.e.t.texte.alpha(if self.tire.is_some_and(|t| t.0 == q) { 0.42 } else { 0.24 });
        let a = if q == Quoi::Page { &mut self.ascenseur } else { &mut self.ascenseur_dedans };
        if c > 0.0 {
            a.couleurs(teinte, teinte.alpha(0.0), Duration::ZERO)?;
            a.poser(r, 3.0 * self.k, ressort)?;
        }
        a.montrer(c > 0.0, Duration::ZERO)?;
        if q != Quoi::Page {
            return Ok(());
        }
        glass::fade(&self.ourlet.visual, None, if y > 0.0 { 1.0 } else { 0.0 }, Duration::from_millis(120), Duration::ZERO)?;
        if change {
            self.armer(T_LUMIERE, 24);
        }
        Ok(())
    }
    /// Fait voir un endroit de la page.
    pub fn amener(&mut self, r: Rect) -> Result<()> {
        self.amener_dans(Quoi::Page, r)
    }
    pub fn amener_dans(&mut self, q: Quoi, r: Rect) -> Result<()> {
        let (h, y) = (self.vue(q).place.h, self.vue(q).defile);
        let (a, b) = (r.y * self.k, r.bottom() * self.k);
        let marge = 24.0 * self.k;
        if a < y + marge {
            self.defiler_vue(q, a - marge, true)
        } else if b > y + h - marge {
            self.defiler_vue(q, b - h + marge, true)
        } else {
            Ok(())
        }
    }

    // ------------------------------------------------------------- Souris ------

    pub fn vue(&self, q: Quoi) -> &Vue {
        match q {
            Quoi::Page => &self.page,
            Quoi::Menu => &self.menu,
            Quoi::Bandeau => &self.bandeau,
            Quoi::Pied => &self.pied,
            Quoi::Volet => &self.volet,
            Quoi::Dedans => &self.dedans,
            Quoi::Liste => &self.liste,
        }
    }
    fn vue_mut(&mut self, q: Quoi) -> &mut Vue {
        match q {
            Quoi::Page => &mut self.page,
            Quoi::Menu => &mut self.menu,
            Quoi::Bandeau => &mut self.bandeau,
            Quoi::Pied => &mut self.pied,
            Quoi::Volet => &mut self.volet,
            Quoi::Dedans => &mut self.dedans,
            Quoi::Liste => &mut self.liste,
        }
    }
    pub fn trouver(&self, x: f32, y: f32) -> Option<(Quoi, usize)> {
        if self.menu_de.is_some() {
            return self.liste.viser(x, y).map(|n| (Quoi::Liste, n)); // ce qui est dessous ne réagit plus
        }
        if self.ouvert.is_some() && self.volet.place.contains(x, y) {
            return self.dedans.viser(x, y).map(|n| (Quoi::Dedans, n)).or_else(|| self.volet.viser(x, y).map(|n| (Quoi::Volet, n)));
        }
        [Quoi::Bandeau, Quoi::Menu, Quoi::Pied, Quoi::Page].into_iter().find_map(|q| self.vue(q).viser(x, y).map(|n| (q, n)))
    }
    fn viser(&mut self) -> Result<()> {
        let n = if self.souris.0 < 0.0 { None } else { self.trouver(self.souris.0, self.souris.1) };
        // Un petit panneau ouvert : ce qui est dessous ne réagit plus.
        let n = n.filter(|n| self.ouvert.is_none() || matches!(n.0, Quoi::Volet | Quoi::Dedans | Quoi::Liste));
        if n != self.survol {
            if let Some((q, _)) = self.survol.filter(|s| Some(s.0) != n.map(|n| n.0)) {
                self.vue_mut(q).survoler(None)?;
            }
            self.survol = n;
            // Sur une carte, la bulle suit de rectangle en rectangle sans disparaître entre deux.
            let case = self.zone(n).is_some_and(|z| z.role == Role::Case);
            if !case || !self.aide.visible {
                self.aider(None)?;
            }
            if n.is_some() {
                self.armer(T_AIDE, if case { 40 } else { 600 });
            }
        }
        if let Some((q, i)) = n {
            // Le clic sait toujours où il tombe : seule la lumière attend.
            let allume = (self.roule.is_none() || !matches!(q, Quoi::Page | Quoi::Dedans)).then_some(i);
            self.vue_mut(q).survoler(allume)?;
        }
        Ok(())
    }
    /// Au premier cran : la ligne éclairée s'éteint, et celles qui passent ne s'allument pas.
    fn rouler(&mut self) -> Result<()> {
        self.roule = Some((self.souris, std::time::Instant::now()));
        self.page.survoler(None)?;
        self.dedans.survoler(None)
    }
    /// Une main posée sur la souris la fait trembler pendant qu'elle tourne la molette : un petit mouvement ne compte pas.
    fn encore_roule((de, quand): ((f32, f32), std::time::Instant), a: (f32, f32), k: f32) -> bool {
        quand.elapsed() < Duration::from_millis(180) || (a.0 - de.0).hypot(a.1 - de.1) < 4.0 * k
    }
    pub fn souris(&mut self, x: f32, y: f32) -> Result<()> {
        self.souris = (x, y);
        self.roule = self.roule.filter(|r| Self::encore_roule(*r, (x, y), self.k));
        if let Some((q, depuis, avant)) = self.tire {
            return self.defiler_vue(q, avant + (y - depuis) * self.course(q) / self.barre(q).1.max(1.0), false);
        }
        if let Some((q, n)) = self.appui {
            if self.vue(q).dessin.zones.get(n).is_some_and(|z| z.role == Role::Curseur) {
                return self.glisser(q, n, false);
            }
        }
        self.viser()
    }
    pub fn sortir(&mut self) -> Result<()> {
        self.souris = (-1.0, -1.0);
        if self.appui.is_none() { self.viser() } else { Ok(()) }
    }
    pub fn appuyer(&mut self) -> Result<()> {
        self.focus = None;
        self.montrer_focus()?;
        self.aider(None)?;
        let (x, y) = self.souris;
        if self.menu_de.is_some() && !self.liste.place.contains(x, y) {
            return self.fermer_liste();
        }
        if self.ouvert.is_some() && !self.volet.place.contains(x, y) {
            // Une question attend sa réponse : un clic à côté ne la ferme pas.
            return if self.ouvert == Some(Volet::Fiche) { Ok(()) } else { self.fermer_volet() };
        }
        let q = if self.ouvert.is_none() { Quoi::Page } else { Quoi::Dedans };
        let (v, c) = (self.vue(q).place, self.course(q));
        if self.vue(q).visible && c > 0.0 && self.menu_de.is_none() && x > v.right() - 20.0 * self.k && v.contains(x, y) {
            let (h, reste) = self.barre(q);
            let haut = v.y + reste * self.vue(q).defile / c;
            if y < haut || y > haut + h {
                self.defiler_vue(q, (y - v.y - h / 2.0) * c / reste.max(1.0), true)?;
            }
            self.tire = Some((q, y, self.vue(q).defile));
            return Ok(());
        }
        self.viser()?;
        self.appui = self.survol;
        self.appui_sur = self.zone(self.appui).map(|z| (self.volet_numero, z.action.clone()));
        let champ = self.zone(self.appui).filter(|z| z.role == Role::Champ).map(|z| z.r);
        if self.e.saisie.is_some() && champ.is_none() {
            self.finir_saisie()?;
        }
        let Some((q, n)) = self.appui else { return Ok(()) };
        if self.zone(self.appui).is_some_and(|z| z.role == Role::Curseur) {
            return self.glisser(q, n, false);
        }
        self.vue(q).enfoncer(n, true, &self.m)
    }
    pub fn relacher(&mut self) -> Result<()> {
        if let Some((q, ..)) = self.tire.take() {
            return self.defiler_vue(q, self.vue(q).defile, false);
        }
        let Some((q, n)) = self.appui.take() else { return Ok(()) };
        let avant = self.appui_sur.take();
        self.vue(q).enfoncer(n, false, &self.m)?;
        if self.zone(Some((q, n))).is_some_and(|z| z.role == Role::Curseur) {
            return self.glisser(q, n, true);
        }
        // Sous une petite fenêtre, la page ne répond plus, même à un appui commencé avant elle.
        let volet = matches!(q, Quoi::Volet | Quoi::Dedans | Quoi::Liste);
        let sous = self.trouver(self.souris.0, self.souris.1).filter(|x| x.0 == q);
        let ici = self.zone(sous).map(|z| &z.action);
        let meme = if volet {
            sous == Some((q, n)) && meme_bouton(avant.as_ref(), self.volet_numero, ici)
        } else {
            // Pas son rang : pendant une lecture, les cases de la carte en changent sans arrêt.
            self.ouvert.is_none() && avant.as_ref().zip(ici).is_some_and(|(x, y)| meme_action(&x.1, y))
        };
        if let Some((q, n)) = sous.filter(|_| meme) {
            return self.activer(q, n);
        }
        self.viser()
    }
    fn zone(&self, n: Option<(Quoi, usize)>) -> Option<&Zone> {
        n.and_then(|(q, n)| self.vue(q).dessin.zones.get(n))
    }
    pub fn activer(&mut self, q: Quoi, n: usize) -> Result<()> {
        let Some(z) = self.zone(Some((q, n))).filter(|z| z.actif).cloned() else { return Ok(()) };
        let place = self.vue(q).place;
        let r = z.r.scale(self.k).offset(place.x, place.y - self.vue(q).defile);
        if matches!(z.action, Action::Saisir(_)) {
            let x = (self.souris.0 - r.x) / self.k - avant_champ(&z.action);
            self.agir(z.action, r)?;
            // Le curseur va sous la souris.
            if let Some(s) = self.e.texte_champ().map(|s| s.clone()).filter(|s| !s.is_empty()) {
                self.e.curseur = self.gfx.shared.char_at(&s, 14.0, NORMAL, x.max(0.0));
                self.e.tout_choisi = false;
            }
            return self.refaire();
        }
        self.agir(z.action, r)
    }
    /// Un curseur suit la souris ; `fin` : elle l'a lâché.
    fn glisser(&mut self, q: Quoi, n: usize, fin: bool) -> Result<()> {
        let Some(z) = self.zone(Some((q, n))).filter(|z| z.actif).cloned() else { return Ok(()) };
        let x = (self.souris.0 - self.vue(q).place.x) / self.k;
        self.regler(&z.action, ((x - z.r.x - 9.0) / (z.r.w - 18.0)).clamp(0.0, 1.0), fin)
    }
    pub fn regler(&mut self, a: &Action, part: f32, fin: bool) -> Result<()> {
        match a {
            Action::Verre => {
                let v = (part * 100.0).round() as i64;
                if v != self.e.prefs.verre {
                    self.e.prefs.verre = v;
                    self.cuire();
                    self.refaire()?;
                }
                if fin { self.garder_prefs() } else { Ok(()) }
            }
            Action::TailleLogos => {
                let n = TAILLE.0 + (part * (TAILLE.1 - TAILLE.0) as f32).round() as i64;
                if n != self.e.taille_logos {
                    self.e.taille_logos = n;
                    self.refaire()?;
                }
                if fin { self.logos(Choix::Taille(n)) } else { Ok(()) }
            }
            Action::Curseur(g) if g.page == Page::Batteries => self.deplacer_logos(&g.cle, g.a(part), fin),
            Action::Curseur(g) => {
                let v = g.a(part);
                if v != g.valeur || fin {
                    let (p, cle) = (g.page, g.cle.clone());
                    self.onglet(p, |o, c| o.agir(&cle, &json!({ "valeur": v, "fin": fin }), c))?;
                    self.refaire()?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    pub fn molette(&mut self, crans: f32) -> Result<()> {
        if self.menu_de.is_some() {
            return Ok(());
        }
        if self.ouvert.is_some() {
            self.rouler()?;
            return if self.dedans.visible { self.defiler_vue(Quoi::Dedans, self.dedans.defile - crans * 100.0 * self.k, crans.fract() == 0.0) } else { Ok(()) };
        }
        self.a_rejoindre = None; // la personne va voir ailleurs
        self.aider(None)?;
        self.rouler()?;
        self.defiler(self.page.defile - crans * 100.0 * self.k, crans.fract() == 0.0)
    }

    // ------------------------------------------------------------ Clavier ------

    pub fn viser_clavier(&mut self, q: Quoi, n: usize) -> Result<()> {
        self.focus = Some((q, n));
        self.montrer_focus()
    }
    fn montrer_focus(&mut self) -> Result<()> {
        self.change = true;
        let f = self.focus;
        for q in TOUTES {
            let n = f.filter(|f| f.0 == q).map(|f| f.1);
            self.vue_mut(q).encadrer(n)?;
        }
        // Ce que la page redessinée dit maintenant : pendant une lecture, un rectangle change de taille ou de place.
        let case = self.zone(f).is_some_and(|z| z.role == Role::Case);
        match self.aide_de {
            Some((n, false)) => self.aider(Some(n)),
            Some((_, true)) if !case => self.aider(None),
            _ if case => self.aider_pour(f, true),
            _ => Ok(()),
        }
    }
    pub fn atteignables(&self) -> Vec<(Quoi, usize)> {
        let ordre: &[Quoi] = if self.menu_de.is_some() { &[Quoi::Liste] } else if self.ouvert.is_some() { &[Quoi::Dedans, Quoi::Volet] } else { &[Quoi::Menu, Quoi::Page, Quoi::Pied, Quoi::Bandeau] };
        // Une carte compte des centaines de rectangles : Tab s'y arrête une fois, les flèches s'y promènent.
        let ici = self.focus.filter(|f| self.zone(Some(*f)).is_some_and(|z| z.role == Role::Case));
        let mut vue = false;
        let mut garder = |q: Quoi, n: usize, z: &Zone| z.actif && (z.role != Role::Case || if ici.is_some() { ici == Some((q, n)) } else { !std::mem::replace(&mut vue, true) });
        ordre.iter().filter(|q| self.vue(**q).visible).flat_map(|q| self.vue(*q).dessin.zones.iter().enumerate().map(move |(n, z)| (*q, n, z))).filter(|(q, n, z)| garder(*q, *n, z)).map(|(q, n, _)| (q, n)).collect()
    }
    fn suivant(&mut self, pas: i32) -> Result<()> {
        if self.e.saisie.is_some() {
            self.finir_saisie()?;
        }
        let v = self.atteignables();
        if v.is_empty() {
            return Ok(());
        }
        let ici = self.focus.and_then(|f| v.iter().position(|x| *x == f));
        let n = ici.map_or(if pas > 0 { 0 } else { v.len() - 1 }, |i| (i as i32 + pas).rem_euclid(v.len() as i32) as usize);
        self.focus = Some(v[n]);
        if let Some(z) = self.zone(self.focus).filter(|_| matches!(v[n].0, Quoi::Page | Quoi::Dedans)) {
            let r = z.r;
            self.amener_dans(v[n].0, r)?;
        }
        self.montrer_focus()
    }
    /// Rend vrai si la touche a servi.
    pub fn touche(&mut self, v: VIRTUAL_KEY, ctrl: bool, maj: bool, alt: bool) -> Result<bool> {
        match v {
            VK_LEFT if alt => self.agir(Action::Retour, Rect::default())?,
            VK_RIGHT if alt => self.agir(Action::Avancer, Rect::default())?,
            _ if alt => return Ok(false),
            VK_ESCAPE if self.e.essai.is_some() => self.revenir_essai(String::new())?,
            // La petite fenêtre du milieu : Entrée vaut son bouton de droite.
            VK_RETURN if self.ouvert == Some(Volet::Fiche) && self.focus.is_none() && self.e.saisie.is_none() && self.menu_de.is_none() => {
                let n = self.volet.dessin.zones.iter().rposition(|z| z.role == Role::Bouton);
                self.activer(Quoi::Volet, n.unwrap_or(usize::MAX))?;
            }
            VK_F if ctrl && self.ouvert != Some(Volet::Fiche) => {
                if self.e.etroit && self.e.page != Page::Recherche {
                    self.aller(Page::Recherche)?;
                }
                self.agir(Action::Saisir(Champ::Recherche), Rect::default())?;
            }
            VK_TAB => self.suivant(if maj { -1 } else { 1 })?,
            VK_ESCAPE => {
                if self.menu_de.is_some() {
                    self.fermer_liste()?;
                } else if self.ouvert == Some(Volet::Fiche) && self.e.fiche.fixe {
                    return Ok(true);
                } else if self.ouvert.is_some() {
                    self.fermer_volet()?;
                } else if self.e.saisie.is_some() {
                    if self.e.texte_champ().is_some_and(|s| !s.is_empty()) {
                        self.ecrire(String::new(), 0)?;
                    } else {
                        self.finir_saisie()?;
                    }
                } else {
                    self.focus = None;
                    self.montrer_focus()?;
                }
            }
            _ if self.e.saisie.is_some() => return self.touche_champ(v, ctrl),
            VK_RETURN | VK_SPACE => {
                let Some((q, n)) = self.focus else { return Ok(false) };
                let case = self.zone(self.focus).filter(|z| z.role == Role::Case).map(|z| (z.nom.clone(), z.r));
                self.activer(q, n)?;
                // Entré dans un dossier : le clavier repart du premier rectangle. Rien n'a changé : il reste où il est.
                if case.is_some() && self.zone(self.focus).map(|z| (z.nom.clone(), z.r)) != case {
                    self.premiere_case();
                }
                // Le dessin a pu changer : le cadre reste sur le même rang s'il existe encore.
                self.focus = self.focus.filter(|f| f.1 < self.vue(f.0).dessin.zones.len());
                self.montrer_focus()?;
            }
            VK_LEFT | VK_RIGHT if self.zone(self.focus).is_some_and(|z| z.role == Role::Curseur) => {
                let a = self.zone(self.focus).map(|z| z.action.clone());
                let pas = if v == VK_LEFT { -1.0 } else { 1.0 };
                match a {
                    Some(Action::Curseur(g)) => {
                        let v = (g.valeur + pas as i64 * g.pas.max(1)).clamp(g.mini, g.maxi);
                        let part = (v - g.mini) as f32 / (g.maxi - g.mini).max(1) as f32;
                        self.regler(&Action::Curseur(g), part, true)?;
                    }
                    Some(a @ Action::Verre) => self.regler(&a, (self.e.prefs.verre as f32 / 100.0 + pas * 0.05).clamp(0.0, 1.0), true)?,
                    Some(a) => self.regler(&a, ((self.e.taille_logos - TAILLE.0) as f32 + pas) .clamp(0.0, 18.0) / 18.0, true)?,
                    None => {}
                }
            }
            VK_APPS => self.bouton_droit(true)?,
            VK_F10 if maj => self.bouton_droit(true)?,
            VK_BACK => return self.reculer(),
            // Rien n'est encore choisi : la carte se prend là où est la souris, ou au plus gros.
            VK_LEFT | VK_RIGHT if self.focus.is_none() && self.ouvert.is_none() && self.page.dessin.zones.iter().any(|z| z.role == Role::Case) => {
                let ici = self.survol.filter(|n| self.zone(Some(*n)).is_some_and(|z| z.role == Role::Case));
                self.focus = ici.or_else(|| self.page.dessin.zones.iter().position(|z| z.role == Role::Case).map(|n| (Quoi::Page, n)));
                self.aide_de = None;
                self.montrer_focus()?;
            }
            // Sur une carte, le rectangle le plus proche dans ce sens.
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if self.zone(self.focus).is_some_and(|z| z.role == Role::Case) => {
                use crate::fichiers::carte::{voisin, Cadre, Sens};
                let sens = match v {
                    VK_LEFT => Sens::Gauche,
                    VK_RIGHT => Sens::Droite,
                    VK_UP => Sens::Haut,
                    _ => Sens::Bas,
                };
                let Some((q, n)) = self.focus else { return Ok(false) };
                let cases: Vec<(usize, Rect)> = self.vue(q).dessin.zones.iter().enumerate().filter(|z| z.1.role == Role::Case).map(|(i, z)| (i, z.r)).collect();
                let cadres: Vec<Cadre> = cases.iter().map(|(_, r)| Cadre { x: r.x as f64, y: r.y as f64, l: r.w as f64, h: r.h as f64 }).collect();
                let ici = cases.iter().position(|c| c.0 == n).unwrap_or(0);
                if let Some(i) = voisin(&cadres, ici, sens) {
                    self.focus = Some((q, cases[i].0));
                    self.aide_de = None;
                    self.montrer_focus()?;
                    self.amener_dans(q, cases[i].1)?;
                }
            }
            // Les fonds sont en grille : les quatre flèches s'y promènent.
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if self.zone(self.focus).is_some_and(|z| matches!(z.action, Action::Fond(_))) => {
                let pas = match v {
                    VK_LEFT => -1,
                    VK_RIGHT => 1,
                    VK_UP => -(volets::PAR_RANG as i32),
                    _ => volets::PAR_RANG as i32,
                };
                let ou = self.focus.and_then(|(q, n)| Some((q, usize::try_from(n as i32 + pas).ok()?)));
                if self.zone(ou).is_some_and(|z| matches!(z.action, Action::Fond(_))) {
                    self.focus = ou;
                    self.montrer_focus()?;
                }
            }
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT if self.focus.is_none() && self.menu_de.is_none() && self.ouvert == Some(Volet::Fiche) => {
                let pas = if matches!(v, VK_UP | VK_DOWN) { 60.0 * self.k } else { 0.85 * self.dedans.place.h };
                self.defiler_vue(Quoi::Dedans, self.dedans.defile + if matches!(v, VK_UP | VK_PRIOR) { -pas } else { pas }, true)?
            }
            VK_UP | VK_DOWN if self.menu_de.is_some() || self.focus.is_some_and(|f| f.0 != Quoi::Page) => self.suivant(if v == VK_UP { -1 } else { 1 })?,
            VK_UP | VK_DOWN => self.defiler(self.page.defile + if v == VK_UP { -60.0 } else { 60.0 } * self.k, true)?,
            VK_PRIOR | VK_NEXT => self.defiler(self.page.defile + if v == VK_PRIOR { -0.85 } else { 0.85 } * self.page.place.h, true)?,
            VK_HOME => self.defiler(0.0, true)?,
            VK_END => self.defiler(f32::MAX, true)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn touche_champ(&mut self, v: VIRTUAL_KEY, ctrl: bool) -> Result<bool> {
        let (c, tout) = (self.e.curseur, self.e.tout_choisi);
        let Some(s) = self.e.texte_champ().map(|s| s.chars().collect::<Vec<_>>()) else { return Ok(false) };
        let c = c.min(s.len());
        let sans = |a: usize, b: usize| s[..a].iter().chain(&s[b..]).collect::<String>();
        match v {
            VK_BACK if tout => self.ecrire(String::new(), 0)?,
            VK_DELETE if tout => self.ecrire(String::new(), 0)?,
            VK_BACK if ctrl => self.ecrire(sans(0, c), 0)?,
            VK_BACK if c > 0 => self.ecrire(sans(c - 1, c), c - 1)?,
            VK_DELETE if c < s.len() => self.ecrire(sans(c, c + 1), c)?,
            VK_A if ctrl => self.placer(s.len(), true)?,
            VK_V if ctrl => {
                let mot = crate::fenetre::presse_papiers(self.f);
                self.inserer(&mot)?;
            }
            VK_LEFT => self.placer(if tout { 0 } else { c.saturating_sub(1) }, false)?,
            VK_RIGHT => self.placer((c + 1).min(s.len()), false)?,
            VK_HOME => self.placer(0, false)?,
            VK_END => self.placer(s.len(), false)?,
            VK_RETURN if self.e.saisie == Some(Champ::Recherche) => match self.e.trouves.liste.first().copied() {
                Some(n) if self.e.page == Page::Recherche => self.agir(Action::AllerA(n), Rect::default())?,
                _ => self.aller(Page::Recherche)?,
            },
            VK_RETURN if self.e.saisie == Some(Champ::Dpi) => self.autre_dpi()?,
            VK_RETURN if matches!(self.e.saisie, Some(Champ::Libre(_))) => self.dire_champ("entree")?,
            VK_DOWN if self.ouvert.is_none() => {
                // Du champ aux résultats, sans passer par le menu.
                self.finir_saisie()?;
                self.focus = self.page.dessin.zones.iter().position(|z| z.actif && z.role != Role::Champ).map(|n| (Quoi::Page, n));
                self.montrer_focus()?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn placer(&mut self, c: usize, tout: bool) -> Result<()> {
        (self.e.curseur, self.e.tout_choisi, self.e.clignote) = (c, tout, true);
        self.refaire()
    }
    pub fn inserer(&mut self, mot: &str) -> Result<()> {
        let chiffres = self.e.saisie == Some(Champ::Dpi);
        let mot: String = mot.chars().filter(|c| if chiffres { c.is_ascii_digit() } else { !c.is_control() }).take(if chiffres { 6 } else { 80 }).collect();
        let (c, tout) = (self.e.curseur, self.e.tout_choisi);
        let Some(s) = self.e.texte_champ().map(|s| s.chars().collect::<Vec<_>>()) else { return Ok(()) };
        if mot.is_empty() || s.len() > 200 || (chiffres && !tout && s.len() + mot.len() > 6) {
            return Ok(());
        }
        let c = c.min(s.len());
        let (a, b) = if tout { (0, s.len()) } else { (c, c) };
        let neuf = s[..a].iter().collect::<String>() + &mot + &s[b..].iter().collect::<String>();
        self.ecrire(neuf, a + mot.chars().count())
    }
    pub fn ecrire(&mut self, s: String, curseur: usize) -> Result<()> {
        if let Some(x) = self.e.texte_champ() {
            *x = s;
        }
        (self.e.curseur, self.e.tout_choisi, self.e.clignote) = (curseur, false, true);
        if self.e.saisie == Some(Champ::Recherche) {
            let vide = self.e.recherche.trim().is_empty();
            self.e.trouves = recherche::chercher(&self.e.index, &self.e.recherche);
            if !vide && self.e.page != Page::Recherche {
                return self.aller(Page::Recherche);
            }
            if vide && self.e.page == Page::Recherche && !self.e.etroit {
                return self.aller(self.avant_recherche);
            }
        }
        match self.e.saisie {
            Some(Champ::Recherche | Champ::Filtre) => self.defiler(0.0, false)?,
            Some(Champ::Libre(_)) => return self.dire_champ("tape"),
            _ => {}
        }
        self.refaire()
    }
    /// Prévient l'onglet de ce qui se passe dans son champ.
    fn dire_champ(&mut self, quoi: &str) -> Result<()> {
        let Some(Champ::Libre(nom)) = self.e.saisie else { return Ok(()) };
        if nom == volets::PROFIL_NEUF {
            return if quoi == "entree" { self.creer_ici() } else { self.refaire() };
        }
        let p = if self.ouvert == Some(Volet::Fiche) { self.fiche_de } else { self.e.page };
        self.onglet(p, |o, c| o.agir(quoi, &json!(nom), c))?;
        self.refaire()
    }
    /// La recherche connaît aussi ce que les onglets montrent en ce moment.
    fn indexer(&mut self) {
        let Some(d) = &self.e.dossier else { return };
        let r = lire_psd1(&d.catalogue("Recherche.psd1"));
        self.e.index = recherche::completer(&self.e.ecrites, &self.e, &|titre| mot(&r["Mots"][titre]));
    }
    fn finir_saisie(&mut self) -> Result<()> {
        self.e.saisie = None;
        self.arreter(T_CURSEUR);
        self.refaire()
    }

    // ------------------------------------------------------------ Actions ------

    /// Amène à cette ligne de la page et la montre. Faux : elle n'y est pas, ou pas encore.
    fn rejoindre(&mut self, titre: &str) -> Result<bool> {
        let mut suite = self.page.dessin.cmds.iter().skip_while(|c| !matches!(c, Cmd::Texte(s, ..) if s == titre));
        // La ligne entière : son titre, puis ce qui est écrit juste dessous.
        let ou = suite.next().and_then(|c| if let Cmd::Texte(_, r, _) = c { Some(*r) } else { None }).map(|r| {
            let bas = suite.fold(r.y + r.h, |bas, c| match c {
                Cmd::Texte(_, s, _) | Cmd::Riche(_, s, _) if (s.x - r.x).abs() < 1.0 && s.y >= bas - 2.0 && s.y < bas + 8.0 => s.y + s.h,
                _ => bas,
            });
            rect(r.x, r.y, r.w, bas - r.y)
        });
        match ou {
            Some(r) => {
                self.amener(rect(r.x, r.y - 60.0, r.w, r.h + 120.0))?;
                let (x, l) = pages::colonne(self.page.place.w / self.k);
                self.page.reperer(rect(r.x - 12.0, r.y - 8.0, x + l - r.x, r.h + 16.0), &self.e.t)?;
            }
            None => return Ok(false),
        }
        Ok(true)
    }
    pub fn aller(&mut self, p: Page) -> Result<()> {
        self.a_rejoindre = None;
        if p == self.e.page {
            return self.defiler(0.0, true);
        }
        self.e.visites.truncate(self.e.visite + 1);
        self.e.visites.push(p);
        self.e.visite += 1;
        self.montrer_page(p)
    }
    fn montrer_page(&mut self, p: Page) -> Result<()> {
        self.fermer_volet()?;
        if p != Page::Recherche {
            self.avant_recherche = p;
            self.e.recherche.clear();
            self.e.saisie = None;
        } else {
            self.indexer();
            self.e.trouves = recherche::chercher(&self.e.index, &self.e.recherche);
        }
        self.e.filtre.clear();
        self.e.dpi.clear();
        self.e.resultat.clear();
        self.e.page = p;
        self.focus = None;
        self.page.defile = 0.0;
        self.a_retrouver = None;
        if p == Page::Batteries {
            self.lire_batteries();
            self.messager.faire(|| Nouvelle::Autres(batteries::autres()));
        }
        match p {
            Page::Souris => self.lire_souris(),
            Page::Ecrans => self.messager.faire(|| Nouvelle::ecrans()),
            Page::Alimentation | Page::Reglages | Page::Confidentialite | Page::Profils => self.lire_windows(),
            _ => {}
        }
        self.ouvrir_page()?;
        self.refaire()?;
        self.page.entrer(&self.m)
    }
    fn garder_prefs(&mut self) -> Result<()> {
        match self.e.prefs.ecrire(&self.e.fichier_prefs) {
            Ok(()) => Ok(()),
            Err(x) => self.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x])),
        }
    }
    fn apparence(&mut self) -> Result<()> {
        self.garder_prefs()?;
        self.habiller()
    }
    /// Les logos suivent le curseur pendant qu'il glisse.
    fn deplacer_logos(&mut self, id: &str, v: i64, fin: bool) -> Result<()> {
        let neuf = Some((id.to_string(), v));
        if self.e.glisse == neuf && !fin {
            return Ok(());
        }
        self.e.glisse = neuf;
        self.glisse_fin |= fin;
        self.garder_glisse();
        self.refaire()
    }
    /// Une seule écriture à la fois : si le curseur a encore bougé pendant ce temps, la dernière valeur suit.
    fn garder_glisse(&mut self) {
        let (Some((id, v)), Some(d), false) = (self.e.glisse.clone(), self.e.dossier.clone(), self.glisse_en_cours) else { return };
        self.glisse_en_cours = true;
        self.messager.puis(move || {
            let r = batteries::decaler(&d, &id, v);
            std::thread::sleep(Duration::from_millis(50));
            (id, v, r)
        }, |a, lu| {
            a.glisse_en_cours = false;
            let (id, v, r) = lu.unwrap_or_else(|| (String::new(), 0, Err(t("Windows n'a pas répondu."))));
            if r.is_ok() && a.e.glisse != Some((id.clone(), v)) {
                a.garder_glisse();
                return Ok(());
            }
            if r.is_ok() && !a.glisse_fin {
                return Ok(());
            }
            a.glisse_fin = false;
            a.e.relire();
            a.e.glisse = None;
            a.refaire()?;
            let titre = a.e.ecrans.iter().find(|x| x.id == id).map(|x| x.titre.clone()).unwrap_or_default();
            match r {
                Ok(()) => a.dire(&tf("Sur %1 : logos déplacés de %2 pixels.", &[&titre, &v])),
                Err(x) => a.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x])),
            }
        });
    }
    fn logos(&mut self, c: Choix) -> Result<()> {
        let Some(d) = self.e.dossier.clone() else { return Ok(()) };
        // La fenêtre montre le choix tout de suite ; s'il n'a pas pu être gardé, la relecture le remet.
        let mut l = self.e.logos.clone();
        match &c {
            Choix::Afficher(a) => l.0["Actif"] = json!(a),
            Choix::Demarrage(a) => l.0["Demarrage"] = json!(a),
            Choix::Gauche(a) => l.0["Gauche"] = json!(a),
            Choix::Place(id, _, p) => l.placer(id, *p),
            Choix::Prevenir(a) => l.0["Prevenir"] = json!(a),
            Choix::Jeux(a) => l.0["Jeux"] = json!(a),
            Choix::Icones(a) => l.0["Icones"] = json!(a),
            Choix::Raccourcis(a) => l.0["Raccourcis"] = json!(a),
            Choix::Souris(a) => l.0["Souris"] = json!(a),
            Choix::Recherche(a) => l.0["Recherche"] = json!(a),
            Choix::Taille(n) => self.e.taille_logos = *n,
            Choix::Ecran(id, _, a) => l.lister("Masques", id, !a),
            Choix::Barre(id, _, a) => l.lister("BarresCachees", id, !a),
            Choix::Rig(a) => {
                l.0["Rig"] = json!(a);
                self.e.rig = EssaiRig::default();
            }
        }
        self.e.logos = l;
        self.messager.faire(move || Nouvelle::Dit(batteries::appliquer(&d, &c)));
        self.refaire()
    }
    fn ouvrir(&mut self, quoi: &str, cible: String, arguments: String, phrase: String) {
        let quoi = quoi.to_string();
        self.messager.faire(move || Nouvelle::Dit(effet(&format!("ouvrir {cible} {arguments}"), || systeme::ouvrir(&cible, &arguments)).map_or_else(|e| tf("Impossible d'ouvrir %1 : %2", &[&quoi, &e]), |_| phrase)));
    }
    /// `ici` : la place du bouton dans la fenêtre, pour ce qui s'ouvre à côté.
    /// L'onglet montré revient d'un pas. Faux : il n'a rien à reprendre.
    fn reculer(&mut self) -> Result<bool> {
        if self.ouvert.is_some() || self.menu_de.is_some() {
            return Ok(false);
        }
        let mut oui = false;
        self.onglet(self.e.page, |o, c| oui = o.reculer(c))?;
        if oui {
            self.refaire()?;
            self.premiere_case();
            self.montrer_focus()?;
        }
        Ok(oui)
    }
    /// Le clavier était sur une carte qui vient de changer : il repart du plus gros rectangle.
    fn premiere_case(&mut self) {
        if self.focus.is_some_and(|f| f.0 == Quoi::Page) {
            self.focus = self.page.dessin.zones.iter().position(|z| z.role == Role::Case).map(|n| (Quoi::Page, n));
        }
    }
    /// Le bouton droit de la souris, ou la touche Menu : ce que propose ce qui est visé.
    pub fn bouton_droit(&mut self, clavier: bool) -> Result<()> {
        if self.menu_de.is_some() {
            self.fermer_liste()?;
            if self.ouvert.is_some() {
                return Ok(());
            }
        }
        self.aider(None)?;
        let vise = if clavier { self.focus } else { self.survol };
        let Some((z, q)) = vise.and_then(|v| Some((self.zone(Some(v))?.clone(), v.0))) else { return Ok(()) };
        let Some(a) = z.droit.filter(|_| z.actif) else { return Ok(()) };
        let r = self.vue(q).rect_ecran(z.r);
        let ici = if clavier { rect(r.left as f32, r.top as f32, 0.0, 30.0 * self.k) } else { rect(self.souris.0, self.souris.1, 0.0, 0.0) };
        self.agir(a, ici)
    }
    pub fn agir(&mut self, a: Action, ici: Rect) -> Result<()> {
        let systeme_de = |f: HWND, c: u32| {
            let _ = unsafe { PostMessageW(Some(f), WM_SYSCOMMAND, WPARAM(c as usize), LPARAM(0)) };
            Ok(())
        };
        let dossier = self.e.dossier.clone();
        // Pendant un essai ou un changement, rien d'autre ne touche au PC ni aux profils.
        let bloque = matches!(a, Action::Passer(_) | Action::Mode(..) | Action::EmployerProfil(_) | Action::ChoisirProfil(..) | Action::ListeProfils(_) | Action::ListeResolutions(_) | Action::Choisir(..) | Action::RetirerEcran(_) | Action::AutreDpi | Action::Habituelle(_) | Action::RemettreHabituelles | Action::Allumer(..) | Action::VoirProfil(_) | Action::RetourVue | Action::UtiliserVu | Action::Appliquer(_) | Action::AppliquerVu(_) | Action::AppliquerProfil(_) | Action::ReglerWindows(_) | Action::SauverDans(_));
        // Un onglet peut toujours changer ce qu'il montre.
        let bloque = bloque || matches!(&a, Action::Faire(_, quoi, _) if !quoi.starts_with("voir")) || matches!(a, Action::Manette(_) | Action::GHub(_));
        if self.menu_de.is_some() && !matches!(a, Action::Menu(_)) {
            // La personne a choisi autre chose dans ce menu : c'est cela qui compte.
            let q = self.question_attend.take();
            self.fermer_menu()?;
            if let Some((_, f)) = q {
                // Dit après, sinon la phrase de l'autre action la cacherait aussitôt.
                self.agir(a, ici)?;
                return self.laisser_question(&f);
            }
        }
        if bloque && !self.e.libre() {
            return if self.e.occupe { self.dire(&t("Encore un instant : un changement est en cours.")) } else { Ok(()) };
        }
        match a {
            Action::Aller(p) => self.aller(p),
            Action::AllerA(n) => {
                let Some(x) = self.e.index.get(n).cloned() else { return Ok(()) };
                self.aller(x.page)?;
                self.onglet(x.page, |o, c| o.montrer(&x.titre, c))?;
                self.refaire()?;
                self.rejoindre(&x.titre).map(|_| ())
            }
            Action::AllerVers(p, titre) => {
                self.aller(p)?;
                let titre = t(titre);
                if !self.rejoindre(&titre)? {
                    self.a_rejoindre = Some((titre, Instant::now())); // elle attend une lecture de Windows
                }
                Ok(())
            }
            Action::Retour if self.reculer()? => Ok(()),
            Action::Retour | Action::Avancer => {
                let n = if a == Action::Retour { self.e.visite.checked_sub(1) } else { Some(self.e.visite + 1).filter(|n| *n < self.e.visites.len()) };
                let Some(n) = n else { return Ok(()) };
                self.e.visite = n;
                self.montrer_page(self.e.visites[n])
            }
            Action::Reduire => systeme_de(self.f, SC_MINIMIZE),
            Action::Agrandir => systeme_de(self.f, if unsafe { IsZoomed(self.f) }.as_bool() { SC_RESTORE } else { SC_MAXIMIZE }),
            Action::Fermer => {
                let _ = unsafe { PostMessageW(Some(self.f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                Ok(())
            }
            Action::Apparence => {
                // Pour le petit aperçu du fond d'écran.
                let coin = (self.coin.0 as i32, self.coin.1 as i32);
                self.messager.faire(move || Nouvelle::Photo(verre::papier::remplir(360, 220, coin).ok().map(Arc::new)));
                self.ouvrir_volet(Volet::Apparence, ici)
            }
            Action::Theme(v) => {
                self.e.prefs.theme = v;
                self.apparence()
            }
            Action::Fond(v) => {
                self.e.prefs.ambiance = v;
                self.apparence()
            }
            Action::Ouverture(v) => {
                self.e.prefs.ouverture = v;
                self.garder_prefs()?;
                self.refaire()
            }
            Action::ApparenceDepart => {
                self.e.prefs = Prefs { theme: ChoixTheme::Sombre, ambiance: Ambiance::Aube, verre: VERRE_DEPART, ouverture: true };
                self.apparence()
            }
            Action::ListeProfils(m) => self.ouvrir_volet(Volet::Profils(m), ici),
            Action::ChoisirProfil(m, id) => self.choisir_profil(m, id),
            Action::AppliquerProfil(id) => self.appliquer_profil(id, Apres::default()),
            Action::EmployerProfil(id) => self.employer_profil(id),
            Action::Mode(quoi, v) => self.mode_agir(quoi, &v),
            Action::ReglerWindows(v) => self.regler_windows(v),
            Action::Passer(m) => self.passer(m),
            Action::ModifierListe => {
                let Some(d) = dossier else { return self.sans_dossier() };
                self.ouvrir("Config.psd1", "notepad.exe".into(), format!("\"{}\"", d.0.join("Config.psd1").display()), String::new());
                Ok(())
            }
            Action::DemarrerGHub => {
                if self.e.attente_ghub > 0 { Ok(()) } else { self.demarrer_ghub() }
            }
            Action::ReglageWindows(s) => {
                self.ouvrir("Windows", s.into(), String::new(), String::new());
                Ok(())
            }
            Action::VueBatteries(en_liste) => {
                let Some(d) = dossier else { return self.sans_dossier() };
                let mut o = d.options();
                o["VueBatteries"] = json!(if en_liste { "Liste" } else { "Cartes" });
                self.e.en_liste = en_liste;
                if let Err(x) = d.ecrire("options.json", &o) {
                    self.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x]))?;
                }
                self.refaire()
            }
            Action::Actualiser => {
                self.lire_batteries();
                self.messager.faire(|| Nouvelle::Autres(batteries::autres()));
                Ok(())
            }
            Action::Logos(c) => self.logos(c),
            Action::Manette(g) => self.manette(g),
            Action::GHub(g) => self.sans_ghub(g),
            Action::EssayerRig => {
                let Some(d) = dossier else { return self.sans_dossier() };
                self.e.rig = EssaiRig { etat: "attente".into(), ..Default::default() };
                // Le bouton attend toujours une réponse, même celle d'une lecture arrêtée brusquement.
                self.messager.faire(move || Nouvelle::Rig(prudent(|| batteries::essayer_rig(&d)).unwrap_or_else(|| EssaiRig { etat: "muet".into(), ..Default::default() })));
                self.refaire()
            }
            Action::RigFaux => {
                self.logos(Choix::Rig(false))?;
                self.e.rig.etat = "faux".into();
                self.refaire()
            }
            Action::DetailRig => {
                let Some(d) = dossier else { return self.sans_dossier() };
                self.ouvrir("essai-rig.txt", "notepad.exe".into(), format!("\"{}\"", d.donnee("essai-rig.txt").display()), String::new());
                Ok(())
            }
            Action::Autre(n, maintenant, oui) => {
                let Some(x) = self.e.autres.get(n).cloned() else { return Ok(()) };
                self.messager.faire(move || Nouvelle::Dit(if maintenant { x.ouvrir(oui) } else { x.demarrer(oui) }));
                Ok(())
            }
            Action::Saisir(c) => {
                if self.ouvert != Some(Volet::Fiche) {
                    self.fermer_volet()?;
                }
                self.e.saisie = Some(c);
                let n = self.e.texte_champ().map_or(0, |s| s.chars().count());
                (self.e.curseur, self.e.tout_choisi, self.e.clignote) = (n, n > 0, true);
                self.armer(T_CURSEUR, 530);
                self.refaire()
            }
            Action::ChercherPartout => {
                self.e.recherche = self.e.filtre.trim().to_string();
                self.e.saisie = Some(Champ::Recherche);
                self.e.curseur = self.e.recherche.chars().count();
                self.armer(T_CURSEUR, 530);
                self.aller(Page::Recherche)
            }
            Action::ListeResolutions(n) => self.ouvrir_volet(Volet::Resolutions(n), ici),
            Action::Choisir(p, id, v) => self.choisir(p, id, v),
            Action::RetirerEcran(id) => self.retirer_ecran(id),
            Action::AutreDpi => self.autre_dpi(),
            Action::Habituelle(id) => self.en_faire_l_habituelle(id),
            Action::RemettreHabituelles => self.remettre_habituelles(),
            Action::Allumer(id, oui) => self.allumer_ecran(id, oui),
            Action::SurMesure => {
                // L'écran du menu d'où vient ce clic.
                let id = match self.ouvert {
                    Some(Volet::Resolutions(n)) => self.e.ecrans.get(n).map(|e| e.id.clone()).unwrap_or_default(),
                    _ => return Ok(()),
                };
                self.fermer_volet()?;
                self.onglet(Page::CarteGraphique, |o, c| o.agir("sm-ouvrir", &json!(id), c))?;
                self.refaire()
            }
            Action::VoirProfil(id) => self.voir(id),
            Action::RetourVue => {
                let id = mot(&self.e.profil_actif()["Id"]);
                self.voir(id)
            }
            Action::UtiliserVu => self.utiliser_vu(),
            Action::AnnulerAttente => {
                self.e.oublier();
                self.taire()?;
                self.refaire()
            }
            Action::Appliquer(ensuite) => self.appliquer(ensuite.map(|a| *a), false),
            Action::AppliquerVu(ensuite) => self.appliquer(ensuite.map(|a| *a), true),
            Action::Abandonner(ensuite) => {
                self.fermer_volet()?;
                self.e.oublier();
                self.refaire()?;
                self.agir(*ensuite, ici)
            }
            Action::GarderEssai => self.garder_essai(),
            Action::RevenirEssai => self.revenir_essai(String::new()),
            Action::Sauver => {
                let lignes = self.e.a_sauver.iter().map(|c| c.ligne()).collect();
                self.montrer_fiche(crate::choix::Fiche { titre: t("Sauvegarder dans un profil"), texte: t("Le profil choisi remettra ce réglage à chaque passage dans son mode."), lignes, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], sauver: true, ..Default::default() })
            }
            Action::SauverDans(id) => self.sauver_dans(id),
            Action::OublierResultat => {
                self.e.resultat.clear();
                self.refaire()
            }
            Action::FermerVolet => {
                self.e.nouveau = None;
                self.fermer_volet()
            }
            Action::Faire(p, quoi, v) => {
                self.appel = ici;
                self.onglet(p, |o, c| o.agir(&quoi, &v, c))?;
                self.appel = Rect::default();
                self.refaire()
            }
            Action::Menu(v) => self.ouvrir_liste(v, ici),
            Action::Feuille(n) => {
                self.e.fiche.ouverte = n;
                self.dedans.defile = 0.0;
                self.refaire()
            }
            Action::Verre | Action::TailleLogos | Action::Curseur(_) => Ok(()),
        }
    }
    fn sans_dossier(&mut self) -> Result<()> {
        self.dire(&t("Je ne trouve pas le dossier d'Opti Monor à côté de cette version."))
    }
}

/// La 1.11.3 garde les profils en mémoire tant qu'elle est ouverte.
pub fn ouverte_ailleurs() -> bool {
    !crate::automatique::principale() && !A_BLANC.load(std::sync::atomic::Ordering::Relaxed) && (systeme::verrou_pris("OptiMonor.Application") || systeme::verrou_pris("Local\\OptiMonor.Application"))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn la_lumiere_attend_la_souris() {
        let (avant, tout_de_suite) = (std::time::Instant::now() - Duration::from_secs(1), std::time::Instant::now());
        assert!(App::encore_roule(((10.0, 10.0), avant), (12.0, 11.0), 1.0), "un tremblement");
        assert!(App::encore_roule(((10.0, 10.0), tout_de_suite), (300.0, 11.0), 1.0), "la molette vient de tourner");
        assert!(!App::encore_roule(((10.0, 10.0), avant), (30.0, 10.0), 1.0));
    }
    /// Sur la page : ce qui a bougé sans changer de cible répond toujours ; ce qui a pris sa place, non.
    #[test]
    fn un_appui_sur_la_page() {
        let case = |chemin: &str, taille: u64| Action::faire(Page::Fichiers, "voir menu", serde_json::json!({ "chemin": chemin, "nom": "x", "taille": taille, "fichiers": taille / 7 }));
        assert!(meme_action(&case("C:\\a", 1), &case("C:\\a", 900)) && !meme_action(&case("C:\\a", 1), &case("C:\\b", 1)));
        let aller = |c: &str| Action::faire(Page::Fichiers, "voir aller", c);
        assert!(meme_action(&aller("C:\\a"), &aller("C:\\a")) && !meme_action(&aller("C:\\a"), &aller("C:\\b")) && !meme_action(&aller("C:\\a"), &case("C:\\a", 1)));
        // Un interrupteur qui a changé de lui-même ferait l'inverse de ce qui était visé.
        let cocher = |oui: bool| Action::faire(Page::Nettoyage, "voir case", serde_json::json!(["x", oui]));
        assert!(!meme_action(&cocher(true), &cocher(false)));
        let menu = |nom: &str, c: &str| Action::Menu(vec![crate::onglets::Choix::nouveau(nom.into(), false, aller(c))]);
        assert!(meme_action(&menu("12 Go", "C:\\a"), &menu("13 Go", "C:\\a")) && !meme_action(&menu("12 Go", "C:\\a"), &menu("12 Go", "C:\\b")));
    }
    /// Un appui commencé sur une petite fenêtre ne vaut pas pour une autre, même si ses boutons sont au même endroit.
    #[test]
    fn un_appui_reste_sur_son_bouton() {
        let jeter = |n: &str| Action::faire(Page::Fichiers, "jeter", n);
        let sur = (4, jeter("a"));
        assert!(meme_bouton(Some(&sur), 4, Some(&jeter("a"))));
        assert!(!meme_bouton(Some(&sur), 4, Some(&jeter("b"))) && !meme_bouton(Some(&sur), 5, Some(&jeter("a"))));
        // « Annuler » est le même bouton partout : la fenêtre, elle, a changé.
        assert!(!meme_bouton(Some(&(4, Action::FermerVolet)), 5, Some(&Action::FermerVolet)));
        assert!(!meme_bouton(None, 4, Some(&jeter("a"))) && !meme_bouton(Some(&sur), 4, None));
    }
    #[test]
    fn souris_en_veille() {
        use souris::Souris::*;
        assert!([Absente, Muette("x".into()), Ferme].iter().all(muette) && ![Aucune, SansGHub].iter().any(muette), "on ne redemande que si elle peut encore répondre");
        let s = |regardee| [0, 1, 2, 3, 4, 5, 6, u32::MAX].map(|n| patience(n, regardee).as_secs());
        assert_eq!(s(false), [2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(s(true), [2, 4, 8, 8, 8, 8, 8, 8], "sur son onglet, la réponse est attendue");
    }
    #[test]
    fn travail_rate() {
        assert_eq!((prudent(|| 3), prudent(|| -> i32 { panic!("panne voulue par cet essai") })), (Some(3), None));
    }
}
