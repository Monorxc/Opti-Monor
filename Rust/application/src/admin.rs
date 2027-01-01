//! Ce qui demande l'autorisation de Windows. Opti Monor se relance lui-même, avec les droits, pour un seul travail nommé dans la liste `ADMIN` d'un onglet, puis s'arrête.
//! Le résultat revient par un fichier du dossier de données, une ligne à la fois : les étapes, puis la fin.
use crate::donnees::{Dossier, Value};
use crate::langue::t;
use crate::pc::{self, Rendu};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

/// Un travail : ce qu'on lui demande, le dossier d'Opti Monor, et de quoi dire où il en est.
pub type Travail = fn(&Value, &Dossier, &mut dyn FnMut(Value)) -> Rendu<Value>;
const REFUS: &str = "Autorisation administrateur refusée : rien n'a été changé.";

fn trouver(nom: &str) -> Option<Travail> {
    crate::onglets::ADMIN.iter().copied().chain([crate::moteur::ADMIN, crate::jeu::ADMIN, crate::manettes::ADMIN, crate::sans_ghub::ADMIN, crate::sans_recherche::ADMIN, crate::visual::ADMIN, crate::fichiers::ADMIN, crate::reseau::ADMIN, crate::compagnons::ADMIN]).flatten().find(|x| x.0 == nom).map(|x| x.1)
}
/// La personne a répondu non à la question de Windows.
pub fn refuse(e: &str) -> bool {
    e == t(REFUS)
}
fn sauf(f: impl FnOnce() -> Rendu<Value>) -> Rendu<Value> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(t("Ce travail s'est arrêté avant la fin.")))
}

