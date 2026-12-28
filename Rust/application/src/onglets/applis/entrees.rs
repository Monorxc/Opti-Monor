//! Ce qui se lance avec Windows : le lire, lui donner un nom clair et un avis, le couper ou le remettre, l'ouvrir à la main.
//! Rien n'est supprimé : une entrée se coupe comme dans le Gestionnaire des tâches, donc on peut toujours changer d'avis.
use crate::batteries::Logos;
use crate::donnees::{lire_psd1, liste, mot, vrai, Dossier, Value};
use crate::langue::{t, tf};
use crate::pc::{self, a_blanc, Demarrage, Reg, Rendu};
use crate::motif::{joker, Motif};
use crate::programmes::{dans, tous_ouverts, Ouvert};
use crate::recherche::simple;
use crate::systeme::fiche_fichier;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::*;

pub const SERVICES: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Services";
const APPROUVES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";
const STORE: &str = "HKCU:\\Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData";
/// La tâche de nos logos : même choix que dans l'onglet Batteries.
pub const LOGOS: &str = "\\Opti Monor Batteries";
/// Les services de Windows ne sont pas montrés : les utiles se règlent dans l'onglet Réglages.
const DE_WINDOWS: &str = r"\\Windows (?:Defender|Media Player|NT|Mail)|\\Microsoft Update Health Tools\\|\\System32\\OpenSSH\\";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Le registre de la personne, de tout le PC, et des programmes 32 bits.
    CU,
    LM,
    LM32,
    /// Le dossier Démarrage de la personne, et celui de tout le PC.
    DossierCU,
    DossierLM,
    Store,
    Tache,
    Service,
}
impl Source {
    const TOUTES: [Source; 8] = [Source::CU, Source::LM, Source::LM32, Source::DossierCU, Source::DossierLM, Source::Store, Source::Tache, Source::Service];
    pub fn cle(self) -> &'static str {
        ["CU", "LM", "LM32", "DossierCU", "DossierLM", "Store", "Tache", "Service"][self as usize]
    }
    pub fn de(s: &str) -> Option<Source> {
        Source::TOUTES.into_iter().find(|x| x.cle() == s)
    }
    /// Vaut pour tous les comptes : il faut l'autorisation de Windows.
    pub fn admin(self) -> bool {
        !matches!(self, Source::CU | Source::DossierCU | Source::Store)
    }
    fn registre(self) -> &'static str {
        match self {
            Source::CU => "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            Source::LM => "HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            _ => "HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
        }
    }
    fn dossier(self) -> Option<PathBuf> {
        let quoi = if self == Source::DossierCU { FOLDERID_Startup } else { FOLDERID_CommonStartup };
        unsafe {
            let p = SHGetKnownFolderPath(&quoi, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string();
            CoTaskMemFree(Some(p.0 as _));
            s.ok().map(PathBuf::from)
        }
    }
    /// Là où Windows note qu'une entrée est coupée.
    fn etats(self) -> String {
        let (racine, nom) = match self {
            Source::CU => ("HKCU", "Run"),
            Source::LM => ("HKLM", "Run"),
            Source::LM32 => ("HKLM", "Run32"),
            Source::DossierCU => ("HKCU", "StartupFolder"),
            _ => ("HKLM", "StartupFolder"),
        };
        format!("{racine}:\\{APPROUVES}\\{nom}")
    }
}

