//! Les notifications des programmes, dessinées ici quand l'Explorateur n'est plus là pour le faire.
//!
//! Windows les reçoit et les range toujours ; il prévient aussi (une date change dans ses réglages à chaque notification), si bien que rien ne
//! tourne en attendant. `toast_base` lit, `toast` comprend, ici on montre les cartes, `centre` montre la liste. Rien ne vit quand l'Explorateur
//! est là. Le contenu d'une notification reste en mémoire : jamais dans un fichier ni dans le journal.
use crate::barre::{en_rect, Barre};
use crate::centre::Centre;
use crate::decor::Bord;
use crate::evenements::Attente;
use crate::panneau::{style, Leger};
use crate::reglages::Champ;
use crate::surface::{Surface, MARGE};
use crate::toast::{Contenu, Genre, Son, Suite};
use crate::toast_base::{self as base, Rangee};
use crate::toast_clic::{self as clic, Com};
use crate::{fenetres, interface, lieux, noter};
use smooth_compose::painter::Shared;
use smooth_compose::*;
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::{CompositionBrush, ContainerVisual};
use windows::UI::Notifications::{ToastNotificationManager, ToastNotificationMode};

/// Largeur d'une carte, son air, et son image en unités.
pub const LARGE: f32 = 364.0;
const AIR: f32 = 14.0;
const LOGO: f32 = 44.0;
const IMAGE_HAUTE: f32 = 168.0;
const RAYON: f32 = 18.0;
/// Entre deux cartes, et entre la dernière et la barre ou le bord de l'écran.
const JOUR: f32 = 8.0;
const BORD: f32 = 12.0;
/// À l'écran en même temps : au-delà, les plus vieilles attendent dans la liste.
const AU_PLUS: usize = 3;
/// Gardées dans la liste.
pub const LISTE: usize = 60;
/// Ce que Windows laisse à une notification « longue ».
const LONGUE: Duration = Duration::from_secs(25);

const CLASSE: PCWSTR = w!("OptiMonor.Notifications");
const M_REGISTRE: u32 = WM_APP + 1;
const M_LUES: u32 = WM_APP + 2;
pub const M_BASCULER: u32 = WM_APP + 3;
const M_ETAT: u32 = WM_APP + 4;
const M_BULLES: u32 = WM_APP + 5;
const M_ICONES: u32 = WM_APP + 6;
const M_RENDUE: u32 = WM_APP + 7;
const T_LIRE: usize = 1;
const T_FINS: usize = 2;
const T_VERRE: usize = 3;
const T_VIVANTES: usize = 4;
pub const T_AILLEURS: usize = 5;
const T_DOUBLE: usize = 6;

/// Une icône près de l'heure qui a parlé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulle {
    pub f: isize,
    pub numero: u32,
    pub message: u32,
    pub version: u32,
}
type Px = (u32, u32, Vec<u8>);
#[derive(Clone)]
pub struct Note {
    /// Celui de Windows ; négatif pour une bulle.
    pub numero: i64,
    /// L'identité de son programme, ou son fichier pour une bulle.
    pub de: String,
    /// De quoi demander son icône et son nom.
    pub cle: String,
    pub chemin: String,
    pub nom: Option<String>,
    pub contenu: Contenu,
    pub quand: i64,
    pub marque: String,
    pub groupe: String,
    pub bulle: Option<Bulle>,
    pub icone: Option<Rc<Bitmap>>,
    logo: Option<Rc<Bitmap>>,
    image: Option<Rc<Bitmap>>,
}
/// La même, rapportée par le fil qui lit.
struct Lue {
    rangee: Rangee,
    contenu: Contenu,
    nom: Option<String>,
    chemin: Option<String>,
    regle: base::Regle,
    icone: Option<Px>,
    logo: Option<Px>,
    image: Option<Px>,
}
struct Moisson {
    /// Toute la liste, et pas seulement les neuves.
    tout: bool,
    lues: Vec<Lue>,
    vivantes: Option<Vec<i64>>,
    erreur: Option<String>,
}
struct Parlee {
    bulle: Bulle,
    chemin: String,
    /// Rien : la bulle est retirée.
    dit: Option<(Contenu, Option<Px>)>,
}
static MOISSONS: Mutex<Vec<Moisson>> = Mutex::new(vec![]);
static PARLEES: Mutex<Vec<Parlee>> = Mutex::new(vec![]);
/// Un clic que son programme n'a pas su prendre.
struct Rate {
    de: String,
    chemin: Option<String>,
    au_menu: bool,
}
static RATES: Mutex<Vec<Rate>> = Mutex::new(vec![]);
/// Notre fenêtre invisible.
static MESSAGERE: AtomicIsize = AtomicIsize::new(0);

/// Se réveille quand Windows note l'arrivée d'une notification.
struct Reveil {
    cle: HKEY,
    quand: HANDLE,
    attente: Option<Attente>,
}
impl Reveil {
    fn nouveau(f: HWND) -> Option<Reveil> {
        unsafe {
            let mut cle = HKEY::default();
            RegOpenKeyExW(HKEY_CURRENT_USER, base::REGLAGES, None, KEY_NOTIFY, &mut cle).ok().ok()?;
            let quand = windows::Win32::System::Threading::CreateEventW(None, false, false, None);
            let mut r = Reveil { cle, quand: quand.unwrap_or_default(), attente: None };
            r.encore(f);
            Some(r)
        }
    }
    fn encore(&mut self, f: HWND) {
        self.attente = None;
        if unsafe { RegNotifyChangeKeyValue(self.cle, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC, Some(self.quand), true) }.is_ok() {
            self.attente = Attente::nouvelle(self.quand, f, M_REGISTRE, 0);
        }
    }
}
impl Drop for Reveil {
    fn drop(&mut self) {
        self.attente = None;
        unsafe {
            let _ = RegCloseKey(self.cle);
            let _ = CloseHandle(self.quand);
        }
    }
}

/// Une carte à l'écran.
struct Carte {
    note: Note,
    mise: Mise,
    verre: Glass,
    bord: Bord,
    boite: ContainerVisual,
    calque: Layer,
    /// Rien : elle attend qu'on la ferme.
    fin: Option<Instant>,
    part: Option<Instant>,
}
/// Les cartes, dans une seule fenêtre : la plus neuve contre la barre.
struct Pile {
    s: Surface,
    fond: Layer,
    /// Le fond d'écran et les couleurs avec lesquels elle est peinte.
    teint: Teint,
    /// La barre au-dessus de laquelle elles sont.
    chez: HWND,
    fenetre: Rect,
    /// Du bord de l'écran à la première carte.
    ecart: f32,
    haut: bool,
    k: f32,
    cartes: Vec<Carte>,
    /// La carte sous la souris, et ce qu'elle y vise.
    survol: Option<(i64, Zone)>,
    depuis: Instant,
}
#[derive(Default)]
pub struct Etat {
    f: HWND,
    vit: bool,
    reveil: Option<Reveil>,
    /// Le dernier numéro déjà vu. Rien : Windows n'a pas pu le dire encore.
    vu: Option<i64>,
    lit: bool,
    relire: bool,
    essais: u32,
    pile: Option<Pile>,
    pub liste: Vec<Note>,
    pub centre: Option<Centre>,
    /// Quand la liste s'est fermée toute seule : le clic qui l'a fermée ne la rouvre pas.
    pub fermee: Option<Instant>,
    pub effacees: Effacees,
    bulles: i64,
    /// Windows a montré une bannière lui-même : il s'en charge.
    windows: bool,
    /// Regards déjà donnés pour le savoir, depuis la dernière carte.
    regards: u32,
    sonne: bool,
    plainte: bool,
}

thread_local! {
    static ETAT: RefCell<Etat> = RefCell::default();
    /// Nos fenêtres visibles, à part : Windows peut nous appeler pendant qu'on travaille.
    static FENETRES: RefCell<Vec<isize>> = const { RefCell::new(vec![]) };
    static VIT: Cell<bool> = const { Cell::new(false) };
    static TEINT: Cell<Option<(Teint, u32)>> = const { Cell::new(None) };
}
pub fn inscrire(s: &Surface, oui: bool) {
    let _ = FENETRES.try_with(|v| {
        let mut v = v.borrow_mut();
        for f in [s.f, s.saisie] {
            v.retain(|x| *x != f.0 as isize);
            if oui {
                v.push(f.0 as isize);
            }
        }
    });
}
fn poster(m: u32, w: usize) {
    let f = MESSAGERE.load(Ordering::Relaxed);
    if f != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(f as _)), m, WPARAM(w), LPARAM(0)) };
    }
}

/// Pour les photos des essais.
#[cfg(feature = "scenario")]
pub fn a_l_ecran() -> Vec<HWND> {
    FENETRES.with(|v| v.borrow().iter().map(|f| HWND(*f as _)).filter(|f| fenetres::visible(f.0 as isize)).collect())
}
/// Ce que Windows dirait à l'arrivée d'une notification.
#[cfg(feature = "scenario")]
pub fn arrivee() {
    poster(M_REGISTRE, 0);
}

