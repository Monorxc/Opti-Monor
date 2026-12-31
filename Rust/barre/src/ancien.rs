//! L'Explorateur qui a laissé sa place sans s'arrêter.
//!
//! Un Explorateur qui a servi ferme sa barre et son bureau, mais son programme reste parfois ouvert : sa mémoire n'est pas rendue, et le
//! suivant se fige tant qu'il est là. Il est donc noté avant de partir (voir `secours`), regardé tant qu'il vit, puis arrêté : jamais
//! pendant une copie, une question ou avec un dossier ouvert, et seulement après plusieurs secondes sans rien faire.
use crate::{bureau, explorateur, fenetres, interface, noter, secours};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Un regard toutes les deux secondes ; autant de regards tranquilles de suite avant de lui demander de finir.
const PAS: u32 = 2000;
const CALMES: u32 = 3;
/// Ce qu'un programme au repos ne dépasse pas entre deux regards : octets lus et écrits, temps de processeur en centaines de nanosecondes.
const OCTETS: u64 = 256 << 10;
const PROCESSEUR: u64 = 600_000;

/// Ce qui se perdrait à l'arrêter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Occupe {
    Copie = 1,
    Question,
    Dossiers,
}
static OCCUPE: AtomicU8 = AtomicU8::new(0);
/// Ce qui le retient, au dernier regard.
pub fn occupe() -> Option<Occupe> {
    [Occupe::Copie, Occupe::Question, Occupe::Dossiers].into_iter().find(|o| *o as u8 == OCCUPE.load(Ordering::Relaxed))
}
fn retenir(o: Option<Occupe>) {
    let avant = OCCUPE.swap(o.map_or(0, |o| o as u8), Ordering::Relaxed);
    if let Some(o) = o.filter(|o| *o as u8 != avant) {
        noter(&format!("l'ancien Explorateur est encore occupé ({o:?}) : il est laissé tranquille"));
    }
}

#[derive(Default)]
struct Suivi {
    pid: u32,
    mesure: (u64, u64),
    calmes: u32,
    prie: bool,
}
static SUIVI: Mutex<Suivi> = Mutex::new(Suivi { pid: 0, mesure: (0, 0), calmes: 0, prie: false });

struct Lui {
    pid: u32,
    p: HANDLE,
}
impl Drop for Lui {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.p) };
    }
}
fn naissance(p: HANDLE) -> u64 {
    temps(p).0
}
/// Sa naissance, et le temps de processeur qu'il a pris.
fn temps(p: HANDLE) -> (u64, u64) {
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    let _ = unsafe { GetProcessTimes(p, a, b, c, d) };
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    (n(t[0]), n(t[2]) + n(t[3]))
}
/// La naissance de ce programme ; zéro : il n'est plus là. Un numéro resservi n'a pas la même.
pub fn ne_le(pid: u32) -> u64 {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map_or(0, |p| {
        let n = naissance(p);
        let _ = unsafe { CloseHandle(p) };
        n
    })
}
fn vivant(p: HANDLE) -> bool {
    unsafe { WaitForSingleObject(p, 0) == WAIT_TIMEOUT }
}
fn session(pid: u32) -> Option<u32> {
    let mut n = 0;
    unsafe { ProcessIdToSessionId(pid, &mut n) }.ok().map(|_| n)
}
/// L'Explorateur de Windows, dans cette session, et rien d'autre.
fn ouvrir(pid: u32) -> Option<Lui> {
    let dossier = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let vrai = std::path::Path::new(&dossier).join("explorer.exe");
    if pid == 0 || session(pid) != session(std::process::id()) || !fenetres::chemin(pid).is_some_and(|c| vrai.as_os_str().eq_ignore_ascii_case(&c)) {
        return None;
    }
    let p = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let lui = Lui { pid, p };
    vivant(p).then_some(lui)
}
/// Un Explorateur qui s'ouvre a parfois sa barre avant son bureau. Plus longtemps après, c'est qu'il est resté à mi-chemin.
const AGE: u64 = 20 * 10_000_000;
fn assez_vieux(ne: u64) -> bool {
    let f = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    ne + AGE < ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64)
}
/// Tient-il encore le bureau de Windows ? Alors ce n'est pas un ancien. Prié de partir, il lui arrive de se figer en route, ou de fermer
/// son bureau et d'en rester là : sa barre ne compte plus.
fn en_place(l: &Lui) -> bool {
    let sa_barre = explorateur::barres().into_iter().map(|f| HWND(f as _)).find(|f| interface::programme(*f) == l.pid);
    let bureau = Some(unsafe { GetShellWindow() }).filter(|f| interface::programme(*f) == l.pid);
    if !secours::ancien_note().is_some_and(|a| a.0 == l.pid) {
        return bureau.is_some() || sa_barre.is_some() && !assez_vieux(naissance(l.p));
    }
    let bien = |f: Option<HWND>| f.is_some_and(|f| !unsafe { IsHungAppWindow(f) }.as_bool());
    bien(bureau) && bien(sa_barre)
}

