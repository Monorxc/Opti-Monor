//! Processeur, carte graphique, mémoire et fréquence des écrans, lus à part toutes les deux secondes.
//! En pause pendant un jeu en plein écran : la barre ne doit alors rien coûter.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const GARDE: usize = 60;

#[derive(Clone, Default, Debug)]
pub struct Mesures {
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub ram: f32,
    /// Utilisée et totale, en Go.
    pub ram_go: (f32, f32),
    /// Nom et fréquence, de gauche à droite sur le bureau.
    pub ecrans: Vec<(String, u32)>,
    pub suite_cpu: Vec<f32>,
    pub suite_gpu: Vec<f32>,
    pub suite_ram: Vec<f32>,
    /// La carte graphique, en degrés. Rien si Windows ne la connaît pas.
    pub chaleur: Option<f32>,
}

/// À quelle allure lire.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Rythme {
    /// Personne ne regarde : le fil dort jusqu'à nouvel ordre.
    Rien,
    /// Un jeu tourne sur un autre écran.
    Lent,
    #[default]
    Normal,
}
#[derive(Default)]
pub struct Suivi {
    pub mesures: Mutex<Mesures>,
    rythme: Mutex<Rythme>,
    change: Condvar,
    /// Une courbe ou le détail est à l'écran : chaque lecture compte, même si les nombres arrondis sont les mêmes.
    pub detail: AtomicBool,
    /// Une température est montrée : la lire aussi.
    pub chaud: AtomicBool,
}
impl Suivi {
    pub fn regler(&self, r: Rythme) {
        let mut la = self.rythme.lock().unwrap_or_else(|e| e.into_inner());
        if *la != r {
            *la = r;
            self.change.notify_all();
        }
    }
    #[cfg(feature = "scenario")]
    pub fn rythme(&self) -> Rythme {
        *self.rythme.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Dort le temps qu'il faut. Vrai si la pause a été longue : la mesure d'avant ne vaut plus rien.
    fn dormir(&self, premier: bool) -> bool {
        let mut r = self.rythme.lock().unwrap_or_else(|e| e.into_inner());
        let mut longue = false;
        while *r == Rythme::Rien {
            longue = true;
            r = self.change.wait(r).unwrap_or_else(|e| e.into_inner());
        }
        let ms = if premier || longue { 300 } else if *r == Rythme::Lent { 6000 } else { 2000 };
        drop(self.change.wait_timeout(r, Duration::from_millis(ms)));
        longue
    }
}

fn retenir(v: &mut Vec<f32>, x: f32) {
    if v.len() == GARDE {
        v.remove(0);
    }
    v.push(x);
}

pub fn suivre(prevenir: isize, message: u32) -> Arc<Suivi> {
    let s = Arc::new(Suivi::default());
    let suivi = s.clone();
    let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
        let gpu = Gpu::ouvrir();
        let mut avant = temps();
        let mut dit = None;
        let mut carte = None;
        for tour in 0u64.. {
            if suivi.dormir(tour == 0) {
                avant = temps();
                gpu.as_ref().and_then(Gpu::lire);
                std::thread::sleep(Duration::from_millis(300));
            }
            let la = temps();
            let cpu = occupation(avant, la);
            avant = la;
            let gpu = gpu.as_ref().and_then(Gpu::lire);
            let (ram, ram_go) = memoire();
            let chaleur = suivi.chaud.load(Ordering::Relaxed).then(|| chaleur(&mut carte)).flatten();
            let ecrans = (tour % 5 == 0).then(ecrans);
            let rond = |x: f32| (x * 100.0).round() as i32;
            let mut a_dire = (rond(cpu), gpu.map(rond), rond(ram), 0, chaleur.map(|c| c.round() as i32));
            {
                let mut m = suivi.mesures.lock().unwrap_or_else(|e| e.into_inner());
                (m.cpu, m.gpu, m.ram, m.ram_go, m.chaleur) = (cpu, gpu, ram, ram_go, chaleur);
                if let Some(e) = ecrans {
                    m.ecrans = e;
                }
                retenir(&mut m.suite_cpu, cpu);
                retenir(&mut m.suite_ram, ram);
                retenir(&mut m.suite_gpu, gpu.unwrap_or(0.0));
                a_dire.3 = m.ecrans.first().map_or(0, |e| e.1);
            }
            // Les mêmes nombres à l'écran : inutile de réveiller la barre.
            if dit == Some(a_dire) && !suivi.detail.load(Ordering::Relaxed) {
                continue;
            }
            dit = Some(a_dire);
            if unsafe { PostMessageW(Some(HWND(prevenir as _)), message, WPARAM(0), LPARAM(0)) }.is_err() {
                return; // la barre est fermée
            }
        }
    });
    s
}