/// Pourquoi on ne peut pas la changer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verrou {
    #[default]
    Aucun,
    Organisation,
    Antivirus,
    Windows,
}
impl Verrou {
    pub fn dire(self) -> String {
        t(["", "Géré par une organisation", "Géré par ton antivirus", "Protégé par Windows"][self as usize])
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Avis {
    #[default]
    Selon,
    Garder,
    Inutile,
}
impl Avis {
    pub fn de(v: &Value) -> Avis {
        match v.as_str() {
            Some("Garder") => Avis::Garder,
            Some("Inutile") => Avis::Inutile,
            _ => Avis::Selon,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entree {
    pub source: Source,
    pub nom: String,
    pub commande: String,
    pub actif: bool,
    pub verrou: Verrou,
    /// Le nom que Windows donne à un service.
    pub affichage: String,
    /// Une tâche qui sert encore à d'autres moments.
    pub aussi: bool,
    /// En marche en ce moment. Lu seulement pour ce qui est coupé, et pour les services.
    pub ouvert: bool,
}
impl Entree {
    fn nouvelle(source: Source, nom: impl Into<String>, commande: impl Into<String>, actif: bool) -> Entree {
        Entree { source, nom: nom.into(), commande: commande.into(), actif, verrou: Verrou::Aucun, affichage: String::new(), aussi: false, ouvert: false }
    }
    pub fn cle(&self) -> String {
        format!("{}|{}", self.source.cle(), self.nom)
    }
}
/// Ce que la ligne dit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fiche {
    pub nom: String,
    pub avis: Avis,
    pub texte: String,
    /// Ce qu'il faut savoir après l'avoir lancé à la main.
    pub suite: String,
    pub absent: bool,
    pub souci: String,
}
#[derive(Clone, Debug)]
pub struct Element {
    pub entree: Entree,
    pub fiche: Fiche,
}

// ---------------------------------------------------------------- Lignes de commande ------

/// Le programme qui se lance, et ses arguments.
pub fn couper_commande(commande: &str) -> Option<(String, String)> {
    let s = pc::etendre(commande);
    let s = s.trim_start();
    if let Some((p, a)) = s.strip_prefix('"').and_then(|r| r.split_once('"')).filter(|x| !x.0.is_empty()) {
        return Some((p.into(), a.trim().into()));
    }
    // Sans guillemets : jusqu'au premier « .exe » suivi d'un espace ou de la fin.
    let o = s.as_bytes();
    let fin = (1..o.len()).find_map(|i| {
        let e = [".exe", ".cmd", ".bat", ".com", ".vbs"].iter().find(|e| o[i..].len() >= e.len() && o[i..i + e.len()].eq_ignore_ascii_case(e.as_bytes()))?;
        let fin = i + e.len();
        o.get(fin).is_none_or(u8::is_ascii_whitespace).then_some(fin)
    })?;
    Some((s[..fin].into(), s[fin..].trim().into()))
}
fn programme(commande: &str) -> String {
    couper_commande(commande).map(|x| x.0).unwrap_or_default()
}
/// Le nom d'un fichier, sans son dossier ni sa fin.
fn nom_court(f: &str) -> &str {
    let n = &f[f.rfind('\\').map_or(0, |i| i + 1)..];
    n.rfind('.').map_or(n, |i| &n[..i])
}
/// Quand PowerShell, cmd ou un autre lanceur ne fait qu'ouvrir un script, c'est le script qui compte.
pub fn fichier_lance(commande: &str) -> String {
    const LANCEURS: [&str; 12] = ["conhost", "powershell", "pwsh", "cmd", "wscript", "cscript", "mshta", "rundll32", "python", "pythonw", "py", "pyw"];
    let lanceur = |f: &str| LANCEURS.iter().any(|l| l.eq_ignore_ascii_case(nom_court(f)));
    let p = programme(commande);
    if !lanceur(&p) {
        return p;
    }
    scripts(&pc::etendre(commande)).into_iter().find(|s| !lanceur(s)).unwrap_or(p)
}
/// Les fichiers à lancer nommés par leur chemin complet dans ce texte.
fn scripts(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let chemin = |i: usize| c.get(i).is_some_and(char::is_ascii_alphabetic) && c.get(i + 1) == Some(&':') && c.get(i + 2) == Some(&'\\');
    let fini = |v: &[char]| {
        let f: String = v.iter().collect::<String>().to_lowercase();
        v.len() > 4 && [".ps1", ".vbs", ".js", ".cmd", ".bat", ".hta", ".py", ".pyw", ".dll", ".exe"].iter().any(|e| f.len() > e.len() + 3 && f.ends_with(e))
    };
    let interdit = |x: char| matches!(x, '"' | '<' | '>' | '|');
    let (mut v, mut i) = (vec![], 0);
    while i < c.len() {
        if c[i] == '"' && chemin(i + 1) {
            let fin = c[i + 1..].iter().position(|x| interdit(*x)).map(|n| i + 1 + n);
            if let Some(f) = fin.filter(|f| c[*f] == '"' && fini(&c[i + 1..*f])) {
                v.push(c[i + 1..f].iter().collect());
                i = f + 1;
                continue;
            }
        }
        if chemin(i) {
            let fin = c[i..].iter().position(|x| interdit(*x) || x.is_whitespace()).map_or(c.len(), |n| i + n);
            if let Some(f) = (i + 3..=fin).rev().find(|f| fini(&c[i..*f])) {
                v.push(c[i..f].iter().collect());
                i = f;
                continue;
            }
        }
        i += 1;
    }
    v
}
/// Dans le doute, le fichier est là : un dossier protégé n'est pas un dossier vide, et un disque débranché reviendra.
fn absent(f: &str) -> bool {
    let racine = Path::new(f).ancestors().last().unwrap_or(Path::new(""));
    std::fs::metadata(f).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) && racine.is_dir()
}

// ------------------------------------------------------------------ Lire ------

/// Windows note ses choix à part, sur 12 octets : le premier est pair quand l'entrée est active, impair quand elle est coupée.
fn octets(etats: &str, nom: &str) -> Option<Vec<u8>> {
    match pc::lire(etats, nom) {
        Some(Reg::Octets(o)) if !o.is_empty() => Some(o),
        _ => None,
    }
}
fn approuvee(etats: &str, nom: &str) -> bool {
    octets(etats, nom).is_none_or(|o| o[0] & 1 == 0)
}
pub fn du_registre() -> Vec<Entree> {
    let une = |s: Source| pc::noms(s.registre()).into_iter().filter(|n| !n.is_empty()).map(move |n| Entree::nouvelle(s, &n, pc::etendre(&pc::lire_texte(s.registre(), &n)), approuvee(&s.etats(), &n)));
    [Source::CU, Source::LM, Source::LM32].into_iter().flat_map(une).collect()
}
/// Ce que lance un raccourci : son programme et ses arguments.
fn raccourci(f: &Path) -> Option<(String, String)> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(f), STGM_READ).ok()?;
        let (mut p, mut a) = ([0u16; 1024], [0u16; 2048]);
        l.GetPath(&mut p, std::ptr::null_mut(), 0).ok()?;
        let _ = l.GetArguments(&mut a);
        Some((pc::u16z(&p), pc::u16z(&a))).filter(|x| !x.0.is_empty())
    }
}
fn des_dossiers() -> Vec<Entree> {
    pc::com();
    let mut v = vec![];
    for s in [Source::DossierCU, Source::DossierLM] {
        for f in s.dossier().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
            let nom = f.file_name().to_string_lossy().to_string();
            if !f.path().is_file() || nom.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let lien = nom.to_lowercase().ends_with(".lnk").then(|| raccourci(&f.path())).flatten();
            let commande = lien.map_or_else(|| format!("\"{}\"", f.path().display()), |(p, a)| format!("\"{p}\" {a}"));
            v.push(Entree::nouvelle(s, &nom, commande, approuvee(&s.etats(), &nom)));
        }
    }
    v
}
/// Applis du Store. État : 0 jamais activée, 1 coupée, 2 active, 3 et 4 décidé par une organisation.
fn du_store() -> Vec<Entree> {
    let mut v = vec![];
    for paquet in pc::cles(STORE) {
        for nom in pc::cles(&format!("{STORE}\\{paquet}")) {
            let cle = format!("{STORE}\\{paquet}\\{nom}");
            let Some(etat) = pc::lire_nombre(&cle, "State").filter(|_| pc::lire(&cle, "UserEnabledStartupOnce").is_some()) else { continue };
            let verrou = if matches!(etat, 3 | 4) { Verrou::Organisation } else { Verrou::Aucun };
            v.push(Entree { verrou, ..Entree::nouvelle(Source::Store, format!("{paquet}\\{nom}"), "", matches!(etat, 2 | 4)) });
        }
    }
    v
}
/// Tâches planifiées qui partent à l'ouverture de session ou au démarrage du PC. Celles de Windows ne sont pas montrées.
fn des_taches(d: &Dossier) -> Vec<Entree> {
    fn une(t: &IRegisteredTask) -> Result<Option<Entree>> {
        unsafe {
            let def = t.Definition()?;
            let (declencheurs, actions) = (def.Triggers()?, def.Actions()?);
            let (mut nombre, mut n) = (0, 0);
            declencheurs.Count(&mut nombre)?;
            actions.Count(&mut n)?;
            let mut quand = vec![];
            for i in 1..=nombre {
                let d = declencheurs.get_Item(i)?;
                let (mut genre, mut actif) = (TASK_TRIGGER_TYPE2::default(), Default::default());
                d.Type(&mut genre)?;
                d.Enabled(&mut actif)?;
                if actif.as_bool() {
                    quand.push(matches!(genre, TASK_TRIGGER_BOOT | TASK_TRIGGER_LOGON));
                }
            }
            if !quand.contains(&true) {
                return Ok(None);
            }
            for i in 1..=n {
                let Ok(a) = actions.get_Item(i)?.cast::<IExecAction>() else { continue };
                let (mut p, mut args) = (BSTR::new(), BSTR::new());
                a.Path(&mut p)?;
                let _ = a.Arguments(&mut args);
                let chemin = t.Path()?.to_string();
                let actif = if a_blanc() { pc::tache_active(&chemin).unwrap_or(true) } else { t.Enabled()?.as_bool() };
                return Ok(Some(Entree { aussi: quand.contains(&false), ..Entree::nouvelle(Source::Tache, chemin, format!("\"{}\" {args}", p.to_string().trim_matches('"')), actif) }));
            }
            Ok(None)
        }
    }
    fn dossier(d: &ITaskFolder, v: &mut Vec<Entree>) {
        unsafe {
            if let Ok(l) = d.GetTasks(TASK_ENUM_HIDDEN.0) {
                (1..=l.Count().unwrap_or(0)).filter_map(|i| une(&l.get_Item(&VARIANT::from(i)).ok()?).ok()?).for_each(|e| v.push(e));
            }
            if let Ok(l) = d.GetFolders(0) {
                for f in (1..=l.Count().unwrap_or(0)).filter_map(|i| l.get_Item(&VARIANT::from(i)).ok()) {
                    if f.Path().is_ok_and(|p| p.to_string() != "\\Microsoft") {
                        dossier(&f, v);
                    }
                }
            }
        }
    }
    pc::com();
    let mut v = vec![];
    let racine = || -> Result<ITaskFolder> {
        unsafe {
            let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let vide = VARIANT::default();
            s.Connect(&vide, &vide, &vide, &vide)?;
            s.GetFolder(&BSTR::from("\\"))
        }
    };
    if let Ok(r) = racine() {
        dossier(&r, &mut v);
    }
    // Pendant un essai, notre tâche n'est pas vraiment enlevée.
    if a_blanc() && besoins(d).is_empty() && !Logos::lire(d).oui("Demarrage") {
        v.retain(|e| e.nom != LOGOS);
    }
    v
}

