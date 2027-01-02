//! Les services de Windows et des logiciels : les lire ne demande aucun droit, les démarrer ou les arrêter en demande presque toujours.
use crate::langue::{mot, t};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Services::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Etat {
    #[default]
    Arrete,
    EnMarche,
    /// Entre les deux : il démarre, s'arrête ou se met en pause.
    EnRoute,
    Pause,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Depart {
    Auto,
    AutoDiffere,
    #[default]
    Manuel,
    Coupe,
}
#[derive(Clone, Debug, Default)]
pub struct Service {
    pub nom: String,
    pub affichage: String,
    pub etat: Etat,
    pub pid: u32,
    pub depart: Depart,
    pub arretable: bool,
}
/// Windows ne tient plus debout sans eux : rien n'est proposé, même à un administrateur.
const VITAUX: [&str; 14] = ["rpcss", "dcomlaunch", "rpceptmapper", "lsm", "samss", "plugplay", "power", "brokerinfrastructure", "systemeventsbroker", "coremessagingregistrar", "profsvc", "gpsvc", "schedule", "eventlog"];
impl Service {
    pub fn vital(&self) -> bool {
        VITAUX.contains(&self.nom.to_lowercase().as_str())
    }
    pub fn demarrable(&self) -> bool {
        self.etat == Etat::Arrete && self.depart != Depart::Coupe
    }
    pub fn peut_arreter(&self) -> bool {
        self.etat == Etat::EnMarche && self.arretable && !self.vital()
    }
}
struct Prise(SC_HANDLE);
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}
fn gestion(droits: u32) -> Result<Prise> {
    unsafe { OpenSCManagerW(None, None, droits) }.map(Prise)
}
fn etat_de(s: SERVICE_STATUS_CURRENT_STATE) -> Etat {
    match s {
        SERVICE_RUNNING => Etat::EnMarche,
        SERVICE_STOPPED => Etat::Arrete,
        SERVICE_PAUSED => Etat::Pause,
        _ => Etat::EnRoute,
    }
}
fn enumerer(quoi: ENUM_SERVICE_STATE) -> Vec<Service> {
    let Ok(g) = gestion(SC_MANAGER_ENUMERATE_SERVICE) else { return vec![] };
    let mut o = vec![0u64; 24 << 10];
    let (mut besoin, mut n) = (0, 0);
    for _ in 0..4 {
        let p = unsafe { std::slice::from_raw_parts_mut(o.as_mut_ptr() as *mut u8, o.len() * 8) };
        match unsafe { EnumServicesStatusExW(g.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, quoi, Some(p), &mut besoin, &mut n, None, None) } {
            Ok(()) => break,
            Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() => o = vec![0; o.len() + besoin as usize / 8 + 1024],
            Err(_) => return vec![],
        }
    }
    let v = unsafe { std::slice::from_raw_parts(o.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize) };
    v.iter().map(|s| {
        let mot = |p: PWSTR| if p.is_null() { String::new() } else { unsafe { p.to_string() }.unwrap_or_default() };
        let x = &s.ServiceStatusProcess;
        Service { nom: mot(s.lpServiceName), affichage: mot(s.lpDisplayName), etat: etat_de(x.dwCurrentState), pid: x.dwProcessId, depart: Depart::Manuel, arretable: x.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0 }
    }).collect()
}
/// Ceux qui tournent : leur programme et leur nom lisible.
pub fn en_marche() -> Vec<(u32, String)> {
    enumerer(SERVICE_ACTIVE).into_iter().filter(|s| s.pid != 0).map(|s| (s.pid, s.affichage)).collect()
}
fn config(g: &Prise, nom: &str) -> Option<Depart> {
    unsafe {
        let s = Prise(OpenServiceW(g.0, &HSTRING::from(nom), SERVICE_QUERY_CONFIG).ok()?);
        let (mut o, mut n) = ([0u64; 1024], 0);
        QueryServiceConfigW(s.0, Some(o.as_mut_ptr() as _), 8192, &mut n).ok()?;
        Some(match (*(o.as_ptr() as *const QUERY_SERVICE_CONFIGW)).dwStartType {
            SERVICE_AUTO_START => {
                let (mut d, mut n) = ([0u8; 8], 0);
                let differe = QueryServiceConfig2W(s.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&mut d), &mut n).is_ok() && d[0] != 0;
                if differe { Depart::AutoDiffere } else { Depart::Auto }
            }
            SERVICE_DISABLED => Depart::Coupe,
            _ => Depart::Manuel,
        })
    }
}
/// Tous, dans l'ordre de leur nom lisible.
pub fn tous() -> Vec<Service> {
    let mut v = enumerer(SERVICE_STATE_ALL);
    if let Ok(g) = gestion(SC_MANAGER_CONNECT) {
        v.iter_mut().for_each(|s| s.depart = config(&g, &s.nom).unwrap_or_default());
    }
    v.sort_by_cached_key(|s| s.affichage.to_lowercase());
    v
}
pub fn description(nom: &str) -> String {
    unsafe {
        let lire = || {
            let g = gestion(SC_MANAGER_CONNECT).ok()?;
            let s = Prise(OpenServiceW(g.0, &HSTRING::from(nom), SERVICE_QUERY_CONFIG).ok()?);
            let (mut o, mut n) = ([0u64; 1024], 0);
            QueryServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, Some(std::slice::from_raw_parts_mut(o.as_mut_ptr() as *mut u8, 8192)), &mut n).ok()?;
            let p = (*(o.as_ptr() as *const SERVICE_DESCRIPTIONW)).lpDescription;
            if p.is_null() { None } else { p.to_string().ok() }
        };
        lire().unwrap_or_default()
    }
}
/// Ceux qui s'arrêteraient avec lui, par leur nom lisible. `None` : Windows ne le dit pas sans droits.
pub fn dependants(nom: &str) -> Option<Vec<String>> {
    Some(dependants_de(nom)?.into_iter().map(|d| d.1).collect())
}
fn dependants_de(nom: &str) -> Option<Vec<(String, String)>> {
    unsafe {
        let lire = || {
            let g = gestion(SC_MANAGER_CONNECT).ok()?;
            let s = Prise(OpenServiceW(g.0, &HSTRING::from(nom), SERVICE_ENUMERATE_DEPENDENTS).ok()?);
            // Le plus que Windows accepte : certains en ont des centaines.
            let mut o = vec![0u64; 8 << 10];
            let (mut besoin, mut n) = (0, 0);
            EnumDependentServicesW(s.0, SERVICE_ACTIVE, Some(o.as_mut_ptr() as _), o.len() as u32 * 8, &mut besoin, &mut n).ok()?;
            let v = std::slice::from_raw_parts(o.as_ptr() as *const ENUM_SERVICE_STATUSW, n as usize);
            Some(v.iter().map(|d| (d.lpServiceName.to_string().unwrap_or_default(), d.lpDisplayName.to_string().unwrap_or_default())).collect())
        };
        lire()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ordre {
    Demarrer,
    Arreter,
    Redemarrer,
}
impl Ordre {
    pub const TOUS: [(Ordre, &'static str); 3] = [(Ordre::Demarrer, "demarrer"), (Ordre::Arreter, "arreter"), (Ordre::Redemarrer, "redemarrer")];
    pub fn mot(self) -> &'static str {
        Self::TOUS[self as usize].1
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Rate {
    /// Il faut les droits d'administrateur.
    Droits,
    Desactive,
    Inconnu,
    RefuseArret,
    PasParti,
    PasArrete,
    Vital,
    /// Un service sans lequel Windows ne tient pas a besoin de lui.
    Besoin,
    /// Ce que Windows en dit.
    Windows(u32),
}
impl Rate {
    pub fn dire(&self) -> String {
        t(match self {
            Rate::Droits => mot("Il faut les droits d'administrateur."),
            Rate::Desactive => mot("Ce service est désactivé : Windows refuse de le démarrer."),
            Rate::Inconnu => mot("Ce service n'existe plus."),
            Rate::RefuseArret => mot("Ce service n'accepte pas d'être arrêté."),
            Rate::PasParti => mot("Ce service n'a pas réussi à démarrer."),
            Rate::PasArrete => mot("Ce service ne s'est pas arrêté à temps."),
            Rate::Vital => mot("Windows ne tient pas debout sans ce service : il ne s'arrête pas d'ici."),
            Rate::Besoin => mot("Un service vital de Windows en a besoin : il ne s'arrête pas d'ici."),
            Rate::Windows(n) => return Error::from(WIN32_ERROR(*n)).message().trim().into(),
        }).into()
    }
    /// Pour passer d'un programme à l'autre : nous, avec et sans les droits.
    pub fn code(&self) -> u32 {
        match self {
            Rate::Windows(n) => 100_000 + n,
            r => 11 + CODES.iter().position(|c| c == r).unwrap_or(0) as u32,
        }
    }
    pub fn de(code: u32) -> Rate {
        match code {
            100_000.. => Rate::Windows(code - 100_000),
            n => CODES.get((n as usize).wrapping_sub(11)).cloned().unwrap_or(Rate::PasArrete),
        }
    }
}
const CODES: [Rate; 8] = [Rate::Droits, Rate::Desactive, Rate::Inconnu, Rate::RefuseArret, Rate::PasParti, Rate::PasArrete, Rate::Vital, Rate::Besoin];
fn rate(e: Error) -> Rate {
    let n = e.code().0 as u32 & 0xffff;
    match WIN32_ERROR(n) {
        ERROR_ACCESS_DENIED => Rate::Droits,
        ERROR_SERVICE_DISABLED => Rate::Desactive,
        ERROR_SERVICE_DOES_NOT_EXIST => Rate::Inconnu,
        ERROR_INVALID_SERVICE_CONTROL | ERROR_SERVICE_CANNOT_ACCEPT_CTRL => Rate::RefuseArret,
        _ => Rate::Windows(n),
    }
}
/// Fait ce qui est demandé et attend que ce soit vrai, trente secondes au plus.
pub fn faire(nom: &str, o: Ordre) -> std::result::Result<(), Rate> {
    if o != Ordre::Demarrer && VITAUX.contains(&nom.to_lowercase().as_str()) {
        return Err(Rate::Vital);
    }
    let g = gestion(SC_MANAGER_CONNECT).map_err(rate)?;
    let ouvrir = |n: &str, d: u32| unsafe { OpenServiceW(g.0, &HSTRING::from(n), d | SERVICE_QUERY_STATUS) }.map(Prise).map_err(rate);
    let etat = |s: &Prise| {
        let mut e = SERVICE_STATUS::default();
        unsafe { QueryServiceStatus(s.0, &mut e) }.map(|_| etat_de(e.dwCurrentState)).map_err(rate)
    };
    let fin = Instant::now() + Duration::from_secs(30);
    let attendre = |s: &Prise, voulu: Etat| {
        // Un service qui rate son départ passe par « en route », puis retombe.
        let mut parti = false;
        loop {
            let e = etat(s)?;
            if e == voulu {
                return Ok(());
            }
            parti |= e == Etat::EnRoute;
            if Instant::now() > fin || voulu == Etat::EnMarche && parti && e == Etat::Arrete {
                return Err(if voulu == Etat::EnMarche { Rate::PasParti } else { Rate::PasArrete });
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    };
    let demarrer = |n: &str| {
        let s = ouvrir(n, SERVICE_START)?;
        match unsafe { StartServiceW(s.0, None) } {
            Err(e) if e.code() != ERROR_SERVICE_ALREADY_RUNNING.to_hresult() => Err(rate(e)),
            _ => attendre(&s, Etat::EnMarche),
        }
    };
    let arreter = |n: &str| {
        let s = ouvrir(n, SERVICE_STOP)?;
        let mut e = SERVICE_STATUS::default();
        match unsafe { ControlService(s.0, SERVICE_CONTROL_STOP, &mut e) } {
            Err(e) if e.code() != ERROR_SERVICE_NOT_ACTIVE.to_hresult() => Err(rate(e)),
            _ => attendre(&s, Etat::Arrete),
        }
    };
    if o == Ordre::Demarrer {
        return demarrer(nom);
    }
    // Ceux qui ont besoin de lui d'abord ; un redémarrage les remet après.
    let avec = dependants_de(nom).unwrap_or_default();
    if avec.iter().any(|d| VITAUX.contains(&d.0.to_lowercase().as_str())) {
        return Err(Rate::Besoin);
    }
    let mut arretes = vec![];
    let mut r = Ok(());
    for n in avec.iter().map(|d| d.0.as_str()).chain([nom]) {
        r = arreter(n);
        // Trop lent à s'arrêter, il s'arrêtera peut-être quand même : lui aussi doit repartir.
        if r.is_ok() || matches!(r, Err(Rate::PasArrete)) {
            arretes.push(n);
        }
        if r.is_err() {
            break;
        }
    }
    if o == Ordre::Redemarrer {
        // Même si l'un d'eux a refusé : ce que nous avons arrêté ne reste pas arrêté.
        for n in arretes.iter().rev() {
            r = r.and(demarrer(n));
        }
    }
    r
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Lecture seule.
    #[test]
    fn vrais_services() {
        let c = Instant::now();
        let v = tous();
        println!("{} services en {:?}", v.len(), c.elapsed());
        let r = v.iter().find(|s| s.nom.eq_ignore_ascii_case("RpcSs")).unwrap();
        assert!(r.etat == Etat::EnMarche && r.pid > 4 && r.vital() && !r.peut_arreter() && r.depart == Depart::Auto && !r.affichage.is_empty());
        assert!(!description("RpcSs").is_empty(), "aucune description");
        // Windows n'en dit rien sans droits pour quelques-uns, dont celui-ci ; pour les autres, si.
        assert!(dependants("RpcSs").is_none_or(|d| !d.is_empty()));
        assert!(v.iter().filter(|s| s.etat == Etat::EnMarche).filter_map(|s| dependants(&s.nom)).any(|d| !d.is_empty()), "personne n'a besoin de personne ?");
        assert_eq!((faire("RpcSs", Ordre::Arreter), faire("dcomlaunch", Ordre::Redemarrer)), (Err(Rate::Vital), Err(Rate::Vital)));
        assert!(en_marche().iter().any(|x| x.0 == r.pid));
    }
    #[test]
    fn inconnu() {
        assert_eq!(faire("opti monor n'existe pas", Ordre::Demarrer), Err(Rate::Inconnu));
        for r in CODES.into_iter().chain([Rate::Windows(1053)]) {
            assert_eq!(Rate::de(r.code()), r);
        }
    }
}
