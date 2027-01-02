//! Les programmes que Windows ouvre au démarrage, quand l'Explorateur n'est pas là pour le faire : les mêmes que lui, une seule fois.
//!
//! Il note dans une clé de cette session que c'est fait, et ne recommence pas. On lit et on pose les mêmes marques : si on le rappelle plus
//! tard, il ne rouvre rien ; s'il l'a déjà fait, nous non plus. Un programme éteint dans le Gestionnaire des tâches reste éteint.
use crate::depart::{lire_dans, Cle, Racine};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;

const VERSION: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
const VERSION_32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion";
/// Entre deux programmes : tous d'un coup, ils se gêneraient et la barre avec eux.
const ESPACE: Duration = Duration::from_millis(400);
/// Un programme de « une seule fois » se termine d'abord, comme avec Windows, mais pas sans fin.
const UNE_FOIS: u32 = 60_000;
/// Un programme à fenêtre noire ouvert pendant que le Terminal se ferme n'arrive pas à démarrer (mesuré : 2 sur 225 ; avec l'Explorateur,
/// plus lent, aucun). Windows renonce au bout de trois secondes, avec ce code : rien du programme n'a tourné, le redemander ne le double pas.
const PAS_DEMARRE: u32 = 0xC000_0142;
const RENONCER: Duration = Duration::from_secs(8);
const REDEMANDER: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Programme {
    pub nom: String,
    pub quoi: Quoi,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Quoi {
    /// La commande telle qu'elle est écrite dans le registre.
    Commande(String),
    /// Un raccourci ou un fichier d'un dossier Démarrage.
    Fichier(PathBuf),
}

/// Les valeurs d'une clé, dans l'ordre où Windows les garde.
fn valeurs(r: Racine, chemin: &str) -> Vec<(String, String)> {
    let Some(c) = r.ouvrir(PCWSTR(HSTRING::from(chemin).as_ptr()), false) else { return vec![] };
    let mut v = vec![];
    for i in 0.. {
        let (mut nom, mut n) = ([0u16; 16384], 16384u32);
        if unsafe { RegEnumValueW(c.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None) }.is_err() {
            break;
        }
        let nom = String::from_utf16_lossy(&nom[..n as usize]);
        if let Some(x) = lire_dans(&c, PCWSTR(HSTRING::from(&nom).as_ptr())).filter(|x| x.genre == REG_SZ.0 || x.genre == REG_EXPAND_SZ.0) {
            let t = x.en_texte();
            if !t.trim().is_empty() {
                v.push((nom, if x.genre == REG_EXPAND_SZ.0 { developper(&t) } else { t }));
            }
        }
    }
    v
}
fn developper(t: &str) -> String {
    let t = HSTRING::from(t);
    unsafe {
        let n = ExpandEnvironmentStringsW(&t, None);
        let mut v = vec![0u16; n as usize + 1];
        let n = ExpandEnvironmentStringsW(&t, Some(&mut v)) as usize;
        String::from_utf16_lossy(&v[..n.saturating_sub(1).min(v.len())])
    }
}
/// Le Gestionnaire des tâches note un programme éteint par un nombre impair.
fn eteint(r: Racine, rayon: &str, nom: &str) -> bool {
    let c = HSTRING::from(format!("{VERSION}\\Explorer\\StartupApproved\\{rayon}"));
    r.lire(PCWSTR(c.as_ptr()), PCWSTR(HSTRING::from(nom).as_ptr())).is_some_and(|v| v.octets.first().is_some_and(|o| o & 1 == 1))
}
/// Une règle de ce PC, posée pour tout le monde ou pour la personne.
fn regle(moi: Racine, tous: Racine, nom: PCWSTR) -> bool {
    let c = HSTRING::from(format!("{VERSION}\\Policies\\Explorer"));
    [moi, tous].iter().any(|r| r.lire(PCWSTR(c.as_ptr()), nom).is_some_and(|v| v.en_nombre() != 0))
}
/// Tous ceux de chaque ouverture, dans l'ordre de l'Explorateur : ceux d'une règle, ceux du PC, ceux de la personne, ceux de 32 bits, puis
/// les dossiers.
pub fn a_chaque_fois(moi: Racine, tous: Racine, dossiers: &[(Racine, PathBuf)]) -> Vec<Programme> {
    // « Exécuter ces programmes à l'ouverture de session » : une règle à part. Ni le Gestionnaire des tâches, ni les règles qui coupent les
    // listes ordinaires ne les éteignent.
    let mut v: Vec<Programme> = [tous, moi].into_iter().flat_map(|r| valeurs(r, &format!("{VERSION}\\Policies\\Explorer\\Run"))).map(|(nom, c)| Programme { nom, quoi: Quoi::Commande(c) }).collect();
    for (r, version, rayon, interdit) in [
        (tous, VERSION, "Run", w!("DisableLocalMachineRun")),
        (moi, VERSION, "Run", w!("DisableCurrentUserRun")),
        (tous, VERSION_32, "Run32", w!("DisableLocalMachineRun")),
    ] {
        if regle(moi, tous, interdit) {
            continue;
        }
        v.extend(valeurs(r, &format!("{version}\\Run")).into_iter().filter(|(n, _)| !eteint(r, rayon, n)).map(|(nom, c)| Programme { nom, quoi: Quoi::Commande(c) }));
    }
    for (r, d) in dossiers {
        let mut f: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| f.is_file() && !cache(f)).collect();
        f.sort();
        for f in f {
            let nom = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !nom.eq_ignore_ascii_case("desktop.ini") && !eteint(*r, "StartupFolder", &nom) {
                v.push(Programme { nom, quoi: Quoi::Fichier(f) });
            }
        }
    }
    v
}
fn cache(f: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    f.metadata().is_ok_and(|m| m.file_attributes() & 2 != 0)
}
/// « Une seule fois », pour la personne : retirée avant de s'ouvrir, ou après si son nom commence par « ! ». Ceux du PC demandent des droits
/// d'administrateur : l'Explorateur d'un compte ordinaire ne les ouvre pas non plus.
fn une_seule_fois(moi: Racine, ouvrir: &dyn Fn(&Programme) -> Option<HANDLE>) {
    let c = HSTRING::from(format!("{VERSION}\\RunOnce"));
    let retirer = |n: &str| moi.mettre(PCWSTR(c.as_ptr()), PCWSTR(HSTRING::from(n).as_ptr()), None);
    for (nom, commande) in valeurs(moi, &c.to_string_lossy()) {
        let apres = nom.starts_with('!');
        if !apres && !retirer(&nom) {
            continue; // elle se rouvrirait à chaque fois
        }
        if let Some(h) = ouvrir(&Programme { nom: nom.clone(), quoi: Quoi::Commande(commande) }) {
            let _ = unsafe { WaitForSingleObject(h, UNE_FOIS) };
            fermer(h);
        }
        if apres {
            retirer(&nom);
        }
    }
}

