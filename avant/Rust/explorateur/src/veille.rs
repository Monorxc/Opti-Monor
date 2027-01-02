//! Prévient quand le contenu du dossier montré change. Un fil endormi par dossier montré : Windows ne le réveille que s'il se passe quelque chose.
use crate::liste;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Signal(HANDLE);
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}
impl Drop for Signal {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// S'arrête quand elle est lâchée : une clé USB peut alors être retirée.
pub struct Veille(Arc<Signal>);
impl Veille {
    /// `dire(true)` : quelque chose a changé. `dire(false)` : ce dossier n'est plus surveillé (disparu, débranché). Rien n'est ouvert ici : un disque lent ne retient que le fil.
    pub fn nouvelle(p: &Path, fenetre: isize, dire: impl Fn(bool) + Send + 'static) -> Option<Veille> {
        Self::une_de(vec![p.into()], fenetre, true, dire)
    }
    /// Le premier de ces dossiers qui existe. S'il n'y en a aucun, personne n'est prévenu : ce disque n'a pas de Corbeille.
    pub fn le_premier(v: Vec<PathBuf>, fenetre: isize, dire: impl Fn(bool) + Send + 'static) -> Option<Veille> {
        Self::une_de(v, fenetre, false, dire)
    }
    fn une_de(v: Vec<PathBuf>, fenetre: isize, attendu: bool, dire: impl Fn(bool) + Send + 'static) -> Option<Veille> {
        let fin = Arc::new(Signal(unsafe { CreateEventW(None, true, false, None) }.ok()?));
        let f = fin.clone();
        std::thread::Builder::new().stack_size(64 << 10).spawn(move || {
            crate::disques::sans_fenetre();
            loop {
                let Some((n, h)) = v.iter().enumerate().find_map(|(n, p)| Some((n, liste::ouvrir(p, true).ok()?))) else {
                    if attendu {
                        dire(false);
                    }
                    return;
                };
                // Pas encore le premier : dès qu'il est créé, c'est lui qu'il faut suivre.
                match surveiller(h, fenetre, &f, &dire, &|| n > 0 && liste::ouvrir(&v[0], true).is_ok()) {
                    Ok(true) => dire(true),
                    Ok(false) => return,
                    Err(_) => return dire(false),
                }
            }
        }).ok()?;
        Some(Veille(fin))
    }
    /// Lâche le dossier, et attend que ce soit fait : le disque va être retiré.
    pub fn lacher(self) {
        let _ = unsafe { SetEvent(self.0 .0) };
        for _ in 0..50 {
            if Arc::strong_count(&self.0) == 1 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
impl Drop for Veille {
    fn drop(&mut self) {
        let _ = unsafe { SetEvent(self.0 .0) };
    }
}
/// « Retirer le disque en toute sécurité » : Windows le demande d'abord à la fenêtre, qui lâche le dossier au lieu d'empêcher le retrait.
struct Retrait(HDEVNOTIFY);
impl Retrait {
    fn prevenir(h: HANDLE, fenetre: isize) -> Option<Retrait> {
        let d = DEV_BROADCAST_HANDLE { dbch_size: size_of::<DEV_BROADCAST_HANDLE>() as u32, dbch_devicetype: DBT_DEVTYP_HANDLE.0, dbch_handle: h, ..Default::default() };
        (fenetre != 0).then(|| unsafe { RegisterDeviceNotificationW(HANDLE(fenetre as _), &d as *const _ as _, DEVICE_NOTIFY_WINDOW_HANDLE) }.ok().map(Retrait)).flatten()
    }
}
impl Drop for Retrait {
    fn drop(&mut self) {
        let _ = unsafe { UnregisterDeviceNotification(self.0) };
    }
}
/// Vrai : il vaut mieux surveiller un autre dossier, qui vient d'arriver.
fn surveiller(h: Owned<HANDLE>, fenetre: isize, fin: &Signal, dire: &dyn Fn(bool), changer: &dyn Fn() -> bool) -> Result<bool> {
    let _retrait = Retrait::prevenir(*h, fenetre);
    let quoi = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_ATTRIBUTES | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
    // Seul compte le fait que ça change : le dossier est relu ensuite. Peu de place suffit, et un débordement dit la même chose.
    let mut o = [0u32; 256];
    unsafe {
        let venu = Owned::new(CreateEventW(None, true, false, None)?);
        loop {
            let mut l = OVERLAPPED { hEvent: *venu, ..Default::default() };
            ResetEvent(*venu)?;
            ReadDirectoryChangesW(*h, o.as_mut_ptr().cast(), size_of_val(&o) as u32, false, quoi, None, Some(&mut l), None)?;
            let r = WaitForMultipleObjects(&[fin.0, *venu], false, INFINITE);
            let mut n = 0;
            if r == WAIT_OBJECT_0 {
                let _ = CancelIoEx(*h, Some(&l));
                // Windows écrit encore dans `o` et `l` tant que ce n'est pas fini.
                let _ = GetOverlappedResult(*h, &l, &mut n, true);
                return Ok(false);
            }
            GetOverlappedResult(*h, &l, &mut n, true)?;
            if changer() {
                return Ok(true);
            }
            dire(true);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::liste::essais::Bac;
    use std::sync::mpsc::channel;
    use std::time::Duration;
    #[test]
    fn previent_et_lache() {
        let b = Bac::new("veille");
        let (v, r) = channel();
        let w = Veille::nouvelle(&b.0, 0, move |x| { let _ = v.send(x); }).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        b.fichier("neuf.txt", b"x");
        assert_eq!(r.recv_timeout(Duration::from_secs(5)), Ok(true));
        std::fs::remove_file(b.0.join("neuf.txt")).unwrap();
        assert_eq!(r.recv_timeout(Duration::from_secs(5)), Ok(true));
        w.lacher();
        // Le fil est parti, et le dossier est libre : plus personne ne peut parler.
        let fin = std::time::Instant::now() + Duration::from_secs(5);
        while r.recv_timeout(Duration::from_millis(500)) != Err(std::sync::mpsc::RecvTimeoutError::Disconnected) {
            assert!(std::time::Instant::now() < fin);
        }
        // Le dossier voulu n'existe pas encore : celui d'au-dessus prévient, puis lui dès qu'il est là.
        let (v, r) = channel();
        let w = Veille::le_premier(vec![b.0.join("moi"), b.0.clone()], 0, move |x| { let _ = v.send(x); }).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        std::fs::create_dir(b.0.join("moi")).unwrap();
        assert_eq!(r.recv_timeout(Duration::from_secs(5)), Ok(true));
        std::thread::sleep(Duration::from_millis(200));
        while r.try_recv().is_ok() {}
        b.fichier("moi/x.txt", b"x");
        assert_eq!(r.recv_timeout(Duration::from_secs(5)), Ok(true));
        w.lacher();
        let (v, r) = channel();
        let _w = Veille::le_premier(vec![b.0.join("rien")], 0, move |x| { let _ = v.send(x); }).unwrap();
        assert!(r.recv_timeout(Duration::from_secs(1)).is_err(), "pas de Corbeille : rien à dire");
        let (v, r) = channel();
        let _w = Veille::nouvelle(&b.0.join("absent"), 0, move |x| { let _ = v.send(x); }).unwrap();
        assert_eq!(r.recv_timeout(Duration::from_secs(5)), Ok(false));
    }
}
