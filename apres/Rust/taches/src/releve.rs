//! Tout ce qui se mesure, lu à part de la fenêtre. Un seul appel à Windows donne la liste des programmes, leur processeur, leur mémoire et leurs fichiers.
//! La carte graphique et les disques ont leur propre fil : si un pilote se bloque, la liste continue.
use crate::perf::{self, Perf};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Wdk::System::SystemInformation::*;
use windows::Wdk::System::Threading::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Security::*;
use windows::Win32::Storage::Packaging::Appx::GetPackageFullName;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Un programme, et pas celui qui reprendrait son numéro après lui.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cle {
    pub pid: u32,
    pub cree: i64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Fenetre {
    pub f: isize,
    pub titre: String,
    pub figee: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Proc {
    pub cle: Cle,
    pub pere: u32,
    pub nom: Arc<str>,
    pub session: u32,
    pub fils: u32,
    pub suspendu: bool,
    /// De 0 à 100, tous les cœurs ensemble.
    pub cpu: f32,
    /// Ce qu'il occupe à lui seul, en octets : le nombre du Gestionnaire de Windows.
    pub memoire: u64,
    /// Lu et écrit dans des fichiers, en octets par seconde.
    pub disque: f64,
    /// `None` : Windows ne le dit pas sans droits.
    pub reseau: Option<f64>,
    pub gpu: f32,
    pub chemin: Option<Arc<PathBuf>>,
    pub paquet: Option<Arc<str>>,
    /// Windows s'arrête avec lui.
    pub vital: bool,
    pub ligne: Option<Arc<str>>,
    /// Le compte, tel que Windows le range.
    pub sid: Option<Arc<Vec<u8>>>,
    /// Les services qu'il fait tourner.
    pub services: Arc<Vec<String>>,
    pub fenetres: Vec<Fenetre>,
}
impl Proc {
    pub fn fige(&self) -> bool {
        self.fenetres.iter().any(|f| f.figee)
    }
}
#[derive(Clone, Debug, Default)]
pub struct Releve {
    pub procs: Vec<Proc>,
    pub perf: Perf,
    /// Le tout premier n'a pas encore de vitesses.
    pub premier: bool,
}

/// Une ligne de la réponse de Windows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Brut {
    cle: Cle,
    pere: u32,
    nom: String,
    session: u32,
    fils: u32,
    prises: u32,
    suspendu: bool,
    memoire: u64,
    temps: i64,
    fichiers: u64,
}
fn lire4(o: &[u8], a: usize) -> Option<u32> {
    o.get(a..a + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
}
fn lire8(o: &[u8], a: usize) -> Option<u64> {
    o.get(a..a + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
}
/// La place où Windows écrit, gardée d'une fois à l'autre.
#[derive(Default)]
struct Tampon(Vec<u64>);
impl Tampon {
    fn demander(&mut self, quoi: SYSTEM_INFORMATION_CLASS) -> Option<&[u8]> {
        if self.0.is_empty() {
            self.0 = vec![0; 64 << 10];
        }
        let mut n = 0;
        for _ in 0..8 {
            let r = unsafe { NtQuerySystemInformation(quoi, self.0.as_mut_ptr() as _, self.0.len() as u32 * 8, &mut n) };
            if r == STATUS_SUCCESS {
                return Some(unsafe { std::slice::from_raw_parts(self.0.as_ptr() as *const u8, (n as usize).min(self.0.len() * 8)) });
            }
            if r != STATUS_INFO_LENGTH_MISMATCH && r != STATUS_BUFFER_TOO_SMALL && r != STATUS_BUFFER_OVERFLOW {
                return None;
            }
            self.0 = vec![0; (n as usize).max(self.0.len() * 8) / 8 + (16 << 10)];
        }
        None
    }
}
/// `base` : l'adresse de la réponse. Les noms y sont donnés par leur adresse.
fn decouper(o: &[u8], base: usize) -> Vec<Brut> {
    let (mut v, mut a) = (vec![], 0);
    while let Some(suite) = lire4(o, a) {
        let un = || -> Option<Brut> {
            let l = lire4(o, a + 0x38)? as usize & 0xffff;
            let ou = (lire8(o, a + 0x40)? as usize).checked_sub(base);
            let nom = ou.and_then(|p| o.get(p..p + l)).map(|b| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())).unwrap_or_default();
            let fils = lire4(o, a + 4)?;
            // Tous ses fils attendent d'être réveillés par Windows : une application du Store mise de côté.
            let dort = |i: usize| lire4(o, a + 0x100 + i * 0x50 + 0x44) == Some(5) && lire4(o, a + 0x100 + i * 0x50 + 0x48) == Some(5);
            Some(Brut {
                cle: Cle { pid: lire8(o, a + 0x50)? as u32, cree: lire8(o, a + 0x20)? as i64 },
                pere: lire8(o, a + 0x58)? as u32,
                nom,
                session: lire4(o, a + 0x64)?,
                fils,
                prises: lire4(o, a + 0x60)?,
                suspendu: fils > 0 && (0..fils as usize).all(dort),
                memoire: lire8(o, a + 8)?,
                temps: (lire8(o, a + 0x28)? + lire8(o, a + 0x30)?) as i64,
                fichiers: lire8(o, a + 0xe8)?.wrapping_add(lire8(o, a + 0xf0)?),
            })
        };
        v.extend(un());
        if suite == 0 {
            break;
        }
        a += suite as usize;
    }
    v
}

/// Refermé quand on n'en a plus besoin. Tant qu'il est ouvert, Windows ne redonne pas son numéro à un autre.
struct Prise(HANDLE);
unsafe impl Send for Prise {}
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Ce qui ne change pas tant qu'un programme est ouvert, et ses compteurs du tour d'avant.
struct Connu {
    prise: Option<Prise>,
    nom: Arc<str>,
    chemin: Option<Arc<PathBuf>>,
    paquet: Option<Arc<str>>,
    vital: bool,
    ligne: Option<Arc<str>>,
    sid: Option<Arc<Vec<u8>>>,
    en_detail: bool,
    temps: i64,
    fichiers: u64,
    reseau: Option<u64>,
}
impl Connu {
    fn nouveau(b: &Brut) -> Connu {
        let prise = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, b.cle.pid) }.ok().map(Prise);
        let h = prise.as_ref().map(|p| p.0);
        let chemin = h.and_then(chemin_de).or_else(|| chemin_sans_ouvrir(b.cle.pid));
        let vital = crate::vital::est_vital(b.cle.pid, &b.nom, chemin.as_deref()) || h.is_some_and(crate::vital::marque);
        let nom = if b.cle.pid == 0 { "Idle".into() } else if b.nom.is_empty() { "System".into() } else { b.nom.as_str().into() };
        Connu { paquet: h.and_then(paquet_de), prise, nom, chemin: chemin.map(Arc::new), vital, ligne: None, sid: None, en_detail: false, temps: b.temps, fichiers: b.fichiers, reseau: None }
    }
    fn detailler(&mut self) {
        if !std::mem::replace(&mut self.en_detail, true) {
            if let Some(p) = &self.prise {
                self.ligne = ligne_de(p.0).map(Into::into);
                self.sid = sid_de(p.0).map(Arc::new);
            }
        }
    }
}
pub fn chemin_de(h: HANDLE) -> Option<PathBuf> {
    let mut o = vec![0u16; 1024];
    loop {
        let mut n = o.len() as u32;
        match unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(o.as_mut_ptr()), &mut n) } {
            Ok(()) => return Some(String::from_utf16_lossy(&o[..n as usize]).into()).filter(|p: &PathBuf| !p.as_os_str().is_empty()),
            Err(e) if e.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() && o.len() < 40_000 => o = vec![0; o.len() * 4],
            Err(_) => return None,
        }
    }
}
/// Même quand Windows ne laisse pas ouvrir ce programme. Son disque arrive sous son nom interne : « \Device\HarddiskVolume3 ».
fn chemin_sans_ouvrir(pid: u32) -> Option<PathBuf> {
    #[repr(C)]
    struct Demande {
        pid: usize,
        nom: UNICODE_STRING,
    }
    let mut o = vec![0u16; 1024];
    let mut d = Demande { pid: pid as usize, nom: UNICODE_STRING { Length: 0, MaximumLength: 2048, Buffer: PWSTR(o.as_mut_ptr()) } };
    // SystemProcessIdInformation.
    let r = unsafe { NtQuerySystemInformation(SYSTEM_INFORMATION_CLASS(88), &mut d as *mut _ as _, size_of::<Demande>() as u32, std::ptr::null_mut()) };
    if r != STATUS_SUCCESS || d.nom.Length == 0 {
        return None;
    }
    let s = String::from_utf16_lossy(&o[..d.nom.Length as usize / 2]);
    for l in b'A'..=b'Z' {
        let mut v = [0u16; 300];
        let nom: Vec<u16> = format!("{}:", l as char).encode_utf16().chain([0]).collect();
        let n = unsafe { windows::Win32::Storage::FileSystem::QueryDosDeviceW(PCWSTR(nom.as_ptr()), Some(&mut v)) };
        if n > 0 {
            let racine = String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(0)]);
            if let Some(reste) = s.strip_prefix(&racine).filter(|r| r.starts_with('\\')) {
                return Some(format!("{}:{reste}", l as char).into());
            }
        }
    }
    None
}
fn paquet_de(h: HANDLE) -> Option<Arc<str>> {
    let mut o = [0u16; 256];
    let mut n = o.len() as u32;
    let r = unsafe { GetPackageFullName(h, &mut n, Some(PWSTR(o.as_mut_ptr()))) };
    (r == ERROR_SUCCESS && n > 1).then(|| String::from_utf16_lossy(&o[..n as usize - 1]).into())
}
fn ligne_de(h: HANDLE) -> Option<String> {
    let mut o = vec![0u64; 512];
    for _ in 0..3 {
        let mut n = 0;
        // ProcessCommandLineInformation.
        let r = unsafe { NtQueryInformationProcess(h, PROCESSINFOCLASS(60), o.as_mut_ptr() as _, o.len() as u32 * 8, &mut n) };
        if r == STATUS_INFO_LENGTH_MISMATCH && n < 1 << 20 {
            o = vec![0; n as usize / 8 + 2];
            continue;
        }
        if r != STATUS_SUCCESS {
            return None;
        }
        let u = unsafe { &*(o.as_ptr() as *const UNICODE_STRING) };
        return (!u.Buffer.is_null()).then(|| String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(u.Buffer.0, u.Length as usize / 2) }));
    }
    None
}
fn sid_de(h: HANDLE) -> Option<Vec<u8>> {
    unsafe {
        let mut j = HANDLE::default();
        OpenProcessToken(h, TOKEN_QUERY, &mut j).ok()?;
        let j = Prise(j);
        let (mut o, mut n) = (vec![0u64; 32], 0);
        GetTokenInformation(j.0, TokenUser, Some(o.as_mut_ptr() as _), 256, &mut n).ok()?;
        let s = (*(o.as_ptr() as *const TOKEN_USER)).User.Sid;
        Some(std::slice::from_raw_parts(s.0 as *const u8, GetLengthSid(s) as usize).to_vec())
    }
}
/// Reçu et envoyé depuis son ouverture. Windows 11 24H2 et la suite le disent sans droits ; avant, personne.
fn reseau_de(h: HANDLE) -> Option<u64> {
    let mut o = [0u64; 2];
    // ProcessNetworkIoCounters.
    let r = unsafe { NtQueryInformationProcess(h, PROCESSINFOCLASS(114), o.as_mut_ptr() as _, 16, std::ptr::null_mut()) };
    (r == STATUS_SUCCESS).then(|| o[0].wrapping_add(o[1]))
}

