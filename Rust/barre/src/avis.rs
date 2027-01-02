//! Les icônes que les programmes posent près de l'heure. Windows 11 ne donne plus leur liste ; on la retrouve sans rien modifier :
//! il garde l'image et le numéro de chacune dans ses réglages, et il dit pour chacune où elle est affichée en ce moment.
use crate::fenetres::chemin;
use crate::reglages::Genre;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::*;

const OU: PCWSTR = w!("Control Panel\\NotifyIconSettings");

/// Comment lui parler.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Source {
    /// Par la barre de Windows, à la place de son bouton.
    #[default]
    Windows,
    /// Directement à son programme : la barre a pris la place de celle de Windows.
    Programme { f: isize, numero: u32, message: u32, version: u32 },
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Avis {
    /// Le nom de sa fiche dans Windows : il ne change pas.
    pub id: String,
    pub chemin: String,
    pub texte: String,
    /// Côté en pixels et couleurs (BGRA prémultiplié).
    pub image: Option<(u32, Arc<Vec<u8>>)>,
    /// Sa place dans la barre de Windows.
    pub place: RECT,
    pub source: Source,
    /// Windows la garde derrière sa flèche.
    pub rangee: bool,
    /// Une icône de Windows que la barre a déjà, dessinée par elle.
    pub double: Option<Genre>,
}
/// Le son, le réseau et les clés USB, quand c'est Windows qui les met près de l'heure.
pub fn double(guid: Option<GUID>, chemin: &str, numero: u32) -> Option<Genre> {
    const DE_WINDOWS: u128 = 0x7820ae00_23e3_4229_82c1_e41cb67d5b9c;
    match guid.map(|g| g.to_u128()) {
        Some(g) if g & !(0xff << 96) == DE_WINDOWS => match (g >> 96) as u8 {
            0x73 => Some(Genre::Son),
            0x74 => Some(Genre::Reseau),
            0x78 => Some(Genre::Cles),
            _ => None,
        },
        // « Retirer le périphérique », quand ce n'est pas l'Explorateur qui le montre.
        None if numero == 1124 && chemin.to_lowercase().ends_with("\\rundll32.exe") => Some(Genre::Cles),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clic {
    Gauche,
    Droit,
    Double,
    Milieu,
}

pub struct Suivi {
    pub liste: Arc<Mutex<Vec<Avis>>>,
    pause: Arc<AtomicBool>,
    /// Rien : relire la liste.
    vers: Sender<Option<(Avis, Clic)>>,
}

impl Suivi {
    pub fn suivre(prevenir: isize, message: u32) -> Suivi {
        let (liste, pause) = (Arc::new(Mutex::new(vec![])), Arc::new(AtomicBool::new(false)));
        let (vers, recus) = channel::<Option<(Avis, Clic)>>();
        let (l, arret) = (liste.clone(), pause.clone());
        let _ = std::thread::Builder::new().stack_size(512 << 10).spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut lecteur = Lecteur::default();
            loop {
                if !arret.load(Ordering::Relaxed) {
                    let la = lecteur.lire();
                    let mut garde = l.lock().unwrap_or_else(|e| e.into_inner());
                    if *garde != la {
                        *garde = la;
                        drop(garde);
                        if unsafe { PostMessageW(Some(HWND(prevenir as _)), message, WPARAM(0), LPARAM(0)) }.is_err() {
                            return;
                        }
                    }
                }
                let Ok(premier) = recus.recv() else { return };
                for (a, c) in std::iter::once(premier).chain(recus.try_iter().collect::<Vec<_>>()).flatten() {
                    if let Err(e) = cliquer(a.place, c) {
                        secours(&a, c, e);
                    }
                }
            }
        });
        Suivi { liste, pause, vers }
    }
    /// `p` : où est la souris, que certains programmes veulent savoir.
    pub fn cliquer(&self, a: &Avis, c: Clic, p: POINT) {
        if let Source::Programme { f, numero, message, version } = a.source {
            return crate::plateau::cliquer(f, numero, message, version, c, p);
        }
        let _ = self.vers.send(Some((a.clone(), c)));
    }
    /// Quelque chose a pu changer : relire.
    pub fn relire(&self) {
        let _ = self.vers.send(None);
    }
    pub fn pauser(&self, oui: bool) {
        if self.pause.swap(oui, Ordering::Relaxed) && !oui {
            self.relire();
        }
    }
    #[cfg(feature = "scenario")]
    pub fn en_pause(&self) -> bool {
        self.pause.load(Ordering::Relaxed)
    }
}

