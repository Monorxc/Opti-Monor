//! Les mesures de tout le PC : processeur et mémoire avec la liste, disques, réseau et carte graphique sur un fil à part.
use crate::releve::Consignes;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, Default)]
pub struct Perf {
    /// De 0 à 100.
    pub cpu: f32,
    pub coeurs: Vec<f32>,
    pub total: u64,
    pub pris: u64,
    pub valide: u64,
    pub limite: u64,
    pub cache: u64,
    pub disques: Vec<Disque>,
    pub reseaux: Vec<Reseau>,
    pub cartes: Vec<Carte>,
    pub nombre: u32,
    pub fils: u32,
    pub prises: u32,
    /// Allumé depuis, en secondes.
    pub depuis: u64,
}
#[derive(Clone, Debug, Default)]
pub struct Disque {
    pub numero: u32,
    pub nom: String,
    /// « C: D: »
    pub lettres: String,
    pub taille: u64,
    pub usage: f32,
    pub lu: f64,
    pub ecrit: f64,
}
#[derive(Clone, Debug, Default)]
pub struct Reseau {
    pub id: u64,
    pub nom: String,
    pub materiel: String,
    pub recu: f64,
    pub envoye: f64,
    /// En bits par seconde.
    pub vitesse: u64,
}
#[derive(Clone, Debug, Default)]
pub struct Carte {
    pub luid: u64,
    pub nom: String,
    pub usage: f32,
    /// Chaque sorte de travail, la plus occupée d'abord : « 3D », « VideoDecode »…
    pub moteurs: Vec<(String, f32)>,
    pub memoire: u64,
    pub total: u64,
    pub degres: Option<f32>,
}
/// Ce que le fil à part a lu en dernier.
#[derive(Default)]
pub struct Lent {
    pub disques: Vec<Disque>,
    pub reseaux: Vec<Reseau>,
    pub cartes: Vec<Carte>,
    pub gpu: Arc<HashMap<u32, f32>>,
}

// ------------------------------------------------------------- Processeur, mémoire ------
#[derive(Default)]
pub struct Processeur {
    avant: Vec<(i64, i64)>,
}
impl Processeur {
    pub fn lire(&mut self, lent: &Mutex<Lent>) -> Perf {
        let ici = temps_des_coeurs();
        let part = |r: i64, t: i64| if t <= 0 { 0.0 } else { (1.0 - r as f64 / t as f64).clamp(0.0, 1.0) as f32 * 100.0 };
        let mut p = Perf::default();
        if self.avant.len() == ici.len() {
            let d: Vec<(i64, i64)> = ici.iter().zip(&self.avant).map(|(a, b)| (a.0 - b.0, a.1 - b.1)).collect();
            p.coeurs = d.iter().map(|x| part(x.0, x.1)).collect();
            p.cpu = part(d.iter().map(|x| x.0).sum(), d.iter().map(|x| x.1).sum());
        } else {
            p.coeurs = vec![0.0; ici.len()];
        }
        self.avant = ici;
        let mut m = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
        if unsafe { GetPerformanceInfo(&mut m, m.cb) }.is_ok() {
            let o = |x: usize| (x * m.PageSize) as u64;
            (p.total, p.pris, p.valide, p.limite, p.cache) = (o(m.PhysicalTotal), o(m.PhysicalTotal.saturating_sub(m.PhysicalAvailable)), o(m.CommitTotal), o(m.CommitLimit), o(m.SystemCache));
        }
        p.depuis = unsafe { GetTickCount64() } / 1000;
        // S'il est occupé, le tour suivant le dira.
        if let Ok(l) = lent.lock() {
            (p.disques, p.reseaux, p.cartes) = (l.disques.clone(), l.reseaux.clone(), l.cartes.clone());
        }
        p
    }
}
windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformationEx(quoi: i32, entree: *const core::ffi::c_void, taille_entree: u32, sortie: *mut core::ffi::c_void, taille: u32, ecrit: *mut u32) -> windows::Win32::Foundation::NTSTATUS);
/// Le repos et le total de chaque cœur logique. Au-delà de 64, Windows les range en groupes : chacun se demande à part.
fn temps_des_coeurs() -> Vec<(i64, i64)> {
    let mut v = vec![];
    for groupe in 0..unsafe { windows::Win32::System::Threading::GetActiveProcessorGroupCount() } {
        // Repos, noyau (repos compris), programmes, deux autres, un compte : pour chaque cœur.
        let mut o = [[0i64; 6]; 64];
        let mut n = 0;
        if unsafe { NtQuerySystemInformationEx(8, &groupe as *const u16 as _, 2, o.as_mut_ptr() as _, size_of_val(&o) as u32, &mut n) } != STATUS_SUCCESS {
            // Un total sans tous les groupes serait faux.
            return vec![];
        }
        v.extend(o[..(n as usize / 48).min(64)].iter().map(|c| (c[0], c[1] + c[2])));
    }
    v
}
/// Le nom du processeur, sa vitesse de base en MHz, ses cœurs et ses cœurs logiques. Lu une fois.
pub fn processeur() -> (String, u32, u32, u32) {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let cle = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0";
    let nom = crate::registre::texte(HKEY_LOCAL_MACHINE, cle, "ProcessorNameString").unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut n = 0;
    let coeurs = unsafe {
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut n);
        let mut o = vec![0u64; n as usize / 8 + 1];
        let (mut c, mut a) = (0, 0usize);
        if GetLogicalProcessorInformationEx(RelationProcessorCore, Some(o.as_mut_ptr() as _), &mut n).is_ok() {
            while a + 8 <= n as usize {
                let t = *((o.as_ptr() as *const u8).add(a + 4) as *const u32) as usize;
                if t == 0 {
                    break;
                }
                (c, a) = (c + 1, a + t);
            }
        }
        c
    };
    let logiques = unsafe { windows::Win32::System::Threading::GetActiveProcessorCount(windows::Win32::System::Threading::ALL_PROCESSOR_GROUPS) };
    (nom, crate::registre::nombre(HKEY_LOCAL_MACHINE, cle, "~MHz").unwrap_or(0), coeurs, logiques)
}

