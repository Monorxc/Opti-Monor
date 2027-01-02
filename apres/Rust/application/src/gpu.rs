//! La carte graphique : laquelle sert, ce que Windows en sait (ReBAR, HAGS), et les réglages de son pilote. Même logique que MisesAJour.ps1, Systeme.cs et Carte.exe, dans la version normale.
//!   AMD    : ADLX, l'interface officielle du pilote (amdadlx64.dll, installée avec lui)
//!   NVIDIA : NVAPI, l'interface officielle du pilote (nvapi64.dll, installée avec lui)
//! Le pilote est interrogé par Opti Monor relancé à part (`--carte`) : s'il plante, la fenêtre reste ouverte. Ce programme à part répond en français, `lire` traduit.
use crate::donnees::{effet, Value};
use crate::langue::{lire as traduire, t, tf};
use crate::pc::{self, Rendu};
use crate::pilote_carte::{adlx, nvapi};
pub use crate::pilote_carte::{Reglage, Taille};
use serde_json::json;
use std::ffi::c_void;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::System::LibraryLoader::*;

// ------------------------------------------------------------- Ce que Windows sait ------

/// La carte qui sert aux jeux.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carte {
    /// « AMD », « NVIDIA » ou « Autre ».
    pub marque: &'static str,
    pub nom: String,
    /// En octets.
    pub memoire: u64,
    /// AMD : le numéro du logiciel (26.12.1). NVIDIA : 560.94. Sinon celle de Windows.
    pub version: String,
    /// Un circuit Vega, que les derniers pilotes d'AMD ne suivent plus.
    pub vega: bool,
}
/// Une carte en marche, pour les conseils.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Branchee {
    pub nom: String,
    /// « AMD », « NVIDIA », « Intel » ou « Autre ».
    pub marque: &'static str,
    /// En Mo.
    pub memoire: u64,
    /// La plus grande partie de sa mémoire que le processeur voit d'un bloc, en Mo.
    pub visible: u64,
}
impl Branchee {
    /// Avec ReBAR, le processeur voit toute la mémoire de la carte. Sans, il n'en voit que 256 Mo à la fois.
    pub fn rebar(&self) -> bool {
        self.visible >= self.memoire / 2
    }
}
/// Lu une fois par l'onglet Carte graphique, et partagé : `e.lu::<gpu::Materiel>()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Materiel {
    pub carte: Option<Carte>,
    pub cartes: Vec<Branchee>,
    /// La planification graphique à accélération matérielle.
    pub hags_possible: bool,
    pub hags: bool,
    /// Le logiciel du fabricant, s'il est installé : son nom et son fichier.
    pub logiciel: Option<(&'static str, String)>,
}
impl Materiel {
    pub fn marque(&self) -> &'static str {
        self.carte.as_ref().map_or("", |c| c.marque)
    }
}
/// Quelques centièmes de seconde, sans aucun droit.
pub fn lire() -> Materiel {
    let (hags_possible, hags) = hags();
    let mut m = Materiel { carte: carte(), cartes: branchees(), hags_possible, hags, logiciel: None };
    if let Some(f) = faux() {
        let marque = ["AMD", "NVIDIA"].into_iter().find(|m| f["carte"]["marque"] == *m).unwrap_or("Autre");
        m.carte = f["carte"].is_object().then(|| Carte { marque, nom: crate::donnees::mot(&f["carte"]["nom"]), ..Default::default() });
    }
    m.logiciel = logiciel(m.marque());
    m
}
fn logiciel(marque: &str) -> Option<(&'static str, String)> {
    let programmes = pc::etendre("%ProgramFiles%");
    let v = match marque {
        "AMD" => vec![("AMD Software", format!("{programmes}\\AMD\\CNext\\CNext\\RadeonSoftware.exe"))],
        "NVIDIA" => vec![("NVIDIA App", format!("{programmes}\\NVIDIA Corporation\\NVIDIA App\\CEF\\NVIDIA App.exe")), ("Panneau NVIDIA", pc::systeme32("nvcplui.exe"))],
        _ => vec![],
    };
    v.into_iter().find(|l| std::path::Path::new(&l.1).is_file())
}