/// Le fichier d'un service : sa DLL s'il partage un programme de Windows, sinon son programme. Un service 32 bits croit être dans System32.
fn fichier_service(cle: &str) -> String {
    let dll = pc::etendre(&pc::lire_texte(&format!("{cle}\\Parameters"), "ServiceDll"));
    let f = if dll.is_empty() { programme(&pc::lire_texte(cle, "ImagePath")) } else { dll };
    let windows = pc::etendre("%SystemRoot%");
    let f = f.strip_prefix("\\??\\").or_else(|| f.strip_prefix("\\\\?\\")).unwrap_or(&f);
    let apres = |debut: &str| f.get(..debut.len()).filter(|d| d.eq_ignore_ascii_case(debut)).map(|_| &f[debut.len()..]);
    let f = match (apres("\\SystemRoot\\"), apres("system32\\")) {
        (Some(r), _) => format!("{windows}\\{r}"),
        (_, Some(r)) => format!("{windows}\\system32\\{r}"),
        _ => f.to_string(),
    };
    if let Some(i) = f.to_lowercase().find("\\system32\\").filter(|_| !Path::new(&f).is_file()) {
        let f32 = format!("{}\\SysWOW64\\{}", &f[..i], &f[i + 10..]);
        if Path::new(&f32).is_file() {
            return f32;
        }
    }
    f
}
/// Même un administrateur n'a pas le droit de changer son démarrage, ou Windows ne veut pas le dire. Une appli du Store peut protéger ainsi son service.
pub fn service_ferme(nom: &str) -> bool {
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Services::*;
    unsafe fn permis(s: SC_HANDLE) -> Option<bool> {
        unsafe {
            let mut n = 0;
            let _ = QueryServiceObjectSecurity(s, DACL_SECURITY_INFORMATION.0, None, 0, &mut n);
            let mut o = vec![0u64; n as usize / 8 + 1];
            let sd = PSECURITY_DESCRIPTOR(o.as_mut_ptr() as _);
            QueryServiceObjectSecurity(s, DACL_SECURITY_INFORMATION.0, Some(sd), n, &mut n).ok()?;
            let (mut la, mut droits, mut defaut) = (FALSE, std::ptr::null_mut::<ACL>(), FALSE);
            GetSecurityDescriptorDacl(sd, &mut la, &mut droits, &mut defaut).ok()?;
            let mut admins = [0u64; 9];
            let mut taille = 72;
            let admins = PSID(admins.as_mut_ptr() as _);
            CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(admins), &mut taille).ok()?;
            let nombre = droits.as_ref().filter(|_| la.as_bool())?.AceCount as u32;
            Some((0..nombre).any(|i| {
                let mut a = std::ptr::null_mut();
                if GetAce(droits, i, &mut a).is_err() {
                    return false;
                }
                let a = &*(a as *const ACCESS_ALLOWED_ACE);
                // 0 : ce droit est donné. 2 : changer le démarrage.
                a.Header.AceType == 0 && a.Header.AceFlags == 0 && a.Mask & SERVICE_CHANGE_CONFIG != 0 && EqualSid(PSID(&a.SidStart as *const _ as _), admins).is_ok()
            }))
        }
    }
    unsafe {
        let Ok(g) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else { return true };
        let r = OpenServiceW(g, &HSTRING::from(nom), windows::Win32::Storage::FileSystem::READ_CONTROL.0).ok().and_then(|s| {
            let p = permis(s);
            let _ = CloseServiceHandle(s);
            p
        });
        let _ = CloseServiceHandle(g);
        r != Some(true)
    }
}
/// Services d'autres logiciels qui partent avec Windows, ou coupés. `tous` : même ceux qui ne partent pas avec Windows, pour la vue « Services ».
pub fn des_services(d: &Dossier, tous: bool) -> Vec<Entree> {
    let de_windows = Motif::lire(DE_WINDOWS);
    let coupes = services_coupes(d);
    let vus: HashMap<String, pc::Service> = pc::services().into_iter().map(|s| (s.nom.to_lowercase(), s)).collect();
    let un = |n: String| -> Option<Entree> {
        let cle = format!("{SERVICES}\\{n}");
        let (genre, depart) = (pc::lire_nombre(&cle, "Type")?, pc::lire_nombre(&cle, "Start")?);
        // Ni pilote, ni copie propre à une session.
        if genre & 0x30 == 0 || genre & 0x80 != 0 || !(matches!(depart, 2 | 4) || (depart == 3 && (tous || coupes.iter().any(|c| c.eq_ignore_ascii_case(&n))))) {
            return None;
        }
        let f = fichier_service(&cle);
        let editeur = fiche_fichier(Path::new(&f), "CompanyName").unwrap_or_default().to_lowercase();
        if f.is_empty() || (editeur.contains("microsoft") && dans(&f, &pc::etendre("%SystemRoot%"))) || de_windows.as_ref().is_some_and(|m| m.trouve(&f)) {
            return None;
        }
        let protege = pc::lire(&cle, "LaunchProtected").is_some_and(|r| r.nombre() != Some(0));
        let verrou = if protege { Verrou::Antivirus } else if genre & 0x200 != 0 && service_ferme(&n) { Verrou::Windows } else { Verrou::Aucun };
        let vu = vus.get(&n.to_lowercase());
        Some(Entree { verrou, affichage: vu.map_or_else(|| n.clone(), |s| s.affichage.clone()), ouvert: vu.is_some_and(|s| s.en_marche || s.en_route), ..Entree::nouvelle(Source::Service, n, format!("\"{f}\""), depart == 2) })
    };
    pc::cles(SERVICES).into_iter().filter_map(un).collect()
}

