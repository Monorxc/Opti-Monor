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
/// Les droits d'administrateur donnés par Windows à ce seul programme, en plus des droits habituels. Faux aussi quand le contrôle de compte est coupé : là, Windows ne demande jamais rien à personne.
pub fn eleve_a_part() -> bool {
    let (mut sorte, mut n) = (TOKEN_ELEVATION_TYPE::default(), 0);
    jeton(unsafe { GetCurrentProcess() }, TOKEN_QUERY).is_some_and(|j| unsafe { GetTokenInformation(j.0, TokenElevationType, Some(&mut sorte as *mut _ as _), size_of::<TOKEN_ELEVATION_TYPE>() as u32, &mut n) }.is_ok()) && sorte == TokenElevationTypeFull
}
/// Les bibliothèques demandées par leur nom ne sont cherchées que chez Windows : un fichier posé à côté du programme n'entre pas. À appeler en tout premier.
pub fn bibliotheques_de_windows_seulement() {
    use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}
/// Avec les droits : Windows ne suit plus les jonctions posées par un programme sans droits.
pub fn pas_de_jonctions_des_autres() -> bool {
    // Un seul réglage : « EnforceRedirectionTrust ».
    let regle = 1u32;
    unsafe { SetProcessMitigationPolicy(ProcessRedirectionTrustPolicy, &regle as *const u32 as _, size_of::<u32>()) }.is_ok()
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
    /// Dans un autre programme d'essai : le réglage ne se défait pas.
    #[test]
    fn regle_des_jonctions() {
        if std::env::var_os("OPTI_ESSAI_JONCTIONS").is_some() {
            assert!(pas_de_jonctions_des_autres());
            let mut lu = 0u32;
            unsafe { GetProcessMitigationPolicy(GetCurrentProcess(), ProcessRedirectionTrustPolicy, &mut lu as *mut u32 as _, 4) }.unwrap();
            assert_eq!(lu & 1, 1);
            let b = std::path::PathBuf::from(std::env::var_os("OPTI_ESSAI_JONCTIONS").unwrap());
            // Posée sans droits : Windows refuse de la suivre (448). Posée par un administrateur, il la suit.
            if !admin() {
                assert!(std::fs::write(b.join("lien").join("x"), "x").is_err());
            }
            return;
        }
        let b = std::env::temp_dir().join(format!("opti-taches-jonctions-{}", std::process::id()));
        std::fs::create_dir_all(b.join("cible")).unwrap();
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(b.join("lien")).arg(b.join("cible")).output().unwrap().status.success());
        let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "droits::essais::regle_des_jonctions", "--nocapture"]).env("OPTI_ESSAI_JONCTIONS", &b).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
        std::fs::remove_dir(b.join("lien")).unwrap();
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Écrit dans le programme lui-même (`.cargo/config.toml`) : Windows ne cherche ses bibliothèques que chez lui.
    #[test]
    fn bibliotheques_liees() {
        let o = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let n = |a: usize, l: usize| o[a..a + l].iter().rev().fold(0usize, |s, b| s << 8 | *b as usize);
        let pe = n(0x3c, 4);
        let (sections, facultatif) = (n(pe + 6, 2), pe + 24);
        // La dixième entrée de la table : les réglages de chargement.
        let adresse = n(facultatif + 112 + 10 * 8, 4);
        let s = (0..sections).map(|i| facultatif + n(pe + 20, 2) + i * 40).find(|s| (n(s + 12, 4)..n(s + 12, 4) + n(s + 8, 4)).contains(&adresse)).unwrap();
        let ici = adresse - n(s + 12, 4) + n(s + 20, 4);
        assert_eq!(n(ici + 0x4e, 2), 0x800);
    }
    #[test]
    fn la_ligne() {
        assert_eq!(ligne(Path::new(r"C:\Mes jeux\D.exe"), &[r"D:\".into(), r"C:\Un dossier".into()]), r#""C:\Mes jeux\D.exe" "D:" "C:\Un dossier""#);
    }
}
