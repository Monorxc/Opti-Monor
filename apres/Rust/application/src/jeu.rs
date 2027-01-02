//! Le mode Jeu, réversible : fermer des applis, mettre des services en pause, puis tout remettre. Même logique que ModeJeu.ps1, mêmes fichiers.
//! Aucun démarrage de service n'est modifié : un redémarrage du PC suffit toujours à revenir à l'état normal.
//! Pendant un essai, rien n'est fermé ni arrêté : ce qui l'aurait été est retenu, pour que la suite se déroule comme en vrai.
use crate::donnees::*;
use crate::jeux::comme;
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
use crate::systeme;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Garde-fou : jamais arrêtés, même si quelqu'un les ajoute dans Config.psd1.
const PROTEGES: &[&str] = &[
    // Cœur de Windows
    "RpcSs", "RpcEptMapper", "DcomLaunch", "LSM", "SamSs", "Power", "PlugPlay", "ProfSvc", "UserManager", "BrokerInfrastructure", "SystemEventsBroker", "TimeBrokerSvc", "CoreMessagingRegistrar", "EventLog",
    "EventSystem", "SENS", "Winmgmt", "Schedule", "CryptSvc", "gpsvc", "StateRepository", "camsvc", "Appinfo", "TextInputManagementService", "TrustedInstaller", "msiserver", "Themes", "FontCache", "WpnUserService",
    "seclogon", "StorSvc",
    // Son, affichage, périphériques
    "Audiosrv", "AudioEndpointBuilder", "hidserv", "DeviceInstall", "DeviceAssociationService", "DispBrokerDesktopSvc", "DisplayEnhancementService", "GameInputSvc",
    // Réseau
    "Dhcp", "Dnscache", "nsi", "netprofm", "NlaSvc", "Wcmsvc", "WinHttpAutoProxySvc", "NcbService", "WlanSvc", "LanmanWorkstation",
    // Sécurité
    "BFE", "mpssvc", "WinDefend", "WdNisSvc", "MDCoreSvc", "Sense", "wscsvc", "SecurityHealthService", "webthreatdefsvc", "webthreatdefusersvc",
    // Connexion aux comptes et jeux Xbox / Microsoft Store
    "KeyIso", "VaultSvc", "TokenBroker", "wlidsvc", "ClipSVC", "LicenseManager", "AppXSvc", "GamingServices", "GamingServicesNet", "XblAuthManager", "XblGameSave", "XboxNetApiSvc", "XboxGipSvc",
];
/// Les genres de services, tels qu'écrits dans les fichiers.
pub const WINDOWS: &str = "Windows";
pub const MAJ: &str = "Mise à jour";
pub const AUTRE: &str = "Non Microsoft";

// ----------------------------------------------------- Les programmes ouverts ------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Programme {
    pub pid: u32,
    pub pere: u32,
    /// Sans « .exe ».
    pub nom: String,
    pub session: u32,
    /// Quand il a démarré : avec son numéro, c'est lui et pas un autre.
    pub ne: i64,
    pub octets: u64,
}
/// Pendant un essai : ceux qui auraient été fermés.
static FERMES: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(classe: u32, o: *mut u8, taille: u32, rendue: *mut u32) -> i32;
    fn NtQueryInformationProcess(p: HANDLE, classe: u32, o: *mut u8, taille: u32, rendue: *mut u32) -> i32;
}
/// Tous, en une seule lecture : même ceux que Windows ne laisse pas ouvrir.
pub fn programmes() -> Vec<Programme> {
    let mut o = vec![0u64; 128 * 1024];
    let mut lu = 0;
    for _ in 0..6 {
        let r = unsafe { NtQuerySystemInformation(5, o.as_mut_ptr() as _, (o.len() * 8) as u32, &mut lu) };
        if r >= 0 {
            break;
        }
        o.resize((lu as usize / 8 + 16 * 1024).max(o.len() * 2), 0);
        lu = 0;
    }
    let fermes = FERMES.lock().unwrap_or_else(|e| e.into_inner());
    let (base, fin) = (o.as_ptr() as *const u8, lu as usize);
    let mut v = vec![];
    let mut ici = 0;
    // Les places de SYSTEM_PROCESS_INFORMATION, sur un Windows 64 bits.
    while ici + 0x100 <= fin {
        let (suite, p) = unsafe {
            let a = base.add(ici);
            let n = |d: usize| std::ptr::read_unaligned(a.add(d) as *const u64);
            let (l, s) = (std::ptr::read_unaligned(a.add(0x38) as *const u16) as usize / 2, n(0x40) as *const u16);
            let nom = if s.is_null() || l == 0 { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(s, l)) };
            let nom = if nom.to_lowercase().ends_with(".exe") { nom[..nom.len() - 4].to_string() } else { nom };
            (std::ptr::read_unaligned(a as *const u32) as usize, Programme { pid: n(0x50) as u32, pere: n(0x58) as u32, nom, session: std::ptr::read_unaligned(a.add(0x64) as *const u32), ne: n(0x20) as i64, octets: n(0x90) })
        };
        if p.pid > 4 && !fermes.as_ref().is_some_and(|f| f.contains(&p.pid)) {
            v.push(p);
        }
        if suite == 0 {
            break;
        }
        ici += suite;
    }
    v
}
pub fn chemin(pid: u32) -> String {
    systeme::Processus { numero: pid, nom: String::new() }.chemin().unwrap_or_default()
}
/// Ce qui a servi à le lancer.
fn commande(pid: u32) -> String {
    use windows::Win32::System::Threading::*;
    let Ok(p) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return String::new() };
    let mut o = vec![0u64; 8 * 1024];
    let mut lu = 0;
    let r = unsafe { NtQueryInformationProcess(p, 60, o.as_mut_ptr() as _, (o.len() * 8) as u32, &mut lu) };
    let _ = unsafe { CloseHandle(p) };
    if r < 0 {
        return String::new();
    }
    let l = (o[0] & 0xffff) as usize / 2;
    let s = o[1] as *const u16;
    if s.is_null() || l == 0 { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(s, l) }) }
}
fn ma_session() -> u32 {
    let mut s = 0;
    let _ = unsafe { windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut s) };
    s
}
fn mo(octets: u64) -> i64 {
    (octets as f64 / 1048576.0).round() as i64
}
pub fn visible(h: HWND) -> bool {
    use windows::Win32::Graphics::Dwm::*;
    let mut cachee = 0u32;
    unsafe { IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 && !(DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cachee as *mut _ as _, 4).is_ok() && cachee != 0) }
}
/// Les programmes qui ont une fenêtre à l'écran ou réduite.
fn devant() -> HashSet<u32> {
    fenetres().into_iter().filter(|(h, _)| visible(*h)).map(|x| x.1).collect()
}
pub fn fenetres() -> Vec<(HWND, u32)> {
    unsafe extern "system" fn une(h: HWND, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut Vec<(HWND, u32)>) };
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
        v.push((h, p));
        true.into()
    }
    let mut v: Vec<(HWND, u32)> = vec![];
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&mut v as *mut _ as isize)) };
    v
}

// ------------------------------------------------------------------ Applis ------

