//! La carte graphique : laquelle sert, ce que Windows en sait (ReBAR, HAGS), et les réglages de son pilote. Même logique que MisesAJour.ps1, Systeme.cs et Carte.cs.
//!   AMD    : ADLX, l'interface officielle du pilote (amdadlx64.dll, installée avec lui)
//!   NVIDIA : NVAPI, l'interface officielle du pilote (nvapi64.dll, installée avec lui)
//! Le pilote est interrogé par Opti Monor relancé à part (`--carte`) : s'il plante, la fenêtre reste ouverte. Ce programme à part répond en français, `lire` traduit.
use crate::donnees::{effet, Value};
use crate::langue::{lire as traduire, t, tf};
use crate::pc::{self, Rendu};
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

/// Un réglage, comme le pilote le donne.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reglage {
    pub cle: String,
    pub possible: bool,
    /// 0 ou 1 pour un interrupteur, sinon la valeur du menu.
    pub valeur: i64,
    pub mini: i64,
    pub maxi: i64,
}
/// Une résolution sur mesure : largeur, hauteur, fréquence.
pub type Taille = (i32, i32, i32);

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

type Objet = *mut c_void;
/// Le pilote de la carte, cherché seulement dans System32 : jamais un fichier du même nom posé ailleurs.
fn bibliotheque(nom: PCWSTR) -> Rendu<windows::Win32::Foundation::HMODULE> {
    unsafe { LoadLibraryExW(nom, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|_| "Le pilote de la carte graphique n'est pas installé, ou il est trop ancien.".to_string())
}
const TROP_ANCIEN: &str = "Le pilote de la carte graphique est trop ancien.";

/// Les objets ADLX sont des interfaces C++ : on appelle leurs fonctions par leur rang dans la table.
mod adlx {
    use super::*;
    use crate::sur_mesure::{calculer, Minutage};

    macro_rules! appel {
        ($o:expr, $rang:expr, ($($t:ty),*) -> $r:ty $(, $a:expr)*) => {{
            let o: Objet = $o;
            let f: unsafe extern "system" fn(Objet $(, $t)*) -> $r = std::mem::transmute(*(*(o as *const *const *const c_void)).add($rang));
            f(o $(, $a)*)
        }};
    }
    /// Un objet du pilote, rendu quand on n'en a plus besoin.
    struct Ob(Objet);
    impl Drop for Ob {
        fn drop(&mut self) {
            unsafe { appel!(self.0, 1, () -> i32) };
        }
    }
    fn ok(code: i32) -> bool {
        (0..=2).contains(&code) // réussi, déjà activé, déjà démarré
    }
    fn verifier(code: i32, quoi: &str) -> Rendu<()> {
        if ok(code) { Ok(()) } else { Err(format!("Le pilote AMD a refusé : {quoi} (code {code}).")) }
    }
    fn garder(code: i32, r: Objet) -> std::result::Result<Ob, i32> {
        if ok(code) && !r.is_null() { Ok(Ob(r)) } else { Err(code) }
    }
    /// Un objet demandé à un autre, seul, puis pour une carte ou un écran, puis par son numéro.
    unsafe fn objet(o: Objet, rang: usize) -> std::result::Result<Ob, i32> {
        let mut r: Objet = std::ptr::null_mut();
        let code = unsafe { appel!(o, rang, (*mut Objet) -> i32, &mut r) };
        garder(code, r)
    }
    unsafe fn objet_de(o: Objet, rang: usize, de: &Ob) -> std::result::Result<Ob, i32> {
        let mut r: Objet = std::ptr::null_mut();
        let code = unsafe { appel!(o, rang, (Objet, *mut Objet) -> i32, de.0, &mut r) };
        garder(code, r)
    }
    unsafe fn chacun(l: &Ob) -> Vec<Ob> {
        let un = |i: u32| unsafe {
            let mut r: Objet = std::ptr::null_mut();
            let code = appel!(l.0, 11, (u32, *mut Objet) -> i32, i, &mut r);
            garder(code, r).ok()
        };
        (0..unsafe { appel!(l.0, 3, () -> u32) }).filter_map(un).collect()
    }
    unsafe fn oui(o: &Ob, rang: usize) -> bool {
        let mut b = 0u8;
        ok(unsafe { appel!(o.0, rang, (*mut u8) -> i32, &mut b) }) && b != 0
    }
    unsafe fn entier(o: &Ob, rang: usize) -> Option<i32> {
        let mut v = 0;
        ok(unsafe { appel!(o.0, rang, (*mut i32) -> i32, &mut v) }).then_some(v)
    }

    /// ADLX, ouvert le temps d'une demande. Tout ce qu'il a donné doit être rendu avant lui.
    struct Systeme(Objet, unsafe extern "C" fn() -> i32);
    impl Drop for Systeme {
        fn drop(&mut self) {
            unsafe { (self.1)() };
        }
    }
    fn ouvrir() -> Rendu<Systeme> {
        unsafe {
            let m = bibliotheque(w!("amdadlx64.dll"))?;
            let chercher = |nom| GetProcAddress(m, nom).ok_or_else(|| TROP_ANCIEN.to_string());
            let version: unsafe extern "C" fn(*mut u64) -> i32 = std::mem::transmute(chercher(s!("ADLXQueryFullVersion"))?);
            let ouvrir: unsafe extern "C" fn(u64, *mut Objet) -> i32 = std::mem::transmute(chercher(s!("ADLXInitialize"))?);
            let fermer: unsafe extern "C" fn() -> i32 = std::mem::transmute(chercher(s!("ADLXTerminate"))?);
            let (mut v, mut o) = (0u64, std::ptr::null_mut());
            verifier(version(&mut v), "version")?;
            verifier(ouvrir(v, &mut o), "ouverture")?;
            Ok(Systeme(o, fermer))
        }
    }

    // ----------------------------------------------------- Réglages 3D ------

    struct Genre {
        cle: &'static str,
        /// Sa place dans les services, et celle de sa fonction qui écrit.
        rang: usize,
        ecrire: usize,
        /// Il se demande pour une carte.
        carte: bool,
        /// Seulement dans les pilotes récents.
        recent: bool,
    }
    const fn genre(cle: &'static str, rang: usize, ecrire: usize, carte: bool, recent: bool) -> Genre {
        Genre { cle, rang, ecrire, carte, recent }
    }
    const TOUS: [Genre; 9] = [
        genre("AntiLag", 3, 5, true, false),
        genre("FluidMotion", 17, 5, false, true),
        genre("SuperResolution", 14, 5, false, false),
        genre("Nettete", 6, 7, true, false),
        genre("Boost", 5, 7, true, false),
        genre("Chill", 4, 8, true, false),
        genre("SynchroAmelioree", 7, 5, true, false),
        genre("Verticale", 8, 6, true, false),
        genre("LimiteFps", 9, 7, true, false),
    ];
    /// Les services 3D (et ceux des pilotes récents), sur la carte dédiée qui a le plus de mémoire.
    struct Services {
        recents: Option<Ob>,
        services: Ob,
        carte: Ob,
        _systeme: Systeme,
    }
    fn services() -> Rendu<Services> {
        unsafe {
            let s = ouvrir()?;
            let liste = objet(s.0, 1).map_err(|c| verifier(c, "liste des cartes").err().unwrap_or_default())?;
            // Le genre 2 : une carte dédiée. À égalité, la première.
            let score = |c: &Ob| (entier(c, 5) == Some(2), entier(c, 11).unwrap_or(0) as u32);
            let mut carte: Option<((bool, u32), Ob)> = None;
            for c in chacun(&liste) {
                let n = score(&c);
                if carte.as_ref().is_none_or(|x| n > x.0) {
                    carte = Some((n, c));
                }
            }
            let carte = carte.ok_or("Le pilote AMD ne voit aucune carte.")?.1;
            let services = objet(s.0, 7).map_err(|c| verifier(c, "réglages 3D").err().unwrap_or_default())?;
            let mut r: Objet = std::ptr::null_mut();
            let code = appel!(services.0, 2, (PCWSTR, *mut Objet) -> i32, w!("IADLX3DSettingsServices1"), &mut r);
            Ok(Services { recents: garder(code, r).ok(), services, carte, _systeme: s })
        }
    }
    fn trouver(g: &Genre, s: &Services) -> Option<Ob> {
        let source = if g.recent { s.recents.as_ref()? } else { &s.services };
        unsafe { if g.carte { objet_de(source.0, g.rang, &s.carte) } else { objet(source.0, g.rang) } }.ok()
    }
    pub fn lire() -> Rendu<Vec<Reglage>> {
        let s = services()?;
        let un = |g: &Genre| unsafe {
            let mut r = Reglage { cle: g.cle.into(), ..Default::default() };
            let Some(o) = trouver(g, &s).filter(|o| oui(o, 3)) else { return r };
            r.possible = true;
            if g.cle == "Verticale" {
                let v = entier(&o, 5);
                (r.possible, r.valeur) = (v.is_some(), v.unwrap_or(0) as i64);
                return r;
            }
            let actif = oui(&o, 4);
            r.valeur = actif as i64;
            if g.cle == "LimiteFps" {
                let mut p = [0i32; 3]; // du plus petit au plus grand, et le pas
                appel!(o.0, 5, (*mut [i32; 3]) -> i32, &mut p);
                (r.mini, r.maxi) = (p[0] as i64, p[1] as i64);
                if let Some(v) = entier(&o, 6).filter(|_| actif) {
                    r.valeur = v as i64;
                }
            }
            r
        };
        Ok(TOUS.iter().map(un).collect())
    }
    pub fn regler(cle: &str, valeur: i32) -> Rendu<()> {
        let g = TOUS.iter().find(|g| g.cle == cle).ok_or_else(|| format!("Réglage inconnu : {cle}"))?;
        let s = services()?;
        let o = trouver(g, &s).ok_or("Ce réglage n'existe pas sur cette carte.")?;
        unsafe {
            if cle == "Verticale" {
                return verifier(appel!(o.0, g.ecrire, (i32) -> i32, valeur), cle);
            }
            verifier(appel!(o.0, g.ecrire, (u8) -> i32, (valeur != 0) as u8), cle)?;
            if cle == "LimiteFps" && valeur != 0 {
                verifier(appel!(o.0, 8, (i32) -> i32, valeur), cle)?;
            }
        }
        Ok(())
    }

    // ------------------------------------------- Résolutions sur mesure ------

    /// Ouvre ce que le pilote propose pour cet écran, le temps de l'action. Deux moniteurs identiques ont le même EDID : tous les deux sont servis.
    fn pour_ecran(edid: &str, action: &mut dyn FnMut(&Ob) -> Rendu<()>) -> Rendu<()> {
        let (mut vu, mut possible) = (false, false);
        unsafe {
            let s = ouvrir()?;
            let services = objet(s.0, 3).map_err(|c| verifier(c, "écrans").err().unwrap_or_default())?;
            let ecrans = objet(services.0, 4).map_err(|c| verifier(c, "liste des écrans").err().unwrap_or_default())?;
            for ecran in chacun(&ecrans) {
                let mut texte = PCSTR::null();
                if !ok(appel!(ecran.0, 7, (*mut PCSTR) -> i32, &mut texte)) || texte.is_null() || !meme(&String::from_utf8_lossy(texte.as_bytes()), edid) {
                    continue;
                }
                vu = true;
                let Some(sur) = objet_de(services.0, 18, &ecran).ok().filter(|x| oui(x, 3)) else { continue };
                possible = true;
                action(&sur)?;
            }
        }
        match (vu, possible) {
            (false, _) => Err("Le pilote AMD ne reconnaît pas cet écran.".into()),
            (_, false) => Err("Le pilote AMD ne permet pas de résolution sur mesure sur cet écran.".into()),
            _ => Ok(()),
        }
    }
    /// Le pilote peut écrire l'EDID avec des espaces, et n'en donner que le premier bloc (128 octets).
    pub fn meme(un: &str, deux: &str) -> bool {
        let net = |s: &str| s.replace("0x", "").chars().filter(|c| !matches!(c, ' ' | '-' | ',')).collect::<String>().to_uppercase();
        let (a, b) = (net(un), net(deux));
        a.get(..256).is_some_and(|a| b.get(..256) == Some(a))
    }
    unsafe fn minutage(r: &Ob) -> Option<Minutage> {
        let mut m = Minutage::default();
        ok(unsafe { appel!(r.0, 3, (*mut Minutage) -> i32, &mut m) }).then_some(m)
    }
    pub fn resolutions(edid: &str) -> Rendu<Vec<Minutage>> {
        let mut toutes: Vec<Minutage> = vec![];
        pour_ecran(edid, &mut |sur| unsafe {
            for r in objet(sur.0, 4).iter().flat_map(|l| chacun(l)) {
                toutes.extend(minutage(&r).filter(|m| !toutes.contains(m)));
            }
            Ok(())
        })?;
        Ok(toutes)
    }
    fn en_cours(sur: &Ob) -> Rendu<Ob> {
        unsafe { objet(sur.0, 5) }.map_err(|c| verifier(c, "résolution en cours").err().unwrap_or_default())
    }
    /// Ce que le pilote envoie en ce moment : sert à vérifier que la lecture tombe juste.
    #[cfg(test)]
    pub fn actuelle(edid: &str) -> Rendu<Minutage> {
        let mut m = Minutage::default();
        pour_ecran(edid, &mut |sur| {
            m = unsafe { minutage(&en_cours(sur)?) }.unwrap_or_default();
            Ok(())
        })?;
        Ok(m)
    }
    pub fn creer(edid: &str, (l, h, hz): Taille) -> Rendu<()> {
        pour_ecran(edid, &mut |sur| {
            let r = en_cours(sur)?;
            unsafe {
                verifier(appel!(r.0, 4, (Minutage) -> i32, calculer(l, h, hz)), "ces dimensions")?;
                verifier(appel!(sur.0, 6, (Objet) -> i32, r.0), &format!("{l} × {h} à {hz} Hz"))
            }
        })
    }
    pub fn enlever(edid: &str, t: Taille) -> Rendu<()> {
        let mut trouvee = false;
        pour_ecran(edid, &mut |sur| unsafe {
            for r in objet(sur.0, 4).iter().flat_map(|l| chacun(l)) {
                if minutage(&r).is_some_and(|m| (m.largeur, m.hauteur, m.frequence) == t) {
                    trouvee = true;
                    verifier(appel!(sur.0, 7, (Objet) -> i32, r.0), "enlever cette résolution")?;
                }
            }
            Ok(())
        })?;
        if trouvee { Ok(()) } else { Err("Cette résolution n'est plus dans le pilote.".into()) }
    }
}

mod nvapi {
    use super::*;

    /// La fiche d'un réglage, telle que le pilote la veut : sa taille et sa version, puis des nombres à des places fixes.
    const TAILLE: usize = 12320;
    const VERSION: u32 = 0x0001_3020;
    const PLACE_ID: usize = 4100;
    const PLACE_TYPE: usize = 4104;
    const PLACE_VALEUR: usize = 8220;
    /// Jamais réglé : il vaut sa valeur d'origine.
    const ABSENT: i32 = -160;

    /// Clé, numéro chez NVIDIA, valeur d'origine, plus grande valeur.
    pub const TOUS: [(&str, u32, i32, i64); 5] = [
        ("Latence", 0x007B_A09E, 0, 0),
        ("Alimentation", 0x1057_EB71, 5, 0),
        ("Verticale", 0x00A8_79CF, 0x6092_5292, 0),
        ("LimiteFps", 0x1083_5002, 0, 1000),
        ("Textures", 0x00CE_2691, 0, 0),
    ];
    type Trouver = unsafe extern "C" fn(u32) -> *const c_void;
    type Simple = unsafe extern "C" fn() -> i32;
    type Session = unsafe extern "C" fn(Objet) -> i32;

    fn verifier(code: i32) -> Rendu<()> {
        match code {
            0 => Ok(()),
            -137 => Err("Le pilote NVIDIA demande les droits administrateur pour ce réglage.".into()),
            _ => Err(format!("Le pilote NVIDIA a refusé (code {code}).")),
        }
    }
    struct Bloc(Vec<u8>);
    impl Bloc {
        fn nouveau() -> Bloc {
            let mut b = Bloc(vec![0; TAILLE]);
            b.mettre(0, VERSION);
            b
        }
        fn mettre(&mut self, ou: usize, v: u32) {
            self.0[ou..ou + 4].copy_from_slice(&v.to_le_bytes());
        }
        fn mot(&self, ou: usize) -> u32 {
            u32::from_le_bytes(self.0[ou..ou + 4].try_into().unwrap_or_default())
        }
    }
    /// NVAPI, ouvert le temps d'une demande sur le profil général.
    struct Pilote {
        trouver: Trouver,
        session: Objet,
        profil: Objet,
    }
    impl Drop for Pilote {
        fn drop(&mut self) {
            unsafe {
                if !self.session.is_null() {
                    if let Ok(p) = self.f(0xdad9_cff8) {
                        std::mem::transmute::<*const c_void, Session>(p)(self.session);
                    }
                }
                if let Ok(p) = self.f(0xd22b_dd7e) {
                    std::mem::transmute::<*const c_void, Simple>(p)();
                }
            }
        }
    }
    impl Pilote {
        fn f(&self, id: u32) -> Rendu<*const c_void> {
            let p = unsafe { (self.trouver)(id) };
            if p.is_null() { Err("Ce pilote NVIDIA ne propose pas cette fonction.".into()) } else { Ok(p) }
        }
        fn ouvrir() -> Rendu<Pilote> {
            unsafe {
                let m = bibliotheque(w!("nvapi64.dll"))?;
                let trouver: Trouver = std::mem::transmute(GetProcAddress(m, s!("nvapi_QueryInterface")).ok_or(TROP_ANCIEN)?);
                let mut p = Pilote { trouver, session: std::ptr::null_mut(), profil: std::ptr::null_mut() };
                verifier(std::mem::transmute::<*const c_void, Simple>(p.f(0x0150_e828)?)())?;
                let creer: unsafe extern "C" fn(*mut Objet) -> i32 = std::mem::transmute(p.f(0x0694_d52e)?);
                verifier(creer(&mut p.session))?;
                verifier(std::mem::transmute::<*const c_void, Session>(p.f(0x375d_bd6b)?)(p.session))?;
                let general: unsafe extern "C" fn(Objet, *mut Objet) -> i32 = std::mem::transmute(p.f(0x617b_ff9f)?);
                verifier(general(p.session, &mut p.profil))?;
                Ok(p)
            }
        }
        /// Vérifie que le pilote a bien répondu sur le réglage demandé, avec un nombre : sinon rien n'est montré ni changé.
        fn lire(&self, id: u32, defaut: i32) -> Rendu<Option<i32>> {
            let mut b = Bloc::nouveau();
            let f: unsafe extern "C" fn(Objet, Objet, u32, *mut u8) -> i32 = unsafe { std::mem::transmute(self.f(0x73bf_8338)?) };
            Ok(match unsafe { f(self.session, self.profil, id, b.0.as_mut_ptr()) } {
                ABSENT => Some(defaut),
                0 if b.mot(PLACE_ID) == id && b.mot(PLACE_TYPE) == 0 => Some(b.mot(PLACE_VALEUR) as i32),
                _ => None,
            })
        }
    }
    pub fn lire() -> Rendu<Vec<Reglage>> {
        let p = Pilote::ouvrir()?;
        TOUS.iter()
            .map(|(cle, id, defaut, maxi)| {
                let v = p.lire(*id, *defaut)?;
                Ok(Reglage { cle: cle.to_string(), possible: v.is_some(), valeur: v.unwrap_or(*defaut) as i64, mini: 20, maxi: *maxi })
            })
            .collect()
    }
    pub fn regler(cle: &str, valeur: i32) -> Rendu<()> {
        let (_, id, defaut, _) = *TOUS.iter().find(|r| r.0 == cle).ok_or_else(|| format!("Réglage inconnu : {cle}"))?;
        let p = Pilote::ouvrir()?;
        if p.lire(id, defaut)?.is_none() {
            return Err("Le pilote NVIDIA n'a pas reconnu ce réglage : rien n'a été changé.".into());
        }
        let mut b = Bloc::nouveau();
        b.mettre(PLACE_ID, id);
        b.mettre(PLACE_VALEUR, valeur as u32);
        unsafe {
            let ecrire: unsafe extern "C" fn(Objet, Objet, *mut u8) -> i32 = std::mem::transmute(p.f(0x577d_d202)?);
            verifier(ecrire(p.session, p.profil, b.0.as_mut_ptr()))?;
            if p.lire(id, defaut)? != Some(valeur) {
                return Err("Le pilote NVIDIA n'a pas gardé ce réglage.".into());
            }
            // Enregistre.
            verifier(std::mem::transmute::<*const c_void, Session>(p.f(0xfcbc_7e14)?)(p.session))
        }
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
    fn deux_edid() {
        let a: String = (0..128).map(|i| format!("{i:02X}")).collect();
        let b: String = (0..128).map(|i| format!("0x{i:02x}, ")).collect();
        assert!(adlx::meme(&a, &b) && adlx::meme(&format!("{a}FFFF"), &a));
        assert!(!adlx::meme(&a[..200], &a[..200]) && !adlx::meme(&a, &a.replace("7F", "7E")));
    }
    #[test]
    fn demandes_inconnues() {
        assert!(!executer(&["--a-blanc".into()]) && !executer(&[]));
        assert!(repondre(&["effacer"]).is_err() && repondre(&["regler", "AMD", "AntiLag", "oui"]).is_err());
        assert_eq!(nvapi::TOUS.len(), 5);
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
