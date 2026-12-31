//! Une barre ouverte en administrateur (par une installation, par exemple) se rouvre avec les droits ordinaires de la personne :
//! sinon, chaque programme lancé depuis elle les recevrait aussi, et elle ne pourrait plus recevoir ce qu'on y dépose.
use crate::noter;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetShellWindow, GetWindowThreadProcessId};

/// Dit à la suivante qu'elle est déjà passée par là : elle ne se rouvrira pas sans fin.
const DEJA: &str = "--deja-rouverte";

fn jeton(p: HANDLE, droits: TOKEN_ACCESS_MASK) -> Option<HANDLE> {
    let mut j = HANDLE::default();
    unsafe { OpenProcessToken(p, droits, &mut j) }.ok().map(|_| j)
}
fn eleve(j: HANDLE) -> bool {
    let (mut haut, mut n) = (TOKEN_ELEVATION::default(), 0);
    unsafe { GetTokenInformation(j, TokenElevation, Some(&mut haut as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n) }.is_ok() && haut.TokenIsElevated != 0
}
/// Ce programme a-t-il les droits d'administrateur ?
pub fn trop() -> bool {
    jeton(unsafe { GetCurrentProcess() }, TOKEN_QUERY).is_some_and(|j| {
        let r = eleve(j);
        let _ = unsafe { CloseHandle(j) };
        r
    })
}
/// La fenêtre de devant est-elle à un programme administrateur ? Windows refuse alors les touches que nous envoyons.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn devant_protege() -> bool {
    protegee(unsafe { GetForegroundWindow() })
}
pub fn protegee(f: HWND) -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(f, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return pid != 0 };
        let j = jeton(p, TOKEN_QUERY);
        let _ = CloseHandle(p);
        // Son jeton nous est refusé : c'est bien qu'il est au-dessus de nous.
        j.is_none_or(|j| {
            let r = eleve(j);
            let _ = CloseHandle(j);
            r
        }) && !trop()
    }
}
/// La même commande, avec la marque, et sans rien perdre des dossiers à espaces.
fn ligne(exe: &str, args: &[String]) -> Option<String> {
    if args.iter().any(|a| a == DEJA) {
        return None;
    }
    // Aucun argument de la barre ne contient de guillemet ; une barre oblique à la fin d'un dossier mangerait celui qui ferme.
    let cite = |a: &str| if a.contains([' ', '\t']) { format!("\"{}\"", a.trim_end_matches('\\')) } else { a.to_string() };
    Some(std::iter::once(format!("\"{exe}\"")).chain(args.iter().map(|a| cite(a))).chain([DEJA.into()]).collect::<Vec<_>>().join(" "))
}
/// Rouvre la barre avec les droits de l'Explorateur, comme un double clic. Vrai si c'est fait : celle-ci n'a plus qu'à partir.
pub fn rouvrir(args: &[String]) -> bool {
    let Some(exe) = std::env::current_exe().ok().map(|e| e.to_string_lossy().into_owned()) else { return false };
    let Some(l) = ligne(&exe, args) else { return false };
    match avec_les_droits_du_bureau(&exe, &l) {
        Ok(oui) => oui,
        Err(e) => {
            noter(&format!("ouverte en administrateur, et pas pu se rouvrir sans : {e}"));
            false
        }
    }
}
/// Faux : l'Explorateur a lui-même ces droits (contrôle de compte éteint), il n'y a rien de mieux à faire.
fn avec_les_droits_du_bureau(exe: &str, ligne: &str) -> Result<bool> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let j = jeton(p, TOKEN_DUPLICATE | TOKEN_QUERY);
        let _ = CloseHandle(p);
        let j = j.ok_or_else(Error::from_thread)?;
        if eleve(j) {
            let _ = CloseHandle(j);
            return Ok(false);
        }
        let mut neuf = HANDLE::default();
        let r = DuplicateTokenEx(j, TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_ADJUST_DEFAULT | TOKEN_ADJUST_SESSIONID, None, SecurityImpersonation, TokenPrimary, &mut neuf);
        let _ = CloseHandle(j);
        r?;
        let mut l: Vec<u16> = ligne.encode_utf16().chain([0]).collect();
        let (si, mut pi) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
        let r = CreateProcessWithTokenW(neuf, CREATE_PROCESS_LOGON_FLAGS(0), &HSTRING::from(exe), Some(PWSTR(l.as_mut_ptr())), PROCESS_CREATION_FLAGS(0), None, None, &si, &mut pi);
        let _ = CloseHandle(neuf);
        r?;
        let _ = (CloseHandle(pi.hThread), CloseHandle(pi.hProcess));
        Ok(true)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn se_rouvrir_une_seule_fois() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let l = ligne(r"C:\Mes jeux\Barre.exe", &v(&["--donnees", r"D:\Un dossier\", "--langue", "fr"])).unwrap();
        assert_eq!(l, r#""C:\Mes jeux\Barre.exe" --donnees "D:\Un dossier" --langue fr --deja-rouverte"#);
        assert_eq!(ligne("x", &v(&["--deja-rouverte"])), None);
    }
}