/// Une appli de la liste, ouverte en ce moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ouverte {
    pub nom: String,
    pub processus: Vec<String>,
    pub chemin: String,
    pub arguments: String,
    pub mo: i64,
    pub ids: Vec<u32>,
    /// Le lanceur de jeux que c'est, ou rien.
    pub lanceur: String,
    /// Une fenêtre est ouverte : pour Roblox, une partie est en cours.
    pub fenetre: bool,
    pub config: Value,
}
impl Ouverte {
    /// Un petit programme : il ne se rouvre pas, et rien n'y est à enregistrer.
    pub fn fond(&self) -> bool {
        self.config["Relancer"] == false && self.lanceur.is_empty()
    }
}
fn meme(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}
fn dans(l: &Value, nom: &str) -> bool {
    liste(l).into_iter().any(|x| meme(&mot(x), nom))
}
/// Une valeur ressemble-t-elle à un des motifs ?
fn motif_de(l: &Value, quoi: &[&str]) -> bool {
    liste(l).into_iter().any(|m| quoi.iter().any(|q| comme(q, &mot(m))))
}
fn de_l_appli<'a>(appli: &Value, tous: &'a [Programme], session: u32) -> Vec<&'a Programme> {
    let noms: Vec<String> = liste(&appli["Processus"]).into_iter().map(mot).collect();
    tous.iter().filter(|p| noms.iter().any(|n| comme(&p.nom, n)) && (vrai(&appli["Systeme"]) || p.session == session) && (liste(&appli["Chemin"]).is_empty() || motif_de(&appli["Chemin"], &[&chemin(p.pid)]))).collect()
}
/// Les lanceurs de jeux, écrits comme des applis.
fn lanceurs(config: &Value) -> Vec<Value> {
    liste(&config["Lanceurs"]).into_iter().filter(|l| !liste(&l["Processus"]).is_empty()).map(|l| json!({ "Nom": if vrai(&l["Fenetre"]) { &l["Fenetre"] } else { &l["Nom"] }, "Processus": l["Processus"], "Chemin": l["Chemin"], "Arret": l["Arret"], "Relancer": false, "Garder": true, "Lanceur": l["Id"] })).collect()
}
/// Tout ce qu'on sait fermer et qui est ouvert : les applis, puis les lanceurs de jeux.
pub fn ouvertes(config: &Value, tous: &[Programme]) -> Vec<Ouverte> {
    let session = ma_session();
    let devant = devant();
    liste(&config["Applis"]).into_iter().cloned().chain(lanceurs(config)).filter_map(|a| {
        let v = de_l_appli(&a, tous, session);
        let mut premiers: Vec<&&Programme> = v.iter().collect();
        premiers.sort_by_key(|p| p.ne);
        let chemin = premiers.iter().map(|p| chemin(p.pid)).find(|c| !c.is_empty()).unwrap_or_default();
        (!v.is_empty()).then(|| Ouverte {
            nom: mot(&a["Nom"]),
            processus: liste(&a["Processus"]).into_iter().map(mot).collect(),
            chemin,
            arguments: mot(&a["Arguments"]),
            mo: mo(v.iter().map(|p| p.octets).sum()),
            ids: v.iter().map(|p| p.pid).collect(),
            fenetre: v.iter().any(|p| devant.contains(&p.pid)),
            lanceur: mot(&a["Lanceur"]),
            config: a.clone(),
        })
    }).collect()
}
/// Un jeu lancé par Steam tourne. Un outil comme Wallpaper Engine compte aussi : Steam reste alors ouvert, sauf si on demande de le fermer.
pub fn jeu_steam() -> bool {
    pc::lire_nombre("HKCU:\\Software\\Valve\\Steam", "RunningAppID").unwrap_or(0) != 0
}
pub fn vpn_actif() -> bool {
    use windows::Win32::NetworkManagement::IpHelper::*;
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    let mut n = 64 * 1024u32;
    let mut o = vec![0u64; n as usize / 8];
    for _ in 0..3 {
        let r = unsafe { GetAdaptersAddresses(0, GAA_FLAG_SKIP_UNICAST | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, None, Some(o.as_mut_ptr() as _), &mut n) };
        if r == ERROR_BUFFER_OVERFLOW.0 {
            o.resize(n as usize / 8 + 1, 0);
            continue;
        }
        if r != 0 {
            return false;
        }
        let mut a = o.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !a.is_null() {
            let x = unsafe { &*a };
            if x.OperStatus == IfOperStatusUp && unsafe { x.Description.to_string() }.unwrap_or_default().to_lowercase().contains("nord") {
                return true;
            }
            a = x.Next;
        }
        return false;
    }
    false
}

// ------------------------------------------------------------------ Tâches ------

