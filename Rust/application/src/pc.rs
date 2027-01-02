//! Ce que les onglets demandent à Windows : registre, services, tâches planifiées, commandes, WMI, Internet.
//! Tout ce qui écrit passe par `effet` : pendant les essais rien n'est fait, c'est seulement noté, puis relu comme si c'était fait.
use crate::donnees::{effet, Value, A_BLANC};
use crate::langue::t;
use serde_json::{json, Map};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Services::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::*;
use windows::Win32::System::Wmi::*;

pub type Rendu<T> = std::result::Result<T, String>;
pub fn a_blanc() -> bool {
    A_BLANC.load(Ordering::Relaxed)
}
fn dire(e: Error) -> String {
    let m = e.message();
    if m.trim().is_empty() { format!("0x{:08X}", e.code().0) } else { m.trim().trim_end_matches('.').to_string() }
}
/// COM, pour le fil d'exécution en cours.
pub fn com() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}
pub fn u16z(u: &[u16]) -> String {
    String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())])
}
unsafe fn de_pwstr(p: PWSTR) -> String {
    if p.is_null() { String::new() } else { unsafe { p.to_string() }.unwrap_or_default() }
}

// -------------------------------------------------------------- Registre ------

/// Une valeur du registre, avec son genre.
#[derive(Clone, Debug, PartialEq)]
pub enum Reg {
    Mot(u32),
    Grand(u64),
    Texte(String),
    /// Avec des « %variables% ».
    Etendu(String),
    Liste(Vec<String>),
    Octets(Vec<u8>),
}
impl Reg {
    pub fn nombre(&self) -> Option<i64> {
        match self {
            Reg::Mot(n) => Some(*n as i64),
            Reg::Grand(n) => Some(*n as i64),
            Reg::Texte(s) | Reg::Etendu(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
    pub fn texte(&self) -> String {
        match self {
            Reg::Mot(n) => n.to_string(),
            Reg::Grand(n) => n.to_string(),
            Reg::Texte(s) | Reg::Etendu(s) => s.clone(),
            Reg::Liste(v) => v.join(" "),
            Reg::Octets(o) => o.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "),
        }
    }
    /// Son nom chez PowerShell (`RegistryValueKind`), comme dans suivi.json.
    pub fn genre(&self) -> &'static str {
        match self {
            Reg::Mot(_) => "DWord",
            Reg::Grand(_) => "QWord",
            Reg::Texte(_) => "String",
            Reg::Etendu(_) => "ExpandString",
            Reg::Liste(_) => "MultiString",
            Reg::Octets(_) => "Binary",
        }
    }
    pub fn json(&self) -> Value {
        match self {
            // Un DWord au-delà de 2^31 est négatif pour PowerShell : comme lui.
            Reg::Mot(n) => json!(*n as i32),
            Reg::Grand(n) => json!(*n as i64),
            Reg::Texte(s) | Reg::Etendu(s) => json!(s),
            Reg::Liste(v) => json!(v),
            Reg::Octets(o) => json!(o),
        }
    }
    /// L'inverse. `genre` vide : un nombre fait un DWord, le reste un texte.
    pub fn de(genre: &str, v: &Value) -> Reg {
        let n = || v.as_i64().or_else(|| v.as_u64().map(|x| x as i64)).or_else(|| crate::donnees::mot(v).trim().parse().ok()).unwrap_or(0);
        let s = || crate::donnees::mot(v);
        match genre {
            "DWord" => Reg::Mot(n() as u32),
            "QWord" => Reg::Grand(n() as u64),
            "ExpandString" => Reg::Etendu(s()),
            "MultiString" => Reg::Liste(crate::donnees::liste(v).into_iter().map(crate::donnees::mot).collect()),
            "Binary" => Reg::Octets(crate::donnees::liste(v).into_iter().filter_map(|x| x.as_u64()).map(|x| x as u8).collect()),
            "" if v.is_number() || v.is_boolean() => Reg::Mot(if v.is_boolean() { v.as_bool().unwrap_or(false) as u32 } else { n() as u32 }),
            "" if v.is_array() => Reg::Octets(crate::donnees::liste(v).into_iter().filter_map(|x| x.as_u64()).map(|x| x as u8).collect()),
            _ => Reg::Texte(s()),
        }
    }
}
/// Comme -eq de PowerShell : 1 vaut « 1 », les majuscules ne comptent pas.
pub fn egal(a: &Reg, b: &Value) -> bool {
    match b {
        Value::Number(_) => a.nombre().is_some_and(|x| b.as_i64().is_some_and(|y| x == y || x as i32 as i64 == y)),
        Value::Bool(o) => a.nombre() == Some(*o as i64),
        Value::Null => false,
        _ => a.texte().to_lowercase() == crate::donnees::mot(b).to_lowercase(),
    }
}

/// Le compte de la personne qui demande, quand l'autorisation passe par un autre : HKCU doit rester le sien.
pub static COMPTE: RwLock<String> = RwLock::new(String::new());
/// Ce qui aurait été écrit pendant un essai. `None` : enlevé.
static ECRITS: Mutex<Option<HashMap<String, Option<Reg>>>> = Mutex::new(None);
fn cle_essai(chemin: &str, nom: &str) -> String {
    format!("{}|{}", chemin.trim_end_matches('\\'), nom).to_lowercase()
}
fn retenir(chemin: &str, nom: &str, v: Option<Reg>) {
    ECRITS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(cle_essai(chemin, nom), v);
}
fn retenu(chemin: &str, nom: &str) -> Option<Option<Reg>> {
    ECRITS.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&cle_essai(chemin, nom)).cloned()
}

/// « HKCU:\Software\… », « HKLM:\… », « HKCR:\… » ou « HKU:\… ».
fn racine(chemin: &str) -> Option<(HKEY, String)> {
    let (r, reste) = chemin.split_once(":\\").or_else(|| chemin.split_once('\\'))?;
    let reste = reste.trim_end_matches('\\').to_string();
    Some(match r.to_uppercase().as_str() {
        "HKLM" | "HKEY_LOCAL_MACHINE" => (HKEY_LOCAL_MACHINE, reste),
        "HKCU" | "HKEY_CURRENT_USER" => {
            let c = COMPTE.read().unwrap_or_else(|e| e.into_inner());
            if c.is_empty() { (HKEY_CURRENT_USER, reste) } else { (HKEY_USERS, format!("{c}\\{reste}")) }
        }
        "HKU" | "HKEY_USERS" => (HKEY_USERS, reste),
        "HKCR" | "HKEY_CLASSES_ROOT" => (HKEY_CLASSES_ROOT, reste),
        _ => return None,
    })
}
struct Cle(HKEY);
impl Drop for Cle {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
fn ouvrir_cle(chemin: &str) -> Option<Cle> {
    let (r, s) = racine(chemin)?;
    let mut k = HKEY::default();
    (unsafe { RegOpenKeyExW(r, &HSTRING::from(s), None, KEY_READ, &mut k) } == ERROR_SUCCESS).then_some(Cle(k))
}
fn decoder_reg(genre: REG_VALUE_TYPE, o: Vec<u8>) -> Reg {
    let u: Vec<u16> = o.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    match genre {
        REG_DWORD if o.len() >= 4 => Reg::Mot(u32::from_le_bytes([o[0], o[1], o[2], o[3]])),
        REG_QWORD if o.len() >= 8 => Reg::Grand(u64::from_le_bytes(o[..8].try_into().unwrap_or_default())),
        REG_SZ => Reg::Texte(u16z(&u)),
        REG_EXPAND_SZ => Reg::Etendu(u16z(&u)),
        REG_MULTI_SZ => Reg::Liste(String::from_utf16_lossy(&u).split('\0').filter(|s| !s.is_empty()).map(String::from).collect()),
        _ => Reg::Octets(o),
    }
}
/// La valeur telle qu'elle est écrite ; `nom` vide : celle « par défaut ».
pub fn lire(chemin: &str, nom: &str) -> Option<Reg> {
    if let Some(r) = retenu(chemin, nom) {
        return r;
    }
    let k = ouvrir_cle(chemin)?;
    let nom = HSTRING::from(nom);
    let (mut g, mut n) = (REG_VALUE_TYPE::default(), 0u32);
    unsafe {
        if RegQueryValueExW(k.0, &nom, None, Some(&mut g), None, Some(&mut n)) != ERROR_SUCCESS {
            return None;
        }
        let mut v = vec![0u8; n as usize + 4];
        n = v.len() as u32;
        if RegQueryValueExW(k.0, &nom, None, Some(&mut g), Some(v.as_mut_ptr()), Some(&mut n)) != ERROR_SUCCESS {
            return None;
        }
        v.truncate(n as usize);
        Some(decoder_reg(g, v))
    }
}
pub fn lire_texte(chemin: &str, nom: &str) -> String {
    lire(chemin, nom).map(|r| r.texte()).unwrap_or_default()
}
pub fn lire_nombre(chemin: &str, nom: &str) -> Option<i64> {
    lire(chemin, nom).and_then(|r| r.nombre())
}
pub fn existe(chemin: &str) -> bool {
    ouvrir_cle(chemin).is_some()
}
/// Quand elle a changé pour la dernière fois, à l'heure de Windows ; zéro sans elle.
pub fn cle_changee(chemin: &str) -> u64 {
    let Some(k) = ouvrir_cle(chemin) else { return 0 };
    let mut h = windows::Win32::Foundation::FILETIME::default();
    let r = unsafe { RegQueryInfoKeyW(k.0, None, None, None, None, None, None, None, None, None, None, Some(&mut h)) };
    if r == ERROR_SUCCESS { (h.dwHighDateTime as u64) << 32 | h.dwLowDateTime as u64 } else { 0 }
}
/// Les noms des valeurs d'une clé.
pub fn noms(chemin: &str) -> Vec<String> {
    let mut v = vec![];
    let Some(k) = ouvrir_cle(chemin) else { return v };
    for i in 0.. {
        let mut nom = vec![0u16; 16384];
        let mut n = nom.len() as u32;
        if unsafe { RegEnumValueW(k.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        v.push(String::from_utf16_lossy(&nom[..n as usize]));
    }
    v
}
/// Les noms des clés qu'elle contient.
pub fn cles(chemin: &str) -> Vec<String> {
    let mut v = vec![];
    let Some(k) = ouvrir_cle(chemin) else { return v };
    for i in 0.. {
        let mut nom = [0u16; 256];
        let mut n = 256;
        if unsafe { RegEnumKeyExW(k.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        v.push(u16z(&nom));
    }
    v
}
/// Crée la clé si elle manque.
pub fn ecrire(chemin: &str, nom: &str, v: &Reg) -> Rendu<()> {
    if a_blanc() {
        retenir(chemin, nom, Some(v.clone()));
    }
    effet(&format!("registre {chemin} {nom} = {} ({})", v.texte(), v.genre()), || -> Result<()> {
        let (r, s) = racine(chemin).ok_or_else(|| Error::from(E_INVALIDARG))?;
        let z = |s: &str| s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let (g, o) = match v {
            Reg::Mot(n) => (REG_DWORD, n.to_le_bytes().to_vec()),
            Reg::Grand(n) => (REG_QWORD, n.to_le_bytes().to_vec()),
            Reg::Texte(s) => (REG_SZ, z(s)),
            Reg::Etendu(s) => (REG_EXPAND_SZ, z(s)),
            Reg::Liste(l) => (REG_MULTI_SZ, l.iter().flat_map(|s| z(s)).chain([0, 0]).collect()),
            Reg::Octets(o) => (REG_BINARY, o.clone()),
        };
        let mut k = HKEY::default();
        unsafe {
            RegCreateKeyExW(r, &HSTRING::from(s), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut k, None).ok()?;
            let k = Cle(k);
            RegSetValueExW(k.0, &HSTRING::from(nom), None, g, Some(&o)).ok()
        }
    })
}
/// Absente : ce n'est pas une erreur.
pub fn enlever(chemin: &str, nom: &str) -> Rendu<()> {
    if a_blanc() {
        retenir(chemin, nom, None);
    }
    effet(&format!("registre {chemin} {nom} enlevé"), || {
        let (r, s) = racine(chemin).ok_or_else(|| Error::from(E_INVALIDARG))?;
        let e = unsafe { RegDeleteKeyValueW(r, &HSTRING::from(s), &HSTRING::from(nom)) };
        if e == ERROR_FILE_NOT_FOUND || e == ERROR_PATH_NOT_FOUND { Ok(()) } else { e.ok() }
    })
}
/// Une clé et tout ce qu'elle contient.
pub fn enlever_cle(chemin: &str) -> Rendu<()> {
    effet(&format!("registre {chemin} : clé enlevée"), || {
        let (r, s) = racine(chemin).ok_or_else(|| Error::from(E_INVALIDARG))?;
        if s.is_empty() {
            return Err(Error::from(E_INVALIDARG));
        }
        let s = HSTRING::from(s);
        let e = unsafe { RegDeleteTreeW(r, &s) };
        if e == ERROR_FILE_NOT_FOUND || e == ERROR_PATH_NOT_FOUND { return Ok(()) }
        e.ok()?;
        let e = unsafe { RegDeleteKeyW(r, &s) };
        if e == ERROR_FILE_NOT_FOUND { Ok(()) } else { e.ok() }
    })
}

// -------------------------------------------------------------- Services ------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Demarrage {
    Auto,
    AutoDiffere,
    Manuel,
    Coupe,
}
impl Demarrage {
    /// Le nom utilisé dans les catalogues de la 1.11.3.
    pub fn de(s: &str) -> Option<Demarrage> {
        Some(match s {
            "Auto" | "Automatic" => Demarrage::Auto,
            "AutoDiffere" => Demarrage::AutoDiffere,
            "Manuel" | "Manual" => Demarrage::Manuel,
            "Coupe" | "Disabled" | "Desactive" => Demarrage::Coupe,
            _ => return None,
        })
    }
    pub fn cle(self) -> &'static str {
        match self {
            Demarrage::Auto => "Auto",
            Demarrage::AutoDiffere => "AutoDiffere",
            Demarrage::Manuel => "Manuel",
            Demarrage::Coupe => "Coupe",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub nom: String,
    pub affichage: String,
    pub en_marche: bool,
    /// Ni arrêté, ni en marche : il démarre ou s'arrête.
    pub en_route: bool,
    pub pid: u32,
    /// Les bits de Windows : 0x40 pour un service propre à la personne (« …_1a2b3 »), 0x10 seul dans son programme.
    pub genre: u32,
}
const SERVICES: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Services";
/// Pendant un essai : un service arrêté ou démarré « pour de faux ».
static MARCHES: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

struct Sc(SC_HANDLE);
impl Drop for Sc {
    fn drop(&mut self) {
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}
fn gerant(droits: u32) -> Result<Sc> {
    unsafe { OpenSCManagerW(None, None, droits) }.map(Sc)
}
fn ouvrir_service(nom: &str, droits: u32) -> Result<Sc> {
    let g = gerant(SC_MANAGER_CONNECT)?;
    unsafe { OpenServiceW(g.0, &HSTRING::from(nom), droits) }.map(Sc)
}
fn marche_essai(nom: &str) -> Option<bool> {
    MARCHES.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(&nom.to_lowercase()).copied()
}
/// Tous les services de Windows (pas les pilotes), en une lecture.
pub fn services() -> Vec<Service> {
    let mut v = vec![];
    let Ok(g) = gerant(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE) else { return v };
    let (mut besoin, mut nombre, mut reprise) = (0u32, 0u32, 0u32);
    let mut o = vec![0u8; 256 * 1024];
    loop {
        let r = unsafe { EnumServicesStatusExW(g.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(&mut o), &mut besoin, &mut nombre, Some(&mut reprise), PCWSTR::null()) };
        let e = o.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW;
        for i in 0..nombre as usize {
            let s = unsafe { &*e.add(i) };
            let p = &s.ServiceStatusProcess;
            let nom = unsafe { de_pwstr(s.lpServiceName) };
            let en_marche = marche_essai(&nom).unwrap_or(p.dwCurrentState == SERVICE_RUNNING);
            v.push(Service { affichage: unsafe { de_pwstr(s.lpDisplayName) }, en_marche, en_route: !matches!(p.dwCurrentState, SERVICE_RUNNING | SERVICE_STOPPED), pid: p.dwProcessId, genre: p.dwServiceType.0, nom });
        }
        match r {
            Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() && nombre > 0 => {}
            Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() => o.resize(o.len() * 2, 0),
            _ => break,
        }
    }
    v
}
/// `None` : pas de service de ce nom sur ce PC.
pub fn service_en_marche(nom: &str) -> Option<bool> {
    let s = ouvrir_service(nom, SERVICE_QUERY_STATUS).ok()?;
    if let Some(m) = marche_essai(nom) {
        return Some(m);
    }
    let mut e = SERVICE_STATUS::default();
    unsafe { QueryServiceStatus(s.0, &mut e) }.ok()?;
    Some(e.dwCurrentState == SERVICE_RUNNING)
}
/// Comment il démarre. Lu dans le registre : marche aussi pour ceux que Windows protège.
pub fn service_demarrage(nom: &str) -> Option<Demarrage> {
    let c = format!("{SERVICES}\\{nom}");
    let differe = lire_nombre(&c, "DelayedAutostart").unwrap_or(0) != 0;
    Some(match lire_nombre(&c, "Start")? {
        2 if differe => Demarrage::AutoDiffere,
        0..=2 => Demarrage::Auto,
        4 => Demarrage::Coupe,
        _ => Demarrage::Manuel,
    })
}
pub fn service_nom_affiche(nom: &str) -> Option<String> {
    let g = gerant(SC_MANAGER_CONNECT).ok()?;
    let mut n = 0u32;
    let nom = HSTRING::from(nom);
    unsafe {
        let _ = GetServiceDisplayNameW(g.0, &nom, None, &mut n);
        let mut v = vec![0u16; n as usize + 1];
        n = v.len() as u32;
        GetServiceDisplayNameW(g.0, &nom, Some(PWSTR(v.as_mut_ptr())), &mut n).ok()?;
        Some(u16z(&v))
    }
}
/// Son programme, sans les guillemets ni les options.
pub fn service_programme(nom: &str) -> String {
    chemin_seul(&etendre(&lire_texte(&format!("{SERVICES}\\{nom}"), "ImagePath")))
}
pub fn service_regler(nom: &str, d: Demarrage) -> Rendu<()> {
    if a_blanc() {
        let c = format!("{SERVICES}\\{nom}");
        let (n, differe) = match d {
            Demarrage::Auto => (2, 0),
            Demarrage::AutoDiffere => (2, 1),
            Demarrage::Manuel => (3, 0),
            Demarrage::Coupe => (4, 0),
        };
        retenir(&c, "Start", Some(Reg::Mot(n)));
        retenir(&c, "DelayedAutostart", Some(Reg::Mot(differe)));
    }
    effet(&format!("service {nom} : démarrage {}", d.cle()), || -> Rendu<()> {
        let s = ouvrir_service(nom, SERVICE_CHANGE_CONFIG).map_err(dire)?;
        let g = match d {
            Demarrage::Auto | Demarrage::AutoDiffere => SERVICE_AUTO_START,
            Demarrage::Manuel => SERVICE_DEMAND_START,
            Demarrage::Coupe => SERVICE_DISABLED,
        };
        unsafe {
            ChangeServiceConfigW(s.0, ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE), g, SERVICE_ERROR(SERVICE_NO_CHANGE), None, None, None, None, None, None, None).map_err(dire)?;
            if matches!(d, Demarrage::Auto | Demarrage::AutoDiffere) {
                let i = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: BOOL((d == Demarrage::AutoDiffere) as i32) };
                ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&i as *const _ as _)).map_err(dire)?;
            }
        }
        Ok(())
    })
}
fn attendre_service(s: &Sc, voulu: SERVICE_STATUS_CURRENT_STATE, temps: Duration) -> bool {
    let fin = Instant::now() + temps;
    loop {
        let mut e = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(s.0, &mut e) }.is_ok() && e.dwCurrentState == voulu {
            return true;
        }
        if Instant::now() >= fin {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// Ceux qui ont besoin de lui et qui tournent.
pub fn service_dependants(nom: &str) -> Vec<String> {
    let Ok(s) = ouvrir_service(nom, SERVICE_ENUMERATE_DEPENDENTS) else { return vec![] };
    let (mut besoin, mut nombre) = (0, 0);
    let mut o = vec![0u8; 64 * 1024];
    if unsafe { EnumDependentServicesW(s.0, SERVICE_ACTIVE, Some(o.as_mut_ptr() as _), o.len() as u32, &mut besoin, &mut nombre) }.is_err() {
        return vec![];
    }
    let e = o.as_ptr() as *const ENUM_SERVICE_STATUSW;
    (0..nombre as usize).map(|i| unsafe { de_pwstr((*e.add(i)).lpServiceName) }).collect()
}
/// Avec ceux qui dépendent de lui. Rend vrai s'il est arrêté au bout du temps donné.
pub fn service_arreter(nom: &str, temps: Duration) -> Rendu<bool> {
    if a_blanc() {
        MARCHES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(nom.to_lowercase(), false);
        return effet(&format!("service {nom} arrêté"), || Ok::<_, String>(true)).map(|_| true);
    }
    for d in service_dependants(nom) {
        if d != nom {
            let _ = service_arreter(&d, temps);
        }
    }
    let s = ouvrir_service(nom, SERVICE_STOP | SERVICE_QUERY_STATUS).map_err(dire)?;
    let mut e = SERVICE_STATUS::default();
    match unsafe { ControlService(s.0, SERVICE_CONTROL_STOP, &mut e) } {
        Err(x) if x.code() == ERROR_SERVICE_NOT_ACTIVE.to_hresult() => return Ok(true),
        Err(x) if x.code() == ERROR_SERVICE_CANNOT_ACCEPT_CTRL.to_hresult() => {}
        Err(x) => return Err(dire(x)),
        Ok(()) => {}
    }
    Ok(attendre_service(&s, SERVICE_STOPPED, temps))
}
pub fn service_demarrer(nom: &str, temps: Duration) -> Rendu<bool> {
    if a_blanc() {
        MARCHES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(nom.to_lowercase(), true);
        return effet(&format!("service {nom} démarré"), || Ok::<_, String>(true)).map(|_| true);
    }
    let s = ouvrir_service(nom, SERVICE_START | SERVICE_QUERY_STATUS).map_err(dire)?;
    match unsafe { StartServiceW(s.0, None) } {
        Err(x) if x.code() == ERROR_SERVICE_ALREADY_RUNNING.to_hresult() => return Ok(true),
        Err(x) => return Err(dire(x)),
        Ok(()) => {}
    }
    Ok(attendre_service(&s, SERVICE_RUNNING, temps))
}

// ---------------------------------------------------- Tâches planifiées ------

static TACHES: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
fn planificateur() -> Result<ITaskService> {
    com();
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let vide = VARIANT::default();
        s.Connect(&vide, &vide, &vide, &vide)?;
        Ok(s)
    }
}
fn trouver_tache(chemin: &str) -> Result<IRegisteredTask> {
    let c = chemin.rfind('\\');
    let (dossier, nom) = c.map_or(("\\", chemin), |i| (if i == 0 { "\\" } else { &chemin[..i] }, &chemin[i + 1..]));
    unsafe { planificateur()?.GetFolder(&BSTR::from(dossier))?.GetTask(&BSTR::from(nom)) }
}
/// `None` : elle n'existe pas sur ce PC.
pub fn tache_active(chemin: &str) -> Option<bool> {
    if let Some(a) = TACHES.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|t| t.get(&chemin.to_lowercase()).copied()) {
        return Some(a);
    }
    trouver_tache(chemin).and_then(|t| unsafe { t.Enabled() }).ok().map(|b| b.as_bool())
}
pub fn tache_regler(chemin: &str, oui: bool) -> Rendu<()> {
    if a_blanc() {
        TACHES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(chemin.to_lowercase(), oui);
    }
    effet(&format!("tâche {chemin} {}", if oui { "activée" } else { "désactivée" }), || trouver_tache(chemin).and_then(|t| unsafe { t.SetEnabled(oui.into()) }).map_err(dire))
}
/// Retire une tâche à nous. Absente : il n'y a rien à faire.
pub fn tache_enlever(chemin: &str) -> Rendu<()> {
    let nom = chemin.trim_start_matches('\\');
    match trouver_tache(chemin) {
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
        _ => effet(&format!("tâche {chemin} retirée"), || planificateur().and_then(|s| unsafe { s.GetFolder(&BSTR::from("\\"))?.DeleteTask(&BSTR::from(nom), 0) }).map_err(dire)),
    }
}
#[derive(Clone, Debug, Default)]
pub struct Tache {
    pub chemin: String,
    pub nom: String,
    pub active: bool,
    /// Toute sa description : actions, déclencheurs, auteur.
    pub xml: String,
}
/// Toutes, y compris cachées. Quelques centaines : à lire à part.
pub fn taches() -> Vec<Tache> {
    fn dossier(d: &ITaskFolder, v: &mut Vec<Tache>) {
        unsafe {
            if let Ok(l) = d.GetTasks(TASK_ENUM_HIDDEN.0) {
                for i in 1..=l.Count().unwrap_or(0) {
                    let Ok(t) = l.get_Item(&VARIANT::from(i)) else { continue };
                    let lire = |r: Result<BSTR>| r.map(|b| b.to_string()).unwrap_or_default();
                    v.push(Tache { chemin: lire(t.Path()), nom: lire(t.Name()), active: t.Enabled().is_ok_and(|b| b.as_bool()), xml: lire(t.Xml()) });
                }
            }
            if let Ok(l) = d.GetFolders(0) {
                for i in 1..=l.Count().unwrap_or(0) {
                    if let Ok(f) = l.get_Item(&VARIANT::from(i)) {
                        dossier(&f, v);
                    }
                }
            }
        }
    }
    let mut v = vec![];
    if let Ok(d) = planificateur().and_then(|s| unsafe { s.GetFolder(&BSTR::from("\\")) }) {
        dossier(&d, &mut v);
    }
    v
}

// -------------------------------------------------------------- Commandes ------

pub struct Sortie {
    pub code: i32,
    pub texte: String,
    pub erreur: String,
}
/// Ce qu'un programme écrit : UTF-8, sinon la page de codes des consoles de Windows.
pub fn decoder(o: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(o) {
        return s.trim_start_matches('\u{feff}').to_string();
    }
    use windows::Win32::Globalization::*;
    // Notre programme est en UTF-8 : CP_OEMCP donnerait le sien, pas celui des consoles.
    let page = lire_nombre("HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Nls\\CodePage", "OEMCP").unwrap_or(850) as u32;
    unsafe {
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), o, None);
        let mut v = vec![0u16; n.max(0) as usize];
        MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), o, Some(&mut v));
        String::from_utf16_lossy(&v)
    }
}
/// Un programme lancé sans fenêtre, et sans le rond de chargement que Windows met sinon sur la souris : la personne n'a rien ouvert.
pub struct Lance {
    p: std::os::windows::io::OwnedHandle,
    pub sortie: std::io::PipeReader,
    pub erreur: std::io::PipeReader,
}
impl Lance {
    /// Son code de fin, s'il finit avant.
    pub fn attendre(&self, temps: Duration) -> Option<i32> {
        use std::os::windows::io::AsRawHandle;
        let h = HANDLE(self.p.as_raw_handle());
        let mut code = 0;
        unsafe { (WaitForSingleObject(h, temps.as_millis().min(0x7fff_ffff) as u32) == WAIT_OBJECT_0 && GetExitCodeProcess(h, &mut code).is_ok()).then_some(code as i32) }
    }
    pub fn arreter(&self) {
        use std::os::windows::io::AsRawHandle;
        let _ = unsafe { TerminateProcess(HANDLE(self.p.as_raw_handle()), 1) };
    }
}
/// Un nom sans dossier se cherche dans System32 puis dans le PATH, jamais dans le dossier en cours ni à côté d'Opti Monor.
fn trouver(exe: &str) -> Rendu<String> {
    if exe.contains(['\\', '/']) {
        return Ok(exe.into());
    }
    let nom = if exe.contains('.') { exe.to_string() } else { format!("{exe}.exe") };
    std::iter::once(std::path::PathBuf::from(systeme32("")))
        .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))
        .filter(|d| d.is_absolute())
        .map(|d| d.join(&nom))
        // Les raccourcis des applications du Store (winget) ne se lisent pas comme un fichier, mais se lancent.
        .find(|f| std::fs::symlink_metadata(f).is_ok_and(|m| !m.is_dir()))
        .map(|f| f.to_string_lossy().into_owned())
        .ok_or_else(|| Error::from_hresult(ERROR_FILE_NOT_FOUND.to_hresult()).message())
}
pub fn lancer(exe: &str, args: &[&str]) -> Rendu<Lance> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    let exe = trouver(exe)?;
    let dit = |e: Error| e.message();
    let io = |e: std::io::Error| e.to_string();
    let rien = std::fs::OpenOptions::new().read(true).write(true).open("NUL").map_err(io)?;
    let ((sortie, a), (erreur, b)) = (std::io::pipe().map_err(io)?, std::io::pipe().map_err(io)?);
    // Le programme ne reçoit que ces trois-là : lancé en même temps qu'un autre, il ne garde pas son tuyau ouvert.
    let donnes = [HANDLE(rien.as_raw_handle()), HANDLE(a.as_raw_handle()), HANDLE(b.as_raw_handle())];
    let mut ligne: Vec<u16> = std::iter::once(exe.as_str()).chain(args.iter().copied()).map(citer).collect::<Vec<_>>().join(" ").encode_utf16().chain([0]).collect();
    unsafe {
        for h in donnes {
            SetHandleInformation(h, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).map_err(dit)?;
        }
        let mut n = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut n);
        let mut place = vec![0usize; n.div_ceil(size_of::<usize>())];
        let liste = LPPROC_THREAD_ATTRIBUTE_LIST(place.as_mut_ptr() as _);
        InitializeProcThreadAttributeList(Some(liste), 1, None, &mut n).map_err(dit)?;
        let mut d = STARTUPINFOEXW::default();
        d.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        d.StartupInfo.dwFlags = STARTF_USESTDHANDLES | STARTF_FORCEOFFFEEDBACK;
        (d.StartupInfo.hStdInput, d.StartupInfo.hStdOutput, d.StartupInfo.hStdError) = (donnes[0], donnes[1], donnes[2]);
        d.lpAttributeList = liste;
        let mut p = PROCESS_INFORMATION::default();
        let r = UpdateProcThreadAttribute(liste, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize, Some(donnes.as_ptr() as _), size_of_val(&donnes), None, None)
            .and_then(|_| CreateProcessW(&HSTRING::from(exe.as_str()), Some(PWSTR(ligne.as_mut_ptr())), None, None, true, CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT, None, None, &d.StartupInfo, &mut p));
        DeleteProcThreadAttributeList(liste);
        r.map_err(dit)?;
        let _ = CloseHandle(p.hThread);
        Ok(Lance { p: OwnedHandle::from_raw_handle(p.hProcess.0), sortie, erreur })
    }
}
/// Lance un programme sans fenêtre et rend ce qu'il a écrit. Pour lire : un changement passe par `faire_commande`.
pub fn commande(exe: &str, args: &[&str], secondes: u64) -> Rendu<Sortie> {
    use std::io::Read;
    let p = lancer(exe, args)?;
    let lire = |mut s: std::io::PipeReader| {
        std::thread::spawn(move || {
            let mut o = vec![];
            let _ = s.read_to_end(&mut o);
            o
        })
    };
    let (a, b) = (lire(p.sortie.try_clone().map_err(|e| e.to_string())?), lire(p.erreur.try_clone().map_err(|e| e.to_string())?));
    let Some(code) = p.attendre(Duration::from_secs(secondes)) else {
        p.arreter();
        return Err(t("Windows n'a pas répondu."));
    };
    let texte = |x: std::thread::JoinHandle<Vec<u8>>| decoder(&x.join().unwrap_or_default());
    Ok(Sortie { code, texte: texte(a), erreur: texte(b) })
}
/// Pareil, pour changer quelque chose : seulement noté pendant un essai.
pub fn faire_commande(exe: &str, args: &[&str], secondes: u64) -> Rendu<Sortie> {
    if a_blanc() {
        let _ = effet(&format!("commande {exe} {}", args.join(" ")), || Ok::<(), String>(()));
        return Ok(Sortie { code: 0, texte: String::new(), erreur: String::new() });
    }
    commande(exe, args, secondes)
}
/// Un programme de Windows, par son vrai chemin, demandé à Windows : jamais un autre qui porterait le même nom.
pub fn systeme32(exe: &str) -> String {
    let mut b = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut b)) } as usize;
    let dossier = if n > 0 && n < b.len() { String::from_utf16_lossy(&b[..n]) } else { "C:\\Windows\\System32".into() };
    format!("{dossier}\\{exe}")
}
/// Un travail entouré d'un changement qui ne dure que le temps de le faire : s'il s'arrête net, c'est une erreur comme une autre, et la suite remet tout.
pub fn quoi_qu_il_arrive<T>(f: impl FnOnce() -> Rendu<T>) -> Rendu<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(t("Ce travail s'est arrêté avant la fin.")))
}
/// Le jeton de l'Explorateur : celui de la personne, sans les droits administrateur.
fn jeton_du_bureau() -> Rendu<HANDLE> {
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    let e = |e: windows::core::Error| e.message();
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map_err(e)?;
        let (mut j, mut neuf, mut haut, mut n) = (HANDLE::default(), HANDLE::default(), TOKEN_ELEVATION::default(), 0);
        let r = OpenProcessToken(p, TOKEN_DUPLICATE | TOKEN_QUERY, &mut j);
        let _ = CloseHandle(p);
        r.map_err(e)?;
        let r = GetTokenInformation(j, TokenElevation, Some(&mut haut as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n)
            .and_then(|_| DuplicateTokenEx(j, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID, None, SecurityImpersonation, TokenPrimary, &mut neuf));
        let _ = CloseHandle(j);
        r.map_err(e)?;
        if haut.TokenIsElevated != 0 {
            let _ = CloseHandle(neuf);
            return Err(ERROR_ELEVATION_REQUIRED.to_hresult().message());
        }
        Ok(neuf)
    }
}
/// Lance un programme comme le ferait un double clic de la personne, depuis un travail qui a les droits administrateur : lui ne les reçoit pas.
pub fn lancer_sans_droits(exe: &str, arguments: &str) -> Rendu<()> {
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    use windows::Win32::System::Threading::*;
    let j = jeton_du_bureau()?;
    let mut ligne: Vec<u16> = format!("\"{exe}\" {arguments}").encode_utf16().chain([0]).collect();
    let dossier = HSTRING::from(std::path::Path::new(exe).parent().unwrap_or(std::path::Path::new("")).as_os_str());
    let (si, mut pi) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
    unsafe {
        let r = CreateProcessWithTokenW(j, CREATE_PROCESS_LOGON_FLAGS(0), &HSTRING::from(exe), Some(PWSTR(ligne.as_mut_ptr())), PROCESS_CREATION_FLAGS(0), None, PCWSTR(dossier.as_ptr()), &si, &mut pi);
        let _ = CloseHandle(j);
        r.map_err(|e| e.message())?;
        let _ = (CloseHandle(pi.hThread), CloseHandle(pi.hProcess));
    }
    Ok(())
}
/// Écrit un argument comme Windows le relira.
pub fn citer(s: &str) -> String {
    if !s.is_empty() && !s.contains([' ', '\t', '"']) {
        return s.into();
    }
    let mut r = String::from('"');
    let mut barres = 0;
    for c in s.chars() {
        match c {
            '\\' => barres += 1,
            '"' => {
                r.push_str(&"\\".repeat(barres * 2 + 1));
                barres = 0;
                r.push('"');
                continue;
            }
            _ => {
                r.push_str(&"\\".repeat(barres));
                barres = 0;
            }
        }
        if c != '\\' {
            r.push(c);
        }
    }
    r.push_str(&"\\".repeat(barres * 2));
    r.push('"');
    r
}

