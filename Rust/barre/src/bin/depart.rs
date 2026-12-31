//! `Depart.exe` : ce que Windows ouvre à la place de l'Explorateur, si la personne l'a demandé (voir `depart.rs`). Tout petit, sans fenêtre, et
//! parti dès que le bureau est là.
//!
//!   Depart.exe --ouvrir-la-session   le travail de Windows seulement : ouvre la barre, attend la preuve qu'elle tient la place, sinon l'Explorateur
//!   Depart.exe --travail [--arme]     la suite, sous la garde d'un interpréteur de commandes (voir `depart::garde`)
//!   Depart.exe --activer             0 fait ; 2 dossier, 3 un autre programme, 4 une règle, 5 pas pu écrire, 6 la barre ne remplace pas encore l'Explorateur
//!   Depart.exe --revenir             remet l'ouverture comme avant ; 0 fait
//!   Depart.exe --etat                0 éteint, 1 allumé, 2 allumé mais pas prêt (la dernière ouverture n'a pas fini)
//!   Depart.exe --programmes          les programmes du démarrage de la personne (voir `ouverture.rs`)
//!   --donnees <dossier> avec chacune
#![windows_subsystem = "windows"]
#[path = "../depart.rs"]
#[allow(dead_code)]
mod depart;
#[path = "../ouverture.rs"]
mod ouverture;

use depart::Racine;
use std::io::Write;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Une barre ouverte ainsi sait que l'Explorateur n'est pas là, et ne l'attend pas. Elle finit avec ce code si elle ne doit pas le remplacer.
const SANS_LUI: &str = "--sans-explorateur";
const PAS_VOULU: i32 = 20;
/// Le temps laissé à la barre, sur un PC lent, pour tenir la place ; puis à l'Explorateur.
const BARRE: Duration = Duration::from_secs(30);
const EXPLORATEUR: Duration = Duration::from_secs(60);
/// Quoi qu'il arrive, ce programme ne dure pas plus : l'interpréteur de commandes prend alors la suite.
const AU_PLUS: Duration = Duration::from_secs(150);
/// Tenue d'affilée pendant ce temps, vue du dehors : c'est la preuve.
const PREUVE: Duration = Duration::from_millis(700);

struct Lieux {
    exe: PathBuf,
    barre: PathBuf,
    donnees: PathBuf,
}
impl Lieux {
    fn ici(voulu: Option<PathBuf>) -> Lieux {
        let exe = std::env::current_exe().unwrap_or_default();
        let ici = exe.parent().unwrap_or(Path::new(".")).to_path_buf();
        // La même règle que la barre (voir `lieux`).
        let donnees = voulu.unwrap_or_else(|| match ici.parent() {
            Some(a) if ici.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Lanceur")) => a.join("Donnees\\barre"),
            _ => ici.clone(),
        });
        Lieux { barre: ici.join("Barre.exe"), exe, donnees }
    }
    fn noter(&self, t: &str) {
        let f = self.donnees.join("depart.log");
        if std::fs::metadata(&f).is_ok_and(|m| m.len() > 64 << 10) {
            let _ = std::fs::remove_file(&f);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            let h = unsafe { GetLocalTime() };
            let _ = writeln!(f, "{:02}/{:02} {:02}:{:02}:{:02}.{:03} {t}", h.wDay, h.wMonth, h.wHour, h.wMinute, h.wSecond, h.wMilliseconds);
        }
    }
}
fn session() -> u32 {
    let mut n = 0;
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut n) };
    n
}
fn chemin(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut t, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(t.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_ok() { String::from_utf16_lossy(&t[..n as usize]) } else { String::new() }
    }
}
fn programme(f: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
    pid
}
fn repond(f: HWND) -> bool {
    unsafe { SendMessageTimeoutW(f, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None) }.0 != 0
}
fn marquee(f: HWND, marque: PCWSTR) -> bool {
    !f.is_invalid() && !unsafe { GetPropW(f, marque) }.is_invalid()
}
/// Une fenêtre `Shell_TrayWnd`, la nôtre ou celle de Windows.
fn plateau(nous: bool) -> Option<HWND> {
    let mut f = HWND::default();
    while let Ok(x) = unsafe { FindWindowExW(None, Some(f), w!("Shell_TrayWnd"), None) } {
        if marquee(x, w!("OptiMonor.Plateau")) == nous {
            return Some(x);
        }
        f = x;
    }
    None
}
/// Vu du dehors, sans la croire sur parole : la barre est visible et répond, le bureau est à nous et répond, les icônes ont leur fenêtre.
fn tenue_par(barre: u32) -> bool {
    unsafe {
        let bureau = GetShellWindow();
        let b = FindWindowW(w!("OptiMonor.Barre"), w!("Barre Opti Monor")).unwrap_or_default();
        marquee(bureau, w!("OptiMonor.Bureau")) && !b.is_invalid() && programme(b) == barre && IsWindowVisible(b).as_bool() && IsWindowVisible(bureau).as_bool() && plateau(true).is_some() && repond(b) && repond(bureau)
    }
}
fn l_explorateur_tient() -> bool {
    let f = unsafe { GetShellWindow() };
    !f.is_invalid() && !marquee(f, w!("OptiMonor.Bureau")) && plateau(false).is_some_and(|b| unsafe { IsWindowVisible(b) }.as_bool())
}
/// Dit à Windows que le bureau est là : il peut quitter l'écran de bienvenue. Rend combien l'ont entendu.
fn le_bureau_est_la() -> usize {
    [w!("ShellDesktopSwitchEvent"), w!("msgina: ShellReadyEvent")]
        .into_iter()
        .filter(|n| unsafe { OpenEventW(EVENT_MODIFY_STATE, false, *n).is_ok_and(|h| { let r = SetEvent(h); let _ = CloseHandle(h); r.is_ok() }) })
        .count()
}
/// Maj, gardée enfoncée pendant l'ouverture : la personne veut Windows comme avant, cette fois-ci.
fn maj() -> bool {
    (unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) }) < 0
}