// Les services coupés ici passent en démarrage « Manuel » : leur logiciel peut encore les ouvrir. Windows n'en garde pas de trace, donc leurs noms sont notés.
fn services_coupes(d: &Dossier) -> Vec<String> {
    liste(&d.lire("services.json")["Coupes"]).into_iter().map(mot).filter(|s| !s.is_empty()).collect()
}
pub fn noter_coupe(d: &Dossier, nom: &str) -> Rendu<()> {
    let mut v = services_coupes(d);
    v.push(nom.into());
    v.sort_by_key(|s| s.to_lowercase());
    v.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    d.ecrire("services.json", &json!({ "Coupes": v })).map_err(|e| e.to_string())
}
/// Pourquoi le programme de nos logos part encore avec Windows, même sans logo.
pub fn besoins(d: &Dossier) -> String {
    let l = Logos::lire(d);
    [("Jeux", "le profil qui change tout seul"), ("Icones", "les icônes toujours visibles"), ("Raccourcis", "l'icône d'Opti Monor")].iter().filter(|x| l.oui(x.0)).map(|x| t(x.1)).collect::<Vec<_>>().join(", ")
}

/// Tout ce qui se lance avec Windows, dans l'ordre des noms. Une source illisible n'empêche pas de voir les autres.
pub fn lire(d: &Dossier) -> Vec<Element> {
    let noms = Noms::lire(d);
    let (mut v, programmes) = std::thread::scope(|s| {
        let lectures = [s.spawn(du_registre), s.spawn(des_dossiers), s.spawn(du_store), s.spawn(|| des_taches(d)), s.spawn(|| des_services(d, false))];
        let programmes = tous_ouverts();
        (lectures.into_iter().filter_map(|l| l.join().ok()).flatten().collect::<Vec<Entree>>(), programmes)
    });
    for e in v.iter_mut().filter(|e| e.source != Source::Service) {
        e.ouvert = !e.actif && ouverte(e, &programmes);
    }
    ranger(v.into_iter().map(|entree| Element { fiche: noms.fiche(&entree), entree }).collect())
}
pub fn ranger(mut v: Vec<Element>) -> Vec<Element> {
    distinguer(&mut v);
    v.sort_by_cached_key(|x| simple(&x.fiche.nom));
    v
}

