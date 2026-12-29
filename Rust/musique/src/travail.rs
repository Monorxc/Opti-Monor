//! Ce qui prend du temps se fait à part, et prévient la fenêtre quand c'est prêt. Les ouvriers naissent à la demande et s'en vont après quelques secondes sans travail : rien ne tourne quand rien ne change.
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const M_NOUVELLE: u32 = WM_APP + 1;
type Tache = Box<dyn FnOnce() + Send>;

/// Pour parler à la fenêtre depuis n'importe où.
pub struct Messager<N> {
    vers: Sender<N>,
    fenetre: isize,
}
impl<N> Clone for Messager<N> {
    fn clone(&self) -> Self {
        Messager { vers: self.vers.clone(), fenetre: self.fenetre }
    }
}
impl<N> Messager<N> {
    pub fn nouveau(f: HWND) -> (Messager<N>, Receiver<N>) {
        let (vers, de) = channel();
        (Messager { vers, fenetre: f.0 as isize }, de)
    }
    pub fn dire(&self, n: N) {
        if self.vers.send(n).is_ok() && self.fenetre != 0 {
            let _ = unsafe { PostMessageW(Some(HWND(self.fenetre as _)), M_NOUVELLE, WPARAM(0), LPARAM(0)) };
        }
    }
}

#[derive(Default)]
struct Atelier {
    /// Vrai : elle ne sert que si la fenêtre se voit.
    taches: VecDeque<(bool, Tache)>,
    ouvriers: usize,
    libres: usize,
}
#[derive(Clone, Default)]
pub struct Ouvriers(Arc<(Mutex<Atelier>, Condvar)>);
const MAX: usize = 3;

impl Ouvriers {
    pub fn faire(&self, f: impl FnOnce() + Send + 'static) {
        self.ajouter(false, Box::new(f));
    }
    /// Pour ce qui ne fait que se voir, comme une pochette : `oublier` peut le jeter.
    pub fn faire_si_vu(&self, f: impl FnOnce() + Send + 'static) {
        self.ajouter(true, Box::new(f));
    }
    fn ajouter(&self, jetable: bool, f: Tache) {
        let mut a = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        a.taches.push_back((jetable, f));
        if a.libres >= a.taches.len() || a.ouvriers >= MAX {
            self.0 .1.notify_one();
            return;
        }
        a.ouvriers += 1;
        drop(a);
        let moi = self.0.clone();
        // Des modules de l'explorateur, pas toujours de Microsoft, lisent les étiquettes et les pochettes ici : il leur faut la place habituelle.
        let cree = std::thread::Builder::new().stack_size(1 << 20).spawn(move || {
            use windows::Win32::System::Com::*;
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (atelier, cloche) = &*moi;
            let mut a = atelier.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some((_, t)) = a.taches.pop_front() {
                    drop(a);
                    t();
                    a = atelier.lock().unwrap_or_else(|e| e.into_inner());
                    continue;
                }
                a.libres += 1;
                let (b, fin) = cloche.wait_timeout(a, Duration::from_secs(4)).unwrap_or_else(|e| e.into_inner());
                a = b;
                a.libres -= 1;
                if fin.timed_out() && a.taches.is_empty() {
                    a.ouvriers -= 1;
                    drop(a);
                    unsafe { CoUninitialize() };
                    return;
                }
            }
        });
        if cree.is_err() {
            self.0 .0.lock().unwrap_or_else(|e| e.into_inner()).ouvriers -= 1;
        }
    }
    /// La fenêtre est cachée : les pochettes pas encore commencées ne servent plus. Le reste se fait quand même.
    pub fn oublier(&self) {
        self.0 .0.lock().unwrap_or_else(|e| e.into_inner()).taches.retain(|t| !t.0);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn tout_est_fait() {
        let o = Ouvriers::default();
        let (vers, de) = channel();
        for i in 0..50 {
            let v = vers.clone();
            o.faire(move || v.send(i).unwrap());
        }
        let mut v: Vec<i32> = (0..50).map(|_| de.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        v.sort();
        assert_eq!(v, (0..50).collect::<Vec<_>>());
        assert!(o.0 .0.lock().unwrap().ouvriers <= MAX);
    }
    #[test]
    fn seules_les_pochettes_s_oublient() {
        let o = Ouvriers::default();
        let (vers, de) = channel();
        let (ouvrir, porte) = channel::<()>();
        let porte = Arc::new(Mutex::new(porte));
        for _ in 0..MAX {
            let p = porte.clone();
            o.faire(move || assert!(p.lock().unwrap().recv().is_err()));
        }
        for i in 0..10 {
            let v = vers.clone();
            if i % 2 == 0 { o.faire(move || v.send(i).unwrap()) } else { o.faire_si_vu(move || v.send(i).unwrap()) }
        }
        o.oublier();
        drop((ouvrir, vers));
        let mut v: Vec<i32> = de.iter().collect();
        v.sort();
        assert_eq!(v, [0, 2, 4, 6, 8]);
    }
}