/// Un autre programme ouvert dans la session, comme dans le Gestionnaire des tâches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Autre {
    /// Son .exe, avec l'appli de la liste qui l'a ouvert s'il y en a une (`parent`).
    pub cle: String,
    pub nom: String,
    pub exe: String,
    pub processus: String,
    pub chemin: String,
    pub arguments: String,
    pub mo: i64,
    pub octets: u64,
    pub ids: Vec<(u32, i64)>,
    pub parent: String,
    pub lanceur: String,
    /// Il a une fenêtre, donc peut-être un travail en cours.
    pub fenetre: bool,
    /// Pilote, antivirus... à laisser.
    pub garde: bool,
    /// Il a une icône près de l'heure.
    pub icone: bool,
    /// Pourquoi il reste ouvert d'habitude.
    pub utile: &'static str,
}
impl Autre {
    /// Un programme de fond ouvert par une appli se ferme avec elle : node.exe avec ChatGPT, par exemple. Un jeu ne se ferme pas avec son lanceur.
    pub fn suit(&self) -> bool {
        !self.parent.is_empty() && self.lanceur.is_empty() && !self.fenetre && !self.garde
    }
}
/// Ce qui suit le programme dans la ligne qui l'a lancé.
fn arguments_de(ligne: &str, exe: &str) -> String {
    let l = ligne.trim_start();
    if l.get(..exe.len()).is_some_and(|d| meme(d, exe)) {
        return l[exe.len()..].trim().into();
    }
    match l.strip_prefix('"') {
        Some(r) => r.split_once('"').map_or("", |x| x.1).trim().into(),
        None => l.split_once(char::is_whitespace).map_or("", |x| x.1).trim().into(),
    }
}
pub fn autres(config: &Value, ouvertes: &[Ouverte], tous: &[Programme], dossier: &Path) -> Vec<Autre> {
    let session = ma_session();
    let par_pid: HashMap<u32, &Programme> = tous.iter().map(|p| (p.pid, p)).collect();
    let connus: HashMap<u32, &Ouverte> = ouvertes.iter().flat_map(|a| a.ids.iter().map(move |i| (*i, a))).collect();
    let devant = devant();
    let icones = crate::connues::Icones::lire();
    let windows = format!("{}\\", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).to_lowercase();
    let ici = format!("{}\\", dossier.display()).to_lowercase();
    let mut v: Vec<Autre> = vec![];
    let mut ordre: Vec<&Programme> = tous.iter().filter(|p| p.session == session && !connus.contains_key(&p.pid) && p.pid != std::process::id()).collect();
    ordre.sort_by_key(|p| p.ne);
    for p in ordre {
        let c = chemin(p.pid);
        let bas = c.to_lowercase();
        let exe = c.rsplit('\\').next().unwrap_or_default().to_string();
        if c.is_empty() || bas.starts_with(&windows) || bas.starts_with(&ici) || bas.contains("\\windows defender\\") || ["msedgewebview2.exe", "traycompact.exe", "opti monor.exe", "optimonorrust.exe"].contains(&exe.to_lowercase().as_str()) {
            continue; // msedgewebview2 affiche le contenu d'autres applis
        }
        let (mut appli, mut enfant) = (None, p);
        for _ in 0..8 {
            // Plus jeune que son enfant : un autre programme a repris le numéro du père.
            let Some(pere) = par_pid.get(&enfant.pere).filter(|x| x.ne <= enfant.ne && x.pid != enfant.pid) else { break };
            appli = connus.get(&pere.pid).copied();
            enfant = pere;
            if appli.is_some() {
                break;
            }
        }
        let cle = appli.map_or_else(|| exe.clone(), |a| format!("{exe} ({})", a.nom));
        let n = match v.iter().position(|x| meme(&x.cle, &cle)) {
            Some(n) => n,
            None => {
                let fiche = |q: &str| systeme::fiche_fichier(Path::new(&c), q).unwrap_or_default().trim().to_string();
                let mut nom = Some(fiche("FileDescription")).filter(|n| !n.is_empty()).unwrap_or_else(|| exe.clone());
                if nom.to_lowercase().contains("opti monor") {
                    continue;
                }
                if ouvertes.iter().any(|a| meme(&a.nom, &nom)) || v.iter().any(|x| meme(&x.nom, &nom)) {
                    nom = format!("{nom} ({exe})");
                }
                if v.iter().any(|x| meme(&x.nom, &nom)) {
                    nom = cle.clone();
                }
                let court = Path::new(&exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let editeur = fiche("CompanyName");
                let quoi = [court.as_str(), nom.as_str(), editeur.as_str()];
                let icone = icones.a(&c);
                let mut garde = motif_de(&config["ServicesTiersAGarder"], &quoi);
                let mut utile = crate::connues::utile(&quoi[..2]).unwrap_or_default();
                if garde && icone && !crate::connues::antivirus(&quoi) {
                    // Le petit programme d'une marque, pas son pilote : il se montre, et c'est la personne qui décide.
                    (garde, utile) = (false, if utile.is_empty() { "Il va avec un de tes appareils." } else { utile });
                }
                v.push(Autre { cle, nom: nom.replace('|', "-"), exe, processus: court, arguments: arguments_de(&commande(p.pid), &c), chemin: c.clone(), parent: appli.map(|a| a.nom.clone()).unwrap_or_default(), lanceur: appli.map(|a| a.lanceur.clone()).unwrap_or_default(), garde, icone, utile, ..Default::default() });
                v.len() - 1
            }
        };
        let x = &mut v[n];
        x.ids.push((p.pid, p.ne));
        x.octets += p.octets;
        x.mo = mo(x.octets);
        x.fenetre |= devant.contains(&p.pid);
        // Deux programmes différents peuvent porter le même nom, « javaw.exe » par exemple : tous doivent avoir une icône pour passer par cette règle.
        x.icone &= meme(&x.chemin, &c) || icones.a(&c);
    }
    v
}

// ---------------------------------------------------------------- Services ------

/// Un service en marche que le mode Jeu connaît.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Concerne {
    pub nom: String,
    /// Sans le suffixe qui change à chaque session : « CDPUserSvc_87730 ».
    pub modele: String,
    pub affichage: String,
    pub genre: String,
    /// Pourquoi il reste en marche ; vide : il sera arrêté.
    pub raison: String,
    pub programme: String,
    pub mo: i64,
    /// L'appli de la liste à qui il appartient.
    pub appli: String,
}
fn modele(nom: &str) -> String {
    match nom.rsplit_once('_') {
        Some((d, f)) if f.len() >= 4 && f.bytes().all(|c| c.is_ascii_hexdigit()) && pc::existe(&format!("HKLM:\\SYSTEM\\CurrentControlSet\\Services\\{d}")) => d.into(),
        _ => nom.into(),
    }
}
/// L'éditeur d'un programme. `None` : illisible ; dans le doute, on n'y touche pas.
#[derive(Default)]
struct Editeurs(HashMap<String, Option<String>>);
impl Editeurs {
    fn de(&mut self, exe: &str) -> Option<String> {
        self.0.entry(exe.to_lowercase()).or_insert_with(|| {
            let p = Path::new(exe);
            if !p.is_file() {
                return None;
            }
            let e = systeme::fiche_fichier(p, "CompanyName").unwrap_or_default();
            // Un programme de Windows sans fiche : pas « un autre logiciel ».
            (!e.is_empty() || !exe.to_lowercase().starts_with(&std::env::var("SystemRoot").unwrap_or_default().to_lowercase())).then_some(e)
        }).clone()
    }
}
fn microsoft(e: &str) -> bool {
    e.to_lowercase().contains("microsoft")
}
fn exe_du_service(nom: &str) -> String {
    pc::service_programme(nom).trim_start_matches("\\??\\").trim_start_matches("\\\\?\\").to_string()
}
fn appli_du_service(config: &Value, s: &pc::Service, exe: &str) -> String {
    liste(&config["Applis"]).into_iter().find(|a| motif_de(&a["Services"], &[&s.nom, &s.affichage]) || (!exe.is_empty() && motif_de(&a["Chemin"], &[exe]))).map(|a| mot(&a["Nom"])).unwrap_or_default()
}
/// Tous ceux qui tournent et qui sont concernés. `gardees` : les applis qui restent ouvertes, leurs services aussi. `laisser` : ceux qu'on a choisi de laisser.
pub fn concernes(config: &Value, gardees: &[String], laisser: &[String], tous: &[Programme]) -> Vec<Concerne> {
    let vpn = vpn_actif();
    let installation = tous.iter().any(|p| meme(&p.nom, "TiWorker") || meme(&p.nom, "TrustedInstaller"));
    let mut editeurs = Editeurs::default();
    let mut v = vec![];
    for s in pc::services().into_iter().filter(|s| s.en_marche) {
        let mut x = Concerne { modele: modele(&s.nom), nom: s.nom.clone(), affichage: s.affichage.clone(), ..Default::default() };
        if PROTEGES.iter().any(|p| meme(p, &x.modele)) {
            continue;
        }
        if dans(&config["ServicesWindows"], &x.modele) {
            x.genre = WINDOWS.into();
        } else if dans(&config["ServicesMiseAJour"], &x.modele) {
            x.genre = MAJ.into();
            if installation {
                x.raison = "une mise à jour Windows est en cours d'installation".into();
            }
        } else {
            let exe = exe_du_service(&s.nom);
            let Some(e) = editeurs.de(&exe).filter(|e| !microsoft(e)) else { continue };
            x.genre = AUTRE.into();
            x.programme = exe.rsplit('\\').next().unwrap_or_default().into();
            x.mo = tous.iter().find(|p| p.pid == s.pid && s.pid != 0).map_or(0, |p| mo(p.octets));
            if motif_de(&config["ServicesTiersAGarder"], &[&s.nom, &s.affichage, &e]) {
                x.raison = "gardé (Config.psd1)".into();
            } else if vpn && s.nom.to_lowercase().starts_with("nord") {
                x.raison = "VPN connecté".into();
            }
            x.appli = appli_du_service(config, &s, &exe);
            if x.raison.is_empty() && !x.appli.is_empty() && gardees.contains(&x.appli) {
                x.raison = format!("{} reste ouvert", x.appli);
            }
            // Le service de Claude s'appelle aussi « Claude » : on les croirait pareils.
            if !x.affichage.is_empty() && x.appli.to_lowercase().contains(&x.affichage.to_lowercase()) {
                x.affichage += " (service en arrière-plan)";
            }
        }
        if x.raison.is_empty() && laisser.iter().any(|l| meme(l, &x.modele)) {
            x.raison = "ton choix".into();
        }
        v.push(x);
    }
    // Un service dont dépend un autre service qu'on garde n'est pas arrêté.
    let arretes: Vec<String> = v.iter().filter(|x| x.raison.is_empty()).map(|x| x.nom.clone()).collect();
    for x in v.iter_mut().filter(|x| x.raison.is_empty()) {
        let b: Vec<String> = pc::service_dependants(&x.nom).into_iter().filter(|d| !arretes.iter().any(|a| meme(a, d)) && pc::service_en_marche(d) == Some(true)).collect();
        if !b.is_empty() {
            x.raison = format!("utilisé par {}", b.join(", "));
        }
    }
    v.sort_by_key(|x| (x.genre.clone(), x.nom.to_lowercase()));
    v
}