/// La température de la carte graphique qui porte les écrans, celle du Gestionnaire des tâches : ni pilote à nous, ni droits
/// d'administrateur. Les autres cartes ne sont pas interrogées : cela les réveillerait. Zéro : la carte ne la dit pas.
fn chaleur(carte: &mut Option<Carte>) -> Option<f32> {
    if carte.is_none() {
        *carte = Carte::trouver();
    }
    let lu = carte.as_ref()?.lire();
    if lu.is_none() {
        // Un pilote mis à jour : on la cherchera de nouveau.
        *carte = None;
    }
    lu
}
struct Carte(u32);
impl Carte {
    fn trouver() -> Option<Carte> {
        let mut v = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: v.len() as u32, pAdapters: v.as_mut_ptr() };
        if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_err() {
            return None;
        }
        // Chacune nous a été ouverte : celles qu'on ne garde pas se referment ici.
        let toutes: Vec<(Carte, u32)> = v[..e.NumAdapters as usize].iter().map(|a| (Carte(a.hAdapter), a.NumOfSources)).collect();
        toutes.into_iter().filter(|c| c.1 > 0).map(|c| c.0).find(|c| c.lire().is_some())
    }
    fn lire(&self) -> Option<f32> {
        let mut d = D3DKMT_ADAPTER_PERFDATA::default();
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: self.0, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: &mut d as *mut _ as _, PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32 };
        let lu = unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok();
        // En dixièmes de degré.
        Some(d.Temperature as f32 / 10.0).filter(|t| lu && (1.0..150.0).contains(t))
    }
}
impl Drop for Carte {
    fn drop(&mut self) {
        let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.0 }) };
    }
}

fn temps() -> (u64, u64) {
    let (mut repos, mut noyau, mut util) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    let _ = unsafe { GetSystemTimes(Some(&mut repos), Some(&mut noyau), Some(&mut util)) };
    (n(repos), n(noyau) + n(util)) // le temps du noyau comprend déjà le repos
}
/// Part du temps passée à travailler entre deux relevés, de 0 à 1.
fn occupation(a: (u64, u64), b: (u64, u64)) -> f32 {
    let tout = b.1.saturating_sub(a.1);
    if tout == 0 {
        return 0.0;
    }
    (1.0 - b.0.saturating_sub(a.0) as f32 / tout as f32).clamp(0.0, 1.0)
}
fn memoire() -> (f32, (f32, f32)) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() || m.ullTotalPhys == 0 {
        return (0.0, (0.0, 0.0));
    }
    let go = |o: u64| o as f32 / (1u64 << 30) as f32;
    let pris = m.ullTotalPhys - m.ullAvailPhys;
    (pris as f32 / m.ullTotalPhys as f32, (go(pris), go(m.ullTotalPhys)))
}

