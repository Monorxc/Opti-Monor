//! Un programme lancé en administrateur (une installation, par exemple) qui demande à Windows d'ouvrir un dossier nous passerait ses droits.
//! La fenêtre s'ouvre alors avec les droits ordinaires de la personne, comme le fait l'Explorateur. Repris de `Rust/barre`.
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::SystemServices::SE_GROUP_INTEGRITY;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

/// Refermé quand on n'en a plus besoin.
pub struct Prise(pub HANDLE);
impl Prise {
    pub fn id(&self) -> u32 {
        unsafe { GetProcessId(self.0) }
    }
}
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Le programme de cette fenêtre, pour savoir s'il tombe.
pub fn prise(f: HWND) -> Option<Prise> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(f, Some(&mut pid));
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid).ok().map(Prise)
    }
}
fn jeton(p: HANDLE, droits: TOKEN_ACCESS_MASK) -> Option<Prise> {
    let mut j = HANDLE::default();
    unsafe { OpenProcessToken(p, droits, &mut j) }.ok().map(|_| Prise(j))
}
fn eleve(j: &Prise) -> bool {
    let (mut haut, mut n) = (TOKEN_ELEVATION::default(), 0);
    unsafe { GetTokenInformation(j.0, TokenElevation, Some(&mut haut as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n) }.is_ok() && haut.TokenIsElevated != 0
}
/// Ce programme a-t-il les droits d'administrateur ?
fn trop() -> bool {
    jeton(unsafe { GetCurrentProcess() }, TOKEN_QUERY).is_some_and(|j| eleve(&j))
}
/// Une barre oblique à la fin (« D:\ ») mangerait le guillemet qui ferme.
fn ligne(exe: &Path, mots: &[String]) -> String {
    let mut l = format!("\"{}\"", exe.display());
    for m in mots {
        l += &format!(" \"{}\"", m.trim_end_matches('\\'));
    }
    l
}
/// Vrai : c'est ouvert autrement, celui-ci n'a plus qu'à partir.
pub fn rouvrir(lieux: &[PathBuf]) -> bool {
    let mots: Vec<String> = lieux.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    trop() && std::env::current_exe().is_ok_and(|e| sans_les_droits(&e, &mots).is_some_and(|p| p.is_some()))
}
/// Lance ce programme avec les droits ordinaires de la personne. `None` : il n'est pas parti.
pub fn lancer(exe: &Path, mots: &[String]) -> Option<Prise> {
    if trop() {
        if let Some(p) = sans_les_droits(exe, mots)? {
            return Some(p);
        }
    }
    let mut l = chemins_large(&ligne(exe, mots));
    demarrer(|si, pi| unsafe { CreateProcessW(&HSTRING::from(exe.as_os_str()), Some(PWSTR(l.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, &dossier(exe), si, pi) })
}
fn chemins_large(s: &str) -> Vec<u16> {
    crate::chemins::large(s)
}
/// Où il travaille : son propre dossier, pour n'en retenir aucun autre.
fn dossier(exe: &Path) -> HSTRING {
    HSTRING::from(exe.parent().unwrap_or(exe).as_os_str())
}
fn demarrer(f: impl FnOnce(&STARTUPINFOW, &mut PROCESS_INFORMATION) -> Result<()>) -> Option<Prise> {
    let (si, mut pi) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
    f(&si, &mut pi).ok()?;
    let _ = unsafe { CloseHandle(pi.hThread) };
    Some(Prise(pi.hProcess))
}
/// `Some(None)` : l'Explorateur a lui-même ces droits (contrôle de compte éteint), il n'y a rien de mieux à faire. `None` : Windows a refusé.
fn sans_les_droits(exe: &Path, mots: &[String]) -> Option<Option<Prise>> {
    let j = match du_bureau() {
        Some(j) if eleve(&j) => return Some(None),
        Some(j) => j,
        // Pas d'Explorateur (la barre l'a remplacé) : les nôtres, sans ceux d'administrateur.
        None => abaisse()?,
    };
    unsafe {
        let mut neuf = HANDLE::default();
        DuplicateTokenEx(j.0, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID, None, SecurityImpersonation, TokenPrimary, &mut neuf).ok()?;
        let neuf = Prise(neuf);
        let mut l = chemins_large(&ligne(exe, mots));
        Some(Some(demarrer(|si, pi| CreateProcessWithTokenW(neuf.0, CREATE_PROCESS_LOGON_FLAGS(0), &HSTRING::from(exe.as_os_str()), Some(PWSTR(l.as_mut_ptr())), PROCESS_CREATION_FLAGS(0), None, &dossier(exe), si, pi))?))
    }
}
/// Les droits de l'Explorateur, s'il tient le bureau.
fn du_bureau() -> Option<Prise> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let p = Prise(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().filter(|_| pid != 0)?);
        jeton(p.0, TOKEN_DUPLICATE | TOKEN_QUERY)
    }
}
/// Nos droits, ramenés à ceux d'un programme ordinaire.
fn abaisse() -> Option<Prise> {
    unsafe {
        let j = jeton(GetCurrentProcess(), TOKEN_ALL_ACCESS)?;
        let mut bas = HANDLE::default();
        CreateRestrictedToken(j.0, LUA_TOKEN, None, None, None, &mut bas).ok()?;
        let bas = Prise(bas);
        let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
        let (s, mut n) = (PSID(sid.as_mut_ptr() as _), SECURITY_MAX_SID_SIZE);
        CreateWellKnownSid(WinMediumLabelSid, None, Some(s), &mut n).ok()?;
        let niveau = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: s, Attributes: SE_GROUP_INTEGRITY as u32 } };
        SetTokenInformation(bas.0, TokenIntegrityLevel, &niveau as *const _ as _, size_of::<TOKEN_MANDATORY_LABEL>() as u32 + n).ok()?;
        Some(bas)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn la_ligne() {
        assert_eq!(ligne(Path::new(r"C:\Mes jeux\D.exe"), &[r"D:\".into(), r"C:\Un dossier".into()]), r#""C:\Mes jeux\D.exe" "D:" "C:\Un dossier""#);
    }
}