// ------------------------------------------------------- Lanceurs de jeux ------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServiceLanceur {
    pub nom: String,
    pub affichage: String,
    pub lanceur: String,
    /// Sert à plusieurs lanceurs (EasyAntiCheat) : jamais arrêté.
    pub partage: bool,
    pub en_marche: bool,
    pub coupe: bool,
}
pub fn services_lanceurs(config: &Value) -> Vec<ServiceLanceur> {
    let l = liste(&config["Lanceurs"]);
    let motifs: Vec<String> = l.iter().flat_map(|l| liste(&l["Services"])).map(mot).collect();
    let a_garder: Vec<Value> = liste(&config["ServicesTiersAGarder"]).into_iter().filter(|m| !motifs.iter().any(|x| meme(x, &mot(m)))).cloned().collect();
    let a_garder = json!(a_garder);
    let mut editeurs = Editeurs::default();
    pc::services().into_iter().filter_map(|s| {
        let direct = l.iter().find(|x| motif_de(&x["Services"], &[&s.nom, &s.affichage]));
        // Lu seulement s'il le faut : ouvrir le fichier de chaque service prend du temps.
        let editeur = editeurs.de(&exe_du_service(&s.nom)).unwrap_or_default();
        let x = direct.or_else(|| l.iter().find(|x| !editeur.is_empty() && !microsoft(&editeur) && motif_de(&x["Services"], &[&editeur])))?;
        Some(ServiceLanceur {
            partage: motif_de(&a_garder, &[&s.nom, &s.affichage, &editeur]),
            coupe: pc::service_demarrage(&s.nom) == Some(pc::Demarrage::Coupe),
            lanceur: mot(&x["Id"]),
            nom: s.nom,
            affichage: s.affichage,
            en_marche: s.en_marche,
        })
    }).collect()
}
/// Ce qu'il faut arrêter et démarrer pour ne garder qu'un lanceur.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub nom: String,
    pub arreter: Vec<ServiceLanceur>,
    pub demarrer: Vec<ServiceLanceur>,
    pub alertes: Vec<String>,
}
pub fn plan(config: &Value, id: &str) -> Plan {
    let Some(l) = liste(&config["Lanceurs"]).into_iter().find(|l| !id.is_empty() && meme(&mot(&l["Id"]), id)) else { return Plan::default() };
    plan_de(l, services_lanceurs(config), pc::service_en_marche(&mot(&l["Pilote"])) == Some(true))
}
fn plan_de(l: &Value, services: Vec<ServiceLanceur>, pilote: bool) -> Plan {
    let (nom, id) = (mot(&l["Nom"]), mot(&l["Id"]));
    let mut p = Plan { arreter: services.iter().filter(|s| s.en_marche && !s.partage && !meme(&s.lanceur, &id)).cloned().collect(), ..Default::default() };
    p.alertes = services.iter().filter(|s| meme(&s.lanceur, &id) && s.coupe).map(|s| tf("%1 est désactivé dans Windows : %2 risque de ne pas démarrer.", &[&s.affichage, &nom])).collect();
    let voulus: Vec<&ServiceLanceur> = services.iter().filter(|s| dans(&l["Demarrer"], &s.nom)).collect();
    if vrai(&l["Pilote"]) && !voulus.is_empty() && !pilote {
        p.alertes.push(tf("Le pilote anti-triche de %1 n'est pas chargé : le jeu demandera un redémarrage du PC.", &[&nom]));
    } else {
        p.demarrer = voulus.into_iter().filter(|s| !s.en_marche && !s.coupe).cloned().collect();
    }
    p.nom = nom;
    p
}

// ------------------------------------------------------------------- Bilan ------

/// Ce qui a été fait. Mêmes mots que la 1.11.3 :
/// applis et tâches : fermee, forcee, gardee, revenue, refus, echec, rouverte, dejaouverte, laissee, introuvable ;
/// services : pause, revenu, reste, refus, demarre, relance, plustard, echec. Pour un même nom, le dernier résultat compte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fait {
    pub nom: String,
    pub affichage: String,
    pub resultat: String,
    pub detail: String,
    pub mo: i64,
    pub genre: String,
    pub programme: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bilan {
    pub applis: Vec<Fait>,
    pub taches: Vec<Fait>,
    pub services: Vec<Fait>,
    /// La mémoire utilisée avant et après, en Go.
    pub avant: f64,
    pub apres: f64,
    pub erreur: String,
}
fn noter(v: &mut Vec<Fait>, f: Fait) {
    match v.iter_mut().find(|x| x.nom == f.nom) {
        Some(x) => *x = f,
        None => v.push(f),
    }
}
impl Bilan {
    fn appli(&mut self, a: &Ouverte, resultat: &str, detail: &str) {
        let f = Fait { nom: a.nom.clone(), affichage: a.nom.clone(), resultat: resultat.into(), detail: detail.into(), mo: a.mo, ..Default::default() };
        noter(if a.fond() { &mut self.taches } else { &mut self.applis }, f);
    }
    fn tache(&mut self, a: &Autre, resultat: &str, detail: &str) {
        noter(&mut self.taches, Fait { nom: a.nom.clone(), affichage: a.nom.clone(), resultat: resultat.into(), detail: detail.into(), mo: a.mo, ..Default::default() });
    }
    fn service(&mut self, s: &Concerne, resultat: &str, detail: &str) {
        noter(&mut self.services, Fait { nom: s.nom.clone(), affichage: s.affichage.clone(), resultat: resultat.into(), detail: detail.into(), mo: s.mo, genre: s.genre.clone(), programme: s.programme.clone() });
    }
    pub fn json(&self) -> Value {
        let l = |v: &[Fait]| v.iter().map(|f| json!({ "Nom": f.nom, "Affichage": f.affichage, "Resultat": f.resultat, "Detail": f.detail, "Mo": f.mo, "Type": f.genre, "Programme": f.programme })).collect::<Vec<_>>();
        json!({ "Applis": l(&self.applis), "Taches": l(&self.taches), "Services": l(&self.services), "Avant": self.avant, "Apres": self.apres, "Erreur": self.erreur })
    }
    pub fn de(v: &Value) -> Bilan {
        let l = |k: &str| liste(&v[k]).into_iter().map(|f| Fait { nom: mot(&f["Nom"]), affichage: mot(&f["Affichage"]), resultat: mot(&f["Resultat"]), detail: mot(&f["Detail"]), mo: f["Mo"].as_i64().unwrap_or(0), genre: mot(&f["Type"]), programme: mot(&f["Programme"]) }).collect();
        Bilan { applis: l("Applis"), taches: l("Taches"), services: l("Services"), avant: v["Avant"].as_f64().unwrap_or(0.0), apres: v["Apres"].as_f64().unwrap_or(0.0), erreur: mot(&v["Erreur"]) }
    }
}
fn memoire() -> f64 {
    use windows::Win32::System::SystemInformation::*;
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    ((m.ullTotalPhys - m.ullAvailPhys) as f64 / 1073741824.0 * 10.0).round() / 10.0
}