/// Écrans actifs, rangés comme sur le bureau : « First screen », « Second screen », comme dans Opti Monor.
pub fn ecrans() -> Vec<(String, u32)> {
    let mut v: Vec<(bool, i32, u32)> = vec![];
    for i in 0.. {
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(None, i, &mut d, 0) }.as_bool() {
            break;
        }
        let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        if d.StateFlags.contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) && unsafe { EnumDisplaySettingsW(PCWSTR(d.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut m) }.as_bool() {
            let x = unsafe { m.Anonymous1.Anonymous2.dmPosition.x };
            v.push((!d.StateFlags.contains(DISPLAY_DEVICE_PRIMARY_DEVICE), x, m.dmDisplayFrequency));
        }
    }
    v.sort();
    let noms = ["First screen", "Second screen", "Third screen", "Fourth screen"];
    v.iter().enumerate().map(|(i, e)| (noms.get(i).map_or_else(|| format!("Screen {}", i + 1), |n| n.to_string()), e.2)).collect()
}

/// Les compteurs de Windows, ceux du Gestionnaire des tâches : le moteur 3D le plus occupé. Demandés directement à leur source :
/// la voie habituelle (PDH) charge les noms de tous les compteurs du PC, soit cinq mégaoctets pour un seul nombre.
struct Gpu {
    demande: HANDLE,
    /// Le temps de travail de chaque ligne au dernier relevé, et l'heure de ce relevé, en centaines de nanosecondes.
    avant: std::cell::RefCell<(i64, HashMap<String, i64>)>,
    place: std::cell::RefCell<Vec<u64>>,
}
unsafe impl Send for Gpu {}

/// « GPU Engine » et son compteur « Utilization Percentage ».
const MOTEURS: GUID = GUID::from_u128(0x978c167d_4764_4d9c_9824_14747351dc81);
const OCCUPATION: u32 = 1;