// ----------------------------------------------------------- Ce que la barre appelle ------

/// À chaque message de la barre : la place vient peut-être d'être prise ou rendue.
pub fn suivre() {
    let vit = interface::tenue() || fausse_base().is_some();
    if VIT.replace(vit) == vit {
        // Le fond, les couleurs ou la place d'une barre ont changé pendant que quelque chose est ouvert.
        if vit && FENETRES.with(|v| v.try_borrow().is_ok_and(|v| !v.is_empty())) {
            let la = crate::BARRES.with(|b| b.try_borrow().ok().and_then(|b| b.iter().map(teint).next().map(|t| (t, b.iter().fold(0, |m, b| m << 2 | (b.retiree as u32) << 1 | b.cachee as u32)))));
            if la.is_some() && TEINT.replace(la) != la {
                poster(M_ICONES, 0);
            }
        }
        return;
    }
    if vit && MESSAGERE.load(Ordering::Relaxed) == 0 {
        match messagere() {
            Ok(f) => MESSAGERE.store(f.0 as isize, Ordering::Relaxed),
            Err(e) => return noter(&format!("notifications : {e}")),
        }
    }
    poster(M_ETAT, vit as usize);
}
/// Ouvre la liste au-dessus de cette barre, ou la referme.
pub fn basculer(ici: HWND) {
    poster(M_BASCULER, ici.0 as usize);
}
/// Des icônes demandées viennent d'arriver.
pub fn icones_arrivees() {
    if VIT.get() {
        poster(M_ICONES, 0);
    }
}
/// Une icône près de l'heure affiche une bulle, ou retire la sienne.
pub fn bulle(b: Bulle, chemin: &str, titre: String, texte: String, drapeaux: u32, image: Option<Px>) {
    if MESSAGERE.load(Ordering::Relaxed) == 0 {
        return;
    }
    const SANS_SON: u32 = 0x10;
    let net = crate::toast::net;
    let dit = (!texte.trim().is_empty()).then(|| {
        let son = if drapeaux & SANS_SON != 0 { Son::Aucun } else { Son::Ordinaire };
        let lignes = texte.lines().map(net).filter(|l| !l.is_empty()).collect();
        (Contenu { titre: net(&titre), lignes, son, ..Default::default() }, image)
    });
    PARLEES.lock().unwrap_or_else(|e| e.into_inner()).push(Parlee { bulle: b, chemin: chemin.into(), dit });
    poster(M_BULLES, 0);
}
/// Un jeu ou une vidéo couvre l'écran de cette barre, qu'il ait le clavier ou non, et même si le menu est ouvert par-dessus.
fn plein(b: &Barre) -> bool {
    b.cachee || b.couverte != 0 || fenetres::tout_en_haut(b.ecran, b.moniteur) != 0
}
/// Ce que répond la barre de Windows quand un programme demande s'il peut montrer une notification (`SHQueryUserNotificationState`).
pub const QUESTION: u32 = 0x4EF;
pub fn reponse() -> isize {
    const OCCUPEE: isize = 2;
    const OUI: isize = 5;
    if crate::BARRES.with(|b| b.try_borrow().is_ok_and(|b| b.iter().any(plein))) { OCCUPEE } else { OUI }
}

/// Les messages de nos fenêtres : elles ont la même forme que celles de la barre, sans en être.
pub fn message(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    // `try_with` : en se fermant, une fenêtre reçoit encore des messages quand la mémoire du fil n'est plus là.
    if !FENETRES.try_with(|v| v.try_borrow().is_ok_and(|v| v.contains(&(f.0 as isize)))).unwrap_or(false) {
        return None;
    }
    let du_centre = ETAT.with(|e| e.try_borrow().is_ok_and(|e| e.centre.as_ref().is_some_and(|c| c.p.s.a_moi(f))));
    let rien = Some(LRESULT(0));
    let fait = |g: &mut dyn FnMut(&mut Etat) -> Result<()>| {
        dans(|e| g(e));
        rien
    };
    match m {
        WM_MOUSEACTIVATE => Some(LRESULT(if du_centre { MA_ACTIVATE } else { MA_NOACTIVATE } as isize)),
        WM_SETCURSOR => {
            let _ = unsafe { LoadCursorW(None, IDC_ARROW).map(|c| SetCursor(Some(c))) };
            Some(LRESULT(1))
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            if m == WM_MOUSEMOVE {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: f, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut t) };
            }
            let p = (m == WM_MOUSEMOVE).then(|| ou_est_la_souris(l));
            fait(&mut |e| if du_centre { e.souris_du_centre(p) } else { e.souris(p) })
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
            let p = ou_est_la_souris(l);
            let fermer = m != WM_LBUTTONUP;
            fait(&mut |e| if du_centre { e.clic_du_centre(p, fermer) } else { e.cliquer(p, fermer) })
        }
        WM_MOUSEWHEEL if du_centre => fait(&mut |e| e.defiler(-((w.0 >> 16) as i16 as f32) / 120.0 * 60.0)),
        WM_KEYDOWN if du_centre => fait(&mut |e| e.touche_du_centre(VIRTUAL_KEY(w.0 as u16))),
        WM_ACTIVATE if du_centre && w.0 & 0xffff == WA_INACTIVE as usize => {
            unsafe { SetTimer(Some(HWND(MESSAGERE.load(Ordering::Relaxed) as _)), T_AILLEURS, 10, None) };
            rien
        }
        WM_CLOSE => rien,
        _ => Some(unsafe { DefWindowProcW(f, m, w, l) }),
    }
}
/// Dans la fenêtre qui reçoit le message, en pixels.
fn ou_est_la_souris(l: LPARAM) -> (f32, f32) {
    (l.0 as i16 as f32, (l.0 >> 16) as i16 as f32)
}
/// Vrai si le travail a pu se faire : Windows rappelle parfois une fenêtre au milieu d'un appel.
fn dans(g: impl FnOnce(&mut Etat) -> Result<()>) -> bool {
    ETAT.with(|e| {
        let Ok(mut e) = e.try_borrow_mut() else { return false };
        if let Err(x) = g(&mut e) {
            // Une seule fois : une carte qui ne se dessine pas ne remplit pas le journal. Jamais son contenu.
            if !std::mem::replace(&mut e.plainte, true) {
                noter(&format!("notifications : {x}"));
            }
        }
        true
    })
}

/// La barre se ferme : tout est rendu pendant que le fil existe encore.
pub fn fermer() {
    dans(|e| e.finir());
    let f = MESSAGERE.swap(0, Ordering::Relaxed);
    if f != 0 {
        let _ = unsafe { DestroyWindow(HWND(f as _)) };
    }
}

fn messagere() -> Result<HWND> {
    unsafe {
        let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
        let c = WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: module.into(), lpszClassName: CLASSE, ..Default::default() };
        RegisterClassW(&c);
        CreateWindowExW(WINDOW_EX_STYLE(0), CLASSE, w!("Barre Opti Monor - notifications"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None)
    }
}
extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let fait = match m {
        M_REGISTRE => dans(|e| {
            if let Some(r) = &mut e.reveil {
                r.encore(f);
            }
            e.essais = 0;
            e.compter(T_LIRE, 40);
            Ok(())
        }),
        M_ETAT => dans(|e| if w.0 != 0 { e.commencer(f) } else { e.finir() }),
        M_LUES => dans(|e| e.ranger_les_lues()),
        M_BULLES => dans(|e| e.ranger_les_bulles()),
        M_ICONES => dans(|e| e.repeindre()),
        WM_HOTKEY => dans(|e| e.fermer_le_centre()),
        M_BASCULER => dans(|e| e.basculer(HWND(w.0 as _))),
        M_RENDUE => dans(|e| e.ramener()),
        WM_TIMER => {
            let _ = unsafe { KillTimer(Some(f), w.0) };
            dans(|e| match w.0 {
                T_LIRE => {
                    e.lire(false);
                    Ok(())
                }
                T_FINS => e.passer(),
                T_VERRE => e.eclairer(),
                T_VIVANTES => {
                    e.lire(false);
                    Ok(())
                }
                T_AILLEURS => e.regarder_ailleurs(),
                T_DOUBLE => e.chercher_le_double(),
                _ => Ok(()),
            })
        }
        _ => return unsafe { DefWindowProcW(f, m, w, l) },
    };
    if !fait {
        // Occupé à cet instant : le même message, un peu plus tard.
        match m {
            WM_TIMER => drop(unsafe { SetTimer(Some(f), w.0, 30, None) }),
            _ => drop(unsafe { PostMessageW(Some(f), m, w, l) }),
        }
    }
    LRESULT(0)
}

// --------------------------------------------------------------- Ce qui a été effacé ------

