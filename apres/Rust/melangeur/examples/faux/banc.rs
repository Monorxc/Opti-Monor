//! Le banc d'essai de la souris, le même pour toutes les versions : il s'accroche à la fenêtre et chronomètre ses messages.
#![allow(dead_code)]
use super::faux;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static AVANT: AtomicIsize = AtomicIsize::new(0);
static EN_ROUTE: AtomicBool = AtomicBool::new(false);
static PARTI: AtomicU64 = AtomicU64::new(0);
static X: AtomicI32 = AtomicI32::new(0);
static MESURES: Mutex<Mesures> = Mutex::new(Mesures { traitement: vec![], retard: vec![], attente: vec![], images: vec![] });
struct Mesures {
    /// Durée passée dans la fenêtre pour chaque mouvement.
    traitement: Vec<u64>,
    /// De la souris qui bouge à l'image à jour dans la fenêtre.
    retard: Vec<u64>,
    attente: Vec<u64>,
    images: Vec<u64>,
}
fn us() -> u64 {
    static T: OnceLock<Instant> = OnceLock::new();
    T.get_or_init(Instant::now).elapsed().as_micros() as u64
}
unsafe extern "system" fn espion(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let suite = || {
        let p: WNDPROC = unsafe { std::mem::transmute(AVANT.load(SeqCst)) };
        unsafe { CallWindowProcW(p, f, m, w, l) }
    };
    match m {
        WM_MOUSEMOVE if w.0 == 1 => {
            // Comme Windows : la position est lue quand le mouvement est pris, pas quand il est parti.
            EN_ROUTE.store(false, SeqCst);
            let l = LPARAM((l.0 & !0xFFFF) | (X.load(SeqCst) as isize & 0xFFFF));
            MESURES.lock().unwrap().attente.push(PARTI.load(SeqCst));
            let t = us();
            let p: WNDPROC = std::mem::transmute(AVANT.load(SeqCst));
            let r = CallWindowProcW(p, f, m, w, l);
            MESURES.lock().unwrap().traitement.push(us() - t);
            r
        }
        WM_PAINT => {
            let r = suite();
            let t = us();
            let mut m = MESURES.lock().unwrap();
            let a = std::mem::take(&mut m.attente);
            m.retard.extend(a.iter().map(|p| t - p));
            m.images.push(t);
            r
        }
        _ => suite(),
    }
}
fn dire(quoi: &str, v: &mut [u64]) {
    v.sort_unstable();
    let g = |q: f64| v.get(((v.len() as f64 * q) as usize).min(v.len().saturating_sub(1))).map_or(f64::NAN, |x| *x as f64 / 1000.0);
    println!("    {quoi:<34} médiane {:>7.2} ms   99 % {:>7.2} ms   pire {:>7.2} ms", g(0.5), g(0.99), g(1.0));
}

/// La mémoire et le temps de calcul de ce processus, faux appareils compris : bon pour comparer deux versions, pas pour les annoncer.
pub fn memoire(quoi: &str) {
    use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, m.cb) };
    println!("{quoi} : {:.1} Mo au Gestionnaire des tâches, {:.1} Mo réservés", m.PrivateWorkingSetSize as f64 / 1048576.0, m.PrivateUsage as f64 / 1048576.0);
}

/// Glisse le bouton de la ligne à la hauteur `y`, de `x0` à `x1`, pendant trois secondes, `hz` fois par seconde.
pub fn glisser(titre: &str, f: HWND, y: i32, x0: i32, x1: i32, hz: u64, lu: impl Fn() -> f32) {
    unsafe {
        if AVANT.load(SeqCst) == 0 {
            AVANT.store(GetWindowLongPtrW(f, GWLP_WNDPROC), SeqCst);
            #[allow(clippy::fn_to_numeric_cast)]
            SetWindowLongPtrW(f, GWLP_WNDPROC, espion as *const () as isize);
        }
        let l = |x: i32| LPARAM(((y as isize) << 16) | x as isize);
        let poster = |m, w, x| PostMessageW(Some(f), m, WPARAM(w), l(x)).unwrap();
        poster(WM_LBUTTONDOWN, 1, x0);
        std::thread::sleep(std::time::Duration::from_millis(200));
        *MESURES.lock().unwrap() = Mesures { traitement: vec![], retard: vec![], attente: vec![], images: vec![] };
        let (appels, reglages) = (faux::APPELS.load(SeqCst), faux::REGLAGES.load(SeqCst));
        let (debut, pas) = (us(), 1_000_000 / hz);
        let (mut n, mut x) = (0u64, x0);
        while us() - debut < 3_000_000 {
            while us() - debut < n * pas {
                std::hint::spin_loop();
            }
            n += 1;
            let k = 0.5 - 0.5 * ((us() - debut) as f32 / 1e6 * std::f32::consts::TAU * 0.7).cos();
            x = x0 + ((x1 - x0) as f32 * k) as i32;
            X.store(x, SeqCst);
            // Windows ne garde qu'un seul mouvement en attente : le suivant part quand le précédent est pris.
            if !EN_ROUTE.swap(true, SeqCst) {
                PARTI.store(us(), SeqCst);
                poster(WM_MOUSEMOVE, 1, x);
            }
        }
        let duree = (us() - debut) as f64 / 1e6;
        let (appels, reglages) = (faux::APPELS.load(SeqCst) - appels, faux::REGLAGES.load(SeqCst) - reglages);
        let mut m = std::mem::replace(&mut *MESURES.lock().unwrap(), Mesures { traitement: vec![], retard: vec![], attente: vec![], images: vec![] });
        std::thread::sleep(std::time::Duration::from_millis(400));
        poster(WM_LBUTTONUP, 0, x);
        std::thread::sleep(std::time::Duration::from_millis(500));
        println!("  {titre}, souris à {hz} Hz");
        // Ceux qui n'ont jamais été dessinés avant l'arrêt de la souris comptent aussi.
        let fin = us() - 900_000;
        let jamais = m.attente.len();
        m.retard.extend(m.attente.iter().map(|p| fin.saturating_sub(*p)));
        let mut trous: Vec<u64> = std::iter::once(debut).chain(m.images.iter().copied()).chain([debut + (duree * 1e6) as u64]).collect::<Vec<_>>().windows(2).map(|w| w[1].saturating_sub(w[0])).collect();
        trous.sort_unstable();
        dire("dans la fenêtre, par mouvement", &mut m.traitement);
        dire("de la souris à l'image", &mut m.retard);
        println!("    {:.0} mouvements et {:.0} images par seconde, plus long arrêt sur image {:.0} ms, {jamais} jamais dessinés avant l'arrêt", m.traitement.len() as f64 / duree, m.images.len() as f64 / duree, *trous.last().unwrap() as f64 / 1000.0);
        let attendu = ((x - 62) as f32 / 244.0).clamp(0.0, 1.0);
        println!("    {:.0} réglages et {:.0} appels au son par seconde ; dernière valeur {:.3}, attendue {attendu:.3} : {}", reglages as f64 / duree, appels as f64 / duree, lu(), if (lu() - attendu).abs() < 0.006 { "OK" } else { "ÉCHEC" });
    }
}