// -------------------------------------------------------------------- État ------

/// `etat.json` : ce que le mode Jeu a fermé et mis en pause.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suspendu {
    pub meme_demarrage: bool,
    pub services: Vec<Value>,
    pub applis: Vec<Value>,
}
pub fn suspendu(d: &Dossier) -> Option<Suspendu> {
    lire_suspendu(d).ok().flatten()
}
/// Une erreur : le fichier est là, mais un autre programme le tient. Ce qu'il dit de relancer ne doit pas être oublié.
fn lire_suspendu(d: &Dossier) -> Rendu<Option<Suspendu>> {
    let f = d.0.join("etat.json");
    let v = match lire_garde(&f) {
        Lu::Absent => return Ok(None),
        Lu::Occupe => return Err(occupe(&f)),
        Lu::Abime => Value::Null,
        Lu::Voici(v) => v,
    };
    let Some(quand) = secondes(&mot(&v["Demarrage"])) else {
        // Abîmé par un arrêt brusque du PC : sans ça, le mode Jeu ne se lancerait plus.
        let _ = std::fs::rename(&f, d.0.join("etat.json.abime"));
        return Ok(None);
    };
    let l = |k: &str| liste(&v[k]).into_iter().filter(|x| vrai(x)).cloned().collect();
    Ok(Some(Suspendu { meme_demarrage: (quand - demarrage()).abs() < 300, services: l("Services"), applis: l("Applis") }))
}
/// Fusionne avec l'état d'avant : passer deux fois en mode Jeu ne perd rien.
fn suspendre(d: &Dossier, services: &[Concerne], applis: Vec<Value>) -> Rendu<()> {
    let mut s: Vec<Value> = services.iter().map(|s| json!({ "Nom": s.nom, "Modele": s.modele, "Affichage": s.affichage, "Type": s.genre, "Programme": s.programme })).collect();
    let mut a = applis;
    if let Some(avant) = lire_suspendu(d)? {
        if avant.meme_demarrage {
            s.retain(|x| !avant.services.iter().any(|y| y["Modele"] == x["Modele"]));
            s = avant.services.into_iter().chain(s).collect();
        }
        let gardees: Vec<Value> = avant.applis.into_iter().filter(|x| !a.iter().any(|y| y["Nom"] == x["Nom"])).collect();
        a = gardees.into_iter().chain(a).collect();
    }
    // Poussé jusqu'au disque avant de prendre la place de l'ancien : un écran bleu en plein jeu ne fait pas perdre les applis à rouvrir.
    ecrire_json(&d.0.join("etat.json"), &json!({ "Demarrage": crate::moteur::date_utc(demarrage()), "Services": s, "Applis": a })).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ Fermer ------

fn vivants(v: &[(u32, i64)]) -> Vec<(u32, i64)> {
    let tous = programmes();
    v.iter().filter(|x| tous.iter().any(|p| p.pid == x.0 && p.ne == x.1)).copied().collect()
}
fn attendre(v: &[(u32, i64)], secondes: u64) -> Vec<(u32, i64)> {
    let fin = Instant::now() + Duration::from_secs(secondes);
    loop {
        let r = vivants(v);
        if r.is_empty() || Instant::now() >= fin {
            return r;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// La même demande que lors d'un arrêt de Windows : les applis enregistrent leur session. Faux si l'une refuse (travail non enregistré).
fn demander(pids: &[u32]) -> bool {
    const FERMER: LPARAM = LPARAM(1); // ENDSESSION_CLOSEAPP
    let f: Vec<HWND> = fenetres().into_iter().filter(|x| pids.contains(&x.1)).map(|x| x.0).collect();
    for h in &f {
        let mut r = 1usize;
        let recu = unsafe { SendMessageTimeoutW(*h, WM_QUERYENDSESSION, WPARAM(0), FERMER, SMTO_ABORTIFHUNG, 3000, Some(&mut r)) };
        if recu.0 != 0 && r == 0 {
            return false;
        }
    }
    for h in &f {
        unsafe { SendMessageTimeoutW(*h, WM_ENDSESSION, WPARAM(1), FERMER, SMTO_ABORTIFHUNG, 3000, None) };
    }
    true
}
/// Rend « fermee », « forcee », « refus » ou « echec ».
fn fermer_programmes(nom: &str, v: &[(u32, i64)], secondes: u64, forcer: bool) -> &'static str {
    let pids: Vec<u32> = v.iter().map(|x| x.0).collect();
    if pc::a_blanc() {
        let _ = effet(&format!("fermer {nom} ({} programmes{})", v.len(), if forcer { "" } else { ", sans forcer" }), || Ok::<_, String>(()));
        FERMES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().extend(pids);
        return "fermee";
    }
    if !demander(&pids) {
        return "refus";
    }
    let restes = attendre(v, secondes);
    if restes.is_empty() {
        return "fermee";
    }
    if !forcer {
        return "refus";
    }
    for (pid, _) in &restes {
        let _ = systeme::Processus { numero: *pid, nom: String::new() }.arreter();
    }
    if attendre(&restes, 1).is_empty() { "forcee" } else { "echec" }
}
const REFUS: &str = "Refuse de se fermer (travail non enregistré ?) : laissé ouvert.";
const ECHEC: &str = "Impossible à fermer.";
fn detail(r: &str) -> &'static str {
    match r {
        "refus" => REFUS,
        "echec" => ECHEC,
        _ => "",
    }
}
fn encore(a: &Ouverte) -> Vec<(u32, i64)> {
    let tous = programmes();
    de_l_appli(&a.config, &tous, ma_session()).into_iter().map(|p| (p.pid, p.ne)).collect()
}
/// N'importe quel programme peut avoir remplacé celui d'un dossier ordinaire, comme Steam : il n'est jamais lancé avec les droits administrateur.
fn dire_de_fermer(chemin: &str, arret: &str) -> Rendu<()> {
    if pc::administrateur() && !toujours_administrateur() { pc::lancer_sans_droits(chemin, arret) } else { systeme::ouvrir(chemin, arret) }
}
fn fermer_appli(a: &Ouverte) -> &'static str {
    let mut v = encore(a);
    if v.is_empty() {
        return "fermee";
    }
    let arret = mot(&a.config["Arret"]);
    if !arret.is_empty() && !a.chemin.is_empty() && !pc::a_blanc() && dire_de_fermer(&a.chemin, &arret).is_ok() {
        // Steam sait se fermer tout seul, proprement.
        let fin = Instant::now() + Duration::from_secs(15);
        while Instant::now() < fin && !v.is_empty() {
            std::thread::sleep(Duration::from_millis(300));
            v = encore(a);
        }
        if v.is_empty() {
            return "fermee";
        }
    }
    // Rien à enregistrer dans les petits programmes qu'on ne rouvre pas : inutile d'attendre.
    fermer_programmes(&a.nom, &v, if a.fond() { 1 } else { 6 }, true)
}
/// Toutes en même temps : la plus lente donne le temps.
fn fermer_applis(v: &[&Ouverte], b: &mut Bilan) {
    let r: Vec<&'static str> = std::thread::scope(|s| {
        let t: Vec<_> = v.iter().map(|a| s.spawn(move || fermer_appli(a))).collect();
        t.into_iter().map(|t| t.join().unwrap_or("echec")).collect()
    });
    for (a, r) in v.iter().zip(r) {
        b.appli(a, r, detail(r));
    }
}
/// Ferme ces applis ou ces lanceurs, sans rien d'autre. Sans autorisation à demander.
pub fn fermer(d: &Dossier, noms: &[String], b: &mut Bilan) {
    if noms.is_empty() {
        return;
    }
    let config = crate::connues::config(d);
    let v = ouvertes(&config, &programmes());
    fermer_applis(&v.iter().filter(|a| noms.contains(&a.nom)).collect::<Vec<_>>(), b);
}

