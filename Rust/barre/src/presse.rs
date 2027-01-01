//! Windows + V : l'historique du presse-papiers, textes et images.
//!
//! Vie privée d'abord. Éteint tant que la personne ne l'a pas allumé, sauf si elle avait allumé celui de Windows. Gardé dans la mémoire de la barre
//! seulement : jamais dans un fichier, ni dans le journal, ni envoyé ; il disparaît avec elle, les épinglés aussi. Ce qu'un programme marque comme
//! confidentiel n'y entre pas, ni ce que copie un gestionnaire de mots de passe. Au plus 25 entrées et 20 Mo.
//!
//! Windows prévient quand quelque chose est copié (`AddClipboardFormatListener`) : le clavier n'est jamais écouté. Un fil à part le lit : un
//! programme qui tarde à donner ce qu'il a copié ne fige pas la barre. Ce fil n'existe que si l'historique est allumé.
use crate::langue::{t, tf};
use crate::panneau::style;
use crate::saisie::{garde, garder, Envoi, Page, Suite};
use crate::{capture, fenetres, noter, remplacer};
use smooth_compose::*;
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{ComputerNameDnsDomain, GetComputerNameExW};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::*;

const AU_PLUS: usize = 25;
const POIDS: usize = 20 << 20;
/// Une image plus grande ne serait pas lue : elle prendrait trop de mémoire, même un instant.
const POINTS: u32 = 60_000_000;
/// La petite image montrée dans la liste, en points.
const MINI: (u32, u32) = (520, 170);

// ------------------------------------------------------------------ Ce qui est gardé ------

#[derive(Clone, PartialEq)]
enum Contenu {
    Texte(Arc<str>),
    /// En PNG, bien plus petit que l'image telle quelle.
    Image(Arc<[u8]>),
}
#[derive(Clone)]
struct Mini {
    /// L'image entière.
    vraie: (u32, u32),
    dim: (u32, u32),
    px: Arc<[u8]>,
}
#[derive(Clone)]
struct Entree {
    n: u64,
    quoi: Contenu,
    mini: Option<Mini>,
    epingle: bool,
}
impl Entree {
    fn poids(&self) -> usize {
        self.mini.as_ref().map_or(0, |m| m.px.len())
            + match &self.quoi {
                Contenu::Texte(t) => t.len(),
                Contenu::Image(i) => i.len(),
            }
    }
}
struct Histoire {
    /// Éteint, rien n'entre : même ce qui était en train d'être lu.
    allume: bool,
    /// La plus récente d'abord.
    v: Vec<Entree>,
    n: u64,
    /// L'entrée qui est en ce moment dans le presse-papiers, et le numéro que Windows lui a donné.
    actuelle: (u64, u32),
}
impl Histoire {
    /// Le numéro de l'entrée, si elle est gardée.
    fn ajouter(&mut self, quoi: Contenu, mini: Option<Mini>) -> Option<u64> {
        if !self.allume {
            return None;
        }
        // Déjà là : elle remonte, et reste épinglée.
        if let Some(n) = self.v.iter().position(|e| e.quoi == quoi) {
            let e = self.v.remove(n);
            self.v.insert(0, e);
            return Some(self.v[0].n);
        }
        self.n += 1;
        self.v.insert(0, Entree { n: self.n, quoi, mini, epingle: false });
        // Les plus vieilles s'en vont. S'il n'y a que des épinglées, c'est la nouvelle qui n'entre pas.
        while self.v.len() > AU_PLUS || self.v.iter().map(Entree::poids).sum::<usize>() > POIDS {
            match self.v.iter().rposition(|e| !e.epingle) {
                Some(n) => drop(self.v.remove(n)),
                None => break,
            }
        }
        self.v.iter().any(|e| e.n == self.n).then_some(self.n)
    }
    /// Éteint : plus rien n'est su, pas même que ce qui est copié en ce moment est déjà connu. Rallumé, il doit le relire.
    fn vider(&mut self) {
        (self.allume, self.v, self.actuelle) = (false, vec![], (0, 0));
    }
    /// Ce numéro du presse-papiers est celui d'une entrée qui est là.
    fn connue(&self, numero: u32) -> bool {
        numero == self.actuelle.1
    }
    fn epingler(&mut self, n: u64) {
        self.v.iter_mut().filter(|e| e.n == n).for_each(|e| e.epingle = !e.epingle);
    }
}
static HISTOIRE: Mutex<Histoire> = Mutex::new(Histoire { allume: false, v: vec![], n: 0, actuelle: (0, 0) });
fn histoire() -> MutexGuard<'static, Histoire> {
    HISTOIRE.lock().unwrap_or_else(|e| e.into_inner())
}