/// Ce que seul l'Explorateur finit : ce qu'une installation a laissé pour la prochaine ouverture (`RunOnce` du PC), et les réglages par
/// personne de certains programmes (« Active Setup » : navigateurs surtout, rares et seulement après une mise à jour).
pub fn a_finir(moi: Racine, tous: Racine) -> Option<String> {
    let mut v: Vec<String> = [VERSION, VERSION_32].iter().flat_map(|r| valeurs(tous, &format!("{r}\\RunOnce"))).map(|x| x.0).collect();
    for base in ["Software\\Microsoft\\Active Setup\\Installed Components", "Software\\WOW6432Node\\Microsoft\\Active Setup\\Installed Components"] {
        for c in sous_cles(tous, base) {
            let lire = |r: Racine, n: PCWSTR| r.lire(PCWSTR(HSTRING::from(format!("{base}\\{c}")).as_ptr()), n);
            let la = lire(tous, w!("StubPath")).is_some_and(|x| !x.en_texte().trim().is_empty()) && lire(tous, w!("IsInstalled")).is_none_or(|x| x.en_nombre() != 0);
            let version = |r| lire(r, w!("Version")).map(|x| numeros(&x.en_texte()));
            let faite = match version(tous) {
                Some(n) => version(moi).is_some_and(|m| m >= n),
                None => existe(moi, &format!("{base}\\{c}")),
            };
            if la && !faite {
                v.push(c);
            }
        }
    }
    (!v.is_empty()).then(|| v.join(", "))
}
fn numeros(t: &str) -> Vec<u64> {
    t.split([',', '.']).map(|n| n.trim().parse().unwrap_or(0)).collect()
}
fn existe(r: Racine, chemin: &str) -> bool {
    r.ouvrir(PCWSTR(HSTRING::from(chemin).as_ptr()), false).is_some()
}
fn sous_cles(r: Racine, chemin: &str) -> Vec<String> {
    let Some(c) = r.ouvrir(PCWSTR(HSTRING::from(chemin).as_ptr()), false) else { return vec![] };
    let mut v = vec![];
    for i in 0.. {
        let (mut nom, mut n) = ([0u16; 256], 256u32);
        if unsafe { RegEnumKeyExW(c.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None) }.is_err() {
            break;
        }
        v.push(String::from_utf16_lossy(&nom[..n as usize]));
    }
    v
}

