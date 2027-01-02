//! Les appareils de type HID (casque, manette, souris...) : les trouver, leur parler, les écouter. Toute attente a une limite : un appareil bloqué ne bloque pas les autres.
use crate::base::{etroit, large, p, plusieurs};
use std::time::{Duration, Instant};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::{CloseHandle, GetLastError, DEVPROPKEY, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED};

/// Une partie d'un appareil, telle que Windows la connaît.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fiche {
    pub chemin: String,
    pub vendeur: u16,
    pub produit: u16,
    pub page: u16,
    pub usage: u16,
    /// La taille des messages reçus, envoyés, et des réglages.
    pub entree: usize,
    pub sortie: usize,
    pub fonction: usize,
    pub nom: String,
    pub fabricant: String,
    pub serie: String,
}

/// En USB « vid_0951&pid_1718 », en Bluetooth « vid&0002054c_pid&0df2 », en Bluetooth basse consommation « vid&02045e_pid&0b13 ».
pub fn identifier(chemin: &str) -> Option<(u16, u16)> {
    let c = chemin.to_ascii_lowercase();
    let o = c.as_bytes();
    let trait_ = |i: usize| matches!(o.get(i), Some(b'_' | b'&'));
    c.match_indices("vid").find_map(|(i, _)| {
        let debut = i + 4;
        let n = o.get(debut..)?.iter().take_while(|x| x.is_ascii_hexdigit()).count();
        let fin = debut + n;
        if !trait_(i + 3) || ![4, 6, 8].contains(&n) || !trait_(fin) || c.get(fin + 1..fin + 4) != Some("pid") || !trait_(fin + 4) {
            return None;
        }
        Some((u16::from_str_radix(&c[fin - 4..fin], 16).ok()?, u16::from_str_radix(c.get(fin + 5..fin + 9)?, 16).ok()?))
    })
}
pub fn chemins() -> Vec<String> {
    unsafe {
        let classe = HidD_GetHidGuid();
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &classe, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS || n < 2 {
            return vec![];
        }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(&classe, PCWSTR::null(), &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        plusieurs(&b)
    }
}
/// Seuls les appareils voulus sont interrogés.
pub fn chercher(voulu: impl Fn(u16, u16) -> bool) -> Vec<Fiche> {
    chemins().iter().filter(|c| identifier(c).is_some_and(|(v, p)| voulu(v, p))).filter_map(|c| fiche(c)).collect()
}
/// Regarder un appareil sans rien lui demander d'autre que ses noms.
pub fn fiche(chemin: &str) -> Option<Fiche> {
    let (vendeur, produit) = identifier(chemin)?;
    let f = Fichier::ouvrir(chemin, 0, false)?;
    let c = f.capacites()?;
    let nom = |lire: unsafe fn(HANDLE, *mut core::ffi::c_void, u32) -> bool| {
        let mut b = [0u16; 128];
        if unsafe { lire(f.0, b.as_mut_ptr() as _, 252) } { etroit(&b).trim().to_string() } else { String::new() }
    };
    Some(Fiche {
        chemin: chemin.into(),
        vendeur,
        produit,
        page: c.UsagePage,
        usage: c.Usage,
        entree: c.InputReportByteLength as usize,
        sortie: c.OutputReportByteLength as usize,
        fonction: c.FeatureReportByteLength as usize,
        nom: nom(HidD_GetProductString),
        fabricant: nom(HidD_GetManufacturerString),
        serie: nom(HidD_GetSerialNumberString),
    })
}

// ------------------------------------------------------------------------- Fichiers ------

pub struct Fichier(pub HANDLE);
unsafe impl Send for Fichier {}
impl Drop for Fichier {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
impl Fichier {
    pub fn ouvrir(chemin: &str, acces: u32, attendre_a_cote: bool) -> Option<Fichier> {
        let options = if attendre_a_cote { FILE_FLAG_OVERLAPPED } else { FILE_FLAGS_AND_ATTRIBUTES(0) };
        unsafe { CreateFileW(p(&large(chemin)), acces, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, options, None).ok().map(Fichier) }
    }
    pub fn capacites(&self) -> Option<HIDP_CAPS> {
        unsafe {
            let mut d = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(self.0, &mut d) {
                return None;
            }
            let mut c = HIDP_CAPS::default();
            let _ = HidP_GetCaps(d, &mut c);
            HidD_FreePreparsedData(d);
            Some(c)
        }
    }
}
pub const LIRE: u32 = 0x8000_0000;
pub const LIRE_ECRIRE: u32 = 0xC000_0000;

/// Une opération confiée à Windows, qu'on peut abandonner : sa mémoire n'est rendue qu'une fois l'opération finie.
pub struct Operation {
    fichier: HANDLE,
    signal: HANDLE,
    attente: Box<OVERLAPPED>,
    pub tampon: Vec<u8>,
    lancee: bool,
}
unsafe impl Send for Operation {}
impl Operation {
    pub fn neuve(f: &Fichier, tampon: Vec<u8>) -> Option<Operation> {
        let signal = unsafe { CreateEventW(None, true, false, None).ok()? };
        Some(Operation { fichier: f.0, signal, attente: Box::default(), tampon, lancee: false })
    }
    fn lancer(&mut self, geste: impl FnOnce(HANDLE, &mut [u8], *mut OVERLAPPED) -> windows::core::Result<()>) -> bool {
        unsafe {
            let _ = ResetEvent(self.signal);
            *self.attente = OVERLAPPED { hEvent: self.signal, ..Default::default() };
            self.lancee = geste(self.fichier, &mut self.tampon, &mut *self.attente).is_ok() || GetLastError() == ERROR_IO_PENDING;
        }
        self.lancee
    }
    /// Commence à écouter, si ce n'est pas déjà fait.
    pub fn ecouter(&mut self) -> bool {
        self.lancee || self.lancer(|h, b, a| unsafe { ReadFile(h, Some(b), None, Some(a)) })
    }
    fn envoyer(&mut self) -> bool {
        self.lancer(|h, b, a| unsafe { WriteFile(h, Some(b), None, Some(a)) })
    }
    fn commander(&mut self, code: u32, lire: bool) -> bool {
        self.lancer(|h, b, a| unsafe {
            let (o, n) = (b.as_mut_ptr() as *mut core::ffi::c_void, b.len() as u32);
            DeviceIoControl(h, code, Some(o), n, lire.then_some(o), if lire { n } else { 0 }, None, Some(a))
        })
    }
    /// Le nombre d'octets reçus ou envoyés. `Err(true)` : ce n'est pas encore fini. `Err(false)` : l'appareil est parti, ou a refusé.
    pub fn finir(&mut self, delai: Duration) -> Result<usize, bool> {
        unsafe {
            if WaitForSingleObject(self.signal, delai.as_millis().min(u32::MAX as u128 - 1) as u32) != WAIT_OBJECT_0 {
                return Err(true);
            }
            let mut n = 0;
            let r = GetOverlappedResult(self.fichier, &*self.attente, &mut n, true);
            self.lancee = false;
            r.map(|_| (n as usize).min(self.tampon.len())).map_err(|_| false)
        }
    }
}
impl Drop for Operation {
    fn drop(&mut self) {
        unsafe {
            if self.lancee {
                let mut n = 0;
                let _ = CancelIoEx(self.fichier, Some(&*self.attente));
                let _ = GetOverlappedResult(self.fichier, &*self.attente, &mut n, true);
            }
            let _ = CloseHandle(self.signal);
        }
    }
}

/// Écrit un message d'une traite.
pub fn ecrire(f: &Fichier, message: Vec<u8>) -> bool {
    Operation::neuve(f, message).is_some_and(|mut o| o.envoyer() && o.finir(Duration::from_secs(1)).is_ok())
}
pub const REGLAGE_LIRE: u32 = 0xB0192;
pub const REGLAGE_ECRIRE: u32 = 0xB0191;
pub const ENTREE_LIRE: u32 = 0xB01A2;
pub const SORTIE_ECRIRE: u32 = 0xB0195;
/// Une demande sans réponse est abandonnée au bout d'une seconde et demie. Rend tout le message, et combien d'octets en ont été remplis.
pub fn commander(f: &Fichier, code: u32, message: Vec<u8>, lire: bool) -> Option<(Vec<u8>, usize)> {
    let mut o = Operation::neuve(f, message)?;
    if !o.commander(code, lire) {
        return None;
    }
    let n = o.finir(Duration::from_millis(1500)).ok()?;
    Some((std::mem::take(&mut o.tampon), n))
}

/// Une conversation avec un appareil. L'écoute est gardée d'une attente à l'autre : un message en retard n'est pas perdu.
pub struct Ligne {
    ecoute: Operation, // avant le fichier : elle doit finir avant qu'il se ferme
    fichier: Fichier,
    sortie: usize,
}
impl Fiche {
    /// `None` : un autre programme garde l'appareil pour lui.
    pub fn converser(&self, ecrire: bool) -> Option<Ligne> {
        let fichier = Fichier::ouvrir(&self.chemin, if ecrire { LIRE_ECRIRE } else { LIRE }, true)?;
        Some(Ligne { ecoute: Operation::neuve(&fichier, vec![0; self.entree])?, fichier, sortie: self.sortie })
    }
    /// Pose les questions l'une après l'autre. Une question sans réponse arrête tout : l'appareil est éteint.
    pub fn demander(&self, questions: &[Vec<u8>], reconnue: impl Fn(usize, &[u8]) -> bool, prelecture: bool) -> Vec<Option<Vec<u8>>> {
        let mut reponses = vec![None; questions.len()];
        let Some(mut l) = self.converser(true) else { return reponses };
        for (i, q) in questions.iter().enumerate() {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(60)); // plus vite, le casque refuse la seconde question
            }
            if prelecture {
                let mut avant = vec![0u8; self.entree.max(64)];
                avant[0] = q[0];
                unsafe { HidD_GetInputReport(l.fichier.0, avant.as_mut_ptr() as _, avant.len() as u32) };
            }
            if !l.envoyer(q) {
                return reponses; // récepteur bloqué : sans cette limite, plus aucune batterie ne serait lue
            }
            let fin = Instant::now() + Duration::from_millis(900);
            while reponses[i].is_none() {
                let Some(r) = l.recevoir(fin.saturating_duration_since(Instant::now())) else { return reponses };
                if reconnue(i, &r) {
                    reponses[i] = Some(r); // le reste : volume, micro coupé...
                }
            }
        }
        reponses
    }
}
/// Une conversation. Les essais la remplacent par un faux casque.
pub trait Parler {
    fn envoyer(&mut self, message: &[u8]) -> bool;
    /// `None` : rien n'est arrivé.
    fn recevoir(&mut self, attente: Duration) -> Option<Vec<u8>>;
}
impl Parler for Ligne {
    fn envoyer(&mut self, message: &[u8]) -> bool {
        let mut m = message.to_vec();
        m.resize(self.sortie, 0);
        ecrire(&self.fichier, m)
    }
    fn recevoir(&mut self, attente: Duration) -> Option<Vec<u8>> {
        if !self.ecoute.ecouter() {
            return None;
        }
        let n = self.ecoute.finir(attente).ok()?;
        let r = self.ecoute.tampon.clone();
        self.ecoute.tampon.fill(0);
        (n > 0).then_some(r)
    }
}

