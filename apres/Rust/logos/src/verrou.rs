//! Les verrous partagés avec l'application. Sans droits précis, celui d'un programme ouvert en administrateur serait interdit à un programme normal.
use crate::base::{large, p};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HLOCAL, LocalFree, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, OpenProcessToken, ReleaseMutex, WaitForSingleObject};

fn moi() -> Option<String> {
    unsafe {
        let mut jeton = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut jeton).ok()?;
        let mut b = vec![0u64; 32];
        let mut n = 0;
        let lu = GetTokenInformation(jeton, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut n);
        let _ = CloseHandle(jeton);
        lu.ok()?;
        let mut t = windows::core::PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut t).ok()?;
        let s = t.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(t.0 as _)));
        s
    }
}
/// Tous les droits pour moi, et pour qui est devant ce PC.
fn avec_droits<T>(f: impl FnOnce(Option<*const SECURITY_ATTRIBUTES>) -> T) -> T {
    let texte = large(&format!("D:{}(A;;GA;;;IU)", moi().map_or(String::new(), |m| format!("(A;;GA;;;{m})"))));
    unsafe {
        let mut d = PSECURITY_DESCRIPTOR::default();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(p(&texte), SDDL_REVISION_1, &mut d, None).is_err() {
            return f(None);
        }
        let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0, bInheritHandle: false.into() };
        let r = f(Some(&a));
        let _ = LocalFree(Some(HLOCAL(d.0)));
        r
    }
}

pub struct Verrou(HANDLE);
unsafe impl Send for Verrou {}
impl Drop for Verrou {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Pris tout de suite, si personne d'autre ne l'a. `None` : quelqu'un l'a, même si Windows interdit de le voir.
pub fn prendre(nom: &str) -> Option<Verrou> {
    let n = large(nom);
    let (h, deja) = avec_droits(|a| unsafe {
        let h = CreateMutexW(a, true, p(&n));
        (h, GetLastError() == ERROR_ALREADY_EXISTS)
    });
    let v = Verrou(h.ok()?);
    (!deja).then_some(v)
}
/// Existe-t-il ? Il est seulement regardé, pas pris.
pub fn pris(nom: &str) -> bool {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let n = large(nom);
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, p(&n)) } {
        Ok(h) => {
            drop(Verrou(h));
            true
        }
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}
/// Chacun son tour. `None` : l'autre ne l'a pas rendu à temps. Interdit (une ancienne version ouverte en administrateur) : on s'en passe.
pub fn tour<T>(nom: &str, attente: u32, f: impl FnOnce() -> T) -> Option<T> {
    let n = large(nom);
    let Ok(h) = avec_droits(|a| unsafe { CreateMutexW(a, false, p(&n)) }) else { return Some(f()) };
    struct Rendre(#[allow(dead_code)] Verrou);
    impl Drop for Rendre {
        fn drop(&mut self) {
            let _ = unsafe { ReleaseMutex(self.0 .0) };
        }
    }
    let v = Verrou(h);
    // Abandonné : celui qui l'avait s'est arrêté d'un coup, il est à nous.
    if ![WAIT_OBJECT_0, WAIT_ABANDONED].contains(&unsafe { WaitForSingleObject(v.0, attente) }) {
        return None;
    }
    let _rendre = Rendre(v);
    Some(f())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn chacun_son_tour() {
        let nom = format!("OptiMonor.Essai.{}", std::process::id());
        assert!(!pris(&nom));
        let v = prendre(&nom).unwrap();
        assert!(pris(&nom) && prendre(&nom).is_none());
        let n = nom.clone();
        assert!(std::thread::spawn(move || tour(&n, 50, || 1)).join().unwrap().is_none(), "un autre fil attend en vain");
        drop(v);
        assert_eq!(tour(&nom, 50, || 7), Some(7));
        assert!(!pris(&nom));
        assert!(moi().unwrap().starts_with("S-1-5-"));
    }
}