/// Ce que la personne a retiré de la liste : des numéros, rien d'autre. Windows, lui, garde sa liste comme elle est.
#[derive(Debug, Default, PartialEq)]
pub struct Effacees {
    /// Tout jusqu'à celui-là.
    jusqu_a: i64,
    une_par_une: BTreeSet<i64>,
}
impl Effacees {
    fn fichier() -> PathBuf {
        lieux::donnees().join("notifications-effacees.txt")
    }
    fn lire(t: &str) -> Effacees {
        let mut n = t.split_whitespace().filter_map(|n| n.parse().ok());
        Effacees { jusqu_a: n.next().unwrap_or(0), une_par_une: n.collect() }
    }
    fn texte(&self) -> String {
        std::iter::once(self.jusqu_a).chain(self.une_par_une.iter().copied()).map(|n| format!("{n}\n")).collect()
    }
    fn garder(&self) {
        let _ = std::fs::write(Self::fichier(), self.texte());
    }
    fn contient(&self, n: i64) -> bool {
        n > 0 && n <= self.jusqu_a || self.une_par_une.contains(&n)
    }
    fn retirer(&mut self, n: i64) {
        if n > self.jusqu_a {
            self.une_par_une.insert(n);
            // Les plus vieilles ne reviendront plus : Windows n'en garde que trois jours.
            while self.une_par_une.len() > 200 {
                self.une_par_une.pop_first();
            }
        }
    }
    fn tout(&mut self, n: i64) {
        *self = Effacees { jusqu_a: self.jusqu_a.max(n), ..Default::default() };
    }
}

// ----------------------------------------------------------------------- Lire ------