/// Prié de partir, il répond depuis ce temps sans rien fermer : la demande est lue, et il n'en a rien fait. Il reste.
const RESTE: Duration = Duration::from_secs(5);
static REPOND: Mutex<Option<(u32, Instant)>> = Mutex::new(None);
/// Prié de partir, il a encore sa barre et son bureau : il va les fermer d'un instant à l'autre. Ce n'est pas un Explorateur revenu.
/// Faux dès qu'il est sûr qu'il reste ; il n'est alors plus noté.
pub fn va_partir() -> bool {
    let mut depuis = REPOND.lock().unwrap_or_else(|e| e.into_inner());
    let Some((pid, ne)) = secours::ancien_note() else { return false };
    if !ouvrir(pid).is_some_and(|l| naissance(l.p) == ne && en_place(&l)) {
        *depuis = None;
        return false;
    }
    let repond = |f: &HWND| unsafe { SendMessageTimeoutW(*f, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, None) }.0 != 0;
    let sa_barre = explorateur::barres().into_iter().map(|f| HWND(f as _)).find(|f| interface::programme(*f) == pid);
    *depuis = sa_barre.filter(repond).map(|_| depuis.filter(|d| d.0 == pid).unwrap_or((pid, Instant::now())));
    if !depuis.is_some_and(|d| d.1.elapsed() >= RESTE) {
        return true;
    }
    *depuis = None;
    noter("l'Explorateur répond et n'est pas parti : il reste");
    oublier();
    false
}

/// Il va partir : son numéro est gardé jusqu'à sa vraie fin.
pub fn noter_le_depart(pid: u32) {
    *REPOND.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if let Some(l) = ouvrir(pid) {
        secours::noter_ancien(Some((pid, naissance(l.p), false)));
    }
}
/// Il reste en place, finalement.
pub fn oublier() {
    retenir(None);
    secours::noter_ancien(None);
}
/// Celui qui a laissé sa place et vit encore.
fn lui() -> Option<Lui> {
    let (pid, ne) = secours::ancien_note()?;
    match ouvrir(pid).filter(|l| naissance(l.p) == ne) {
        Some(l) => (!en_place(&l)).then_some(l),
        None => {
            oublier();
            None
        }
    }
}
pub fn la() -> bool {
    lui().is_some()
}

/// Ce qu'un programme a d'ouvert et qui se perdrait : l'Explorateur, ou celui de notre bureau, qui copie et questionne comme lui.
pub fn occupation(pid: u32) -> Option<Occupe> {
    let mut r = None;
    for f in fenetres::toutes() {
        let h = HWND(f as _);
        // Même sur un autre bureau virtuel. Sa fenêtre de copie, une fois vide, reste ouverte mais invisible : elle ne compte pas.
        if interface::programme(h) != pid || !unsafe { IsWindowVisible(h) }.as_bool() || interface::a_nous(h) {
            continue;
        }
        let titree = unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32 & WS_CAPTION.0 == WS_CAPTION.0 && !fenetres::titre(f).is_empty();
        match fenetres::classe(h).as_str() {
            "OperationStatusWindow" => return Some(Occupe::Copie),
            "CabinetWClass" | "ExploreWClass" => r = r.or(Some(Occupe::Dossiers)),
            "#32770" => r = Some(Occupe::Question),
            _ if titree && !fenetres::masquee(h) => r = Some(Occupe::Question),
            _ => {}
        }
    }
    r
}
/// Octets lus et écrits, temps de processeur.
pub fn mesure(p: HANDLE) -> (u64, u64) {
    let mut c = IO_COUNTERS::default();
    let _ = unsafe { GetProcessIoCounters(p, &mut c) };
    (c.ReadTransferCount + c.WriteTransferCount, temps(p).1)
}
/// Il lit et écrit beaucoup en ce moment : une copie, peut-être sans fenêtre.
pub fn copie(p: HANDLE) -> bool {
    let avant = mesure(p).0;
    std::thread::sleep(Duration::from_millis(250));
    mesure(p).0 - avant > OCTETS * 4
}