// ------------------------------------------------------------- L'arbre des appareils ------

pub const CONTENANT: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C), pid: 2 };
pub fn propriete(noeud: u32, cle: &DEVPROPKEY) -> Option<Vec<u8>> {
    let mut b = vec![0u8; 1024];
    let (mut n, mut genre) = (b.len() as u32, DEVPROPTYPE::default());
    let r = unsafe { CM_Get_DevNode_PropertyW(noeud, cle, &mut genre, Some(b.as_mut_ptr()), &mut n, 0) };
    b.truncate(n as usize);
    (r == CR_SUCCESS && n > 0).then_some(b)
}
pub fn noeud(id: &str) -> Option<u32> {
    let mut n = 0;
    (unsafe { CM_Locate_DevNodeW(&mut n, p(&large(id)), CM_LOCATE_DEVNODE_NORMAL) } == CR_SUCCESS).then_some(n)
}
/// L'identifiant Windows de l'appareil derrière un chemin « \\?\hid#vid_…#…#{…} ».
pub fn appareil_de(chemin: &str) -> Option<String> {
    let mut m = chemin.split('#');
    let (_, a, b, _) = (m.next()?, m.next()?, m.next()?, ());
    Some(format!("HID\\{a}\\{b}"))
}
/// Le même pour toutes les parties d'un appareil : deux souris identiques restent ainsi deux souris.
pub fn contenant(chemin: &str) -> Option<String> {
    let c = propriete(noeud(&appareil_de(chemin)?)?, &CONTENANT)?;
    guid(&c)
}
/// Comme l'écrit Windows : « 8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c ».
pub fn guid(o: &[u8]) -> Option<String> {
    if o.len() != 16 {
        return None;
    }
    let d = |v: &[u8]| v.iter().rev().map(|x| format!("{x:02x}")).collect::<String>();
    let e = |v: &[u8]| v.iter().map(|x| format!("{x:02x}")).collect::<String>();
    Some(format!("{}-{}-{}-{}-{}", d(&o[0..4]), d(&o[4..6]), d(&o[6..8]), e(&o[8..10]), e(&o[10..16])))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn identites() {
        let i = identifier;
        assert_eq!(i(r"\\?\hid#vid_0951&pid_1718&mi_03&col02#a&1&0&0001#{x}"), Some((0x0951, 0x1718)));
        assert_eq!(i(r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0df2#9"), Some((0x054C, 0x0DF2)));
        assert_eq!(i(r"\\?\HID#{00001812}_Dev_VID&02045E_PID&0B13_REV&0509#a"), Some((0x045E, 0x0B13)));
        assert_eq!([i("hid#vid_09&pid_1718"), i("hid#vid_0951"), i("vid"), i("")], [None; 4]);
    }
    #[test]
    fn numeros() {
        let o = [6, 0xD2, 0x7E, 0x8C, 0x8A, 0x3F, 0x27, 0x48, 0xB3, 0xAB, 0xAE, 0x9E, 0x1F, 0xAE, 0xFC, 0x6C];
        assert_eq!(guid(&o).unwrap(), "8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c");
        assert_eq!(appareil_de(r"\\?\hid#VID_1&PID_2#7&1#{g}").unwrap(), r"HID\VID_1&PID_2\7&1");
    }
}