/// Les fenêtres que la personne voit comme des applications, rangées par programme.
fn fenetres() -> HashMap<u32, Vec<Fenetre>> {
    unsafe extern "system" fn une(f: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let v = &mut *(l.0 as *mut HashMap<u32, Vec<Fenetre>>);
            let style = GetWindowLongPtrW(f, GWL_EXSTYLE) as u32;
            if !IsWindowVisible(f).as_bool() || style & WS_EX_TOOLWINDOW.0 != 0 || (GetWindow(f, GW_OWNER).is_ok_and(|o| !o.is_invalid()) && style & WS_EX_APPWINDOW.0 == 0) {
                return TRUE;
            }
            let mut classe = [0u16; 64];
            let n = GetClassNameW(f, &mut classe).max(0) as usize;
            let classe = String::from_utf16_lossy(&classe[..n]);
            let mut cachee = 0u32;
            let _ = DwmGetWindowAttribute(f, DWMWA_CLOAKED, &mut cachee as *mut _ as _, 4);
            // Sur un autre bureau, une fenêtre est cachée par l'interface (2) : c'est toujours une application ouverte. Celles du Store restent ainsi après leur fermeture.
            let store = classe == "ApplicationFrameWindow";
            if cachee != 0 && (store || cachee != 2) || matches!(classe.as_str(), "Progman" | "Windows.UI.Core.CoreWindow") {
                return TRUE;
            }
            let mut t = [0u16; 200];
            let n = GetWindowTextW(f, &mut t).max(0) as usize;
            if n == 0 {
                return TRUE;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(f, Some(&mut pid));
            // Le cadre d'une application du Store est à Windows ; elle est dedans.
            if store {
                if let Ok(dedans) = FindWindowExW(Some(f), None, w!("Windows.UI.Core.CoreWindow"), None) {
                    GetWindowThreadProcessId(dedans, Some(&mut pid));
                }
            }
            v.entry(pid).or_default().push(Fenetre { f: f.0 as isize, titre: String::from_utf16_lossy(&t[..n]), figee: IsHungAppWindow(f).as_bool() });
            TRUE
        }
    }
    let mut v = HashMap::new();
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&mut v as *mut _ as isize)) };
    v
}

