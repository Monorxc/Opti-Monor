//! La barre : ses îlots, ce qu'ils contiennent, et ce que fait la souris dessus.
use crate::widgets::Widget;
use crate::apercu::Apercu;
use crate::avis::{self, Avis, Clic};
use crate::clavier::windows_et;
use crate::decor::{Accord, Bord, Decor, Theme, BANDE};
use crate::dessin::{self, Img, Morceau, Morceau::*, Ton};
use crate::donnees::*;
use crate::commun::{Commun, Vue};
use crate::etats::Etats;
use crate::fenetres::{self, Entree, Epingle, Geste};
use crate::langue::{anglais, t};
use crate::musique::{self, Musique, Ordre, Piste};
use crate::panneau::{Action, Detail, Panneau};
use crate::place::{avec_le_reste, replier, Element, Regle, Tenue, PAS_MINI};
use crate::recherche::Chercheur;
use crate::reglages::{Champ, Cote, Genre, Reglages};
use crate::surface::{Surface, MARGE};
use crate::{maintenant, noter, plateau, remplacer, systeme, M_PAPIER, T_APERCU, T_FERMER, T_FINIR, T_GUET, T_MENAGE, T_PARTIE, T_RETRAIT, T_SOURIS_VIDE, T_VERRE, T_VOLUME};
use smooth_compose::glass::scale;
use smooth_compose::*;
use smooth_motion::Motion;
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::{rect, Rect};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, VK_A, VK_D, VK_N, VK_S, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::{CompositionBrush, ContainerVisual};
use windows::UI::ViewManagement::UISettings;
use windows_numerics::{Vector2, Vector3};

/// Au bout de chaque îlot.
const BOUT: f32 = 10.0;
/// Les petites icônes près de l'heure.
const PETITES: [Genre; 6] = [Genre::Avis, Genre::Cles, Genre::Micro, Genre::Langue, Genre::Reseau, Genre::Son];
/// Ce que Windows raconte : une fenêtre clignote, une autre passe devant.
pub const FLASH: u32 = 0x8006;
pub const DEVANT: [u32; 2] = [4, 0x8004];
/// À partir de cette hauteur, deux lignes de texte tiennent dans un îlot.
const DEUX_LIGNES: f32 = 46.0;
/// Pareil pour l'heure et la date, plus serrées.
const DEUX_LIGNES_HEURE: f32 = 38.0;
/// `Champ::Fenetres` : les fenêtres s'arrêtent à la barre, ou passent devant elle. Zéro : la barre flotte par-dessus elles.
pub const ARRETEES: i32 = 1;
pub const DEVANT_ELLE: i32 = 2;
/// Une couleur vive choisie par la personne, hors de la liste.
const SIENNE: u32 = u32::MAX;
/// Entre la barre et les bords gauche et droit de l'écran.
const BORD: f32 = 12.0;

pub const COULEURS: [(&str, u32); 9] = [("Selon le mode", 0), ("Bleu", 0x6fb1ea), ("Violet", 0xb79cf5), ("Rose", 0xf59ac4), ("Rouge", 0xf58a8a), ("Orange", 0xff9d5c), ("Jaune", 0xf2cc60), ("Vert", 0x74d99f), ("Blanc", 0xe8ebf2)];

/// Ce qu'il y a sous la souris.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cible {
    Demarrer,
    Rechercher,
    Taches,
    Bureau,
    /// Un bureau virtuel ; le repère entier, quand il est derrière « … ».
    Virtuel(usize),
    Virtuels,
    Programme(usize),
    Avis(usize),
    /// La flèche : les icônes que Windows range derrière la sienne.
    Caches,
    /// « … » : ce qui n'a pas la place sur la barre.
    Reste,
    Rapides,
    Cles,
    Micro,
    Langue,
    /// Le volume : notre propre panneau.
    Son,
    /// Lecture ou suivant, dans l'élément de la musique.
    Musique(Ordre),
    Ilot(Genre),
}

/// Où vont les cases de l'îlot des programmes, en unités.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Plan {
    pub largeur: f32,
    pub cote: f32,
    pub pas: f32,
    /// Position, largeur.
    pub cases: Vec<(f32, f32)>,
}
/// `noms` : largeur du titre de chaque programme, 0 pour aucun. Ce qui manque de place raccourcit d'abord les titres, puis serre les icônes ;
/// au plus serré, les derniers n'ont pas de case : ils passent derrière « … ».
pub fn planifier(noms: &[f32], cote: f32, serre: f32, large: f32, dispo: f32) -> Plan {
    let n = noms.len();
    let debut = BOUT;
    let pas = cote + serre;
    let titre = |l: f32, max: f32| if l > 0.0 && max >= 28.0 { l.min(max) + 9.0 } else { 0.0 };
    let somme = |max: f32, pas: f32| debut + BOUT + noms.iter().map(|l| pas + titre(*l, max)).sum::<f32>();
    let mut max = large;
    while max >= 28.0 && somme(max, pas) > dispo {
        max -= 4.0;
    }
    let pas = if somme(max, pas) > dispo && n > 0 { ((dispo - debut - BOUT) / n as f32).min(pas).max(PAS_MINI.min(pas)) } else { pas };
    let vus = if somme(max, pas) > dispo + 0.5 { ((dispo - debut - BOUT) / pas).max(0.0) as usize } else { n };
    let mut x = debut;
    let cases = noms
        .iter()
        .take(vus)
        .map(|l| {
            let c = (x, pas + titre(*l, max));
            x += c.1;
            c
        })
        .collect();
    let largeur = if vus == 0 { 0.0 } else { x + BOUT };
    Plan { largeur, cote: cote.min(pas - 2.0), pas, cases }
}

/// Un élément de la barre. Sa plaque est transparente : le verre est celui de son îlot.
pub struct Ilot {
    pub genre: Genre,
    pub verre: Glass,
    /// Les couleurs de l'îlot où il est.
    pub accord: Accord,
    boite: ContainerVisual,
    calque: Layer,
    pub morceaux: Vec<Morceau>,
    /// Ses largeurs, normale puis réduite, en pixels ; zéro : rien à montrer.
    larges: (f32, f32),
    /// Ce qui lui a été retiré de chaque côté pour se serrer contre ses voisins, en pixels ; négatif s'il s'en écarte.
    creux: f32,
    /// En pixels, dans la fenêtre de la barre. Largeur zéro : il n'y est pas.
    pub place: Rect,
}

/// Un îlot : le verre qui porte un élément ou plusieurs ; toute la barre quand elle est collée au bord.
pub struct Ile {
    pub verre: Glass,
    pub bord: Bord,
    pub genres: Vec<Genre>,
    pub place: Rect,
    pub accord: Accord,
}
impl Ile {
    fn nouvelle(gfx: &Rc<Gfx>, s: &Surface, dim: (f32, f32), style: Option<&GlassStyle>) -> Result<Ile> {
        let verre = Glass::new(gfx, dim)?;
        let bord = Bord::nouveau(gfx, &verre)?;
        let accord = Accord::default();
        if let Some(style) = style {
            verre.style(style, &accord.palette(Color::WHITE))?;
        }
        s.racine.Children()?.InsertAtBottom(&verre.root)?;
        Ok(Ile { verre, bord, genres: vec![], place: Rect::default(), accord })
    }
}
const RIEN: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

/// Une icône de programme, qui répond à la souris.
pub struct Vignette {
    calque: Layer,
    cote: f32,
    pub taille: f32,
    /// Son icône n'est pas encore là, n'existe pas, ou n'a pas de couleur : elle est peinte avec celles de l'îlot.
    vide: bool,
}

/// Ce que montre une case de programme.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub id: String,
    pub titre: String,
    pub fenetres: usize,
    pub actif: bool,
    pub alerte: bool,
    /// Où en est son travail (`taches`).
    pub avance: crate::taches::Avance,
}

pub struct Barre {
    pub c: Rc<Commun>,
    /// La première, puis une par écran.
    pub numero: usize,
    /// Un réglage a changé ici : les autres barres doivent le suivre.
    pub change: bool,
    /// La place obtenue au bord de l'écran, pendant qu'elle remplace celle de Windows.
    pub prise: remplacer::Prise,
    /// Le jeu qui a fait disparaître la barre.
    pub couverte: isize,
    /// Fractions de cran de la molette pas encore comptées.
    molette: i32,
    pub moniteur: isize,
    pub gfx: Rc<Gfx>,
    pub s: Surface,
    pub style: Option<GlassStyle>,
    pub decor: Decor,
    /// Le fond d'écran a pu changer.
    pub papier_vieux: bool,
    fond: Option<Layer>,
    /// De quoi ce fond a été fait.
    fond_fait: Option<(u32, (i32, i32), (f32, f32))>,
    k_fait: f32,
    /// Les fenêtres des programmes, à l'écran.
    pub dessous: Vec<RECT>,
    pub palette: Palette,
    pub mouvement: Motion,
    pub ilots: Vec<Ilot>,
    pub plan: Plan,
    /// Une case par programme montré : les derniers programmes n'en ont pas quand la place manque.
    pub cases: Vec<Case>,
    /// Ce qui est passé derrière « … », ou en plus court, faute de place.
    pub tenue: Tenue,
    /// Milieu et demi-largeur des cases près de l'heure, puis des boutons de la musique, dans leur élément, en unités.
    pub places_avis: Vec<(f32, f32, Cible)>,
    pub places_musique: Vec<(f32, f32, Cible)>,
    /// Le milieu de chaque numéro.
    places_bureaux: Vec<f32>,
    pub vignettes: HashMap<String, Vignette>,
    boite_icones: ContainerVisual,
    pub panneau: Panneau,
    pub apercu: Apercu,
    pub recherche: Chercheur,
    /// Alt + Tab, seulement quand il est ouvert.
    pub bascule: Option<crate::alttab::Bascule>,
    pub sortie: crate::jeu::Sortie,
    pub demandee: Option<crate::jeu::Demandee>,
    pub reglages: Reglages,
    pub opti: Option<PathBuf>,
    ini: PathBuf,
    pub taille: Profil,
    pub profils: Vec<Profil>,
    pub k: f32,
    pub ecran: RECT,
    /// Coin de la fenêtre de la barre à l'écran, et ses dimensions.
    pub coin: (i32, i32),
    pub dim: (f32, f32),
    pub programmes: Vec<fenetres::Programme>,
    pub entrees: Vec<Entree>,
    pub epingles: Vec<Epingle>,
    pub devant: isize,
    /// Fenêtres qui demandent qu'on les regarde.
    pub alertes: HashSet<isize>,
    pub batteries: Vec<Batterie>,
    pub jeu: bool,
    pub suivi: Arc<systeme::Suivi>,
    pub musique: Rc<Musique>,
    pub piste: Option<Piste>,
    pub pochette: Option<(Arc<Vec<u8>>, Rc<Bitmap>)>,
    pub volume: Option<(f32, Instant)>,
    pub suivi_avis: Rc<avis::Suivi>,
    pub avis: Vec<Avis>,
    /// Celles que Windows range derrière sa flèche.
    pub caches: Vec<Avis>,
    dernier_avis: Option<(String, Instant)>,
    pub etats: Etats,
    images_avis: HashMap<String, (Arc<Vec<u8>>, Rc<Bitmap>)>,
    dessus: Option<usize>,
    pub vise: Option<Cible>,
    appuye: Option<Cible>,
    /// Un jeu ou une vidéo occupe son écran.
    pub cachee: bool,
    /// Elle s'est glissée hors de l'écran, en attendant la souris.
    pub retiree: bool,
    pub repli: crate::repli::Repli,
    /// Le moment de se retirer est déjà compté.
    retrait_compte: bool,
    /// Regards de suite où la souris était au bord.
    au_bord: u32,
    /// Son menu est ouvert.
    pub menu: bool,
    pub iles: Vec<Ile>,
    /// De quoi rendre transparente la plaque d'un élément, et l'échelle où il a été fait.
    clair: Option<(GlassStyle, f32)>,
    /// La couleur vive de la barre.
    accent: Color,
    accord: Accord,
    /// Remplacent la vraie souris, la vraie fenêtre de devant, ce qui est dessous et les programmes pendant un scénario.
    #[cfg(feature = "scenario")]
    pub faux: (Option<(f32, f32)>, Option<isize>, Option<Vec<RECT>>, Option<Vec<fenetres::Programme>>),
}

/// 30/12, ou 12/30 en anglais.
fn jour_mois(h: &SYSTEMTIME) -> String {
    let (a, b) = if anglais() { (h.wMonth, h.wDay) } else { (h.wDay, h.wMonth) };
    format!("{a:02}/{b:02}")
}
/// Sous l'heure : « mer. 30 déc. », ou 30/12/2026.
pub fn date_courte(h: &SYSTEMTIME, chiffres: bool) -> String {
    if chiffres {
        return format!("{}/{}", jour_mois(h), h.wYear);
    }
    let court = |m: &str, n: usize| t(m).chars().take(n).collect::<String>();
    let mois = (h.wMonth as usize).clamp(1, 12) - 1;
    let j = court(JOURS[jour_semaine(h.wYear as i32, h.wMonth as u32, h.wDay as u32)], 3);
    if anglais() { format!("{j}, {} {}", court(MOIS[mois], 3), h.wDay) } else { format!("{j}. {} {}", h.wDay, MOIS_COURTS[mois]) }
}
pub fn pour_cent(v: f32) -> String {
    format!("{}{}", (v * 100.0).round() as i32, if anglais() { "%" } else { " %" })
}
pub fn icone_batterie(genre: &str) -> char {
    match genre {
        "souris" => '\u{E962}',
        "clavier" => '\u{E92E}',
        "casque" => '\u{E7F6}',
        "manette" => '\u{E7FC}',
        "pc" => '\u{E7F8}',
        _ => '\u{E702}',
    }
}
/// La place de l'écran, en pixels.
pub fn en_rect(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// Les écrans, le principal d'abord, puis de gauche à droite.
pub fn ecrans() -> Vec<HMONITOR> {
    unsafe extern "system" fn un(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<HMONITOR>)).push(m);
        true.into()
    }
    let mut v: Vec<HMONITOR> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(un), LPARAM(&mut v as *mut _ as isize)) };
    v.sort_by_key(|m| {
        let i = infos(*m);
        (i.dwFlags & 1 == 0, i.rcMonitor.left)
    });
    v
}
pub fn infos(m: HMONITOR) -> MONITORINFO {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(m, &mut i) };
    i
}
/// Les barres de Windows montrées sur cet écran.
pub fn barres_de_windows(ecran: RECT) -> Vec<RECT> {
    crate::explorateur::barres()
        .into_iter()
        .filter_map(|f| {
            let (h, mut r) = (HWND(f as _), RECT::default());
            let la = unsafe { IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() };
            (la && r.left < ecran.right && r.right > ecran.left && r.top <= ecran.bottom && r.bottom >= ecran.top).then_some(r)
        })
        .collect()
}
/// Ce qui reste à côté d'elles. La place annoncée par Windows ne suffit pas : une barre qui se masque toute seule n'en prend aucune et
/// reviendrait par-dessus la nôtre ; juste après un échange, elle n'est pas encore à jour.
fn a_cote(ecran: RECT, travail: RECT, barres: &[RECT]) -> RECT {
    barres.iter().filter(|b| b.right - b.left > b.bottom - b.top).fold(travail, |mut l, b| {
        let haut = b.bottom - b.top;
        // Masquée, elle est presque toute hors de l'écran : son bord est le plus proche de son milieu.
        if (b.top + b.bottom) / 2 < (ecran.top + ecran.bottom) / 2 {
            l.top = l.top.max(ecran.top + haut);
        } else {
            l.bottom = l.bottom.min(ecran.bottom - haut);
        }
        l
    })
}
/// L'écran entier, la place que Windows y laisse, et son échelle.
fn mesures(m: HMONITOR) -> ((RECT, RECT), f32) {
    #[cfg(feature = "scenario")]
    if let Some((r, k)) = *crate::scenario::ECRAN.lock().unwrap_or_else(|e| e.into_inner()) {
        return ((r, r), k);
    }
    let i = infos(m);
    ((i.rcMonitor, i.rcWork), echelle(m))
}
/// L'échelle de cet écran : 1 pour 100 %.
fn echelle(m: HMONITOR) -> f32 {
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x as f32 / 96.0
}