/// Une base d'essai, jamais dans la version donnée.
fn fausse_base() -> Option<PathBuf> {
    #[cfg(feature = "scenario")]
    return std::env::var_os("OPTI_FAUSSE_BASE").map(PathBuf::from);
    #[cfg(not(feature = "scenario"))]
    None
}
fn ou() -> Option<PathBuf> {
    fausse_base().or_else(base::la_base)
}
/// Une image réduite et, si elle est trop haute, coupée au milieu. `cote` : un carré.
fn image(ou: &Path, l_max: u32, h_max: u32, carre: bool) -> Option<Px> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    // La limite de Windows est de 3 Mo.
    if std::fs::metadata(ou).ok().filter(|m| m.is_file() && m.len() <= 4 << 20).is_none() {
        return None;
    }
    let octets = std::fs::read(ou).ok()?;
    let faire = || -> Result<Px> {
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let flux = f.CreateStream()?;
            flux.InitializeFromMemory(&octets)?;
            let i = f.CreateDecoderFromStream(&flux, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
            let (mut l, mut h) = (0, 0);
            i.GetSize(&mut l, &mut h)?;
            let (cl, ch, pl, ph) = cadrer((l, h), (l_max, h_max), carre).ok_or(E_FAIL)?;
            let coupe = f.CreateBitmapClipper()?;
            coupe.Initialize(&i, &WICRect { X: ((l - cl) / 2) as i32, Y: ((h - ch) / 2) as i32, Width: cl as i32, Height: ch as i32 })?;
            let petit = f.CreateBitmapScaler()?;
            petit.Initialize(&coupe, pl, ph, WICBitmapInterpolationModeFant)?;
            let bon = f.CreateFormatConverter()?;
            bon.Initialize(&petit, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let mut px = vec![0u8; (pl * ph * 4) as usize];
            bon.CopyPixels(std::ptr::null(), pl * 4, &mut px)?;
            Ok((pl, ph, px))
        }
    };
    faire().ok()
}
/// Ce qu'on garde d'une image, puis sa taille finale.
fn cadrer((l, h): (u32, u32), (l_max, h_max): (u32, u32), carre: bool) -> Option<(u32, u32, u32, u32)> {
    if l == 0 || h == 0 || l > 20_000 || h > 20_000 {
        return None;
    }
    let (cl, ch) = if carre { (l.min(h), l.min(h)) } else { (l, h.min((l as u64 * h_max as u64 / l_max as u64).max(1) as u32)) };
    let e = (l_max as f32 / cl as f32).min(1.0);
    Some((cl, ch, ((cl as f32 * e) as u32).max(1), ((ch as f32 * e) as u32).max(1)))
}
fn comprendre(r: Rangee, images: bool) -> Option<Lue> {
    let mut contenu = crate::toast::lire(&r.xml, &r.valeurs)?;
    // Un bouton que personne ne pourrait entendre ne se montre pas.
    if contenu.boutons.iter().any(|b| matches!(b.suite, Suite::Programme(_))) && !(images && clic::repond(&r.de)) {
        contenu.boutons.retain(|b| !matches!(b.suite, Suite::Programme(_)));
    }
    let regle = base::regle(&r.de);
    let (nom, dessin) = base::identite(&r.de);
    let local = |s: &Option<String>| s.as_deref().and_then(crate::toast::fichier_ici);
    let icone = local(&dessin).and_then(|f| image(&f, 64, 64, true));
    let logo = local(&contenu.logo).filter(|_| images).and_then(|f| image(&f, 96, 96, true));
    let grande = local(&contenu.image).filter(|_| images).and_then(|f| image(&f, 2 * (LARGE - 2.0 * AIR) as u32, 2 * IMAGE_HAUTE as u32, false));
    let chemin = base::programme_de_bulle(&r.de);
    // Le texte brut ne sert plus.
    Some(Lue { rangee: Rangee { xml: String::new(), valeurs: vec![], ..r }, contenu, nom, chemin, regle, icone, logo, image: grande })
}
fn moissonner(depuis: i64, tout: bool) -> Moisson {
    let _com = Com::ouvrir();
    let rate = |e| Moisson { tout, lues: vec![], vivantes: None, erreur: Some(e) };
    let Some(ou) = ou() else { return rate("Windows n'a pas de base de notifications".to_string()) };
    match base::apres(&ou, if tout { 0 } else { depuis }, LISTE) {
        Err(e) => rate(e),
        Ok(v) => Moisson { tout, lues: v.into_iter().filter_map(|r| comprendre(r, !tout)).collect(), vivantes: base::vivantes(&ou).ok(), erreur: None },
    }
}
/// Mise en sommeil de Windows : « Ne pas déranger », sessions de concentration.
pub fn calme() -> bool {
    // Sur un bureau d'essai, le réglage de la personne n'a pas à compter.
    #[cfg(feature = "scenario")]
    if let Some(c) = std::env::var_os("OPTI_FAUSSE_BASE") {
        return Path::new(&c).with_file_name("calme").exists();
    }
    // Un Windows trop vieux pour répondre n'a pas non plus ce réglage.
    ToastNotificationManager::GetDefault().and_then(|m| m.NotificationMode()).is_ok_and(|m| m != ToastNotificationMode::Unrestricted)
}
/// L'écran de verrouillage est devant : rien ne doit se lire par-dessus.
fn verrouille() -> bool {
    use windows::Win32::System::StationsAndDesktops::*;
    match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) } {
        Ok(d) => {
            let _ = unsafe { CloseDesktop(d) };
            false
        }
        Err(_) => true,
    }
}
/// Un jeu ou une présentation en plein écran, d'après Windows.
fn occupe() -> bool {
    use windows::Win32::UI::Shell::*;
    matches!(unsafe { SHQueryUserNotificationState() }, Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE))
}
/// Le temps choisi dans Windows : « Masquer les notifications après ».
fn duree() -> Duration {
    let mut s = 0u32;
    let _ = unsafe { SystemParametersInfoW(SPI_GETMESSAGEDURATION, 0, Some(&mut s as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    Duration::from_secs(s.clamp(5, 300) as u64)
}
pub fn temps(g: Genre, simple: Duration) -> Option<Duration> {
    match g {
        Genre::Simple => Some(simple),
        Genre::Longue => Some(simple.max(LONGUE)),
        Genre::Rappel | Genre::Appel => None,
    }
}
fn dessin(p: Option<Px>) -> Option<Rc<Bitmap>> {
    p.map(|(l, h, px)| Bitmap::new(l, h, px))
}

/// La barre de l'écran principal, là où Windows montre les siennes.
fn principale() -> HWND {
    crate::BARRES.with(|b| b.try_borrow().ok().and_then(|b| b.iter().find(|b| b.ecran.left == 0 && b.ecran.top == 0).map(|b| b.s.f))).unwrap_or(crate::chef())
}

impl Etat {
    fn compter(&self, t: usize, ms: u32) {
        unsafe { SetTimer(Some(self.f), t, ms, None) };
    }
    /// Échap, tant que la liste est ouverte : Windows ne lui donne pas toujours le clavier.
    pub fn ecouter_echap(&self, oui: bool) {
        #[cfg(not(feature = "scenario"))]
        let _ = unsafe { if oui { RegisterHotKey(Some(self.f), 1, MOD_NOREPEAT, VK_ESCAPE.0 as u32) } else { UnregisterHotKey(Some(self.f), 1) } };
        #[cfg(feature = "scenario")]
        let _ = oui;
    }
    pub fn regarder_bientot(&self, ms: u32) {
        self.compter(T_AILLEURS, ms);
    }
    pub fn eclairer_bientot(&self) {
        self.compter(T_VERRE, 1);
    }
    /// L'Explorateur est parti : tout ce qui est déjà là est vieux, seul ce qui suit s'affiche.
    fn commencer(&mut self, f: HWND) -> Result<()> {
        (self.f, self.vit) = (f, true);
        self.vu = ou().and_then(|o| base::derniere(&o).map_err(|e| noter(&format!("notifications : {e}"))).ok());
        self.effacees = Effacees::lire(&std::fs::read_to_string(Effacees::fichier()).unwrap_or_default());
        // Windows a recommencé à compter : sa base est neuve.
        if self.vu.is_some_and(|v| v < self.effacees.jusqu_a) {
            self.effacees = Default::default();
        }
        self.reveil = Reveil::nouveau(f);
        if self.reveil.is_none() {
            noter("notifications : Windows ne prévient pas, elles ne s'afficheront pas");
        }
        Ok(())
    }
    /// Il revient : tout est à lui.
    fn finir(&mut self) -> Result<()> {
        if let Some(p) = self.pile.take() {
            inscrire(&p.s, false);
        }
        if let Some(c) = self.centre.take() {
            inscrire(&c.p.s, false);
        }
        self.taire();
        self.ecouter_echap(false);
        for t in 1..=T_DOUBLE {
            let _ = unsafe { KillTimer(Some(self.f), t) };
        }
        *self = Etat { f: self.f, ..Default::default() };
        PARLEES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        Ok(())
    }
    /// Dans un fil à part, le temps d'une lecture : la barre n'attend jamais la base ni une image.
    pub fn lire(&mut self, tout: bool) {
        if !self.vit {
            return;
        }
        if std::mem::replace(&mut self.lit, true) {
            self.relire = true;
            return;
        }
        let depuis = self.vu.unwrap_or(i64::MAX);
        std::thread::spawn(move || {
            let m = moissonner(depuis, tout);
            MOISSONS.lock().unwrap_or_else(|e| e.into_inner()).push(m);
            poster(M_LUES, 0);
        });
    }
    fn ranger_les_lues(&mut self) -> Result<()> {
        self.lit = false;
        let v = std::mem::take(&mut *MOISSONS.lock().unwrap_or_else(|e| e.into_inner()));
        if !self.vit {
            return Ok(());
        }
        if std::mem::take(&mut self.relire) {
            self.compter(T_LIRE, 40);
        }
        for m in v {
            if let Some(e) = m.erreur {
                self.essais += 1;
                match self.essais {
                    n if n < 4 => self.compter(T_LIRE, 200 * n),
                    _ if !std::mem::replace(&mut self.plainte, true) => noter(&format!("notifications : {e}")),
                    _ => {}
                }
                continue;
            }
            // Windows prévient parfois juste avant d'avoir écrit.
            if m.lues.is_empty() && !m.tout && self.essais < 2 {
                self.essais += 1;
                self.compter(T_LIRE, 150);
            }
            self.oublier_les_parties(m.vivantes.as_deref())?;
            if self.vu.is_none() {
                self.vu = m.vivantes.as_ref().map(|v| v.iter().copied().max().unwrap_or(0));
            }
            let mut a_montrer = vec![];
            for l in m.lues {
                let n = l.rangee.numero;
                let neuve = !m.tout && self.vu.is_some_and(|v| n > v);
                if neuve {
                    self.vu = Some(n);
                }
                if l.regle.permise && (m.tout || neuve) {
                    let montrer = l.regle.banniere && !l.rangee.discrete;
                    let (garder, son) = (l.regle.liste, l.regle.son);
                    let note = self.noter_la(l);
                    if garder && !self.effacees.contient(n) {
                        self.garder(note.clone());
                    }
                    if neuve && montrer {
                        a_montrer.push((note, son));
                    }
                }
            }
            for (n, son) in a_montrer {
                self.montrer(n, son)?;
            }
            self.refaire_le_centre()?;
        }
        Ok(())
    }
    fn noter_la(&self, l: Lue) -> Note {
        let r = l.rangee;
        let (cle, chemin) = match l.chemin {
            Some(c) => (c.clone(), c),
            None => (r.de.clone(), String::new()),
        };
        Note { numero: r.numero, cle, chemin, nom: l.nom, quand: l.contenu.quand.unwrap_or(r.quand), contenu: l.contenu, marque: r.marque, groupe: r.groupe, bulle: None, icone: dessin(l.icone), logo: dessin(l.logo), image: dessin(l.image), de: r.de }
    }
    /// Met une note dans la liste, la plus neuve d'abord. Une note de même marque remplace l'ancienne, comme dans Windows.
    fn garder(&mut self, n: Note) {
        // La grande image ne sert qu'à la carte.
        let n = Note { image: None, logo: None, ..n };
        self.liste.retain(|x| !remplace(&n, x));
        let ou = self.liste.iter().position(|x| x.quand < n.quand || x.quand == n.quand && x.numero < n.numero).unwrap_or(self.liste.len());
        self.liste.insert(ou, n);
        self.liste.truncate(LISTE);
    }
    /// Un programme retire ses notifications quand on a lu ses messages ailleurs.
    fn oublier_les_parties(&mut self, vivantes: Option<&[i64]>) -> Result<()> {
        let Some(v) = vivantes else { return Ok(()) };
        let vit = |n: i64| n < 0 || v.contains(&n);
        self.liste.retain(|n| vit(n.numero));
        let parties: Vec<i64> = self.pile.iter().flat_map(|p| &p.cartes).filter(|c| c.part.is_none() && !vit(c.note.numero)).map(|c| c.note.numero).collect();
        parties.into_iter().try_for_each(|n| self.fermer(n))
    }
    fn ranger_les_bulles(&mut self) -> Result<()> {
        let v = std::mem::take(&mut *PARLEES.lock().unwrap_or_else(|e| e.into_inner()));
        if !self.vit {
            return Ok(());
        }
        for p in v {
            let meme = |n: &Note| n.bulle.is_some_and(|b| (b.f, b.numero) == (p.bulle.f, p.bulle.numero));
            let Some((contenu, image)) = p.dit else {
                let la: Vec<i64> = self.pile.iter().flat_map(|x| &x.cartes).filter(|c| c.part.is_none() && meme(&c.note)).map(|c| c.note.numero).collect();
                la.into_iter().try_for_each(|n| self.fermer(n))?;
                continue;
            };
            self.bulles -= 1;
            let n = Note { numero: self.bulles, de: p.chemin.clone(), cle: p.chemin.clone(), chemin: p.chemin, nom: None, contenu, quand: crate::maintenant(), marque: format!("{:x}:{}", p.bulle.f, p.bulle.numero), groupe: String::new(), bulle: Some(p.bulle), icone: None, logo: dessin(image), image: None };
            self.garder(n.clone());
            if base::permises() {
                self.montrer(n, true)?;
            }
        }
        self.refaire_le_centre()
    }

    // ------------------------------------------------------------------- Les cartes ------

    /// Montre une carte, si c'est le moment. Sinon elle attend dans la liste.
    fn montrer(&mut self, n: Note, son: bool) -> Result<()> {
        if self.centre.as_ref().is_some_and(|c| c.p.ouverte) {
            if son && !calme() {
                self.sonner(&n, false);
            }
            return Ok(());
        }
        let chez = principale();
        let cache = crate::avec(chez, |b| plein(b)).unwrap_or(true);
        if self.windows || cache || occupe() || verrouille() || calme() {
            return Ok(());
        }
        let fin = temps(n.contenu.genre, duree()).map(|d| Instant::now() + d);
        crate::avec(chez, |b| self.poser(b, n.clone(), fin)).unwrap_or(Ok(()))?;
        self.taire_sans_carte();
        if son {
            let posee = self.pile.iter().flat_map(|p| &p.cartes).any(|c| c.part.is_none() && c.note.numero == n.numero);
            self.sonner(&n, posee);
        }
        if let Some(b) = n.bulle {
            dire_a_la_bulle(b, BULLE_MONTREE);
        }
        self.compter_les_fins();
        self.regards = 0;
        self.compter(T_DOUBLE, 150);
        self.compter(T_VERRE, 1);
        Ok(())
    }
    fn poser(&mut self, b: &mut Barre, n: Note, fin: Option<Instant>) -> Result<()> {
        let Some(st) = b.style.clone_leger() else { return Ok(()) };
        b.c.icone(&n.cle, &n.chemin);
        let place = place_des_cartes(b);
        // Un écran, une échelle ou une place différente : on repart d'une pile neuve.
        if self.pile.as_ref().is_some_and(|p| p.fenetre != place || p.k != b.k || p.chez != b.s.f) {
            if let Some(p) = self.pile.take() {
                inscrire(&p.s, false);
            }
        }
        if self.pile.is_none() {
            let s = Surface::nouvelle(&b.gfx, w!("Barre Opti Monor - notification"), false)?;
            inscrire(&s, true);
            s.placer(place.x as i32, place.y as i32, place.w as i32, place.h as i32);
            let fond = b.decor.fond(&b.gfx, (place.x, place.y), (place.w, place.h))?;
            self.pile = Some(Pile { s, fond, teint: teint(b), chez: b.s.f, fenetre: place, ecart: ecart(b), haut: b.reglages.oui(Champ::Haut), k: b.k, cartes: vec![], survol: None, depuis: Instant::now() });
        }
        let Some(p) = &mut self.pile else { return Ok(()) };
        let mise = Mise::de(&n, &b.gfx.shared, LARGE, false);
        // La même notification, mise à jour : la carte change sur place.
        if let Some(c) = p.cartes.iter_mut().find(|c| c.part.is_none() && remplace(&n, &c.note)) {
            (c.note, c.mise, c.fin) = (n, mise, fin);
        } else {
            let verre = Glass::new(&b.gfx, (place.w, place.h))?;
            let boite = b.gfx.compositor.CreateContainerVisual()?;
            let calque = b.gfx.layer()?;
            boite.Children()?.InsertAtTop(&calque.visual)?;
            verre.content.Children()?.InsertAtTop(&boite)?;
            let bord = Bord::nouveau(&b.gfx, &verre)?;
            verre.style(&GlassStyle { backdrop: Backdrop::Wallpaper(p.fond.brush().cast::<CompositionBrush>()?), shadow: st.shadow.clone(), shadow_reach: st.shadow_reach }, &b.palette)?;
            p.s.racine.Children()?.InsertAtTop(&verre.root)?;
            p.cartes.push(Carte { note: n, mise, verre, bord, boite, calque, fin, part: None });
        }
        p.ecart = p.ecart.max(ecart(b));
        p.trop()?;
        p.ranger(b)?;
        p.peindre(b)?;
        p.s.montrer(true);
        Ok(())
    }
    fn compter_les_fins(&self) {
        let Some(p) = &self.pile else { return };
        let la = Instant::now();
        // Sous la souris, elles attendent toutes.
        let fins = p.cartes.iter().filter_map(|c| c.part.map(|t| t + PARTIR).or(c.fin.filter(|_| p.survol.is_none())));
        if let Some(t) = fins.min() {
            self.compter(T_FINS, (t.saturating_duration_since(la).as_millis() as u32).max(10));
        }
        // Un appel fini disparaît de chez Windows sans rien dire : tant qu'il est à l'écran, on va voir.
        if p.cartes.iter().any(|c| c.part.is_none() && c.fin.is_none() && c.note.numero > 0) {
            self.compter(T_VIVANTES, 2000);
        }
    }
    /// Les cartes dont le temps est passé s'en vont, celles qui sont parties sont rendues.
    fn passer(&mut self) -> Result<()> {
        let la = Instant::now();
        let finies: Vec<i64> = self.pile.iter().filter(|p| p.survol.is_none()).flat_map(|p| &p.cartes).filter(|c| c.part.is_none() && c.fin.is_some_and(|f| f <= la)).map(|c| c.note.numero).collect();
        for n in finies {
            self.fermer(n)?;
        }
        if let Some(p) = &mut self.pile {
            let (parties, restent) = std::mem::take(&mut p.cartes).into_iter().partition(|c: &Carte| c.part.is_some_and(|t| t + PARTIR <= la));
            p.cartes = restent;
            for c in parties {
                p.s.racine.Children()?.Remove(&c.verre.root)?;
            }
            if p.cartes.is_empty() {
                inscrire(&p.s, false);
                let chez = p.chez;
                self.pile = None;
                crate::avec(chez, |b| b.gfx.trim());
            }
        }
        self.taire_sans_carte();
        self.compter_les_fins();
        Ok(())
    }
    /// Une carte s'efface ; les autres se rapprochent de la barre.
    pub fn fermer(&mut self, numero: i64) -> Result<()> {
        let Some(p) = &mut self.pile else { return Ok(()) };
        let Some(c) = p.cartes.iter_mut().find(|c| c.note.numero == numero && c.part.is_none()) else { return Ok(()) };
        if let Some(b) = c.note.bulle {
            dire_a_la_bulle(b, BULLE_PASSEE);
        }
        let boucle = c.note.contenu.boucle;
        c.part = Some(Instant::now());
        if p.survol.is_some_and(|s| s.0 == numero) {
            p.survol = None;
        }
        let chez = p.chez;
        crate::avec(chez, |b| -> Result<()> {
            if let Some(c) = p.cartes.iter().find(|c| c.note.numero == numero) {
                c.verre.pop_out(b.mouvement.popover())?;
            }
            p.ranger(b)
        })
        .unwrap_or(Ok(()))?;
        if boucle {
            self.taire();
        }
        self.compter(T_VERRE, 1);
        self.compter_les_fins();
        Ok(())
    }
    pub fn fermer_les_cartes(&mut self) -> Result<()> {
        let v: Vec<i64> = self.pile.iter().flat_map(|p| &p.cartes).map(|c| c.note.numero).collect();
        v.into_iter().try_for_each(|n| self.fermer(n))
    }
    fn repeindre(&mut self) -> Result<()> {
        if self.pile.as_ref().is_some_and(|p| crate::avec(p.chez, |b| b.cachee).unwrap_or(false)) {
            self.fermer_les_cartes()?;
        }
        if let Some(p) = &mut self.pile {
            crate::avec(p.chez, |b| p.accorder(b).and_then(|_| p.laisser_la_place(b)).and_then(|_| p.peindre(b))).unwrap_or(Ok(()))?;
            self.taire_sans_carte();
            self.compter(T_VERRE, 1);
        }
        self.repeindre_le_centre()
    }
    /// Le bord des verres suit leur mouvement, comme sur la barre.
    fn eclairer(&mut self) -> Result<()> {
        let mut encore = false;
        if let Some(p) = &mut self.pile {
            encore |= crate::avec(p.chez, |b| -> Result<bool> {
                let mut encore = false;
                for c in p.cartes.iter_mut().filter(|c| c.part.is_none()) {
                    encore |= eclairer(b, &c.verre, &mut c.bord, (p.fenetre.x, p.fenetre.y))?;
                }
                Ok(encore)
            })
            .unwrap_or(Ok(true))?;
        }
        encore |= self.eclairer_le_centre()?;
        if encore {
            self.compter(T_VERRE, 16);
        }
        Ok(())
    }
    fn souris(&mut self, ou: Option<(f32, f32)>) -> Result<()> {
        let Some(p) = &mut self.pile else { return Ok(()) };
        let s = ou.and_then(|x| p.sous(x));
        if s == p.survol {
            return Ok(());
        }
        let (avant, la) = (p.survol, Instant::now());
        p.survol = s;
        if avant.is_none() {
            p.depuis = la;
        } else if s.is_none() {
            // La souris s'en va : chacune reprend où elle en était, et reste au moins un instant.
            let pause = la - p.depuis;
            for c in &mut p.cartes {
                c.fin = c.fin.map(|f| (f + pause).max(la + Duration::from_millis(1500)));
            }
        }
        crate::avec(p.chez, |b| p.peindre(b)).unwrap_or(Ok(()))?;
        self.compter_les_fins();
        Ok(())
    }
    fn cliquer(&mut self, ou: (f32, f32), fermer: bool) -> Result<()> {
        let Some((n, zone)) = self.pile.as_ref().and_then(|p| p.sous(ou)) else { return Ok(()) };
        if fermer || zone == Zone::Croix {
            return self.fermer(n);
        }
        let Some(mut note) = self.pile.iter().flat_map(|p| &p.cartes).find(|c| c.note.numero == n).map(|c| c.note.clone()) else { return Ok(()) };
        self.fermer(n)?;
        if let Zone::Bouton(b) = zone {
            match note.contenu.boutons.get(b).map(|b| b.suite.clone()) {
                None | Some(Suite::Rien) => return Ok(()),
                Some(s) => note.contenu.suite = s,
            }
        }
        self.ouvrir(note);
        Ok(())
    }

    // --------------------------------------------------------------------- Le clic ------

    /// Ce que la personne voulait en cliquant. La note quitte la liste, comme dans Windows.
    pub fn ouvrir(&mut self, n: Note) {
        self.liste.retain(|x| x.numero != n.numero);
        if n.numero > 0 {
            self.effacees.retirer(n.numero);
            self.effacees.garder();
        }
        #[cfg(feature = "scenario")]
        crate::scenario::noter_ouverture(&format!("notification {}", n.de));
        if let Some(b) = n.bulle {
            if fenetres::existe(b.f) && b.message != 0 {
                return dire_a_la_bulle(b, BULLE_CLIQUEE);
            }
            return self.devant(&n.de, Some(&n.chemin), false);
        }
        let texte = match n.contenu.suite {
            Suite::Adresse(a) => {
                if crate::toast::adresse_sure(&a) {
                    crate::avec(crate::chef(), |b| b.ouvrir_programme(&a));
                }
                return;
            }
            Suite::Programme(t) => t,
            Suite::Rien => String::new(),
        };
        // C'est nous qui avons reçu le clic : le programme a besoin de notre accord pour passer devant.
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        std::thread::spawn(move || {
            let _com = Com::ouvrir();
            let r = clic::recette(&n.de);
            match clic::rendre(&r, &n.de, &texte) {
                Some(Ok(())) => return,
                Some(Err(e)) => noter(&format!("notifications : un programme n'a pas pris le clic : {e}")),
                None => {}
            }
            let chemin = r.programme.or(Some(n.chemin)).filter(|c| !c.is_empty());
            RATES.lock().unwrap_or_else(|e| e.into_inner()).push(Rate { de: n.de, chemin, au_menu: r.au_menu });
            poster(M_RENDUE, 0);
        });
    }
    /// Son programme n'écoute que lui-même : il passe devant.
    fn ramener(&mut self) -> Result<()> {
        let v = std::mem::take(&mut *RATES.lock().unwrap_or_else(|e| e.into_inner()));
        for r in v {
            self.devant(&r.de, r.chemin.as_deref(), r.au_menu);
        }
        Ok(())
    }
    fn devant(&self, de: &str, chemin: Option<&str>, au_menu: bool) {
        crate::avec(crate::chef(), |b| {
            let meme = |c: &str| chemin.is_some_and(|x| x.eq_ignore_ascii_case(c));
            let v = fenetres::toutes().into_iter().filter(|f| fenetres::compte(fenetres::h(*f)));
            let v: Vec<_> = v.map(|f| (f, fenetres::programme_de(f))).collect();
            let f = v.iter().find(|(_, p)| p.0.eq_ignore_ascii_case(de)).or_else(|| v.iter().find(|(_, p)| meme(&p.1)));
            if let Some((f, _)) = f {
                return drop(b.mettre_devant(*f));
            }
            // Rangé près de l'heure : un clic sur son icône le rouvre.
            let i = b.avis.iter().chain(&b.caches).find(|a| meme(&a.chemin)).map(|a| a.source.clone());
            if let Some(crate::avis::Source::Programme { f, numero, message, version }) = i {
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                return crate::plateau::cliquer(f, numero, message, version, crate::avis::Clic::Gauche, p);
            }
            match chemin.filter(|c| Path::new(c).is_file()) {
                Some(c) => b.ouvrir_programme(c),
                None if au_menu => b.ouvrir_programme(&format!("shell:AppsFolder\\{de}")),
                None => {}
            }
        });
    }
    pub fn retirer(&mut self, numero: i64) {
        self.liste.retain(|n| n.numero != numero);
        if numero > 0 {
            self.effacees.retirer(numero);
            self.effacees.garder();
        }
    }
    pub fn tout_effacer(&mut self) {
        let n = self.liste.iter().map(|n| n.numero).max().unwrap_or(0).max(self.vu.unwrap_or(0));
        self.liste.clear();
        self.effacees.tout(n);
        self.effacees.garder();
    }

    // ---------------------------------------------------------------------- Le son ------

    /// Celui que Windows jouerait, une seule fois. L'Explorateur s'en chargeait aussi : sans lui, il manque.
    /// `posee` : sa carte est à l'écran. Sans elle, rien ne pourrait arrêter une sonnerie qui recommence : elle sonne une fois.
    fn sonner(&mut self, n: &Note, posee: bool) {
        if !base::sons_permis() || !crate::avec(crate::chef(), |b| b.reglages.oui(Champ::Tinte)).unwrap_or(true) {
            return;
        }
        let nom = match &n.contenu.son {
            Son::Aucun => return,
            Son::Ordinaire if n.bulle.is_some() => "SystemNotification".to_string(),
            Son::Ordinaire => "Notification.Default".to_string(),
            Son::De(s) if s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') => s.clone(),
            Son::De(_) => return,
        };
        let boucle = n.contenu.boucle && posee;
        self.sonne |= boucle;
        #[cfg(feature = "scenario")]
        crate::scenario::noter_ouverture(&format!("son {nom}{}", if boucle { " sans fin" } else { "" }));
        #[cfg(not(feature = "scenario"))]
        unsafe {
            use windows::Win32::Media::Audio::*;
            let _ = PlaySoundW(&HSTRING::from(nom), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM | if boucle { SND_LOOP } else { SND_FLAGS(0) });
        }
    }
    /// La carte qui sonnait est partie, poussée par d'autres ou refaite : son bruit s'arrête avec elle.
    fn taire_sans_carte(&mut self) {
        if !self.pile.iter().flat_map(|p| &p.cartes).any(|c| c.part.is_none() && c.note.contenu.boucle) {
            self.taire();
        }
    }
    fn taire(&mut self) {
        if std::mem::take(&mut self.sonne) {
            #[cfg(feature = "scenario")]
            crate::scenario::noter_ouverture("silence");
            use windows::Win32::Media::Audio::*;
            let _ = unsafe { PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0)) };
        }
    }

    // --------------------------------------------------- Si Windows la montre aussi ------

    /// D'autres Windows savent encore dessiner sans l'Explorateur : on les laisse faire, sans doubler.
    fn chercher_le_double(&mut self) -> Result<()> {
        let Some(p) = &self.pile else { return Ok(()) };
        if banniere_de_windows() {
            noter("notifications : Windows les affiche encore lui-même, la barre le laisse faire");
            self.windows = true;
            self.taire();
            return self.fermer_les_cartes();
        }
        if p.cartes.iter().any(|c| c.part.is_none()) && self.regards < 8 {
            self.regards += 1;
            self.compter(T_DOUBLE, 250);
        }
        Ok(())
    }
}

const PARTIR: Duration = Duration::from_millis(200);
/// `NIN_BALLOONSHOW`, `NIN_BALLOONTIMEOUT`, `NIN_BALLOONUSERCLICK`.
const BULLE_MONTREE: u32 = WM_USER + 2;
const BULLE_PASSEE: u32 = WM_USER + 4;
const BULLE_CLIQUEE: u32 = WM_USER + 5;
/// Ce que Windows répond à l'icône qui a parlé.
fn dire_a_la_bulle(b: Bulle, quoi: u32) {
    if b.message == 0 {
        return;
    }
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    let (w, l) = crate::plateau::parametres(b.numero, b.version, quoi, p);
    unsafe {
        if quoi == BULLE_CLIQUEE {
            let mut pid = 0;
            GetWindowThreadProcessId(fenetres::h(b.f), Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
        }
        let _ = PostMessageW(Some(fenetres::h(b.f)), b.message, w, l);
    }
}
/// La fenêtre des bannières de Windows, si elle est à l'écran. La liste ordinaire des fenêtres ne la montre pas : on la demande par sa classe.
fn banniere_de_windows() -> bool {
    let mut f = HWND::default();
    for _ in 0..64 {
        f = match unsafe { FindWindowExW(None, Some(f), w!("Windows.UI.Core.CoreWindow"), None) } {
            Ok(f) if !f.is_invalid() => f,
            _ => return false,
        };
        let r = fenetres::place(f.0 as isize);
        if !fenetres::visible(f.0 as isize) || fenetres::masquee(f) || r.right - r.left < 150 || r.bottom - r.top < 40 {
            continue;
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
        if fenetres::chemin(pid).is_some_and(|c| c.to_lowercase().ends_with("\\shellexperiencehost.exe")) {
            return true;
        }
    }
    false
}
fn remplace(n: &Note, x: &Note) -> bool {
    n.numero == x.numero || n.de == x.de && !n.marque.is_empty() && n.marque == x.marque && n.groupe == x.groupe
}

/// Une fenêtre passe-t-elle dessous ?
fn couvert(dessous: &[RECT], r: Rect, coin: (f32, f32)) -> bool {
    let (x, y) = (r.x + coin.0, r.y + coin.1);
    dessous.iter().any(|d| (d.left as f32) < x + r.w && d.right as f32 > x && (d.top as f32) < y + r.h && d.bottom as f32 > y)
}
/// La lumière au bord d'un verre. Vrai s'il bouge encore.
pub fn eclairer(b: &Barre, verre: &Glass, bord: &mut Bord, coin: (f32, f32)) -> Result<bool> {
    let anime = !b.mouvement.reduced;
    let r = verre.target();
    bord.couvert = couvert(&b.dessous, r.rect, coin);
    let mut encore = bord.voiler(anime);
    let m = b.decor.matiere(bord.voile, true, &b.palette);
    if let Some(t) = bord.travail(r.rect, r.radius, b.k, b.decor.serie, m) {
        let (doux, net) = b.decor.vue(coin);
        ::verre::eclairer(vec![t], &doux, &net);
        bord.poser(verre, r.rect, &m)?;
    }
    encore |= bord.suivre(verre, anime)?;
    Ok(encore)
}
/// Du bord de l'écran à la première carte : au-dessus de la barre, ou près du bord quand elle est repliée ou cachée.
pub fn ecart(b: &Barre) -> f32 {
    let (e, barre) = (en_rect(b.ecran), b.place_barre());
    let prise = match (b.retiree, b.reglages.oui(Champ::Haut)) {
        (true, _) => return (BORD * b.k).round(),
        (_, true) => barre.bottom() - e.y,
        _ => e.bottom() - barre.y,
    };
    (prise.max(0.0) + JOUR * b.k).round()
}
/// La colonne des cartes : au bord droit de l'écran, du côté de la barre et jusqu'au bord, dans la part du fond d'écran déjà prête.
pub fn place_des_cartes(b: &Barre) -> Rect {
    let (e, k) = (en_rect(b.ecran), b.k);
    let bande = b.decor.bande();
    let l = ((LARGE + MARGE + BORD) * k).round();
    let (y, bas) = if b.reglages.oui(Champ::Haut) { (e.y, bande.bottom().min(e.bottom())) } else { (bande.y.max(e.y), e.bottom()) };
    rect((e.right() - l).round(), y.round(), l, (bas - y).round())
}

/// Un fond d'écran, une allure ou un thème qui change : ce qui est ouvert suit, et reste lisible.
pub type Teint = (u32, Palette);
pub fn teint(b: &Barre) -> Teint {
    (b.decor.serie, b.palette)
}

impl Pile {
    fn accorder(&mut self, b: &Barre) -> Result<()> {
        if self.teint == teint(b) {
            return Ok(());
        }
        let f = self.fenetre;
        (self.fond, self.teint) = (b.decor.fond(&b.gfx, (f.x, f.y), (f.w, f.h))?, teint(b));
        let Some(st) = b.style.clone_leger() else { return Ok(()) };
        for c in &self.cartes {
            c.verre.style(&GlassStyle { backdrop: Backdrop::Wallpaper(self.fond.brush().cast::<CompositionBrush>()?), shadow: st.shadow.clone(), shadow_reach: st.shadow_reach }, &b.palette)?;
        }
        Ok(())
    }
    /// La barre revient dessous : les cartes se poussent. Elles ne redescendent pas tant qu'elles sont là.
    fn laisser_la_place(&mut self, b: &Barre) -> Result<()> {
        let e = ecart(b);
        if e <= self.ecart {
            return Ok(());
        }
        self.ecart = e;
        self.trop()?;
        self.ranger(b)
    }
    /// Au-delà de la limite, ou de la hauteur, la plus vieille qui peut s'en aller s'en va.
    fn trop(&mut self) -> Result<()> {
        loop {
            let la: Vec<&Carte> = self.cartes.iter().filter(|c| c.part.is_none()).collect();
            let haut: f32 = la.iter().map(|c| c.mise.h + JOUR).sum::<f32>() * self.k + self.ecart + MARGE * self.k;
            if la.len() <= 1 || la.len() <= AU_PLUS && haut <= self.fenetre.h {
                return Ok(());
            }
            let n = la.iter().take(la.len() - 1).find(|c| c.fin.is_some()).unwrap_or(&la[0]).note.numero;
            if let Some(c) = self.cartes.iter_mut().find(|c| c.note.numero == n) {
                c.part = Some(Instant::now());
                c.verre.pop_out(PARTIR / 2)?;
                if let Some(b) = c.note.bulle {
                    dire_a_la_bulle(b, BULLE_PASSEE);
                }
            }
        }
    }
    /// Chacune à sa place : la plus neuve contre la barre, les autres à la suite.
    fn ranger(&self, b: &Barre) -> Result<()> {
        let k = self.k;
        let (marge, l) = ((MARGE * k).round(), (LARGE * k).round());
        let mut y = if self.haut { self.ecart } else { self.fenetre.h - self.ecart };
        let mut zones = vec![];
        for c in self.cartes.iter().rev().filter(|c| c.part.is_none()) {
            let h = (c.mise.h * k).round();
            let r = rect(marge, if self.haut { y } else { y - h }, l, h);
            y += (h + (JOUR * k).round()) * if self.haut { 1.0 } else { -1.0 };
            let forme = Shape { rect: r, radius: RAYON * k };
            c.verre.set_anchor(0.5, if self.haut { 0.0 } else { 1.0 })?;
            if !c.verre.visible() {
                // Elle arrive du bord de l'écran, de quelques points à peine.
                c.verre.move_to(Shape { rect: r.offset((22.0 * k).round(), 0.0), radius: RAYON * k }, None)?;
                c.verre.show()?;
                glass::fade(&c.verre.root, Some(0.0), 1.0, b.mouvement.content_in(), Duration::ZERO)?;
            }
            c.verre.pin(&c.boite, r.w, r.h)?;
            c.verre.move_to(forme, b.mouvement.panel())?;
            zones.push((r, RAYON * k));
        }
        self.s.prendre(&zones);
        Ok(())
    }
    fn peindre(&self, b: &Barre) -> Result<()> {
        for c in self.cartes.iter().filter(|c| c.part.is_none()) {
            let survol = self.survol.filter(|s| s.0 == c.note.numero).map(|s| s.1);
            c.calque.paint(LARGE, c.mise.h, self.k, |p| c.mise.peindre(p, &c.note, b, &b.palette, (0.0, 0.0), survol, false))?;
        }
        Ok(())
    }
    /// La carte sous ce point de la fenêtre, et ce qui s'y trouve.
    fn sous(&self, (x, y): (f32, f32)) -> Option<(i64, Zone)> {
        self.cartes.iter().filter(|c| c.part.is_none()).find_map(|c| {
            let r = c.verre.target().rect;
            r.contains(x, y).then(|| (c.note.numero, c.mise.zone((x - r.x) / self.k, (y - r.y) / self.k)))
        })
    }
}

// ---------------------------------------------------------------- Mise en page ------

/// Une tuile posée sur le verre : plus claire que lui, jamais plus sombre.
pub fn tuile(pal: &Palette, vise: bool) -> Color {
    Color::WHITE.alpha(match (pal.dark, vise) {
        (false, false) => 0.34,
        (false, true) => 0.62,
        (true, false) => 0.09,
        (true, true) => 0.17,
    })
}
/// Ce que la souris vise dans une note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zone {
    Corps,
    Croix,
    Bouton(usize),
}
/// Une note mise en page, en unités : la même pour une carte et pour la liste.
pub struct Mise {
    l: f32,
    pub h: f32,
    /// Texte, corps, graisse, pâle, hauteur.
    lignes: Vec<(String, f32, u16, bool, f32)>,
    texte: (f32, f32),
    logo: Option<Rect>,
    image: Option<Rect>,
    boutons: Vec<Rect>,
}
/// Ce texte sur `lignes` lignes au plus, coupé proprement s'il est trop long.
pub fn couper(sh: &Shared, t: &str, corps: f32, graisse: u16, l: f32, lignes: usize) -> (String, f32) {
    let une = sh.measure("Ag", corps, graisse, None).1;
    let au_plus = une * (lignes as f32 + 0.5);
    let h = sh.measure(t, corps, graisse, Some(l)).1;
    if h <= au_plus {
        return (t.to_string(), h);
    }
    let bouts: Vec<usize> = t.char_indices().map(|c| c.0).collect();
    let (mut a, mut b) = (0, bouts.len());
    while b - a > 1 {
        let m = (a + b) / 2;
        if sh.measure(&format!("{}…", t[..bouts[m]].trim_end()), corps, graisse, Some(l)).1 <= au_plus { a = m } else { b = m }
    }
    let court = format!("{}…", t[..bouts[a]].trim_end());
    let h = sh.measure(&court, corps, graisse, Some(l)).1;
    (court, h)
}
impl Mise {
    pub fn de(n: &Note, sh: &Shared, l: f32, liste: bool) -> Mise {
        let logo = n.logo.is_some().then(|| rect(AIR, 38.0, LOGO, LOGO));
        let x = logo.map_or(AIR, |r| r.right() + 12.0);
        let large = l - x - AIR;
        let mut lignes = vec![];
        let mut mettre = |t: &str, corps, graisse, pale, au_plus| {
            if !t.is_empty() {
                let (t, h) = couper(sh, t, corps, graisse, large, au_plus);
                lignes.push((t, corps, graisse, pale, h));
            }
        };
        mettre(&n.contenu.titre, 14.0, 650, false, 2);
        // Tous ses textes à la suite, et pas plus de quatre lignes en tout.
        mettre(&n.contenu.lignes.join("\n"), 13.0, 400, false, if liste { 3 } else { 4 });
        mettre(&n.contenu.source, 11.5, 400, true, 1);
        let texte: f32 = lignes.iter().map(|x| x.4 + 2.0).sum();
        let mut h = (36.0 + texte).max(logo.map_or(0.0, |r| r.bottom()));
        let image = n.image.as_ref().map(|i| {
            let li = (l - 2.0 * AIR).min(i.w as f32);
            let hi = (li * i.h as f32 / i.w.max(1) as f32).min(IMAGE_HAUTE);
            let r = rect(AIR, h + 10.0, li, hi);
            h = r.bottom();
            r
        });
        // Trois par rangée, à parts égales. La liste n'en a pas : un clic y ouvre la notification.
        let combien = if liste { 0 } else { n.contenu.boutons.len() };
        let par = if combien == 4 { 2 } else { 3 };
        let mut boutons = vec![];
        for depart in (0..combien).step_by(par) {
            let ici = (combien - depart).min(par);
            boutons.extend(rect(AIR, h + 10.0, l - 2.0 * AIR, 30.0).columns(ici, 8.0));
            h += 38.0;
        }
        Mise { l, h: (h + AIR - 1.0 + if combien > 0 { 2.0 } else { 0.0 }).round(), lignes, texte: (x, large), logo, image, boutons }
    }
    pub fn croix(&self) -> Rect {
        rect(self.l - 34.0, 7.0, 26.0, 26.0)
    }
    pub fn zone(&self, x: f32, y: f32) -> Zone {
        if self.croix().contains(x, y) {
            return Zone::Croix;
        }
        self.boutons.iter().position(|b| b.contains(x, y)).map_or(Zone::Corps, Zone::Bouton)
    }
    /// `survol` : la souris est dessus, et ce qu'elle vise. `liste` : l'heure à droite.
    #[allow(clippy::too_many_arguments)]
    pub fn peindre(&self, p: &Painter, n: &Note, b: &Barre, pal: &Palette, (ox, oy): (f32, f32), survol: Option<Zone>, liste: bool) {
        let ici = |r: Rect| r.offset(ox, oy);
        let place = ici(rect(AIR, 12.0, 16.0, 16.0));
        let icones = b.c.icones.borrow();
        let icone = n.icone.as_ref().or_else(|| icones.get(&n.cle).and_then(|i| i.as_ref()));
        match icone {
            Some(i) => p.image_fit(i, place, 1.0),
            None => p.icon('\u{EA8F}', place, 13.0, pal.dim),
        }
        let nom = n.nom.clone().unwrap_or_else(|| b.c.nom(&n.cle, &n.chemin));
        let droite = if survol.is_some() || !liste { 40.0 } else { 78.0 };
        p.text(&nom, ici(rect(AIR + 23.0, 11.0, self.l - AIR - 23.0 - droite, 18.0)), style(12.0, 600, pal.dim, Align::Left));
        if survol.is_some() {
            let c = ici(self.croix());
            if survol == Some(Zone::Croix) {
                p.fill(c, 8.0, pal.raised);
            }
            p.icon('\u{E8BB}', c, 9.5, pal.text);
        } else if liste {
            p.text(&heure(n.quand, crate::maintenant()), ici(rect(self.l - AIR - 70.0, 11.0, 70.0, 18.0)), style(11.5, 400, pal.dim, Align::Right));
        }
        if let (Some(i), Some(r)) = (&n.logo, self.logo) {
            p.image(i, ici(r), if n.contenu.rond { LOGO / 2.0 } else { 10.0 }, 1.0);
        }
        let mut y = 36.0;
        for (t, corps, graisse, pale, h) in &self.lignes {
            p.text(t, ici(rect(self.texte.0, y, self.texte.1, *h)), TextStyle { wrap: true, ..style(*corps, *graisse, if *pale { pal.dim } else { pal.text }, Align::Left) });
            y += h + 2.0;
        }
        if let (Some(i), Some(r)) = (&n.image, self.image) {
            p.image(i, ici(r), 10.0, 1.0);
        }
        for (i, (r, b)) in self.boutons.iter().zip(&n.contenu.boutons).enumerate() {
            let r = ici(*r);
            p.fill(r, 9.0, tuile(pal, survol == Some(Zone::Bouton(i))));
            p.text(&b.texte, r.inset(8.0, 0.0), style(12.5, 600, pal.text, Align::Center));
        }
    }
}
/// « 14:05 » aujourd'hui, « hier », puis la date.
pub fn heure(quand: i64, la: i64) -> String {
    let local = |s: i64| {
        let t = ((s + 11_644_473_600) * 10_000_000) as u64;
        let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut a, mut b) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        unsafe {
            let _ = windows::Win32::System::Time::FileTimeToSystemTime(&f, &mut a);
            let _ = windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime(None, &a, &mut b);
        }
        b
    };
    let (q, l, h) = (local(quand), local(la), local(la - 86_400));
    let jour = |s: &SYSTEMTIME| (s.wYear, s.wMonth, s.wDay);
    match jour(&q) {
        j if j == jour(&l) => format!("{:02}:{:02}", q.wHour, q.wMinute),
        j if j == jour(&h) => crate::langue::t("hier").to_string(),
        _ if crate::langue::anglais() => format!("{:02}/{:02}", q.wMonth, q.wDay),
        _ => format!("{:02}/{:02}", q.wDay, q.wMonth),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn note(numero: i64, de: &str, marque: &str, quand: i64) -> Note {
        let contenu = Contenu { titre: "T".into(), lignes: vec!["x".into()], ..Default::default() };
        Note { numero, de: de.into(), cle: de.into(), chemin: String::new(), nom: None, contenu, quand, marque: marque.into(), groupe: String::new(), bulle: None, icone: None, logo: None, image: None }
    }
    #[test]
    fn effacees_gardees() {
        let mut e = Effacees::lire("");
        e.retirer(5);
        e.tout(7);
        e.retirer(9);
        e.retirer(3);
        assert_eq!(e.texte(), "7\n9\n");
        assert_eq!(Effacees::lire(&e.texte()), e);
        assert_eq!([2, 7, 8, 9, -1].map(|n| e.contient(n)), [true, true, false, true, false]);
        (10..300).for_each(|n| e.retirer(n));
        assert_eq!(e.une_par_une.len(), 200);
    }
    #[test]
    fn liste_rangee_et_remplacee() {
        let mut e = Etat::default();
        for n in [note(1, "a", "", 10), note(3, "a", "m", 30), note(2, "b", "m", 20), note(4, "a", "m", 40)] {
            e.garder(n);
        }
        assert_eq!(e.liste.iter().map(|n| n.numero).collect::<Vec<_>>(), [4, 2, 1], "même programme et même marque : une seule");
        e.oublier_les_parties(Some(&[1, 4])).unwrap();
        assert_eq!(e.liste.iter().map(|n| n.numero).collect::<Vec<_>>(), [4, 1]);
        (100..200).for_each(|n| e.garder(note(n, "c", "", n)));
        assert_eq!(e.liste.len(), LISTE);
    }
    #[test]
    fn durees() {
        let s = Duration::from_secs;
        assert_eq!([Genre::Simple, Genre::Longue, Genre::Rappel, Genre::Appel].map(|g| temps(g, s(5))), [Some(s(5)), Some(s(25)), None, None]);
        assert_eq!(temps(Genre::Longue, s(60)), Some(s(60)));
        assert!((5..=300).contains(&duree().as_secs()));
    }
    #[test]
    fn cadre_des_images() {
        assert_eq!(cadrer((400, 200), (96, 96), true), Some((200, 200, 96, 96)));
        assert_eq!(cadrer((1000, 2000), (672, 336), false), Some((1000, 500, 672, 336)));
        assert_eq!(cadrer((100, 40), (672, 336), false), Some((100, 40, 100, 40)), "jamais agrandie");
        assert_eq!(cadrer((0, 40), (672, 336), false), None);
    }
    #[test]
    fn texte_coupe() {
        let sh = Gfx::fonts().unwrap();
        let long = "Une phrase assez longue pour prendre beaucoup de lignes. ".repeat(20);
        let (t, h) = couper(&sh, &long, 13.0, 400, 300.0, 4);
        assert!(t.ends_with('…') && t.len() < long.len(), "{t}");
        let une = sh.measure("Ag", 13.0, 400, None).1;
        assert!((h / une).round() == 4.0, "{h} {une}");
        assert_eq!(couper(&sh, "court", 13.0, 400, 300.0, 4).0, "court");
        let mut n = note(1, "a", "", 0);
        let m = Mise::de(&n, &sh, LARGE, false);
        assert!(m.h > 60.0 && m.h < 110.0, "{}", m.h);
        n.contenu.boutons = ["Oui", "Non"].map(|t| crate::toast::Bouton { texte: t.into(), suite: Suite::Rien }).to_vec();
        let b = Mise::de(&n, &sh, LARGE, false);
        assert_eq!(b.h, m.h + 40.0);
        let (gauche, droite, y) = (100.0, 260.0, b.h - 28.0);
        assert_eq!([b.zone(gauche, y), b.zone(droite, y), b.zone(gauche, 20.0), b.zone(LARGE - 20.0, 20.0)], [Zone::Bouton(0), Zone::Bouton(1), Zone::Corps, Zone::Croix]);
        assert_eq!(Mise::de(&n, &sh, LARGE, true).zone(gauche, y), Zone::Corps, "la liste n'a pas de bouton");
    }
    #[test]
    fn heures_de_la_liste() {
        crate::langue::choisir(Some("fr"), None);
        let la = crate::maintenant();
        assert_eq!(heure(la, la).len(), 5);
        assert_eq!(heure(la - 86_400, la), "hier");
        assert!(heure(la - 5 * 86_400, la).contains('/'));
    }
}