/// Ce que la fenêtre demande au fil des mesures.
#[derive(Default)]
pub struct Consignes {
    pub pause: AtomicBool,
    /// Entre deux relevés, en millisecondes.
    pub rythme: AtomicU32,
    /// La page Détails est ouverte, ou l'a été : les comptes et les lignes de commande se lisent aussi.
    pub details: AtomicBool,
    pub fin: AtomicBool,
    /// Quelque chose a changé, ou un relevé est voulu tout de suite.
    pub cloche: (Mutex<bool>, Condvar),
}
impl Consignes {
    pub fn sonner(&self) {
        *self.cloche.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.cloche.1.notify_all();
    }
    /// Jusqu'à ce moment. En pause : sans aucun réveil, jusqu'à ce que la cloche dise qu'elle est finie. La cloche ne presse pas, la fin si.
    pub fn dormir(&self, jusqu: Instant) {
        let mut g = self.cloche.0.lock().unwrap_or_else(|e| e.into_inner());
        while !self.fin.load(Ordering::Relaxed) {
            let reste = jusqu.saturating_duration_since(Instant::now());
            if self.pause.load(Ordering::Relaxed) {
                g = self.cloche.1.wait(g).unwrap_or_else(|e| e.into_inner());
            } else if reste.is_zero() {
                break;
            } else {
                g = self.cloche.1.wait_timeout(g, reste).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
    }
    /// Jusqu'à ce moment, ou jusqu'à la cloche. En pause : jusqu'à la cloche seulement.
    fn attendre(&self, jusqu: Instant) {
        let mut g = self.cloche.0.lock().unwrap_or_else(|e| e.into_inner());
        while !*g && !self.fin.load(Ordering::Relaxed) {
            let reste = jusqu.saturating_duration_since(Instant::now());
            if self.pause.load(Ordering::Relaxed) {
                g = self.cloche.1.wait(g).unwrap_or_else(|e| e.into_inner());
            } else if reste.is_zero() {
                break;
            } else {
                g = self.cloche.1.wait_timeout(g, reste).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
        *g = false;
    }
}

pub struct Releveur {
    tampon: Tampon,
    connus: HashMap<Cle, Connu>,
    quand: Option<Instant>,
    coeurs: f32,
    services: HashMap<u32, Arc<Vec<String>>>,
    services_lus: Option<Instant>,
    cpu: perf::Processeur,
    lent: Arc<Mutex<perf::Lent>>,
}
impl Releveur {
    pub fn nouveau(lent: Arc<Mutex<perf::Lent>>) -> Releveur {
        let coeurs = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1) as f32;
        Releveur { tampon: Tampon::default(), connus: HashMap::new(), quand: None, coeurs, services: HashMap::new(), services_lus: None, cpu: Default::default(), lent }
    }
    pub fn lire(&mut self, details: bool) -> Option<Releve> {
        let bruts = {
            let o = self.tampon.demander(SYSTEM_INFORMATION_CLASS(5))?;
            decouper(o, o.as_ptr() as usize)
        };
        let maintenant = Instant::now();
        let passe = self.quand.replace(maintenant).map(|q| maintenant.duration_since(q).as_secs_f64()).filter(|s| *s > 0.02);
        self.lire_services(&bruts, maintenant);
        let mut fen = fenetres();
        let gpu = self.lent.lock().map(|l| l.gpu.clone()).unwrap_or_default();
        let vide: Arc<Vec<String>> = Arc::default();
        let mut procs = Vec::with_capacity(bruts.len());
        for b in &bruts {
            if b.cle.pid == 0 {
                continue;
            }
            let (neuf, c) = match self.connus.entry(b.cle) {
                std::collections::hash_map::Entry::Occupied(e) => (false, e.into_mut()),
                std::collections::hash_map::Entry::Vacant(e) => (true, e.insert(Connu::nouveau(b))),
            };
            if details {
                c.detailler();
            }
            let reseau = c.prise.as_ref().and_then(|p| reseau_de(p.0));
            let v = passe.filter(|_| !neuf);
            let par = |d: f64| v.map_or(0.0, |p| d / p);
            procs.push(Proc {
                cle: b.cle, pere: b.pere, nom: c.nom.clone(), session: b.session, fils: b.fils, suspendu: b.suspendu,
                cpu: (par((b.temps - c.temps).max(0) as f64 / 1e7) as f32 / self.coeurs * 100.0).clamp(0.0, 100.0),
                memoire: b.memoire,
                disque: par(b.fichiers.saturating_sub(c.fichiers) as f64),
                reseau: reseau.map(|r| par(c.reseau.map_or(0, |a| r.saturating_sub(a)) as f64)),
                gpu: gpu.get(&b.cle.pid).copied().unwrap_or(0.0),
                chemin: c.chemin.clone(), paquet: c.paquet.clone(), vital: c.vital, ligne: c.ligne.clone(), sid: c.sid.clone(),
                services: self.services.get(&b.cle.pid).unwrap_or(&vide).clone(),
                fenetres: fen.remove(&b.cle.pid).unwrap_or_default(),
            });
            (c.temps, c.fichiers, c.reseau) = (b.temps, b.fichiers, reseau);
        }
        if self.connus.len() > procs.len() {
            let la: std::collections::HashSet<Cle> = procs.iter().map(|p| p.cle).collect();
            self.connus.retain(|c, _| la.contains(c));
        }
        let (fils, prises) = bruts.iter().fold((0, 0), |s, b| (s.0 + b.fils, s.1 + b.prises));
        let perf = Perf { nombre: procs.len() as u32, fils, prises, ..self.cpu.lire(&self.lent) };
        Some(Releve { procs, perf, premier: passe.is_none() })
    }
    /// Un « svchost.exe » ne dit rien ; les services qu'il porte, si. Relus quand il en arrive un, et de temps en temps.
    fn lire_services(&mut self, b: &[Brut], ici: Instant) {
        let neuf = b.iter().any(|x| x.nom.eq_ignore_ascii_case("svchost.exe") && !self.connus.contains_key(&x.cle));
        if neuf || self.services_lus.is_none_or(|q| ici.duration_since(q) > Duration::from_secs(15)) {
            self.services_lus = Some(ici);
            let mut v: HashMap<u32, Vec<String>> = HashMap::new();
            for s in crate::services::en_marche() {
                v.entry(s.0).or_default().push(s.1);
            }
            self.services = v.into_iter().map(|(p, s)| (p, Arc::new(s))).collect();
        }
    }
}
/// Le fil des mesures. `dire` reçoit chaque relevé.
pub fn suivre(c: Arc<Consignes>, dire: impl Fn(Releve) + Send + 'static) {
    let lent: Arc<Mutex<perf::Lent>> = Default::default();
    let (c2, l2) = (c.clone(), lent.clone());
    std::thread::spawn(move || perf::suivre(&c2, &l2));
    std::thread::spawn(move || {
        // La liste passe avant tout, même quand un jeu prend tous les cœurs.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        }
        let mut r = Releveur::nouveau(lent);
        let mut tour = 0u32;
        while !c.fin.load(Ordering::Relaxed) {
            let debut = Instant::now();
            if let Some(x) = r.lire(c.details.load(Ordering::Relaxed)) {
                dire(x);
            }
            // Les premières vitesses arrivent vite, puis au rythme choisi.
            let attente = if tour == 0 { 350 } else { c.rythme.load(Ordering::Relaxed).max(250) };
            tour += 1;
            c.attendre(debut + Duration::from_millis(attente as u64));
        }
    });
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Lecture seule : ce programme d'essai se trouve lui-même, avec de vrais nombres.
    #[test]
    fn se_trouve_lui_meme() {
        let mut r = Releveur::nouveau(Default::default());
        let c = Instant::now();
        let a = r.lire(true).unwrap();
        println!("premier relevé : {:?}, {} programmes", c.elapsed(), a.procs.len());
        assert!(a.premier && a.procs.len() > 10);
        let moi = std::process::id();
        let t = Instant::now();
        let mut x = 1u64;
        while t.elapsed() < Duration::from_millis(400) {
            x = x.wrapping_mul(31).wrapping_add(7);
        }
        std::hint::black_box(x);
        let c = Instant::now();
        let b = r.lire(true).unwrap();
        println!("relevé suivant : {:?}", c.elapsed());
        let p = b.procs.iter().find(|p| p.cle.pid == moi).unwrap();
        assert!(!b.premier && p.cpu > 30.0 / r.coeurs && p.memoire > 200_000 && !p.vital && p.fils > 1, "{p:?}");
        assert!(p.chemin.as_ref().is_some_and(|c| std::env::current_exe().unwrap().to_string_lossy().eq_ignore_ascii_case(&c.to_string_lossy())));
        assert!(p.ligne.as_ref().is_some_and(|l| l.contains(p.nom.trim_end_matches(".exe"))) && p.sid.is_some());
        let systeme = b.procs.iter().find(|p| p.cle.pid == 4).unwrap();
        assert!(systeme.vital && &*systeme.nom == "System");
        for n in ["csrss.exe", "wininit.exe", "services.exe", "lsass.exe", "winlogon.exe", "smss.exe"] {
            assert!(b.procs.iter().filter(|p| p.nom.eq_ignore_ascii_case(n)).all(|p| p.vital), "{n}");
        }
        assert!(b.procs.iter().any(|p| !p.services.is_empty()), "les services de svchost");
        let total: f32 = b.procs.iter().map(|p| p.cpu).sum();
        assert!(total <= 130.0, "{total}");
        println!("mesurés au réseau : {}", b.procs.iter().filter(|p| p.reseau.is_some()).count());
    }
    #[test]
    fn en_pause_il_dort() {
        use std::sync::atomic::Ordering::Relaxed;
        let c = Arc::new(Consignes::default());
        c.pause.store(true, Relaxed);
        let (dire, fini) = std::sync::mpsc::channel();
        let c2 = c.clone();
        std::thread::spawn(move || {
            // L'heure est déjà passée : seule la pause le retient.
            c2.dormir(Instant::now());
            dire.send(()).unwrap();
        });
        assert!(fini.recv_timeout(Duration::from_millis(300)).is_err());
        // Une autre cloche pendant la pause ne le fait pas travailler.
        c.sonner();
        assert!(fini.recv_timeout(Duration::from_millis(100)).is_err());
        c.pause.store(false, Relaxed);
        c.sonner();
        assert!(fini.recv_timeout(Duration::from_secs(5)).is_ok());
    }
    #[test]
    fn reponse_abimee() {
        assert!(decouper(&[], 0).is_empty());
        assert!(decouper(&[1, 0, 0, 0, 9, 9], 0).len() <= 1);
        assert!(decouper(&[0u8; 300], 0).len() == 1);
    }
}
