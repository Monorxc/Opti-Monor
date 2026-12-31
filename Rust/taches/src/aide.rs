//! Un autre exemplaire de ce programme (`--faire`), lancé juste le temps d'ouvrir un dossier, les propriétés d'un fichier, une page Internet ou un programme.
//! Ce que Windows charge pour cela (l'interface, les modules d'autres logiciels) ne reste donc jamais dans la fenêtre, et ne peut pas la figer.
use crate::demarrage::etendre;
use crate::droits;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quoi {
    Emplacement,
    Proprietes,
    Chercher,
    Executer,
    /// Avec les droits d'administrateur, demandés par Windows.
    ExecuterAdmin,
}
const NOMS: [(Quoi, &str); 5] = [(Quoi::Emplacement, "emplacement"), (Quoi::Proprietes, "proprietes"), (Quoi::Chercher, "chercher"), (Quoi::Executer, "executer"), (Quoi::ExecuterAdmin, "executer-admin")];

/// Un texte quelconque (guillemets, barres, accents) passe d'un programme à l'autre sans pouvoir être lu de travers.
/// Dans les essais seulement : où en est l'ouverture, en millisecondes depuis la création du programme.
#[cfg(feature = "scenario")]
pub static ETAPES: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
#[cfg(feature = "scenario")]
pub fn etape(quoi: &str) {
    use std::io::Write;
    use windows::Win32::System::{SystemInformation::GetSystemTimePreciseAsFileTime, Threading::*};
    let Some(p) = ETAPES.get() else { return };
    let (mut c, mut x) = (Default::default(), Default::default());
    let (mut y, mut z) = (Default::default(), Default::default());
    let n = |f: windows::Win32::Foundation::FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut x, &mut y, &mut z) };
    let ici = unsafe { GetSystemTimePreciseAsFileTime() };
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(p) {
        let _ = writeln!(f, "{quoi} {}", n(ici).saturating_sub(n(c)) / 10000);
    }
}
#[cfg(not(feature = "scenario"))]
pub fn etape(_: &str) {}
pub fn coder(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
pub fn decoder(s: &str) -> Option<String> {
    let o: Option<Vec<u8>> = (0..s.len() / 2).map(|i| s.get(2 * i..2 * i + 2).and_then(|x| u8::from_str_radix(x, 16).ok())).collect();
    o.filter(|_| s.len().is_multiple_of(2)).and_then(|o| String::from_utf8(o).ok())
}
/// Demandé par la fenêtre. Attend la réponse (0 : fait), sauf pour les propriétés, qui restent ouvertes.
pub fn demander(q: Quoi, sur: &str) -> u32 {
    if cfg!(feature = "scenario") {
        #[cfg(feature = "scenario")]
        crate::scenario::noter(&format!("aide : {} {sur}", NOMS[q as usize].1));
        return 0;
    }
    let Ok(exe) = std::env::current_exe() else { return 1 };
    let mots = ["--faire".to_string(), NOMS[q as usize].1.into(), coder(sur)];
    // Ouvert en administrateur, ce gestionnaire ne passe pas ses droits à un dossier ni à un navigateur.
    let Some(p) = droits::lancer(&exe, &mots) else { return 1 };
    if q == Quoi::Proprietes {
        return 0;
    }
    unsafe {
        use windows::Win32::System::Threading::*;
        let mut code = 1;
        if WaitForSingleObject(p.0, 60_000) == WAIT_OBJECT_0 {
            let _ = GetExitCodeProcess(p.0, &mut code);
        } else {
            code = 0; // Windows est encore en train de répondre.
        }
        code
    }
}
/// Le travail lui-même. Rend le code de Windows : 0, c'est fait.
pub fn servir(quoi: &str, sur: &str) -> u32 {
    let (Some(q), Some(sur)) = (NOMS.iter().find(|n| n.1 == quoi).map(|n| n.0), decoder(sur)) else { return 87 };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        match q {
            Quoi::Emplacement => montrer(Path::new(&sur)),
            Quoi::Proprietes => {
                let c = lancer(&sur, "", w!("properties"), SEE_MASK_INVOKEIDLIST);
                if c == 0 {
                    rester();
                }
                c
            }
            Quoi::Chercher => lancer(&format!("https://www.google.com/search?q={}", echapper(&sur)), "", PCWSTR::null(), 0),
            Quoi::Executer | Quoi::ExecuterAdmin => {
                let (f, mots) = couper(&sur);
                lancer(&f, &mots, if q == Quoi::ExecuterAdmin { w!("runas") } else { PCWSTR::null() }, 0)
            }
        }
    }
}
unsafe fn montrer(p: &Path) -> u32 {
    unsafe {
        let mut id = std::ptr::null_mut();
        if let Err(e) = SHParseDisplayName(&HSTRING::from(p.as_os_str()), None, &mut id, 0, None) {
            return e.code().0 as u32 & 0xffff;
        }
        let r = SHOpenFolderAndSelectItems(id, None, 0);
        CoTaskMemFree(Some(id as _));
        r.map_or_else(|e| e.code().0 as u32 & 0xffff, |_| 0)
    }
}
unsafe fn lancer(f: &str, mots: &str, verbe: PCWSTR, masque: u32) -> u32 {
    let (f, m) = (HSTRING::from(f), HSTRING::from(mots));
    let ici = std::env::var("USERPROFILE").unwrap_or_default();
    let ici = HSTRING::from(ici);
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC | masque, lpVerb: verbe, lpFile: PCWSTR(f.as_ptr()), lpParameters: PCWSTR(m.as_ptr()), lpDirectory: PCWSTR(ici.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    unsafe { ShellExecuteExW(&mut i) }.map_or_else(|e| (e.code().0 as u32 & 0xffff).max(1), |_| 0)
}
/// Tant que la fenêtre des propriétés est ouverte : elle vit dans ce programme.
unsafe fn rester() {
    unsafe extern "system" fn a_moi(f: HWND, l: LPARAM) -> BOOL {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(f, Some(&mut pid));
            if pid == std::process::id() && IsWindowVisible(f).as_bool() {
                *(l.0 as *mut bool) = true;
                return FALSE;
            }
        }
        TRUE
    }
    let depart = std::time::Instant::now();
    let mut vue = false;
    loop {
        unsafe {
            let mut m = MSG::default();
            MsgWaitForMultipleObjects(None, false, 200, QS_ALLINPUT);
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let mut la = false;
            let _ = EnumWindows(Some(a_moi), LPARAM(&mut la as *mut _ as isize));
            vue |= la;
            if !la && (vue || depart.elapsed().as_secs() > 8) {
                return;
            }
        }
    }
}
pub fn echapper(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Ce que la personne a écrit : le programme, puis le reste. « C:\Mes jeux\x.exe -a » marche aussi sans guillemets.
pub fn couper(s: &str) -> (String, String) {
    let s = etendre(s.trim());
    if let Some((p, r)) = s.strip_prefix('"').and_then(|r| r.split_once('"')) {
        return (p.into(), r.trim().into());
    }
    let est_la = |p: &str| p.contains(['\\', '/']) && PathBuf::from(p).exists();
    if est_la(&s) || !s.contains(' ') {
        return (s, String::new());
    }
    let coupes: Vec<usize> = s.match_indices(' ').map(|x| x.0).collect();
    let ou = coupes.iter().copied().find(|i| est_la(&s[..*i]) || est_la(&format!("{}.exe", &s[..*i]))).unwrap_or(coupes[0]);
    (s[..ou].into(), s[ou..].trim().into())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn aller_retour() {
        for s in ["", "é \"a\" \\", "C:\\x y\\"] {
            assert_eq!(decoder(&coder(s)).as_deref(), Some(s));
        }
        assert!(decoder("abc").is_none() && decoder("zz").is_none());
        assert_eq!(echapper("a é&b.exe"), "a%20%C3%A9%26b.exe");
    }
    #[test]
    fn ce_qui_est_ecrit() {
        let c = |s: &str| couper(s);
        assert_eq!(c("notepad"), ("notepad".into(), "".into()));
        assert_eq!(c("notepad  a b.txt"), ("notepad".into(), "a b.txt".into()));
        assert_eq!(c("\"C:\\a b\\x.exe\" -s"), ("C:\\a b\\x.exe".into(), "-s".into()));
        let d = std::env::temp_dir().join(format!("opti taches {}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("un jeu.exe"), b"").unwrap();
        let p = d.join("un jeu.exe").display().to_string();
        assert_eq!(c(&format!("{p} -x 1")), (p.clone(), "-x 1".into()));
        assert_eq!(c(&p), (p.clone(), "".into()));
        assert_eq!(c("%SystemRoot%\\explorer.exe /e").1, "/e");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