// ------------------------------------------------------------------ WMI ------

fn wmi_ouvrir(espace: &str) -> Result<IWbemServices> {
    com();
    unsafe {
        let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let vide = BSTR::new();
        let s = l.ConnectServer(&BSTR::from(espace), &vide, &vide, &vide, WBEM_FLAG_CONNECT_USE_MAX_WAIT.0, &vide, None)?;
        use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
        CoSetProxyBlanket(&s, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
        Ok(s)
    }
}
fn de_variant(v: &VARIANT) -> Value {
    unsafe {
        let vt = v.vt();
        if vt.0 & VT_ARRAY.0 != 0 {
            use windows::Win32::System::Ole::*;
            let a = v.Anonymous.Anonymous.Anonymous.parray;
            let (Ok(bas), Ok(haut)) = (SafeArrayGetLBound(a, 1), SafeArrayGetUBound(a, 1)) else { return Value::Null };
            let genre = VARENUM(vt.0 & !VT_ARRAY.0);
            return Value::Array((bas..=haut).map(|i| {
                if genre == VT_BSTR {
                    let mut b = BSTR::new();
                    let _ = SafeArrayGetElement(a, &i, &mut b as *mut _ as _);
                    json!(b.to_string())
                } else {
                    let mut x = 0i64;
                    let _ = SafeArrayGetElement(a, &i, &mut x as *mut _ as _);
                    json!(x)
                }
            }).collect());
        }
        let d = &v.Anonymous.Anonymous.Anonymous;
        match vt {
            VT_BSTR => json!(d.bstrVal.to_string()),
            VT_BOOL => json!(d.boolVal.as_bool()),
            VT_I2 => json!(d.iVal),
            VT_UI1 => json!(d.bVal),
            VT_I4 => json!(d.lVal),
            VT_UI2 => json!(d.uiVal),
            VT_UI4 => json!(d.ulVal),
            VT_I8 => json!(d.llVal),
            VT_UI8 => json!(d.ullVal),
            VT_R4 => json!(d.fltVal),
            VT_R8 => json!(d.dblVal),
            _ => Value::Null,
        }
    }
}
fn vers_variant(v: &Value) -> VARIANT {
    match v {
        Value::Bool(b) => VARIANT::from(*b),
        Value::Number(n) => VARIANT::from(n.as_i64().unwrap_or(0) as i32),
        Value::Null => VARIANT::default(),
        x => VARIANT::from(BSTR::from(crate::donnees::mot(x))),
    }
}
fn proprietes(o: &IWbemClassObject) -> Map<String, Value> {
    let mut m = Map::new();
    unsafe {
        if o.BeginEnumeration(WBEM_FLAG_NONSYSTEM_ONLY.0).is_err() {
            return m;
        }
        loop {
            let (mut nom, mut v) = (BSTR::new(), VARIANT::default());
            if o.Next(0, &mut nom, &mut v, std::ptr::null_mut(), std::ptr::null_mut()).is_err() || nom.is_empty() {
                break;
            }
            m.insert(nom.to_string(), de_variant(&v));
        }
        let _ = o.EndEnumeration();
    }
    m
}
/// `espace` : « ROOT\CIMV2 », « ROOT\Microsoft\Windows\Defender »… Une fiche par résultat.
pub fn wmi(espace: &str, requete: &str) -> Rendu<Vec<Map<String, Value>>> {
    let f = || -> Result<Vec<Map<String, Value>>> {
        let s = wmi_ouvrir(espace)?;
        let mut v = vec![];
        unsafe {
            let e = s.ExecQuery(&BSTR::from("WQL"), &BSTR::from(requete), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)?;
            loop {
                let mut o = [None];
                let mut n = 0;
                e.Next(20_000, &mut o, &mut n).ok()?;
                let Some(o) = o[0].take().filter(|_| n > 0) else { break };
                v.push(proprietes(&o));
            }
        }
        Ok(v)
    };
    f().map_err(dire)
}
/// Appelle une méthode d'une classe ou d'un objet. Rend ce qu'elle répond (« ReturnValue »…).
pub fn wmi_appeler(espace: &str, objet: &str, methode: &str, valeurs: &[(&str, Value)]) -> Rendu<Map<String, Value>> {
    effet(&format!("wmi {objet} {methode} {valeurs:?}"), || {
        let f = || -> Result<Map<String, Value>> {
            let s = wmi_ouvrir(espace)?;
            let classe = objet.split('.').next().unwrap_or(objet);
            unsafe {
                let mut c = None;
                s.GetObject(&BSTR::from(classe), WBEM_FLAG_RETURN_WBEM_COMPLETE, None, Some(&mut c), None)?;
                let c = c.ok_or_else(|| Error::from(E_FAIL))?;
                let mut entree = None;
                let mut sortie = None;
                let m = HSTRING::from(methode);
                c.GetMethod(&m, 0, &mut entree, &mut sortie)?;
                let dedans = match entree {
                    Some(e) => {
                        let i = e.SpawnInstance(0)?;
                        for (nom, v) in valeurs {
                            i.Put(&HSTRING::from(*nom), 0, &vers_variant(v), 0)?;
                        }
                        Some(i)
                    }
                    None => None,
                };
                let mut rendu = None;
                s.ExecMethod(&BSTR::from(objet), &BSTR::from(methode), WBEM_GENERIC_FLAG_TYPE(0), None, dedans.as_ref(), Some(&mut rendu), None)?;
                Ok(rendu.map(|r| proprietes(&r)).unwrap_or_default())
            }
        };
        f().map_err(dire)
    })
}

// --------------------------------------------------------------- Internet ------

#[derive(Clone, Debug, Default)]
pub struct Reponse {
    pub code: u32,
    /// L'adresse finale, après les renvois.
    pub adresse: String,
    pub entetes: String,
    pub octets: Vec<u8>,
}
impl Reponse {
    pub fn texte(&self) -> String {
        decoder(&self.octets)
    }
}
struct Http(*mut core::ffi::c_void);
impl Drop for Http {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0) };
    }
}
/// Pourquoi un site n'a pas répondu, en français de tous les jours. Sans point à la fin.
fn souci_web(code: u32, hote: &str) -> String {
    t(match code {
        12007 | 12029 | 12015 => "le site est injoignable, vérifie ta connexion à Internet",
        12002 | 12017 => "le site ne répond pas",
        12175 | 12045 | 12037 | 12038 | 12157 => "la connexion sécurisée a échoué, vérifie la date et l'heure du PC",
        403 | 429 if hote == "api.github.com" => "GitHub a reçu trop de demandes depuis ta connexion, réessaie dans une heure",
        300..=599 => return crate::langue::tf("le site a répondu par une erreur (%1)", &[&code]),
        _ => "la connexion a été coupée",
    })
}
/// `suite` reçoit chaque morceau, et la taille annoncée (0 : inconnue) ; elle rend faux pour arrêter.
fn recevoir(adresse: &str, entetes: &str, secondes: u32, suite: &mut dyn FnMut(&[u8], u64) -> bool) -> Rendu<Reponse> {
    use windows::Win32::Networking::WinHttp::*;
    let u = HSTRING::from(adresse);
    let (mut hote, mut chemin) = ([0u16; 256], [0u16; 4096]);
    let mut c = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, lpszHostName: PWSTR(hote.as_mut_ptr()), dwHostNameLength: 256, lpszUrlPath: PWSTR(chemin.as_mut_ptr()), dwUrlPathLength: 4096, ..Default::default() };
    unsafe {
        WinHttpCrackUrl(&u, 0, &mut c).map_err(dire)?;
        let sur = c.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
        if !sur {
            return Err(t("la connexion sécurisée a échoué, vérifie la date et l'heure du PC"));
        }
        let h = u16z(&hote);
        let rate = || souci_web(GetLastError().0, &h);
        let ouvrir = |p: *mut core::ffi::c_void| if p.is_null() { Err(rate()) } else { Ok(Http(p)) };
        let s = ouvrir(WinHttpOpen(w!("OptiMonor"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        let ms = (secondes * 1000) as i32;
        let _ = WinHttpSetTimeouts(s.0, ms, ms, ms, ms);
        let k = ouvrir(WinHttpConnect(s.0, PCWSTR(hote.as_ptr()), c.nPort, 0))?;
        let r = ouvrir(WinHttpOpenRequest(k.0, w!("GET"), PCWSTR(chemin.as_ptr()), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let zip = (WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE).to_le_bytes();
        let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DECOMPRESSION, Some(&zip));
        let e: Vec<u16> = entetes.encode_utf16().collect();
        WinHttpSendRequest(r.0, if e.is_empty() { None } else { Some(&e) }, None, 0, 0, 0).map_err(|_| rate())?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|_| rate())?;
        let nombre = |quoi: u32| {
            let (mut v, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, quoi | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut v as *mut _ as _), &mut n, std::ptr::null_mut()).ok().map(|_| v)
        };
        let texte = |quoi: u32| {
            let mut v = vec![0u16; 16384];
            let mut n = (v.len() * 2) as u32;
            WinHttpQueryHeaders(r.0, quoi, None, Some(v.as_mut_ptr() as _), &mut n, std::ptr::null_mut()).ok().map(|_| u16z(&v)).unwrap_or_default()
        };
        let mut rep = Reponse { code: nombre(WINHTTP_QUERY_STATUS_CODE).unwrap_or(0), entetes: texte(WINHTTP_QUERY_RAW_HEADERS_CRLF), ..Default::default() };
        let mut a = vec![0u16; 4096];
        let mut n = (a.len() * 2) as u32;
        if WinHttpQueryOption(r.0, WINHTTP_OPTION_URL, Some(a.as_mut_ptr() as _), &mut n).is_ok() {
            rep.adresse = u16z(&a);
        }
        if rep.code >= 300 {
            return Err(souci_web(rep.code, &h));
        }
        let total = texte(WINHTTP_QUERY_CONTENT_LENGTH).parse().unwrap_or(0);
        let mut o = vec![0u8; 128 * 1024];
        loop {
            let mut lu = 0;
            WinHttpReadData(r.0, o.as_mut_ptr() as _, o.len() as u32, &mut lu).map_err(|_| rate())?;
            if lu == 0 {
                return Ok(rep);
            }
            if !suite(&o[..lu as usize], total) {
                return Err(t("Arrêté."));
            }
        }
    }
}
/// Pendant un essai, aucun site n'est contacté : la réponse vient d'un fichier du dossier `faux-web`, à côté du programme d'essai.
fn faux_web(adresse: &str) -> Rendu<Vec<u8>> {
    let nom: String = adresse.trim_start_matches("https://").chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' }).take(120).collect();
    let _ = effet(&format!("site {adresse}"), || Ok::<(), String>(()));
    std::fs::read(std::env::current_exe().unwrap_or_default().with_file_name("faux-web").join(nom)).map_err(|_| souci_web(12007, ""))
}
/// Une page, en HTTPS seulement. `entetes` : « Nom: valeur », séparés par `\r\n`.
pub fn web(adresse: &str, entetes: &str, secondes: u32) -> Rendu<Reponse> {
    if a_blanc() {
        return faux_web(adresse).map(|octets| Reponse { code: 200, adresse: adresse.into(), octets, ..Default::default() });
    }
    let mut o = vec![];
    let mut r = recevoir(adresse, entetes, secondes, &mut |m, _| {
        o.extend_from_slice(m);
        o.len() < 64 << 20
    })?;
    r.octets = o;
    Ok(r)
}
pub fn web_json(adresse: &str, secondes: u32) -> Rendu<Value> {
    let r = web(adresse, "Accept: application/json", secondes)?;
    serde_json::from_str(r.texte().trim_start_matches('\u{feff}')).map_err(|_| t("la réponse du site est illisible"))
}
/// Dans un fichier. `suivi` reçoit les octets reçus et le total (0 : inconnu) ; elle rend faux pour arrêter. Un fichier à moitié reçu est effacé.
pub fn telecharger(adresse: &str, vers: &Path, suivi: &mut dyn FnMut(u64, u64) -> bool) -> Rendu<()> {
    use std::io::Write;
    if let Some(d) = vers.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    if a_blanc() {
        return faux_web(adresse).and_then(|o| std::fs::write(vers, o).map_err(|e| e.to_string()));
    }
    let mut f = std::fs::File::create(vers).map_err(|e| e.to_string())?;
    let (mut n, mut disque) = (0u64, None);
    let r = recevoir(adresse, "", 30, &mut |m, total| {
        n += m.len() as u64;
        if let Err(e) = f.write_all(m) {
            disque = Some(e.to_string());
            return false;
        }
        suivi(n, total)
    });
    drop(f);
    let r = match disque {
        Some(e) => Err(e),
        None => r.map(|_| ()),
    };
    if r.is_err() {
        let _ = std::fs::remove_file(vers);
    }
    r
}

// ------------------------------------------------- Programmes et fichiers ------

/// Remplace les « %VARIABLES% ».
pub fn etendre(s: &str) -> String {
    if !s.contains('%') {
        return s.into();
    }
    use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
    unsafe {
        let h = HSTRING::from(s);
        let mut v = vec![0u16; ExpandEnvironmentStringsW(&h, None) as usize + 1];
        ExpandEnvironmentStringsW(&h, Some(&mut v));
        u16z(&v)
    }
}
/// Le programme d'une ligne de commande : sans guillemets ni options.
pub fn chemin_seul(s: &str) -> String {
    let s = s.trim();
    if let Some(r) = s.strip_prefix('"') {
        return r.split('"').next().unwrap_or("").into();
    }
    match s.to_lowercase().find(".exe") {
        Some(i) => s[..i + 4].into(),
        None => s.into(),
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Installe {
    pub nom: String,
    pub version: String,
    pub editeur: String,
    pub dossier: String,
    pub icone: String,
    pub retrait: String,
    pub cle: String,
}
/// Les programmes de « Applications installées », lus dans le registre.
pub fn installes() -> Vec<Installe> {
    let mut v = vec![];
    for r in ["HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall", "HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall", "HKCU:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"] {
        for c in cles(r) {
            let cle = format!("{r}\\{c}");
            let un = |n: &str| lire_texte(&cle, n).trim().to_string();
            let nom = un("DisplayName");
            if !nom.is_empty() {
                v.push(Installe { nom, version: un("DisplayVersion"), editeur: un("Publisher"), dossier: etendre(un("InstallLocation").trim_matches(['"', ' '])), icone: etendre(&un("DisplayIcon")), retrait: etendre(&un("UninstallString")), cle });
            }
        }
    }
    v
}
/// « 1.2.3.4-beta » → [1, 2, 3, 4]. `None` : pas un numéro.
pub fn version(s: &str) -> Option<Vec<u64>> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let v: Vec<u64> = s.split(|c: char| !c.is_ascii_digit() && c != '.').next()?.split('.').map_while(|x| x.parse().ok()).collect();
    (!v.is_empty()).then_some(v)
}
/// `None` : l'un des deux n'est pas un numéro.
pub fn plus_recent(derniere: &str, installee: &str) -> Option<bool> {
    let (a, b) = (version(derniere)?, version(installee)?);
    let n = a.len().max(b.len());
    let plein = |v: &[u64]| (0..n).map(|i| v.get(i).copied().unwrap_or(0)).collect::<Vec<_>>();
    Some(plein(&a) > plein(&b))
}
/// Le dossier Téléchargements de la personne, même déplacé.
pub fn telechargements() -> PathBuf {
    use windows::Win32::UI::Shell::*;
    let p = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) };
    match p {
        Ok(p) => {
            let s = unsafe { p.to_string() }.unwrap_or_default();
            unsafe { CoTaskMemFree(Some(p.0 as _)) };
            s.into()
        }
        Err(_) => PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Downloads"),
    }
}
/// Qui a signé ce fichier, si sa signature est bonne.
pub fn signature(f: &Path) -> Option<String> {
    signataire(f, windows::Win32::Security::Cryptography::CERT_NAME_SIMPLE_DISPLAY_TYPE, None)
}
/// L'entreprise au nom de laquelle il est signé (« O= » du certificat), si sa signature est bonne.
pub fn organisation(f: &Path) -> Option<String> {
    signataire(f, windows::Win32::Security::Cryptography::CERT_NAME_ATTR_TYPE, Some(s!("2.5.4.10").0 as _))
}
fn signataire(f: &Path, genre: u32, precision: Option<*const core::ffi::c_void>) -> Option<String> {
    use windows::Win32::Security::Cryptography::*;
    use windows::Win32::Security::WinTrust::*;
    unsafe {
        let nom = HSTRING::from(f.as_os_str());
        let mut i = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(nom.as_ptr()), ..Default::default() };
        let mut d = WINTRUST_DATA { cbStruct: size_of::<WINTRUST_DATA>() as u32, dwUIChoice: WTD_UI_NONE, fdwRevocationChecks: WTD_REVOKE_NONE, dwUnionChoice: WTD_CHOICE_FILE, Anonymous: WINTRUST_DATA_0 { pFile: &mut i }, dwStateAction: WTD_STATEACTION_VERIFY, dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL, ..Default::default() };
        let mut a = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let ok = WinVerifyTrust(HWND(-1isize as _), &mut a, &mut d as *mut _ as _) == 0;
        let mut qui = None;
        if ok {
            let p = WTHelperProvDataFromStateData(d.hWVTStateData);
            let s = if p.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(p, 0, false, 0) };
            let c = if s.is_null() { std::ptr::null_mut() } else { WTHelperGetProvCertFromChain(s, 0) };
            if !c.is_null() {
                let mut v = [0u16; 512];
                CertGetNameStringW((*c).pCert, genre, 0, precision, Some(&mut v));
                qui = Some(u16z(&v));
            }
        }
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND(-1isize as _), &mut a, &mut d as *mut _ as _);
        qui
    }
}
/// « 1,4 Go », à la façon de la langue choisie.
pub fn taille(octets: u64) -> String {
    let virgule = |s: String| if crate::langue::anglais() { s } else { s.replace('.', ",") };
    let (to, go, mo, ko) = if crate::langue::anglais() { ("TB", "GB", "MB", "KB") } else { ("To", "Go", "Mo", "Ko") };
    let o = octets as f64;
    if octets >= 1 << 40 {
        virgule(format!("{:.2} {to}", o / (1u64 << 40) as f64))
    } else if octets >= 1 << 30 {
        virgule(format!("{:.1} {go}", o / (1u64 << 30) as f64))
    } else if octets >= 1 << 20 {
        format!("{:.0} {mo}", o / (1u64 << 20) as f64)
    } else {
        format!("{:.0} {ko}", o / 1024.0)
    }
}
/// Le programme en cours a les droits administrateur.
pub fn administrateur() -> bool {
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin() }.as_bool()
}
/// Le numéro du compte ouvert (« S-1-5-21-… »).
pub fn sid() -> String {
    sid_de(unsafe { windows::Win32::System::Threading::GetCurrentProcess() })
}
/// Celui d'un programme. Vide : Windows ne le dit pas.
pub fn sid_de(programme: HANDLE) -> String {
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::*;
    unsafe {
        let mut j = HANDLE::default();
        if OpenProcessToken(programme, TOKEN_QUERY, &mut j).is_err() {
            return String::new();
        }
        let mut n = 0;
        let mut o = [0u64; 32];
        let r = GetTokenInformation(j, TokenUser, Some(o.as_mut_ptr() as _), 256, &mut n);
        let _ = CloseHandle(j);
        if r.is_err() { String::new() } else { texte_sid((*(o.as_ptr() as *const TOKEN_USER)).User.Sid) }
    }
}
/// # Safety
/// `s` doit être un compte rendu par Windows, encore en mémoire.
pub unsafe fn texte_sid(s: windows::Win32::Security::PSID) -> String {
    unsafe {
        let mut p = PWSTR::null();
        if s.is_invalid() || windows::Win32::Security::Authorization::ConvertSidToStringSidW(s, &mut p).is_err() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        let _ = LocalFree(Some(HLOCAL(p.0 as _)));
        s
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn registre() {
        let v = "HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
        assert!(matches!(lire(v, "CurrentBuildNumber"), Some(Reg::Texte(_))) && matches!(lire(v, "CurrentMajorVersionNumber"), Some(Reg::Mot(10))));
        assert!(existe(v) && !existe("HKLM:\\SOFTWARE\\Rien du tout") && noms(v).len() > 10 && cles("HKLM:\\SOFTWARE").iter().any(|c| c == "Microsoft"));
        // Une vraie écriture, dans une clé à nous, effacée ensuite.
        let k = "HKCU:\\Software\\OptiMonorEssai\\Dedans";
        for r in [Reg::Mot(0xffff_ffff), Reg::Grand(1 << 40), Reg::Texte("é".into()), Reg::Etendu("%TEMP%\\x".into()), Reg::Liste(vec!["a".into(), "b c".into()]), Reg::Octets(vec![1, 2, 3])] {
            ecrire(k, "x", &r).unwrap();
            assert_eq!(lire(k, "x"), Some(r.clone()));
            assert_eq!(Reg::de(r.genre(), &r.json()), r, "aller et retour par suivi.json");
        }
        enlever(k, "x").unwrap();
        enlever(k, "x").unwrap();
        assert!(lire(k, "x").is_none());
        enlever_cle("HKCU:\\Software\\OptiMonorEssai").unwrap();
        assert!(!existe("HKCU:\\Software\\OptiMonorEssai"));
        assert!(egal(&Reg::Texte("1".into()), &json!(1)) && egal(&Reg::Mot(1), &json!("1")) && egal(&Reg::Texte("Deny".into()), &json!("deny")) && egal(&Reg::Mot(0xffff_ffff), &json!(-1)) && !egal(&Reg::Mot(1), &json!(0)));
    }
    #[test]
    fn services_et_taches() {
        let v = services();
        let rpc = v.iter().find(|s| s.nom.eq_ignore_ascii_case("RpcSs")).unwrap();
        assert!(v.len() > 80 && rpc.en_marche && rpc.pid > 0 && !rpc.affichage.is_empty());
        assert_eq!((service_en_marche("RpcSs"), service_en_marche("RienDuTout"), service_demarrage("RpcSs")), (Some(true), None, Some(Demarrage::Auto)));
        assert!(service_programme("RpcSs").to_lowercase().ends_with("svchost.exe") && service_nom_affiche("RpcSs").is_some());
        assert!(tache_active("\\Rien\\Du tout").is_none());
        let l = taches();
        assert!(l.len() > 20 && l.iter().any(|x| tache_active(&x.chemin) == Some(x.active)));
    }
    #[test]
    fn sans_les_droits() {
        assert_eq!(systeme32("x.exe").to_lowercase(), etendre("%SystemRoot%\\System32\\x.exe").to_lowercase());
        assert_eq!((quoi_qu_il_arrive(|| Ok(1)), quoi_qu_il_arrive::<i32>(|| panic!("exprès")).is_err()), (Ok(1), true));
        let lance = || lancer_sans_droits(&systeme32("cmd.exe"), "/c exit").is_ok();
        match jeton_du_bureau() {
            Ok(j) => {
                unsafe { CloseHandle(j) }.unwrap();
                // Seul un programme qui a les droits peut en lancer un autre ainsi.
                assert_eq!(lance(), administrateur());
            }
            // Un bureau qui a déjà tous les droits, comme sur les machines de GitHub : refusé, plutôt que de les donner.
            Err(_) => assert!(administrateur() && !lance()),
        }
    }
    #[test]
    fn commandes_et_wmi() {
        let s = commande(&systeme32("cmd.exe"), &["/c", "echo é& exit 3"], 10).unwrap();
        assert_eq!((s.code, s.texte.trim()), (3, "é"));
        assert!(commande(&systeme32("ping.exe"), &["-n", "10", "127.0.0.1"], 1).is_err(), "trop long : arrêté");
        let w = wmi("ROOT\\CIMV2", "SELECT Caption, NumberOfProcesses, OSProductSuite FROM Win32_OperatingSystem").unwrap();
        assert!(w[0]["Caption"].as_str().unwrap().contains("Windows") && w[0]["NumberOfProcesses"].as_i64().unwrap() > 10);
        assert!(wmi("ROOT\\CIMV2", "SELECT * FROM RienDuTout").is_err());
        for s in ["a", "a b", "a\\", "a b\\", "di\"t", "\\\\\"x y\\\\"] {
            let ligne = format!("x {}", citer(s));
            let u = HSTRING::from(ligne.as_str());
            let mut n = 0;
            let v = unsafe { windows::Win32::UI::Shell::CommandLineToArgvW(&u, &mut n) };
            assert_eq!((n, unsafe { (*v.add(1)).to_string() }.unwrap().as_str()), (2, s), "{ligne}");
        }
    }
    #[test]
    fn divers() {
        crate::langue::forcer(None);
        assert_eq!(plus_recent("1.11.10", "1.11.3"), Some(true));
        assert_eq!((plus_recent("v2.0", "2.0.0.0"), plus_recent("x", "1")), (Some(false), None));
        assert_eq!([taille(5 << 38), taille(1_500_000_000), taille(5 << 20), taille(2048)], ["1,25 To", "1,4 Go", "5 Mo", "2 Ko"]);
        assert_eq!((chemin_seul("\"C:\\A b\\x.exe\" /s"), chemin_seul("C:\\A b\\x.exe -k")), ("C:\\A b\\x.exe".into(), "C:\\A b\\x.exe".into()));
        assert!(!installes().is_empty() && sid().starts_with("S-1-5-") && telechargements().is_dir());
        assert!(signature(Path::new("C:\\Windows\\explorer.exe")).is_some_and(|s| s.contains("Microsoft")) && signature(Path::new("C:\\Windows\\win.ini")).is_none());
    }
}