// ---------------------------------------------------------------------- Disques ------
/// Ouvert sans aucun droit, juste le temps de demander : une clé USB peut toujours être retirée.
fn appareil(nom: &str) -> Option<Ouvert> {
    unsafe { CreateFileW(&HSTRING::from(nom), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok().map(Ouvert)
}
struct Ouvert(HANDLE);
impl Drop for Ouvert {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
impl Ouvert {
    fn demander<T>(&self, quoi: u32, avec: &[u8], r: &mut T) -> bool {
        let mut n = 0;
        unsafe { DeviceIoControl(self.0, quoi, (!avec.is_empty()).then_some(avec.as_ptr() as _), avec.len() as u32, Some(r as *mut T as _), size_of::<T>() as u32, Some(&mut n), None) }.is_ok()
    }
}
struct Fiche {
    nom: String,
    lettres: String,
    taille: u64,
}
#[derive(Default)]
struct Disques {
    fiches: HashMap<u32, Fiche>,
    lus: Option<Instant>,
    avant: HashMap<u32, DISK_PERFORMANCE>,
}
impl Disques {
    fn relire(&mut self) {
        self.lus = Some(Instant::now());
        let mut lettres: HashMap<u32, Vec<String>> = HashMap::new();
        let la = unsafe { GetLogicalDrives() };
        for i in (0..26).filter(|i| la >> i & 1 != 0) {
            let l = (b'A' + i) as char;
            // Ni lecteur réseau, ni CD : seulement ce qui est branché ici.
            if !matches!(unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) }, 2 | 3) {
                continue;
            }
            let mut d = STORAGE_DEVICE_NUMBER::default();
            if appareil(&format!("\\\\.\\{l}:")).is_some_and(|a| a.demander(IOCTL_STORAGE_GET_DEVICE_NUMBER, &[], &mut d)) {
                lettres.entry(d.DeviceNumber).or_default().push(format!("{l}:"));
            }
        }
        self.fiches.clear();
        for n in 0..32 {
            let Some(a) = appareil(&format!("\\\\.\\PhysicalDrive{n}")) else { continue };
            // STORAGE_PROPERTY_QUERY : la fiche de l'appareil.
            let mut o = [0u64; 128];
            let nom = a.demander(IOCTL_STORAGE_QUERY_PROPERTY, &[0u8; 12], &mut o).then(|| {
                let o = unsafe { std::slice::from_raw_parts(o.as_ptr() as *const u8, 1024) };
                let mot = |ou: usize| {
                    let d = u32::from_le_bytes(o[ou..ou + 4].try_into().unwrap()) as usize;
                    if d == 0 || d >= o.len() { String::new() } else { String::from_utf8_lossy(o[d..].split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string() }
                };
                format!("{} {}", mot(12), mot(16)).trim().to_string()
            }).unwrap_or_default();
            let mut g = DISK_GEOMETRY_EX::default();
            let taille = if a.demander(IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], &mut g) { g.DiskSize as u64 } else { 0 };
            self.fiches.insert(n, Fiche { nom, lettres: lettres.remove(&n).unwrap_or_default().join(" "), taille });
        }
        self.avant.retain(|n, _| self.fiches.contains_key(n));
    }
    fn lire(&mut self) -> Vec<Disque> {
        if self.lus.is_none_or(|q| q.elapsed() > Duration::from_secs(20)) {
            self.relire();
        }
        let mut v = vec![];
        for (n, f) in &self.fiches {
            let mut p = DISK_PERFORMANCE::default();
            if !appareil(&format!("\\\\.\\PhysicalDrive{n}")).is_some_and(|a| a.demander(IOCTL_DISK_PERFORMANCE, &[], &mut p)) {
                continue;
            }
            let mut d = Disque { numero: *n, nom: f.nom.clone(), lettres: f.lettres.clone(), taille: f.taille, ..Default::default() };
            if let Some(a) = self.avant.get(n) {
                let t = (p.QueryTime - a.QueryTime).max(1) as f64;
                d.usage = ((1.0 - (p.IdleTime - a.IdleTime) as f64 / t) * 100.0).clamp(0.0, 100.0) as f32;
                d.lu = (p.BytesRead - a.BytesRead).max(0) as f64 / t * 1e7;
                d.ecrit = (p.BytesWritten - a.BytesWritten).max(0) as f64 / t * 1e7;
            }
            self.avant.insert(*n, p);
            v.push(d);
        }
        v.sort_by_key(|d| d.numero);
        v
    }
}

// ----------------------------------------------------------------------- Réseau ------
#[derive(Default)]
struct Reseaux(HashMap<u64, (u64, u64)>, Option<Instant>);
impl Reseaux {
    fn lire(&mut self) -> Vec<Reseau> {
        let passe = self.1.replace(Instant::now()).map(|q| q.elapsed().as_secs_f64()).filter(|s| *s > 0.02);
        let mut t = std::ptr::null_mut();
        if unsafe { GetIfTable2(&mut t) } != ERROR_SUCCESS || t.is_null() {
            return vec![];
        }
        let lignes = unsafe { std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) };
        // Une vraie carte (premier bit), pas une couche posée dessus (deuxième bit), et branchée.
        let mut v: Vec<Reseau> = lignes.iter().filter(|l| l.InterfaceAndOperStatusFlags._bitfield & 3 == 1 && l.OperStatus == IfOperStatusUp).map(|l| {
            let id = unsafe { l.InterfaceLuid.Value };
            let mot = |o: &[u16]| String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(o.len())]);
            let par = |x: u64, a: u64| passe.map_or(0.0, |p| x.saturating_sub(a) as f64 / p);
            let a = self.0.get(&id).copied().unwrap_or((l.InOctets, l.OutOctets));
            Reseau { id, nom: mot(&l.Alias), materiel: mot(&l.Description), recu: par(l.InOctets, a.0), envoye: par(l.OutOctets, a.1), vitesse: l.ReceiveLinkSpeed }
        }).collect();
        self.0 = lignes.iter().map(|l| (unsafe { l.InterfaceLuid.Value }, (l.InOctets, l.OutOctets))).collect();
        unsafe { FreeMibTable(t as _) };
        v.sort_by_key(|r| r.id);
        v
    }
}