/// Pose la marque de l'Explorateur pour cette session. Faux si elle y était déjà : c'est fait.
fn marquer(moi: Racine, session: u32, nom: &str) -> bool {
    let c = HSTRING::from(format!("{VERSION}\\Explorer\\SessionInfo\\{session}\\{nom}"));
    let (mut h, mut d) = (HKEY::default(), REG_CREATE_KEY_DISPOSITION::default());
    unsafe {
        if RegCreateKeyExW(moi.0, &c, None, None, REG_OPTION_VOLATILE, KEY_WRITE | KEY_WOW64_64KEY, None, &mut h, Some(&mut d)).is_err() {
            return true; // sans marque possible, mieux vaut deux fois que pas du tout
        }
        drop(Cle(h));
    }
    d == REG_CREATED_NEW_KEY
}

fn fermer(h: HANDLE) {
    let _ = unsafe { CloseHandle(h) };
}
fn pas_demarre(h: HANDLE) -> bool {
    let mut c = 0;
    unsafe { WaitForSingleObject(h, 0) == WAIT_OBJECT_0 && GetExitCodeProcess(h, &mut c).is_ok() && c == PAS_DEMARRE }
}
/// Redemande ceux que Windows n'a pas su démarrer, une fois les autres tranquilles. Rend leurs noms.
fn redemander(mut ouverts: Vec<(&Programme, HANDLE)>, renoncer: Duration, espace: Duration, ouvrir: &dyn Fn(&Programme) -> Option<HANDLE>) -> Vec<String> {
    let mut noms = vec![];
    for tour in 0..=REDEMANDER {
        let limite = std::time::Instant::now() + renoncer;
        while std::time::Instant::now() < limite && ouverts.iter().any(|(_, h)| unsafe { WaitForSingleObject(*h, 0) } == WAIT_TIMEOUT) {
            std::thread::sleep(Duration::from_millis(200).min(renoncer));
        }
        let (rates, bons): (Vec<_>, Vec<_>) = ouverts.into_iter().partition(|(_, h)| pas_demarre(*h));
        bons.into_iter().chain(rates.iter().copied()).for_each(|(_, h)| fermer(h));
        ouverts = vec![];
        if rates.is_empty() || tour == REDEMANDER {
            break;
        }
        for (p, _) in rates {
            noms.push(p.nom.clone());
            ouverts.extend(ouvrir(p).map(|h| (p, h)));
            std::thread::sleep(espace);
        }
    }
    noms
}

