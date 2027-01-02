//! Ce qui réveille la barre. Elle ne regarde pas l'heure ni les fenêtres en boucle : Windows prévient quand quelque chose
//! change, et entre deux elle dort. Seule l'heure la réveille, une fois par minute.
use crate::{M_FICHIERS, T_FENETRES};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Le numéro par lequel le registre se distingue des dossiers suivis.
pub const REGISTRE: usize = usize::MAX;

/// La fenêtre qui reçoit les nouvelles.
static CHEF: AtomicIsize = AtomicIsize::new(0);
/// Une relecture des fenêtres est déjà prévue : dix nouvelles d'un coup n'en font qu'une.
static PREVU: AtomicBool = AtomicBool::new(false);

fn chef() -> Option<HWND> {
    let f = CHEF.load(Ordering::Relaxed);
    (f != 0).then_some(HWND(f as _))
}
/// Relire les fenêtres dans `ms` millisecondes, sauf si c'est déjà prévu.
pub fn bientot(ms: u32) {
    if let Some(f) = chef() {
        if !PREVU.swap(true, Ordering::Relaxed) {
            unsafe { SetTimer(Some(f), T_FENETRES, ms, None) };
        }
    }
}
/// La relecture prévue commence.
pub fn relu() {
    PREVU.store(false, Ordering::Relaxed);
}

unsafe extern "system" fn nouvelle(_: HWINEVENTHOOK, quoi: u32, f: HWND, objet: i32, enfant: i32, _: u32, _: u32) {
    // Le curseur et le texte qu'on tape bougent aussi : seules les fenêtres comptent.
    if objet != OBJID_WINDOW.0 || enfant != 0 || f.is_invalid() {
        return;
    }
    if quoi == EVENT_OBJECT_CREATE {
        crate::remplacer::naissance(f);
        return crate::magasin::remarquer(f);
    }
    if quoi == EVENT_SYSTEM_FOREGROUND {
        crate::remplacer::jeter_un_oeil();
    }
    match quoi {
        // Une fenêtre qu'on déplace en envoie des dizaines par seconde.
        EVENT_OBJECT_LOCATIONCHANGE if GetWindow(f, GW_OWNER).is_ok_and(|p| !p.is_invalid()) || GetAncestor(f, GA_ROOT) != f => {}
        EVENT_OBJECT_LOCATIONCHANGE => bientot(140),
        _ => bientot(40),
    }
}

/// Les évènements suivis. Tout s'arrête quand on les lâche.
pub struct Crochets {
    fixes: Vec<HWINEVENTHOOK>,
    /// Les déplacements, pour la fenêtre de devant seulement : elle est la seule qu'on bouge.
    devant: Option<(u32, HWINEVENTHOOK)>,
}
impl Crochets {
    pub fn poser(chef: HWND) -> Crochets {
        CHEF.store(chef.0 as isize, Ordering::Relaxed);
        let un = |a: u32, b: u32| unsafe { SetWinEventHook(a, b, None, Some(nouvelle), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
        let fixes = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED), (EVENT_OBJECT_CREATE, EVENT_OBJECT_CREATE)].map(|(a, b)| un(a, b)).into_iter().filter(|h| !h.is_invalid()).collect();
        Crochets { fixes, devant: None }
    }
    /// Une autre fenêtre est passée devant : c'est elle qu'on suit.
    pub fn suivre(&mut self, f: HWND) {
        let mut pid = 0;
        let fil = unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
        if self.devant.as_ref().map(|d| d.0) == Some(fil) || pid == std::process::id() {
            return;
        }
        if let Some((_, h)) = self.devant.take() {
            let _ = unsafe { UnhookWinEvent(h) };
        }
        if fil != 0 {
            let h = unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(nouvelle), pid, fil, WINEVENT_OUTOFCONTEXT) };
            self.devant = (!h.is_invalid()).then_some((fil, h));
        }
    }
}
impl Drop for Crochets {
    fn drop(&mut self) {
        for h in self.fixes.drain(..).chain(self.devant.take().map(|d| d.1)) {
            let _ = unsafe { UnhookWinEvent(h) };
        }
        CHEF.store(0, Ordering::Relaxed);
    }
}

/// Attend quelque chose sans fil à soi : Windows appelle quand c'est arrivé.
pub struct Attente {
    attente: HANDLE,
    suite: *mut (HWND, u32, usize),
}
unsafe extern "system" fn arrive(suite: *mut core::ffi::c_void, _: bool) {
    let (f, m, n) = *(suite as *const (HWND, u32, usize));
    let _ = PostMessageW(Some(f), m, WPARAM(n), LPARAM(0));
}
impl Attente {
    /// Envoie ce message une seule fois, quand `quoi` est signalé.
    pub fn nouvelle(quoi: HANDLE, f: HWND, message: u32, n: usize) -> Option<Attente> {
        let suite = Box::into_raw(Box::new((f, message, n)));
        let mut attente = HANDLE::default();
        let ok = unsafe { RegisterWaitForSingleObject(&mut attente, quoi, Some(arrive), Some(suite as _), INFINITE, WT_EXECUTEONLYONCE | WT_EXECUTEINWAITTHREAD) };
        if ok.is_err() {
            drop(unsafe { Box::from_raw(suite) });
            return None;
        }
        Some(Attente { attente, suite })
    }
}
impl Drop for Attente {
    fn drop(&mut self) {
        unsafe {
            // Attend que l'appel en cours soit fini avant de rendre ce qu'il lit.
            let _ = UnregisterWaitEx(self.attente, Some(INVALID_HANDLE_VALUE));
            drop(Box::from_raw(self.suite));
        }
    }
}

/// Les dossiers où Opti Monor et TrayCompact écrivent.
pub struct Dossiers {
    f: HWND,
    v: Vec<(HANDLE, Option<Attente>)>,
    chemins: Vec<PathBuf>,
}
impl Dossiers {
    pub fn suivre(f: HWND, chemins: &[PathBuf]) -> Dossiers {
        let suivi = |c: &PathBuf| unsafe { FindFirstChangeNotificationW(&HSTRING::from(c.as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) }.ok().map(|h| ((h, None), c.clone()));
        let (v, chemins) = chemins.iter().filter(|c| c.is_dir()).filter_map(suivi).unzip();
        let mut d = Dossiers { f, v, chemins };
        for n in 0..d.v.len() {
            d.v[n].1 = Attente::nouvelle(d.v[n].0, f, M_FICHIERS, n);
        }
        d
    }
    /// Ce numéro est-il celui du dossier qui finit ainsi ?
    pub fn est(&self, n: usize, fin: &str) -> bool {
        self.chemins.get(n).is_some_and(|c| c.ends_with(fin))
    }
    /// Après une nouvelle : attendre la suivante.
    pub fn encore(&mut self, n: usize) {
        if let Some(d) = self.v.get_mut(n) {
            d.1 = None;
            if unsafe { FindNextChangeNotification(d.0) }.is_ok() {
                d.1 = Attente::nouvelle(d.0, self.f, M_FICHIERS, n);
            }
        }
    }
}
impl Drop for Dossiers {
    fn drop(&mut self) {
        for (h, a) in self.v.drain(..) {
            drop(a);
            let _ = unsafe { FindCloseChangeNotification(h) };
        }
    }
}