// -------------------------------------------------------------- Carte graphique ------
/// Les compteurs du Gestionnaire de Windows, demandés directement à leur source : la voie habituelle (PDH) charge les noms de tous les compteurs du PC, soit cinq mégaoctets. Repris de `Rust/barre`.
struct Moteurs {
    demande: HANDLE,
    avant: (i64, HashMap<String, i64>),
    place: Vec<u64>,
}
/// « GPU Engine » et son compteur « Utilization Percentage ».
const MOTEURS: GUID = GUID::from_u128(0x978c167d_4764_4d9c_9824_14747351dc81);
/// Ce qu'une ligne dit : son programme, sa carte, son moteur, sa sorte de travail.
#[derive(Debug, PartialEq)]
struct LigneGpu<'a> {
    pid: u32,
    luid: u64,
    moteur: &'a str,
    sorte: &'a str,
}
/// « pid_12_luid_0x00000000_0x0000D3F4_phys_0_eng_0_engtype_3D »
fn comprendre(nom: &str) -> Option<LigneGpu<'_>> {
    let r = nom.strip_prefix("pid_")?;
    let (pid, r) = r.split_once("_luid_0x")?;
    let (haut, r) = r.split_once("_0x")?;
    let (bas, r) = r.split_once("_phys_")?;
    let (moteur, sorte) = r.split_once("_engtype_")?;
    Some(LigneGpu { pid: pid.parse().ok()?, luid: u64::from_str_radix(haut, 16).ok()? << 32 | u64::from_str_radix(bas, 16).ok()?, moteur, sorte })
}
type Occupation = (HashMap<u32, f32>, HashMap<u64, Vec<(String, f32)>>);
/// Pour chaque programme, son moteur le plus occupé ; pour chaque carte, chaque sorte de travail, la plus occupée d'abord.
fn occuper(lus: &[(String, f64)]) -> Occupation {
    let mut par_prog: HashMap<(u32, u64, &str), f64> = HashMap::new();
    let mut par_moteur: HashMap<(u64, &str, &str), f64> = HashMap::new();
    for (nom, v) in lus {
        if let Some(l) = comprendre(nom) {
            *par_prog.entry((l.pid, l.luid, l.moteur)).or_default() += v;
            *par_moteur.entry((l.luid, l.moteur, l.sorte)).or_default() += v;
        }
    }
    let mut progs: HashMap<u32, f32> = HashMap::new();
    for ((p, ..), v) in par_prog {
        let x = progs.entry(p).or_default();
        *x = x.max(v.min(100.0) as f32);
    }
    let mut cartes: HashMap<u64, Vec<(String, f32)>> = HashMap::new();
    for ((l, _, s), v) in par_moteur {
        let c = cartes.entry(l).or_default();
        let v = v.min(100.0) as f32;
        match c.iter_mut().find(|x| x.0 == s) {
            Some(x) => x.1 = x.1.max(v),
            None => c.push((s.into(), v)),
        }
    }
    cartes.values_mut().for_each(|c| c.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0))));
    (progs, cartes)
}
impl Moteurs {
    fn ouvrir() -> Option<Moteurs> {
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
            let mut t = Tout { quoi: PERF_COUNTER_IDENTIFIER { CounterSetGuid: MOTEURS, Size: size_of::<Tout>() as u32, CounterId: 1, InstanceId: u32::MAX, ..Default::default() }, nom: [b'*' as u16, 0, 0, 0] };
            let mut g = Moteurs { demande, avant: Default::default(), place: vec![0; 4096] };
            if PerfAddCounters(demande, &mut t.quoi, size_of::<Tout>() as u32) != 0 || t.quoi.Status != 0 {
                return None;
            }
            g.lire();
            Some(g)
        }
    }
    fn lire(&mut self) -> Option<Occupation> {
        let mut n = 0u32;
        loop {
            match unsafe { PerfQueryCounterData(self.demande, Some(self.place.as_mut_ptr() as _), self.place.len() as u32 * 8, &mut n) } {
                0 => break,
                8 if n as usize > self.place.len() * 8 && n < 16 << 20 => self.place.resize(n as usize / 8 + 1024, 0),
                _ => return None,
            }
        }
        let octets = unsafe { std::slice::from_raw_parts(self.place.as_ptr() as *const u8, (n as usize).min(self.place.len() * 8)) };
        let (heure, lignes) = lignes_gpu(octets)?;
        let passe = (heure - self.avant.0).max(1) as f64;
        let lus: Vec<(String, f64)> = lignes.iter().filter_map(|(nom, v)| self.avant.1.get(nom).map(|a| (nom.clone(), (v - a).max(0) as f64 / passe * 100.0))).collect();
        self.avant = (heure, lignes.into_iter().collect());
        Some(occuper(&lus))
    }
}
impl Drop for Moteurs {
    fn drop(&mut self) {
        unsafe { PerfCloseQueryHandle(self.demande) };
    }
}
/// Lit la réponse de Windows : l'heure du relevé, puis le nom et la valeur brute de chaque ligne.
fn lignes_gpu(o: &[u8]) -> Option<(i64, Vec<(String, i64)>)> {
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
                if let Some(x) = (n4(d)? == 8).then(|| n8(d + 8)).flatten() {
                    v.push((String::from_utf16_lossy(&nom), x));
                }
                i = d + n4(d + 4)?;
            }
        }
        a += taille.max(16);
    }
    Some((heure, v))
}
struct Adaptateur {
    prise: u32,
    luid: LUID,
    nom: String,
}
impl Drop for Adaptateur {
    fn drop(&mut self) {
        let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.prise }) };
    }
}
fn cle_luid(l: LUID) -> u64 {
    (l.HighPart as u32 as u64) << 32 | l.LowPart as u64
}
impl Adaptateur {
    /// Les vraies cartes graphiques : ni le dessin par le processeur, ni les écrans inventés par un logiciel.
    fn tous() -> Vec<Adaptateur> {
        let mut v = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: v.len() as u32, pAdapters: v.as_mut_ptr() };
        if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_err() {
            return vec![];
        }
        v[..e.NumAdapters as usize].iter().map(|a| Adaptateur { prise: a.hAdapter, luid: a.AdapterLuid, nom: String::new() }).filter_map(|mut a| {
            let mut genre = 0u32;
            // Dessine (1), et n'est pas un logiciel (4).
            if !a.demander(KMTQAITYPE_ADAPTERTYPE, &mut genre) || genre & 5 != 1 {
                return None;
            }
            let mut n = D3DKMT_ADAPTERREGISTRYINFO::default();
            if a.demander(KMTQAITYPE_ADAPTERREGISTRYINFO, &mut n) {
                let o = n.AdapterString;
                a.nom = String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(o.len())]);
            }
            Some(a)
        }).collect()
    }
    fn demander<T>(&self, quoi: KMTQUERYADAPTERINFOTYPE, r: &mut T) -> bool {
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: self.prise, Type: quoi, pPrivateDriverData: r as *mut T as _, PrivateDriverDataSize: size_of::<T>() as u32 };
        unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok()
    }
    /// Sa propre mémoire : prise, et en tout.
    fn memoire(&self) -> (u64, u64) {
        let mut d = Box::new(D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_ADAPTER, AdapterLuid: self.luid, ..Default::default() });
        if unsafe { D3DKMTQueryStatistics(&mut *d as *mut _ as *const _) }.is_err() {
            return (0, 0);
        }
        let n = unsafe { d.QueryResult.AdapterInformation.NbSegments }.min(32);
        let mut r = (0, 0);
        for i in 0..n {
            *d = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_SEGMENT, AdapterLuid: self.luid, ..Default::default() };
            d.Anonymous.QuerySegment.SegmentId = i;
            if unsafe { D3DKMTQueryStatistics(&mut *d as *mut _ as *const _) }.is_ok() {
                let s = unsafe { d.QueryResult.SegmentInformation };
                // « Aperture » : de la mémoire du PC, prêtée.
                if s.Aperture == 0 {
                    r = (r.0 + s.BytesResident, r.1 + s.CommitLimit);
                }
            }
        }
        r
    }
    fn degres(&self) -> Option<f32> {
        let mut d = D3DKMT_ADAPTER_PERFDATA::default();
        self.demander(KMTQAITYPE_ADAPTERPERFDATA, &mut d).then_some(d.Temperature as f32 / 10.0).filter(|t| (1.0..150.0).contains(t))
    }
}
/// Le fil à part : disques et réseau, puis carte graphique, un peu avant chaque relevé.
pub fn suivre(c: &Consignes, vers: &Arc<Mutex<Lent>>) {
    let (mut disques, mut reseaux) = (Disques::default(), Reseaux::default());
    let vers2 = vers.clone();
    let poser = |f: &mut dyn FnMut(&mut Lent)| f(&mut vers2.lock().unwrap_or_else(|e| e.into_inner()));
    let (d, r) = (disques.lire(), reseaux.lire());
    poser(&mut |l| (l.disques, l.reseaux) = (d.clone(), r.clone()));
    let (mut moteurs, mut cartes, mut cherchees) = (Moteurs::ouvrir(), Adaptateur::tous(), Instant::now());
    std::thread::sleep(Duration::from_millis(250));
    while !c.fin.load(Ordering::Relaxed) {
        let debut = Instant::now();
        if !c.pause.load(Ordering::Relaxed) {
            let (d, r) = (disques.lire(), reseaux.lire());
            poser(&mut |l| (l.disques, l.reseaux) = (d.clone(), r.clone()));
            // Une carte ou un pilote changé pendant ce temps.
            if cherchees.elapsed() > Duration::from_secs(60) || moteurs.is_none() && cherchees.elapsed() > Duration::from_secs(10) {
                (cartes, cherchees) = (Adaptateur::tous(), Instant::now());
                moteurs = moteurs.take().or_else(Moteurs::ouvrir);
            }
            let lu = moteurs.as_mut().and_then(Moteurs::lire);
            if lu.is_none() {
                moteurs = None;
            }
            let (progs, mut par) = lu.unwrap_or_default();
            let v: Vec<Carte> = cartes.iter().map(|a| {
                let moteurs = par.remove(&cle_luid(a.luid)).unwrap_or_default();
                let (memoire, total) = a.memoire();
                Carte { luid: cle_luid(a.luid), nom: a.nom.clone(), usage: moteurs.first().map_or(0.0, |m| m.1), moteurs, memoire, total, degres: a.degres() }
            }).collect();
            let progs = Arc::new(progs);
            poser(&mut |l| (l.gpu, l.cartes) = (progs.clone(), v.clone()));
        }
        let pas = Duration::from_millis(c.rythme.load(Ordering::Relaxed).max(500) as u64);
        // Fenêtre réduite : plus un seul réveil jusqu'à son retour. La fin du programme sonne aussi.
        c.dormir(debut + pas);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn lignes_de_la_carte() {
        assert_eq!(comprendre("pid_12_luid_0x00000001_0x0000D3F4_phys_0_eng_3_engtype_VideoDecode"), Some(LigneGpu { pid: 12, luid: 0x1_0000_d3f4, moteur: "0_eng_3", sorte: "VideoDecode" }));
        assert!(comprendre("n'importe quoi").is_none());
        let l = |p: u32, m: u32, s: &str, v: f64| (format!("pid_{p}_luid_0x00000000_0x0000000A_phys_0_eng_{m}_engtype_{s}"), v);
        let (p, c) = occuper(&[l(1, 0, "3D", 20.0), l(2, 0, "3D", 15.0), l(1, 1, "Copy", 60.0), l(1, 0, "3D", 5.0)]);
        assert_eq!((p[&1], p[&2]), (60.0, 15.0));
        assert_eq!(c[&10], [("Copy".to_string(), 60.0), ("3D".to_string(), 40.0)]);
    }
    #[test]
    fn tous_les_coeurs() {
        let n = unsafe { windows::Win32::System::Threading::GetActiveProcessorCount(windows::Win32::System::Threading::ALL_PROCESSOR_GROUPS) };
        let v = temps_des_coeurs();
        assert_eq!(v.len(), n as usize);
        assert!(v.iter().all(|c| c.0 > 0 && c.1 >= c.0), "{v:?}");
    }
    /// Lecture seule, sur le vrai PC.
    #[test]
    fn vraies_mesures() {
        let l = Mutex::new(Lent::default());
        let mut p = Processeur::default();
        p.lire(&l);
        let (mut d, mut r) = (Disques::default(), Reseaux::default());
        (d.lire(), r.lire());
        let mut g = Moteurs::ouvrir();
        std::thread::sleep(Duration::from_millis(400));
        let x = p.lire(&l);
        assert!(!x.coeurs.is_empty() && (0.0..=100.0).contains(&x.cpu) && x.pris > 0 && x.pris < x.total && x.valide <= x.limite, "{x:?}");
        let c = Instant::now();
        let v = d.lire();
        println!("{} disques en {:?}", v.len(), c.elapsed());
        assert!(!v.is_empty() && v.iter().all(|d| (0.0..=100.0).contains(&d.usage) && d.taille > 0) && v.iter().any(|d| d.lettres.contains(':')), "{v:?}");
        let v = r.lire();
        println!("{} réseaux", v.len());
        assert!(v.iter().all(|r| !r.nom.is_empty()));
        for a in Adaptateur::tous() {
            let (m, t) = a.memoire();
            println!("carte : {} Mo sur {} Mo, {:?}", m >> 20, t >> 20, a.degres());
            assert!(!a.nom.is_empty() && m <= t.max(m));
        }
        let c = Instant::now();
        if let Some(g) = &mut g {
            println!("{} programmes sur la carte, en {:?}", g.lire().map_or(0, |x| x.0.len()), c.elapsed());
        }
        let (nom, mhz, coeurs, logiques) = processeur();
        assert!(!nom.is_empty() && mhz > 0 && coeurs > 0 && logiques >= coeurs, "{nom} {mhz} {coeurs} {logiques}");
    }
}