/// Prévient quand Windows range une nouvelle icône dans ses réglages.
pub struct Registre {
    cle: HKEY,
    quand: HANDLE,
    attente: Option<crate::evenements::Attente>,
}
impl Registre {
    pub fn suivre(f: HWND, message: u32) -> Option<Registre> {
        unsafe {
            let mut cle = HKEY::default();
            RegOpenKeyExW(HKEY_CURRENT_USER, OU, None, KEY_NOTIFY, &mut cle).ok().ok()?;
            let mut r = Registre { cle, quand: windows::Win32::System::Threading::CreateEventW(None, false, false, None).ok()?, attente: None };
            r.encore(f, message);
            Some(r)
        }
    }
    pub fn encore(&mut self, f: HWND, message: u32) {
        self.attente = None;
        if unsafe { RegNotifyChangeKeyValue(self.cle, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC, Some(self.quand), true) }.is_ok() {
            self.attente = crate::evenements::Attente::nouvelle(self.quand, f, message, crate::evenements::REGISTRE);
        }
    }
}
impl Drop for Registre {
    fn drop(&mut self) {
        self.attente = None;
        unsafe {
            let _ = RegCloseKey(self.cle);
            let _ = CloseHandle(self.quand);
        }
    }
}

/// La fiche d'une icône dans les réglages de Windows.
#[derive(Clone, Debug)]
pub struct Fiche {
    id: String,
    pub chemin: String,
    pub numero: u32,
    pub guid: Option<GUID>,
    texte: String,
    image: Vec<u8>,
    /// Choisie pour rester à côté de l'heure.
    pub montree: bool,
    /// Sa place dans l'ordre que la personne a donné.
    pub rang: usize,
}
/// Les fiches sans leurs images : ce que Windows sait de chaque icône.
pub fn fiches_de_windows() -> Vec<Fiche> {
    fiches(&dossiers(), false)
}

#[derive(Default)]
struct Lecteur {
    /// La fenêtre à laquelle chaque icône répond, une fois trouvée.
    trouvees: HashMap<String, isize>,
    images: HashMap<String, (usize, Option<(u32, Arc<Vec<u8>>)>)>,
    dossiers: Vec<(String, String)>,
}

impl Lecteur {
    fn lire(&mut self) -> Vec<Avis> {
        if self.dossiers.is_empty() {
            self.dossiers = dossiers();
        }
        let ouvertes = fenetres_par_programme();
        let mut v = vec![];
        for f in fiches(&self.dossiers, true) {
            let Some(fenetres) = ouvertes.get(&f.chemin.to_lowercase()) else {
                self.trouvees.remove(&f.id);
                continue;
            };
            let connue = self.trouvees.get(&f.id).copied().filter(|x| fenetres.contains(x));
            let mut place = connue.and_then(|x| ou(x, &f));
            if place.is_none() {
                self.trouvees.remove(&f.id);
                let a_voir = if f.guid.is_some() { &fenetres[..1] } else { &fenetres[..] };
                for x in a_voir {
                    if let Some(r) = ou(*x, &f) {
                        self.trouvees.insert(f.id.clone(), *x);
                        place = Some(r);
                        break;
                    }
                }
            }
            let Some(place) = place else { continue };
            let i = self.images.entry(f.id.clone()).or_insert((0, None));
            if i.0 != empreinte(&f.image) {
                *i = (empreinte(&f.image), crate::musique::reduire(&f.image, 32).ok());
            }
            v.push(Avis { image: i.1.clone(), double: double(f.guid, &f.chemin, f.numero), id: f.id, chemin: f.chemin, texte: f.texte, place, ..Default::default() });
        }
        // De gauche à droite, comme dans la barre de Windows.
        v.sort_by_key(|a| (a.place.left, a.id.clone()));
        v
    }
}
/// Les icônes que la barre de Windows montre maintenant, celles rangées derrière la flèche comprises, avec une fenêtre de leur programme.
/// Rien si elle ne répond pas à temps.
pub fn chez_windows(ms: u64) -> Option<Vec<(Avis, isize, Fiche)>> {
    let (vers, recu) = channel();
    std::thread::Builder::new().stack_size(512 << 10).spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut l = Lecteur::default();
        let v = l.lire();
        let fiches = fiches(&l.dossiers, false);
        let ouvertes = fenetres_par_programme();
        let mut tout = vec![];
        for a in v {
            let (Some(f), Some(i)) = (l.trouvees.get(&a.id).copied(), fiches.iter().find(|f| f.id == a.id)) else { continue };
            // Le même programme ouvert deux fois : une seule fiche, deux icônes.
            let autres = ouvertes.get(&i.chemin.to_lowercase()).filter(|_| i.guid.is_none()).into_iter().flatten().filter(|x| **x != f && ou(**x, i).is_some());
            tout.extend(std::iter::once(f).chain(autres.copied()).map(|f| (a.clone(), f, i.clone())));
        }
        let _ = vers.send(tout);
    }).ok()?;
    recu.recv_timeout(std::time::Duration::from_millis(ms)).ok()
}
fn empreinte(o: &[u8]) -> usize {
    o.iter().fold(o.len() + 1, |h, b| h.wrapping_mul(31).wrapping_add(*b as usize))
}

