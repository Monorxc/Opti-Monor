//! D'Opti Monor relancé avec les droits à celui qui l'a demandé : un canal nommé, au lieu d'un fichier. La liste de tous les fichiers d'un PC ne se pose nulle part sur le disque.
//! Seuls le compte qui a demandé et Windows lui-même peuvent s'y brancher, et rien n'y entre depuis un autre PC. Le nom est tiré au hasard à chaque fois.
//! Le canal dit aussi si l'autre est toujours là : dès qu'il est parti, écrire échoue, et la lecture du disque s'arrête.
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{Owned, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoCreateGuid;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

const DEBUT: &str = "\\\\.\\pipe\\OptiMonor-";
/// Celui qui a demandé ne lit plus depuis ce temps : il est figé, on s'arrête.
const PATIENCE: u64 = 20_000;

/// Celui qui écrit n'a rien envoyé depuis ce temps : il est figé. Entre deux envois, il peut avoir des millions de noms à ranger.
const SILENCE: Duration = Duration::from_secs(60);

/// Lance une lecture ou une écriture, et attend sa fin. `encore` est demandé plusieurs fois par seconde : au premier non, tout s'arrête là.
fn faire(h: HANDLE, fini: HANDLE, encore: &dyn Fn(Duration) -> Result<()>, f: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>) -> Result<usize> {
    let mut o = OVERLAPPED { hEvent: fini, ..Default::default() };
    let (debut, mut n) = (Instant::now(), 0);
    unsafe {
        match f(&mut o) {
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => return Ok(0),
            Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return Err(e.into()),
            _ => {}
        }
        while WaitForSingleObject(fini, 40) != WAIT_OBJECT_0 {
            if let Err(e) = encore(debut.elapsed()) {
                let _ = CancelIoEx(h, Some(&o));
                // Windows ne doit plus se servir de `o`, ni de la mémoire qu'on lui a prêtée.
                let _ = GetOverlappedResult(h, &o, &mut n, true);
                return Err(e);
            }
        }
        GetOverlappedResult(h, &o, &mut n, false)?;
    }
    Ok(n as usize)
}
fn moins_de(ms: u64) -> impl Fn(Duration) -> Result<()> {
    move |t| if t.as_millis() as u64 > ms { Err(ErrorKind::TimedOut.into()) } else { Ok(()) }
}
fn signal() -> Result<Owned<HANDLE>> {
    Ok(unsafe { Owned::new(CreateEventW(None, true, false, None)?) })
}

/// Le bout qui écrit.
pub struct Sortie {
    h: Owned<HANDLE>,
    fini: Owned<HANDLE>,
    pub nom: String,
}
// Une seule écriture à la fois : `write` demande `&mut self`.
unsafe impl Send for Sortie {}
impl Sortie {
    /// `sid` : le compte qui a demandé. Une personne, jamais un groupe.
    pub fn ouvrir(sid: &str) -> Result<Sortie> {
        if !crate::admin::personne(sid) {
            return Err(ErrorKind::InvalidInput.into());
        }
        unsafe {
            let nom = format!("{DEBUT}{:032x}", CoCreateGuid()?.to_u128());
            // Lire pour lui, tout pour Windows, et rien pour personne d'autre. Ni lu ni écrit par un programme bridé, comme une page d'un navigateur.
            let regles = HSTRING::from(format!("D:P(A;;GR;;;{sid})(A;;GA;;;SY)S:(ML;;NWNR;;;ME)"));
            let mut d = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&regles, SDDL_REVISION_1, &mut d, None)?;
            let d = Owned::new(HLOCAL(d.0));
            let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0, bInheritHandle: false.into() };
            let h = CreateNamedPipeW(&HSTRING::from(nom.as_str()), PIPE_ACCESS_OUTBOUND | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 1 << 18, 0, 0, Some(&a));
            if h.is_invalid() {
                return Err(Error::last_os_error());
            }
            Ok(Sortie { h: Owned::new(h), fini: signal()?, nom })
        }
    }
    /// Le programme `client`, et lui seul, s'est-il branché ? Un autre du même compte a pu passer devant : rien ne lui est envoyé.
    pub fn attendre(&self, ms: u64, client: u32) -> bool {
        let mut n = 0;
        faire(*self.h, *self.fini, &moins_de(ms), |o| unsafe { ConnectNamedPipe(*self.h, Some(o)) }).is_ok() && unsafe { GetNamedPipeClientProcessId(*self.h, &mut n).is_ok() } && n == client && n != 0
    }
}
impl Write for Sortie {
    fn write(&mut self, v: &[u8]) -> Result<usize> {
        let v = &v[..v.len().min(1 << 20)];
        if v.is_empty() {
            return Ok(0);
        }
        faire(*self.h, *self.fini, &moins_de(PATIENCE), |o| unsafe { WriteFile(*self.h, Some(v), None, Some(o)) })
    }
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
/// Le bout qui lit. `arret` : il se referme tout de suite, même s'il attendait, et l'autre s'arrête aussi.
pub struct Entree<'a> {
    h: Owned<HANDLE>,
    fini: Owned<HANDLE>,
    arret: &'a AtomicBool,
    silence: Duration,
}
impl<'a> Entree<'a> {
    /// `serveur` : le programme qui doit être de l'autre côté. Un autre aurait pu dire son propre canal à sa place.
    pub fn ouvrir(nom: &str, serveur: u32, arret: &'a AtomicBool) -> Result<Entree<'a>> {
        if !nom.strip_prefix(DEBUT).is_some_and(|n| n.bytes().all(|c| c.is_ascii_hexdigit())) {
            return Err(ErrorKind::InvalidInput.into());
        }
        unsafe {
            // `IDENTIFICATION` : l'autre peut savoir qui est là, pas agir à sa place.
            let h = Owned::new(CreateFileW(&HSTRING::from(nom), GENERIC_READ.0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None)?);
            let mut n = 0;
            GetNamedPipeServerProcessId(*h, &mut n)?;
            if n == 0 || n != serveur {
                return Err(ErrorKind::PermissionDenied.into());
            }
            Ok(Entree { h, fini: signal()?, arret, silence: SILENCE })
        }
    }
}
impl Read for Entree<'_> {
    fn read(&mut self, v: &mut [u8]) -> Result<usize> {
        let encore = |t| {
            if self.arret.load(Ordering::Relaxed) {
                return Err(ErrorKind::ConnectionAborted.into());
            }
            if t > self.silence { Err(ErrorKind::TimedOut.into()) } else { Ok(()) }
        };
        encore(Duration::ZERO)?;
        let n = v.len().min(1 << 20);
        match faire(*self.h, *self.fini, &encore, |o| unsafe { ReadFile(*self.h, Some(&mut v[..n]), None, Some(o)) }) {
            // L'autre a tout écrit, et s'est refermé.
            Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE.to_hresult().0) || e.raw_os_error() == Some(ERROR_BROKEN_PIPE.0 as i32) => Ok(0),
            r => r,
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn moi() -> u32 {
        std::process::id()
    }
    fn ici() -> Sortie {
        Sortie::ouvrir(&crate::pc::sid()).unwrap()
    }
    #[test]
    fn passe_d_un_bout_a_l_autre() {
        let mut s = ici();
        let (nom, va) = (s.nom.clone(), AtomicBool::new(false));
        let envoi: Vec<u8> = (0..3_000_000u32).map(|n| n as u8).collect();
        std::thread::scope(|t| {
            let l = t.spawn(|| {
                let mut e = Entree::ouvrir(&nom, moi(), &va).unwrap();
                // Un deuxième ne se branche pas.
                assert!(Entree::ouvrir(&nom, moi(), &va).is_err());
                let mut v = vec![0; envoi.len() - 1000];
                e.read_exact(&mut v).unwrap();
                // L'autre a fini et s'est refermé : ce qu'il a écrit arrive quand même.
                std::thread::sleep(Duration::from_millis(200));
                e.read_to_end(&mut v).unwrap();
                v
            });
            assert!(s.attendre(5000, moi()));
            s.write_all(&envoi).unwrap();
            drop(s);
            assert!(l.join().unwrap() == envoi);
        });
        assert!(Entree::ouvrir(&nom, moi(), &va).is_err(), "rien ne reste");
    }
    #[test]
    fn l_autre_est_parti() {
        let mut s = ici();
        let (nom, va) = (s.nom.clone(), AtomicBool::new(false));
        std::thread::scope(|t| {
            t.spawn(|| {
                let mut e = Entree::ouvrir(&nom, moi(), &va).unwrap();
                e.read_exact(&mut [0; 100]).unwrap();
                va.store(true, Ordering::Relaxed);
                assert!(e.read_exact(&mut [0; 100]).is_err());
            });
            assert!(s.attendre(5000, moi()));
            let t = Instant::now();
            while s.write_all(&[7; 1000]).is_ok() {
                assert!(t.elapsed() < Duration::from_secs(5), "il aurait dû le voir");
            }
        });
        // Et si personne ne vient, on ne l'attend pas toujours.
        let t = Instant::now();
        assert!(!ici().attendre(80, moi()) && t.elapsed() < Duration::from_secs(3));
    }
    /// Un autre programme est au bout : rien n'est envoyé, et rien n'est lu.
    #[test]
    fn pas_le_bon_programme() {
        let va = AtomicBool::new(false);
        let s = ici();
        assert_eq!(Entree::ouvrir(&s.nom, moi() + 1, &va).err().unwrap().kind(), ErrorKind::PermissionDenied);
        assert!(Entree::ouvrir(&s.nom, 0, &va).is_err());
        let s = ici();
        std::thread::scope(|t| {
            t.spawn(|| assert_eq!(Entree::ouvrir(&s.nom, moi(), &va).unwrap().read(&mut [0; 9]).ok(), None));
            assert!(!s.attendre(5000, moi() + 1));
            va.store(true, Ordering::Relaxed);
        });
    }
    /// Celui qui écrit ne dit plus rien : « Arrêter » n'attend pas, et sans lui, l'attente finit toute seule.
    #[test]
    fn silence() {
        let va = AtomicBool::new(false);
        let essai = |silence: Duration, arreter: bool| {
            va.store(false, Ordering::Relaxed);
            let s = ici();
            std::thread::scope(|t| {
                let l = t.spawn(|| {
                    let mut e = Entree { silence, ..Entree::ouvrir(&s.nom, moi(), &va).unwrap() };
                    let t = Instant::now();
                    (e.read(&mut [0; 9]).err().unwrap().kind(), t.elapsed())
                });
                assert!(s.attendre(5000, moi()));
                std::thread::sleep(Duration::from_millis(100));
                va.store(arreter, Ordering::Relaxed);
                l.join().unwrap()
            })
        };
        let (quoi, temps) = essai(SILENCE, true);
        assert!(quoi == ErrorKind::ConnectionAborted && temps < Duration::from_secs(2), "{quoi:?} {temps:?}");
        let (quoi, temps) = essai(Duration::from_millis(250), false);
        assert!(quoi == ErrorKind::TimedOut && temps < Duration::from_secs(3), "{quoi:?} {temps:?}");
    }
    /// Qui peut s'y brancher : le compte qui a demandé, Windows, et personne d'autre.
    #[test]
    fn reserve() {
        use windows::Win32::Security::Authorization::{ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SE_KERNEL_OBJECT};
        use windows::Win32::Security::{DACL_SECURITY_INFORMATION, LABEL_SECURITY_INFORMATION};
        let s = ici();
        let texte = unsafe {
            let mut d = PSECURITY_DESCRIPTOR::default();
            GetSecurityInfo(*s.h, SE_KERNEL_OBJECT, DACL_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION, None, None, None, None, Some(&mut d)).ok().unwrap();
            let _d = Owned::new(HLOCAL(d.0));
            let mut p = windows::core::PWSTR::null();
            ConvertSecurityDescriptorToStringSecurityDescriptorW(d, SDDL_REVISION_1, DACL_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION, &mut p, None).unwrap();
            let _p = Owned::new(HLOCAL(p.0.cast()));
            p.to_string().unwrap()
        };
        let sid = crate::pc::sid();
        assert!(texte.starts_with("D:P") && texte.matches("(A;").count() == 2 && texte.contains(&format!(";;;{sid})")) && texte.contains(";;;SY)") && texte.contains("(ML;;NWNR;;;ME)"), "{}", texte.replace(&sid, "le compte"));
        for faux in ["", "WD", "S-1-1-0)(A;;GA;;;WD", "S-1-5-21-1 ", "S-1-1-0", "S-1-5-11", "S-1-5-32-544", "S-1-5-32-545"] {
            assert!(Sortie::ouvrir(faux).is_err());
        }
        let va = AtomicBool::new(false);
        for faux in ["C:\\Windows\\win.ini", "\\\\.\\pipe\\autre", "\\\\.\\pipe\\OptiMonor-..\\x", "\\\\serveur\\pipe\\OptiMonor-00"] {
            assert!(Entree::ouvrir(faux, moi(), &va).is_err());
        }
    }
}
