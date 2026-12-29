//! La barre : ses îlots, ce qu'ils contiennent, et ce que fait la souris dessus.
use crate::apercu::Apercu;
use crate::avis::{self, Avis, Clic};
use crate::clavier::windows_et;
use crate::decor::{Bord, Decor, BANDE};
use crate::dessin::{self, Img, Morceau, Morceau::*, Ton};
use crate::donnees::*;
use crate::commun::{Commun, Vue};
use crate::etats::Etats;
use crate::fenetres::{self, Entree, Epingle, Geste};
use crate::langue::{anglais, t};
use crate::musique::{self, Musique, Ordre, Piste};
use crate::panneau::{Action, Detail, Panneau};
use crate::recherche::Chercheur;
use crate::reglages::{Champ, Cote, Genre, Reglages};
use crate::surface::{Surface, MARGE};
use crate::{maintenant, noter, plateau, remplacer, systeme, M_PAPIER, T_APERCU, T_FERMER, T_FINIR, T_MENAGE, T_SOURIS_VIDE, T_VERRE, T_VOLUME};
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
/// Ce que Windows raconte : une fenêtre clignote, une autre passe devant.
pub const FLASH: u32 = 0x8006;
pub const DEVANT: [u32; 2] = [4, 0x8004];
/// Une case de bouton (Démarrer, recherche…), en unités.
const BOUTON: f32 = 30.0;
/// Place du trait entre les boutons et les programmes.
const TRAIT: f32 = 11.0;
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
    Programme(usize),
    Avis(usize),
    /// La flèche : les icônes que Windows range derrière la sienne.
    Caches,
    Rapides,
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
    pub trait_: Option<f32>,
}
/// `noms` : largeur du titre de chaque programme, 0 pour aucun. Ce qui manque de place raccourcit d'abord les titres, puis serre les icônes.
pub fn planifier(boutons: usize, noms: &[f32], cote: f32, large: f32, dispo: f32) -> Plan {
    let n = noms.len();
    let debut = BOUT + boutons as f32 * BOUTON + if boutons > 0 && n > 0 { TRAIT } else { 0.0 };
    let pas = cote + 10.0;
    let titre = |l: f32, max: f32| if l > 0.0 && max >= 28.0 { l.min(max) + 9.0 } else { 0.0 };
    let somme = |max: f32, pas: f32| debut + BOUT + noms.iter().map(|l| pas + titre(*l, max)).sum::<f32>();
    let mut max = large;
    while max >= 28.0 && somme(max, pas) > dispo {
        max -= 4.0;
    }
    let pas = if somme(max, pas) > dispo && n > 0 { ((dispo - debut - BOUT) / n as f32).min(pas).max(16.0) } else { pas };
    let mut x = debut;
    let cases = noms
        .iter()
        .map(|l| {
            let c = (x, pas + titre(*l, max));
            x += c.1;
            c
        })
        .collect();
    let largeur = if n + boutons == 0 { 0.0 } else { x + BOUT };
    Plan { largeur, cote: cote.min(pas - 4.0), pas, cases, trait_: (boutons > 0 && n > 0).then(|| debut - TRAIT / 2.0) }
}

pub struct Ilot {
    pub genre: Genre,
    pub verre: Glass,
    pub bord: Bord,
    boite: ContainerVisual,
    calque: Layer,
    morceaux: Vec<Morceau>,
    /// En pixels, dans la fenêtre de la barre.
    pub place: Rect,
}

/// Une icône de programme, qui répond à la souris.
pub struct Vignette {
    calque: Layer,
    cote: f32,
    pub taille: f32,
}

/// Ce que montre une case de programme.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub id: String,
    pub titre: String,
    pub fenetres: usize,
    pub actif: bool,
    pub alerte: bool,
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
    couverte: isize,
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
    fond_fait: Option<(u32, (i32, i32), (f32, f32), Color)>,
    k_fait: f32,
    /// Les fenêtres des programmes, à l'écran.
    pub dessous: Vec<RECT>,
    pub palette: Palette,
    pub mouvement: Motion,
    pub ilots: Vec<Ilot>,
    pub plan: Plan,
    pub boutons: Vec<Cible>,
    pub cases: Vec<Case>,
    /// Milieu et demi-largeur des cases près de l'heure dans leur îlot, en unités.
    pub places_avis: Vec<(f32, f32, Cible)>,
    pub vignettes: HashMap<String, Vignette>,
    boite_icones: ContainerVisual,
    pub panneau: Panneau,
    pub apercu: Apercu,
    pub recherche: Chercheur,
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
    alertes: HashSet<isize>,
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
    pub cachee: bool,
    /// Remplacent la vraie souris, la vraie fenêtre de devant, ce qui est dessous et les programmes pendant un scénario.
    #[cfg(feature = "scenario")]
    pub faux: (Option<(f32, f32)>, Option<isize>, Option<Vec<RECT>>, Option<Vec<fenetres::Programme>>),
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
fn infos(m: HMONITOR) -> MONITORINFO {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(m, &mut i) };
    i
}

