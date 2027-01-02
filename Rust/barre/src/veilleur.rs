//! « Ouvrir Windows sans l'Explorateur » : ce qui se voit du dehors (qui tient le bureau et la barre ?), et le veilleur.
//!
//! Le veilleur répond au seul cas que rien d'autre ne couvre : `Depart.exe` s'ouvre, puis plante, est arrêté ou se fige avant d'avoir rendu la
//! main. Windows croit alors que tout va bien, et l'écran resterait noir à chaque allumage. Une tâche planifiée de la personne regarde donc,
//! un peu après chaque ouverture de session, si un bureau est là ; sinon elle ouvre l'Explorateur et rend le réglage à Windows.
//! Une tâche, et pas une entrée « Run » : celles-là, c'est l'Explorateur qui les ouvre. Elle est posée par la voie officielle (le planificateur
//! de tâches), pour la personne seulement, sans droits de plus, sous un nom clair ; elle part avec le réglage.
//! Elle ouvre `Barre.exe`, pas `Depart.exe` : le fichier abîmé n'est pas celui qui veille. `Depart.exe` n'y est qu'en second, si `Barre.exe` manque.
//!
//! Ce fichier sert aux deux programmes.
use crate::depart::{self, Racine};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Posée par la barre sur sa fenêtre quand elle est installée : à sa place, avec notre bureau. Elle peut alors être cachée (« Toujours
/// cachée », « S'efface », un jeu en plein écran) : ce n'est pas une panne.
pub const INSTALLEE: PCWSTR = w!("OptiMonor.Installee");
/// Ce que la tâche demande à `Barre.exe`, puis à `Depart.exe`.
pub const VEILLER: &str = "--veiller-l-ouverture";

// ------------------------------------------------------------------ Nos fichiers ------

pub struct Lieux {
    pub depart: PathBuf,
    pub barre: PathBuf,
    pub donnees: PathBuf,
}
impl Lieux {
    pub fn ici(voulu: Option<PathBuf>) -> Lieux {
        let exe = std::env::current_exe().unwrap_or_default();
        let ici = exe.parent().unwrap_or(Path::new("."));
        // La même règle que la barre (voir `lieux`).
        let donnees = voulu.unwrap_or_else(|| match ici.parent() {
            Some(a) if ici.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Lanceur")) => a.join("Donnees\\barre"),
            _ => ici.to_path_buf(),
        });
        Lieux { barre: ici.join("Barre.exe"), depart: ici.join("Depart.exe"), donnees }
    }
    /// Les notes du secours, pour cette session.
    fn notes(&self) -> PathBuf {
        self.donnees.join(format!("secours-{}.tsv", session()))
    }
    pub fn noter(&self, t: &str) {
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
pub fn dossier_de_windows() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
}

// ------------------------------------------------------------------ Les notes ------

// `secours-<session>.tsv` : ce qu'il faudrait remettre si tout s'arrêtait là, une ligne par chose. La barre, son secours et le veilleur y écrivent, et
// n'importe lequel peut être arrêté net au milieu. Une ligne perdue, c'est un bureau qui ne revient pas.

/// Un antivirus, ou l'un de nos programmes, tient parfois ce fichier juste à cet instant.
fn insister<T>(mut quoi: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..10 {
        match quoi() {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(15)),
            r => return r,
        }
    }
    quoi()
}
/// Absent : rien de noté. Illisible : une erreur, jamais « rien ». Pendant qu'un autre les remplace, Windows dit parfois « absent » un instant
/// (mesuré) : ce n'est cru qu'avec le verrou en main.
pub fn lire_les_notes(f: &Path) -> std::io::Result<Vec<String>> {
    match lire(f) {
        Ok(Some(v)) => Ok(v),
        Ok(None) => lire_avec(f, &Verrou::prendre(f)),
        Err(e) => Err(e),
    }
}
fn lire_avec(f: &Path, verrou: &Option<Verrou>) -> std::io::Result<Vec<String>> {
    // Sans lui, quelques regards de plus.
    for _ in 0..if verrou.is_some() { 0 } else { 3 } {
        if let Some(v) = lire(f)? {
            return Ok(v);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Ok(lire(f)?.unwrap_or_default())
}
fn lire(f: &Path) -> std::io::Result<Option<Vec<String>>> {
    match insister(|| std::fs::read(f)) {
        Ok(t) => Ok(Some(String::from_utf8_lossy(&t).lines().map(str::to_string).collect())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
/// Un seul programme à la fois lit puis écrit ces notes-là : un verrou par session et par fichier.
struct Verrou(HANDLE);
impl Verrou {
    /// Arrêté net, celui qui le tenait ne bloque personne : Windows le rend. Figé, il n'est attendu qu'un instant.
    const ATTENTE: u32 = 1000;
    fn nom(f: &Path) -> HSTRING {
        // Le même dossier s'écrit de plusieurs façons.
        let d = f.parent().and_then(|d| std::fs::canonicalize(d).ok()).unwrap_or_default().join(f.file_name().unwrap_or_default());
        let n = d.to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |n, o| (n ^ o as u64).wrapping_mul(0x100_0000_01b3));
        HSTRING::from(format!("Local\\OptiMonor.Notes.{n:016x}"))
    }
    fn prendre(f: &Path) -> Option<Verrou> {
        unsafe {
            let h = CreateMutexW(None, false, &Self::nom(f)).ok()?;
            if matches!(WaitForSingleObject(h, Self::ATTENTE), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return Some(Verrou(h));
            }
            let _ = CloseHandle(h);
            None
        }
    }
}
impl Drop for Verrou {
    fn drop(&mut self) {
        let _ = unsafe { (ReleaseMutex(self.0), CloseHandle(self.0)) };
    }
}
/// Lit, change, écrit. Illisibles : rien n'est touché. Écrites à côté puis mises à leur place d'un coup : elles sont celles d'avant ou les neuves,
/// jamais une moitié. Sans le verrou, elles s'écrivent quand même : mieux vaut risquer une ligne que ne rien noter.
pub fn changer_les_notes(f: &Path, quoi: impl FnOnce(&[String]) -> Vec<String>) -> std::io::Result<()> {
    let verrou = Verrou::prendre(f);
    let avant = lire_avec(f, &verrou)?;
    let v = quoi(&avant);
    if v == avant {
        return Ok(());
    }
    if v.is_empty() {
        return insister(|| std::fs::remove_file(f)).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) });
    }
    let mut neuf = f.as_os_str().to_owned();
    neuf.push(if verrou.is_some() { ".neuf".to_string() } else { format!(".neuf{}", std::process::id()) });
    // Sans forcer l'écriture sur le disque : un programme arrêté net n'y perd rien, et un disque chargé garderait le verrou des dixièmes de seconde.
    let fait = insister(|| std::fs::write(&neuf, v.join("\n") + "\n")).and_then(|()| insister(|| std::fs::rename(&neuf, f)));
    if fait.is_err() {
        let _ = std::fs::remove_file(&neuf);
    }
    fait
}

// ------------------------------------------------------------------ Vu du dehors ------

pub fn session() -> u32 {
    let mut n = 0;
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut n) };
    n
}
pub fn chemin(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut t, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(t.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_ok() { String::from_utf16_lossy(&t[..n as usize]) } else { String::new() }
    }
}
pub fn programme(f: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
    pid
}
pub fn repond(f: HWND) -> bool {
    unsafe { SendMessageTimeoutW(f, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None) }.0 != 0
}
pub fn marquee(f: HWND, marque: PCWSTR) -> bool {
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
/// La fenêtre de la barre de ce programme, si elle se dit installée et répond. Visible ou non : la personne a pu choisir de la cacher.
pub fn installee(barre: u32) -> Option<HWND> {
    let b = la_barre()?;
    (programme(b) == barre && marquee(b, INSTALLEE) && repond(b)).then_some(b)
}
pub fn la_barre() -> Option<HWND> {
    unsafe { FindWindowW(w!("OptiMonor.Barre"), w!("Barre Opti Monor")) }.ok()
}
/// Vu du dehors, sans la croire sur parole : la barre est installée et répond, le bureau est à nous et répond, les icônes ont leur fenêtre.
pub fn tenue_par(barre: u32) -> bool {
    let bureau = unsafe { GetShellWindow() };
    marquee(bureau, w!("OptiMonor.Bureau")) && unsafe { IsWindowVisible(bureau) }.as_bool() && plateau(true).is_some() && installee(barre).is_some() && repond(bureau)
}
pub fn l_explorateur_tient() -> bool {
    let f = unsafe { GetShellWindow() };
    !f.is_invalid() && !marquee(f, w!("OptiMonor.Bureau")) && plateau(false).is_some_and(|b| unsafe { IsWindowVisible(b) }.as_bool() && du_meme(programme(b), programme(f), chemin))
}
/// Le programme de Windows à qui nous prêtons la place du bureau (voir `magasin`).
pub fn hote() -> PathBuf {
    dossier_de_windows().join("System32\\ShellAppRuntime.exe")
}
/// La barre de Windows est là, mais est-ce le bureau qui va avec ? Resté seul à la place du bureau, le programme prêté en donnerait l'illusion.
pub fn du_meme(barre: u32, bureau: u32, chemin: impl Fn(u32) -> String) -> bool {
    barre == bureau || !hote().as_os_str().eq_ignore_ascii_case(chemin(bureau))
}
/// Un bureau et une barre sont là : les nôtres, ou ceux de Windows. Tant que Paramètres ou une application du Store est ouverte, la place du
/// bureau est prêtée à un programme de Windows (voir `magasin`) : notre barre, installée et qui répond, fait alors foi.
pub fn quelqu_un_tient() -> bool {
    l_explorateur_tient() || plateau(true).is_some() && (marquee(unsafe { GetShellWindow() }, w!("OptiMonor.Bureau")) || la_barre().is_some_and(|b| installee(programme(b)).is_some()))
}

// ------------------------------------------------------------- Ouvrir et arrêter ------

pub fn sans_tuyaux(c: &mut Command) -> &mut Command {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}
/// Les autres programmes de ce nom, dans cette session, qui viennent bien de ce fichier. Jamais celui-ci.
pub fn de_cette_session(nom: &str, fichier: Option<&Path>) -> Vec<u32> {
    programmes(nom, fichier, None)
}
/// `ouvert_par` : seulement ceux que ce programme-là a ouverts.
fn programmes(nom: &str, fichier: Option<&Path>, ouvert_par: Option<u32>) -> Vec<u32> {
    let (moi, mut v) = (session(), vec![]);
    let fichier = fichier.map(|f| f.to_string_lossy().to_lowercase());
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut encore = Process32FirstW(s, &mut e).is_ok();
        while encore {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len())]);
            let mut la = u32::MAX;
            if n.eq_ignore_ascii_case(nom) && ouvert_par.is_none_or(|p| p == e.th32ParentProcessID) && e.th32ProcessID != GetCurrentProcessId() && ProcessIdToSessionId(e.th32ProcessID, &mut la).is_ok() && la == moi && fichier.as_ref().is_none_or(|f| chemin(e.th32ProcessID).to_lowercase() == *f) {
                v.push(e.th32ProcessID);
            }
            encore = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}