/// Demande à Windows où il affiche cette icône. Rien si elle n'y est pas.
fn ou(f: isize, i: &Fiche) -> Option<RECT> {
    let mut n = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, ..Default::default() };
    match i.guid {
        Some(g) => n.guidItem = g,
        None => (n.hWnd, n.uID) = (HWND(f as _), i.numero),
    }
    unsafe { Shell_NotifyIconGetRect(&n) }.ok().filter(|r| r.right > r.left)
}

fn dossiers() -> Vec<(String, String)> {
    let de = |id: &GUID| unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().and_then(crate::fenetres::prendre) };
    [FOLDERID_ProgramFilesX64, FOLDERID_ProgramFilesX86, FOLDERID_System, FOLDERID_Windows].iter().filter_map(|g| Some((format!("{{{g:?}}}").to_uppercase(), de(g)?))).collect()
}
/// « {6D809377-…}\Google\… » vers le vrai chemin.
fn vrai_chemin(t: &str, dossiers: &[(String, String)]) -> String {
    match t.find('}').map(|n| t.split_at(n + 1)) {
        Some((id, reste)) if t.starts_with('{') => dossiers.iter().find(|d| d.0.eq_ignore_ascii_case(id)).map_or_else(|| t.to_string(), |d| d.1.clone() + reste),
        _ => t.to_string(),
    }
}

fn valeur(cle: HKEY, nom: PCWSTR) -> Option<Vec<u8>> {
    unsafe {
        let mut n = 0u32;
        RegGetValueW(cle, None, nom, RRF_RT_ANY, None, None, Some(&mut n)).ok().ok()?;
        let mut o = vec![0u8; n as usize];
        RegGetValueW(cle, None, nom, RRF_RT_ANY, None, Some(o.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        o.truncate(n as usize);
        Some(o)
    }
}
fn texte(o: Vec<u8>) -> String {
    let u: Vec<u16> = o.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&u)
}
fn fiches(dossiers: &[(String, String)], images: bool) -> Vec<Fiche> {
    let mut v = vec![];
    unsafe {
        let mut racine = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, OU, None, KEY_READ, &mut racine).is_err() {
            return v;
        }
        // Leurs numéros, huit octets chacun, dans l'ordre où la barre de Windows les range.
        let ordre: Vec<String> = valeur(racine, w!("UIOrderList")).unwrap_or_default().chunks_exact(8).map(|o| u64::from_le_bytes(o.try_into().unwrap()).to_string()).collect();
        for n in 0.. {
            let (mut t, mut l) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(racine, n, Some(PWSTR(t.as_mut_ptr())), &mut l, None, None, None, None).is_err() {
                break;
            }
            let mut c = HKEY::default();
            if RegOpenKeyExW(racine, PCWSTR(t.as_ptr()), None, KEY_READ, &mut c).is_err() {
                continue;
            }
            let chemin = valeur(c, w!("ExecutablePath")).map(texte).unwrap_or_default();
            // Un numéro négatif est rangé sur huit octets : ses quatre premiers suffisent.
            let numero = valeur(c, w!("UID")).filter(|o| o.len() >= 4).map_or(0, |o| u32::from_le_bytes([o[0], o[1], o[2], o[3]]));
            let guid = valeur(c, w!("IconGuid")).map(texte).and_then(|g| CLSIDFromString(&HSTRING::from(g)).ok());
            if !chemin.is_empty() {
                let id = String::from_utf16_lossy(&t[..l as usize]);
                let montree = valeur(c, w!("IsPromoted")).is_some_and(|o| o.first() == Some(&1));
                let rang = ordre.iter().position(|o| *o == id).unwrap_or(usize::MAX);
                v.push(Fiche { montree, rang, id, chemin: vrai_chemin(&chemin, dossiers), numero, guid, texte: valeur(c, w!("InitialTooltip")).map(texte).unwrap_or_default(), image: if images { valeur(c, w!("IconSnapshot")).unwrap_or_default() } else { vec![] } });
            }
            let _ = RegCloseKey(c);
        }
        let _ = RegCloseKey(racine);
    }
    v
}