// -------------------------------------------------- Noms clairs et avis ------

struct Connu {
    motif: Motif,
    v: Value,
}
/// Les noms clairs et les avis de `Demarrage.psd1`.
pub struct Noms {
    programmes: Vec<Connu>,
    services: Vec<Connu>,
}
impl Noms {
    pub fn lire(d: &Dossier) -> Noms {
        Noms::de(&lire_psd1(&d.0.join("Application\\Demarrage.psd1")))
    }
    fn de(v: &Value) -> Noms {
        let partie = |k: &str| liste(&v[k]).into_iter().filter_map(|x| Some(Connu { motif: Motif::lire(&mot(&x["Motif"]))?, v: x.clone() })).collect();
        Noms { programmes: partie("Programmes"), services: partie("Services") }
    }
    pub fn fiche(&self, e: &Entree) -> Fiche {
        let ou = format!("{} {} {}", e.nom, e.affichage, e.commande);
        // Le premier qui correspond gagne.
        let connu = (if e.source == Source::Service { &self.services } else { &self.programmes }).iter().find(|c| c.motif.trouve(&ou)).map_or(&Value::Null, |c| &c.v);
        let programme = fichier_lance(&e.commande);
        let o = programme.as_bytes();
        let complet = programme.starts_with("\\\\") || (o.len() > 2 && o[0].is_ascii_alphabetic() && o[1..3] == *b":\\");
        let absent = complet && absent(&programme);
        let avis = Avis::de(&connu["Avis"]);
        let mut texte = if vrai(&connu["Texte"]) {
            t(&mot(&connu["Texte"]))
        } else if e.source == Source::Store {
            t("Appli du Microsoft Store.")
        } else if complet {
            programme.clone()
        } else {
            e.commande.trim().into()
        };
        if e.source == Source::Tache {
            texte += if texte.ends_with(['.', '!', '?']) { " " } else { "\n" }; // à la ligne après un chemin
            texte += &t(if e.aussi { "Cette tâche planifiée sert aussi à d'autres moments, souvent pour des mises à jour : la couper arrête tout." } else { "Lancé par une tâche planifiée." });
        }
        let telecharge = dans(&programme, &pc::etendre("%USERPROFILE%\\Downloads"));
        Fiche {
            nom: if vrai(&connu["Nom"]) { t(&mot(&connu["Nom"])) } else { nom_trouve(e, &programme) },
            avis: if absent { Avis::Inutile } else if e.aussi && avis == Avis::Inutile { Avis::Selon } else { avis },
            texte,
            suite: if vrai(&connu["Suite"]) { t(&mot(&connu["Suite"])) } else { String::new() },
            absent,
            souci: if absent { t("Le programme n'existe plus : c'est un reste, tu peux le couper.") } else if telecharge { t("Rangé dans Téléchargements : si tu fais le ménage, il ne se lancera plus.") } else { String::new() },
        }
    }
}
/// Un programme que nos catalogues ne connaissent pas : le nom qu'il annonce lui-même.
fn nom_trouve(e: &Entree, programme: &str) -> String {
    let nom = match e.source {
        Source::Store => {
            let paquet = e.nom.split('\\').next().unwrap_or("");
            let sans = paquet.rfind('_').filter(|i| paquet.len() > i + 1 && paquet[i + 1..].chars().all(|c| c.is_ascii_alphanumeric())).map_or(paquet, |i| &paquet[..i]);
            sans.rsplit('.').next().unwrap_or(sans).to_string()
        }
        Source::Tache => e.nom.rsplit('\\').next().unwrap_or("").to_string(),
        Source::Service => e.affichage.clone(),
        Source::DossierCU | Source::DossierLM => e.nom.rfind('.').map_or(e.nom.as_str(), |i| &e.nom[..i]).to_string(),
        _ => fiche_fichier(Path::new(programme), "FileDescription").unwrap_or_default(),
    };
    if nom.trim().is_empty() { e.nom.clone() } else { nom.trim().into() }
}
/// Deux services d'un même logiciel portent parfois le même nom clair : celui de Windows les distingue, ou leur nom interne si Windows aussi leur donne le même.
/// Pareil pour une appli du Store qui se lance en plusieurs parties.
pub fn distinguer(v: &mut [Element]) {
    let mut groupes: HashMap<(bool, String), Vec<usize>> = HashMap::new();
    for (i, x) in v.iter().enumerate().filter(|(_, x)| matches!(x.entree.source, Source::Service | Source::Store)) {
        groupes.entry((x.entree.source == Source::Store, x.fiche.nom.to_lowercase())).or_default().push(i);
    }
    for ((store, _), g) in groupes.into_iter().filter(|(_, g)| g.len() > 1) {
        let mut noms: Vec<&str> = g.iter().map(|i| v[*i].entree.affichage.as_str()).collect();
        noms.sort_unstable();
        noms.dedup();
        let memes = noms.len() < g.len();
        for i in g {
            let e = &v[i].entree;
            let plus = if store {
                let mut p = e.nom.rsplit('\\').next().unwrap_or("");
                for fin in ["Task", "Startup"] {
                    let coupe = p.len().saturating_sub(fin.len());
                    // Jamais tout le nom.
                    p = p.get(..coupe).filter(|r| !r.is_empty() && p[coupe..].eq_ignore_ascii_case(fin)).unwrap_or(p);
                }
                tf(" Partie « %1 ».", &[&p])
            } else {
                tf(" Service « %1 ».", &[if memes { &e.nom } else { &e.affichage }])
            };
            v[i].fiche.texte += &plus;
        }
    }
}