/// « Effets d'animation », dans les réglages de Windows.
pub fn windows_anime() -> bool {
    UISettings::new().and_then(|u| u.AnimationsEnabled()).unwrap_or(true)
}
fn sans_mouvement(choix: i32, windows: bool) -> bool {
    match choix {
        1 => false,
        2 => true,
        _ => !windows,
    }
}

impl Barre {
    pub fn nouvelle(c: &Rc<Commun>, s: Surface, numero: usize) -> Result<Barre> {
        let gfx = c.gfx.clone();
        let mouvement = Motion::default(); // `accorder_les_mouvements` la règle
        let mut ilots = vec![];
        for genre in Genre::TOUS.into_iter().chain([Genre::Reste]) {
            let verre = Glass::new(&gfx, (1.0, 1.0))?;
            let boite = gfx.compositor.CreateContainerVisual()?;
            let calque = gfx.layer()?;
            boite.Children()?.InsertAtTop(&calque.visual)?;
            verre.content.Children()?.InsertAtTop(&boite)?;
            s.racine.Children()?.InsertAtTop(&verre.root)?;
            ilots.push(Ilot { genre, verre, accord: Accord::default(), boite, calque, morceaux: vec![], larges: (0.0, 0.0), creux: 0.0, place: Rect::default() });
        }
        let boite_icones = gfx.compositor.CreateContainerVisual()?;
        ilots[Genre::Programmes as usize].verre.above.Children()?.InsertAtTop(&boite_icones)?;
        let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
        Ok(Barre {
            c: c.clone(),
            numero,
            change: false,
            prise: Default::default(),
            molette: 0,
            couverte: 0,
            moniteur: 0,
            suivi: c.suivi.clone(),
            musique: c.musique.clone(),
            suivi_avis: c.suivi_avis.clone(),
            etats: Etats::default(),
            caches: vec![],
            dernier_avis: None,
            panneau: Panneau::nouveau(&gfx)?,
            apercu: Apercu::nouveau(&gfx)?,
            recherche: Chercheur::nouveau(&gfx)?,
            bascule: None,
            sortie: Default::default(),
            demandee: None,
            palette: Accord::default().palette(rgb(0x6fb1ea)),
            opti: c.opti.clone(),
            decor: Decor::nouveau(0.0),
            papier_vieux: true,
            fond: None,
            fond_fait: None,
            k_fait: 0.0,
            dessous: vec![],
            reglages: Reglages::lire(crate::lieux::reglages()),
            ini: PathBuf::from(local).join("Programs\\TrayCompact\\TrayCompact.ini"),
            taille: tailles("").0,
            profils: vec![],
            style: None,
            plan: Plan::default(),
            cases: vec![],
            tenue: Tenue::default(),
            places_avis: vec![],
            places_musique: vec![],
            places_bureaux: vec![],
            vignettes: HashMap::new(),
            k: 1.0,
            ecran: RECT::default(),
            coin: (0, 0),
            dim: (1.0, 1.0),
            programmes: vec![],
            entrees: vec![],
            epingles: vec![],
            devant: 0,
            alertes: HashSet::new(),
            batteries: vec![],
            jeu: false,
            piste: None,
            pochette: None,
            volume: None,
            avis: vec![],
            images_avis: HashMap::new(),
            dessus: None,
            vise: None,
            appuye: None,
            cachee: false,
            retiree: false,
            repli: Default::default(),
            retrait_compte: false,
            au_bord: 0,
            menu: false,
            iles: vec![],
            clair: None,
            accent: rgb(0x6fb1ea),
            accord: Accord::default(),
            #[cfg(feature = "scenario")]
            faux: (None, None, None, None),
            gfx,
            s,
            mouvement,
            ilots,
            boite_icones,
        })
    }
    pub fn ilot(&self, g: Genre) -> &Ilot {
        &self.ilots[g as usize]
    }
    pub fn compter(&self, n: usize, ms: u32) {
        unsafe { SetTimer(Some(self.s.f), n, ms, None) };
    }
    pub fn arreter(&self, n: usize) {
        let _ = unsafe { KillTimer(Some(self.s.f), n) };
    }

    // ------------------------------------------------------------ Installer ------

    /// Relire tailles, mode et batteries chez Opti Monor et TrayCompact. Vrai si l'allure change.
    /// La batterie d'un portable est une batterie comme les autres.
    pub fn joindre_pile(&mut self) {
        self.batteries.retain(|b| b.genre != "pc");
        if let Some((pourcent, charge)) = self.etats.pile {
            self.batteries.push(Batterie { nom: t("Ce PC").into(), genre: "pc".into(), pourcent: pourcent as i32, charge, mesure: maintenant() });
        }
    }
    /// Coupés dans Windows, les mouvements le sont ici, sauf si la personne en décide autrement pour la barre.
    pub fn accorder_les_mouvements(&mut self) {
        self.mouvement.reduced = sans_mouvement(self.reglages.de(Champ::Animations), windows_anime());
    }
    pub fn relire(&mut self) -> bool {
        self.accorder_les_mouvements();
        let (actuel, profils) = tailles(&crate::traycompact::reglages(&self.ini));
        let choisi = self.reglages.profil.as_ref().and_then(|n| profils.iter().find(|p| p.nom == *n)).cloned();
        let mut taille = choisi.unwrap_or(actuel);
        if self.reglages.de(Champ::Hauteur) >= 32 {
            taille.barre = self.reglages.de(Champ::Hauteur) as f32;
        }
        let jeu = self.opti.as_ref().is_some_and(|d| d.join("etat.json").is_file());
        if let Some(t) = self.opti.as_ref().and_then(|d| lire(&d.join("Application\\Donnees\\batteries.tsv"))) {
            self.batteries = batteries(&t, maintenant());
        }
        self.joindre_pile();
        let change = taille != self.taille || jeu != self.jeu || self.style.is_none();
        // Les deux couleurs d'Opti Monor : bleu en bureautique, orange en jeu.
        let accent = match COULEURS.get(self.reglages.de(Champ::Couleur) as usize).map_or(SIENNE, |c| c.1) {
            0 => {
                if jeu {
                    0xff8a5b
                } else {
                    0x6fb1ea
                }
            }
            c => c,
        };
        self.accent = if accent == SIENNE { self.reglages.vive() } else { rgb(accent) };
        self.palette = self.accord.palette(self.accent);
        (self.taille, self.profils, self.jeu) = (taille, profils, jeu);
        change
    }
    pub fn relire_epingles(&mut self) {
        self.epingles = if !self.reglages.oui(Champ::Epingles) {
            vec![]
        } else {
            match &self.reglages.epingles {
                Some(e) => e.iter().map(|c| fenetres::epingle(c)).collect(),
                None => self.c.epingles.borrow().clone().unwrap_or_default(),
            }
        };
        self.ranger_entrees();
    }
    fn ranger_entrees(&mut self) {
        self.entrees = fenetres::entrees(&self.programmes, &self.epingles, self.reglages.de(Champ::Noms) == 2);
    }