// ---------------------------------------------------- Arrêter des services ------

fn arreter(v: &[Concerne], b: &mut Bilan) {
    let r: Vec<Rendu<bool>> = std::thread::scope(|s| {
        let t: Vec<_> = v.iter().map(|x| s.spawn(move || pc::service_arreter(&x.nom, Duration::from_secs(15)))).collect();
        t.into_iter().map(|t| t.join().unwrap_or_else(|_| Err(String::new()))).collect()
    });
    if !pc::a_blanc() {
        std::thread::sleep(Duration::from_secs(3)); // laisse le temps à Windows de relancer ceux qu'il veut garder
    }
    for (x, r) in v.iter().zip(r) {
        let arrete = pc::service_en_marche(&x.nom) != Some(true);
        match r {
            _ if arrete => b.service(x, "pause", ""),
            Err(e) => b.service(x, "refus", &e),
            Ok(true) => b.service(x, "revenu", ""),
            Ok(false) => b.service(x, "reste", ""),
        }
    }
}
fn regler_lanceur(p: &Plan, b: &mut Bilan) {
    arreter(&en_pause(p), b);
    for s in &p.demarrer {
        let x = du_lanceur(s);
        match pc::service_demarrer(&s.nom, Duration::from_secs(15)) {
            Ok(_) => b.service(&x, "demarre", ""),
            Err(e) => b.service(&x, "refus", &e),
        }
    }
}
fn du_lanceur(s: &ServiceLanceur) -> Concerne {
    Concerne { nom: s.nom.clone(), modele: s.nom.clone(), affichage: s.affichage.clone(), ..Default::default() }
}
fn en_pause(p: &Plan) -> Vec<Concerne> {
    p.arreter.iter().map(du_lanceur).collect()
}

// ----------------------------------------------------- Avec l'autorisation ------

fn noms(v: &Value) -> Vec<String> {
    liste(v).into_iter().map(mot).collect()
}
/// { Fermer : les applis, Taches : les autres programmes, Laisser : les services à laisser, Lanceur }
fn activer(v: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let config = crate::connues::config(d);
    if config["Applis"].is_null() {
        return Err(t("La liste des applis (Config.psd1) contient une erreur de saisie. Corrige-la avec « Modifier la liste », en bas de l'accueil."));
    }
    let (a_fermer, cles, laisser, lanceur) = (noms(&v["Fermer"]), noms(&v["Taches"]), noms(&v["Laisser"]), mot(&v["Lanceur"]));
    let mut b = Bilan { avant: memoire(), ..Default::default() };
    let tous = programmes();
    let presentes = ouvertes(&config, &tous);
    // Pris tout de suite : une fois son appli fermée, on ne saurait plus qui avait ouvert quoi.
    let autres = autres(&config, &presentes, &tous, &d.0);
    let applis: Vec<&Ouverte> = presentes.iter().filter(|a| a_fermer.contains(&a.nom)).collect();
    let taches: Vec<&Autre> = autres.iter().filter(|x| !x.garde && cles.contains(&x.cle)).collect();
    let services: Vec<Concerne> = concernes(&config, &[], &laisser, &tous).into_iter().filter(|s| s.raison.is_empty()).collect();
    let plan = plan(&config, &lanceur);

    // Avant de toucher à quoi que ce soit. Ce qu'une appli avait ouvert, elle le rouvrira elle-même.
    let mut a_rouvrir: Vec<Value> = applis.iter().filter(|a| a.config["Relancer"] != false).map(|a| json!({ "Nom": a.nom, "Processus": a.processus, "Chemin": a.chemin, "Arguments": a.arguments, "Cle": null, "Tache": null })).collect();
    a_rouvrir.extend(taches.iter().filter(|x| x.parent.is_empty()).map(|x| json!({ "Nom": x.nom, "Processus": [x.processus], "Chemin": x.chemin, "Arguments": x.arguments, "Cle": x.cle, "Tache": true })));
    suspendre(d, &services.iter().cloned().chain(en_pause(&plan)).collect::<Vec<_>>(), a_rouvrir)?;

    fermer_applis(&applis, &mut b);
    for a in presentes.iter().filter(|a| !a_fermer.contains(&a.nom)) {
        b.appli(a, "gardee", "");
    }
    let r: Vec<&'static str> = std::thread::scope(|s| {
        // Avec une fenêtre, jamais de force : il y a peut-être un travail à enregistrer.
        let t: Vec<_> = taches.iter().map(|x| s.spawn(move || { let v = vivants(&x.ids); if v.is_empty() { "fermee" } else { fermer_programmes(&x.nom, &v, if x.fenetre { 6 } else { 2 }, !x.fenetre) } })).collect();
        t.into_iter().map(|t| t.join().unwrap_or("echec")).collect()
    });
    for (x, r) in taches.iter().zip(r) {
        b.tache(x, r, detail(r));
    }
    for x in autres.iter().filter(|x| !taches.iter().any(|y| y.cle == x.cle)) {
        b.tache(x, "gardee", "");
    }

    arreter(&services, &mut b);
    // Certains sont relancés pendant que les autres s'arrêtent : on repasse une fois.
    let revenus: Vec<Concerne> = concernes(&config, &[], &laisser, &programmes()).into_iter().filter(|s| s.raison.is_empty()).collect();
    if !revenus.is_empty() {
        suspendre(d, &revenus, vec![])?; // l'un d'eux a pu démarrer après la première fois : il doit être relancé au retour, lui aussi
        arreter(&revenus, &mut b);
    }
    regler_lanceur(&plan, &mut b);

    let est_la = |f: &[Fait], nom: &str| f.iter().any(|x| x.nom == nom && matches!(x.resultat.as_str(), "fermee" | "forcee"));
    for a in applis.iter().filter(|a| !encore(a).is_empty()) {
        if est_la(if a.fond() { &b.taches } else { &b.applis }, &a.nom) {
            b.appli(a, "revenue", "");
        }
    }
    for x in taches.iter().filter(|x| x.parent.is_empty() && ouverte(&x.chemin)) {
        if est_la(&b.taches, &x.nom) {
            b.tache(x, "revenue", "");
        }
    }
    b.apres = memoire();
    raconter(d, &b);
    Ok(b.json())
}
/// Changer de jeu sans refaire tout le mode Jeu : seulement les services des lanceurs.
fn changer_lanceur(v: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let p = plan(&crate::connues::config(d), &mot(v));
    let mut b = Bilan::default();
    if lire_suspendu(d)?.is_some_and(|s| s.meme_demarrage) && !p.arreter.is_empty() {
        suspendre(d, &en_pause(&p), vec![])?; // relancés au retour en Bureautique
    }
    regler_lanceur(&p, &mut b);
    Ok(b.json())
}
fn retrouver(s: &Value) -> Option<String> {
    let (nom, modele) = (mot(&s["Nom"]), mot(&s["Modele"]));
    if pc::service_en_marche(&nom).is_some() {
        return Some(nom);
    }
    // Une autre session : le même service a un autre numéro.
    (nom != modele).then(|| pc::services().into_iter().find(|x| x.nom.to_lowercase().starts_with(&format!("{}_", modele.to_lowercase()))).map(|x| x.nom)).flatten()
}
fn relancer_services(_: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let v: Vec<String> = lire_suspendu(d)?.unwrap_or_default().services.iter().filter_map(retrouver).filter(|n| pc::service_demarrage(n) != Some(pc::Demarrage::Coupe)).collect(); // désactivé entre-temps : il reste coupé
    std::thread::scope(|s| {
        for n in &v {
            s.spawn(move || pc::service_demarrer(n, Duration::from_secs(15)));
        }
    });
    if !pc::a_blanc() {
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(Value::Null)
}
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("mode-jeu", activer), ("mode-lanceur", changer_lanceur), ("mode-services", relancer_services)];