// ------------------------------------------------------------- Ouvrir la session ------

/// Ce qui est arrivé à la barre.
enum Fin {
    Tenue,
    PasVoulu,
    Maj,
    Ratee(String),
}
fn sans_tuyaux(c: &mut Command) -> &mut Command {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}
fn ouvrir_la_barre(l: &Lieux) -> std::result::Result<Child, String> {
    if !l.barre.is_file() {
        return Err("la barre manque".into());
    }
    sans_tuyaux(Command::new(&l.barre).arg(SANS_LUI).arg("--donnees").arg(&l.donnees)).spawn().map_err(|e| format!("la barre n'a pas pu s'ouvrir : {e}"))
}
fn attendre_la_preuve(mut b: Child) -> Fin {
    let debut = Instant::now();
    let mut depuis: Option<Instant> = None;
    let mut maj_depuis: Option<Instant> = None;
    loop {
        if let Ok(Some(c)) = b.try_wait() {
            let c = c.code().unwrap_or(0);
            return if c == PAS_VOULU { Fin::PasVoulu } else { Fin::Ratee(format!("la barre s'est arrêtée (code {c:#x})")) };
        }
        if maj() {
            if maj_depuis.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(400) {
                return Fin::Maj;
            }
        } else {
            maj_depuis = None;
        }
        if tenue_par(b.id()) {
            if depuis.get_or_insert_with(Instant::now).elapsed() >= PREUVE {
                return Fin::Tenue;
            }
        } else {
            depuis = None;
        }
        if debut.elapsed() > BARRE {
            return Fin::Ratee("la barre n'a pas tenu la place à temps".into());
        }
        unsafe { WaitForSingleObject(HANDLE(b.as_raw_handle() as _), 60) };
    }
}
/// Plus aucun de nos programmes, et rien de noté qui ferait rouvrir l'Explorateur une seconde fois par le secours.
fn tout_arreter(l: &Lieux) {
    let notes = l.donnees.join(format!("secours-{}.tsv", session()));
    let nous = l.barre.to_string_lossy().to_lowercase();
    for _ in 0..4 {
        // Le réglage de la barre de Windows qui attend d'être remis, lui, reste noté.
        let garde: String = std::fs::read_to_string(&notes).unwrap_or_default().lines().filter(|x| x.starts_with("etat\t")).map(|x| format!("{x}\n")).collect();
        let _ = if garde.is_empty() { std::fs::remove_file(&notes) } else { std::fs::write(&notes, garde) };
        let v = de_cette_session("barre.exe", &nous);
        if v.is_empty() {
            break;
        }
        for pid in v {
            unsafe {
                if let Ok(p) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                    // Ce code-là : Windows ne rouvre rien de lui-même.
                    let _ = TerminateProcess(p, 1);
                    WaitForSingleObject(p, 2000);
                    let _ = CloseHandle(p);
                }
            }
        }
    }
}
/// Les programmes de ce nom, dans cette session, qui viennent bien de ce fichier.
fn de_cette_session(nom: &str, fichier: &str) -> Vec<u32> {
    let (moi, mut v) = (session(), vec![]);
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut encore = Process32FirstW(s, &mut e).is_ok();
        while encore {
            let n = String::from_utf16_lossy(&e.szExeFile).trim_end_matches('\0').to_lowercase();
            let mut la = u32::MAX;
            if n == nom && ProcessIdToSessionId(e.th32ProcessID, &mut la).is_ok() && la == moi && chemin(e.th32ProcessID).to_lowercase() == fichier {
                v.push(e.th32ProcessID);
            }
            encore = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}
/// L'Explorateur, comme Windows l'aurait ouvert. La valeur est déjà retirée : il se reconnaît comme l'interface de Windows, et refait lui-même
/// tout ce qu'il fait à l'ouverture. Vrai quand son bureau et sa barre sont là.
fn ouvrir_l_explorateur(l: &Lieux) -> bool {
    let dossier = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    for essai in 0..2 {
        if l_explorateur_tient() {
            return true;
        }
        let debut = Instant::now();
        let exe = dossier.join("explorer.exe");
        // Le secours de la barre vient peut-être d'en ouvrir un : un second n'ouvrirait qu'un dossier.
        while !de_cette_session("explorer.exe", &exe.to_string_lossy().to_lowercase()).is_empty() && debut.elapsed() < Duration::from_secs(12) {
            if l_explorateur_tient() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let debut = Instant::now();
        match sans_tuyaux(&mut Command::new(&exe)).spawn() {
            Err(e) => l.noter(&format!("l'Explorateur n'a pas pu s'ouvrir : {e}")),
            Ok(mut p) => {
                while debut.elapsed() < EXPLORATEUR {
                    if l_explorateur_tient() {
                        return true;
                    }
                    if matches!(p.try_wait(), Ok(Some(_))) && debut.elapsed() > Duration::from_secs(8) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        l.noter(&format!("essai {} : l'Explorateur ne tient pas encore la place", essai + 1));
    }
    false
}
/// Ce que Windows ouvre : la valeur est retirée tout de suite, puis la suite est confiée à un interpréteur de commandes sans fenêtre, qui
/// ouvrira l'Explorateur si elle finit mal. Sans lui, ce programme fait la suite lui-même.
fn commencer(l: &Lieux) -> i32 {
    let r = Racine::la_personne();
    // La valeur d'abord : à partir d'ici, une coupure rend l'ouverture suivante à Windows.
    let arme = depart::est_arme(r);
    depart::desarmer(r);
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    let suite = if arme { ARME } else { "" };
    let garde = sans_tuyaux(Command::new(windows.join("System32\\cmd.exe")).raw_arg(depart::garde(&l.exe.to_string_lossy(), suite)).creation_flags(CREATE_NO_WINDOW.0)).spawn();
    if garde.is_ok() {
        return 0;
    }
    let code = ouvrir_la_session(l, arme);
    if code != 0 {
        let _ = Command::new(windows.join("explorer.exe")).spawn();
    }
    code
}
const ARME: &str = "--arme";
/// Zéro seulement si un bureau est là : le nôtre ou celui de Windows. Tout autre code, et l'interpréteur de commandes ouvre l'Explorateur.
fn ouvrir_la_session(l: &Lieux, etait_arme: bool) -> i32 {
    let r = Racine::la_personne();
    std::thread::spawn(|| {
        std::thread::sleep(AU_PLUS);
        std::process::exit(9);
    });
    let _ = std::fs::create_dir_all(&l.donnees);
    let voulu = depart::est_voulu(r);
    let rendre = |encore: bool, pourquoi: &str| {
        l.noter(pourquoi);
        let la = ouvrir_l_explorateur(l);
        if encore && la {
            depart::armer(r);
        }
        i32::from(!la)
    };
    // Windows rouvre l'interface quand elle plante : la session, elle, est ouverte depuis longtemps.
    if !depart::ouverture().is_none_or(|n| depart::premiere_fois(r, w!("Ouverte"), n)) {
        return rendre(etait_arme, "Windows redemande une interface en pleine session : l'Explorateur");
    }
    if !voulu {
        return rendre(false, "éteint : l'Explorateur");
    }
    if unsafe { GetSystemMetrics(SM_CLEANBOOT) } != 0 {
        return rendre(true, "mode sans échec : l'Explorateur");
    }
    if maj() {
        return rendre(true, "Maj est enfoncée : l'Explorateur, cette fois-ci");
    }
    if depart::laisser_finir(r, ouverture::a_finir(r, Racine(HKEY_LOCAL_MACHINE))) {
        return rendre(true, "une installation attend l'Explorateur pour finir : à lui, cette fois-ci");
    }
    if depart::compter(r) >= depart::RATES {
        depart::revenir(r);
        return rendre(false, "trop d'ouvertures ratées : tout est rendu à Windows");
    }
    let debut = Instant::now();
    let fin = ouvrir_la_barre(l).map_or_else(Fin::Ratee, attendre_la_preuve);
    match fin {
        Fin::Tenue => {
            let n = le_bureau_est_la();
            depart::reussie(r);
            let arme = depart::armer(r);
            l.noter(&format!("la barre tient la place après {} ms ; Windows prévenu ({n} sur 2) ; {}", debut.elapsed().as_millis(), if arme { "prêt pour la prochaine fois" } else { "pas remis pour la prochaine fois" }));
            if let Err(e) = sans_tuyaux(Command::new(&l.exe).arg("--programmes").arg("--donnees").arg(&l.donnees)).spawn() {
                l.noter(&format!("programmes du démarrage : {e}"));
            }
            0
        }
        Fin::PasVoulu => {
            tout_arreter(l);
            depart::revenir(r);
            rendre(false, "la barre ne remplace plus l'Explorateur : l'ouverture est rendue à Windows")
        }
        Fin::Maj => {
            tout_arreter(l);
            depart::reussie(r);
            rendre(true, "Maj est enfoncée : l'Explorateur, cette fois-ci")
        }
        Fin::Ratee(p) => {
            tout_arreter(l);
            let encore = depart::ratee(r, &p);
            rendre(encore, &format!("{p} : {}", if encore { "l'Explorateur, et un autre essai la prochaine fois" } else { "deux fois de suite, tout est rendu à Windows" }))
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let demande = |n: &str| args.iter().any(|a| a == n);
    let l = Lieux::ici(args.iter().position(|a| a == "--donnees").and_then(|i| args.get(i + 1)).map(PathBuf::from));
    let r = Racine::la_personne();
    let code = if demande(depart::OUVRIR) {
        commencer(&l)
    } else if demande(depart::TRAVAIL) {
        ouvrir_la_session(&l, demande(ARME))
    } else if demande("--programmes") {
        ouverture::tout_ouvrir(&args, &|t| l.noter(t))
    } else if demande("--activer") {
        activer(r, &l)
    } else if demande("--revenir") {
        i32::from(!depart::revenir(r))
    } else if demande("--etat") {
        match (depart::est_voulu(r), depart::est_arme(r)) {
            (true, true) => 1,
            (true, false) => 2,
            _ => 0,
        }
    } else {
        1
    };
    std::process::exit(code);
}
fn activer(r: Racine, l: &Lieux) -> i32 {
    // La preuve que la barre sait le faire sur ce PC : elle le fait en ce moment.
    let b = unsafe { FindWindowW(w!("OptiMonor.Barre"), w!("Barre Opti Monor")) }.unwrap_or_default();
    let pid = programme(b);
    if pid == 0 || !chemin(pid).eq_ignore_ascii_case(&l.barre.to_string_lossy()) || !tenue_par(pid) {
        return 6;
    }
    let exe = l.exe.to_string_lossy();
    match depart::activer(r, &exe, &depart::ce_pc(&exe)) {
        Ok(()) => 0,
        Err(depart::Refus::Dossier) => 2,
        Err(depart::Refus::Autre) => 3,
        Err(depart::Refus::Regle) => 4,
        Err(depart::Refus::Ecriture | depart::Refus::Bloque) => 5,
    }
}