/// Ouvre une commande du registre comme Windows : telle quelle, puis en laissant Windows trouver avec quoi ouvrir le fichier.
fn ouvrir(p: &Programme, noter: &dyn Fn(&str)) -> Option<HANDLE> {
    let r = match &p.quoi {
        Quoi::Commande(c) => lancer(c).or_else(|e| if e.code() == ERROR_ELEVATION_REQUIRED.to_hresult() { Err(e) } else { couper(c).map_or(Err(e), |(f, a)| par_windows(&f, &a)) }),
        Quoi::Fichier(f) => par_windows(&f.to_string_lossy(), ""),
    };
    match r {
        Ok(h) => h,
        // Windows n'ouvre pas non plus au démarrage un programme qui demande une autorisation.
        Err(e) => {
            noter(&format!("programme du démarrage non ouvert : {} ({:#x})", p.nom, e.code().0));
            None
        }
    }
}
fn lancer(commande: &str) -> Result<Option<HANDLE>> {
    let mut c: Vec<u16> = commande.encode_utf16().chain([0]).collect();
    let s = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut p = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(None, Some(PWSTR(c.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &s, &mut p)?;
        let _ = CloseHandle(p.hThread);
    }
    Ok(Some(p.hProcess))
}
/// Le fichier et ce qui le suit.
fn couper(c: &str) -> Option<(String, String)> {
    let c = c.trim();
    let (f, a) = match c.strip_prefix('"') {
        Some(r) => r.split_once('"')?,
        None => c.split_once(' ').unwrap_or((c, "")),
    };
    (!f.is_empty()).then(|| (f.to_string(), a.trim().to_string()))
}
fn par_windows(fichier: &str, args: &str) -> Result<Option<HANDLE>> {
    let (f, a) = (HSTRING::from(fichier), HSTRING::from(args));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpFile: PCWSTR(f.as_ptr()),
        lpParameters: PCWSTR(a.as_ptr()),
        nShow: 1,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut i)? };
    Ok((!i.hProcess.is_invalid()).then_some(i.hProcess))
}
fn dossier(quel: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(quel, KF_FLAG_DEFAULT, None).ok()?;
        let t = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        t.map(PathBuf::from)
    }
}