const CLASSE: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
/// Ce que le registre garde d'une carte, même retirée.
#[derive(Clone, Debug, Default)]
struct Fiche {
    cle: String,
    nom: String,
    /// `PCI\VEN_1002&DEV_7550…`
    id: String,
    memoire: u64,
    logiciel: String,
    pilote: String,
}
impl Fiche {
    fn marque(&self) -> &'static str {
        let id = self.id.to_uppercase();
        if id.contains("VEN_10DE") { "NVIDIA" } else if id.contains("VEN_1002") { "AMD" } else { "Autre" }
    }
    /// Chez Intel, ce sont les Arc A et B (A770, B580) ; « Arc 140V » est intégré.
    fn dediee(&self) -> bool {
        self.marque() != "Autre" || arc(&self.nom)
    }
    /// NVIDIA : les cinq derniers chiffres de la version de Windows. 32.0.15.6094 est la 560.94, et 32.0.16.142 la 601.42 (Windows enlève les zéros).
    fn version(&self) -> String {
        let v: Vec<u64> = self.pilote.split('.').filter_map(|x| x.parse().ok()).collect();
        match (self.marque(), v.as_slice()) {
            ("AMD", _) => self.logiciel.clone(),
            ("NVIDIA", [_, _, c, d]) => {
                let n = c % 10 * 10000 + d;
                format!("{}.{:02}", n / 100, n % 100)
            }
            _ => self.pilote.clone(),
        }
    }
}
/// « Intel(R) Arc(TM) A770 Graphics », pas « Intel(R) Arc(TM) 140V ».
fn arc(nom: &str) -> bool {
    let mots: Vec<&str> = nom.split([' ', '(', ')']).filter(|m| !m.is_empty()).collect();
    let Some(i) = mots.iter().position(|m| m.eq_ignore_ascii_case("Arc")) else { return false };
    mots[i + 1..].iter().any(|m| m.len() >= 4 && m.is_char_boundary(1) && matches!(&m[..1], "A" | "B" | "a" | "b") && m[1..].chars().take(3).all(|c| c.is_ascii_digit()))
}
fn octets(v: Option<pc::Reg>) -> u64 {
    match v {
        Some(pc::Reg::Octets(o)) => o.first_chunk::<8>().map_or(0, |x| u64::from_le_bytes(*x)),
        Some(v) => v.nombre().unwrap_or(0).max(0) as u64,
        None => 0,
    }
}
fn fiches() -> Vec<Fiche> {
    pc::cles(CLASSE)
        .into_iter()
        .filter(|k| k.starts_with('0'))
        .map(|k| {
            let c = format!("{CLASSE}\\{k}");
            let texte = |n: &str| pc::lire_texte(&c, n);
            Fiche { nom: texte("DriverDesc"), id: texte("MatchingDeviceId"), memoire: octets(pc::lire(&c, "HardwareInformation.qwMemorySize")), logiciel: texte("RadeonSoftwareVersion"), pilote: texte("DriverVersion"), cle: k }
        })
        .collect()
}
/// La carte de jeu : une carte dédiée passe avant le circuit intégré au processeur, puis la plus grosse. Windows garde la fiche d'une carte retirée : celle qui est là passe devant.
fn choisir(mut v: Vec<Fiche>, presente: impl Fn(&Fiche) -> bool) -> Option<Fiche> {
    v.retain(|f| !f.nom.is_empty() && f.id.to_uppercase().starts_with("PCI\\"));
    v.sort_by_key(|f| std::cmp::Reverse((f.dediee(), f.memoire)));
    let n = if v.len() > 1 { v.iter().position(presente).unwrap_or(0) } else { 0 };
    (n < v.len()).then(|| v.swap_remove(n))
}
fn carte() -> Option<Carte> {
    // Deux façons de savoir si elle est encore là : la liste des cartes qui affichent, ou celle des périphériques, pour la carte d'un portable qui calcule sans être reliée à un écran.
    let affichees = affichees();
    let presentes: Vec<String> = appareils().iter().map(|id| pc::lire_texte(&format!("{ENUM}\\{id}"), "Driver")).filter_map(|d| d.rsplit('\\').next().map(String::from)).collect();
    let f = choisir(fiches(), |f| affichees.iter().any(|a| a.eq_ignore_ascii_case(&f.id)) || presentes.contains(&f.cle))?;
    let id = f.id.to_uppercase();
    let vega = ["15D8", "15DD", "15E7", "1636", "1638", "164C"].iter().any(|d| id.contains(&format!("DEV_{d}")));
    Some(Carte { marque: f.marque(), memoire: f.memoire, version: f.version(), vega, nom: f.nom })
}
const ENUM: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Enum";
fn affichees() -> Vec<String> {
    let liste = "HKLM:\\HARDWARE\\DEVICEMAP\\VIDEO";
    pc::noms(liste)
        .iter()
        .map(|n| pc::lire_texte(liste, n))
        .filter(|ou| ou.ends_with("\\0000"))
        .filter_map(|ou| ou.get(..18).filter(|d| d.eq_ignore_ascii_case("\\Registry\\Machine\\")).map(|_| pc::lire_texte(&format!("HKLM:\\{}", &ou[18..]), "MatchingDeviceId")))
        .filter(|s| !s.is_empty())
        .collect()
}
/// Les cartes graphiques branchées, désactivées comprises.
fn appareils() -> Vec<String> {
    let classe = w!("{4d36e968-e325-11ce-bfc1-08002be10318}");
    let options = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    let mut n = 0;
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut n, classe, options) != CR_SUCCESS {
            return vec![];
        }
        let mut u = vec![0u16; n as usize];
        if CM_Get_Device_ID_ListW(classe, &mut u, options) != CR_SUCCESS {
            return vec![];
        }
        u.split(|c| *c == 0).filter(|x| !x.is_empty()).map(String::from_utf16_lossy).collect()
    }
}
fn branchees() -> Vec<Branchee> {
    let mut v = vec![];
    for id in appareils() {
        let grand = id.to_uppercase();
        let (mut noeud, mut etat, mut probleme) = (0, CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0));
        unsafe {
            if !grand.starts_with("PCI\\") || CM_Locate_DevNodeW(&mut noeud, &HSTRING::from(&id), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
                continue;
            }
            // Désactivée ou en panne.
            if CM_Get_DevNode_Status(&mut etat, &mut probleme, noeud, 0) == CR_SUCCESS && etat.0 & DN_HAS_PROBLEM.0 != 0 {
                continue;
            }
        }
        let cle = format!("HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{}", pc::lire_texte(&format!("{ENUM}\\{id}"), "Driver"));
        if !pc::existe(&cle) {
            continue;
        }
        let marque = [("VEN_1002", "AMD"), ("VEN_10DE", "NVIDIA"), ("VEN_8086", "Intel")].into_iter().find(|m| grand.contains(m.0)).map_or("Autre", |m| m.1);
        v.push(Branchee { nom: pc::lire_texte(&cle, "DriverDesc"), marque, memoire: octets(pc::lire(&cle, "HardwareInformation.qwMemorySize")) >> 20, visible: plus_grande_plage(noeud) >> 20 });
    }
    v
}
/// Le plus grand morceau de mémoire que Windows a donné à cette carte.
fn plus_grande_plage(noeud: u32) -> u64 {
    let mut grande = 0;
    unsafe {
        let mut conf = 0usize;
        // ALLOC_LOG_CONF : ce que Windows lui a vraiment attribué.
        if CM_Get_First_Log_Conf(Some(&mut conf), noeud, CM_LOG_CONF(2)) != CR_SUCCESS {
            return 0;
        }
        // Mémoire, puis grande mémoire (au-delà de 4 Go).
        for genre in [1, 7] {
            let mut ici = conf;
            loop {
                let (mut suivant, mut trouve) = (0usize, CM_RESTYPE(0));
                if CM_Get_Next_Res_Des(&mut suivant, ici, CM_RESTYPE(genre), Some(&mut trouve), 0) != CR_SUCCESS {
                    break;
                }
                if ici != conf {
                    let _ = CM_Free_Res_Des_Handle(ici);
                }
                ici = suivant;
                let mut taille = 0;
                if CM_Get_Res_Des_Data_Size(&mut taille, ici, 0) != CR_SUCCESS || taille < 24 {
                    continue;
                }
                let mut b = vec![0u64; (taille as usize).div_ceil(8)];
                if CM_Get_Res_Des_Data(ici, b.as_mut_ptr().cast(), taille, 0) == CR_SUCCESS && b[2] > b[1] {
                    grande = grande.max(b[2] - b[1] + 1);
                }
            }
            if ici != conf {
                let _ = CM_Free_Res_Des_Handle(ici);
            }
        }
        let _ = CM_Free_Log_Conf_Handle(conf);
    }
    grande
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Adaptateur {
    poignee: u32,
    luid: [u32; 2],
    sources: u32,
    precis: i32,
}
#[repr(C)]
struct ListeAdaptateurs {
    nombre: u32,
    cartes: *mut Adaptateur,
}
#[repr(C)]
struct DemandeAdaptateur {
    carte: u32,
    genre: i32,
    donnees: *mut c_void,
    taille: u32,
}
/// Possible, et active. Ces fonctions manquent à un Windows trop ancien : elles sont cherchées, pas exigées.
fn hags() -> (bool, bool) {
    unsafe {
        let Ok(m) = LoadLibraryExW(w!("gdi32.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return (false, false) };
        let (Some(lister), Some(demander), Some(fermer)) = (GetProcAddress(m, s!("D3DKMTEnumAdapters2")), GetProcAddress(m, s!("D3DKMTQueryAdapterInfo")), GetProcAddress(m, s!("D3DKMTCloseAdapter"))) else { return (false, false) };
        let lister: unsafe extern "system" fn(*mut ListeAdaptateurs) -> i32 = std::mem::transmute(lister);
        let demander: unsafe extern "system" fn(*mut DemandeAdaptateur) -> i32 = std::mem::transmute(demander);
        let fermer: unsafe extern "system" fn(*mut u32) -> i32 = std::mem::transmute(fermer);
        let mut l = ListeAdaptateurs { nombre: 0, cartes: std::ptr::null_mut() };
        if lister(&mut l) != 0 || l.nombre == 0 {
            return (false, false);
        }
        let mut v = vec![Adaptateur::default(); l.nombre as usize];
        l.cartes = v.as_mut_ptr();
        if lister(&mut l) != 0 {
            return (false, false);
        }
        let mut r = (false, false);
        for a in v.iter_mut().take(l.nombre as usize) {
            let mut bits = 0u32;
            // 70 : KMTQAITYPE_WDDM_2_7_CAPS
            let mut d = DemandeAdaptateur { carte: a.poignee, genre: 70, donnees: (&raw mut bits).cast(), taille: 4 };
            if demander(&mut d) == 0 {
                r = (r.0 || bits & 1 != 0, r.1 || bits & 2 != 0);
            }
            fermer(&mut a.poignee);
        }
        r
    }
}

// --------------------------------------------------------- Les réglages du pilote ------

/// Pendant un essai, les réglages changés « pour de faux ».
static CHANGES: Mutex<Vec<(String, i64)>> = Mutex::new(vec![]);
static AJOUTS: Mutex<Option<Vec<Taille>>> = Mutex::new(None);
/// Pendant un essai, une autre carte que celle du PC : `faux-carte.json`, à côté du programme d'essai.
fn faux() -> Option<Value> {
    if !pc::a_blanc() {
        return None;
    }
    crate::donnees::lire_json(&std::env::current_exe().ok()?.with_file_name("faux-carte.json"))
}

/// Interroge le pilote par le programme à part.
fn pilote(args: &[&str]) -> Rendu<Value> {
    let sujet = t("Le pilote de la carte graphique");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut tout = vec!["--carte"];
    tout.extend(args);
    let s = pc::commande(&exe.display().to_string(), &tout, 6).map_err(|_| tf("%1 ne répond pas.", &[&sujet]))?;
    if s.code == 1 && !s.texte.trim().is_empty() {
        return Err(traduire(s.texte.trim()));
    }
    // Arrêté brusquement : le pilote l'a fait planter.
    serde_json::from_str(s.texte.trim()).ok().filter(|_| s.code == 0).ok_or_else(|| tf("%1 a eu un problème. Redémarre le PC puis réessaie.", &[&sujet]))
}
/// `marque` : « AMD » ou « NVIDIA ».
pub fn reglages(marque: &str) -> Rendu<Vec<Reglage>> {
    let v = match faux() {
        Some(f) if f["erreur"].is_string() => return Err(traduire(f["erreur"].as_str().unwrap_or(""))),
        Some(f) => f["reglages"].clone(),
        None => pilote(&["lire", marque])?,
    };
    let n = |x: &Value| x.as_i64().unwrap_or(0);
    let mut v: Vec<Reglage> = crate::donnees::liste(&v).into_iter().map(|r| Reglage { cle: crate::donnees::mot(&r[0]), possible: r[1] == true, valeur: n(&r[2]), mini: n(&r[3]), maxi: n(&r[4]) }).collect();
    if pc::a_blanc() {
        for (cle, x) in CHANGES.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            v.iter_mut().filter(|r| r.cle == *cle && r.possible).for_each(|r| r.valeur = *x);
        }
    }
    Ok(v)
}
pub fn regler(marque: &str, cle: &str, valeur: i64) -> Rendu<()> {
    let r = effet(&format!("carte {marque} {cle} {valeur}"), || pilote(&["regler", marque, cle, &valeur.to_string()]).map(|_| ()));
    if pc::a_blanc() {
        CHANGES.lock().unwrap_or_else(|e| e.into_inner()).push((cle.into(), valeur));
    }
    r
}

fn tailles(v: &Value) -> Vec<Taille> {
    let n = |x: &Value| x.as_i64().unwrap_or(0) as i32;
    crate::donnees::liste(v).into_iter().map(|r| (n(&r[0]), n(&r[1]), n(&r[2]))).collect()
}
/// Les résolutions sur mesure que le pilote AMD garde pour cet écran.
pub fn sur_mesure(edid: &str) -> Rendu<Vec<Taille>> {
    let lire = || match faux() {
        Some(f) => Ok(tailles(&f["sur_mesure"])),
        None => pilote(&["resolutions", edid]).map(|v| tailles(&v)),
    };
    if !pc::a_blanc() {
        return lire();
    }
    let mut a = AJOUTS.lock().unwrap_or_else(|e| e.into_inner());
    if a.is_none() {
        *a = Some(lire()?);
    }
    Ok(a.clone().unwrap_or_default())
}
/// Le pilote ajoute la résolution à la liste de Windows, ou l'enlève. L'image, elle, ne change pas encore.
pub fn sur_mesure_changer(edid: &str, t: Taille, ajout: bool) -> Rendu<()> {
    let quoi = if ajout { "creer" } else { "enlever" };
    let r = effet(&format!("resolution {quoi} {}x{} {}", t.0, t.1, t.2), || pilote(&[quoi, edid, &t.0.to_string(), &t.1.to_string(), &t.2.to_string()]).map(|_| ()));
    if pc::a_blanc() {
        let mut a = AJOUTS.lock().unwrap_or_else(|e| e.into_inner());
        let v = a.get_or_insert_default();
        v.retain(|x| *x != t);
        if ajout {
            v.push(t);
        }
    }
    r
}

/// Opti Monor relancé pour interroger le pilote : répond en JSON et rend vrai. Sinon, ce lancement est ordinaire.
///   --carte lire AMD|NVIDIA, --carte regler AMD|NVIDIA <clé> <valeur>, --carte resolutions <EDID>, --carte creer|enlever <EDID> <largeur> <hauteur> <fréquence>
pub fn executer(args: &[String]) -> bool {
    if args.first().is_none_or(|a| a != "--carte") {
        return false;
    }
    windows::core::link!("kernel32.dll" "system" fn SetErrorMode(mode: u32) -> u32);
    // Un plantage du pilote ne doit pas ouvrir de fenêtre de Windows.
    unsafe { SetErrorMode(3) };
    let a: Vec<&str> = args[1..].iter().map(|s| s.as_str()).collect();
    match repondre(&a) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            println!("{e}");
            std::process::exit(1);
        }
    }
    true
}
fn repondre(a: &[&str]) -> Rendu<Value> {
    let n = |s: &str| s.parse::<i32>().map_err(|e| e.to_string());
    let dire = |v: Vec<Reglage>| json!(v.iter().map(|r| json!([r.cle, r.possible, r.valeur, r.mini, r.maxi])).collect::<Vec<_>>());
    match a {
        ["lire", "AMD"] => adlx::lire().map(dire),
        ["lire", "NVIDIA"] => nvapi::lire().map(dire),
        ["regler", "AMD", cle, v] => adlx::regler(cle, n(v)?).map(|_| Value::Null),
        ["regler", "NVIDIA", cle, v] => nvapi::regler(cle, n(v)?).map(|_| Value::Null),
        ["resolutions", edid] => adlx::resolutions(edid).map(|v| json!(v.iter().map(|r| [r.largeur, r.hauteur, r.frequence]).collect::<Vec<_>>())),
        ["creer", edid, l, h, f] => adlx::creer(edid, (n(l)?, n(h)?, n(f)?)).map(|_| Value::Null),
        ["enlever", edid, l, h, f] => adlx::enlever(edid, (n(l)?, n(h)?, n(f)?)).map(|_| Value::Null),
        _ => Err("Demande inconnue.".into()),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn fiche(nom: &str, id: &str, memoire: u64, pilote: &str) -> Fiche {
        Fiche { cle: "0000".into(), nom: nom.into(), id: id.into(), memoire, logiciel: "26.12.1".into(), pilote: pilote.into() }
    }
    #[test]
    fn la_carte_de_jeu() {
        let amd = || fiche("AMD Radeon RX 9070 XT", "PCI\\VEN_1002&DEV_7550", 16 << 30, "32.0.21030.2001");
        let intel = || fiche("Intel(R) UHD Graphics 770", "PCI\\VEN_8086&DEV_4680", 32 << 30, "32.0.101.1");
        let nv = |v: &str| fiche("NVIDIA GeForce RTX 4080", "PCI\\VEN_10DE&DEV_2704", 16 << 30, v);
        assert_eq!(choisir(vec![intel(), amd()], |_| true).unwrap().nom, "AMD Radeon RX 9070 XT", "une carte dédiée passe avant le circuit intégré");
        assert_eq!(choisir(vec![intel(), amd()], |f| f.nom.starts_with("Intel")).unwrap().marque(), "Autre", "la carte retirée ne compte plus");
        assert_eq!(choisir(vec![amd()], |_| false).unwrap().version(), "26.12.1", "une seule fiche : pas de doute");
        assert!(choisir(vec![fiche("Parsec", "Root\\Parsec", 0, "")], |_| true).is_none());
        assert_eq!((nv("32.0.15.6094").version(), nv("32.0.16.142").version(), nv("abîmé").version()), ("560.94".into(), "601.42".into(), "abîmé".into()));
        assert!(arc("Intel(R) Arc(TM) A770 Graphics") && arc("Intel(R) Arc(TM) B580 Graphics") && !arc("Intel(R) Arc(TM) 140V GPU (16GB)") && !arc("AMD Radeon RX 9070 XT"));
        assert_eq!((octets(Some(pc::Reg::Octets(vec![0, 0, 0, 0, 4, 0, 0, 0]))), octets(Some(pc::Reg::Grand(5))), octets(Some(pc::Reg::Octets(vec![1, 2]))), octets(None)), (4 << 32, 5, 0, 0));
    }
    #[test]
    fn demandes_inconnues() {
        assert!(!executer(&["--a-blanc".into()]) && !executer(&[]));
        assert!(repondre(&["effacer"]).is_err() && repondre(&["regler", "AMD", "AntiLag", "oui"]).is_err());
    }
    /// Lecture seule. Un essai par question : ADLX ne supporte pas d'être ouvert deux fois dans le même programme, d'où le processus à part.
    #[test]
    fn lecture_reelle() {
        println!("{:#?}", lire());
    }
    #[test]
    #[ignore = "à lancer seul : un programme neuf par question"]
    fn vraies_options() {
        for marque in ["AMD", "NVIDIA"] {
            match repondre(&["lire", marque]) {
                Ok(v) => println!("{marque} : {v}"),
                Err(e) => assert!(e.starts_with("Le pilote") || e.starts_with("Ce pilote"), "{e}"),
            }
        }
    }
    #[test]
    #[ignore = "à lancer seul : un programme neuf par question"]
    fn vraies_resolutions() {
        for e in crate::affichage::lire().iter().filter(|e| e.marque == "AMD").take(1) {
            println!("{} : {:?}", e.titre, adlx::resolutions(&crate::sur_mesure::edid(&e.id)));
        }
    }
    #[test]
    #[ignore = "à lancer seul : un programme neuf par question"]
    fn vraie_resolution_en_cours() {
        for e in crate::affichage::lire().iter().filter(|e| e.marque == "AMD").take(1) {
            println!("{} : {:?}", e.titre, adlx::actuelle(&crate::sur_mesure::edid(&e.id)));
        }
    }
}