// ------------------------------------------------------------------- Allumé ou non ------

fn nombre(ou: HKEY, cle: PCWSTR, nom: PCWSTR) -> Option<u32> {
    let (mut v, mut l) = (0u32, 4u32);
    unsafe { RegGetValueW(ou, cle, nom, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut l)) }.is_ok().then_some(v)
}
/// Windows a reçu l'ordre de ne rien garder : par une entreprise, ou par un outil d'optimisation.
fn coupe() -> bool {
    nombre(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Policies\\Microsoft\\Windows\\System"), w!("AllowClipboardHistory")) == Some(0)
}
/// Une entreprise ou une école s'occupe de ce PC. Dans le doute, oui.
fn gere() -> bool {
    unsafe {
        let (mut nom, mut l) = ([0u16; 256], 256u32);
        let domaine = GetComputerNameExW(ComputerNameDnsDomain, Some(PWSTR(nom.as_mut_ptr())), &mut l).is_err() || l > 0;
        let mut cle = HKEY::default();
        let nuage = RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Control\\CloudDomainJoin\\JoinInfo"), None, KEY_READ, &mut cle).is_ok() && {
            let r = RegEnumKeyW(cle, 0, Some(&mut nom)).is_ok();
            let _ = RegCloseKey(cle);
            r
        };
        // Rarement utile : chargé pour cette seule question, puis rendu.
        let a_distance = || {
            let Ok(m) = LoadLibraryExW(w!("mdmregistration.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return true };
            let mut oui = BOOL(1);
            let r = GetProcAddress(m, s!("IsDeviceRegisteredWithManagement")).is_some_and(|f| {
                let f: extern "system" fn(*mut BOOL, u32, *mut u16) -> HRESULT = std::mem::transmute(f);
                f(&mut oui, 0, std::ptr::null_mut()).is_ok()
            });
            let _ = FreeLibrary(m);
            !r || oui.as_bool()
        };
        domaine || nuage || a_distance()
    }
}
/// Coupé par ceux qui s'occupent de ce PC : ce n'est pas à nous de passer outre. Sur un PC personnel, c'est à la personne de choisir.
fn interdit() -> bool {
    coupe() && gere()
}
/// Ce que la personne a choisi ici ; sinon, ce qu'elle avait choisi dans Windows.
fn voulu(ici: Option<&str>, windows: Option<u32>, coupe: bool) -> bool {
    match ici {
        Some(v) => v == "oui",
        None => windows == Some(1) && !coupe,
    }
}
fn allume() -> bool {
    voulu(garde("presse").as_deref(), nombre(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Clipboard"), w!("EnableClipboardHistory")), coupe()) && !interdit()
}
/// La fenêtre du fil qui lit, s'il tourne.
static FIL: Mutex<isize> = Mutex::new(0);
/// Commence à garder ce qui est copié, si la personne le veut. Seulement pendant le remplacement : sinon, Windows + V est à Windows.
pub fn suivre() {
    if !remplacer::actif() || !allume() {
        return;
    }
    let mut f = FIL.lock().unwrap_or_else(|e| e.into_inner());
    if *f != 0 {
        return;
    }
    histoire().allume = true;
    LUE.store(false, Ordering::Relaxed);
    let (dire, pret) = mpsc::channel();
    if let Err(e) = std::thread::Builder::new().name("presse-papiers".into()).spawn(move || tenir(dire)) {
        return noter(&format!("l'historique du presse-papiers ne s'ouvre pas : {e}"));
    }
    *f = pret.recv_timeout(Duration::from_secs(1)).unwrap_or(0);
}
/// N'écoute plus, et oublie tout.
pub fn oublier() {
    let f = std::mem::take(&mut *FIL.lock().unwrap_or_else(|e| e.into_inner()));
    if f != 0 {
        let _ = unsafe { PostMessageW(Some(fenetres::h(f)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    let mut h = histoire();
    h.vider();
}

// ---------------------------------------------------------------- Lire ce qui est copié ------

/// Ce qui était déjà copié en ouvrant l'historique a été regardé.
static LUE: AtomicBool = AtomicBool::new(false);
/// Certains programmes copient en plusieurs fois, et d'autres le relisent aussitôt : nous passons après.
const PEU_APRES: u32 = 80;
const T_LIRE: usize = 1;

fn tenir(dire: mpsc::Sender<isize>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = (|| -> Result<()> {
            let m: HINSTANCE = GetModuleHandleW(None)?.into();
            let c = WNDCLASSW { lpfnWndProc: Some(oreille), hInstance: m, lpszClassName: w!("OptiMonor.Presse"), ..Default::default() };
            RegisterClassW(&c);
            let f = CreateWindowExW(WINDOW_EX_STYLE(0), c.lpszClassName, None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(m), None)?;
            AddClipboardFormatListener(f)?;
            let _ = dire.send(f.0 as isize);
            // Ce qui est déjà copié en fait partie.
            lire(f);
            LUE.store(true, Ordering::Relaxed);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
            Ok(())
        })();
        if let Err(e) = r {
            noter(&format!("l'historique du presse-papiers ne s'ouvre pas : {e}"));
        }
        CoUninitialize();
    }
}
unsafe extern "system" fn oreille(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CLIPBOARDUPDATE => _ = SetTimer(Some(f), T_LIRE, PEU_APRES, None),
        WM_TIMER => {
            let _ = KillTimer(Some(f), T_LIRE);
            lire(f);
        }
        WM_DESTROY => {
            let _ = RemoveClipboardFormatListener(f);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(f, m, w, l),
    }
    LRESULT(0)
}
fn lire(f: HWND) {
    let numero = unsafe { GetClipboardSequenceNumber() };
    // Ce que nous avons remis nous-mêmes est déjà connu : le tenir maintenant gênerait la fenêtre qui le colle.
    if histoire().connue(numero) {
        return;
    }
    // Une erreur est dite sans rien de ce qui a été copié.
    let image = |png: Vec<u8>| if png.len() > POIDS { Ok(None) } else { reduire(&png).map(|m| Some((Contenu::Image(png.into()), Some(m)))) };
    let lu = match pris(f) {
        Some(Brut::Texte(t)) => Ok(Some((Contenu::Texte(t.into()), None))),
        Some(Brut::Png(p)) => image(p),
        Some(Brut::Points(l, h, v)) => {
            let png = capture::en_png(l, h, &v);
            drop(v);
            png.and_then(image)
        }
        None => Ok(None),
    };
    match lu {
        Ok(Some((quoi, mini))) => {
            let mut h = histoire();
            if let Some(n) = h.ajouter(quoi, mini) {
                h.actuelle = (n, numero);
            }
        }
        Ok(None) => {}
        Err(e) => noter(&format!("image copiée non lue : {e}")),
    }
}
enum Brut {
    Texte(String),
    Png(Vec<u8>),
    Points(u32, u32, Vec<u32>),
}
/// Le presse-papiers, ouvert par nous le temps de s'en servir.
struct Tenu;
impl Tenu {
    fn ouvrir(f: HWND) -> Option<Tenu> {
        // Un autre programme peut le tenir un instant.
        (0..15).find_map(|n| {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(20));
            }
            unsafe { OpenClipboard(Some(f)) }.is_ok().then_some(Tenu)
        })
    }
    fn octets(&self, sorte: u32, max: usize) -> Option<Vec<u8>> {
        unsafe {
            let h = HGLOBAL(GetClipboardData(sorte).ok()?.0);
            let l = GlobalSize(h);
            if l == 0 || l > max {
                return None;
            }
            let p = GlobalLock(h) as *const u8;
            if p.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(p, l).to_vec();
            let _ = GlobalUnlock(h);
            Some(v)
        }
    }
}
impl Drop for Tenu {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}
/// Le programme qui l'a copié est un gestionnaire de mots de passe.
fn coffre(chemin: &str) -> bool {
    const COFFRES: [&str; 14] = ["keepass", "1password", "onepassword", "bitwarden", "dashlane", "lastpass", "enpass", "protonpass", "proton pass", "nordpass", "roboform", "keeper", "passwordsafe", "pwsafe"];
    let nom = std::path::Path::new(chemin).file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    COFFRES.iter().any(|c| nom.starts_with(c))
}
/// Ce que ce programme demande de ne garder nulle part.
fn confidentiel() -> bool {
    let la = |n| unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(n)) }.is_ok();
    la(w!("ExcludeClipboardContentFromMonitorProcessing")) || la(w!("Clipboard Viewer Ignore"))
}
fn pris(f: HWND) -> Option<Brut> {
    const TEXTE: u32 = 13;
    const IMAGE: u32 = 2;
    let tenu = Tenu::ouvrir(f)?;
    if confidentiel() {
        return None;
    }
    let la = |n| unsafe { IsClipboardFormatAvailable(n) }.is_ok();
    let permis = unsafe { RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")) };
    // 0 : non. Illisible : non plus.
    if la(permis) && tenu.octets(permis, 64).is_none_or(|v| v.iter().take(4).all(|o| *o == 0)) {
        return None;
    }
    let mut pid = 0;
    if let Ok(de) = unsafe { GetClipboardOwner() } {
        unsafe { GetWindowThreadProcessId(de, Some(&mut pid)) };
    }
    if pid != 0 && fenetres::chemin(pid).is_some_and(|c| coffre(&c)) {
        return None;
    }
    if la(TEXTE) {
        let v = tenu.octets(TEXTE, 2 * POIDS)?;
        let v: Vec<u16> = v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        return Some(String::from_utf16_lossy(&v)).filter(|t| !t.trim().is_empty()).map(Brut::Texte);
    }
    let png = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    if la(png) {
        if let Some(v) = tenu.octets(png, POIDS) {
            return Some(Brut::Png(v));
        }
    }
    if !la(IMAGE) {
        return None;
    }
    unsafe {
        let b = HBITMAP(GetClipboardData(IMAGE).ok()?.0);
        let mut i = BITMAP::default();
        GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut i as *mut _ as _));
        let (l, h) = (i.bmWidth.max(0) as u32, i.bmHeight.max(0) as u32);
        if l == 0 || h == 0 || l as u64 * h as u64 > POINTS as u64 {
            return None;
        }
        let mut v = vec![0u32; (l * h) as usize];
        let mut e = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h, Some(v.as_mut_ptr() as _), &mut e, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        (n == h as i32).then_some(Brut::Points(l, h, v))
    }
}
/// Ouvre ce PNG, dans la sorte de points demandée.
fn ouvrir_png(png: &[u8], sorte: &GUID, au_plus: Option<(u32, u32)>) -> Result<((u32, u32), (u32, u32), IWICBitmapSource)> {
    unsafe {
        let u: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = SHCreateMemStream(Some(png)).ok_or_else(Error::empty)?;
        let i = u.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut l, mut h) = (0, 0);
        i.GetSize(&mut l, &mut h)?;
        if l == 0 || h == 0 || l as u64 * h as u64 > POINTS as u64 {
            return Err(E_INVALIDARG.into());
        }
        let mut dim = (l, h);
        let mut source: IWICBitmapSource = i.cast()?;
        if let Some(m) = au_plus {
            let k = (m.0 as f32 / l as f32).min(m.1 as f32 / h as f32).min(1.0);
            dim = (((l as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            let r = u.CreateBitmapScaler()?;
            r.Initialize(&source, dim.0, dim.1, WICBitmapInterpolationModeFant)?;
            source = r.cast()?;
        }
        Ok(((l, h), dim, WICConvertBitmapSource(sorte, &source)?))
    }
}
fn reduire(png: &[u8]) -> Result<Mini> {
    let (vraie, dim, s) = ouvrir_png(png, &GUID_WICPixelFormat32bppPBGRA, Some(MINI))?;
    let mut px = vec![0u8; (dim.0 * dim.1 * 4) as usize];
    unsafe { s.CopyPixels(std::ptr::null(), dim.0 * 4, &mut px)? };
    Ok(Mini { vraie, dim, px: px.into() })
}

// ------------------------------------------------------------------------- Remettre ------

/// Remet cette entrée dans le presse-papiers. Faux : un autre programme le tient. D'un fil à part.
pub fn remettre(n: u64) -> bool {
    // Elle y est encore : la laisser garde sa mise en forme.
    if histoire().actuelle == (n, unsafe { GetClipboardSequenceNumber() }) {
        return true;
    }
    let Some(quoi) = histoire().v.iter().find(|e| e.n == n).map(|e| e.quoi.clone()) else { return false };
    let r = match &quoi {
        Contenu::Texte(t) => donner(t),
        Contenu::Image(png) => (|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let (_, (l, h), s) = ouvrir_png(png, &GUID_WICPixelFormat32bppBGRA, None)?;
            let mut v = vec![0u32; (l * h) as usize];
            s.CopyPixels(std::ptr::null(), l * 4, std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, v.len() * 4))?;
            capture::copier(l, h, &v, png)
        })(),
    };
    if let Err(e) = &r {
        noter(&format!("le presse-papiers est refusé : {e}"));
        return false;
    }
    let mut h = histoire();
    if h.ajouter(quoi, None) == Some(n) {
        h.actuelle = (n, unsafe { GetClipboardSequenceNumber() });
    }
    drop(h);
    laisser_libre();
    true
}
/// Un service de Windows, et d'autres programmes, lisent aussitôt ce qui vient d'être copié. Une fenêtre qui colle pendant ce temps le trouve occupé
/// et ne colle rien, sans le dire : c'est arrivé une fois sur quarante. Attend donc qu'il soit resté libre un moment.
fn laisser_libre() {
    let mut de_suite = 0;
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(20));
        // Ouvert puis rendu, sans rien y lire.
        de_suite = if unsafe { OpenClipboard(None) }.is_ok() { drop(Tenu); de_suite + 1 } else { 0 };
        if de_suite == 5 {
            return;
        }
    }
}
fn donner(t: &str) -> Result<()> {
    const TEXTE: u32 = 13;
    let u: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        // Une fenêtre à nous : sans elle, Windows refuse ce qu'on lui donne.
        let f = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        let r = Tenu::ouvrir(f).ok_or_else(|| Error::from(E_ACCESSDENIED)).and_then(|_tenu| {
            EmptyClipboard()?;
            let g = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2)?;
            std::ptr::copy_nonoverlapping(u.as_ptr(), GlobalLock(g) as *mut u16, u.len());
            let _ = GlobalUnlock(g);
            // Accepté, ce bloc est à Windows.
            SetClipboardData(TEXTE, Some(HANDLE(g.0))).map(|_| ())
        });
        let _ = DestroyWindow(f);
        r
    }
}