impl Barre {
    pub fn nouvelle(c: &Rc<Commun>, s: Surface, numero: usize) -> Result<Barre> {
        let gfx = c.gfx.clone();
        let ui = UISettings::new()?;
        let mouvement = Motion { reduced: !ui.AnimationsEnabled().unwrap_or(true), ..Default::default() };
        let mut ilots = vec![];
        for genre in Genre::TOUS {
            let verre = Glass::new(&gfx, (1.0, 1.0))?;
            let boite = gfx.compositor.CreateContainerVisual()?;
            let calque = gfx.layer()?;
            boite.Children()?.InsertAtTop(&calque.visual)?;
            verre.content.Children()?.InsertAtTop(&boite)?;
            let bord = Bord::nouveau(&gfx, &verre)?;
            s.racine.Children()?.InsertAtTop(&verre.root)?;
            ilots.push(Ilot { genre, verre, bord, boite, calque, morceaux: vec![], place: Rect::default() });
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
            palette: Palette::new(true, rgb(0x6fb1ea), 0.62),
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
            boutons: vec![],
            cases: vec![],
            places_avis: vec![],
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
    pub fn relire(&mut self) -> bool {
        let (actuel, profils) = tailles(&lire(&self.ini).unwrap_or_default());
        let choisi = self.reglages.profil.as_ref().and_then(|n| profils.iter().find(|p| p.nom == *n)).cloned();
        let mut taille = choisi.unwrap_or(actuel);
        if self.reglages.de(Champ::Hauteur) >= 32 {
            taille.barre = self.reglages.de(Champ::Hauteur) as f32;
        }
        let jeu = self.opti.as_ref().is_some_and(|d| d.join("etat.json").is_file());
        if let Some(t) = self.opti.as_ref().and_then(|d| lire(&d.join("Application\\Donnees\\batteries.tsv"))) {
            self.batteries = batteries(&t, maintenant());
        }
        let change = taille != self.taille || jeu != self.jeu || self.style.is_none();
        // Les deux couleurs d'Opti Monor : bleu en bureautique, orange en jeu.
        let accent = match COULEURS[self.reglages.de(Champ::Couleur) as usize].1 {
            0 => {
                if jeu {
                    0xff8a5b
                } else {
                    0x6fb1ea
                }
            }
            c => c,
        };
        self.palette = Palette::new(true, rgb(accent), 0.62);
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
        ((self.taille.barre + 2.0 * self.reglages.de(Champ::Jour) as f32) * self.k).round() as i32
    }
    /// Chaque minute, pendant qu'elle remplace celle de Windows : les fenêtres s'arrêtent-elles bien à elle ?
    pub fn tenir_la_place(&mut self) {
        let (haut, besoin) = (self.reglages.oui(Champ::Haut), self.besoin());
        remplacer::tenir_la_place(self.s.f, self.moniteur, self.ecran, haut, besoin, &mut self.prise);
    }
    /// Prendre la mesure de l'écran choisi et poser la fenêtre dessus.
    pub fn installer(&mut self) -> Result<()> {
        let m = self.mon_ecran();
        let i = infos(m);
        self.moniteur = m.0 as isize;
        // À la place de celle de Windows, la barre va jusqu'au bord. À côté, elle se pose sur elle.
        let libre = if remplacer::actif() { i.rcMonitor } else { i.rcWork };
        let jour = self.reglages.de(Champ::Jour) as f32;
        unsafe {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            (self.k, self.ecran) = (x as f32 / 96.0, i.rcMonitor);
            let h = ((self.taille.barre + 2.0 * MARGE) * self.k).round() as i32;
            let l = libre.right - libre.left;
            let bord = ((MARGE - jour) * self.k).round() as i32;
            let haut = if self.reglages.oui(Champ::Haut) { libre.top - bord } else { libre.bottom - h + bord };
            self.coin = (libre.left, haut);
            self.dim = (l as f32, h as f32);
            self.s.placer(self.coin.0, self.coin.1, l, h);
        }
        let haut = self.reglages.oui(Champ::Haut);
        // Pendant qu'une réglette glisse, les autres fenêtres ne changent pas de taille à chaque image.
        if !self.panneau.glisse() {
            let besoin = self.besoin();
            remplacer::reserver(self.s.f, self.ecran, haut, besoin, &mut self.prise);
        }
        let h = ((BANDE * self.k) as i32).min(self.ecran.bottom - self.ecran.top);
        let bande = if haut { RECT { bottom: self.ecran.top + h, ..self.ecran } } else { RECT { top: self.ecran.bottom - h, ..self.ecran } };
        let (relire, premier) = (std::mem::take(&mut self.papier_vieux), self.style.is_none() && self.fond.is_none());
        self.decor.preparer(bande, haut, self.reglages.de(Champ::Verre) as f32 / 100.0, relire, (self.s.f.0 as isize, M_PAPIER), premier);
        self.dire_vue();
        for i in &mut self.ilots {
            i.verre.resize_overlay(self.dim.0, self.dim.1)?;
            i.morceaux.clear();
        }
        self.cases.clear();
        // Ce qui dépend seulement de l'échelle de l'écran sert encore : une réglette qu'on fait glisser ne refabrique pas tout.
        if self.style.is_none() || self.k_fait != self.k {
            self.style = Some(GlassStyle::new(&self.gfx, Backdrop::Solid, self.k, 0.55)?);
            self.vignettes.clear();
            (self.k_fait, self.fond) = (self.k, None);
        }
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
        let cle = (self.decor.serie, self.coin, self.dim, self.palette.solid);
        let fond = match self.fond.take().filter(|_| self.fond_fait == Some(cle)) {
            Some(f) => f,
            None => self.decor.fond(&self.gfx, (self.coin.0 as f32, self.coin.1 as f32), self.dim, &self.palette)?,
        };
        self.fond_fait = Some(cle);
        style.backdrop = Backdrop::Wallpaper(fond.brush().cast::<CompositionBrush>()?);
        for i in &mut self.ilots {
            i.verre.style(style, &self.palette)?;
            i.bord.oublier();
        }
        self.fond = Some(fond);
        for p in [&mut self.panneau.p, &mut self.apercu.p, &mut self.recherche.p] {
            if p.ouverte {
                p.tapisser(&self.gfx, &self.decor, style, &self.palette)?;
            }
        }
        self.eclairer()
    }

    /// Une fenêtre passe-t-elle sous cet endroit ?
    fn couvert(dessous: &[RECT], r: Rect, coin: (f32, f32)) -> bool {
        let (x, y) = (r.x + coin.0, r.y + coin.1);
        dessous.iter().any(|d| (d.left as f32) < x + r.w && d.right as f32 > x && (d.top as f32) < y + r.h && d.bottom as f32 > y)
    }
    /// Calcule la lumière au bord de chaque verre qui a changé, et rappelle tant que quelque chose bouge.
    pub fn eclairer(&mut self) -> Result<()> {
        if self.style.is_none() {
            return Ok(());
        }
        let anime = !self.mouvement.reduced;
        let (k, serie, pal) = (self.k, self.decor.serie, self.palette);
        let rond = self.reglages.de(Champ::Rond) as f32 / 100.0;
        let mut encore = false;
        let coin = (self.coin.0 as f32, self.coin.1 as f32);
        let (doux, net) = self.decor.vue(coin, &pal);
        // Un îlot qui a sa couleur la porte aussi dans son verre.
        let propres: Vec<Option<Palette>> = self.ilots.iter().map(|i| (self.reglages.pose(i.genre).couleur > 0).then(|| self.palette_de(i.genre))).collect();
        let mut travaux = vec![];
        let mut neufs = vec![];
        for (n, i) in self.ilots.iter_mut().enumerate().filter(|(_, i)| i.place.w > 0.0) {
            i.bord.couvert = Self::couvert(&self.dessous, i.place, coin);
            encore |= i.bord.voiler(anime);
            let mut m = self.decor.matiere(i.bord.voile, false, propres[n].as_ref().unwrap_or(&pal));
            if let Some(p) = &propres[n] {
                (m.teinte, m.mini) = (p.solid.mix(p.accent, 0.3), m.mini.max(0.36));
            }
            if let Some(t) = i.bord.travail(i.place, i.place.h / 2.0 * rond, k, serie, m) {
                neufs.push((n, m));
                travaux.push(t);
            }
        }
        verre::eclairer(travaux, &doux, &net);
        for (n, m) in neufs {
            let i = &self.ilots[n];
            i.bord.poser(&i.verre, i.place, &m)?;
        }
        for i in self.ilots.iter_mut().filter(|i| i.place.w > 0.0) {
            encore |= i.bord.suivre(&i.verre, anime)?;
        }
        for p in [&mut self.panneau.p, &mut self.apercu.p, &mut self.recherche.p] {
            if !p.ouverte {
                continue;
            }
            let coin = (p.fenetre.x, p.fenetre.y);
            let r = p.verre.target();
            p.bord.couvert = Self::couvert(&self.dessous, r.rect, coin);
            encore |= p.bord.voiler(anime);
            let m = self.decor.matiere(p.bord.voile, true, &pal);
            if let Some(t) = p.bord.travail(r.rect, r.radius, k, serie, m) {
                let (doux, net) = self.decor.vue(coin, &pal);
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

    fn contenu(&self, g: Genre) -> Vec<Morceau> {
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
        match g {
            Genre::Mode => {
                let mut v = vec![Icone(if self.jeu { '\u{E7FC}' } else { '\u{E821}' }, 15.0, Ton::Accent)];
                if r.oui(Champ::Etat) {
                    v.extend([Espace(7.0), mot(t(if self.jeu { "Jeu" } else { "Bureautique" }), Ton::Texte)]);
                }
                v
            }
            Genre::Programmes => vec![],
            Genre::Musique => {
                if let Some((v, _)) = self.volume {
                    return vec![Icone(if v == 0.0 { '\u{E74F}' } else { '\u{E767}' }, 15.0, Ton::Accent), Espace(8.0), Anneau(v, Ton::Accent), Espace(8.0), Fixe(pour_cent(v), 12.0, 600, Ton::Texte, 40.0)];
                }
                let Some(p) = &self.piste else { return vec![] };
                let cote = (self.taille.barre - 14.0).min(34.0);
                let mut m = match &self.pochette {
                    Some((_, b)) => vec![Image(Img(b.clone()), cote)],
                    None => vec![Icone('\u{EC4F}', 16.0, Ton::Accent)],
                };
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
                for (c, n, i, x) in [(Champ::Processeur, "CPU", '\u{E950}', Some(m.cpu)), (Champ::Graphique, "GPU", '\u{E7F4}', m.gpu), (Champ::Memoire, "RAM", '\u{E964}', Some(m.ram))] {
                    let Some(x) = x.filter(|_| r.oui(c)) else { continue };
                    let (nombre, ton) = (format!("{}", (x * 100.0).round() as i32), Ton::charge(x));
                    let texte = if ton == Ton::Accent { Ton::Texte } else { ton };
                    match r.de(Champ::Mesures) {
                        0 => {
                            entre(&mut v, 5.0);
                            v.push(Pile(n.into(), nombre, texte, 24.0));
                        }
                        1 => {
                            entre(&mut v, 6.0);
                            v.push(Rond(i, x, ton, 25.0));
                        }
                        _ => {
                            entre(&mut v, 8.0);
                            v.extend([Anneau(x, ton), Espace(6.0), Texte(n.into(), 10.5, 500, Ton::Pale, 0.0), Espace(4.0), Fixe(pour_cent(x), 12.0, 600, Ton::Texte, 36.0)]);
                        }
                    }
                }
                if let Some(e) = m.ecrans.first().filter(|_| r.oui(Champ::Hertz)) {
                    entre(&mut v, 6.0);
                    v.push(Pile("Hz".into(), e.1.to_string(), Ton::Texte, 26.0));
                }
                v
            }
            Genre::Batteries => {
                let mut v = vec![];
                for b in &self.batteries {
                    let ton = Ton::batterie(b.pourcent, b.charge);
                    let i = icone_batterie(&b.genre);
                    match r.de(Champ::Piles) {
                        0 => {
                            entre(&mut v, 6.0);
                            v.push(Rond(i, b.pourcent as f32 / 100.0, if ton == Ton::Texte { Ton::Accent } else { ton }, 25.0));
                        }
                        1 => {
                            entre(&mut v, 9.0);
                            v.extend([Icone(i, 14.0, if b.charge { Ton::Bon } else { Ton::Pale }), Espace(3.0), mot(&b.pourcent.to_string(), ton)]);
                        }
                        _ => {
                            entre(&mut v, 11.0);
                            v.extend([Icone(i, 15.0, if b.charge { Ton::Bon } else { Ton::Pale }), Espace(5.0), mot(&pour_cent(b.pourcent as f32 / 100.0), ton)]);
                        }
                    }
                }
                v
            }
            Genre::Avis => {
                let mut v = vec![];
                for a in &self.avis {
                    entre(&mut v, 8.0);
                    v.push(match self.images_avis.get(&a.id) {
                        Some((_, b)) => Image(Img(b.clone()), 16.0),
                        None => Icone('\u{ECAA}', 14.0, Ton::Pale),
                    });
                }
                if !self.caches.is_empty() {
                    entre(&mut v, 8.0);
                    v.push(Icone(if r.oui(Champ::Haut) { '\u{E70D}' } else { '\u{E70E}' }, 11.0, Ton::Texte));
                }
                if r.oui(Champ::Rapides) {
                    entre(&mut v, 8.0);
                    if r.oui(Champ::Etats) {
                        v.extend([Icone(self.etats.dessin_reseau(), 14.0, Ton::Texte), Espace(5.0), Icone(self.etats.dessin_son(), 14.0, Ton::Texte)]);
                        if let Some(p) = self.etats.dessin_pile() {
                            v.extend([Espace(5.0), Icone(p, 15.0, Ton::Texte)]);
                        }
                    } else {
                        v.push(Icone('\u{E9E9}', 14.0, Ton::Texte));
                    }
                }
                v
            }
            Genre::Heure => {
                let h = unsafe { GetLocalTime() };
                let heure = if r.oui(Champ::Secondes) { format!("{:02}:{:02}:{:02}", h.wHour, h.wMinute, h.wSecond) } else { format!("{:02}:{:02}", h.wHour, h.wMinute) };
                let mut v = vec![];
                if r.oui(Champ::Jourdate) {
                    let j: String = t(JOURS[jour_semaine(h.wYear as i32, h.wMonth as u32, h.wDay as u32)]).chars().take(3).collect();
                    v.extend([Texte(format!("{j}{} {}", if anglais() { "" } else { "." }, h.wDay), 11.5, 400, Ton::Pale, 0.0), Espace(7.0)]);
                }
                v.push(Texte(heure, 13.0, 650, Ton::Texte, 0.0));
                if r.oui(Champ::Cloche) {
                    v.extend([Espace(8.0), Icone('\u{EA8F}', 13.0, Ton::Texte)]);
                }
                v
            }
        }
    }

    pub fn nom_de(&mut self, e: &Entree) -> String {
        self.c.nom(&e.cle, &e.chemin)
    }
    /// Les couleurs d'un îlot : celles de la barre, sauf s'il en a une à lui.
    pub fn palette_de(&self, g: Genre) -> Palette {
        match COULEURS[self.reglages.pose(g).couleur as usize].1 {
            0 => self.palette,
            c => Palette::new(true, rgb(c), 0.62),
        }
    }
    pub fn image_avis(&self, id: &str) -> Option<Rc<Bitmap>> {
        self.images_avis.get(id).map(|i| i.1.clone())
    }
    /// Dit ce qui est à l'écran : rien d'autre n'est mesuré.
    pub fn dire_vue(&self) {
        self.c.voir(self.numero, Some(Vue { cachee: self.cachee, systeme: self.reglages.pose(Genre::Systeme).montre, detail: self.panneau.ouvert == Some(Detail::Ilot(Genre::Systeme)) }));
    }

    /// Repeindre ce qui a changé, puis ranger les îlots. Rien ne bouge si rien n'a changé.
    pub fn refaire(&mut self, doux: bool) -> Result<()> {
        let (k, h) = (self.k, self.taille.barre);
        let mut change = !doux;
        for n in 0..self.ilots.len() {
            let genre = self.ilots[n].genre;
            if genre == Genre::Programmes {
                continue;
            }
            let m = self.contenu(genre);
            if m == self.ilots[n].morceaux && doux {
                continue;
            }
            change = true;
            let l = dessin::largeur(&m, &self.gfx.shared);
            let pal = self.palette_de(genre);
            let i = &mut self.ilots[n];
            i.morceaux = m;
            // Un îlot n'est jamais plus étroit que haut : une seule icône donne un rond.
            i.place.w = if i.morceaux.is_empty() || l == 0.0 { 0.0 } else { ((l + 2.0 * BOUT + 2.0).max(h) * k).round() };
            if i.place.w > 0.0 {
                i.verre.pin(&i.boite, i.place.w, h * k)?;
                let (morceaux, pal, marge) = (&i.morceaux, &pal, (i.place.w / k - l) / 2.0);
                i.calque.paint(i.place.w / k, h, k, |p| dessin::peindre(morceaux, p, marge, pal))?;
                if genre == Genre::Avis {
                    let mut x = marge;
                    self.places_avis.clear();
                    let (nombre, fleche) = (self.avis.len(), !self.caches.is_empty() as usize);
                    for m in i.morceaux.iter() {
                        let l = m.largeur(&self.gfx.shared);
                        if !matches!(m, Espace(_)) {
                            let c = self.places_avis.len();
                            match self.places_avis.last_mut() {
                                // Le réseau, le son et la batterie font un seul bouton.
                                Some(p) if p.2 == Cible::Rapides => {
                                    let debut = p.0 - p.1;
                                    (p.0, p.1) = ((debut + x + l) / 2.0, (x + l - debut) / 2.0);
                                }
                                _ => self.places_avis.push((x + l / 2.0, l / 2.0, if c < nombre { Cible::Avis(c) } else if c < nombre + fleche { Cible::Caches } else { Cible::Rapides })),
                            }
                        }
                        x += l;
                    }
                }
            }
        }
        change |= self.refaire_programmes(!doux)?;
        if change {
            self.ranger(doux)?;
        }
        self.repeindre_panneau()
    }

    /// Les programmes prennent la place que les autres îlots laissent. Vrai si leur largeur a changé.
    fn refaire_programmes(&mut self, tout: bool) -> Result<bool> {
        let r = &self.reglages;
        let montre = r.pose(Genre::Programmes).montre;
        self.boutons = [(Champ::Demarrer, Cible::Demarrer), (Champ::Rechercher, Cible::Rechercher), (Champ::Taches, Cible::Taches), (Champ::Bureau, Cible::Bureau)].into_iter().filter(|b| r.oui(b.0)).map(|b| b.1).collect();
        let mode = r.de(Champ::Noms);
        let cases: Vec<Case> = self
            .entrees
            .iter()
            .map(|e| {
                let actif = e.fenetres.contains(&self.devant);
                let titre = if mode == 2 || (mode == 1 && actif) { e.fenetres.iter().find(|f| **f == self.devant).or(e.fenetres.first()).map(|f| fenetres::titre(*f)).unwrap_or_default() } else { String::new() };
                Case { id: e.id.clone(), titre, fenetres: e.fenetres.len(), actif, alerte: e.fenetres.iter().any(|f| self.alertes.contains(f)) }
            })
            .collect();
        let jour = r.de(Champ::Jour) as f32;
        let autres: f32 = self.ilots.iter().filter(|i| i.genre != Genre::Programmes && i.place.w > 0.0).map(|i| i.place.w / self.k + jour).sum();
        let noms: Vec<f32> = cases.iter().map(|c| if c.titre.is_empty() { 0.0 } else { self.gfx.shared.measure(&c.titre, 11.5, 500, None).0.ceil() + 2.0 }).collect();
        let cote = (self.taille.programme() * r.de(Champ::Icones) as f32 / 100.0).min(self.taille.barre - 10.0);
        let mut plan = planifier(self.boutons.len(), &noms, cote.round(), r.de(Champ::Large) as f32, self.dim.0 / self.k - 2.0 * BORD - autres);
        if !montre {
            plan.largeur = 0.0;
        }
        if !tout && plan == self.plan && cases == self.cases {
            return Ok(false);
        }
        let large = plan.largeur != self.plan.largeur || tout;
        (self.plan, self.cases) = (plan, cases);
        self.ilots[Genre::Programmes as usize].place.w = (self.plan.largeur * self.k).round();
        self.peindre_programmes()?;
        Ok(large)
    }

    /// Les icônes des programmes : un repère sous ceux qui sont ouverts, un fond pour celui qui est devant.
    fn peindre_programmes(&mut self) -> Result<()> {
        let i = &self.ilots[Genre::Programmes as usize];
        if i.place.w == 0.0 {
            return Ok(());
        }
        let (k, h, pal) = (self.k, self.taille.barre, &self.palette_de(Genre::Programmes));
        let (plan, cases, boutons, vise) = (&self.plan, &self.cases, &self.boutons, self.vise);
        let en_bas = !self.reglages.oui(Champ::Haut);
        i.verre.pin(&i.boite, i.place.w, h * k)?;
        i.calque.paint(i.place.w / k, h, k, |p| {
            let plein = |x: f32, l: f32| rect(x + 1.0, 4.0, l - 2.0, h - 8.0);
            let rond = 9.0_f32.min((h - 8.0) / 2.0);
            for (n, b) in boutons.iter().enumerate() {
                let c = rect(BOUT + n as f32 * BOUTON, 0.0, BOUTON, h);
                if vise == Some(*b) {
                    p.fill(plein(c.x, c.w), rond, pal.track);
                }
                match b {
                    Cible::Demarrer => {
                        // Quatre petits carrés : le logo de Windows.
                        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                            p.fill(rect(c.cx() - 7.0 + x * 7.6, c.cy() - 7.0 + y * 7.6, 6.6, 6.6), 1.2, pal.accent);
                        }
                    }
                    Cible::Rechercher => p.icon('\u{E721}', c, 14.0, pal.text),
                    Cible::Taches => p.icon('\u{E7C4}', c, 14.0, pal.text),
                    _ => p.icon('\u{E7F4}', c, 14.0, pal.text),
                }
            }
            if let Some(x) = plan.trait_ {
                p.fill(rect(x - 0.5, h * 0.28, 1.0, h * 0.44), 0.5, pal.track);
            }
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
                let (milieu, y) = (x + plan.pas / 2.0, if en_bas { h - 6.0 } else { 6.0 });
                if c.actif || c.alerte {
                    p.fill(rect(milieu - 5.5, y - 1.25, 11.0, 2.5), 1.25, if c.alerte && !c.actif { pal.warn } else { pal.accent });
                } else {
                    let points = c.fenetres.min(3);
                    for f in 0..points {
                        p.circle(milieu + (f as f32 - (points as f32 - 1.0) / 2.0) * 4.6, y, 1.3, pal.dim);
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
        for (a, e) in cases.iter().zip(&self.entrees) {
            if self.vignettes.contains_key(&a.id) {
                continue;
            }
            neuf = true;
            // Pas encore arrivée : une place pâle, le temps que l'aide la lise.
            let img = self.c.icone(&e.cle, &e.chemin);
            let calque = self.gfx.layer()?;
            // Peinte un peu plus grande que montrée : elle reste nette quand elle grossit.
            calque.paint(cote, cote, k * 1.25, |p| match &img {
                Some(Some(b)) => p.image_fit(b, p.area(), 1.0),
                Some(None) => p.icon('\u{ECAA}', p.area(), cote * 0.8, pal.dim),
                None => p.fill(p.area().inset(1.0, 1.0), cote * 0.28, pal.track),
            })?;
            calque.stretch()?;
            calque.visual.SetSize(Vector2 { X: cote * k, Y: cote * k })?;
            calque.visual.SetCenterPoint(Vector3 { X: cote * k / 2.0, Y: cote * k / 2.0, Z: 0.0 })?;
            self.vignettes.insert(a.id.clone(), Vignette { calque, cote, taille: 1.0 });
        }
        if neuf {
            enfants.RemoveAll()?;
        }
        for (a, (x, _)) in cases.iter().zip(&plan.cases) {
            let v = &self.vignettes[&a.id];
            v.calque.visual.SetOffset(Vector3 { X: ((x + (plan.pas - cote) / 2.0) * k).round(), Y: ((h - cote) / 2.0 * k - 1.0).round(), Z: 0.0 })?;
            if neuf {
                enfants.InsertAtTop(&v.calque.visual)?;
            }
        }
        Ok(())
    }

    fn ranger(&mut self, doux: bool) -> Result<()> {
        let (k, h) = (self.k, (self.taille.barre * self.k).round());
        let (jour, bord) = (self.reglages.de(Champ::Jour) as f32 * k, BORD * k);
        let haut = self.reglages.oui(Champ::Haut);
        let y = if haut { self.dim.1 - h - MARGE * k } else { MARGE * k };
        let rayon = h / 2.0 * self.reglages.de(Champ::Rond) as f32 / 100.0;
        let de = |c: Option<Cote>| -> Vec<Genre> { self.reglages.ilots.iter().filter(|p| c.is_none_or(|c| p.cote == c) && self.ilots[p.genre as usize].place.w > 0.0).map(|p| p.genre).collect() };
        let somme = |g: &[Genre]| g.iter().map(|g| self.ilots[*g as usize].place.w).sum::<f32>() + jour * g.len().saturating_sub(1) as f32;
        // Un groupe part d'un point, et garde ce point quand sa largeur change.
        let groupes: Vec<(Vec<Genre>, f32, f32)> = if self.reglages.oui(Champ::Centre) {
            let tous = de(None);
            let x = ((self.dim.0 - somme(&tous)) / 2.0).max(bord);
            vec![(tous, x, 0.5)]
        } else {
            let (g, m, d) = (de(Some(Cote::Gauche)), de(Some(Cote::Milieu)), de(Some(Cote::Droite)));
            let droite = self.dim.0 - bord - somme(&d);
            let gauche = bord + somme(&g);
            let l = somme(&m);
            // Le groupe du milieu est au milieu de l'écran, sauf si un autre y arrive déjà.
            let milieu = ((self.dim.0 - l) / 2.0).min(droite - l - jour).max(gauche + jour);
            vec![(g, bord, 0.0), (m, milieu, 0.5), (d, droite, 1.0)]
        };
        for i in self.ilots.iter().filter(|i| i.place.w == 0.0 && i.verre.visible()) {
            i.verre.pop_out(self.mouvement.popover())?;
        }
        for (g, mut x, ancre) in groupes {
            for g in g {
                let i = &mut self.ilots[g as usize];
                i.place = rect(x.round(), y, i.place.w, h);
                i.verre.set_anchor(ancre, 1.0)?;
                let but = Shape { rect: i.place, radius: rayon };
                if i.verre.visible() {
                    // Un chiffre de plus ou de moins : inutile de faire glisser l'îlot pour si peu.
                    let avant = i.verre.target().rect;
                    let loin = (avant.w - but.rect.w).abs() + (avant.x - but.rect.x).abs() > 26.0 * k;
                    i.verre.move_to(but, if doux && loin { self.mouvement.panel() } else { None })?;
                } else {
                    i.verre.move_to(but, None)?;
                    i.verre.pop_in((i.place.cx(), i.place.bottom()), self.mouvement.popover())?;
                }
                x += i.place.w + jour;
            }
        }
        let prises: Vec<(Rect, f32)> = self.ilots.iter().filter(|i| i.place.w > 0.0).map(|i| (self.prise_de(i.place), rayon)).collect();
        self.s.prendre(&prises);
        if remplacer::actif() && self.numero == 0 {
            self.placer_avis();
        }
        self.eclairer()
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
    fn fenetre_devant(&self) -> HWND {
        #[cfg(feature = "scenario")]
        if let Some(f) = self.faux.1 {
            return fenetres::h(f);
        }
        unsafe { GetForegroundWindow() }
    }
    /// Là où un îlot prend la souris. À la place de la barre de Windows, il la prend jusqu'au bord de l'écran, comme elle :
    /// on peut y jeter la souris sans viser.
    fn prise_de(&self, r: Rect) -> Rect {
        match (remplacer::actif(), self.reglages.oui(Champ::Haut)) {
            (false, _) => r,
            (_, true) => rect(r.x, 0.0, r.w, r.bottom()),
            (_, false) => rect(r.x, r.y, r.w, self.dim.1 - r.y),
        }
    }
    fn curseur(&self) -> (f32, f32) {
        let p = self.pointeur();
        ((p.x - self.coin.0) as f32, (p.y - self.coin.1) as f32)
    }
    /// Ce qu'il y a sous ce point d'un îlot, `x` en unités depuis son bord gauche.
    fn cible_dans(&self, n: usize, x: f32) -> Cible {
        let genre = self.ilots[n].genre;
        match genre {
            Genre::Programmes => {
                let b = (x - BOUT) / BOUTON;
                if b < self.boutons.len() as f32 && !self.boutons.is_empty() {
                    return self.boutons[(b.max(0.0)) as usize];
                }
                self.plan.cases.iter().position(|c| x >= c.0 && x < c.0 + c.1).map_or(Cible::Ilot(genre), Cible::Programme)
            }
            Genre::Avis => self.places_avis.iter().min_by(|a, b| ((a.0 - x).abs() - a.1).total_cmp(&((b.0 - x).abs() - b.1))).map_or(Cible::Ilot(genre), |p| p.2),
            g => Cible::Ilot(g),
        }
    }
    /// La place d'une cible à l'écran, en pixels.
    pub fn place_de(&self, c: Cible) -> Rect {
        let (k, h) = (self.k, self.taille.barre);
        let dans = |g: Genre, x: f32, l: f32| {
            let i = self.ilot(g).place;
            rect(i.x + x * k, i.y, l * k, h * k)
        };
        let r = match c {
            Cible::Programme(n) => self.plan.cases.get(n).map_or(self.ilot(Genre::Programmes).place, |c| dans(Genre::Programmes, c.0, c.1)),
            Cible::Ilot(g) => self.ilot(g).place,
            Cible::Avis(_) | Cible::Caches | Cible::Rapides => self.places_avis.iter().find(|p| p.2 == c).map_or(self.ilot(Genre::Avis).place, |p| dans(Genre::Avis, p.0 - p.1 - 4.0, 2.0 * p.1 + 8.0)),
            b => dans(Genre::Programmes, BOUT + self.boutons.iter().position(|x| *x == b).unwrap_or(0) as f32 * BOUTON, BOUTON),
        };
        r.offset(self.coin.0 as f32, self.coin.1 as f32)
    }

    /// La souris a bougé sur la barre, ou l'a quittée.
    pub fn souris(&mut self, dehors: bool) -> Result<()> {
        let (x, y) = self.curseur();
        let dessus = if dehors { None } else { self.ilots.iter().position(|i| i.place.w > 0.0 && self.prise_de(i.place).contains(x, y)) };
        if dessus != self.dessus {
            let sens = if self.reglages.oui(Champ::Haut) { 2.0 } else { -2.0 };
            if let Some(n) = self.dessus {
                self.ilots[n].verre.lift(0.0, self.mouvement.retreat())?;
                self.ilots[n].verre.press(false, self.mouvement.bounce())?;
            }
            if let Some(n) = dessus {
                self.ilots[n].verre.lift(sens * self.k, self.mouvement.follow())?;
            }
            self.dessus = dessus;
        }
        let vise = dessus.map(|n| self.cible_dans(n, (x - self.ilots[n].place.x) / self.k));
        if vise == self.vise {
            return Ok(());
        }
        self.vise = vise;
        self.appuye = self.appuye.filter(|a| Some(*a) == vise);
        self.grossir()?;
        self.peindre_programmes()?;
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
        self.souris(false)?;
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
        if !matches!(c, Cible::Ilot(_) | Cible::Caches) {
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
            Cible::Rapides => windows_et(Some(VK_A)),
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
            // Le bouton lecture est au bout de l'îlot : il répond sans ouvrir le panneau.
            Cible::Ilot(Genre::Musique) if self.curseur().0 > self.ilot(Genre::Musique).place.right() - 32.0 * self.k => return self.agir(Action::Musique(Ordre::LecturePause)),
            // La cloche est au bout de l'heure : les notifications de Windows.
            Cible::Ilot(Genre::Heure) if self.reglages.oui(Champ::Cloche) && self.curseur().0 > self.ilot(Genre::Heure).place.right() - 30.0 * self.k => {
                self.fermer_panneau()?;
                windows_et(Some(VK_N));
            }
            Cible::Ilot(Genre::Programmes) => {}
            Cible::Ilot(g) => {
                self.fermer_apercu()?;
                return self.ouvrir(Detail::Ilot(g));
            }
        }
        self.fermer_apercu()
    }
    pub fn ouvrir_programme(&self, quoi: &str) {
        #[cfg(feature = "scenario")]
        crate::scenario::noter_ouverture(quoi);
        #[cfg(not(feature = "scenario"))]
        self.c.ouvrir(quoi);
    }
    /// La barre montre tout de suite ce que Windows va faire, puis le lui demande : le clic se voit sans attendre.
    fn passer_devant(&mut self, f: isize) -> Result<()> {
        self.devant = f;
        self.alertes.remove(&f);
        if self.refaire_programmes(false)? {
            self.ranger(true)?;
        }
        Ok(())
    }
    pub fn mettre_devant(&mut self, f: isize) -> Result<()> {
        self.passer_devant(f)?;
        fenetres::montrer(f);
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
            // Ailleurs sur la barre : ce que la personne a choisi.
            Some(Cible::Ilot(_)) => match self.reglages.de(Champ::Milieu) {
                1 => windows_et(Some(VK_D)),
                2 => musique::couper()?,
                3 => self.ouvrir_programme("taskmgr.exe"),
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    // ------------------------------------------------- Ce que Windows raconte ------

    /// Windows prévient : une fenêtre demande de l'attention, ou vient de passer devant.
    pub fn nouvelle_de_windows(&mut self, quoi: u32, f: isize) -> Result<()> {
        if quoi == FLASH && f != self.devant && self.alertes.insert(f) {
            self.refaire_programmes(false)?;
        }
        if DEVANT.contains(&quoi) {
            self.alertes.remove(&f);
        }
        Ok(())
    }

    /// Cette fenêtre est-elle le jeu qui cache la barre ?
    pub fn couverte_par(&self, f: HWND) -> bool {
        self.cachee && self.couverte == f.0 as isize
    }
    /// Un jeu ou une vidéo en plein écran sur cet écran : la barre s'efface et ne mesure plus rien.
    pub fn ceder(&mut self) -> Result<()> {
        let vraie = self.fenetre_devant();
        let cacher = if fenetres::plein_ecran(vraie, self.ecran) {
            self.couverte = vraie.0 as isize;
            true
        } else {
            // On clique sur un autre écran : le jeu est toujours là sur celui-ci, la barre ne revient pas par-dessus.
            let ailleurs = unsafe { MonitorFromWindow(vraie, MONITOR_DEFAULTTONULL) }.0 as isize != self.moniteur;
            self.couverte != 0 && ailleurs && fenetres::visible(self.couverte) && fenetres::plein_ecran(fenetres::h(self.couverte), self.ecran)
        };
        if !cacher {
            self.couverte = 0;
        }
        if cacher != self.cachee {
            self.cachee = cacher;
            if cacher {
                self.arreter(T_APERCU);
                self.panneau.ouvert = None;
                self.apercu.vider();
                for p in [&mut self.panneau.p, &mut self.apercu.p, &mut self.recherche.p] {
                    p.disparaitre()?;
                }
            }
            self.dire_vue();
            self.s.montrer(!cacher);
            if !cacher {
                // L'heure et le reste ont vieilli pendant ce temps.
                self.relire();
                self.lire_avis()?;
                self.refaire(true)?;
            }
        }
        Ok(())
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
            return Ok(());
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
                self.fermer_recherche()?;
            }
        }
        if p != self.programmes {
            self.programmes = p;
            self.ranger_entrees();
            self.c.oublier_icones(|c| self.entrees.iter().any(|e| e.cle == c));
        }
        let dessous = fenetres::places(&self.programmes);
        #[cfg(feature = "scenario")]
        let dessous = self.faux.2.clone().unwrap_or(dessous);
        let bouge = dessous != self.dessous;
        self.dessous = dessous;
        if self.refaire_programmes(false)? {
            self.ranger(true)?;
        } else if bouge {
            self.eclairer()?;
        }
        self.suivre_apercu()
    }
    /// Les programmes épinglés ont changé.
    pub fn appliquer_entrees(&mut self) -> Result<()> {
        if !self.cachee && self.refaire_programmes(false)? {
            self.ranger(true)?;
        }
        Ok(())
    }
    /// L'aide a lu ces icônes : elles prennent leur place.
    pub fn icones_pretes(&mut self, cles: &[String]) -> Result<()> {
        let a_refaire: Vec<String> = self.entrees.iter().filter(|e| cles.contains(&e.cle)).map(|e| e.id.clone()).collect();
        if a_refaire.is_empty() || self.cachee {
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
        if self.cachee {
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
        let img = p.as_ref().and_then(|p| p.pochette.clone());
        let pareille = matches!((&img, &self.pochette), (Some((_, a)), Some((b, _))) if Arc::ptr_eq(a, b));
        if !pareille {
            self.pochette = img.map(|(c, px)| (px.clone(), Bitmap::new(c, c, px.to_vec())));
        }
        self.piste = p;
        if self.cachee { Ok(()) } else { self.refaire(true) }
    }
    pub fn lire_avis(&mut self) -> Result<()> {
        let v = self.c.avis();
        self.ranger_avis(&v)
    }
    pub fn ranger_avis(&mut self, tous: &[Avis]) -> Result<()> {
        // Les logos de batterie d'Opti Monor : la barre a déjà son îlot de batteries.
        let deja = self.reglages.pose(Genre::Batteries).montre;
        let v: Vec<Avis> = tous.iter().filter(|a| !(deja && a.chemin.to_lowercase().ends_with("\\lanceur\\batteries.exe"))).cloned().collect();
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
        if self.cachee { Ok(()) } else { self.refaire(true) }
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
        self.change |= garder;
        if garder {
            if let Err(e) = self.reglages.garder() {
                noter(&format!("réglages non gardés : {e}"));
            }
        }
        if garder && !crate::prendre_raccourci(self.c.chef, self.reglages.oui(Champ::Raccourci)) {
            // Un autre programme l'a déjà : l'interrupteur se remet sur non, plutôt que de mentir.
            self.reglages.mettre(Champ::Raccourci, 0);
        }
        self.relire();
        self.relire_epingles();
        self.installer()?;
        if self.panneau.ouvert.is_some() {
            self.replacer_panneau()?;
        }
        Ok(())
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
    fn toutes_les_icones_tiennent() {
        // Quarante programmes sur un écran de 2560 : les icônes se serrent, aucune ne disparaît.
        let p = planifier(3, &[0.0; 40], 20.0, 150.0, 900.0);
        assert_eq!(p.cases.len(), 40);
        assert!(p.largeur <= 900.5 && p.cote >= 12.0, "{p:?}");
        assert!(p.cases.windows(2).all(|c| (c[0].0 + c[0].1 - c[1].0).abs() < 0.01), "les cases se touchent sans se couvrir");
    }
    #[test]
    fn titres_raccourcis_avant_les_icones() {
        let noms = [200.0, 40.0, 0.0, 300.0];
        let large = planifier(3, &noms, 20.0, 150.0, 2000.0);
        assert_eq!(large.cases.iter().map(|c| c.1).collect::<Vec<_>>(), [189.0, 79.0, 30.0, 189.0]);
        let serre = planifier(3, &noms, 20.0, 150.0, 420.0);
        assert!(serre.largeur <= 420.0 && serre.cases[0].1 > 60.0 && serre.cote == 20.0, "{serre:?}");
        let rien = planifier(3, &noms, 20.0, 150.0, 260.0);
        assert!(rien.cases.iter().all(|c| c.1 == 30.0), "plus de place pour les titres : {rien:?}");
    }
    #[test]
    fn plan_vide() {
        assert_eq!(planifier(0, &[], 20.0, 150.0, 500.0).largeur, 0.0);
        let p = planifier(2, &[], 20.0, 150.0, 500.0);
        assert_eq!((p.largeur, p.trait_), (80.0, None));
        assert_eq!(planifier(0, &[0.0], 20.0, 150.0, 500.0).trait_, None);
    }
}
