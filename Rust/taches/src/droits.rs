//! Les droits d'administrateur : les demander pour ce gestionnaire, et ne pas les passer à ce qu'il ouvre. Repris de `Rust/explorateur`.
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::SystemServices::SE_GROUP_INTEGRITY;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Refermé quand on n'en a plus besoin.
pub struct Prise(pub HANDLE);
unsafe impl Send for Prise {}
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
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
pub fn admin() -> bool {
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
/// Lance ce programme avec les droits ordinaires de la personne. `None` : il n'est pas parti.
pub fn lancer(exe: &Path, mots: &[String]) -> Option<Prise> {
    if admin() {
        if let Some(p) = sans_les_droits(du_bureau(), exe, mots)? {
            return Some(p);
        }
    }
    avec_les_miens(exe, mots, NORMAL_PRIORITY_CLASS)
}
pub fn avec_les_miens(exe: &Path, mots: &[String], priorite: PROCESS_CREATION_FLAGS) -> Option<Prise> {
    let mut l = large(&ligne(exe, mots));
    demarrer(|si, pi| unsafe { CreateProcessW(&HSTRING::from(exe.as_os_str()), Some(PWSTR(l.as_mut_ptr())), None, None, false, priorite, None, &dossier(exe), si, pi) })
}
/// Les droits de l'Explorateur, pris avant qu'il se ferme : ils servent à le rouvrir pareil.
pub struct Ordinaire(Option<Prise>, bool);
impl Ordinaire {
    pub fn du_bureau() -> Ordinaire {
        Ordinaire(du_bureau(), admin())
    }
    pub fn lancer(self, exe: &Path, mots: &[String]) -> bool {
        if self.1 {
            if let Some(Some(_)) = sans_les_droits(self.0, exe, mots) {
                return true;
            }
        }
        avec_les_miens(exe, mots, NORMAL_PRIORITY_CLASS).is_some()
    }
}
pub fn large(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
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
/// Demande les droits à Windows, puis lance ce programme avec eux. `None` : la personne a dit non, ou Windows a refusé.
pub fn avec_les_droits(exe: &Path, mots: &[String], attendre: bool) -> Option<Option<u32>> {
    let (e, m) = (HSTRING::from(exe.as_os_str()), HSTRING::from(mots.iter().map(|m| format!("\"{}\"", m.trim_end_matches('\\'))).collect::<Vec<_>>().join(" ")));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(e.as_ptr()), lpParameters: PCWSTR(m.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    unsafe {
        // Sans fenêtre à qui se rattacher, la demande de Windows reste parfois cachée dans la barre des tâches.
        let (f, mut pid) = (GetForegroundWindow(), 0);
        GetWindowThreadProcessId(f, Some(&mut pid));
        if pid == std::process::id() {
            i.hwnd = f;
        }
        ShellExecuteExW(&mut i).ok()?;
        if i.hProcess.is_invalid() {
            return Some(None);
        }
        let p = Prise(i.hProcess);
        if !attendre {
            return Some(None);
        }
        let mut code = 0;
        WaitForSingleObject(p.0, 120_000);
        GetExitCodeProcess(p.0, &mut code).ok()?;
        Some(Some(code))
    }
}
/// `Some(None)` : l'Explorateur a lui-même ces droits (contrôle de compte éteint), il n'y a rien de mieux à faire. `None` : Windows a refusé.
fn sans_les_droits(bureau: Option<Prise>, exe: &Path, mots: &[String]) -> Option<Option<Prise>> {
    let j = match bureau {
        Some(j) if eleve(&j) => return Some(None),
        Some(j) => j,
        // Pas d'Explorateur (la barre l'a remplacé) : les nôtres, sans ceux d'administrateur.
        None => abaisse()?,
    };
    unsafe {
        let mut neuf = HANDLE::default();
        DuplicateTokenEx(j.0, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID, None, SecurityImpersonation, TokenPrimary, &mut neuf).ok()?;
        let neuf = Prise(neuf);
        let mut l = large(&ligne(exe, mots));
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