// --------------------------------------------------------- En marche, et lancer ------

/// `programmes` : ceux qui tournent. Le chemin manque quand l'appli se protège, comme un anti-triche.
fn ouverte(e: &Entree, programmes: &[Ouvert]) -> bool {
    if e.source == Source::Store {
        let paquet = e.nom.split('\\').next().unwrap_or("");
        let (nom, editeur) = paquet.split_once('_').unwrap_or((paquet, ""));
        let motif = format!("*\\WindowsApps\\{nom}_*__{editeur}\\*");
        return programmes.iter().any(|p| joker(&motif, &p.chemin));
    }
    let mut f = fichier_lance(&e.commande);
    let Some((dossier, nom)) = f.clone().rsplit_once('\\').map(|(d, n)| (d.to_string(), n.to_string())) else { return false };
    let mut nom = nom;
    // Discord passe par « Update.exe --processStart Discord.exe ».
    if let Some(i) = e.commande.to_lowercase().find("--processstart") {
        let suite = &e.commande[i + 14..];
        let vrai_nom: String = suite.trim_start().trim_start_matches('"').chars().take_while(|c| *c != '"' && !c.is_whitespace()).collect();
        if suite.starts_with(char::is_whitespace) && !vrai_nom.is_empty() {
            f = format!("{dossier}\\*\\{vrai_nom}");
            nom = vrai_nom;
        }
    }
    let court = nom.get(..nom.len().saturating_sub(4)).filter(|_| nom.to_lowercase().ends_with(".exe")).unwrap_or(&nom).to_string();
    programmes.iter().any(|p| p.nom.eq_ignore_ascii_case(&court) && (p.chemin.is_empty() || joker(&f, &p.chemin)))
}

/// Ce qu'il faut ouvrir pour lancer une entrée à la main, comme Windows l'aurait fait.
#[derive(Clone, Debug, PartialEq)]
pub enum Lancement {
    Programme(String, String),
    /// Une appli du Store.
    Famille(String),
}
impl Element {
    pub fn lancement(&self) -> Option<Lancement> {
        let e = &self.entree;
        match e.source {
            Source::DossierCU | Source::DossierLM => Some(Lancement::Programme(e.source.dossier()?.join(&e.nom).display().to_string(), String::new())),
            Source::Store => Some(Lancement::Famille(e.nom.split('\\').next()?.into())),
            _ => couper_commande(&e.commande).map(|(p, a)| Lancement::Programme(p, a)),
        }
    }
    pub fn lancable(&self) -> bool {
        !self.entree.actif && self.entree.verrou == Verrou::Aucun && !self.fiche.absent && self.lancement().is_some()
    }
}

// --------------------------------------------------------------- Changer ------

/// L'heure de Windows, en dixièmes de millionième de seconde.
fn heure() -> u64 {
    let f = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}