fn arreter(v: Vec<u32>) {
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
/// Plus aucune barre à nous, et rien de noté qui ferait rouvrir l'Explorateur une seconde fois par le secours. Le programme de Windows à qui nous
/// avons prêté la place du bureau s'en va en dernier : à côté de lui, l'Explorateur n'ouvrirait qu'un dossier.
pub fn tout_arreter(l: &Lieux) {
    tout_arreter_avec(l, &hote());
}
fn tout_arreter_avec(l: &Lieux, hote: &Path) {
    let notes = l.notes();
    let garder = |debuts: &[&str]| {
        if let Err(e) = changer_les_notes(&notes, |v| v.iter().filter(|x| debuts.iter().any(|d| x.starts_with(d))).cloned().collect()) {
            l.noter(&format!("les notes du secours n'ont pas pu être changées : {e}"));
        }
    };
    for _ in 0..4 {
        // Le réglage de la barre de Windows qui attend d'être remis, lui, reste noté.
        garder(&["etat\t", "hote"]);
        let v = de_cette_session("Barre.exe", Some(&l.barre));
        if v.is_empty() {
            break;
        }
        arreter(v);
    }
    if lire_les_notes(&notes).is_ok_and(|n| l_hote(&n, hote).is_none_or(|h| arreter_l_hote(h, hote))) {
        garder(&["etat\t", ESSAYE]);
    }
}
/// Ouvert par nous et noté : son numéro et sa naissance.
pub const HOTE: &str = "hote\t";
/// Il va être ouvert : le numéro de la barre, et l'heure. Arrêtée avant d'avoir noté le sien, elle laisse de quoi le reconnaître.
pub const ANNONCE: &str = "hote_de\t";
/// Un programme qui n'est pas à nous tient la place, et l'Explorateur a été essayé à côté de lui : son numéro et sa naissance.
const ESSAYE: &str = "hote_essaye\t";
fn paire(notes: &[String], debut: &str) -> Option<(u32, u64)> {
    let (a, b) = notes.iter().find_map(|l| l.strip_prefix(debut)?.split_once('\t'))?;
    Some((a.parse().ok()?, b.parse().ok()?))
}
/// Son numéro et sa naissance, tels que la barre les a notés.
pub fn hote_note(notes: &[String]) -> Option<(u32, u64)> {
    paire(notes, HOTE)
}
/// Celui qui est à nous : noté ; ou seulement annoncé, et ouvert par cette barre-là, à ce moment-là.
pub fn l_hote(notes: &[String], hote: &Path) -> Option<(u32, u64)> {
    hote_note(notes).or_else(|| {
        const SECONDE: u64 = 10_000_000;
        let (barre, heure) = paire(notes, ANNONCE)?;
        let nom = hote.file_name()?.to_string_lossy().into_owned();
        let v = programmes(&nom, Some(hote), Some(barre)).into_iter().map(|p| (p, naissance(p)));
        v.filter(|x| (heure.saturating_sub(SECONDE)..heure + 30 * SECONDE).contains(&x.1)).max_by_key(|x| x.1)
    })
}
/// Le programme de Windows fait pour ça tient la place du bureau, et rien ne dit qu'il est à nous : personne ne l'arrête.
pub fn inconnu(notes: &Path) -> Option<(u32, u64)> {
    let f = unsafe { GetShellWindow() };
    if f.is_invalid() { None } else { inconnu_ici(programme(f), notes, &hote()) }
}
fn inconnu_ici(pid: u32, notes: &Path, hote: &Path) -> Option<(u32, u64)> {
    let lui = hote.as_os_str().eq_ignore_ascii_case(chemin(pid)).then(|| (pid, naissance(pid)))?;
    // Illisibles, elles ne prouvent rien non plus.
    (lire_les_notes(notes).ok().and_then(|n| l_hote(&n, hote)) != Some(lui)).then_some(lui)
}
/// À côté de lui, l'Explorateur n'ouvre qu'un dossier. Un seul essai donc, tous nos programmes compris.
pub fn deja_essaye(notes: &Path, lui: (u32, u64)) -> bool {
    *DEJA.lock().unwrap_or_else(|e| e.into_inner()) == Some(lui) || lire_les_notes(notes).is_ok_and(|n| paire(&n, ESSAYE) == Some(lui))
}
pub fn noter_l_essai(notes: &Path, lui: (u32, u64)) {
    // Ici aussi : ces notes-là ne s'écrivent peut-être pas.
    *DEJA.lock().unwrap_or_else(|e| e.into_inner()) = Some(lui);
    let _ = changer_les_notes(notes, |v| v.iter().filter(|l| !l.starts_with(ESSAYE)).cloned().chain([format!("{ESSAYE}{}\t{}", lui.0, lui.1)]).collect());
}
static DEJA: std::sync::Mutex<Option<(u32, u64)>> = std::sync::Mutex::new(None);
/// Seulement celui que la barre a ouvert (voir `l_hote`) : son numéro, sa naissance et son fichier sont vérifiés, car Windows ressert les numéros.
/// Vrai s'il n'y en a plus.
pub fn arreter_l_hote((pid, ne): (u32, u64), hote: &Path) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) else { return naissance(pid) != ne };
        let lui = naissance(pid) == ne && hote.as_os_str().eq_ignore_ascii_case(chemin(pid));
        // Le code d'une fin voulue : Windows ne rouvre rien de lui-même.
        let fini = !lui || TerminateProcess(p, 1).is_ok() && WaitForSingleObject(p, 2000) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        fini
    }
}
/// Zéro : il n'est plus là.
pub fn naissance(pid: u32) -> u64 {
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let _ = (GetProcessTimes(p, a, b, c, d), CloseHandle(p));
    }
    (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64
}
/// Le temps laissé à l'Explorateur pour tenir la place.
const EXPLORATEUR: Duration = Duration::from_secs(60);
/// L'Explorateur, comme Windows l'aurait ouvert : sans autre bureau, il se reconnaît comme l'interface de Windows, et refait lui-même tout ce
/// qu'il fait à l'ouverture. Vrai quand son bureau et sa barre sont là.
pub fn ouvrir_l_explorateur(l: &Lieux) -> bool {
    let exe = dossier_de_windows().join("explorer.exe");
    for essai in 0..2 {
        if l_explorateur_tient() {
            return true;
        }
        let debut = Instant::now();
        // Le secours de la barre vient peut-être d'en ouvrir un : un second n'ouvrirait qu'un dossier.
        while !de_cette_session("explorer.exe", Some(&exe)).is_empty() && debut.elapsed() < Duration::from_secs(12) {
            if l_explorateur_tient() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Some(n) = inconnu(&l.notes()) {
            if deja_essaye(&l.notes(), n) {
                l.noter(&format!("ShellAppRuntime.exe ({}) tient la place du bureau, et rien ne dit qu'il est à nous : l'Explorateur n'est plus essayé", n.0));
                return false;
            }
            noter_l_essai(&l.notes(), n);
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
/// L'Explorateur n'a pas pu venir : un inconnu a la place du bureau, et l'essai a été fait. La barre s'ouvre alors seule : elle dit à la personne ce
/// qui se passe, et rend l'Explorateur dès que l'autre s'en va. Vrai si elle est là et répond.
pub fn faute_de_mieux(l: &Lieux) -> bool {
    let coince = inconnu(&l.notes()).is_some_and(|n| deja_essaye(&l.notes(), n));
    if a_ouvrir_faute_de_mieux(coince, la_barre().is_some()) {
        l.noter("l'Explorateur ne peut pas venir : la barre s'ouvre seule");
        if let Err(e) = sans_tuyaux(&mut barre_seule(l)).spawn() {
            l.noter(&format!("la barre n'a pas pu s'ouvrir : {e}"));
            return false;
        }
    }
    let debut = Instant::now();
    while coince && debut.elapsed() < Duration::from_secs(15) {
        if la_barre().is_some_and(repond) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}
pub fn a_ouvrir_faute_de_mieux(coince: bool, barre: bool) -> bool {
    coince && !barre
}
pub fn barre_seule(l: &Lieux) -> Command {
    let mut c = Command::new(&l.barre);
    c.arg("--donnees").arg(&l.donnees);
    c
}

// ------------------------------------------------------------------ Le veilleur ------

/// Ce que le veilleur voit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Vu {
    /// Un bureau et une barre sont là.
    Tenue,
    /// `Depart.exe` a commencé son travail, et il y est encore : il a ses propres limites de temps.
    AuTravail,
    /// Un Explorateur est ouvert, mais ne tient pas encore la place.
    SOuvre,
    /// Windows n'a pas encore fini d'ouvrir la session.
    PasEncore,
    Personne,
}
fn vu(tenue: bool, commencee: bool, depart: bool, explorateur: bool, userinit: bool) -> Vu {
    match () {
        _ if tenue => Vu::Tenue,
        _ if commencee && depart => Vu::AuTravail,
        _ if explorateur => Vu::SOuvre,
        _ if !commencee && !depart && userinit => Vu::PasEncore,
        _ => Vu::Personne,
    }
}
/// Combien de temps cela peut durer avant d'ouvrir l'Explorateur. Rien : jamais.
fn patience(v: Vu) -> Option<Duration> {
    Some(Duration::from_secs(match v {
        Vu::Tenue => return None,
        // Un peu plus que ce qu'il se donne lui-même (voir la minuterie de `bin/depart.rs`).
        Vu::AuTravail => 180,
        Vu::SOuvre => 45,
        Vu::PasEncore => 40,
        Vu::Personne => 6,
    }))
}
/// `--veiller-l-ouverture` : regarde, et s'en va dès qu'un bureau est là. Zéro s'il y en a un à la fin.
pub fn veiller(l: &Lieux) -> i32 {
    let r = Racine::la_personne();
    let ici = depart::ouvertures();
    let (debut, mut avant) = (Instant::now(), (Vu::Tenue, Instant::now()));
    loop {
        let commencee = depart::a_commence(r, &ici);
        let la = |n: &str, f: Option<&Path>| !de_cette_session(n, f).is_empty();
        let v = if quelqu_un_tient() { Vu::Tenue } else { vu(false, commencee, la("Depart.exe", Some(&l.depart)), la("explorer.exe", None), la("userinit.exe", None)) };
        if v != avant.0 {
            avant = (v, Instant::now());
        }
        let Some(p) = patience(v) else { break };
        if avant.1.elapsed() >= p || debut.elapsed() > Duration::from_secs(240) {
            // L'Explorateur ne peut pas venir, et c'est déjà essayé : la barre est tout ce qu'il reste à la personne, et elle le lui dit.
            if inconnu(&l.notes()).is_some_and(|n| deja_essaye(&l.notes(), n)) && la_barre().is_some_and(repond) {
                l.noter("veilleur : un programme de Windows tient la place du bureau, et n'est pas à nous : la barre reste");
                rendre_si_oubliee(l, r, &ici);
                return 1;
            }
            l.noter(&format!("veilleur : aucun bureau après l'ouverture de la session ({v:?}) : l'Explorateur"));
            arreter(de_cette_session("Depart.exe", Some(&l.depart)));
            tout_arreter(l);
            // Lui d'abord : même si la suite échoue, la personne a son bureau.
            let tient = ouvrir_l_explorateur(l);
            if !tient {
                faute_de_mieux(l);
            }
            rendre_si_oubliee(l, r, &ici);
            return i32::from(!tient);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    rendre_si_oubliee(l, r, &ici);
    if !depart::est_voulu(r) {
        retirer(); // il n'y a plus rien à veiller
    }
    0
}
fn rendre_si_oubliee(l: &Lieux, r: Racine, ici: &[u64]) {
    if depart::oubliee(r, ici) {
        depart::noter_raison(r, depart::OUBLIEE);
        let fait = depart::revenir(r);
        l.noter(if fait { "Depart.exe n'a pas fait son travail à cette ouverture : elle est rendue à Windows" } else { "Depart.exe n'a pas fait son travail, et Windows refuse de remettre l'ouverture comme avant" });
    }
}

// ----------------------------------------------------------- La tâche planifiée ------

/// Le temps laissé à une ouverture ordinaire, qui en prend deux ou trois. Au-delà, le veilleur regarde.
const APRES: &str = "PT25S";

/// La tâche, comme le planificateur de Windows l'écrit : à l'ouverture de la session de cette personne, avec ses droits ordinaires, sur
/// batterie aussi, et à la vitesse normale (il ouvre peut-être l'Explorateur, qui garderait la sienne).
fn tache(sid: &str, depart: &str) -> Option<String> {
    let barre = Path::new(depart).with_file_name("Barre.exe");
    let echapper = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let ouvrir = |f: &str| format!("<Exec><Command>{}</Command><Arguments>{VEILLER}</Arguments></Exec>", echapper(f));
    Some(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Author>Opti Monor</Author><Description>Réglage « Ouvrir Windows sans l'Explorateur » : si aucun bureau n'est là après l'ouverture de la session, ouvre l'Explorateur de Windows. Part avec ce réglage.</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId><Delay>{APRES}</Delay></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>false</StartWhenAvailable><RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable><IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings><Enabled>true</Enabled><Hidden>false</Hidden><RunOnlyIfIdle>false</RunOnlyIfIdle><WakeToRun>false</WakeToRun><ExecutionTimeLimit>PT15M</ExecutionTimeLimit><Priority>5</Priority></Settings>
<Actions Context="Author">{}{}</Actions>
</Task>"#,
        ouvrir(barre.to_str()?),
        ouvrir(depart)
    ))
}
/// La tâche en place ouvre-t-elle bien les fichiers de ce dossier ?
#[cfg_attr(test, allow(dead_code))]
fn est_la_bonne(xml: &str, depart: &str) -> bool {
    Path::new(depart).with_file_name("Barre.exe").to_str().is_some_and(|b| [b, depart].iter().all(|f| xml.contains(&format!("<Command>{f}</Command>"))))
}

/// Le planificateur, le vrai. Jamais dans les essais automatiques.
#[cfg(not(test))]
mod planificateur {
    use super::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::TaskScheduler::*;
    use windows::Win32::System::Variant::VARIANT;

    /// Une par personne : les noms sont communs à tout le PC. L'application le connaît aussi (`Rust/application/src/ouverture.rs`).
    fn nom(sid: &str) -> String {
        format!("Opti Monor - Ouverture de Windows {sid}")
    }
    /// À part, et pas sans fin : ce service peut tarder juste après l'allumage, et l'ouverture de la session ne l'attend pas. Rien : il ne répond pas.
    fn demander(au_plus: Duration, quoi: impl FnOnce(&ITaskFolder, &str) -> Result<bool> + Send + 'static) -> Option<bool> {
        let (dire, entendre) = std::sync::mpsc::channel();
        let fil = std::thread::Builder::new().spawn(move || {
            let r = unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                (|| {
                    let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
                    let v = VARIANT::default();
                    s.Connect(&v, &v, &v, &v)?;
                    quoi(&s.GetFolder(&BSTR::from("\\"))?, &nom(&depart::sid().ok_or(Error::from(E_FAIL))?))
                })()
            };
            let _ = dire.send(r);
        });
        fil.ok()?;
        entendre.recv_timeout(au_plus).ok().map(|r| r.unwrap_or(false))
    }
    pub fn la(depart: &str, au_plus: Duration) -> Option<bool> {
        let depart = depart.to_string();
        demander(au_plus, move |d, nom| unsafe {
            let t = d.GetTask(&BSTR::from(nom))?;
            Ok(t.Enabled()?.as_bool() && est_la_bonne(&t.Xml()?.to_string(), &depart))
        })
    }
    pub fn poser(depart: &str, au_plus: Duration) -> Option<bool> {
        let chemin = depart.to_string();
        demander(au_plus, move |d, nom| unsafe {
            let sid = depart::sid().unwrap_or_default();
            let xml = BSTR::from(tache(&sid, &chemin).unwrap_or_default());
            let vide = VARIANT::default();
            // Posée par un programme administrateur, elle doit pouvoir être retirée sans ces droits-là.
            let droits = VARIANT::from(BSTR::from(format!("D:(A;;FA;;;{sid})(A;;FA;;;SY)(A;;FA;;;BA)")));
            let mettre = |droits: &VARIANT| d.RegisterTask(&BSTR::from(nom), &xml, TASK_CREATE_OR_UPDATE.0, &vide, &vide, TASK_LOGON_INTERACTIVE_TOKEN, droits);
            mettre(&droits).or_else(|_| mettre(&vide))?;
            Ok(true)
        })
    }
    pub fn retirer() -> bool {
        demander(Duration::from_secs(8), |d, nom| unsafe {
            match d.DeleteTask(&BSTR::from(nom), 0) {
                Err(e) if e.code() != ERROR_FILE_NOT_FOUND.to_hresult() => Err(e),
                _ => Ok(true),
            }
        }) == Some(true)
    }
}
#[cfg(test)]
pub mod planificateur {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;
    thread_local! {
        /// Ce que la fausse tâche ouvre, si Windows la refuse, s'il ne répond pas, et combien de fois ce fil le lui a demandé.
        pub static TACHE: RefCell<Option<String>> = const { RefCell::new(None) };
        pub static REFUSE: Cell<bool> = const { Cell::new(false) };
        pub static MUET: Cell<bool> = const { Cell::new(false) };
        pub static DEMANDES: Cell<u32> = const { Cell::new(0) };
    }
    fn demander(quoi: impl FnOnce() -> bool) -> Option<bool> {
        DEMANDES.set(DEMANDES.get() + 1);
        (!MUET.get()).then(quoi)
    }
    pub fn la(depart: &str, _: Duration) -> Option<bool> {
        demander(|| TACHE.with(|t| t.borrow().as_deref() == Some(depart)))
    }
    pub fn poser(depart: &str, _: Duration) -> Option<bool> {
        demander(|| {
            if !REFUSE.get() {
                TACHE.with(|t| *t.borrow_mut() = Some(depart.into()));
            }
            !REFUSE.get()
        })
    }
    pub fn retirer() -> bool {
        demander(|| !REFUSE.get() && TACHE.with(|t| t.borrow_mut().take()).is_none_or(|_| true)) == Some(true)
    }
}
/// Le temps laissé au planificateur, en tout, pour regarder, poser la tâche et la relire.
const PLANIFIER: Duration = Duration::from_secs(16);
/// Le veilleur est-il là pour ce dossier ? Sinon, il est posé. Faux : le réglage ne doit pas être allumé.
pub fn assurer(depart: &str) -> bool {
    let debut = Instant::now();
    let reste = || PLANIFIER.saturating_sub(debut.elapsed()).min(PLANIFIER / 2);
    match planificateur::la(depart, reste()) {
        Some(true) => true,
        Some(false) => planificateur::poser(depart, reste()) == Some(true) && planificateur::la(depart, reste()) == Some(true),
        None => false, // il ne répond pas : lui demander autre chose n'y ferait rien
    }
}
/// Vrai s'il n'y a plus de tâche à nous. Huit secondes au plus.
pub fn retirer() -> bool {
    planificateur::retirer()
}

#[cfg(test)]
mod essais {
    use super::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::TaskScheduler::*;
    use windows::Win32::System::Variant::VARIANT;
    const DEPART: &str = r"C:\Jeux d'été\Opti Monor\Application\Lanceur\Depart.exe";

    /// Lue par le planificateur lui-même, en mémoire : rien n'est posé sur ce PC.
    #[test]
    fn windows_comprend_la_tache() {
        let sid = depart::sid().unwrap();
        assert!(sid.starts_with("S-1-5-"), "{sid}");
        let xml = tache(&sid, DEPART).unwrap();
        assert!(est_la_bonne(&xml, DEPART) && !est_la_bonne(&xml, r"D:\Depart.exe"));
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).unwrap();
            let v = VARIANT::default();
            s.Connect(&v, &v, &v, &v).unwrap();
            let d = s.NewTask(0).unwrap();
            d.SetXmlText(&BSTR::from(&xml)).unwrap();
            let mut relu = BSTR::new();
            d.XmlText(&mut relu).unwrap();
            assert!(est_la_bonne(&relu.to_string(), DEPART), "{relu}");
            let (mut limite, mut vitesse, mut batterie) = (BSTR::new(), 0, VARIANT_BOOL(-1));
            let g = d.Settings().unwrap();
            g.ExecutionTimeLimit(&mut limite).unwrap();
            g.Priority(&mut vitesse).unwrap();
            g.DisallowStartIfOnBatteries(&mut batterie).unwrap();
            assert_eq!((limite.to_string().as_str(), vitesse, batterie.as_bool()), ("PT15M", 5, false));
        }
    }
    #[test]
    fn le_veilleur_ne_gene_personne_et_n_oublie_personne() {
        // Un bureau est là : il s'en va, quoi qu'il y ait d'autre.
        for n in 0..16 {
            assert_eq!(patience(vu(true, n & 1 > 0, n & 2 > 0, n & 4 > 0, n & 8 > 0)), None);
        }
        // Sinon, il finit toujours par ouvrir l'Explorateur.
        for n in 0..16 {
            assert!(patience(vu(false, n & 1 > 0, n & 2 > 0, n & 4 > 0, n & 8 > 0)).unwrap() <= Duration::from_secs(180));
        }
        // Planté ou arrêté avant d'avoir commencé ; figé avant d'avoir commencé ; tout arrêté ensuite.
        assert_eq!(vu(false, false, false, false, false), Vu::Personne);
        assert_eq!(vu(false, false, true, false, true), Vu::Personne);
        assert_eq!(vu(false, true, false, false, true), Vu::Personne);
        // Il travaille ; la session s'ouvre lentement ; l'Explorateur arrive.
        assert_eq!(vu(false, true, true, false, true), Vu::AuTravail);
        assert_eq!(vu(false, false, false, false, true), Vu::PasEncore);
        assert_eq!(vu(false, true, false, true, false), Vu::SOuvre);
    }
    /// Pendant que Paramètres ou une application du Store est ouverte, la place du bureau est prêtée à un programme de Windows (voir `magasin`) :
    /// le bureau n'a plus notre marque, mais la barre est là et répond. L'Explorateur ne doit pas s'ouvrir par-dessus.
    #[test]
    fn la_place_pretee_reste_tenue() {
        use windows::Win32::System::StationsAndDesktops::*;
        let fil = std::thread::spawn(|| unsafe {
            let bureau = CreateDesktopW(&HSTRING::from(format!("OptiMonorEssai-pretee-{}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None).unwrap();
            SetThreadDesktop(bureau).unwrap();
            unsafe extern "system" fn suite(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
                DefWindowProcW(f, m, w, l)
            }
            let ouvrir = |classe: PCWSTR, nom: PCWSTR| {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(suite), lpszClassName: classe, ..Default::default() });
                CreateWindowExW(WS_EX_TOOLWINDOW, classe, nom, WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap()
            };
            assert!(!quelqu_un_tient(), "rien du tout");
            let plateau = ouvrir(w!("Shell_TrayWnd"), w!(""));
            SetPropW(plateau, w!("OptiMonor.Plateau"), Some(HANDLE(1 as _))).unwrap();
            assert!(!quelqu_un_tient(), "le plateau seul : ni bureau, ni barre");
            let barre = ouvrir(w!("OptiMonor.Barre"), w!("Barre Opti Monor"));
            assert!(!quelqu_un_tient(), "la barre s'ouvre encore");
            SetPropW(barre, INSTALLEE, Some(HANDLE(1 as _))).unwrap();
            assert!(!marquee(GetShellWindow(), w!("OptiMonor.Bureau")), "la place est prêtée");
            assert!(quelqu_un_tient(), "la barre tient toujours la place");
            let _ = DestroyWindow(plateau);
            assert!(!quelqu_un_tient(), "elle a rendu la place");
            let _ = DestroyWindow(barre);
        });
        fil.join().unwrap();
    }
    fn un_dossier(nom: &str) -> PathBuf {
        let d = crate::essai::place(&format!("opti-notes-{nom}"));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn ajouter(f: &Path, ligne: &str) -> std::io::Result<()> {
        changer_les_notes(f, |v| v.iter().cloned().chain([ligne.to_string()]).collect())
    }
    /// Arrêtée au milieu, l'écriture laisse les notes d'avant : rien ne s'écrit jamais dans le fichier que les autres lisent.
    #[test]
    fn les_notes_changent_d_un_coup() {
        use std::io::Read;
        let d = un_dossier("coup");
        let f = d.join("secours-1.tsv");
        ajouter(&f, "hote\t5\t6").unwrap();
        // Ouvert avant le changement, ce fichier garde son texte : il a été remplacé, pas vidé puis réécrit.
        let mut ancien = std::fs::File::open(&f).unwrap();
        ajouter(&f, "coupe").unwrap();
        let mut t = String::new();
        ancien.read_to_string(&mut t).unwrap();
        assert_eq!(t, "hote\t5\t6\n");
        assert_eq!(lire_les_notes(&f).unwrap(), ["hote\t5\t6", "coupe"]);
        drop(ancien);
        changer_les_notes(&f, |_| vec![]).unwrap();
        assert!(!f.exists() && lire_les_notes(&f).unwrap().is_empty());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0, "rien ne traîne à côté");
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Illisibles un instant : réessayées. Illisibles pour de bon : « je ne sais pas », et rien n'est réécrit ni effacé.
    #[test]
    fn des_notes_illisibles_ne_sont_pas_vides() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = un_dossier("illisible");
        let l = Lieux { depart: d.join("Depart.exe"), barre: d.join("Barre.exe"), donnees: d.clone() };
        let f = l.notes();
        ajouter(&f, "etat\t2").unwrap();
        ajouter(&f, "place\t7").unwrap();
        let tenir = || std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        let tenu = tenir();
        assert!(lire_les_notes(&f).is_err() && ajouter(&f, "coupe").is_err());
        tout_arreter_avec(&l, &hote());
        drop(tenu);
        assert_eq!(lire_les_notes(&f).unwrap(), ["etat\t2", "place\t7"], "intactes");
        let tenu = tenir();
        let fil = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(tenu);
        });
        ajouter(&f, "coupe").unwrap();
        fil.join().unwrap();
        assert_eq!(lire_les_notes(&f).unwrap(), ["etat\t2", "place\t7", "coupe"]);
        std::fs::remove_dir_all(d).unwrap();
    }
    const ECRIRE: (&str, &str) = ("OPTI_ESSAI_NOTES", "OPTI_ESSAI_QUI");
    const FOIS: usize = 80;
    /// Le rôle de l'autre programme dans l'essai suivant. Seul, il ne fait rien.
    #[test]
    fn celui_qui_ecrit() {
        let (Some(f), Ok(qui)) = (std::env::var_os(ECRIRE.0), std::env::var(ECRIRE.1)) else { return };
        for n in 0..FOIS {
            ajouter(Path::new(&f), &format!("{qui}\t{n}")).unwrap();
        }
    }
    /// La barre et son secours notent en même temps : aucune ligne ne se perd, et celle qui compte est là à chaque instant.
    #[test]
    fn deux_programmes_ecrivent_en_meme_temps() {
        let d = un_dossier("deux");
        let f = d.join("secours-1.tsv");
        ajouter(&f, "hote\t5\t6").unwrap();
        let mut v: Vec<_> = ["a", "b"].map(|q| sans_tuyaux(Command::new(std::env::current_exe().unwrap()).args(["--exact", "veilleur::essais::celui_qui_ecrit"]).env(ECRIRE.0, &f).env(ECRIRE.1, q)).spawn().unwrap()).into();
        let mut vivants = true;
        while vivants {
            vivants = v.iter_mut().any(|p| p.try_wait().unwrap().is_none());
            assert_eq!(hote_note(&lire_les_notes(&f).unwrap()), Some((5, 6)));
        }
        assert!(v.iter_mut().all(|p| p.wait().unwrap().success()));
        let l = lire_les_notes(&f).unwrap();
        for q in ["a", "b"] {
            assert_eq!(l.iter().filter(|l| l.starts_with(q)).count(), FOIS, "{q}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Un autre est en train de les remplacer : « absent » n'est pas cru avant qu'il ait fini.
    #[test]
    fn absentes_un_instant_ne_veut_pas_dire_vides() {
        let d = un_dossier("instant");
        let f = d.join("secours-1.tsv");
        let (g, (pris, attendre)) = (f.clone(), std::sync::mpsc::channel());
        let fil = std::thread::spawn(move || {
            let _v = Verrou::prendre(&g).unwrap();
            pris.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(150));
            std::fs::write(&g, "hote\t5\t6\n").unwrap();
        });
        attendre.recv().unwrap();
        assert_eq!(hote_note(&lire_les_notes(&f).unwrap()), Some((5, 6)));
        fil.join().unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Un programme arrêté net avec le verrou en main ne bloque personne ; un programme figé, un instant seulement.
    #[test]
    fn le_verrou_ne_bloque_personne() {
        let d = un_dossier("verrou");
        let f = d.join("secours-1.tsv");
        let g = f.clone();
        // Ce fil finit sans le rendre, comme un programme arrêté.
        std::thread::spawn(move || std::mem::forget(Verrou::prendre(&g).unwrap())).join().unwrap();
        let debut = Instant::now();
        ajouter(&f, "un").unwrap();
        assert!(debut.elapsed() < Duration::from_millis(700), "{:?}", debut.elapsed());
        let (dire, entendre) = std::sync::mpsc::channel::<()>();
        let (pris, attendre) = std::sync::mpsc::channel();
        // Le même dossier, écrit autrement : le même verrou.
        let g = PathBuf::from(d.join(".").to_string_lossy().to_uppercase()).join("SECOURS-1.TSV");
        let fil = std::thread::spawn(move || {
            let v = Verrou::prendre(&g);
            pris.send(v.is_some()).unwrap();
            let _ = entendre.recv();
        });
        assert!(attendre.recv().unwrap());
        let debut = Instant::now();
        ajouter(&f, "deux").unwrap();
        assert!((Duration::from_millis(800)..Duration::from_secs(3)).contains(&debut.elapsed()), "{:?}", debut.elapsed());
        dire.send(()).unwrap();
        fil.join().unwrap();
        assert_eq!(lire_les_notes(&f).unwrap(), ["un", "deux"]);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// La barre est arrêtée net entre l'ouverture du programme prêté et la note de son numéro : l'annonce suffit à le retrouver.
    #[test]
    fn annonce_puis_arretee_net() {
        use std::os::windows::process::CommandExt;
        let windows = dossier_de_windows().join("System32\\PING.EXE");
        let d = un_dossier("annonce");
        let mut p = sans_tuyaux(Command::new(&windows).args(["-n", "60", "127.0.0.3"])).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        let lui = (p.id(), naissance(p.id()));
        // D'autres essais ouvrent ce même programme : le plus récent n'est pas forcément celui-ci, mais c'est l'un des nôtres.
        let vus = programmes("ping.exe", Some(&windows), Some(std::process::id()));
        assert!(vus.contains(&lui.0) && l_hote(&[format!("{ANNONCE}{}\t{}", std::process::id(), lui.1)], &windows).is_some());
        assert_eq!(l_hote(&[format!("{ANNONCE}{}\t{}", std::process::id() + 1, lui.1)], &windows), None, "ouvert par un autre");
        assert_eq!(l_hote(&[format!("{ANNONCE}{}\t{}", std::process::id(), lui.1 + 40 * 10_000_000)], &windows), None, "ouvert bien avant");
        assert_eq!(l_hote(&[format!("{HOTE}3\t4")], &windows), Some((3, 4)));
        p.kill().unwrap();
        p.wait().unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Le 02/01/2027 : la note perdue, l'Explorateur s'ouvrait en boucle à côté du programme qui tenait la place, et n'ouvrait que des dossiers.
    #[test]
    fn un_seul_essai_a_cote_d_un_inconnu() {
        let d = un_dossier("inconnu");
        let f = d.join("secours-1.tsv");
        // Ce programme d'essai joue celui qui tient la place.
        let (moi, ici) = (std::process::id(), std::env::current_exe().unwrap());
        let lui = (moi, naissance(moi));
        assert_eq!(inconnu_ici(moi, &f, &hote()), None, "pas ce fichier-là : l'Explorateur, ou notre bureau");
        assert_eq!(inconnu_ici(moi, &f, &ici), Some(lui));
        assert!(!deja_essaye(&f, lui), "le premier essai est permis");
        noter_l_essai(&f, lui);
        assert!(deja_essaye(&f, lui));
        // Un autre de nos programmes le sait par les notes ; et celui-ci s'en souvient sans elles.
        *DEJA.lock().unwrap() = None;
        assert!(deja_essaye(&f, lui) && !deja_essaye(&f, (moi, lui.1 + 1)), "un autre programme, plus tard : un essai de nouveau");
        std::fs::remove_file(&f).unwrap();
        *DEJA.lock().unwrap() = Some(lui);
        assert!(deja_essaye(&f, lui));
        // Noté, il est à nous : ce n'est plus un inconnu.
        ajouter(&f, &format!("{HOTE}{}\t{}", lui.0, lui.1)).unwrap();
        assert_eq!(inconnu_ici(moi, &f, &ici), None);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Le programme prêté s'arrête, s'il est bien celui que nous avons noté. Un autre, qui porte le même numéro ou le même nom, jamais.
    #[test]
    fn seul_le_programme_prete_et_note_s_arrete() {
        use std::os::windows::process::CommandExt;
        let d = crate::essai::place("opti-hote");
        std::fs::create_dir_all(&d).unwrap();
        let l = Lieux { depart: d.join("Depart.exe"), barre: d.join("Barre.exe"), donnees: d.clone() };
        let notes = l.notes();
        // Un programme à nous, ouvert pour l'essai, sans fenêtre.
        let hote = dossier_de_windows().join("System32\\PING.EXE");
        let mut p = sans_tuyaux(Command::new(&hote).args(["-n", "60", "127.0.0.1"])).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        let (pid, ne) = (p.id(), naissance(p.id()));
        assert!(ne > 0);
        let noter = |ne: u64| std::fs::write(&notes, format!("interface\t1\netat\t2\nhote\t{pid}\t{ne}\n")).unwrap();
        noter(ne + 1);
        tout_arreter_avec(&l, &hote);
        assert!(p.try_wait().unwrap().is_none(), "un autre programme a repris ce numéro");
        noter(ne);
        tout_arreter_avec(&l, &dossier_de_windows().join("System32\\ShellAppRuntime.exe"));
        assert!(p.try_wait().unwrap().is_none(), "ce n'est pas ce fichier-là");
        noter(ne);
        tout_arreter_avec(&l, &hote);
        assert_eq!(p.wait().unwrap().code(), Some(1), "arrêté, comme une fin voulue");
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "etat\t2\n", "le réglage de Windows reste à remettre, le reste est oublié");
        std::fs::remove_dir_all(d).unwrap();
    }
    /// La barre de Windows, à côté du programme prêté resté à la place du bureau : l'Explorateur ne tient pas la place.
    #[test]
    fn le_programme_prete_n_est_pas_l_explorateur() {
        let c = |pid| if pid == 7 { hote().to_string_lossy().to_uppercase() } else { "C:\\Windows\\explorer.exe".to_string() };
        assert!(du_meme(5, 5, c) && du_meme(5, 6, c));
        assert!(!du_meme(5, 7, c));
    }
    /// La barre cachée par ses propres réglages est quand même « installée » ; une barre sans sa marque, ou d'un autre programme, non.
    #[test]
    fn une_barre_cachee_est_installee() {
        use windows::Win32::System::StationsAndDesktops::*;
        // Sur un bureau invisible, à part : rien n'apparaît, et la barre de la personne n'est pas trouvée à sa place.
        let fil = std::thread::spawn(|| unsafe {
            let bureau = CreateDesktopW(&HSTRING::from(format!("OptiMonorEssai-installee-{}", std::process::id())), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None).unwrap();
            SetThreadDesktop(bureau).unwrap();
            unsafe extern "system" fn suite(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
                DefWindowProcW(f, m, w, l)
            }
            let c = WNDCLASSW { lpfnWndProc: Some(suite), lpszClassName: w!("OptiMonor.Barre"), ..Default::default() };
            RegisterClassW(&c); // peut-être déjà faite par l'essai d'à côté
            let moi = std::process::id();
            assert!(la_barre().is_none() && installee(moi).is_none(), "pas de fenêtre");
            let f = CreateWindowExW(WS_EX_TOOLWINDOW, w!("OptiMonor.Barre"), w!("Barre Opti Monor"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            assert!(installee(moi).is_none(), "ouverte, mais pas encore à sa place");
            SetPropW(f, INSTALLEE, Some(HANDLE(1 as _))).unwrap();
            for montree in [SW_HIDE, SW_SHOWNOACTIVATE, SW_HIDE] {
                let _ = ShowWindow(f, montree);
                assert_eq!(IsWindowVisible(f).as_bool(), montree != SW_HIDE);
                assert_eq!(installee(moi), Some(f));
            }
            assert!(installee(moi + 1).is_none(), "celle d'un autre programme");
            let _ = DestroyWindow(f);
            assert!(installee(moi).is_none());
        });
        fil.join().unwrap();
    }
}