/// `journal.txt` : le compte rendu du dernier passage en mode Jeu, pour comprendre après coup.
fn raconter(d: &Dossier, b: &Bilan) {
    let mut s = format!("\u{feff}{}\r\nMémoire utilisée : {} Go -> {} Go\r\n", date_ici().replace('T', " "), b.avant, b.apres);
    for (titre, v) in [("Applis", &b.applis), ("Tâches", &b.taches), ("Services", &b.services)] {
        s += &format!("\r\n== {titre}\r\n");
        for f in v {
            s += &format!("  {} : {}{}\r\n", f.affichage, f.resultat, if f.detail.is_empty() { String::new() } else { format!(" ({})", f.detail) });
        }
    }
    s += "\r\n== Processus encore ouverts\r\n";
    let services = pc::services();
    let mut p = programmes();
    p.sort_by_key(|p| std::cmp::Reverse(p.octets));
    for p in p {
        let de: Vec<&str> = services.iter().filter(|s| s.en_marche && s.pid == p.pid).map(|s| s.nom.as_str()).collect();
        s += &format!("  {:>6} Mo  {}{}\r\n", mo(p.octets), p.nom, if de.is_empty() { String::new() } else { format!("  [{}]", de.join(", ")) });
    }
    let _ = std::fs::write(d.0.join("journal.txt"), s);
}

// --------------------------------------------------------------- Le retour ------