/// `--programmes`. Rend 0 si c'est fait, 1 si ça l'était déjà.
pub fn tout_ouvrir(_: &[String], noter: &dyn Fn(&str)) -> i32 {
    let (moi, tous) = (Racine(HKEY_CURRENT_USER), Racine(HKEY_LOCAL_MACHINE));
    let mut session = 0;
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    // Les marques d'abord, comme l'Explorateur : rappelé pendant ce temps, il ne recommence pas.
    let (cles, dossiers) = (marquer(moi, session, "RunStuffHasBeenRun"), marquer(moi, session, "StartupHasBeenRun"));
    if !cles && !dossiers {
        noter("programmes du démarrage : déjà ouverts par Windows");
        return 1;
    }
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
    let ouvrir = |p: &Programme| ouvrir(p, noter);
    let d: Vec<(Racine, PathBuf)> = [(tous, FOLDERID_CommonStartup), (moi, FOLDERID_Startup)].iter().filter_map(|(r, g)| Some((*r, dossier(g)?))).collect();
    let v: Vec<Programme> = a_chaque_fois(moi, tous, &d).into_iter().filter(|p| if matches!(p.quoi, Quoi::Fichier(_)) { dossiers } else { cles }).collect();
    // Comme ouverts par l'Explorateur : depuis le dossier de Windows.
    if let Some(w) = std::env::var_os("SystemRoot") {
        let _ = std::env::set_current_dir(Path::new(&w).join("System32"));
    }
    let mut ouverts = vec![];
    for p in &v {
        ouverts.extend(ouvrir(p).map(|h| (p, h)));
        std::thread::sleep(ESPACE);
    }
    // En dernier, comme lui.
    if cles {
        une_seule_fois(moi, &|p| {
            let h = ouvrir(p)?;
            let _ = unsafe { WaitForSingleObject(h, UNE_FOIS) };
            if !pas_demarre(h) {
                return Some(h);
            }
            fermer(h);
            noter(&format!("programme du démarrage redemandé : {}", p.nom));
            std::thread::sleep(ESPACE * 3);
            ouvrir(p)
        });
    }
    for n in redemander(ouverts, RENONCER, ESPACE * 3, &ouvrir) {
        noter(&format!("programme du démarrage redemandé : {n}"));
    }
    noter(&format!("programmes du démarrage : {} demandés", v.len()));
    0
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::depart::{essais::Faux, Valeur};
    use std::cell::RefCell;
    fn mettre(r: Racine, c: &str, n: &str, v: Valeur) {
        assert!(r.mettre(PCWSTR(HSTRING::from(c).as_ptr()), PCWSTR(HSTRING::from(n).as_ptr()), Some(&v)));
    }
    fn non() -> Valeur {
        Valeur { genre: REG_BINARY.0, octets: vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] }
    }
    fn noms(v: &[Programme]) -> Vec<&str> {
        v.iter().map(|p| p.nom.as_str()).collect()
    }
    #[test]
    fn seul_celui_qui_n_a_pas_demarre_est_redemande() {
        let p = |nom: &str, code: u32| (Programme { nom: nom.into(), quoi: Quoi::Commande(String::new()) }, code);
        let v = [p("bon", 0), p("faute à lui", 1), p("pas démarré", PAS_DEMARRE)];
        let finir = |code: u32| {
            use std::os::windows::process::CommandExt;
            let c = std::process::Command::new("cmd.exe").raw_arg(format!("/d /c exit {}", code as i32)).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
            HANDLE(std::os::windows::io::IntoRawHandle::into_raw_handle(c) as _)
        };
        for (suite, fois) in [(0, 1), (PAS_DEMARRE, REDEMANDER)] {
            let demandes = RefCell::new(vec![]);
            let noms = redemander(v.iter().map(|(p, c)| (p, finir(*c))).collect(), Duration::from_secs(5), Duration::ZERO, &|p| {
                demandes.borrow_mut().push(p.nom.clone());
                Some(finir(suite))
            });
            assert_eq!(noms, vec!["pas démarré"; fois]);
            assert_eq!(*demandes.borrow(), noms);
        }
    }
    #[test]
    fn les_memes_que_l_explorateur_sans_ceux_qui_sont_eteints() {
        let (a, b) = (Faux::nouveau("run-moi"), Faux::nouveau("run-tous"));
        let (moi, tous) = (a.0, b.0);
        let run = format!("{VERSION}\\Run");
        mettre(tous, &run, "pc", Valeur::texte("pc.exe"));
        mettre(tous, &run, "pc-non", Valeur::texte("x.exe"));
        mettre(tous, &format!("{VERSION}\\Explorer\\StartupApproved\\Run"), "pc-non", non());
        mettre(tous, &format!("{VERSION_32}\\Run"), "pc32", Valeur::texte("pc32.exe"));
        mettre(moi, &run, "moi", Valeur { genre: REG_EXPAND_SZ.0, ..Valeur::texte("%SystemRoot%\\a.exe /b") });
        mettre(moi, &run, "vide", Valeur::texte(""));
        mettre(moi, &format!("{VERSION}\\Explorer\\StartupApproved\\Run"), "moi", Valeur { octets: vec![2; 12], ..non() });
        let d = std::env::temp_dir().join(format!("opti-ouverture-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["b.lnk", "a.cmd", "desktop.ini", "coupe.lnk"] {
            std::fs::write(d.join(f), "").unwrap();
        }
        mettre(moi, &format!("{VERSION}\\Explorer\\StartupApproved\\StartupFolder"), "coupe.lnk", non());
        let v = a_chaque_fois(moi, tous, &[(moi, d.clone())]);
        assert_eq!(noms(&v), ["pc", "moi", "pc32", "a.cmd", "b.lnk"]);
        assert!(matches!(&v[1].quoi, Quoi::Commande(c) if c.to_lowercase().ends_with("windows\\a.exe /b")), "{:?}", v[1]);
        mettre(moi, &format!("{VERSION}\\Policies\\Explorer"), "DisableLocalMachineRun", Valeur::nombre(1));
        assert_eq!(noms(&a_chaque_fois(moi, tous, &[])), ["moi"]);
        // Ceux d'une règle : d'abord, et quoi que disent les autres réglages.
        let regle = format!("{VERSION}\\Policies\\Explorer\\Run");
        mettre(moi, &regle, "1", Valeur::texte("regle-moi.exe"));
        mettre(tous, &regle, "2", Valeur::texte("regle-pc.exe"));
        mettre(tous, &format!("{VERSION}\\Explorer\\StartupApproved\\Run"), "2", non());
        assert_eq!(noms(&a_chaque_fois(moi, tous, &[])), ["2", "1", "moi"]);
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn une_seule_fois_ne_revient_pas() {
        let f = Faux::nouveau("once");
        let moi = f.0;
        let c = format!("{VERSION}\\RunOnce");
        mettre(moi, &c, "a", Valeur::texte("a.exe"));
        mettre(moi, &c, "!b", Valeur::texte("b.exe"));
        let vus = RefCell::new(vec![]);
        une_seule_fois(moi, &|p| {
            // Au moment de s'ouvrir : « a » est déjà retiré, « !b » ne l'est pas encore.
            vus.borrow_mut().push((p.nom.clone(), valeurs(moi, &c).iter().any(|x| x.0 == p.nom)));
            None
        });
        assert_eq!(vus.into_inner(), [("a".to_string(), false), ("!b".to_string(), true)]);
        assert!(valeurs(moi, &c).is_empty());
    }
    #[test]
    fn ce_qui_attend_l_explorateur() {
        let (a, b) = (Faux::nouveau("finir-moi"), Faux::nouveau("finir-tous"));
        let (moi, tous) = (a.0, b.0);
        assert_eq!(a_finir(moi, tous), None);
        let c = "Software\\Microsoft\\Active Setup\\Installed Components\\{X}";
        mettre(tous, c, "StubPath", Valeur::texte("x.exe"));
        mettre(tous, c, "Version", Valeur::texte("43,0,0,0"));
        assert_eq!(a_finir(moi, tous).as_deref(), Some("{X}"));
        mettre(moi, c, "Version", Valeur::texte("9,0,0,0"));
        assert!(a_finir(moi, tous).is_some(), "9 est avant 43");
        mettre(moi, c, "Version", Valeur::texte("43,0,0,0"));
        assert_eq!(a_finir(moi, tous), None);
        mettre(tous, &format!("{VERSION}\\RunOnce"), "suite", Valeur::texte("y.exe"));
        assert_eq!(a_finir(moi, tous).as_deref(), Some("suite"));
    }
    #[test]
    fn une_marque_ne_se_pose_qu_une_fois() {
        let f = Faux::nouveau("marques");
        assert!(marquer(f.0, 5, "RunStuffHasBeenRun") && !marquer(f.0, 5, "RunStuffHasBeenRun"));
        assert!(marquer(f.0, 5, "StartupHasBeenRun") && marquer(f.0, 6, "RunStuffHasBeenRun"));
    }
    #[test]
    fn la_commande_se_coupe_au_bon_endroit() {
        assert_eq!(couper(r#""C:\a b\c.lnk" /x "y z""#), Some((r"C:\a b\c.lnk".into(), r#"/x "y z""#.into())));
        assert_eq!(couper("c.lnk"), Some(("c.lnk".into(), String::new())));
        assert_eq!(couper("  "), None);
    }
}