/// Les fenêtres une par une, chacune demandée à partir de la précédente (0 : la première). Si celle-ci vient de se fermer, Windows refuse de dire la
/// suite : il manquerait toutes les autres, et leurs icônes disparaîtraient un instant. Alors on repart du début.
fn a_la_suite(mut apres: impl FnMut(isize) -> Result<isize>) -> Vec<isize> {
    let (mut v, mut vues, mut f, mut reprises) = (vec![], std::collections::HashSet::new(), 0, 0);
    loop {
        match apres(f) {
            Ok(x) => {
                if vues.insert(x) {
                    v.push(x);
                }
                f = x;
            }
            Err(e) if f != 0 && e.code() == ERROR_INVALID_WINDOW_HANDLE.to_hresult() && reprises < 20 => {
                (f, reprises) = (0, reprises + 1);
            }
            Err(_) => return v,
        }
    }
}
/// Toutes les fenêtres, même cachées, rangées par programme.
fn fenetres_par_programme() -> HashMap<String, Vec<isize>> {
    unsafe extern "system" fn une(f: HWND, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<isize>)).push(f.0 as isize);
        true.into()
    }
    let mut toutes: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(une), LPARAM(&mut toutes as *mut _ as isize));
        // Celles qui ne servent qu'à recevoir des messages ne sont pas dans la liste.
        toutes.extend(a_la_suite(|f| {
            SetLastError(WIN32_ERROR(0)); // « plus aucune » ne l'efface pas
            FindWindowExW(Some(HWND_MESSAGE), Some(HWND(f as _)), None, None).map(|x| x.0 as isize)
        }));
    }
    let mut noms: HashMap<u32, String> = HashMap::new();
    let mut par: HashMap<String, Vec<isize>> = HashMap::new();
    for f in toutes {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(HWND(f as _), Some(&mut pid)) };
        let nom = noms.entry(pid).or_insert_with(|| chemin(pid).unwrap_or_default().to_lowercase());
        if !nom.is_empty() {
            par.entry(nom.clone()).or_default().push(f);
        }
    }
    par
}