/// Les 12 octets d'un choix ; ce qui y était déjà compte.
fn nouvel_etat(avant: Option<Vec<u8>>, actif: bool, heure: u64) -> Vec<u8> {
    let mut o = vec![0u8; 12];
    o[0] = avant.map_or(2, |a| a[0] & 0xfe);
    if !actif {
        o[0] |= 1;
        o[4..].copy_from_slice(&heure.to_le_bytes());
    }
    o
}
/// Comme le Gestionnaire des tâches : l'entrée reste en place, seul son état change.
pub fn regler(source: Source, nom: &str, actif: bool) -> Rendu<()> {
    match source {
        Source::Tache => pc::tache_regler(nom, actif),
        Source::Service => {
            // Un départ différé le reste.
            let differe = pc::lire_nombre(&format!("{SERVICES}\\{nom}"), "DelayedAutostart").unwrap_or(0) != 0;
            pc::service_regler(nom, if !actif { Demarrage::Manuel } else if differe { Demarrage::AutoDiffere } else { Demarrage::Auto })
        }
        Source::Store => {
            let cle = format!("{STORE}\\{nom}");
            if !pc::existe(&cle) {
                return Err(t("cette appli n'est plus là"));
            }
            pc::ecrire(&cle, "State", &Reg::Mot(if actif { 2 } else { 1 }))?;
            if actif { pc::ecrire(&cle, "UserEnabledStartupOnce", &Reg::Mot(1)) } else { Ok(()) }
        }
        _ => pc::ecrire(&source.etats(), nom, &Reg::Octets(nouvel_etat(octets(&source.etats(), nom), actif, heure()))),
    }
}
/// Ouvre un service pour cette fois. Désactivé, il refuserait : il est permis un instant, puis remis comme il était.
fn lancer_service(nom: &str) -> Rendu<bool> {
    let desactive = pc::service_demarrage(nom) == Some(Demarrage::Coupe);
    if desactive {
        pc::service_regler(nom, Demarrage::Manuel)?;
    }
    let r = pc::quoi_qu_il_arrive(|| pc::service_demarrer(nom, Duration::from_secs(30)));
    if desactive {
        pc::service_regler(nom, Demarrage::Coupe)?;
    }
    r
}

/// Avec l'autorisation de Windows. Le nom demandé doit être une de ces entrées, et pas une que Windows ou un antivirus protège.
pub fn regler_admin(v: &Value, d: &Dossier) -> Rendu<Value> {
    let (nom, actif) = (mot(&v["Nom"]), vrai(&v["Actif"]));
    let inconnu = || t("demande inconnue");
    let source = Source::de(&mot(&v["Source"])).filter(|s| s.admin()).ok_or_else(inconnu)?;
    let connue = match source {
        Source::Service => des_services(d, true),
        Source::Tache => des_taches(d),
        Source::DossierLM => des_dossiers(),
        _ => du_registre(),
    };
    let e = connue.into_iter().find(|e| e.source == source && e.nom == nom && e.verrou == Verrou::Aucun).ok_or_else(inconnu)?;
    if v["Lancer"] == true && source == Source::Service {
        return lancer_service(&e.nom).map(|x| json!(x));
    }
    regler(source, &e.nom, actif).map(|_| Value::Null)
}