    /// L'écran où cette barre va.
    pub fn mon_ecran(&self) -> HMONITOR {
        let tous = ecrans();
        let n = if self.reglages.oui(Champ::Tous) { self.numero } else { self.reglages.de(Champ::Ecran) as usize };
        tous.get(n).or(tous.first()).copied().unwrap_or(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) })
    }
    /// La place à réserver au bord de l'écran, en pixels.
    fn besoin(&self) -> i32 {
        if self.sans_place() {
            return 0;
        }
        ((self.taille.barre + 2.0 * self.jour_au_bord()) * self.k).round() as i32
    }
    pub fn collee(&self) -> bool {
        self.reglages.oui(Champ::Colle)
    }
    pub fn se_cache(&self) -> bool {
        self.facon() != crate::repli::RESTE
    }
    /// Les fenêtres agrandies vont jusqu'au bord de l'écran : elle ne leur prend rien.
    pub fn sans_place(&self) -> bool {
        self.se_cache() || self.reglages.de(Champ::Fenetres) != ARRETEES
    }
    /// Les fenêtres passent devant elle.
    pub fn derriere(&self) -> bool {
        self.reglages.de(Champ::Fenetres) == DEVANT_ELLE
    }
    /// Entre la barre et le bord de l'écran, en unités.
    fn jour_au_bord(&self) -> f32 {
        if self.collee() { 0.0 } else { self.reglages.de(Champ::Jour) as f32 }
    }
    /// Entre deux îlots, puis aux deux bouts, en unités.
    fn ecarts(&self) -> (f32, f32) {
        if self.collee() { (4.0, 6.0) } else { (self.reglages.de(Champ::Jour) as f32, BORD) }
    }
    /// Personne ne la voit : ne rien lire ni peindre, tout sera relu au retour.
    pub fn dort(&self) -> bool {
        self.cachee || self.retiree
    }
    /// Chaque minute, pendant qu'elle remplace celle de Windows : les fenêtres s'arrêtent-elles bien à elle ?
    pub fn tenir_la_place(&mut self) {
        if self.sans_place() {
            return;
        }
        let (haut, besoin) = (self.reglages.oui(Champ::Haut), self.besoin());
        remplacer::tenir_la_place(self.s.f, self.moniteur, self.ecran, haut, besoin, &mut self.prise);
    }
    /// Prendre la mesure de l'écran choisi et poser la fenêtre dessus.
    pub fn installer(&mut self) -> Result<()> {
        crate::etape("les écrans");
        let m = self.mon_ecran();
        let ((ecran, travail), k) = mesures(m);
        self.moniteur = m.0 as isize;
        self.s.passer_derriere(self.derriere());
        // À la place de celle de Windows, la barre va jusqu'au bord. À côté, ou pendant que celle de Windows revient, elle se pose sur elle.
        crate::etape("la barre de Windows");
        let libre = if remplacer::actif() && !remplacer::rend() { ecran } else { a_cote(ecran, travail, &barres_de_windows(ecran)) };
        let jour = self.jour_au_bord();
        // Posée à côté de celle de Windows, elle garde de la place pour son ombre ; sinon, rien ne dépasse du bord.
        let dehors = if remplacer::actif() || self.collee() || self.se_cache() { 0.0 } else { MARGE - jour };
        {
            crate::etape("la fenêtre");
            (self.k, self.ecran) = (k, ecran);
            let h = ((MARGE + self.taille.barre + jour + dehors) * self.k).round() as i32;
            let l = libre.right - libre.left;
            let bord = (dehors * self.k).round() as i32;
            let haut = if self.reglages.oui(Champ::Haut) { libre.top - bord } else { libre.bottom - h + bord };
            self.coin = (libre.left, haut);
            self.dim = (l as f32, h as f32);
            self.s.placer(self.coin.0, self.coin.1, l, h);
        }
        let haut = self.reglages.oui(Champ::Haut);
        // Pendant qu'une réglette glisse, les autres fenêtres ne changent pas de taille à chaque image.
        crate::etape("la place");
        if !self.panneau.tient_quelque_chose() {
            let besoin = self.besoin();
            remplacer::reserver(self.s.f, self.ecran, haut, besoin, &mut self.prise);
        }
        crate::etape("le fond d'écran");
        let h = ((BANDE * self.k) as i32).min(self.ecran.bottom - self.ecran.top);
        let bande = if haut { RECT { bottom: self.ecran.top + h, ..self.ecran } } else { RECT { top: self.ecran.bottom - h, ..self.ecran } };
        let (relire, premier) = (std::mem::take(&mut self.papier_vieux), self.style.is_none() && self.fond.is_none());
        let theme = match self.reglages.de(Champ::Theme) {
            0 => Theme::Auto,
            1 => Theme::Clair,
            2 => Theme::Sombre,
            _ => Theme::Sien(self.reglages.fond()),
        };
        self.decor.habiller(theme, !self.reglages.oui(Champ::Transparence));
        self.decor.preparer(bande, haut, self.reglages.de(Champ::Verre) as f32 / 100.0, relire, (self.s.f.0 as isize, M_PAPIER), premier);
        self.dire_vue();
        crate::etape("les îlots");
        for i in &mut self.ilots {
            i.verre.resize_overlay(self.dim.0, self.dim.1)?;
            i.morceaux.clear();
        }
        for i in &self.iles {
            i.verre.resize_overlay(self.dim.0, self.dim.1)?;
        }
        if self.clair.as_ref().is_none_or(|c| c.1 != self.k) {
            let rien = self.gfx.compositor.CreateColorBrushWithColor(glass::ui_color(RIEN))?;
            let clair = GlassStyle::new(&self.gfx, Backdrop::Wallpaper(rien.cast()?), self.k, 0.0)?;
            let pal = Palette { rim: RIEN, tint: (RIEN, RIEN), ..self.palette };
            for i in &self.ilots {
                i.verre.style(&clair, &pal)?;
            }
            self.clair = Some((clair, self.k));
        }
        self.cases.clear();
        // Ce qui dépend seulement de l'échelle de l'écran sert encore : une réglette qu'on fait glisser ne refabrique pas tout.
        if self.style.is_none() || self.k_fait != self.k {
            self.style = Some(GlassStyle::new(&self.gfx, Backdrop::Solid, self.k, 0.55)?);
            self.vignettes.clear();
            (self.k_fait, self.fond) = (self.k, None);
        }
        crate::etape("le fond des îlots");
        self.tapisser()?;
        self.refaire(false)?;
        if self.panneau.ouvert.is_none() {
            self.decor.alleger();
            self.gfx.trim();
        }
        Ok(())
    }

    /// Met le fond d'écran préparé derrière les îlots, et derrière ce qui est ouvert.
    pub fn tapisser(&mut self) -> Result<()> {
        let Some(style) = &mut self.style else { return Ok(()) };
        let cle = (self.decor.serie, self.coin, self.dim);
        let fond = match self.fond.take().filter(|_| self.fond_fait == Some(cle)) {
            Some(f) => f,
            None => self.decor.fond(&self.gfx, (self.coin.0 as f32, self.coin.1 as f32), self.dim)?,
        };
        self.fond_fait = Some(cle);
        // Les panneaux s'accordent à tout ce bord de l'écran ; chaque îlot, à ce qu'il a derrière lui.
        self.accord = self.decor.accorder((self.coin.0 as f32, self.coin.1 as f32), rect(0.0, 0.0, self.dim.0, self.dim.1), Some(self.accord.nuit));
        self.palette = self.accord.palette(self.accent);
        style.backdrop = Backdrop::Wallpaper(fond.brush().cast::<CompositionBrush>()?);
        for i in &mut self.iles {
            i.verre.style(style, &i.accord.palette(self.accent))?;
            i.bord.oublier();
        }
        let Some(style) = &self.style else { return Ok(()) };
        self.fond = Some(fond);
        for p in [&mut self.panneau.p, &mut self.apercu.p, &mut self.recherche.p] {
            if p.ouverte {
                p.tapisser(&self.gfx, &self.decor, style, &self.palette)?;
            }
        }
        self.accorder()?;
        // L'écriture de ce qui est ouvert suit aussi : claire sur un fond devenu sombre.
        self.repeindre_panneau()?;
        if self.recherche.p.ouverte {
            self.peindre_recherche()?;
        }
        if self.apercu.p.ouverte {
            self.repeindre_apercu()?;
        }
        self.eclairer()
    }

    /// Chaque îlot prend les couleurs de ce qu'il a derrière lui, et son écriture est repeinte si elle change.
    fn accorder(&mut self) -> Result<()> {
        let coin = (self.coin.0 as f32, self.coin.1 as f32);
        let mut a_repeindre = vec![];
        for i in self.iles.iter_mut().filter(|i| !i.genres.is_empty()) {
            let mut a = self.decor.accorder(coin, i.place, Some(i.accord.nuit));
            // Sa couleur à lui : celle de son premier élément qui en a une.
            if let Some(c) = i.genres.iter().map(|g| self.reglages.pose(*g).couleur).find(|c| *c > 0) {
                a = a.teinter(rgb(COULEURS[c as usize].1));
            }
            i.accord = a;
            for g in &i.genres {
                let e = &mut self.ilots[*g as usize];
                if e.accord.nuit != a.nuit || (e.accord != a && e.morceaux.is_empty()) {
                    a_repeindre.push(*g);
                }
                e.accord = a;
            }
        }
        for g in a_repeindre {
            match g {
                Genre::Programmes => {
                    self.vignettes.retain(|_, v| !v.vide);
                    self.peindre_programmes()?;
                }
                g => self.peindre_ilot(g as usize)?,
            }
        }
        Ok(())
    }

    /// Dans un îlot à plusieurs, l'élément sous la souris s'éclaire.
    fn fumer(&self, n: usize) -> Result<()> {
        let g = self.ilots[n].genre;
        let seul = !self.collee() && self.iles.iter().any(|i| i.genres == [g]);
        let dessus = self.dessus == Some(n) && !matches!(g, Genre::Programmes | Genre::Avis) && !seul;
        self.ilots[n].verre.smoke(if dessus { self.palette_de(g).track } else { RIEN })
    }
    /// Une fenêtre passe-t-elle sous cet endroit ?
    pub fn couvert(dessous: &[RECT], r: Rect, coin: (f32, f32)) -> bool {
        let (x, y) = (r.x + coin.0, r.y + coin.1);
        dessous.iter().any(|d| (d.left as f32) < x + r.w && d.right as f32 > x && (d.top as f32) < y + r.h && d.bottom as f32 > y)
    }
    /// Calcule la lumière au bord de chaque verre qui a changé, et rappelle tant que quelque chose bouge.
    pub fn eclairer(&mut self) -> Result<()> {
        if self.style.is_none() {
            return Ok(());
        }
        crate::etape("le verre, préparer");
        let anime = !self.mouvement.reduced;
        let (k, serie, pal) = (self.k, self.decor.serie, self.palette);
        let mut encore = false;
        // Pas encore dépliée, mais déjà rappelée : ce n'est plus un trait.
        let trait_de = self.repli.trait_de.filter(|_| self.retiree);
        let appelle = self.appelle();
        let coin = (self.coin.0 as f32, self.coin.1 as f32);
        let (doux, net) = self.decor.vue(coin);
        let mut travaux = vec![];
        let mut neufs = vec![];
        for (n, i) in self.iles.iter_mut().enumerate().filter(|(_, i)| !i.genres.is_empty()) {
            let r = i.verre.target();
            // Repliée, il ne reste que le trait ; il se teinte tant qu'un programme appelle.
            if trait_de.is_some_and(|t| t != n) {
                continue;
            }
            // Elle garde sa couleur tant qu'elle rapetisse : une grande barre sombre ne devient pas blanche d'un coup.
            if trait_de.is_some() && anime && !i.verre.left(Instant::now()).is_zero() {
                encore = true;
                continue;
            }
            let place = if trait_de.is_some() { r.rect } else { i.place };
            i.bord.couvert = Self::couvert(&self.dessous, place, coin);
            encore |= i.bord.voiler(anime);
            let m = if trait_de.is_some() { Decor::matiere_du_trait(&i.accord, appelle.then_some(self.accent)) } else { self.decor.matiere(i.bord.voile, false, &i.accord.palette(self.accent)) };
            if let Some(t) = i.bord.travail(r.rect, r.radius, k, serie, m) {
                neufs.push((n, r.rect, m));
                travaux.push(t);
            }
        }
        crate::etape("le verre, calculer");
        verre::eclairer(travaux, &doux, &net);
        crate::etape("le verre, poser");
        for (n, r, m) in neufs {
            let i = &self.iles[n];
            i.bord.poser(&i.verre, r, &m)?;
        }
        for (_, i) in self.iles.iter_mut().enumerate().filter(|(n, i)| !i.genres.is_empty() && trait_de.is_none_or(|t| t == *n)) {
            encore |= i.bord.suivre(&i.verre, anime)?;
        }
        // Sous les images des fenêtres, un fond uni.
        let images = !self.apercu.cartes().is_empty();
        for (p, uni) in [(&mut self.panneau.p, false), (&mut self.apercu.p, images), (&mut self.recherche.p, false)] {
            if !p.ouverte {
                continue;
            }
            let coin = (p.fenetre.x, p.fenetre.y);
            let r = p.verre.target();
            p.bord.couvert = Self::couvert(&self.dessous, r.rect, coin);
            encore |= p.bord.voiler(anime);
            let m = self.decor.matiere(if uni { 1.0 } else { p.bord.voile }, true, &pal);
            if let Some(t) = p.bord.travail(r.rect, r.radius, k, serie, m) {
                let (doux, net) = self.decor.vue(coin);
                verre::eclairer(vec![t], &doux, &net);
                p.bord.poser(&p.verre, r.rect, &m)?;
            }
            encore |= p.bord.suivre(&p.verre, anime)?;
        }
        if encore {
            self.compter(T_VERRE, 16);
        } else {
            self.arreter(T_VERRE);
        }
        Ok(())
    }

    // -------------------------------------------------------------- Contenu ------

    /// Les batteries choisies par la personne : les mêmes partout.
    pub fn batteries_choisies(&self) -> impl Iterator<Item = &Batterie> {
        self.batteries.iter().filter(|b| !self.reglages.batteries_retirees.contains(&b.nom))
    }
    /// Leurs dessins, pour la barre comme pour la pilule. `une` : seulement la plus basse, quand la place manque.
    pub fn piles(&self, une: bool) -> Vec<Morceau> {
        let mut v = vec![];
        let basse = if une { self.batteries_choisies().min_by_key(|b| (b.charge, b.pourcent)).map(|b| &b.nom) } else { None };
        // Dans une barre petite, l'anneau garde de l'air au-dessus et en dessous.
        let d = (self.taille.barre - 11.0).clamp(24.0, 32.0);
        for b in self.batteries_choisies().filter(|b| basse.is_none_or(|n| *n == b.nom)) {
            let ton = Ton::batterie(b.pourcent, b.charge);
            // La couleur seule ne suffit pas : un éclair en charge, un point d'exclamation quand elle est basse.
            let signe = if b.charge { Some('\u{E945}') } else { matches!(ton, Ton::Mauvais | Ton::Attention).then_some('\u{E8C9}') };
            if !v.is_empty() {
                v.push(Espace(7.0));
            }
            let i = icone_batterie(&b.genre);
            v.push(match self.reglages.de(Champ::Piles) {
                0 => Jauge(b.pourcent, ton, d, signe),
                1 => Dessus(i, b.pourcent, ton, d, signe),
                _ => Rond(i, b.pourcent as f32 / 100.0, if ton == Ton::Texte { Ton::Accent } else { ton }, d - 3.0, signe),
            });
        }
        v
    }

    /// Les images des icônes près de l'heure : combien, et leur place en mémoire (les nôtres et celles reçues).
    pub fn octets_des_avis(&self) -> (usize, usize) {
        (self.images_avis.len(), self.images_avis.values().map(|i| i.0.len() + i.1.bgra.len()).sum())
    }
    /// Le programme et le titre de la fenêtre de devant, sans le nom que le programme répète au bout.
    pub fn titre_de_devant(&self) -> Option<(String, String)> {
        let e = self.entrees.iter().find(|e| e.fenetres.contains(&self.devant))?;
        let nom = self.c.nom(&e.cle, &e.chemin);
        let titre = fenetres::titre(self.devant);
        let court = [" - ", " \u{2013} ", " \u{2014} "].iter().find_map(|s| titre.strip_suffix(&nom)?.strip_suffix(s)).unwrap_or(&titre).trim().to_string();
        Some((nom.clone(), if court == nom { String::new() } else { court }))
    }
    fn contenu_fenetre(&self) -> Vec<Morceau> {
        let Some((nom, titre)) = self.titre_de_devant() else { return vec![] };
        // À gauche, il s'arrête avant les programmes du milieu : un long titre ne les pousse jamais.
        let r = &self.reglages;
        let milieu = r.pose(Genre::Programmes);
        let libre = if r.de(Champ::Centre) == 0 && r.pose(Genre::Fenetre).cote == Cote::Gauche && milieu.cote == Cote::Milieu {
            let (jour, bord) = self.ecarts();
            let a = |c: Cote| r.ilots.iter().filter(move |p| p.cote == c && !matches!(p.genre, Genre::Fenetre | Genre::Programmes)).map(|p| self.ilots[p.genre as usize].place.w / self.k).filter(|l| *l > 0.0).map(move |l| l + jour).sum::<f32>();
            // Le groupe du milieu, au plus large qu'il puisse être de ce côté-ci.
            self.dim.0 / self.k / 2.0 - self.plan.largeur / 2.0 - bord - a(Cote::Gauche) - a(Cote::Milieu) - 2.0 * jour - 2.0 * BOUT
        } else {
            260.0
        }
        .min(360.0);
        let l = (self.gfx.shared.measure(&nom, 12.5, 650, None).0.ceil() + 1.0).min(150.0);
        if libre < 48.0 {
            return vec![];
        }
        let mut v = vec![Texte(nom, 12.5, 650, Ton::Texte, l.min(libre))];
        let reste = libre - l - 10.0;
        if !titre.is_empty() && reste >= 50.0 {
            v.extend([Espace(10.0), Texte(titre, 12.5, 450, Ton::Texte, reste)]);
        }
        v
    }
    /// Tous les programmes de cette barre, sauf ceux qui ont une case : ils sont derrière « … ».
    pub fn en_trop(&self) -> usize {
        if self.reglages.pose(Genre::Programmes).montre { self.entrees.len().saturating_sub(self.cases.len()) } else { 0 }
    }
    /// Les points, et combien de programmes sont derrière.
    fn contenu_reste(&self, combien: usize) -> Vec<Morceau> {
        let attend = self.entrees.iter().skip(self.cases.len()).any(|e| e.fenetres.iter().any(|f| self.alertes.contains(f)));
        let ton = if combien > 0 && attend { Ton::Attention } else { Ton::Texte };
        let mut v = vec![Icone('\u{E712}', 15.0, ton)];
        if combien > 0 {
            v.extend([Espace(5.0), Texte(format!("+{combien}"), 12.0, 600, ton, 0.0)]);
        }
        v
    }
    /// `court` : ce qu'il montre quand la place manque.
    pub fn contenu(&self, g: Genre, court: bool) -> Vec<Morceau> {
        if g == Genre::Reste {
            return if self.tenue.replies.is_empty() && self.en_trop() == 0 { vec![] } else { self.contenu_reste(self.en_trop()) };
        }
        let r = &self.reglages;
        let mot = |m: &str, ton: Ton| Texte(m.into(), 12.0, 600, ton, 0.0);
        let entre = |v: &mut Vec<Morceau>, l: f32| {
            if !v.is_empty() {
                v.push(Espace(l));
            }
        };
        if !r.pose(g).montre {
            return vec![];
        }
        // Une barre haute a des icônes un peu plus grandes.
        let bouton = if self.taille.barre >= 56.0 { 17.0 } else { 15.0 };
        match g {
            Genre::Demarrer => vec![Logo(bouton)],
            Genre::Recherche => vec![Icone('\u{E721}', bouton, Ton::Texte)],
            Genre::Taches => vec![Icone('\u{E7C4}', bouton, Ton::Texte)],
            Genre::Bureau => vec![Icone('\u{E7F4}', bouton, Ton::Texte)],
            Genre::Mode => {
                let mut v = vec![Icone(if self.jeu { '\u{E7FC}' } else { '\u{E821}' }, 15.0, Ton::Accent)];
                if r.oui(Champ::Etat) {
                    v.extend([Espace(7.0), mot(t(if self.jeu { "Jeu" } else { "Bureautique" }), Ton::Texte)]);
                }
                v
            }
            Genre::Programmes => vec![],
            Genre::Heure | Genre::Musique if self.deja(if g == Genre::Heure { Widget::Heure } else { Widget::Musique }) => vec![],
            Genre::Pilule => self.contenu_pilule(),
            Genre::Musique => {
                if let Some((v, _)) = self.volume {
                    return vec![Icone(if v == 0.0 { '\u{E74F}' } else { '\u{E767}' }, 15.0, Ton::Accent), Espace(8.0), Anneau(v, Ton::Accent), Espace(8.0), Fixe(pour_cent(v), 12.0, 600, Ton::Texte, pour_cent(1.0))];
                }
                let Some(p) = &self.piste else { return vec![] };
                let deux = self.taille.barre >= DEUX_LIGNES && !r.oui(Champ::Ligne);
                let cote = (self.taille.barre - 14.0).min(if r.oui(Champ::Ligne) { 26.0 } else { 40.0 });
                let mut m = match &self.pochette {
                    Some((_, b)) => vec![Image(Img(b.clone()), cote)],
                    None => vec![Icone('\u{EC4F}', 16.0, Ton::Accent)],
                };
                if court {
                    m.extend([Espace(10.0), Icone(if p.joue { '\u{E769}' } else { '\u{E768}' }, 14.0, Ton::Texte), Espace(12.0), Icone('\u{E893}', 14.0, Ton::Texte)]);
                    return m;
                }
                if deux && r.de(Champ::Morceau) > 0 {
                    m.extend([Espace(10.0), Double(p.titre.clone(), p.artiste.clone(), false, 170.0), Espace(12.0), Icone(if p.joue { '\u{E769}' } else { '\u{E768}' }, 14.0, Ton::Texte), Espace(12.0), Icone('\u{E893}', 14.0, Ton::Texte)]);
                    return m;
                }
                if r.de(Champ::Morceau) > 0 {
                    m.extend([Espace(8.0), Texte(p.titre.clone(), 12.0, 600, Ton::Texte, 150.0)]);
                }
                if r.de(Champ::Morceau) > 1 && !p.artiste.is_empty() {
                    m.extend([Espace(7.0), Texte(p.artiste.clone(), 11.5, 400, Ton::Pale, 110.0)]);
                }
                m.extend([Espace(8.0), Icone(if p.joue { '\u{E769}' } else { '\u{E768}' }, 12.0, Ton::Texte)]);
                m
            }
            Genre::Systeme => {
                let m = self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner());
                let mut v = vec![];
                for (c, w, n, i, x) in [(Champ::Processeur, Widget::Processeur, "CPU", '\u{E950}', Some(m.cpu)), (Champ::Graphique, Widget::Graphique, "GPU", '\u{E7F4}', m.gpu), (Champ::Memoire, Widget::Memoire, "RAM", '\u{E964}', Some(m.ram))] {
                    let Some(x) = x.filter(|_| r.oui(c) && !self.deja(w)) else { continue };
                    let (nombre, ton) = (format!("{}", (x * 100.0).round() as i32), Ton::charge(x));
                    let texte = Ton::Texte;
                    match r.de(Champ::Mesures) {
                        0 => {
                            entre(&mut v, 5.0);
                            v.push(Pile(n.into(), nombre, texte, 24.0));
                        }
                        1 => {
                            entre(&mut v, 6.0);
                            v.push(Rond(i, x, ton, 25.0, None));
                        }
                        _ => {
                            entre(&mut v, 8.0);
                            v.extend([Anneau(x, ton), Espace(6.0), Texte(n.into(), 10.5, 500, Ton::Pale, 0.0), Espace(4.0), Fixe(pour_cent(x), 12.0, 600, Ton::Texte, pour_cent(1.0))]);
                        }
                    }
                }
                if let Some(e) = m.ecrans.first().filter(|_| r.oui(Champ::Hertz)) {
                    entre(&mut v, 6.0);
                    v.push(Pile("Hz".into(), e.1.to_string(), Ton::Texte, 26.0));
                }
                v
            }
            Genre::Batteries if self.deja(Widget::Batteries) => vec![],
            Genre::Batteries => self.piles(court),
            Genre::Reste => vec![],
            Genre::Avis => {
                let mut v = vec![];
                let ecart = 8.0 * r.de(Champ::Petites) as f32 / 100.0;
                for a in &self.avis {
                    entre(&mut v, ecart);
                    v.push(match self.images_avis.get(&a.id) {
                        Some((_, b)) => Signe(Img(b.clone()), 16.0),
                        None => Icone('\u{ECAA}', 14.0, Ton::Pale),
                    });
                }
                if !self.caches.is_empty() {
                    entre(&mut v, ecart);
                    v.push(Icone(if r.oui(Champ::Haut) { '\u{E70D}' } else { '\u{E70E}' }, 11.0, Ton::Texte));
                }
                v
            }
            Genre::Reseau if self.deja(Widget::Reseau) => vec![],
            Genre::Micro if self.deja(Widget::Micro) => vec![],
            Genre::Reseau => vec![Icone(self.etats.dessin_reseau(), 14.0, Ton::Texte)],
            Genre::Son if self.deja(Widget::Volume) => vec![],
            Genre::Son => vec![Icone(self.etats.dessin_son(), 14.0, Ton::Texte)],
            // Ces trois-là ne se montrent que quand il y a quelque chose à en dire, comme dans Windows.
            Genre::Cles if self.etats.cles.is_empty() => vec![],
            Genre::Cles => vec![Icone('\u{E88E}', 14.0, Ton::Texte)],
            Genre::Micro if self.etats.micro.is_empty() => vec![],
            Genre::Micro => vec![Icone('\u{E720}', 14.0, Ton::Texte)],
            Genre::Fenetre => self.contenu_fenetre(),
            Genre::Bureaux => self.contenu_bureaux(),
            Genre::Langue => crate::materiel::langue(self.devant).map(|l| vec![mot(&l, Ton::Texte)]).unwrap_or_default(),
            Genre::Heure => {
                let h = unsafe { GetLocalTime() };
                let heure = if r.oui(Champ::Secondes) { format!("{:02}:{:02}:{:02}", h.wHour, h.wMinute, h.wSecond) } else { format!("{:02}:{:02}", h.wHour, h.wMinute) };
                let mut v = vec![];
                if r.oui(Champ::Ligne) {
                    if r.oui(Champ::Jourdate) {
                        v.extend([Texte(date_courte(&h, r.de(Champ::Jourdate) == 2), 12.5, 500, Ton::Texte, 0.0), Espace(12.0)]);
                    }
                    v.push(Texte(heure, 13.5, 700, Ton::Texte, 0.0));
                    if r.oui(Champ::Cloche) {
                        v.extend([Espace(10.0), Icone('\u{EA8F}', 14.0, Ton::Texte)]);
                    }
                    return v;
                }
                if r.oui(Champ::Jourdate) && self.taille.barre >= DEUX_LIGNES_HEURE {
                    v.push(Double(heure, date_courte(&h, r.de(Champ::Jourdate) == 2), true, 0.0));
                    if r.oui(Champ::Cloche) {
                        v.extend([Espace(10.0), Icone('\u{EA8F}', 14.0, Ton::Texte)]);
                    }
                    return v;
                }
                if r.oui(Champ::Jourdate) {
                    let j: String = t(JOURS[jour_semaine(h.wYear as i32, h.wMonth as u32, h.wDay as u32)]).chars().take(3).collect();
                    let court = if r.de(Champ::Jourdate) == 2 { jour_mois(&h) } else { format!("{j}{} {}", if anglais() { "" } else { "." }, h.wDay) };
                    v.extend([Texte(court, 11.5, 400, Ton::Pale, 0.0), Espace(7.0)]);
                }
                v.push(Texte(heure, 13.0, 650, Ton::Texte, 0.0));
                if r.oui(Champ::Cloche) {
                    v.extend([Espace(8.0), Icone('\u{EA8F}', 13.0, Ton::Texte)]);
                }
                v
            }
        }
    }

    /// Un numéro par bureau virtuel. Un seul : rien à montrer.
    fn contenu_bureaux(&self) -> Vec<Morceau> {
        let (nombre, ici) = crate::bureaux_ici::etat();
        #[cfg(feature = "scenario")]
        let (nombre, ici) = crate::scenario::bureaux().unwrap_or((nombre, ici));
        if nombre < 2 {
            return vec![];
        }
        let appelle = |n: usize| n != ici && self.alertes.iter().any(|f| crate::bureaux_ici::ailleurs(*f) && crate::bureaux_ici::de(*f) == crate::bureaux::Ou::Sur(n));
        (0..nombre).flat_map(|n| [(n > 0).then_some(Espace(2.0)), Some(Morceau::Numero(n + 1, n == ici, appelle(n)))]).flatten().collect()
    }
    /// La barre le montre elle-même, en élément ou dans la pilule : l'icône de Windows ferait double.
    fn montre_deja(&self, g: Genre) -> bool {
        let pilule = |w| self.reglages.pose(Genre::Pilule).montre && self.reglages.pilule.a(false, w);
        self.reglages.pose(g).montre && (g != Genre::Cles || !self.etats.cles.is_empty()) || g == Genre::Son && pilule(Widget::Volume) || g == Genre::Reseau && pilule(Widget::Reseau)
    }
    /// La pilule le montre déjà : inutile de le voir deux fois.
    pub fn deja(&self, w: Widget) -> bool {
        self.reglages.oui(Champ::PSeul) && self.reglages.pilule.a(false, w) && self.reglages.pose(Genre::Pilule).montre
    }
    pub fn nom_de(&mut self, e: &Entree) -> String {
        self.c.nom(&e.cle, &e.chemin)
    }
    /// Les couleurs d'un îlot : celles de la barre, sauf s'il en a une à lui.
    pub fn palette_de(&self, g: Genre) -> Palette {
        self.ilot(g).accord.palette(match COULEURS[self.reglages.pose(g).couleur as usize].1 {
            0 => self.accent,
            c => rgb(c),
        })
    }
    pub fn refaire_la_langue(&mut self) -> Result<()> {
        if self.reglages.pose(Genre::Langue).montre && !self.dort() { self.refaire(true) } else { Ok(()) }
    }
    pub fn image_avis(&self, id: &str) -> Option<Rc<Bitmap>> {
        self.images_avis.get(id).map(|i| i.1.clone())
    }
    /// Dit ce qui est à l'écran : rien d'autre n'est mesuré.
    pub fn dire_vue(&self) {
        let (r, pilule) = (&self.reglages, self.reglages.pose(Genre::Pilule).montre);
        let ouverte = self.panneau.ouvert == Some(Detail::Ilot(Genre::Pilule));
        let la = |w: Widget| pilule && r.pilule.a(false, w) || ouverte && r.pilule.a(true, w);
        self.c.voir(self.numero, Some(Vue { cachee: self.dort(), jeu: self.cachee, chaleur: la(Widget::Chaleur), systeme: r.pose(Genre::Systeme).montre || la(Widget::Memoire) || la(Widget::Processeur) || la(Widget::Graphique), detail: self.panneau.ouvert == Some(Detail::Ilot(Genre::Systeme)) }));
    }

    /// Repeindre ce qui a changé, puis ranger les îlots. Rien ne bouge si rien n'a changé.
    pub fn refaire(&mut self, doux: bool) -> Result<()> {
        crate::etape("le contenu");
        let mut change = !doux;
        for n in 0..self.ilots.len() {
            let genre = self.ilots[n].genre;
            if matches!(genre, Genre::Programmes | Genre::Reste) {
                continue;
            }
            change |= self.refaire_element(n, doux)?;
        }
        change |= self.refaire_les_deux(!doux)?;
        if change {
            self.ranger(doux)?;
        }
        self.repeindre_panneau()
    }

    /// Relit un élément, et le repeint s'il a changé.
    fn refaire_element(&mut self, n: usize, doux: bool) -> Result<bool> {
        let (k, h) = (self.k, self.taille.barre);
        let g = self.ilots[n].genre;
        let court = self.tenue.reduits.contains(&g);
        let m = self.contenu(g, court);
        // Un îlot n'est jamais plus étroit que haut : une seule icône donne un rond.
        let large = |m: &[Morceau]| match dessin::largeur(m, &self.gfx.shared) {
            0.0 => 0.0,
            l => ((l + 2.0 * BOUT + 2.0).max(h.min(44.0)) * k).round(),
        };
        let l = large(&m);
        // Près de l'heure, l'écart se règle : chacun cède la moitié de ce qui manque ou de ce qui est en trop.
        let creux = if PETITES.contains(&g) && l > 0.0 {
            let (marge, serre) = ((l - dessin::largeur(&m, &self.gfx.shared) * k) / 2.0, self.regle().serre);
            let voulu = (2.0 * marge + serre) * self.reglages.de(Champ::Petites) as f32 / 100.0;
            (marge - (voulu - serre) / 2.0).round()
        } else {
            0.0
        };
        let l = l - 2.0 * creux;
        let larges = if matches!(g, Genre::Musique | Genre::Batteries) {
            let autre = large(&self.contenu(g, !court));
            if court { (autre.max(l), l) } else { (l, autre.min(l)) }
        } else {
            (l, l)
        };
        if m == self.ilots[n].morceaux && larges == self.ilots[n].larges && creux == self.ilots[n].creux && doux {
            return Ok(false);
        }
        let i = &mut self.ilots[n];
        (i.morceaux, i.larges, i.creux) = (m, larges, creux);
        i.place.w = if self.tenue.replies.contains(&g) { 0.0 } else { l };
        self.peindre_ilot(n)?;
        Ok(true)
    }
    /// Où tout doit tenir.
    fn regle(&self) -> Regle {
        let (jour, bord) = self.ecarts();
        // Deux éléments du même îlot ont chacun leur marge : ils se rapprochent un peu.
        let serre = if self.collee() { 0.0 } else { (-7.0 * self.k).round() };
        Regle { dim: self.dim.0, bord: bord * self.k, jour: jour * self.k, serre, uni: self.reglages.oui(Champ::Reunis), centre: self.reglages.de(Champ::Centre) }
    }
    fn elements(&self, large: impl Fn(&Ilot) -> (f32, f32)) -> Vec<Element> {
        self.reglages.ilots.iter().map(|p| (p, large(self.ilot(p.genre)))).map(|(p, l)| Element { genre: p.genre, cote: p.cote, colle: p.colle, large: l.0, petit: l.1, creux: self.ilot(p.genre).creux }).collect()
    }
    /// Choisit ce qui reste sur la barre quand tout n'y tient pas. Vrai si ce choix a changé.
    fn tenir(&mut self, programmes: usize, pas: f32) -> Result<bool> {
        let k = self.k;
        let e = self.elements(|i| if i.genre == Genre::Programmes { (0.0, 0.0) } else { i.larges });
        let reste = ((dessin::largeur(&self.contenu_reste(99), &self.gfx.shared) + 2.0 * BOUT + 2.0) * k).round();
        let serres = |n: usize| ((2.0 * BOUT + pas * n as f32) * k).ceil() + 1.0;
        let t = replier(&e, programmes, &serres, reste, &self.regle());
        let avant = std::mem::replace(&mut self.tenue, t);
        for n in 0..self.ilots.len() {
            let g = self.ilots[n].genre;
            if avant.reduits.contains(&g) != self.tenue.reduits.contains(&g) {
                self.refaire_element(n, true)?;
            }
            if !matches!(g, Genre::Programmes | Genre::Reste) {
                let i = &mut self.ilots[n];
                let l = if self.tenue.reduits.contains(&g) { i.larges.1 } else { i.larges.0 };
                let avant = std::mem::replace(&mut i.place.w, if self.tenue.replies.contains(&g) { 0.0 } else { l });
                // Il revient sur la barre : ce qu'il montre a pu changer pendant ce temps.
                if avant == 0.0 && i.place.w > 0.0 {
                    self.peindre_ilot(n)?;
                }
            }
        }
        Ok((&avant.replies, &avant.reduits) != (&self.tenue.replies, &self.tenue.reduits))
    }
    /// Il est sur la barre, ou derrière « … » : de quoi savoir d'où part son panneau.
    pub fn a_sa_place(&self, g: Genre) -> bool {
        self.ilot(g).place.w > 0.0 || self.tenue.replies.contains(&g) && self.ilot(Genre::Reste).place.w > 0.0
    }
    /// Une autre fenêtre est devant, ou son titre a changé.
    fn refaire_devant(&mut self) -> Result<bool> {
        self.refaire_les_deux(false)
    }
    /// Les programmes, puis le titre de la fenêtre de devant, qui s'arrête avant eux.
    fn refaire_les_deux(&mut self, tout: bool) -> Result<bool> {
        crate::etape("les programmes");
        let p = self.refaire_programmes(tout)?;
        let f = self.refaire_element(Genre::Fenetre as usize, true)? && { self.refaire_programmes(false)?; true };
        Ok(p | f)
    }

    /// Peint un élément, et note où sont ses boutons.
    fn peindre_ilot(&mut self, n: usize) -> Result<()> {
        let (k, h) = (self.k, self.taille.barre);
        let genre = self.ilots[n].genre;
        let pal = self.palette_de(genre);
        let i = &self.ilots[n];
        // Replié faute de place, il n'est pas peint : il le sera en revenant.
        if i.place.w == 0.0 {
            return Ok(());
        }
        let marge = (i.place.w / k - dessin::largeur(&i.morceaux, &self.gfx.shared)) / 2.0;
        i.verre.pin(&i.boite, i.place.w, h * k)?;
        i.calque.paint(i.place.w / k, h, k, |p| dessin::peindre(&i.morceaux, p, marge, &pal))?;
        let mut x = marge;
        // Milieu et demi-largeur de ce qui se clique, dans l'ordre.
        let mut places = vec![];
        for m in &i.morceaux {
            let l = m.largeur(&self.gfx.shared);
            if !matches!(m, Espace(_)) {
                places.push((x + l / 2.0, l / 2.0, matches!(m, Icone(..))));
            }
            x += l;
        }
        match genre {
            Genre::Avis => {
                let nombre = self.avis.len();
                let cible = |c: usize| if c < nombre { Cible::Avis(c) } else { Cible::Caches };
                self.places_avis = places.iter().enumerate().map(|(c, p)| (p.0, p.1, cible(c))).collect();
            }
            Genre::Bureaux => self.places_bureaux = places.iter().map(|p| p.0).collect(),
            Genre::Musique => {
                // Sans la pochette ni le volume : les icônes du bout, lecture puis suivant.
                let debut = places.iter().rposition(|p| !p.2).map_or(places.len(), |d| d + 1);
                let ordres = [Ordre::LecturePause, Ordre::Suivant];
                self.places_musique = if self.volume.is_some() { vec![] } else { places[debut..].iter().zip(ordres).map(|(p, o)| (p.0, p.1, Cible::Musique(o))).collect() };
            }
            _ => {}
        }
        Ok(())
    }
    /// Les programmes prennent la place que les autres îlots laissent. Vrai si leur largeur a changé.
    fn refaire_programmes(&mut self, tout: bool) -> Result<bool> {
        let r = &self.reglages;
        let montre = r.pose(Genre::Programmes).montre;
        let mode = r.de(Champ::Noms);
        let mut cases: Vec<Case> = self
            .entrees
            .iter()
            .map(|e| {
                let actif = e.fenetres.contains(&self.devant);
                let titre = if mode == 2 || (mode == 1 && actif) { e.fenetres.iter().find(|f| **f == self.devant).or(e.fenetres.first()).map(|f| fenetres::titre(*f)).unwrap_or_default() } else { String::new() };
                Case { id: e.id.clone(), titre, fenetres: e.fenetres.len(), actif, alerte: e.fenetres.iter().any(|f| self.alertes.contains(f)), avance: crate::taches::avance(&e.fenetres) }
            })
            .collect();
        let noms: Vec<f32> = cases.iter().map(|c| if c.titre.is_empty() { 0.0 } else { self.gfx.shared.measure(&c.titre, 11.5, 500, None).0.ceil() + 2.0 }).collect();
        let voulu = r.de(Champ::Cote) as f32;
        // Les points sous les programmes ouverts gardent leur place.
        let cote = if voulu >= 14.0 { voulu } else { self.taille.programme() }.min(self.taille.barre - 14.0);
        let (cote, serre, large) = (cote.round(), r.de(Champ::Serre) as f32, r.de(Champ::Large) as f32);
        let plie = self.tenir(if montre { cases.len() } else { 0 }, PAS_MINI.min(cote + serre))?;
        let mut plan = planifier(&noms, cote, serre, large, if montre { self.tenue.libre / self.k } else { f32::MAX });
        cases.truncate(plan.cases.len());
        if !montre {
            plan.largeur = 0.0;
        }
        // Une icône arrivée pendant que la barre était repliée n'est pas encore peinte.
        let peintes = plan.largeur == 0.0 || cases.iter().all(|c| self.vignettes.contains_key(&c.id));
        if !tout && peintes && plan == self.plan && cases == self.cases {
            return Ok(self.refaire_element(Genre::Reste as usize, true)? | plie);
        }
        let large = plan.largeur != self.plan.largeur || tout || plie;
        (self.plan, self.cases) = (plan, cases);
        self.ilots[Genre::Programmes as usize].place.w = (self.plan.largeur * self.k).round();
        self.peindre_programmes()?;
        Ok(self.refaire_element(Genre::Reste as usize, true)? | large)
    }

    /// Les icônes des programmes : un repère sous ceux qui sont ouverts, un fond pour celui qui est devant.
    fn peindre_programmes(&mut self) -> Result<()> {
        let i = &self.ilots[Genre::Programmes as usize];
        if i.place.w == 0.0 {
            return Ok(());
        }
        let (k, h, pal) = (self.k, self.taille.barre, &self.palette_de(Genre::Programmes));
        let (plan, cases, vise) = (&self.plan, &self.cases, self.vise);
        i.verre.pin(&i.boite, i.place.w, h * k)?;
        i.calque.paint(i.place.w / k, h, k, |p| {
            let plein = |x: f32, l: f32| rect(x + 1.0, 4.0, l - 2.0, h - 8.0);
            let rond = 9.0_f32.min((h - 8.0) / 2.0);
            for (n, (c, (x, l))) in cases.iter().zip(&plan.cases).enumerate() {
                let r = plein(*x, *l);
                if c.actif {
                    p.fill(r, rond, pal.raised);
                } else if vise == Some(Cible::Programme(n)) {
                    p.fill(r, rond, pal.track);
                }
                if *l > plan.pas {
                    let t = rect(x + plan.pas - 2.0, 0.0, l - plan.pas - 5.0, h);
                    p.text(&c.titre, t, TextStyle { size: 11.5, weight: 500, align: Align::Left, color: if c.actif { pal.text } else { pal.text.alpha(0.82) }, wrap: false });
                }
                // Les points restent sous l'icône, même quand le titre est montré.
                let (milieu, y) = (x + plan.pas / 2.0, h - 5.5);
                if c.avance.0 != Default::default() {
                    crate::taches::peindre_avance(p, c.avance, milieu, y, pal);
                } else if c.actif || c.alerte {
                    p.fill(rect(milieu - 7.0, y - 1.5, 14.0, 3.0), 1.5, if c.alerte && !c.actif { pal.warn } else { pal.text });
                } else {
                    let points = c.fenetres.min(3);
                    for f in 0..points {
                        p.circle(milieu + (f as f32 - (points as f32 - 1.0) / 2.0) * 5.0, y, 1.6, pal.dim);
                    }
                }
            }
        })?;
        i.verre.pin(&self.boite_icones, i.place.w, h * k)?;
        let cote = plan.cote;
        let enfants = self.boite_icones.Children()?;
        let avant = self.vignettes.len();
        self.vignettes.retain(|c, v| v.cote == cote && cases.iter().any(|a| a.id == *c));
        let mut neuf = avant != self.vignettes.len();
        for a in cases {
            if self.vignettes.contains_key(&a.id) {
                continue;
            }
            // Un programme fermé depuis le dernier rangement n'a plus d'entrée : sa case part au prochain. Jamais par leur rang, qui a pu changer.
            let Some(e) = self.entrees.iter().find(|e| e.id == a.id) else { continue };
            neuf = true;
            // Pas encore arrivée : une place pâle, le temps que l'aide la lise.
            let img = self.c.icone(&e.cle, &e.chemin);
            // Une icône toute blanche ou toute noire suit l'écriture de son îlot.
            let suit = matches!(&img, Some(Some(b)) if crate::encre::change(b));
            let calque = self.gfx.layer()?;
            // Peinte un peu plus grande que montrée : elle reste nette quand elle grossit.
            calque.paint(cote, cote, k * 1.25, |p| {
                match &img {
                    Some(Some(b)) => p.image_fit(&crate::encre::pour(b, pal.dark), p.area(), 1.0),
                    Some(None) => p.icon('\u{ECAA}', p.area(), cote * 0.8, pal.dim),
                    None => p.fill(p.area().inset(1.0, 1.0), cote * 0.28, pal.track),
                }
                crate::taches::peindre_pastille(p, &e.fenetres, cote);
            })?;
            calque.stretch()?;
            calque.visual.SetSize(Vector2 { X: cote * k, Y: cote * k })?;
            calque.visual.SetCenterPoint(Vector3 { X: cote * k / 2.0, Y: cote * k / 2.0, Z: 0.0 })?;
            self.vignettes.insert(a.id.clone(), Vignette { calque, cote, taille: 1.0, vide: suit || !matches!(img, Some(Some(_))) });
        }
        if neuf {
            enfants.RemoveAll()?;
        }
        for (a, (x, _)) in cases.iter().zip(&plan.cases) {
            let Some(v) = self.vignettes.get(&a.id) else { continue };
            v.calque.visual.SetOffset(Vector3 { X: ((x + (plan.pas - cote) / 2.0) * k).round(), Y: ((h - cote) / 2.0 * k - 1.0).round(), Z: 0.0 })?;
            if neuf {
                enfants.InsertAtTop(&v.calque.visual)?;
            }
        }
        Ok(())
    }

    /// Les éléments ont changé de place, pas leur taille.
    pub fn bouger(&mut self) -> Result<()> {
        self.dire_vue();
        self.refaire(true)?;
        self.ranger(true)
    }
    pub fn ranger(&mut self, doux: bool) -> Result<()> {
        crate::etape("les places");
        let (k, h) = (self.k, (self.taille.barre * self.k).round());
        let jour = self.ecarts().0 * k;
        let haut = self.reglages.oui(Champ::Haut);
        let y = if haut { self.dim.1 - h - (MARGE * k).round() } else { (MARGE * k).round() };
        let rayon = h / 2.0 * self.reglages.de(Champ::Rond) as f32 / 100.0;
        let regle = self.regle();
        let (serre, collee) = (regle.serre, self.collee());
        let mut e = self.elements(|i| (i.place.w, i.place.w));
        if self.ilot(Genre::Reste).place.w > 0.0 {
            e = avec_le_reste(e, self.ilot(Genre::Reste).place.w);
        }
        // Un groupe part d'un point, et garde ce point quand sa largeur change.
        let groupes = regle.groupes(&e);
        for i in self.ilots.iter().filter(|i| i.place.w == 0.0 && i.verre.visible()) {
            i.verre.pop_out(self.mouvement.popover())?;
        }
        // Chaque verre garde son îlot tant qu'un élément y reste : il glisse au lieu de réapparaître.
        let mut libres: Vec<Ile> = std::mem::take(&mut self.iles);
        let mut prendre = |barre: &Barre, genres: &[Genre]| -> Result<Ile> {
            match libres.iter().position(|i| i.genres.iter().any(|g| genres.contains(g))).or(libres.iter().position(|i| i.genres.is_empty())) {
                Some(n) => Ok(libres.remove(n)),
                None => Ile::nouvelle(&barre.gfx, &barre.s, barre.dim, barre.style.as_ref()),
            }
        };
        let mut iles = vec![];
        if collee {
            let genres: Vec<Genre> = groupes.iter().flat_map(|g| g.0.iter().flatten().copied()).collect();
            let mut i = prendre(self, &genres)?;
            // Il dépasse des deux côtés et au bord de l'écran : sa lumière ne se voit que là où il y a le bureau.
            let d = (6.0 * k).round();
            (i.genres, i.place) = (genres, rect(0.0, y, self.dim.0, h));
            i.verre.lift(0.0, None)?;
            i.verre.move_to(Shape { rect: rect(-d, if haut { y - d } else { y }, self.dim.0 + 2.0 * d, h + d), radius: 0.0 }, None)?;
            if !i.verre.visible() {
                i.verre.show()?;
            }
            iles.push(i);
        }
        for (g, mut x, ancre) in groupes {
            for genres in g {
                let debut = x;
                let seul = genres.len() == 1 && !collee;
                let largeur = genres.iter().map(|g| self.ilots[*g as usize].place.w).sum::<f32>() + serre * (genres.len() - 1) as f32;
                let creux = |g: Option<&Genre>| g.map_or(0.0, |g| self.ilots[*g as usize].creux);
                let (avant, apres) = (creux(genres.first()), creux(genres.last()));
                let largeur = largeur + avant + apres;
                x += avant;
                // Un chiffre de plus ou de moins : inutile de faire glisser l'îlot pour si peu.
                let ressort = |avant: Rect, but: Rect| match (avant.w - but.w).abs() + (avant.x - but.x).abs() > 26.0 * k {
                    // Repliée, on l'attend : elle s'ouvre plus vite.
                    _ if doux && self.repli.ouvre => self.mouvement.follow(),
                    true if doux => self.mouvement.panel(),
                    _ => None,
                };
                if !collee {
                    let mut i = prendre(self, &genres)?;
                    let but = Shape { rect: rect(debut.round(), y, largeur.round(), h), radius: rayon };
                    i.verre.set_anchor(ancre, 1.0)?;
                    if !i.genres.is_empty() {
                        i.verre.move_to(but, ressort(i.verre.target().rect, but.rect))?;
                    } else {
                        i.verre.move_to(but, None)?;
                        i.verre.pop_in((but.rect.cx(), but.rect.bottom()), self.mouvement.popover())?;
                    }
                    (i.genres, i.place) = (genres.clone(), but.rect);
                    iles.push(i);
                }
                for g in genres {
                    let i = &mut self.ilots[g as usize];
                    i.place = rect(x.round(), y, i.place.w, h);
                    i.verre.set_anchor(if seul { ancre } else { 0.5 }, if seul { 1.0 } else { 0.5 })?;
                    // Dans un îlot à plusieurs, sa lueur ne touche pas les bords.
                    let cotes = if collee { 0.0 } else { (4.0 * k).round() };
                    let but = if seul { Shape { rect: i.place, radius: rayon } } else { Shape { rect: i.place.inset(cotes, (5.0 * k).round()), radius: 11.0 * k } };
                    if i.verre.visible() {
                        i.verre.move_to(but, ressort(i.verre.target().rect, but.rect))?;
                    } else {
                        i.verre.move_to(but, None)?;
                        i.verre.pop_in((i.place.cx(), i.place.bottom()), self.mouvement.popover())?;
                    }
                    x += i.place.w + serre;
                }
                x = debut + largeur + jour;
            }
        }
        for mut i in libres {
            if !std::mem::take(&mut i.genres).is_empty() {
                i.bord.effacer()?;
                i.verre.pop_out(self.mouvement.popover())?;
            }
            iles.push(i);
        }
        self.iles = iles;
        self.accorder()?;
        if self.repliee() {
            // L'écran ou un réglage a changé pendant qu'elle est repliée : le trait suit, sans bouger.
            return self.replier(false);
        }
        (0..self.ilots.len()).try_for_each(|n| self.fumer(n))?;
        self.prendre_la_souris();
        if remplacer::actif() && self.numero == 0 {
            self.placer_avis();
        }
        self.eclairer()
    }
    /// La souris est prise sur chaque îlot ; collée au bord, sur toute la barre ; retirée, nulle part.
    pub fn prendre_la_souris(&self) {
        if self.retiree {
            return self.s.prendre(&if self.repliee() { self.prises_du_trait() } else { vec![] });
        }
        let rayon = if self.collee() { 0.0 } else { self.taille.barre * self.k / 2.0 * self.reglages.de(Champ::Rond) as f32 / 100.0 };
        let prises: Vec<(Rect, f32)> = self.iles.iter().filter(|i| !i.genres.is_empty()).map(|i| (self.prise_de(i.place), rayon)).collect();
        self.s.prendre(&prises);
    }
    /// Où sont les icônes à l'écran : certains programmes ouvrent leur fenêtre juste au-dessus.
    fn placer_avis(&self) {
        let place = |c: Cible| {
            let r = self.place_de(c);
            RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 }
        };
        let de = |a: &Avis, c: Cible| match a.source {
            avis::Source::Programme { f, numero, .. } => Some((f, numero, place(c))),
            _ => None,
        };
        let v: Vec<_> = self.avis.iter().enumerate().filter_map(|(n, a)| de(a, Cible::Avis(n))).chain(self.caches.iter().filter_map(|a| de(a, Cible::Caches))).collect();
        plateau::placer(&v);
    }

    // --------------------------------------------------------------- Souris ------

    /// La souris à l'écran.
    pub fn pointeur(&self) -> POINT {
        #[cfg(feature = "scenario")]
        if let Some((x, y)) = self.faux.0 {
            return POINT { x: x as i32, y: y as i32 };
        }
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        p
    }
    /// Un bouton de la souris est enfoncé, où que ce soit.
    pub fn bouton_tenu(&self) -> bool {
        #[cfg(feature = "scenario")]
        if self.faux.0.is_some() {
            return false;
        }
        crate::jeu::bouton_appuye()
    }
    fn fenetre_devant(&self) -> HWND {
        #[cfg(feature = "scenario")]
        if let Some(f) = self.faux.1 {
            return fenetres::h(f);
        }
        unsafe { GetForegroundWindow() }
    }
    /// Là où un îlot prend la souris. À la place de la barre de Windows, il la prend jusqu'au bord de l'écran, comme elle :
    /// on peut y jeter la souris sans viser.
    pub fn prise_de(&self, r: Rect) -> Rect {
        match (remplacer::actif() || self.collee() || self.se_cache(), self.reglages.oui(Champ::Haut)) {
            (false, _) => r,
            (_, true) => rect(r.x, 0.0, r.w, r.bottom()),
            (_, false) => rect(r.x, r.y, r.w, self.dim.1 - r.y),
        }
    }
    /// L'élément sous ce point. Deux voisins serrés se chevauchent : celui où le point est le plus loin du bord.
    pub fn element_sous(&self, x: f32, y: f32) -> Option<usize> {
        let dedans = |i: &Ilot| {
            let c = i.creux.max(0.0);
            let r = self.prise_de(rect(i.place.x - c, i.place.y, i.place.w + 2.0 * c, i.place.h));
            (i.place.w > 0.0 && r.contains(x, y)).then(|| (x - r.x).min(r.right() - x))
        };
        self.ilots.iter().enumerate().filter_map(|(n, i)| dedans(i).map(|d| (n, d))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
    fn curseur(&self) -> (f32, f32) {
        let p = self.pointeur();
        ((p.x - self.coin.0) as f32, (p.y - self.coin.1) as f32)
    }
    /// Ce qu'il y a sous ce point d'un îlot, `x` en unités depuis son bord gauche.
    fn cible_dans(&self, n: usize, x: f32) -> Cible {
        let genre = self.ilots[n].genre;
        match genre {
            Genre::Programmes => self.plan.cases.iter().position(|c| x >= c.0 && x < c.0 + c.1).map_or(Cible::Ilot(genre), Cible::Programme),
            Genre::Avis => self.places_avis.iter().min_by(|a, b| ((a.0 - x).abs() - a.1).total_cmp(&((b.0 - x).abs() - b.1))).map_or(Cible::Ilot(genre), |p| p.2),
            Genre::Musique => self.places_musique.iter().find(|p| (p.0 - x).abs() <= p.1 + 6.0).map_or(Cible::Ilot(genre), |p| p.2),
            // Le plus proche : entre deux numéros, il n'y a rien à cliquer.
            Genre::Bureaux => self.places_bureaux.iter().enumerate().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map_or(Cible::Virtuels, |p| Cible::Virtuel(p.0)),
            g => Barre::cible_de(g),
        }
    }
    /// Ce que fait un élément qui n'a qu'une chose à faire.
    pub fn cible_de(g: Genre) -> Cible {
        match g {
            Genre::Demarrer => Cible::Demarrer,
            Genre::Recherche => Cible::Rechercher,
            Genre::Taches => Cible::Taches,
            Genre::Bureau => Cible::Bureau,
            Genre::Reseau => Cible::Rapides,
            Genre::Son => Cible::Son,
            Genre::Cles => Cible::Cles,
            Genre::Micro => Cible::Micro,
            Genre::Langue => Cible::Langue,
            Genre::Reste => Cible::Reste,
            Genre::Bureaux => Cible::Virtuels,
            g => Cible::Ilot(g),
        }
    }
    /// Derrière « … », faute de place.
    pub fn replie(&self, g: Genre) -> bool {
        self.tenue.replies.contains(&g)
    }
    /// La place d'une cible à l'écran, en pixels.
    pub fn place_de(&self, c: Cible) -> Rect {
        let (k, h) = (self.k, self.taille.barre);
        let dans = |g: Genre, x: f32, l: f32| {
            let i = self.ilot(g).place;
            rect(i.x + x * k, i.y, l * k, h * k)
        };
        let r = match c {
            Cible::Programme(n) if n >= self.plan.cases.len() && self.en_trop() > 0 => self.ilot(Genre::Reste).place,
            Cible::Programme(n) => self.plan.cases.get(n).map_or(self.ilot(Genre::Programmes).place, |c| dans(Genre::Programmes, c.0, c.1)),
            Cible::Reste => self.ilot(Genre::Reste).place,
            Cible::Ilot(g) if self.replie(g) => self.ilot(Genre::Reste).place,
            Cible::Ilot(g) => self.ilot(g).place,
            // Ce qui est replié part de « … ».
            Cible::Avis(_) | Cible::Caches if self.replie(Genre::Avis) => self.ilot(Genre::Reste).place,
            Cible::Avis(_) | Cible::Caches => self.places_avis.iter().find(|p| p.2 == c).map_or(self.ilot(Genre::Avis).place, |p| dans(Genre::Avis, p.0 - p.1 - 4.0, 2.0 * p.1 + 8.0)),
            Cible::Musique(_) => self.places_musique.iter().find(|p| p.2 == c).map_or(self.ilot(Genre::Musique).place, |p| dans(Genre::Musique, p.0 - p.1 - 6.0, 2.0 * p.1 + 12.0)),
            Cible::Demarrer => self.ilot(Genre::Demarrer).place,
            Cible::Rechercher => self.ilot(Genre::Recherche).place,
            Cible::Taches => self.ilot(Genre::Taches).place,
            Cible::Bureau => self.ilot(Genre::Bureau).place,
            Cible::Virtuels | Cible::Virtuel(_) if self.replie(Genre::Bureaux) => self.ilot(Genre::Reste).place,
            Cible::Virtuels => self.ilot(Genre::Bureaux).place,
            Cible::Virtuel(n) => self.places_bureaux.get(n).map_or(self.ilot(Genre::Bureaux).place, |x| dans(Genre::Bureaux, x - 11.0, 22.0)),
            Cible::Rapides => self.ilot(Genre::Reseau).place,
            Cible::Son if self.replie(Genre::Son) => self.ilot(Genre::Reste).place,
            Cible::Son => self.ilot(Genre::Son).place,
            Cible::Cles => self.ilot(Genre::Cles).place,
            Cible::Micro => self.ilot(Genre::Micro).place,
            Cible::Langue => self.ilot(Genre::Langue).place,
        };
        r.offset(self.coin.0 as f32, self.coin.1 as f32)
    }

    /// La souris a bougé sur la barre, ou l'a quittée.
    pub fn souris(&mut self, dehors: bool) -> Result<()> {
        if self.repliee() {
            return if dehors { Ok(()) } else { self.frolee() };
        }
        let (x, y) = self.curseur();
        let dessus = if dehors { None } else { self.element_sous(x, y) };
        if dessus != self.dessus {
            let sens = if self.collee() { 0.0 } else if self.reglages.oui(Champ::Haut) { 2.0 } else { -2.0 };
            // L'îlot se soulève avec tout ce qu'il porte.
            let ile = |n: Option<usize>| n.and_then(|n| self.iles.iter().position(|i| i.genres.contains(&self.ilots[n].genre)));
            let (de, vers) = (ile(self.dessus), ile(dessus));
            for (i, y, ressort) in [(de, 0.0, self.mouvement.retreat()), (vers, sens * self.k, self.mouvement.follow())] {
                if let Some(i) = i.filter(|_| de != vers).map(|i| &self.iles[i]) {
                    i.verre.lift(y, ressort)?;
                    i.genres.iter().try_for_each(|g| self.ilots[*g as usize].verre.lift(y, ressort))?;
                }
            }
            if let Some(n) = self.dessus {
                self.ilots[n].verre.press(false, self.mouvement.bounce())?;
            }
            let avant = std::mem::replace(&mut self.dessus, dessus);
            avant.into_iter().chain(dessus).try_for_each(|n| self.fumer(n))?;
        }
        // Pendant qu'on la modifie, ses éléments se glissent : ils ne font plus rien d'autre.
        let vise = dessus.filter(|_| !self.modifiable()).map(|n| self.cible_dans(n, (x - self.ilots[n].place.x) / self.k));
        if vise == self.vise {
            return Ok(());
        }
        self.vise = vise;
        self.appuye = self.appuye.filter(|a| Some(*a) == vise);
        self.grossir()?;
        self.peindre_programmes()?;
        if !matches!((vise, self.panneau.ouvert), (Some(Cible::Ilot(g)), Some(Detail::Ilot(d))) if g == d) {
            self.quitter_pilule();
        }
        match vise {
            Some(c) if self.a_montrer(c) => {
                self.arreter(T_FERMER);
                if self.apercu.p.ouverte {
                    self.apercevoir()
                } else {
                    self.compter(T_APERCU, (self.reglages.de(Champ::Delai) as u32).max(10));
                    Ok(())
                }
            }
            _ => {
                self.arreter(T_APERCU);
                self.quitter_apercu();
                Ok(())
            }
        }
    }
    /// L'aperçu reste un court instant, le temps que la souris y monte.
    pub fn quitter_apercu(&self) {
        if self.apercu.p.ouverte {
            self.compter(T_FERMER, 220);
        }
    }
    /// Un nom ou un aperçu à montrer pour cette cible ?
    fn a_montrer(&self, c: Cible) -> bool {
        !self.recherche.p.ouverte && match c {
            Cible::Ilot(Genre::Programmes) => false,
            Cible::Ilot(g) => self.panneau.ouvert != Some(Detail::Ilot(g)),
            Cible::Caches => self.panneau.ouvert != Some(Detail::Caches),
            Cible::Reste => self.panneau.ouvert != Some(Detail::Reste),
            Cible::Son => self.panneau.ouvert != Some(Detail::Son),
            _ => true,
        }
    }
    fn grossir(&mut self) -> Result<()> {
        let vise = match self.vise {
            Some(Cible::Programme(n)) => self.entrees.get(n).map(|e| e.id.clone()),
            _ => None,
        };
        let appuye = self.appuye.is_some();
        for (c, v) in &mut self.vignettes {
            let but = if vise.as_ref() != Some(c) {
                1.0
            } else if appuye {
                0.88
            } else {
                1.12
            };
            if v.taille != but {
                v.taille = but;
                scale(&v.calque.visual, None, but, if appuye { self.mouvement.feedback() } else { self.mouvement.follow() }, Duration::ZERO)?;
            }
        }
        Ok(())
    }
    pub fn appuyer(&mut self) -> Result<()> {
        if self.repliee() {
            return self.revenir_au_bord(true);
        }
        self.souris(false)?;
        if let Some(g) = self.sous_la_souris().filter(|_| self.modifiable()) {
            self.prendre(g, false);
            return Ok(());
        }
        self.appuye = self.vise;
        self.arreter(T_APERCU);
        self.grossir()?;
        match self.vise {
            Some(Cible::Ilot(g)) if g != Genre::Programmes => self.ilots[g as usize].verre.press(true, self.mouvement.feedback()),
            _ => Ok(()),
        }
    }
    pub fn relacher(&mut self) -> Result<()> {
        let c = self.appuye.take();
        self.grossir()?;
        if let Some(n) = self.dessus {
            self.ilots[n].verre.press(false, self.mouvement.bounce())?;
        }
        match c.filter(|c| Some(*c) == self.vise) {
            Some(c) => self.agir_sur(c),
            None => Ok(()),
        }
    }

    pub fn agir_sur(&mut self, c: Cible) -> Result<()> {
        if !matches!(c, Cible::Ilot(_) | Cible::Caches | Cible::Reste | Cible::Son) {
            self.fermer_panneau()?;
        }
        if !matches!(c, Cible::Rechercher) {
            self.fermer_recherche()?;
        }
        match c {
            Cible::Demarrer => windows_et(None),
            Cible::Rechercher if self.reglages.de(Champ::Recherche) == 1 => windows_et(Some(VK_S)),
            Cible::Rechercher => return self.basculer_recherche(),
            Cible::Taches => windows_et(Some(VK_TAB)),
            Cible::Bureau => windows_et(Some(VK_D)),
            Cible::Virtuel(n) => {
                self.fermer_apercu()?;
                crate::bureaux_ici::changer(n);
            }
            Cible::Virtuels => _ = unsafe { PostMessageW(Some(self.s.f), crate::M_MENU, WPARAM(crate::bureaux_menu::DEMANDE), LPARAM(0)) },
            Cible::Rapides => windows_et(Some(VK_A)),
            Cible::Micro => self.ouvrir_programme("ms-settings:privacy-microphone"),
            // Leur menu attend une réponse : il s'ouvre une fois la barre libre.
            Cible::Cles | Cible::Langue => {
                let _ = unsafe { PostMessageW(Some(self.s.f), crate::M_MENU, WPARAM((c == Cible::Langue) as usize), LPARAM(self.devant)) };
            }
            Cible::Avis(n) => {
                if let Some(a) = self.avis.get(n) {
                    // Le second clic rapproché en est un double, comme dans Windows.
                    let double = self.dernier_avis.take().is_some_and(|(id, t)| id == a.id && t.elapsed().as_millis() < unsafe { GetDoubleClickTime() } as u128);
                    if !double {
                        self.dernier_avis = Some((a.id.clone(), Instant::now()));
                    }
                    self.suivi_avis.cliquer(a, if double { Clic::Double } else { Clic::Gauche }, self.pointeur());
                }
            }
            Cible::Caches => {
                self.fermer_apercu()?;
                return self.ouvrir(Detail::Caches);
            }
            Cible::Reste => {
                self.fermer_apercu()?;
                return self.ouvrir(Detail::Reste);
            }
            Cible::Son => {
                self.fermer_apercu()?;
                return self.ouvrir(Detail::Son);
            }
            Cible::Programme(n) => {
                self.fermer_apercu()?;
                let Some(e) = self.entrees.get(n).cloned() else { return Ok(()) };
                return match fenetres::geste(&e.fenetres, self.devant) {
                    Geste::Montrer(f) => self.mettre_devant(f),
                    Geste::Reduire(f) => {
                        self.passer_devant(0)?;
                        fenetres::reduire(f);
                        Ok(())
                    }
                    Geste::Lancer => {
                        self.ouvrir_programme(e.lancer.as_deref().unwrap_or(&e.chemin));
                        Ok(())
                    }
                };
            }
            Cible::Musique(o) => return self.agir(Action::Musique(o)),
            // La cloche est au bout de l'heure : les notifications de Windows.
            Cible::Ilot(Genre::Heure) if self.reglages.oui(Champ::Cloche) && self.curseur().0 > self.ilot(Genre::Heure).place.right() - 30.0 * self.k => {
                self.fermer_panneau()?;
                self.ouvrir_les_notifications();
            }
            Cible::Ilot(Genre::Programmes | Genre::Fenetre) => {}
            Cible::Ilot(g) => {
                self.fermer_apercu()?;
                return self.ouvrir(Detail::Ilot(g));
            }
        }
        self.fermer_apercu()
    }
    /// Celles de Windows. Sans l'Explorateur, son volet n'existe plus : la liste de la barre prend sa place.
    pub fn ouvrir_les_notifications(&self) {
        if crate::interface::tenue() { crate::notifications::basculer(self.s.f) } else { windows_et(Some(VK_N)) }
    }
    pub fn ouvrir_programme(&self, quoi: &str) {
        #[cfg(feature = "scenario")]
        crate::scenario::noter_ouverture(quoi);
        #[cfg(not(feature = "scenario"))]
        {
            // Un dossier passe toujours par le même endroit, avec le programme au choix.
            let choisi = crate::dossier::pour(quoi, self.reglages.dossiers.as_deref());
            match choisi.filter(|_| crate::dossier::en_est_un(quoi) || crate::dossier::est_l_explorateur(quoi)) {
                Some(_) => drop(crate::dossier::ouvrir(quoi, self.reglages.dossiers.as_deref())),
                None => self.c.ouvrir(quoi),
            }
        }
    }
    /// La barre montre tout de suite ce que Windows va faire, puis le lui demande : le clic se voit sans attendre.
    fn passer_devant(&mut self, f: isize) -> Result<()> {
        self.devant = f;
        self.c.passee_devant(f);
        self.alertes.remove(&f);
        if self.refaire_devant()? {
            self.ranger(true)?;
        }
        Ok(())
    }
    pub fn mettre_devant(&mut self, f: isize) -> Result<()> {
        self.passer_devant(f)?;
        fenetres::montrer(f);
        self.suivre_devant(f);
        Ok(())
    }
    /// Clic du milieu : une nouvelle fenêtre du programme, comme dans Windows.
    pub fn clic_milieu(&mut self) -> Result<()> {
        match self.vise {
            Some(Cible::Programme(n)) => {
                if let Some(e) = self.entrees.get(n) {
                    let neuve = e.nouvelle_fenetre();
                    self.ouvrir_programme(e.lancer.as_deref().filter(|_| e.fenetres.is_empty()).unwrap_or(&neuve));
                }
            }
            Some(Cible::Avis(n)) => {
                if let Some(a) = self.avis.get(n) {
                    self.suivi_avis.cliquer(a, Clic::Milieu, self.pointeur());
                }
            }
            Some(Cible::Son) => musique::couper()?,
            // Ailleurs sur la barre : ce que la personne a choisi.
            Some(Cible::Ilot(_)) | None => match self.reglages.de(Champ::Milieu) {
                1 => windows_et(Some(VK_D)),
                2 => musique::couper()?,
                3 => self.ouvrir_programme(crate::dossier::GESTIONNAIRE),
                _ => {}
            },
            Some(_) => {}
        }
        Ok(())
    }

    // ------------------------------------------------- Ce que Windows raconte ------

    /// Windows prévient : une fenêtre demande de l'attention, ou vient de passer devant.
    pub fn nouvelle_de_windows(&mut self, quoi: u32, f: isize) -> Result<()> {
        if quoi == FLASH && f != self.devant && self.alertes.insert(f) {
            self.appelee_par(f)?;
            self.refaire_programmes(false)?;
        }
        if DEVANT.contains(&quoi) {
            self.alertes.remove(&f);
        }
        Ok(())
    }

    /// Une fenêtre de cette barre demande de l'attention. Celles d'un autre écran ne la concernent pas.
    pub fn appelle(&self) -> bool {
        self.programmes.iter().flat_map(|p| &p.fenetres).any(|f| self.alertes.contains(f))
    }

    /// Un programme a changé son avancement, ou sa pastille : l'icône de ceux-là est repeinte.
    pub fn nouvelles_taches(&mut self, pastilles: &[isize]) -> Result<()> {
        let a_refaire: Vec<String> = self.entrees.iter().filter(|e| e.fenetres.iter().any(|f| pastilles.contains(f))).map(|e| e.id.clone()).collect();
        a_refaire.iter().for_each(|id| _ = self.vignettes.remove(id));
        if !self.refaire_programmes(false)? && !a_refaire.is_empty() { self.peindre_programmes() } else { Ok(()) }
    }

    /// Cette fenêtre est-elle le jeu qui cache la barre ?
    pub fn couverte_par(&self, f: HWND) -> bool {
        self.cachee && self.couverte == f.0 as isize
    }
    /// Un jeu ou une vidéo en plein écran sur cet écran : la barre s'efface et ne mesure plus rien.
    pub fn ceder(&mut self) -> Result<()> {
        self.couverte = fenetres::couvrante(self.fenetre_devant(), self.ecran, self.moniteur, self.couverte);
        let cacher = self.couverte != 0 && !self.sortie.oui();
        if cacher != self.cachee {
            self.cachee = cacher;
            if cacher {
                self.oublier_le_retrait()?;
                self.arreter(T_APERCU);
                self.panneau.ouvert = None;
                self.changer_d_edition(false);
                self.apercu.vider();
                for p in [&mut self.panneau.p, &mut self.apercu.p, &mut self.recherche.p] {
                    p.disparaitre()?;
                }
            }
            self.dire_vue();
            self.s.montrer(!cacher);
            // Rien ne sera dessiné avant la fin du jeu : autant lui rendre la place.
            if cacher {
                unsafe { SetTimer(Some(self.c.chef), T_MENAGE, 3000, None) };
            }
            if !cacher {
                self.rattraper()?;
            }
        }
        // Windows + D, ou un programme qui range l'écran, l'a fait disparaître avec le reste : elle revient.
        if !cacher && self.s.perdue() {
            self.s.revenir();
        }
        Ok(())
    }
    /// L'heure et le reste ont vieilli pendant que personne ne la voyait.
    fn rattraper(&mut self) -> Result<()> {
        self.etats = self.c.etats.la();
        if self.relire() {
            self.installer()?;
        }
        self.lire_avis()?;
        self.refaire(true)?;
        self.c.reveiller_l_heure();
        Ok(())
    }

    // ------------------------------------------------- Se cacher toute seule ------

    /// Jusqu'où elle glisse pour ne plus se voir.
    fn glissee(&self) -> f32 {
        let d = (self.taille.barre + self.jour_au_bord() + MARGE) * self.k;
        if self.reglages.oui(Champ::Haut) { -d } else { d }
    }
    /// Toute sa bande, d'un bout à l'autre de l'écran, jusqu'au bord.
    fn bande(&self) -> Rect {
        let e = en_rect(self.ecran);
        let h = (self.taille.barre + self.jour_au_bord()) * self.k;
        if self.reglages.oui(Champ::Haut) {
            let bas = self.coin.1 as f32 + h;
            rect(e.x, e.y, e.w, bas.max(e.y) - e.y)
        } else {
            let y = (self.coin.1 as f32 + MARGE * self.k).min(e.bottom());
            rect(e.x, y, e.w, e.bottom() - y)
        }
    }
    fn doit_se_retirer(&self) -> bool {
        match self.facon() {
            crate::repli::RESTE => false,
            crate::repli::TOUJOURS_CACHEE => true,
            crate::repli::SE_REPLIE => self.un_ilot_couvert(),
            // À deux pixels près : une fenêtre rangée tout contre elle ne la touche pas.
            _ => Self::couvert(&self.dessous, self.bande().inset(0.0, 2.0), (0.0, 0.0)),
        }
    }
    /// On s'en sert : la souris est dessus, ou quelque chose est ouvert.
    fn occupee(&self) -> bool {
        let p = self.pointeur();
        self.menu || self.modifiable() || self.appuye.is_some() || self.panneau.ouvert.is_some() || self.recherche.p.ouverte || self.apercu.p.ouverte || if self.facon() == crate::repli::SE_REPLIE { self.trait_occupe(p) } else { self.bande().contains(p.x as f32, p.y as f32) }
    }
    /// Appelée dès que quelque chose a pu changer. Le départ attend un peu, et ne repart pas de zéro à chaque nouvelle.
    pub fn songer_a_se_retirer(&mut self) -> Result<()> {
        if self.cachee {
            return Ok(());
        }
        if !self.doit_se_retirer() {
            if std::mem::take(&mut self.retrait_compte) {
                self.arreter(T_RETRAIT);
            }
            return self.revenir_au_bord(true);
        }
        if !self.retiree && !std::mem::replace(&mut self.retrait_compte, true) {
            self.compter(T_RETRAIT, 600);
        }
        Ok(())
    }
    /// Le moment est venu.
    pub fn se_retirer(&mut self) -> Result<()> {
        if self.cachee || self.retiree || !self.doit_se_retirer() {
            self.arreter(T_RETRAIT);
            self.retrait_compte = false;
            return Ok(());
        }
        if self.occupee() {
            return Ok(()); // la minuterie repasse
        }
        self.arreter(T_RETRAIT);
        if self.facon() == crate::repli::SE_REPLIE {
            self.souris(true)?;
            (self.retrait_compte, self.retiree) = (false, true);
            self.replier(true)?;
            self.prendre_la_souris();
            self.compter(T_PARTIE, if self.mouvement.reduced { 10 } else { 700 });
            self.dire_vue();
            return Ok(());
        }
        (self.retrait_compte, self.retiree, self.au_bord) = (false, true, 0);
        self.souris(true)?;
        self.prendre_la_souris();
        let elan = self.mouvement.retreat();
        glass::go(&self.s.racine, h!("Offset.Y"), None, self.glissee(), elan, Duration::ZERO)?;
        self.compter(T_PARTIE, if elan.is_some() { 420 } else { 10 });
        // Peu importe à Windows de la réveiller un peu plus tard, avec d'autres.
        unsafe { SetCoalescableTimer(Some(self.s.f), T_GUET, 110, None, 60) };
        self.dire_vue();
        Ok(())
    }
    /// Elle a fini de glisser : ses fenêtres se ferment, plus rien d'elle n'est à l'écran.
    pub fn partie(&mut self) {
        self.arreter(T_PARTIE);
        if self.retiree && !self.cachee && !self.repliee() {
            self.s.montrer(false);
        }
    }
    /// Retirée, elle regarde si la souris attend au bord. Aucune fenêtre n'y est posée : le curseur n'est jamais gêné.
    pub fn guetter(&mut self) -> Result<()> {
        if !self.retiree || self.cachee {
            self.arreter(T_GUET);
            return Ok(());
        }
        if self.repliee() {
            return self.guetter_au_trait();
        }
        let (p, e) = (self.pointeur(), self.ecran);
        let y = if self.reglages.oui(Champ::Haut) { p.y - e.top } else { e.bottom - 1 - p.y };
        // Un bouton tenu : on dessine, on choisit du texte ou on tire une fenêtre.
        let tenu = self.bouton_tenu();
        self.au_bord = if p.x >= e.left && p.x < e.right && (0..2).contains(&y) && !tenu { self.au_bord + 1 } else { 0 };
        // Deux regards de suite : passer au bord sans s'arrêter ne l'appelle pas.
        if self.au_bord >= 2 { self.revenir_au_bord(true) } else { Ok(()) }
    }
    /// Elle revient. `doux` : en glissant ; jamais pour une touche du clavier.
    pub fn revenir_au_bord(&mut self, doux: bool) -> Result<()> {
        if !self.retiree || self.cachee {
            return Ok(());
        }
        // Un jeu a pu prendre l'écran depuis le dernier regard : elle n'a plus à revenir.
        self.ceder()?;
        if !self.retiree || self.cachee {
            return Ok(());
        }
        self.retiree = false;
        self.repli.ouvre = doux && self.repli.trait_de.is_some();
        self.arreter(T_GUET);
        self.arreter(T_PARTIE);
        self.dire_vue();
        self.lire_musique()?;
        self.rattraper()?;
        let p = self.c.programmes();
        self.regarder(p)?;
        self.deplier(doux)?;
        self.prendre_la_souris();
        self.s.montrer(true);
        glass::go(&self.s.racine, h!("Offset.Y"), None, 0.0, self.mouvement.panel().filter(|_| doux), Duration::ZERO)?;
        self.songer_a_se_retirer()
    }
    /// Un jeu prend l'écran : au retour, elle sera à sa place.
    fn oublier_le_retrait(&mut self) -> Result<()> {
        for t in [T_RETRAIT, T_PARTIE, T_GUET] {
            self.arreter(t);
        }
        self.retrait_compte = false;
        if std::mem::take(&mut self.retiree) {
            self.deplier(false)?;
            glass::put(&self.s.racine, h!("Offset.Y"), 0.0)?;
            self.prendre_la_souris();
        }
        Ok(())
    }
    /// L'écran a changé de taille, d'échelle ou de place sans que Windows ne nous l'ait dit : tout est remesuré.
    pub fn verifier_ecran(&mut self) -> Result<()> {
        let m = self.mon_ecran();
        let ((ecran, _), k) = mesures(m);
        if (m.0 as isize, ecran, k) == (self.moniteur, self.ecran, self.k) {
            return Ok(());
        }
        (self.style, self.papier_vieux) = (None, true);
        self.relire();
        self.installer()?;
        self.replacer_panneau()
    }
    /// Relit les fenêtres pour cette barre seule.
    pub fn fenetres(&mut self) -> Result<()> {
        self.ceder()?;
        if self.cachee {
            return Ok(());
        }
        let p = self.c.programmes();
        self.regarder(p)
    }
    /// `p` : tous les programmes ouverts, déjà lus.
    pub fn regarder(&mut self, p: Vec<fenetres::Programme>) -> Result<()> {
        if self.cachee {
            return self.suivre_bascule();
        }
        let vraie = self.fenetre_devant();
        #[cfg(feature = "scenario")]
        let p = self.faux.3.clone().unwrap_or(p);
        // Avec une barre par écran, chacune peut ne montrer que les fenêtres du sien.
        let p = if self.reglages.oui(Champ::Tous) && self.reglages.oui(Champ::Siennes) {
            let ici = |f: &isize| unsafe { MonitorFromWindow(fenetres::h(*f), MONITOR_DEFAULTTONEAREST) }.0 as isize == self.moniteur;
            p.into_iter()
                .filter_map(|mut p| {
                    p.fenetres.retain(ici);
                    (!p.fenetres.is_empty()).then_some(p)
                })
                .collect()
        } else {
            p
        };
        // Nos propres fenêtres (la recherche prend le clavier) ne comptent pas.
        let devant = vraie.0 as isize;
        if devant != 0 && !fenetres::a_nous(vraie) {
            self.devant = devant;
            if self.recherche.active {
                // Un jeu qui vient de se réduire a laissé un instant le clavier à cette fenêtre : le menu le reprend.
                self.menu_sans_clavier()?;
            }
        }
        if p != self.programmes {
            self.programmes = p;
            self.ranger_entrees();
            self.c.oublier_icones(|c| self.entrees.iter().any(|e| e.cle == c));
        }
        // Fermée, une fenêtre n'appelle plus.
        self.alertes.retain(|f| fenetres::existe(*f));
        // Quand les fenêtres passent devant elle, il n'y a que le bureau dessous.
        let dessous = if self.derriere() || self.se_cache() && crate::repli::sans_fenetre(vraie, &self.s) { vec![] } else { fenetres::places(&self.programmes) };
        #[cfg(feature = "scenario")]
        let dessous = self.faux.2.clone().unwrap_or(dessous);
        let bouge = dessous != self.dessous;
        self.dessous = dessous;
        self.songer_a_se_retirer()?;
        if self.retiree {
            // Le trait reprend sa couleur dès que plus rien n'appelle.
            if self.repliee() {
                self.eclairer()?;
            }
            // La liste d'Alt + Tab s'ouvre aussi quand la barre n'est pas là.
            return self.suivre_bascule();
        }
        if self.refaire_devant()? {
            self.ranger(true)?;
        } else if bouge {
            self.eclairer()?;
        }
        self.suivre_bascule()?;
        self.suivre_apercu()
    }
    /// Les programmes épinglés ont changé.
    pub fn appliquer_entrees(&mut self) -> Result<()> {
        if !self.dort() && self.refaire_programmes(false)? {
            self.ranger(true)?;
        }
        Ok(())
    }
    /// L'aide a lu ces icônes : elles prennent leur place.
    pub fn icones_pretes(&mut self, cles: &[String]) -> Result<()> {
        let a_refaire: Vec<String> = self.entrees.iter().filter(|e| cles.contains(&e.cle)).map(|e| e.id.clone()).collect();
        if a_refaire.is_empty() || self.dort() {
            self.vignettes.retain(|id, _| !a_refaire.contains(id));
            return Ok(());
        }
        self.vignettes.retain(|id, _| !a_refaire.contains(id));
        self.peindre_programmes()
    }

    /// Relit le mode, les batteries et les tailles, puis l'heure. `perdue` : une carte graphique réinitialisée a emporté toutes les images.
    pub fn battre(&mut self, perdue: bool) -> Result<()> {
        if perdue {
            self.style = None;
        }
        if self.dort() {
            return Ok(());
        }
        if self.relire() || perdue {
            return self.installer();
        }
        self.refaire(true)
    }
    pub fn oublier_volume(&mut self) -> Result<()> {
        self.arreter(T_VOLUME);
        self.volume = None;
        self.refaire(true)
    }

    pub fn lire_musique(&mut self) -> Result<()> {
        let p = self.musique.piste.lock().unwrap_or_else(|e| e.into_inner()).clone();
        #[cfg(feature = "scenario")]
        let p = crate::scenario::morceau().or(p);
        let img = p.as_ref().and_then(|p| p.pochette.clone());
        let pareille = matches!((&img, &self.pochette), (Some((_, a)), Some((b, _))) if Arc::ptr_eq(a, b));
        if !pareille {
            self.pochette = img.map(|(c, px)| (px.clone(), Bitmap::new(c, c, px.to_vec())));
        }
        self.piste = p;
        if self.dort() { Ok(()) } else { self.refaire(true) }
    }
    pub fn lire_avis(&mut self) -> Result<()> {
        let v = self.c.avis();
        self.ranger_avis(&v)
    }
    /// Ce que la barre montre elle-même a changé : une icône de Windows peut devoir revenir, ou partir.
    pub fn revoir_les_doubles(&mut self) -> Result<()> {
        let v = self.c.avis();
        if v.iter().any(|a| a.double.is_some_and(|g| self.montre_deja(g) == self.avis.iter().chain(&self.caches).any(|x| x.id == a.id))) { self.ranger_avis(&v) } else { Ok(()) }
    }
    pub fn ranger_avis(&mut self, tous: &[Avis]) -> Result<()> {
        // Les logos de batterie d'Opti Monor : la barre a déjà son îlot de batteries.
        let batteries = self.reglages.pose(Genre::Batteries).montre;
        // Le son, le réseau et les clés de Windows : une seule fois aussi, tant que la barre les montre elle-même.
        let en_double = |a: &Avis| batteries && a.chemin.to_lowercase().ends_with("\\lanceur\\batteries.exe") || a.double.is_some_and(|g| self.montre_deja(g));
        let v: Vec<Avis> = tous.iter().filter(|a| !en_double(a)).cloned().collect();
        self.images_avis.retain(|id, _| v.iter().any(|a| a.id == *id));
        for a in &v {
            if let Some((c, px)) = &a.image {
                if self.images_avis.get(&a.id).is_none_or(|i| !Arc::ptr_eq(&i.0, px)) {
                    self.images_avis.insert(a.id.clone(), (px.clone(), Bitmap::new(*c, *c, px.to_vec())));
                }
            }
        }
        (self.caches, self.avis) = v.into_iter().partition(|a| a.rangee);
        if self.panneau.ouvert == Some(Detail::Caches) {
            self.replacer_panneau()?;
        }
        if self.dort() { Ok(()) } else { self.refaire(true) }
    }
    /// Les crans entiers de la molette, en gardant le reste pour la suite : une molette précise en envoie de tout petits.
    pub fn crans(&mut self, delta: i32) -> i32 {
        if delta.signum() != self.molette.signum() {
            self.molette = 0;
        }
        self.molette += delta;
        let n = self.molette / 120;
        self.molette -= n * 120;
        n
    }
    pub fn regler_volume(&mut self, crans: i32) -> Result<()> {
        self.volume = Some((musique::regler_volume(crans)?, Instant::now()));
        self.compter(T_VOLUME, 1300);
        self.refaire(true)
    }

    /// Un réglage a changé : tout se remet en place, sans fermer ce qui est ouvert.
    pub fn appliquer(&mut self, garder: bool) -> Result<()> {
        let debut = Instant::now();
        self.change |= garder;
        if garder {
            // Une autre taille : ce que Windows a refusé pour l'ancienne ne compte plus.
            self.prise.oublier_les_refus();
            self.retenir();
            if let Err(e) = self.reglages.garder() {
                noter(&format!("réglages non gardés : {e}"));
            }
        }
        if garder && !crate::prendre_raccourci(self.c.chef, self.reglages.oui(Champ::Raccourci)) {
            // Un autre programme l'a déjà : l'interrupteur se remet sur non, plutôt que de mentir.
            self.reglages.mettre(Champ::Raccourci, 0);
        }
        crate::etape("les fichiers");
        self.relire();
        self.relire_epingles();
        self.installer()?;
        if self.panneau.ouvert.is_some() {
            self.replacer_panneau()?;
        }
        let r = self.revoir_les_doubles();
        crate::trop_long(debut, || format!("réglage, hauteur {}, icônes {}", self.reglages.de(Champ::Hauteur), self.reglages.de(Champ::Cote)));
        r
    }

    /// Range ce qui a fini de s'effacer.
    pub fn finir(&mut self) -> Result<()> {
        let mut encore = false;
        for p in [&mut self.panneau.p, &mut self.apercu.p, &mut self.recherche.p] {
            encore |= p.finir()?;
        }
        if !encore {
            self.arreter(T_FINIR);
            // Plus rien d'ouvert : rendre la mémoire qui n'a servi qu'à ça.
            if ![&self.panneau.p, &self.apercu.p, &self.recherche.p].iter().any(|p| p.ouverte) {
                self.decor.alleger();
                self.gfx.trim();
                unsafe { SetTimer(Some(self.c.chef), T_MENAGE, 5000, None) };
            }
        }
        Ok(())
    }
    /// La souris a pu partir sans prévenir (menu ouvert, écran verrouillé).
    pub fn verifier_souris(&mut self) -> Result<()> {
        self.arreter(T_SOURIS_VIDE);
        let p = self.pointeur();
        let encore = self.s.a_moi(unsafe { WindowFromPoint(p) });
        self.souris(!encore)
    }
}

impl Drop for Barre {
    fn drop(&mut self) {
        remplacer::liberer(self.s.f, &mut self.prise);
        self.c.voir(self.numero, None);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn jamais_sur_celle_de_windows() {
        let r = |top, bottom| RECT { left: 0, top, right: 1920, bottom };
        let (ecran, travail) = (r(0, 1080), r(0, 1032));
        assert_eq!(super::a_cote(ecran, travail, &[r(1032, 1080)]), travail, "la place annoncée est juste");
        assert_eq!(super::a_cote(ecran, ecran, &[r(1032, 1080)]), travail, "pas encore annoncée");
        assert_eq!(super::a_cote(ecran, ecran, &[r(1078, 1126)]), travail, "elle se masque toute seule");
        assert_eq!(super::a_cote(ecran, ecran, &[r(0, 48)]), r(48, 1080), "elle est en haut");
        assert_eq!(super::a_cote(ecran, ecran, &[]), ecran, "il n'y en a pas");
    }
    #[test]
    fn animations_au_choix() {
        assert_eq!([(0, true), (0, false), (1, false), (2, true)].map(|(c, w)| super::sans_mouvement(c, w)), [false, true, false, true]);
    }
    #[test]
    fn toutes_les_icones_restent_lisibles() {
        // Quarante programmes : les icônes se serrent, puis les dernières passent derrière « … ».
        let p = planifier(&[0.0; 40], 20.0, 10.0, 150.0, 1150.0);
        assert!(p.cases.len() == 40 && p.largeur <= 1150.5 && p.cote >= 20.0, "{p:?}");
        assert!(p.cases.windows(2).all(|c| (c[0].0 + c[0].1 - c[1].0).abs() < 0.01), "les cases se touchent sans se couvrir");
        let p = planifier(&[0.0; 40], 20.0, 10.0, 150.0, 800.0);
        assert!(p.cases.len() == 27 && p.largeur <= 800.0 && p.pas == PAS_MINI, "{p:?}");
    }
    #[test]
    fn titres_raccourcis_avant_les_icones() {
        let noms = [200.0, 40.0, 0.0, 300.0];
        let large = planifier(&noms, 20.0, 10.0, 150.0, 2000.0);
        assert_eq!(large.cases.iter().map(|c| c.1).collect::<Vec<_>>(), [189.0, 79.0, 30.0, 189.0]);
        let serre = planifier(&noms, 20.0, 10.0, 150.0, 320.0);
        assert!(serre.largeur <= 320.0 && serre.cases[0].1 > 60.0 && serre.cote == 20.0, "{serre:?}");
        let rien = planifier(&noms, 20.0, 10.0, 150.0, 160.0);
        assert!(rien.cases.iter().all(|c| c.1 == 30.0), "plus de place pour les titres : {rien:?}");
    }
    #[test]
    fn plan_vide() {
        assert_eq!(planifier(&[], 20.0, 10.0, 150.0, 500.0).largeur, 0.0);
    }
}