/// Appuie sur la vraie icône, dans la barre de Windows, par la voie prévue pour les lecteurs d'écran : la souris ne bouge pas.
/// La barre de Windows n'a pas répondu : un clic gauche ouvre au moins le programme.
fn secours(a: &Avis, c: Clic, e: Error) {
    let nom = a.chemin.rsplit('\\').next().unwrap_or_default().to_lowercase();
    crate::noter(&format!("clic sur l'icône de {nom} refusé par Windows : {e}"));
    #[cfg(not(feature = "scenario"))]
    if c != Clic::Droit && nom != "explorer.exe" {
        crate::fenetres::lancer(&a.chemin);
    }
    #[cfg(feature = "scenario")]
    let _ = c;
}
fn cliquer(r: RECT, c: Clic) -> Result<()> {
    let e = bouton(r)?;
    unsafe {
        match c {
            Clic::Gauche | Clic::Double | Clic::Milieu => e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke(),
            Clic::Droit => e.cast::<IUIAutomationElement3>()?.ShowContextMenu(),
        }
    }
}
/// Le bouton de cette place, seulement s'il appartient bien à la barre de Windows.
fn bouton(r: RECT) -> Result<IUIAutomationElement> {
    unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        // La barre principale, puis celles des autres écrans.
        let mut barre = None;
        for classe in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut f = HWND::default();
            while let Ok(x) = FindWindowExW(None, Some(f), classe, None) {
                let mut p = RECT::default();
                GetWindowRect(x, &mut p)?;
                if r.left >= p.left && r.right <= p.right && r.top >= p.top && r.bottom <= p.bottom {
                    barre = Some(x);
                }
                f = x;
            }
        }
        let barre = barre.ok_or(E_FAIL)?;
        let cond = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
        let tous = a.ElementFromHandle(barre)?.FindAll(TreeScope_Descendants, &cond)?;
        let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        for n in 0..tous.Length()? {
            let e = tous.GetElement(n)?;
            let b = e.CurrentBoundingRectangle()?;
            if (b.left..b.right).contains(&x) && (b.top..b.bottom).contains(&y) {
                return Ok(e);
            }
        }
        Err(E_FAIL.into())
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn chemins_de_windows() {
        let d = dossiers();
        assert_eq!(d.len(), 4, "{d:?}");
        let v = vrai_chemin(r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\explorer.exe", &d);
        assert!(v.to_lowercase().ends_with(r"\windows\explorer.exe"), "{v}");
        assert_eq!(vrai_chemin(r"C:\a.exe", &d), r"C:\a.exe");
        assert_eq!(vrai_chemin(r"{inconnu}\a.exe", &d), r"{inconnu}\a.exe");
    }
    #[test]
    fn icones_deja_dans_la_barre() {
        let g = |n: u128| Some(GUID::from_u128(0x7820ae00_23e3_4229_82c1_e41cb67d5b9c | n << 96));
        let e = r"C:\Windows\explorer.exe";
        assert_eq!([0x73, 0x74, 0x78, 0x75, 0x81].map(|n| double(g(n), e, 0)), [Some(Genre::Son), Some(Genre::Reseau), Some(Genre::Cles), None, None]);
        assert_eq!(double(None, r"C:\Windows\System32\RUNDLL32.exe", 1124), Some(Genre::Cles));
        assert_eq!((double(None, e, 0), double(None, r"C:\Son.exe", 1), double(Some(GUID::from_u128(0x73 << 96)), e, 0)), (None, None, None));
    }
    /// Lecture seule de la vraie barre : les icônes trouvées ont une place et une image.
    #[test]
    fn vraies_icones() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let t = std::time::Instant::now();
        let mut l = Lecteur::default();
        let l_avant = l.lire();
        let premier = t.elapsed();
        let t = std::time::Instant::now();
        let encore = l.lire();
        println!("{} icônes, {premier:?} puis {:?}", l_avant.len(), t.elapsed());
        for a in &l_avant {
            println!("{} {:?} « {} » image {:?}", a.chemin.rsplit('\\').next().unwrap(), a.place, a.texte, a.image.as_ref().map(|i| i.0));
        }
        // Un programme peut s'ouvrir ou se fermer pendant l'essai. Ce qui est là avant et après l'était au milieu, dans le même ordre.
        let apres = Lecteur::default().lire();
        let dans = |v: &[Avis], id: &str| v.iter().any(|a| a.id == id);
        let ids = |v: &[Avis]| v.iter().map(|a| a.id.clone()).filter(|id| dans(&l_avant, id) && dans(&apres, id)).collect::<Vec<_>>();
        assert_eq!(ids(&l_avant), ids(&encore));
    }
    #[test]
    fn une_fenetre_fermee_ne_cache_pas_les_autres() {
        // Trois fenêtres ; la deuxième se ferme juste après avoir été vue.
        let (mut la, mut appels) = (vec![1, 2, 3], 0);
        let v = a_la_suite(|f| {
            appels += 1;
            let n = if f == 0 { 0 } else { la.iter().position(|x| *x == f).ok_or(Error::from_hresult(ERROR_INVALID_WINDOW_HANDLE.to_hresult()))? + 1 };
            let x = la.get(n).copied().ok_or(Error::empty());
            if x == Ok(2) {
                la.remove(1);
            }
            x
        });
        assert_eq!((v, appels), (vec![1, 2, 3], 6));
        // C'est bien ce que Windows répond.
        unsafe {
            let f = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
            DestroyWindow(f).unwrap();
            assert_eq!(FindWindowExW(Some(HWND_MESSAGE), Some(f), None, None).unwrap_err().code(), ERROR_INVALID_WINDOW_HANDLE.to_hresult());
        }
    }
    /// Lecture seule : le bouton existe et sait être appuyé. Rien n'est appuyé.
    #[test]
    #[ignore = "demande la vraie barre des tâches"]
    fn vrai_bouton() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        for a in Lecteur::default().lire() {
            let e = bouton(a.place);
            println!("{} : {:?}", a.chemin, e.map(|e| unsafe { (e.CurrentName().unwrap_or_default().to_string(), e.CurrentClassName().unwrap_or_default().to_string(), e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).is_ok()) }));
        }
    }
}