/// Fait un travail avec les droits. `suivre(None)` : l'autorisation est donnée, le travail commence. À appeler depuis un travail à part, jamais depuis la fenêtre.
pub fn demander(nom: &str, arg: Value, d: &Dossier, suivre: &mut dyn FnMut(Option<Value>)) -> Rendu<Value> {
    demander_si(nom, arg, d, &|| true, suivre)
}
/// Le programme lancé avec les droits par la demande en cours, ou celui-ci s'il les a déjà. À lire dans `suivre`.
static LANCE: AtomicU32 = AtomicU32::new(0);
pub fn lance() -> u32 {
    LANCE.load(Ordering::Relaxed)
}
/// Pareil, tant que c'est voulu. Abandonnée avant son tour, une demande ne fait plus apparaître la question de Windows ; après, son travail est laissé là et le tour passe au suivant : seulement pour un travail qui s'arrête de lui-même quand plus personne ne l'écoute.
pub fn demander_si(nom: &str, arg: Value, d: &Dossier, encore: &dyn Fn() -> bool, suivre: &mut dyn FnMut(Option<Value>)) -> Rendu<Value> {
    // Un seul à la fois : ils partagent le même fichier.
    static TOUR: Mutex<()> = Mutex::new(());
    let _tour = TOUR.lock().unwrap_or_else(|e| e.into_inner());
    if !encore() {
        return Err(t(REFUS));
    }
    if pc::a_blanc() || pc::administrateur() {
        let f = trouver(nom).ok_or_else(|| format!("travail inconnu : {nom}"))?;
        LANCE.store(std::process::id(), Ordering::Relaxed);
        suivre(None);
        return sauf(|| f(&arg, d, &mut |v| suivre(Some(v))));
    }
    // Un nom neuf à chaque fois : un travail abandonné peut encore tenir le sien.
    static COMBIEN: AtomicU32 = AtomicU32::new(0);
    let reponse = d.donnee(&format!("admin-{}-{}.txt", std::process::id(), COMBIEN.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_file(&reponse);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let q = |s: &str| pc::citer(s);
    let ligne = format!("--admin {} --arg {} --dossier {} --sid {} --reponse {}", q(nom), q(&arg.to_string()), q(&d.0.display().to_string()), q(&pc::sid()), q(&reponse.display().to_string()));
    let h = elever(&exe, &ligne)?;
    LANCE.store(unsafe { GetProcessId(h) }, Ordering::Relaxed);
    suivre(None);
    let fin = ecouter(h, &reponse, encore, suivre);
    unsafe {
        let _ = CloseHandle(h);
    }
    let _ = std::fs::remove_file(&reponse);
    fin.unwrap_or_else(|| Err(t("Ce travail s'est arrêté avant la fin.")))
}

/// Lance un programme avec les droits : Windows pose sa question, devant cette fenêtre. `refuse` dit si la personne a répondu non.
fn elever(exe: &std::path::Path, ligne: &str) -> Rendu<HANDLE> {
    // Pour les essais : la personne répond non.
    #[cfg(feature = "scenario")]
    if std::env::var_os("OPTI_ESSAI_REFUS").is_some() {
        return Err(t(REFUS));
    }
    let (exe, ligne) = (HSTRING::from(exe.as_os_str()), HSTRING::from(ligne));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(ligne.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe { ShellExecuteExW(&mut i) }.map(|_| i.hProcess).map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { t(REFUS) } else { e.message() })
}
/// Le même, jusqu'à ce qu'il ait fini : son code de fin. Au bout de deux minutes, il continue sans être attendu.
pub fn elever_et_attendre(exe: &std::path::Path, ligne: &str) -> Rendu<i32> {
    let h = unsafe { Owned::new(elever(exe, ligne)?) };
    let mut code = 0;
    unsafe {
        if WaitForSingleObject(*h, 120_000) != WAIT_OBJECT_0 {
            return Ok(-1);
        }
        GetExitCodeProcess(*h, &mut code).map_err(|e| e.message())?;
    }
    Ok(code as i32)
}

/// Lit la réponse à mesure qu'elle s'écrit, jusqu'à ce que ce programme finisse ou que plus personne ne veuille l'attendre.
fn ecouter(h: HANDLE, reponse: &std::path::Path, encore: &dyn Fn() -> bool, suivre: &mut dyn FnMut(Option<Value>)) -> Option<Rendu<Value>> {
    let (mut lues, mut fin) = (0, None);
    loop {
        let arrete = unsafe { WaitForSingleObject(h, 120) } == WAIT_OBJECT_0;
        let texte = std::fs::read_to_string(reponse).unwrap_or_default();
        // Une ligne sans fin est encore en train de s'écrire.
        let entieres = texte.matches('\n').count();
        for l in texte.lines().take(entieres).skip(lues) {
            let v: Value = serde_json::from_str(l).unwrap_or_default();
            if let Some(x) = v.get("fin") {
                fin = Some(Ok(x.clone()));
            } else if let Some(x) = v.get("erreur") {
                fin = Some(Err(x.as_str().unwrap_or_default().to_string()));
            } else if let Some(x) = v.get("etape") {
                suivre(Some(x.clone()));
            }
        }
        lues = entieres;
        if arrete || !encore() {
            break;
        }
    }
    fin
}

/// Opti Monor relancé avec les droits : fait son travail et rend vrai. Sinon, ce lancement est ordinaire.
pub fn executer(args: &[String]) -> bool {
    let apres = |nom: &str| args.iter().position(|a| a == nom).and_then(|i| args.get(i + 1)).cloned();
    let Some(nom) = apres("--admin") else { return false };
    let (Some(d), Some(reponse)) = (apres("--dossier").map(|d| Dossier(PathBuf::from(d))), apres("--reponse").map(PathBuf::from)) else { return true };
    // Seulement dans le dossier de données d'Opti Monor : ces droits n'écrivent pas ailleurs pour quelqu'un d'autre.
    // Et toujours un fichier neuf, jamais un qui serait déjà là.
    if reponse.parent() != d.donnee("x").parent() {
        return true;
    }
    // Le compte de la personne sert à trouver ses réglages, et à lui réserver ce qui est lu pour elle : il est vérifié, pas cru.
    let pid = demandeur(&reponse);
    let sid = apres("--sid").unwrap_or_default();
    if !personne(&sid) || pid.is_some_and(|p| !est_a(p, &sid)) || (pid.is_none() && nom != SANS_DEMANDEUR) {
        return true;
    }
    DEMANDEUR.store(pid.unwrap_or(0), Ordering::Relaxed);
    // Gardé ouvert du début à la fin : rouvert par son nom, il pourrait avoir été remplacé par un lien vers ailleurs.
    let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(&reponse) else { return true };
    crate::langue::charger(&d.0);
    *pc::COMPTE.write().unwrap_or_else(|e| e.into_inner()) = sid;
    let arg = apres("--arg").and_then(|a| serde_json::from_str(&a).ok()).unwrap_or(Value::Null);
    let mut noter = |v: Value| {
        let _ = f.write_all(format!("{v}\n").as_bytes());
    };
    let r = match trouver(&nom) {
        Some(f) => sauf(|| f(&arg, &d, &mut |v| noter(json!({ "etape": v })))),
        None => Err(format!("travail inconnu : {nom}")),
    };
    noter(match r {
        Ok(v) => json!({ "fin": v }),
        Err(e) => json!({ "erreur": e }),
    });
    // Le temps que l'autre lise la dernière ligne, même si l'antivirus la regarde.
    std::thread::sleep(Duration::from_millis(30));
    // Celui qui a demandé efface la réponse après l'avoir lue. S'il n'est plus là, personne d'autre ne le fera.
    if pid.is_some_and(parti) {
        let _ = std::fs::remove_file(&reponse);
    }
    true
}
/// Le seul travail lancé par un autre qui a déjà les droits, et qui n'attend pas la réponse : la suite du nettoyage.
const SANS_DEMANDEUR: &str = "nettoyer-suite";
static DEMANDEUR: AtomicU32 = AtomicU32::new(0);
/// Le programme qui a demandé ce travail. Celui-ci, s'il avait déjà les droits.
pub fn qui_demande() -> u32 {
    match DEMANDEUR.load(Ordering::Relaxed) {
        0 => std::process::id(),
        n => n,
    }
}
/// Le compte de la personne qui a demandé, même si l'autorisation vient d'un autre.
pub fn compte() -> String {
    Some(pc::COMPTE.read().unwrap_or_else(|e| e.into_inner()).clone()).filter(|c| !c.is_empty()).unwrap_or_else(pc::sid)
}
/// « admin-1234-5.txt » : le programme 1234.
fn demandeur(reponse: &std::path::Path) -> Option<u32> {
    let (pid, n) = reponse.file_name()?.to_str()?.strip_prefix("admin-")?.strip_suffix(".txt")?.split_once('-')?;
    n.parse::<u32>().ok().and(pid.parse().ok())
}
/// Le compte d'une personne de ce PC : elle y a un dossier. Jamais un groupe (« Tout le monde »...), ni un compte de Windows.
pub fn personne(sid: &str) -> bool {
    let nombres = |s: &str| !s.is_empty() && s.split('-').all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
    ["S-1-5-21-", "S-1-12-1-"].iter().any(|d| sid.strip_prefix(d).is_some_and(nombres)) && pc::existe(&format!("HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ProfileList\\{sid}"))
}
/// Ce programme est-il ouvert par ce compte ?
fn est_a(pid: u32, sid: &str) -> bool {
    match sid_du_programme(pid).or_else(|| sid_par_la_liste(pid)) {
        Some(s) => s == sid,
        // Windows ne le dit pas : le compte de celui-ci ne donne rien de plus à personne. Un autre, non.
        None => sid == pc::sid(),
    }
}
fn sid_du_programme(pid: u32) -> Option<String> {
    let h = unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?) };
    Some(pc::sid_de(*h)).filter(|s| !s.is_empty())
}
/// Le même, dans la liste que Windows donne à un administrateur : elle dit aussi le compte des programmes d'une autre personne.
fn sid_par_la_liste(pid: u32) -> Option<String> {
    use windows::Win32::System::RemoteDesktop::*;
    unsafe {
        let (mut p, mut n) = (std::ptr::null_mut::<WTS_PROCESS_INFOW>(), 0);
        WTSEnumerateProcessesW(None, 0, 1, &mut p, &mut n).ok()?;
        let s = std::slice::from_raw_parts(p, n as usize).iter().find(|x| x.ProcessId == pid).map(|x| pc::texte_sid(x.pUserSid));
        WTSFreeMemory(p.cast());
        s.filter(|s| !s.is_empty())
    }
}
/// Ce programme n'est plus là. Dans le doute, il y est encore.
fn parti(pid: u32) -> bool {
    unsafe {
        match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(h) => WaitForSingleObject(*Owned::new(h), 0) == WAIT_OBJECT_0,
            Err(e) => e.code() == ERROR_INVALID_PARAMETER.to_hresult(),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Le compte est celui du programme qui demande, et de personne d'autre.
    #[test]
    fn le_bon_compte() {
        let (moi, ici) = (pc::sid(), std::process::id());
        assert!(personne(&moi) && est_a(ici, &moi) && compte() == moi && qui_demande() == ici);
        // Tout le monde, les comptes connectés, les administrateurs, les utilisateurs, Windows, et n'importe quoi.
        for s in ["S-1-1-0", "S-1-5-11", "S-1-5-32-544", "S-1-5-32-545", "S-1-5-18", "S-1-5-21-1-2-3-513", "S-1-5-21-", "S-1-5-21-1\\..", "WD", ""] {
            assert!(!personne(s) && !est_a(ici, s), "{s}");
        }
        assert_eq!(sid_du_programme(ici), Some(moi.clone()));
        assert!(sid_par_la_liste(ici).is_none_or(|s| s == moi));
        // Un programme qui n'existe pas n'est à personne.
        assert!(sid_du_programme(3).is_none() && sid_par_la_liste(3).is_none());
        // Refusé avant d'écrire quoi que ce soit.
        let d = std::env::temp_dir().join(format!("opti-sid-{ici}"));
        std::fs::create_dir_all(Dossier(d.clone()).donnee("")).unwrap();
        for (nom, sid, f) in [("rien", "S-1-1-0", format!("admin-{ici}-1.txt")), ("rien", moi.as_str(), "admin-3-x.txt".into()), ("rien", moi.as_str(), "nettoyage-reponse.txt".into())] {
            let f = Dossier(d.clone()).donnee(&f);
            assert!(executer(&["--admin", nom, "--dossier", &d.display().to_string(), "--sid", sid, "--reponse", &f.display().to_string()].map(String::from)));
            assert!(!f.exists(), "{sid}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// « Arrêter » pendant le travail : le tour est rendu tout de suite, sans attendre la fin de l'autre programme.
    #[test]
    fn abandonnee_en_route() {
        use windows::Win32::System::Threading::{CreateEventW, SetEvent};
        let f = std::env::temp_dir().join(format!("opti-ecouter-{}.txt", std::process::id()));
        std::fs::write(&f, "{\"etape\":1}\n{\"etape\":2}\n{\"fin\":").unwrap();
        // Un signal à la place de l'autre programme, qui ne finit pas : un vrai garderait ouverts les fichiers des essais voisins.
        let p = unsafe { Owned::new(CreateEventW(None, true, false, None).unwrap()) };
        let (vus, t) = (std::cell::RefCell::new(vec![]), std::time::Instant::now());
        let r = ecouter(*p, &f, &|| vus.borrow().len() < 2, &mut |v| vus.borrow_mut().push(v));
        let temps = t.elapsed();
        unsafe { SetEvent(*p).unwrap() };
        // Fini : la dernière ligne est lue, même si plus personne ne la voulait.
        std::fs::write(&f, "{\"fin\":7}\n").unwrap();
        let fin = ecouter(*p, &f, &|| false, &mut |_| ());
        std::fs::remove_file(&f).unwrap();
        assert!(r.is_none() && temps < Duration::from_secs(3), "{temps:?}");
        assert_eq!((vus.into_inner(), fin), (vec![Some(json!(1)), Some(json!(2))], Some(Ok(json!(7)))));
    }
    #[test]
    fn abandonnee_avant_son_tour() {
        let d = Dossier(std::env::temp_dir().join("opti-rien"));
        // Un travail qui n'existe pas : même sans ce refus, rien ne serait fait.
        assert!(demander_si("rien", Value::Null, &d, &|| false, &mut |_| panic!("rien ne commence")).is_err_and(|e| refuse(&e)));
    }
    #[test]
    fn celui_qui_a_demande() {
        assert_eq!(demandeur(std::path::Path::new("C:\\x\\admin-1234-56.txt")), Some(1234));
        assert!(["admin-.txt", "admin-1.txt", "admin-1-.txt", "admin-1-2.bin", "admin-x-2.txt", "reglages.txt"].iter().all(|f| demandeur(std::path::Path::new(f)).is_none()));
        assert!(!parti(std::process::id()));
        let mut p = std::process::Command::new("cmd").args(["/c", "exit"]).spawn().unwrap();
        p.wait().unwrap();
        // `p` le tient encore : Windows le connaît, mais il a fini.
        assert!(parti(p.id()));
    }
}
