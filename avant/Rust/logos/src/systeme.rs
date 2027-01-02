//! Les programmes ouverts : leur chemin, leur nom, en lancer un, en fermer un.
use crate::base::{etroit, large, p};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::{PCSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::ProcessStatus::K32EnumProcesses;
use windows::Win32::System::Threading::{TerminateProcess, PROCESS_TERMINATE, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, GW_OWNER, SW_HIDE, WM_CLOSE};

/// Fait attendre un fil, jusqu'à ce qu'un autre le réveille.
pub struct Reveil(Mutex<bool>, Condvar);
impl Reveil {
    pub const fn neuf() -> Reveil {
        Reveil(Mutex::new(false), Condvar::new())
    }
    pub fn sonner(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.1.notify_all();
    }
    /// Oui : réveillé avant la fin.
    pub fn attendre(&self, duree: Duration) -> bool {
        let garde = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let (mut garde, _) = self.1.wait_timeout_while(garde, duree, |sonne| !*sonne).unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *garde)
    }
}
/// Une fonction de Windows demandée seulement quand on s'en sert : le programme s'ouvre même si elle manque, et ne garde pas sa bibliothèque pour rien.
pub fn fonction(bibliotheque: &str, nom: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe { GetProcAddress(LoadLibraryExW(p(&large(bibliotheque)), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?, nom) }
}
/// Regarde toutes les 100 ms, jusqu'à ce que ce soit vrai.
pub fn attendre(ms: u64, mut condition: impl FnMut() -> bool) -> bool {
    let debut = Instant::now();
    loop {
        if condition() {
            return true;
        }
        if debut.elapsed().as_millis() as u64 > ms {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// Pose la question de Windows, puis attend la fin de ce programme-ci, relancé avec les droits. Son code de sortie, ou l'erreur de Windows.
pub fn avec_droits(mots: &str, ms: u32) -> Result<u32, u32> {
    let (exe, mots, verbe) = (large(&std::env::current_exe().map_err(|_| 2u32)?.to_string_lossy()), large(mots), large("runas"));
    let mut d = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: p(&verbe), lpFile: p(&exe), lpParameters: p(&mots), nShow: SW_HIDE.0, ..Default::default() };
    unsafe {
        let fil = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let lance = ShellExecuteExW(&mut d);
        let erreur = GetLastError().0;
        if fil.is_ok() {
            CoUninitialize();
        }
        if lance.is_err() || d.hProcess.is_invalid() {
            return Err(erreur);
        }
        let h = Poignee(d.hProcess);
        let mut code = u32::MAX;
        if WaitForSingleObject(h.0, ms).0 != 0 || GetExitCodeProcess(h.0, &mut code).is_err() {
            return Err(0);
        }
        Ok(code)
    }
}

/// Un programme ouvert, rendu en sortant.
struct Poignee(HANDLE);
impl Poignee {
    fn ouvrir(numero: u32, droits: PROCESS_ACCESS_RIGHTS) -> Option<Poignee> {
        if numero == 0 {
            return None;
        }
        unsafe { OpenProcess(droits, false, numero) }.ok().map(Poignee)
    }
}
impl Drop for Poignee {
    fn drop(&mut self) {
        unsafe { _ = CloseHandle(self.0) };
    }
}
/// Avec le droit le plus faible : lire le nom du programme.
pub fn chemin_de(numero: u32) -> Option<String> {
    let h = Poignee::ouvrir(numero, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    unsafe { QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) }.ok()?;
    Some(etroit(&b[..n as usize]))
}
/// Rien : Windows n'a pas su répondre.
pub fn tous_les_programmes() -> Option<Vec<u32>> {
    let mut tous = vec![0u32; 8192];
    let mut octets = 0;
    unsafe { K32EnumProcesses(tous.as_mut_ptr(), (tous.len() * 4) as u32, &mut octets) }.as_bool().then(|| {
        tous.truncate(octets as usize / 4);
        tous
    })
}
/// Attend qu'il se ferme. Oui : il n'est plus là.
pub fn attendre_fin(numero: u32, ms: u32) -> bool {
    match Poignee::ouvrir(numero, PROCESS_SYNCHRONIZE) {
        Some(h) => unsafe { WaitForSingleObject(h.0, ms) }.0 == 0,
        None => true,
    }
}
/// Oui : il est fermé.
pub fn arreter(numero: u32) -> bool {
    Poignee::ouvrir(numero, PROCESS_TERMINATE).is_some_and(|h| unsafe { TerminateProcess(h.0, 0) }.is_ok())
}
/// Lancé tout de suite, sans l'attendre ni ouvrir de fenêtre noire.
pub fn demarrer(exe: &Path, mots: &[&str]) -> bool {
    const SANS_CONSOLE: u32 = 0x0800_0000;
    std::process::Command::new(exe).args(mots).creation_flags(SANS_CONSOLE).spawn().is_ok()
}
/// Ce que le fichier dit de lui-même, par exemple « ProductName ».
pub fn fiche_fichier(chemin: &str, champ: &str) -> Option<String> {
    let f = large(chemin);
    unsafe {
        let n = GetFileVersionInfoSizeW(p(&f), None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(p(&f), None, n, b.as_mut_ptr().cast()).ok()?;
        let lire = |quoi: &str| {
            let (q, mut ou, mut taille) = (large(quoi), std::ptr::null_mut(), 0u32);
            (VerQueryValueW(b.as_ptr().cast(), p(&q), &mut ou, &mut taille).as_bool() && !ou.is_null() && taille > 0).then_some((ou, taille as usize))
        };
        let (l, _) = lire("\\VarFileInfo\\Translation").filter(|(_, t)| *t >= 4)?;
        let l = std::slice::from_raw_parts(l.cast::<u16>(), 2);
        let (t, n) = lire(&format!("\\StringFileInfo\\{:04x}{:04x}\\{champ}", l[0], l[1]))?;
        Some(etroit(std::slice::from_raw_parts(t.cast::<u16>(), n)))
    }
}
/// Les fenêtres principales d'un programme, d'après son chemin complet : son numéro, sa fenêtre.
pub fn fenetres_de(exe: &Path) -> Vec<(u32, HWND)> {
    unsafe extern "system" fn une(f: HWND, l: LPARAM) -> windows::core::BOOL {
        let v = &mut *(l.0 as *mut Vec<(u32, HWND)>);
        if IsWindowVisible(f).as_bool() && GetWindow(f, GW_OWNER).unwrap_or_default().is_invalid() {
            let mut n = 0;
            GetWindowThreadProcessId(f, Some(&mut n));
            if !v.iter().any(|x| x.0 == n) {
                v.push((n, f));
            }
        }
        true.into()
    }
    let mut v: Vec<(u32, HWND)> = vec![];
    unsafe { _ = EnumWindows(Some(une), LPARAM(&mut v as *mut _ as isize)) };
    v.retain(|(n, _)| chemin_de(*n).is_some_and(|c| c.eq_ignore_ascii_case(&exe.to_string_lossy())));
    v
}
/// Demande à la fenêtre de se fermer, comme sa croix. Si elle a une question à poser (un réglage pas encore appliqué), elle passe devant,
/// et on attend la réponse. Faux : elle est restée ouverte.
pub fn fermer_application(exe: &Path, montrer: impl Fn(), attente: u32, reponse: u32) -> bool {
    let ouvertes = fenetres_de(exe);
    for (_, f) in &ouvertes {
        unsafe { _ = PostMessageW(Some(*f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    ouvertes.iter().all(|(n, _)| {
        attendre_fin(*n, attente) || {
            montrer();
            attendre_fin(*n, reponse)
        }
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn soi_meme() {
        let moi = chemin_de(std::process::id()).unwrap();
        assert!(moi.eq_ignore_ascii_case(&std::env::current_exe().unwrap().to_string_lossy()));
        assert!(tous_les_programmes().unwrap().contains(&std::process::id()));
        assert!(chemin_de(0).is_none() && !attendre_fin(std::process::id(), 0));
        assert!(fenetres_de(Path::new(&moi)).is_empty());
        let w = std::env::var("SystemRoot").unwrap();
        assert!(fiche_fichier(&format!("{w}\\explorer.exe"), "ProductName").unwrap().contains("Windows"));
        assert!(fiche_fichier("Z:\\rien.exe", "ProductName").is_none());
    }
    /// Une copie de ces essais, lancée à part, tient lieu de programme. « Quoi » : ce qu'elle répond quand on lui demande de se fermer.
    /// « oui » se ferme, un nombre pose une question et se ferme après ce temps, « non » reste ouverte, « sans » n'a pas de fenêtre.
    #[test]
    fn faux_programme() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let Ok(quoi) = std::env::var("OPTI_FAUX") else { return };
        if quoi == "sans" {
            return std::thread::sleep(Duration::from_secs(20));
        }
        extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> windows::Win32::Foundation::LRESULT {
            if m != WM_CLOSE {
                return unsafe { DefWindowProcW(f, m, w, l) };
            }
            std::fs::write(std::env::current_exe().unwrap().with_extension("txt"), "demande").unwrap();
            match std::env::var("OPTI_FAUX").unwrap().parse::<u32>() {
                Ok(ms) => _ = unsafe { SetTimer(Some(f), 1, ms, None) },
                Err(_) if std::env::var("OPTI_FAUX").unwrap() == "oui" => unsafe { PostQuitMessage(0) },
                Err(_) => {}
            }
            Default::default()
        }
        unsafe {
            let nom = large("OptiMonor.Faux");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(recevoir), lpszClassName: p(&nom), ..Default::default() });
            // Loin des écrans, et sans prendre la main.
            let f = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, p(&nom), p(&nom), WS_POPUP, -20000, 0, 50, 50, None, None, None, None).unwrap();
            _ = ShowWindow(f, SW_SHOWNOACTIVATE);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() && m.message != WM_TIMER {
                DispatchMessageW(&m);
            }
        }
    }
    #[test]
    fn quitter_ferme_la_fenetre() {
        use std::cell::Cell;
        use std::process::{Child, Command, Stdio};
        struct Lances(Vec<Child>);
        impl Drop for Lances {
            fn drop(&mut self) {
                for e in &mut self.0 {
                    let _ = e.kill();
                    let _ = e.wait();
                }
            }
        }
        let d = std::env::temp_dir().join(format!("opti-logos-quitter-{}", std::process::id()));
        let copie = |ou: &str| {
            std::fs::create_dir_all(d.join(ou)).unwrap();
            std::fs::copy(std::env::current_exe().unwrap(), d.join(ou).join("Faux.exe")).unwrap();
            d.join(ou).join("Faux.exe")
        };
        let (ici, ailleurs) = (copie("ici"), copie("ailleurs"));
        let mut l = Lances(vec![]);
        let lancer = |l: &mut Lances, exe: &Path, quoi: &str| {
            l.0.push(Command::new(exe).args(["systeme::essais::faux_programme", "--exact"]).env("OPTI_FAUX", quoi).creation_flags(0x0800_0000).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
            let (n, debut) = (l.0.last().unwrap().id(), Instant::now());
            while quoi != "sans" && !fenetres_de(exe).iter().any(|f| f.0 == n) {
                assert!(debut.elapsed().as_secs() < 8, "pas ouvert");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        let fermer = || {
            let montree = Cell::new(0);
            (fermer_application(&ici, || montree.set(montree.get() + 1), 700, 1500), montree.get())
        };
        let fini = |l: &mut Lances| l.0.last_mut().unwrap().try_wait().unwrap().is_some();
        lancer(&mut l, &ailleurs, "oui");
        lancer(&mut l, &ici, "sans");
        assert_eq!(fermer(), (true, 0), "aucune fenêtre ouverte : on peut quitter");
        lancer(&mut l, &ici, "oui");
        assert_eq!((fermer(), fini(&mut l)), ((true, 0), true), "elle se ferme");
        lancer(&mut l, &ici, "1200");
        assert_eq!((fermer(), fini(&mut l)), ((true, 1), true), "elle a une question : montrée, puis fermée");
        lancer(&mut l, &ici, "non");
        assert_eq!((fermer(), fini(&mut l)), ((false, 1), false), "elle reste ouverte : l'icône aussi");
        assert!(l.0[0].try_wait().unwrap().is_none() && l.0[1].try_wait().unwrap().is_none() && !ailleurs.with_extension("txt").exists(), "une copie d'un autre dossier, et un profil qui s'applique, ne sont pas touchés");
        drop(l);
        std::fs::remove_dir_all(d).unwrap();
    }
}