#[cfg(test)]
mod essais {
    use super::*;
    fn e(source: Source, nom: &str, commande: &str, actif: bool) -> Entree {
        Entree::nouvelle(source, nom, commande, actif)
    }
    #[test]
    fn applis_commandes() {
        let c = |s: &str| couper_commande(s).unwrap();
        assert_eq!(c("\"C:\\a b\\x.exe\" -s \"1\""), ("C:\\a b\\x.exe".into(), "-s \"1\"".into()));
        assert_eq!(c("C:\\a b\\x.exe.d\\y.EXE /q"), ("C:\\a b\\x.exe.d\\y.EXE".into(), "/q".into()));
        assert_eq!(c("%SystemRoot%\\x.exe").0, pc::etendre("%SystemRoot%\\x.exe"));
        assert!(couper_commande("rien du tout").is_none() && couper_commande("").is_none());
        for (commande, voulu) in [
            ("\"C:\\Windows\\powershell.exe\" -File \"C:\\é a\\s.ps1\" -x", "C:\\é a\\s.ps1"),
            ("conhost.exe --headless powershell.exe -File C:\\a\\b.ps1", "C:\\a\\b.ps1"),
            ("cmd.exe /c start \"\" \"C:\\p\\x.exe\" /min", "C:\\p\\x.exe"),
            ("rundll32.exe C:\\p\\y.dll,Entree", "C:\\p\\y.dll"),
            ("wscript.exe rien", "wscript.exe"),
            ("C:\\p\\jeu.exe C:\\p\\y.ps1", "C:\\p\\jeu.exe"),
        ] {
            assert_eq!(fichier_lance(commande), voulu, "{commande}");
        }
    }
    #[test]
    fn applis_octets() {
        assert_eq!(nouvel_etat(None, false, 7), [3, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(nouvel_etat(Some(vec![6, 1]), false, 1)[0], 7);
        assert_eq!(nouvel_etat(Some(vec![7, 1]), true, 1), [6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    #[test]
    fn applis_fiches() {
        crate::langue::forcer(None);
        let noms = Noms::de(&json!({
            "Programmes": [{ "Motif": "TrayCompact", "Nom": "TrayCompact (Opti Monor)", "Avis": "Garder", "Texte": "Barre." }, { "Motif": "Discord", "Nom": "Discord", "Avis": "Inutile", "Texte": "Discussion." }],
            "Services": [{ "Motif": "Creative Cloud", "Nom": "Creative Cloud", "Avis": "Inutile", "Texte": "Adobe." }]
        }));
        let f = noms.fiche(&e(Source::CU, "x", "\"C:\\Windows\\explorer.exe\" TrayCompact", true));
        assert_eq!((f.nom.as_str(), f.avis, f.absent), ("TrayCompact (Opti Monor)", Avis::Garder, false));
        let f = noms.fiche(&e(Source::CU, "Vieux", "\"C:\\nulle part\\vieux.exe\"", true));
        assert_eq!((f.nom.as_str(), f.avis, f.absent, f.texte.as_str()), ("Vieux", Avis::Inutile, true, "C:\\nulle part\\vieux.exe"));
        // Une tâche qui sert aussi à d'autres moments n'est jamais dite inutile.
        let f = noms.fiche(&Entree { aussi: true, ..e(Source::Tache, "\\A\\Discord", "\"C:\\Windows\\explorer.exe\" ", true) });
        assert!(f.avis == Avis::Selon && f.texte.starts_with("Discussion. Cette tâche planifiée"));
        assert_eq!(noms.fiche(&e(Source::Tache, "\\A\\Mise à jour", "\"C:\\Windows\\explorer.exe\" ", true)).texte, "C:\\Windows\\explorer.exe\nLancé par une tâche planifiée.");
        assert_eq!(noms.fiche(&e(Source::Store, "Editeur.Appli_8wek\\Tache", "", true)).nom, "Appli");
        assert_eq!(noms.fiche(&e(Source::DossierCU, "Mon jeu.lnk", "\"C:\\Windows\\explorer.exe\" ", true)).nom, "Mon jeu");
        assert_eq!(noms.fiche(&e(Source::LM, "Bureau", "C:\\Windows\\explorer.exe", true)).nom, fiche_fichier(Path::new("C:\\Windows\\explorer.exe"), "FileDescription").unwrap());
    }
    #[test]
    fn applis_noms_en_double() {
        crate::langue::forcer(None);
        let el = |source, nom: &str, affichage: &str, clair: &str| Element { entree: Entree { affichage: affichage.into(), ..e(source, nom, "", true) }, fiche: Fiche { nom: clair.into(), texte: "T.".into(), ..Default::default() } };
        let mut v = vec![
            el(Source::Service, "a", "Un", "Adobe"),
            el(Source::Service, "b", "Deux", "Adobe"),
            el(Source::Service, "c", "Pareil", "NVIDIA"),
            el(Source::Service, "d", "Pareil", "NVIDIA"),
            el(Source::Store, "P\\iCloudDriveStartupTask", "", "iCloud"),
            el(Source::Store, "P\\Startup", "", "iCloud"),
            el(Source::CU, "x", "", "iCloud"),
        ];
        distinguer(&mut v);
        assert_eq!(v.iter().map(|x| x.fiche.texte.as_str()).collect::<Vec<_>>(), ["T. Service « Un ».", "T. Service « Deux ».", "T. Service « c ».", "T. Service « d ».", "T. Partie « iCloudDrive ».", "T. Partie « Startup ».", "T."]);
    }
    #[test]
    fn applis_deja_ouvert() {
        let p = |nom: &str, chemin: &str| Ouvert { numero: 1, nom: nom.into(), chemin: chemin.into() };
        let v = [p("Discord", "C:\\D\\app-1\\Discord.exe"), p("vgtray", ""), p("Appli", "C:\\Program Files\\WindowsApps\\Ed.Appli_1_x64__abc\\Appli.exe"), p("autre", "C:\\ailleurs\\autre.exe")];
        let oui = |s, nom: &str, c: &str| ouverte(&e(s, nom, c, false), &v);
        assert!(oui(Source::CU, "Discord", "\"C:\\D\\Update.exe\" --processStart Discord.exe") && oui(Source::LM, "v", "\"C:\\Riot\\vgtray.exe\"") && oui(Source::Store, "Ed.Appli_abc\\T", ""));
        assert!(!oui(Source::CU, "autre", "C:\\ici\\autre.exe") && !oui(Source::Store, "Ed.Autre_abc\\T", "") && !oui(Source::CU, "x", ""));
    }
    /// Les vrais catalogues, et une vraie lecture de ce PC, sans rien changer.
    #[test]
    fn applis_lecture() {
        crate::langue::forcer(None);
        let d = Dossier(Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\donnees\\fr"));
        let v = lire_psd1(&d.0.join("Application\\Demarrage.psd1"));
        if v.is_null() {
            return; // un autre PC, sans les données d'essai
        }
        for x in liste(&v["Programmes"]).into_iter().chain(liste(&v["Services"])) {
            assert!(Motif::lire(&mot(&x["Motif"])).is_some(), "{x}");
        }
        let debut = std::time::Instant::now();
        let v = lire(&d);
        println!("{} entrées en {:?}", v.len(), debut.elapsed());
        for x in &v {
            println!("{}|{}|{:?}|{:?}|{}|{}|{}", x.entree.cle(), x.entree.actif, x.entree.verrou, x.fiche.avis, x.entree.ouvert, x.fiche.nom, x.fiche.texte.replace('\n', " / "));
            assert!(!x.fiche.nom.is_empty());
        }
    }
}