/// Un programme de ce chemin tourne.
fn ouverte(exe: &str) -> bool {
    let nom = Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    !exe.is_empty() && programmes().iter().any(|p| meme(&p.nom, &nom) && meme(&chemin(p.pid), exe))
}
/// Une appli du Store se lance par son identifiant, pas par son .exe : « Claude_pzs8sxrjxfjjc!Claude ».
fn du_store(exe: &str) -> Option<std::result::Result<String, ()>> {
    let bas = exe.to_lowercase();
    let i = bas.find("\\windowsapps\\")? + "\\windowsapps\\".len();
    let dossier = exe.get(i..)?.split('\\').next()?;
    let (nom, id) = (dossier.split('_').next()?, dossier.rsplit_once("__")?.1);
    Some(identifiants(&format!("{nom}_{id}")).into_iter().next().ok_or(()))
}
fn identifiants(famille: &str) -> Vec<String> {
    use windows::Win32::Storage::Packaging::Appx::*;
    let f = HSTRING::from(famille);
    let mut v = vec![];
    unsafe {
        let (mut n, mut l) = (0, 0);
        let _ = GetPackagesByPackageFamily(&f, &mut n, None, &mut l, None);
        if n == 0 {
            return v;
        }
        let (mut complets, mut o) = (vec![PWSTR::null(); n as usize], vec![0u16; l as usize + 1]);
        if GetPackagesByPackageFamily(&f, &mut n, Some(complets.as_mut_ptr()), &mut l, Some(PWSTR(o.as_mut_ptr()))).is_err() {
            return v;
        }
        for c in complets.iter().take(n as usize) {
            let mut r = std::ptr::null_mut();
            if OpenPackageInfoByFullName(PCWSTR(c.0), None, &mut r).is_err() {
                continue;
            }
            let (mut taille, mut combien) = (0, 0);
            let _ = GetPackageApplicationIds(r, &mut taille, None, Some(&mut combien));
            let mut o = vec![0u64; taille as usize / 8 + 1];
            if taille > 0 && GetPackageApplicationIds(r, &mut taille, Some(o.as_mut_ptr() as _), Some(&mut combien)).is_ok() {
                let p = o.as_ptr() as *const PWSTR;
                v.extend((0..combien as usize).filter_map(|i| (*p.add(i)).to_string().ok()));
            }
            let _ = ClosePackageInfo(r);
        }
    }
    v
}
fn rouvrir(a: &Value, b: &mut Bilan) {
    let (nom, exe) = (mot(&a["Nom"]), mot(&a["Chemin"]));
    let mut noter_ = |resultat: &str, detail: String| {
        let f = Fait { nom: nom.clone(), affichage: nom.clone(), resultat: resultat.into(), detail, ..Default::default() };
        noter(if vrai(&a["Tache"]) { &mut b.taches } else { &mut b.applis }, f);
    };
    if ouverte(&exe) {
        return noter_("dejaouverte", String::new());
    }
    let fait = match du_store(&exe) {
        Some(Err(())) => Err("Pas rouvert : introuvable, à rouvrir à la main.".to_string()),
        Some(Ok(id)) => effet(&format!("rouvrir {nom} ({id})"), || systeme::ouvrir(&format!("shell:AppsFolder\\{id}"), "")),
        None if Path::new(&exe).is_file() => effet(&format!("rouvrir {nom}"), || lancer(&exe, &mot(&a["Arguments"]))),
        None => Err("Pas rouvert : introuvable (mise à jour ?), à rouvrir à la main.".into()),
    };
    if let (true, Some(f)) = (pc::a_blanc(), FERMES.lock().unwrap_or_else(|e| e.into_inner()).as_mut()) {
        f.retain(|p| !meme(&chemin(*p), &exe));
    }
    match fait {
        Ok(()) => noter_("rouverte", String::new()),
        Err(e) => noter_("introuvable", e),
    }
}
/// Dans son propre dossier, comme un double clic.
fn lancer(exe: &str, arguments: &str) -> std::result::Result<(), String> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    let ou = Path::new(exe).parent().map(|p| p.display().to_string()).unwrap_or_default();
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(exe), &HSTRING::from(arguments), &HSTRING::from(ou), SW_SHOWNORMAL) };
    if r.0 as usize > 32 { Ok(()) } else { Err(Error::from_thread().message()) }
}
/// Le compte Administrateur d'origine de Windows, ou un PC sans contrôle de compte : tout s'y lance en administrateur, il n'y a pas d'autre façon.
fn toujours_administrateur() -> bool {
    const S: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System";
    pc::lire_nombre(S, "EnableLUA") == Some(0) || (pc::sid().ends_with("-500") && pc::lire_nombre(S, "FilterAdministratorToken") != Some(1))
}
/// Relance les services et rouvre les applis choisies, puis ferme les lanceurs choisis. À lancer à part. `None` : il n'y avait rien à remettre.
pub fn restaurer(d: &Dossier, a_rouvrir: &[String], a_fermer: &[String], suivre: &mut dyn FnMut(Option<Value>)) -> Option<Bilan> {
    let etat = match lire_suspendu(d) {
        Ok(e) => e?,
        Err(erreur) => return Some(Bilan { erreur, ..Default::default() }),
    };
    let mut b = Bilan::default();
    if pc::administrateur() && !toujours_administrateur() {
        // Sinon les applis seraient rouvertes avec les droits administrateur.
        b.erreur = t("Ouvre Opti Monor par un double-clic normal, pas en tant qu'administrateur. Rien n'a été changé.");
        return Some(b);
    }
    if etat.meme_demarrage && !etat.services.is_empty() {
        if let Err(e) = crate::admin::demander("mode-services", Value::Null, d, suivre) {
            b.erreur = e;
            return Some(b);
        }
        for s in &etat.services {
            let Some(nom) = retrouver(s) else { continue };
            let depart = pc::service_demarrage(&nom);
            if depart == Some(pc::Demarrage::Coupe) {
                continue;
            }
            let x = Concerne { affichage: pc::service_nom_affiche(&nom).unwrap_or_else(|| mot(&s["Affichage"])), genre: mot(&s["Type"]), programme: mot(&s["Programme"]), nom, ..Default::default() };
            let r = if pc::service_en_marche(&x.nom) == Some(true) { "relance" } else if matches!(depart, Some(pc::Demarrage::Auto | pc::Demarrage::AutoDiffere)) { "echec" } else { "plustard" };
            b.service(&x, r, "");
        }
    }
    for a in &etat.applis {
        let nom = mot(&a["Nom"]);
        if a_rouvrir.contains(&nom) {
            rouvrir(a, &mut b);
        } else if !ouverte(&mot(&a["Chemin"])) {
            noter(if vrai(&a["Tache"]) { &mut b.taches } else { &mut b.applis }, Fait { affichage: nom.clone(), nom, resultat: "laissee".into(), ..Default::default() });
        }
    }
    fermer(d, a_fermer, &mut b);
    // Même si un service n'est pas reparti : c'est dit dans le bilan. Sinon l'application se croirait encore en mode Jeu.
    let _ = std::fs::remove_file(d.0.join("etat.json"));
    Some(b)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn lire_ce_qui_tourne() {
        let v = programmes();
        let moi = v.iter().find(|p| p.pid == std::process::id()).expect("ce programme");
        assert!(v.len() > 20 && moi.octets > 1 << 20 && moi.session == ma_session() && chemin(moi.pid).to_lowercase().contains(&moi.nom.to_lowercase()) && !commande(moi.pid).is_empty());
    }
    #[test]
    fn arguments() {
        assert_eq!(arguments_de("\"C:\\A b\\x.exe\" --un \"d e\"", "C:\\A b\\x.exe"), "--un \"d e\"");
        assert_eq!(arguments_de("C:\\A b\\x.exe --un", "c:\\a b\\X.exe"), "--un");
        assert_eq!(arguments_de("x.exe -a -b", "C:\\x.exe"), "-a -b");
        assert_eq!(arguments_de("\"x.exe\"", "C:\\x.exe"), "");
        assert_eq!(du_store("C:\\Program Files\\Autre\\x.exe"), None);
    }
    #[test]
    fn plan_d_un_lanceur() {
        crate::langue::forcer(None);
        let s = |nom: &str, lanceur: &str, en_marche, partage, coupe| ServiceLanceur { nom: nom.into(), affichage: nom.into(), lanceur: lanceur.into(), en_marche, partage, coupe };
        let v = vec![s("EpicA", "Epic", true, false, false), s("EasyAntiCheat", "Epic", true, true, false), s("vgc", "Riot", false, false, false), s("Steam", "Steam", true, false, false)];
        let riot = json!({ "Id": "Riot", "Nom": "Riot", "Demarrer": ["vgc"], "Pilote": "vgk" });
        let nom = |v: &[ServiceLanceur]| v.iter().map(|s| s.nom.clone()).collect::<Vec<_>>().join(" ");
        let p = plan_de(&riot, v.clone(), true);
        assert_eq!((nom(&p.arreter), nom(&p.demarrer), p.alertes.len()), ("EpicA Steam".into(), "vgc".into(), 0));
        let p = plan_de(&riot, v, false);
        assert_eq!((nom(&p.demarrer), p.alertes), (String::new(), vec!["Le pilote anti-triche de Riot n'est pas chargé : le jeu demandera un redémarrage du PC.".to_string()]));
    }
    #[test]
    fn ce_qui_attend_le_retour() {
        let d = Dossier(std::env::temp_dir().join(format!("opti-jeu-{}", std::process::id())));
        std::fs::create_dir_all(&d.0).unwrap();
        let s = |n: &str| Concerne { nom: n.into(), modele: n.into(), ..Default::default() };
        suspendre(&d, &[s("A")], vec![json!({ "Nom": "Brave", "Chemin": "1" })]).unwrap();
        suspendre(&d, &[s("A"), s("B")], vec![json!({ "Nom": "Brave", "Chemin": "2" }), json!({ "Nom": "Edge" })]).unwrap();
        let e = suspendu(&d).unwrap();
        assert!(e.meme_demarrage && e.services.len() == 2 && e.applis.len() == 2 && e.applis[0]["Chemin"] == "2");
        // Tenu par un autre programme : rien n'est oublié.
        use std::os::windows::fs::OpenOptionsExt;
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.0.join("etat.json")).unwrap();
        assert!(suspendre(&d, &[s("C")], vec![]).unwrap_err().contains("etat.json"));
        assert!(!restaurer(&d, &[], &[], &mut |_| {}).unwrap().erreur.is_empty());
        drop(tenu);
        assert_eq!(suspendu(&d), Some(e));
        std::fs::write(d.0.join("etat.json"), "{abc").unwrap();
        assert!(suspendu(&d).is_none() && d.0.join("etat.json.abime").is_file() && !d.0.join("etat.json").exists());
        std::fs::remove_dir_all(&d.0).unwrap();
    }
}