// ----------------------------------------------------------------------- Le panneau ------

const L: f32 = 392.0;
const BORD: f32 = 14.0;
const LISTE: Rect = Rect { x: BORD, y: 52.0, w: L - 2.0 * BORD, h: 336.0 };
const JOUR: f32 = 6.0;
/// Numéros de ce qui se clique : la ligne, son épingle, sa corbeille.
const EPINGLE: u32 = 100;
const CORBEILLE: u32 = 200;
const TOUT: u32 = 900;
const ETEINDRE: u32 = 901;
const ACTIVER: u32 = 902;

struct Ligne {
    n: u64,
    epingle: bool,
    texte: String,
    /// Coupé pour tenir sur deux lignes : fait à la première image.
    coupe: bool,
    image: Option<(Rc<Bitmap>, (u32, u32))>,
}
impl Ligne {
    fn haut(&self) -> f32 {
        if self.image.is_some() { 96.0 } else { 54.0 }
    }
}
pub struct Presse {
    allume: bool,
    lignes: Vec<Ligne>,
    choisi: usize,
    /// Ce qui est passé au-dessus de la liste.
    defile: f32,
    /// Un premier clic sur « Éteindre ».
    sur: bool,
}
impl Presse {
    pub fn nouveau() -> Presse {
        let mut p = Presse { allume: allume(), lignes: vec![], choisi: 0, defile: 0.0, sur: false };
        p.relire();
        p
    }
    fn relire(&mut self) {
        self.lignes = histoire()
            .v
            .iter()
            .map(|e| Ligne {
                n: e.n,
                epingle: e.epingle,
                texte: match &e.quoi {
                    // Les premiers mots suffisent, sur une seule ligne.
                    Contenu::Texte(t) => t.trim_start().chars().take(400).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "),
                    Contenu::Image(_) => String::new(),
                },
                coupe: false,
                image: e.mini.as_ref().map(|m| (Bitmap::new(m.dim.0, m.dim.1, m.px.to_vec()), m.vraie)),
            })
            .collect();
        self.sur = false;
        self.aller(self.choisi);
    }
    fn y(&self, n: usize) -> f32 {
        self.lignes[..n].iter().map(|l| l.haut() + JOUR).sum()
    }
    fn aller(&mut self, n: usize) -> Suite {
        self.choisi = n.min(self.lignes.len().saturating_sub(1));
        if let Some(l) = self.lignes.get(self.choisi) {
            let y = self.y(self.choisi);
            self.defile = self.defile.min(y).max(y + l.haut() - LISTE.h);
        }
        self.borner()
    }
    fn borner(&mut self) -> Suite {
        self.defile = self.defile.min(self.y(self.lignes.len()) - JOUR - LISTE.h).max(0.0);
        Suite::Peindre
    }
    fn changer(&mut self, g: impl FnOnce(&mut Histoire)) -> Suite {
        g(&mut histoire());
        self.relire();
        Suite::Peindre
    }
    fn effacer(&mut self, n: usize) -> Suite {
        let Some(id) = self.lignes.get(n).map(|l| l.n) else { return Suite::Rien };
        self.changer(|h| h.v.retain(|e| e.n != id))
    }
    fn epingler(&mut self, n: usize) -> Suite {
        let Some(id) = self.lignes.get(n).map(|l| l.n) else { return Suite::Rien };
        self.changer(|h| h.epingler(id))
    }
    fn coller(&self, n: usize) -> Suite {
        self.lignes.get(n).map_or(Suite::Rien, |l| Suite::Envoyer(Envoi::Coller(l.n)))
    }
    /// Les épinglées restent, comme dans Windows.
    fn tout_effacer(&mut self) -> Suite {
        self.changer(|h| h.v.retain(|e| e.epingle))
    }
    fn activer(&mut self) -> Suite {
        if interdit() {
            return Suite::Fermer;
        }
        garder("presse", "oui");
        suivre();
        // Que ce qui vient d'être copié soit déjà dans la liste.
        (0..20).take_while(|_| !LUE.load(Ordering::Relaxed)).for_each(|_| std::thread::sleep(Duration::from_millis(15)));
        Suite::Refaire
    }
}
impl Page for Presse {
    fn dim(&self) -> (f32, f32) {
        (L, if self.allume { LISTE.bottom() + 40.0 } else { 200.0 })
    }
    fn touche(&mut self, k: VIRTUAL_KEY, _: bool, maj: bool) -> Suite {
        match k {
            VK_ESCAPE => Suite::Fermer,
            VK_RETURN if !self.allume => self.activer(),
            VK_RETURN => self.coller(self.choisi),
            VK_UP => self.aller(self.choisi.saturating_sub(1)),
            VK_DOWN => self.aller(self.choisi + 1),
            VK_PRIOR => self.aller(self.choisi.saturating_sub(5)),
            VK_NEXT => self.aller(self.choisi + 5),
            VK_HOME => self.aller(0),
            VK_END => self.aller(self.lignes.len()),
            VK_SPACE => self.epingler(self.choisi),
            VK_DELETE if maj => self.tout_effacer(),
            VK_DELETE => self.effacer(self.choisi),
            _ => Suite::Rien,
        }
    }
    fn clic(&mut self, quoi: u32, _: bool) -> Suite {
        match quoi {
            ACTIVER => self.activer(),
            TOUT => self.tout_effacer(),
            // Il oublie tout, les épinglés aussi : un second clic le confirme.
            ETEINDRE if !self.sur => {
                self.sur = true;
                Suite::Peindre
            }
            ETEINDRE => {
                garder("presse", "non");
                oublier();
                Suite::Refaire
            }
            n if n >= CORBEILLE => self.effacer((n - CORBEILLE) as usize),
            n if n >= EPINGLE => self.epingler((n - EPINGLE) as usize),
            n => self.coller(n as usize),
        }
    }
    fn molette(&mut self, crans: i32) -> Suite {
        self.defile -= 60.0 * crans as f32;
        self.borner()
    }
    fn peindre(&mut self, p: &mut Painter, pal: &Palette, survol: Option<u32>) -> Vec<(Rect, u32)> {
        let mut zones = vec![];
        p.text(t("Presse-papiers"), rect(BORD + 4.0, 12.0, 150.0, 30.0), style(15.0, 650, pal.text, Align::Left));
        if !self.allume {
            let interdit = interdit();
            let mot = if interdit { t("L'entreprise à qui est ce PC ne permet pas de garder ce qui est copié.") } else { t("La barre peut retenir ce que tu copies, textes et images, pour le recoller plus tard. C'est gardé en mémoire seulement : jamais sur le disque, jamais envoyé, et oublié quand la barre se ferme.") };
            p.text(mot, rect(BORD + 4.0, 48.0, L - 2.0 * BORD - 8.0, 84.0), TextStyle { wrap: true, ..style(13.0, 400, pal.text, Align::Left) });
            if !interdit {
                let r = rect(BORD + 4.0, 148.0, p.measure(t("Activer"), 13.0, 650) + 36.0, 36.0);
                p.fill(r, 18.0, pal.accent);
                p.text(t("Activer"), r, style(13.0, 650, pal.on_accent, Align::Center));
                p.text(t("Entrée, ou Échap pour laisser éteint"), rect(r.right() + 14.0, r.y, L - r.right() - 14.0 - BORD, r.h), style(11.0, 400, pal.dim, Align::Left));
                zones.push((r, ACTIVER));
            }
            return zones;
        }
        let mut x = L - BORD;
        for (mot, id) in [(if self.sur { t("Tout oublier ?") } else { t("Éteindre") }, ETEINDRE), (t("Tout effacer"), TOUT)] {
            let l = p.measure(mot, 11.5, 600) + 24.0;
            let r = rect(x - l, 13.0, l, 28.0);
            let demande = id == ETEINDRE && self.sur;
            p.fill(r, 14.0, if demande { pal.accent } else if survol == Some(id) { pal.raised } else { pal.track });
            p.text(mot, r, style(11.5, 600, if demande { pal.on_accent } else { pal.text }, Align::Center));
            zones.push((r, id));
            x -= l + 6.0;
        }
        p.clip(LISTE.inset(-2.0, -2.0));
        let mut y = LISTE.y - self.defile;
        for (n, l) in self.lignes.iter_mut().enumerate() {
            let r = rect(LISTE.x, y, LISTE.w, l.haut());
            y += r.h + JOUR;
            if !p.sees(r) {
                continue;
            }
            let ici = n == self.choisi;
            let dessus = survol.is_some_and(|s| s % 100 == n as u32 && s < TOUT);
            // Plus claires que le verre, jamais plus sombres.
            p.fill(r, 12.0, if ici || dessus { pal.raised } else { pal.raised.alpha(pal.raised.a * 0.45) });
            if ici {
                p.stroke(r, 12.0, 2.0, pal.accent);
            }
            let texte = rect(r.x + 12.0, r.y + 8.0, r.w - 12.0 - 70.0, r.h - 16.0);
            if let Some((i, vraie)) = &l.image {
                let k = (texte.w / i.w as f32).min(texte.h / i.h as f32).min(1.0);
                p.image(i, rect(texte.x, texte.y + (texte.h - i.h as f32 * k) / 2.0, i.w as f32 * k, i.h as f32 * k), 6.0, 1.0);
                p.text(&format!("{} × {}", vraie.0, vraie.1), rect(r.right() - 82.0, r.bottom() - 24.0, 72.0, 16.0), style(10.5, 400, pal.dim, Align::Right));
            } else {
                let ecrit = TextStyle { wrap: true, ..style(12.5, 450, pal.text, Align::Left) };
                if !std::mem::replace(&mut l.coupe, true) {
                    l.texte = raccourcir(p, &l.texte, texte.w);
                }
                let h = p.height(&l.texte, 12.5, 450, texte.w);
                p.text(&l.texte, rect(texte.x, r.y + (r.h - h) / 2.0, texte.w, h + 1.0), ecrit);
            }
            zones.push((r, n as u32));
            // Ses boutons, seulement là où l'on est ; une épinglée le montre toujours.
            for (i, id, dx) in [(if l.epingle { '\u{E841}' } else { '\u{E718}' }, EPINGLE + n as u32, 62.0), ('\u{E74D}', CORBEILLE + n as u32, 34.0)] {
                let b = rect(r.right() - dx, r.y + if l.image.is_some() { 8.0 } else { (r.h - 28.0) / 2.0 }, 28.0, 28.0);
                if ici || dessus || l.epingle && id < CORBEILLE {
                    if survol == Some(id) {
                        p.fill(b, 14.0, pal.track);
                    }
                    p.icon(i, b, 13.0, if l.epingle && id < CORBEILLE { pal.accent } else { pal.text });
                    zones.push((b, id));
                }
            }
        }
        p.unclip();
        // Ce qui dépasse de la liste ne se clique pas.
        zones.retain(|z| z.1 >= TOUT || z.0.y + z.0.h / 2.0 > LISTE.y && z.0.y + z.0.h / 2.0 < LISTE.bottom());
        if self.lignes.is_empty() {
            p.text(t("Copie un texte ou une image : tu les retrouveras ici"), rect(BORD, LISTE.y + 130.0, L - 2.0 * BORD, 24.0), style(13.0, 400, pal.dim, Align::Center));
        } else {
            let ou = tf("%1 sur %2", &[&(self.choisi + 1).to_string(), &self.lignes.len().to_string()]);
            p.text(t("Entrée colle · Espace épingle · Suppr efface"), rect(BORD + 4.0, LISTE.bottom() + 10.0, 290.0, 20.0), style(11.0, 400, pal.dim, Align::Left));
            p.text(&ou, rect(L - BORD - 70.0, LISTE.bottom() + 10.0, 66.0, 20.0), style(11.0, 400, pal.dim, Align::Right));
        }
        zones
    }
}
/// Coupe ce qui prendrait plus de deux lignes.
fn raccourcir(p: &Painter, t: &str, l: f32) -> String {
    let deux = p.height("a\na", 12.5, 450, l) + 1.0;
    let tient = |t: &str| p.height(t, 12.5, 450, l) <= deux;
    if tient(t) {
        return t.to_string();
    }
    let c: Vec<char> = t.chars().collect();
    let coupe = |n: usize| format!("{}…", c[..n].iter().collect::<String>().trim_end());
    let (mut oui, mut non) = (0, c.len());
    while non - oui > 1 {
        let n = (oui + non) / 2;
        if tient(&coupe(n)) {
            oui = n;
        } else {
            non = n;
        }
    }
    coupe(oui)
}