impl Gpu {
    fn ouvrir() -> Option<Gpu> {
        unsafe {
            let mut demande = HANDLE::default();
            if PerfOpenQueryHandle(None, &mut demande) != 0 {
                return None;
            }
            // Toutes les lignes : leur nom, une étoile, suit la demande.
            #[repr(C)]
            struct Tout {
                quoi: PERF_COUNTER_IDENTIFIER,
                nom: [u16; 4],
            }
            let mut t = Tout { quoi: PERF_COUNTER_IDENTIFIER { CounterSetGuid: MOTEURS, Size: size_of::<Tout>() as u32, CounterId: OCCUPATION, InstanceId: u32::MAX, ..Default::default() }, nom: [b'*' as u16, 0, 0, 0] };
            let g = Gpu { demande, avant: Default::default(), place: std::cell::RefCell::new(vec![0; 4096]) };
            if PerfAddCounters(demande, &mut t.quoi, size_of::<Tout>() as u32) != 0 || t.quoi.Status != 0 {
                return None;
            }
            g.lire();
            Some(g)
        }
    }
    fn lire(&self) -> Option<f32> {
        let mut o = self.place.borrow_mut();
        let mut n = 0u32;
        loop {
            match unsafe { PerfQueryCounterData(self.demande, Some(o.as_mut_ptr() as _), o.len() as u32 * 8, &mut n) } {
                0 => break,
                // Il faut plus de place : un programme de plus se sert de la carte graphique.
                8 if n as usize > o.len() * 8 && n < 16 << 20 => o.resize(n as usize / 8 + 1024, 0),
                _ => return None,
            }
        }
        let octets = unsafe { std::slice::from_raw_parts(o.as_ptr() as *const u8, (n as usize).min(o.len() * 8)) };
        let (heure, lignes) = releve(octets)?;
        let mut avant = self.avant.borrow_mut();
        let passe = (heure - avant.0).max(1) as f64;
        let lus: Vec<(String, f64)> = lignes.iter().filter(|l| l.0.ends_with("engtype_3D")).filter_map(|(nom, v)| avant.1.get(nom).map(|a| (nom.clone(), (v - a).max(0) as f64 / passe * 100.0))).collect();
        *avant = (heure, lignes.into_iter().collect());
        Some(moteur_le_plus_occupe(lus.into_iter()))
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { PerfCloseQueryHandle(self.demande) };
    }
}
/// Lit la réponse de Windows : l'heure du relevé, puis le nom et la valeur brute de chaque ligne.
fn releve(o: &[u8]) -> Option<(i64, Vec<(String, i64)>)> {
    let n4 = |a: usize| o.get(a..a + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let n8 = |a: usize| o.get(a..a + 8).map(|b| i64::from_le_bytes(b.try_into().unwrap()));
    let heure = n8(16)?;
    let mut v = vec![];
    let mut a = size_of::<PERF_DATA_HEADER>();
    for _ in 0..n4(4)? {
        let (etat, genre, taille) = (n4(a)?, n4(a + 4)?, n4(a + 8)?);
        if etat == 0 && genre == PERF_MULTIPLE_INSTANCES.0 as usize {
            let mut i = a + 16 + 8;
            for _ in 0..n4(a + 16 + 4)? {
                // Une ligne : sa taille et son numéro, son nom, puis sa valeur.
                let long = n4(i)?;
                let nom: Vec<u16> = o.get(i + 8..i + long)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                let d = i + long;
                let utile = n4(d)?;
                if let Some(x) = (utile == 8).then(|| n8(d + 8)).flatten() {
                    v.push((String::from_utf16_lossy(&nom), x));
                }
                i = d + n4(d + 4)?;
            }
        }
        a += taille.max(16);
    }
    Some((heure, v))
}

/// Chaque programme a sa ligne par moteur (« pid_12_luid_..._eng_0_engtype_3D ») : on additionne par moteur, sans le programme.
fn moteur_le_plus_occupe(lignes: impl Iterator<Item = (String, f64)>) -> f32 {
    let mut par: HashMap<String, f64> = HashMap::new();
    for (nom, v) in lignes {
        *par.entry(nom.split_once("_luid_").map_or(nom.clone(), |x| x.1.to_string())).or_default() += v;
    }
    (par.into_values().fold(0.0, f64::max) / 100.0).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn processeur() {
        assert_eq!(occupation((0, 0), (50, 100)), 0.5);
        assert_eq!(occupation((10, 100), (10, 100)), 0.0);
        assert_eq!(occupation((0, 0), (0, 100)), 1.0);
    }
    #[test]
    fn carte_graphique() {
        let l = [("pid_1_luid_A_phys_0_eng_0_engtype_3D", 20.0), ("pid_2_luid_A_phys_0_eng_0_engtype_3D", 15.0), ("pid_1_luid_B_phys_0_eng_0_engtype_3D", 30.0)];
        assert!((moteur_le_plus_occupe(l.iter().map(|x| (x.0.to_string(), x.1))) - 0.35).abs() < 1e-6);
        assert_eq!(moteur_le_plus_occupe([("pid_1_luid_A".to_string(), 300.0)].into_iter()), 1.0);
    }
    /// La vraie carte graphique, deux fois : des lignes, et un nombre qui a du sens.
    #[test]
    fn vraie_carte_graphique() {
        // Une machine sans carte graphique n'a pas ces compteurs.
        let Some(g) = Gpu::ouvrir() else { return };
        std::thread::sleep(Duration::from_millis(400));
        let x = g.lire();
        println!("{x:?}, {} lignes", g.avant.borrow().1.len());
        assert!(x.is_some_and(|x| (0.0..=1.0).contains(&x)));
    }
    /// Lecture seule : une valeur possible, ou rien du tout.
    #[test]
    fn vraie_chaleur() {
        let mut c = None;
        let t = chaleur(&mut c);
        println!("{t:?}");
        assert!(t.is_none_or(|t| (1.0..150.0).contains(&t)));
    }
    #[test]
    fn historique_limite() {
        let mut v = vec![];
        (0..200).for_each(|i| retenir(&mut v, i as f32));
        assert_eq!((v.len(), v[GARDE - 1]), (GARDE, 199.0));
    }
    #[test]
    fn vrais_ecrans() {
        let e = ecrans();
        assert!(!e.is_empty() && e[0].0 == "First screen" && e.iter().all(|e| e.1 > 0), "{e:?}");
    }
}