impl Lui {
    fn occupation(&self) -> Option<Occupe> {
        occupation(self.pid)
    }
    fn mesure(&self) -> (u64, u64) {
        mesure(self.p)
    }
    fn copie(&self) -> bool {
        copie(self.p)
    }
    /// Comme à la fermeture d'une session : ses dossiers se ferment, puis chacun de ses fils qui a une fenêtre est prié de finir.
    fn prier(&self) {
        let mut fils = vec![];
        for f in fenetres::toutes() {
            let h = HWND(f as _);
            let mut pid = 0;
            let t = unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid != self.pid {
                continue;
            }
            if matches!(fenetres::classe(h).as_str(), "CabinetWClass" | "ExploreWClass") {
                let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            if !fils.contains(&t) {
                fils.push(t);
            }
        }
        for t in fils {
            let _ = unsafe { PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }
    fn fini(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.p, ms) == WAIT_OBJECT_0 }
    }
    /// Avec le code d'une fin voulue : Windows n'en relance pas un autre.
    fn arreter(&self) -> bool {
        interface::le_vrai_bureau() && !en_place(self) && unsafe { TerminateProcess(self.p, bureau::FIN_VOULUE as u32) }.is_ok() && self.fini(2000)
    }
}

/// Un regard de plus sur lui. Rend le temps jusqu'au prochain, tant qu'il vit.
pub fn avancer() -> Option<u32> {
    let l = lui()?;
    let o = l.occupation();
    retenir(o);
    secours::noter_ancien(Some((l.pid, naissance(l.p), o.is_some())));
    let mut s = SUIVI.lock().unwrap_or_else(|e| e.into_inner());
    if s.pid != l.pid {
        *s = Suivi { pid: l.pid, ..Default::default() };
    }
    let m = l.mesure();
    let calme = o.is_none() && m.0 - s.mesure.0.min(m.0) <= OCTETS && m.1 - s.mesure.1.min(m.1) <= PROCESSEUR;
    s.mesure = m;
    s.calmes = if calme { s.calmes + 1 } else { 0 };
    if s.calmes < CALMES {
        return Some(PAS);
    }
    if !std::mem::replace(&mut s.prie, true) {
        l.prier();
        s.calmes = CALMES - 1; // un regard de plus pour le laisser finir
        return Some(PAS);
    }
    if !l.arreter() {
        s.calmes = 0;
        return Some(PAS);
    }
    noter("l'ancien Explorateur ne faisait plus rien : il est arrêté, sa mémoire est rendue");
    oublier();
    None
}
/// L'Explorateur va revenir : l'ancien doit être parti avant, sinon le nouveau se fige. Faux s'il copie, pose une question, ou n'a pas
/// encore commencé à partir alors qu'on le lui a demandé.
pub fn ecarter() -> bool {
    if va_partir() {
        return false;
    }
    let Some(l) = lui() else { return true };
    let o = l.occupation().filter(|o| *o != Occupe::Dossiers).or_else(|| l.copie().then_some(Occupe::Copie));
    retenir(o);
    if o.is_some() {
        return false;
    }
    l.prier();
    if !l.fini(700) {
        if !l.arreter() {
            return false;
        }
        noter("l'ancien Explorateur tournait encore : il est arrêté avant le retour du nouveau");
    }
    oublier();
    true
}
/// Le nouveau est figé : d'autres Explorateurs, plus vieux que lui et sans rien d'ouvert, le retiennent peut-être.
pub fn ecarter_les_autres(neuf: u32) -> bool {
    let Some(n) = ouvrir(neuf) else { return false };
    let mut fait = false;
    for pid in fenetres::du_nom_de("explorer.exe") {
        let Some(l) = ouvrir(pid).filter(|l| pid != neuf && naissance(l.p) < naissance(n.p) && !en_place(l)) else { continue };
        if l.occupation().is_none() && !l.copie() && l.arreter() {
            noter(&format!("la nouvelle barre de Windows était figée : un Explorateur plus ancien ({pid}) est arrêté"));
            fait = true;
        }
    }
    fait
}
/// L'Explorateur relancé ne vient pas : ceux qui n'ont ni barre, ni bureau, ni rien d'ouvert depuis vingt secondes lui prennent sa place.
pub fn ecarter_les_fantomes() {
    for pid in fenetres::du_nom_de("explorer.exe") {
        let Some(l) = ouvrir(pid).filter(|l| assez_vieux(naissance(l.p)) && !en_place(l)) else { continue };
        if l.occupation().is_none() && !l.copie() && l.arreter() {
            noter(&format!("un Explorateur sans bureau ({pid}) gardait la place : il est arrêté"));
        }
    }
}
/// Il a son bureau et pas de barre. S'il vient de s'ouvrir, elle arrive : faux. Plus vieux et sans rien en cours, il est arrêté.
pub fn ecarter_sans_barre(pid: u32) -> bool {
    let Some(l) = ouvrir(pid) else { return true };
    if !interface::le_vrai_bureau() || !assez_vieux(naissance(l.p)) || l.occupation().is_some() || l.copie() {
        return false;
    }
    noter("l'Explorateur a gardé son bureau sans sa barre : il est arrêté, un autre va s'ouvrir");
    unsafe { TerminateProcess(l.p, bureau::FIN_VOULUE as u32) }.is_ok() && l.fini(2000)
}
/// Le nouveau, figé depuis longtemps sans que personne ne le retienne : Windows en ouvrira un autre avec nous.
pub fn arreter_le_fige(pid: u32) -> bool {
    interface::le_vrai_bureau() && ouvrir(pid).is_some_and(|l| {
        l.occupation().is_none() && !l.copie() && unsafe { TerminateProcess(l.p, bureau::FIN_VOULUE as u32) }.is_ok() && l.fini(2000)
    })
}