#[cfg(test)]
mod essais {
    //! Le presse-papiers de ce PC n'est jamais lu ni changé ici : il l'est par les essais sur des machines neuves.
    use super::*;
    fn neuve() -> Histoire {
        Histoire { allume: true, v: vec![], n: 0, actuelle: (0, 0) }
    }
    fn texte(t: &str) -> Contenu {
        Contenu::Texte(t.into())
    }
    fn noms(h: &Histoire) -> Vec<String> {
        h.v.iter().map(|e| if let Contenu::Texte(t) = &e.quoi { t.chars().take(8).collect() } else { "image".into() }).collect()
    }
    #[test]
    fn la_plus_recente_d_abord() {
        let mut h = neuve();
        assert_eq!(["a", "b", "c", "a"].map(|t| h.ajouter(texte(t), None)), [Some(1), Some(2), Some(3), Some(1)]);
        assert_eq!(noms(&h), ["a", "c", "b"]);
        h.allume = false;
        assert_eq!(h.ajouter(texte("d"), None), None);
        assert_eq!(h.v.len(), 3, "éteint, rien n'entre");
    }
    #[test]
    fn eteint_puis_rallume() {
        let mut h = neuve();
        h.actuelle = (h.ajouter(texte("a"), None).unwrap(), 7);
        assert!(h.connue(7), "la même copie n'est pas relue");
        h.vider();
        assert!(!h.connue(7) && !h.allume && h.v.is_empty(), "rallumé, ce qui est encore copié revient dans la liste");
    }
    #[test]
    fn jamais_plus_de_25_ni_20_mo() {
        let mut h = neuve();
        h.ajouter(texte("garde"), None);
        h.epingler(1);
        (0..60).for_each(|n| _ = h.ajouter(texte(&format!("n{n}")), None));
        assert_eq!(h.v.len(), AU_PLUS);
        assert_eq!((noms(&h)[0].as_str(), noms(&h)[AU_PLUS - 1].as_str()), ("n59", "garde"), "l'épinglée reste");
        let gros = |c: &str| c.repeat(6 << 20);
        ["x", "y", "z", "w"].iter().for_each(|c| _ = h.ajouter(texte(&gros(c)), None));
        assert!(h.v.iter().map(Entree::poids).sum::<usize>() <= POIDS);
        assert!(noms(&h).contains(&"garde".to_string()));
        // Plus gros que tout : lui seul ne reste pas, et l'épinglée ne s'en va pas.
        assert_eq!(h.ajouter(texte(&"q".repeat(POIDS + 1)), None), None);
        assert_eq!(noms(&h), ["garde"]);
    }
    #[test]
    fn que_des_epinglees() {
        let mut h = neuve();
        (0..AU_PLUS as u64).for_each(|n| {
            h.ajouter(texte(&n.to_string()), None);
            h.epingler(n + 1);
        });
        h.ajouter(texte("de trop"), None);
        assert!(h.v.len() == AU_PLUS && !noms(&h).contains(&"de trop".to_string()));
    }
    #[test]
    fn eteint_au_depart() {
        assert!(!voulu(None, None, false) && !voulu(None, Some(0), false));
        assert!(voulu(None, Some(1), false), "déjà allumé dans Windows : c'est un oui");
        assert!(!voulu(None, Some(1), true), "coupé d'autorité : ce n'en est plus un");
        assert!(!voulu(Some("non"), Some(1), false) && voulu(Some("oui"), Some(0), true));
    }
    #[test]
    fn gestionnaires_de_mots_de_passe() {
        for c in [r"C:\Program Files\KeePassXC\KeePassXC.exe", r"C:\a\KeePass.exe", r"C:\a\1Password.exe", r"C:\a\Bitwarden.exe", r"C:\a\Proton Pass.exe"] {
            assert!(coffre(c), "{c}");
        }
        assert!(!coffre(r"C:\Windows\notepad.exe") && !coffre("") && !coffre(r"C:\Bitwarden\autre.exe"));
    }
    #[test]
    fn image_reduite_puis_entiere() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let v: Vec<u32> = (0..1300 * 850u32).map(|n| 0xff00_0000 | (n * 7) & 0xff_ffff).collect();
        let png = capture::en_png(1300, 850, &v).unwrap();
        let m = reduire(&png).unwrap();
        assert_eq!((m.vraie, m.dim), ((1300, 850), (260, 170)));
        let (_, (l, h), s) = ouvrir_png(&png, &GUID_WICPixelFormat32bppBGRA, None).unwrap();
        let mut o = vec![0u8; (l * h * 4) as usize];
        unsafe { s.CopyPixels(std::ptr::null(), l * 4, &mut o).unwrap() };
        assert!(o.chunks_exact(4).zip(&v).all(|(o, v)| o[..3] == v.to_le_bytes()[..3]), "pas un point de perdu");
    }
}
