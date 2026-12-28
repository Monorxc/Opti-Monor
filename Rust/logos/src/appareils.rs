//! La batterie lue directement auprès des appareils, sans le logiciel de leur marque. Rien n'est jamais réglé : on pose deux questions aux casques HyperX (niveau, charge) et on écoute le reste.
//!   Casques HyperX : messages décrits par github.com/auto94/HyperX-Cloud-2-Battery-Monitor et github.com/LennardKittner/HyperHeadset
//!   PlayStation    : la batterie est dans les messages que la manette envoie déjà
//!   Xbox           : XInput, quatre niveaux seulement
//!   Bluetooth      : le niveau que Windows affiche dans ses Paramètres
use crate::base::{large, p, plusieurs};
use crate::hid::{self, propriete, Fiche, Parler};
use crate::sources::{genre_de, Batterie};
use std::time::Duration;
use windows::core::{s, w, GUID};
use windows::Win32::Devices::DeviceAndDriverInstallation::{CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW, CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT, CR_SUCCESS};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

// ------------------------------------------------------------------ Casques HyperX ------

pub struct Casque {
    pub nom: &'static str,
    pub vendeur: u16,
    pub produits: &'static [u16],
    pub question: &'static [u8],
    /// Où écrire le numéro de la question.
    pub place: usize,
    pub debut: &'static [u8],
    pub place_reponse: usize,
    /// Le numéro de la question, puis celui des annonces spontanées.
    pub niveau: &'static [u8],
    pub charge: &'static [u8],
    pub octet_niveau: usize,
    pub octet_charge: usize,
    pub prelecture: bool,
}
pub const MODELES: [Casque; 5] = [
    Casque { nom: "HyperX Cloud II Wireless", vendeur: 0x0951, produits: &[0x1718], question: &[6, 0, 2, 0, 0x9A, 0, 0, 0x68, 0x4A, 0x8E, 0x0A, 0, 0, 0, 0xBB, 0], place: 15, debut: &[0x0B, 0, 0xBB], place_reponse: 3, niveau: &[2], charge: &[3], octet_niveau: 7, octet_charge: 4, prelecture: true },
    Casque { nom: "HyperX Cloud II Wireless", vendeur: 0x03F0, produits: &[0x1718, 0x018B, 0x0D93, 0x0696], question: &[6, 0xFF, 0xBB, 0], place: 3, debut: &[6, 0xFF, 0xBB], place_reponse: 3, niveau: &[2], charge: &[3], octet_niveau: 7, octet_charge: 4, prelecture: false },
    // Et Cloud II Core.
    Casque { nom: "HyperX Cloud III Wireless", vendeur: 0x03F0, produits: &[0x05B7, 0x0C9D, 0x069F, 0x0995], question: &[0x66, 0], place: 1, debut: &[0x66], place_reponse: 1, niveau: &[0x89, 0x0D], charge: &[0x8A, 0x0C], octet_niveau: 4, octet_charge: 2, prelecture: false },
    Casque { nom: "HyperX Cloud Alpha Wireless", vendeur: 0x03F0, produits: &[0x1743, 0x1765, 0x098D], question: &[0x21, 0xBB, 0], place: 2, debut: &[0x21, 0xBB], place_reponse: 2, niveau: &[0x0B, 0x25], charge: &[0x0C, 0x26], octet_niveau: 3, octet_charge: 3, prelecture: false },
    Casque { nom: "HyperX Cloud III S Wireless", vendeur: 0x03F0, produits: &[0x06BE, 0x02CC], question: &[0x0C, 2, 3, 1, 0, 0], place: 5, debut: &[0x0C], place_reponse: 5, niveau: &[6], charge: &[0x48], octet_niveau: 6, octet_charge: 6, prelecture: false },
];
impl Casque {
    fn est(&self, vendeur: u16, produit: u16) -> bool {
        self.vendeur == vendeur && self.produits.contains(&produit)
    }
    fn question_pour(&self, numero: u8) -> Vec<u8> {
        let mut q = self.question.to_vec();
        q[self.place] = numero;
        q
    }
    fn est_reponse(&self, numeros: &[u8], r: &[u8]) -> bool {
        r.len() > self.octet_niveau.max(self.place_reponse) && r.starts_with(self.debut) && numeros.contains(&r[self.place_reponse])
    }
    /// État de charge : 0 non, 1 en charge, 2 pleine. Casque éteint : niveau 0, ou impossible.
    fn decoder(&self, nom: &str, niveau: Option<&[u8]>, charge: Option<&[u8]>) -> Option<Batterie> {
        let (pourcent, etat) = (niveau?[self.octet_niveau], charge.map_or(0, |c| c[self.octet_charge]));
        if pourcent > 100 || pourcent == 0 && etat != 1 {
            return None;
        }
        let nom = if nom.to_lowercase().starts_with("hyperx") { nom } else { self.nom };
        Some(Batterie { nom: nom.into(), genre: "casque".into(), source: "Opti Monor", pourcent: pourcent as i32, charge: etat == 1 || etat == 2, ..Default::default() })
    }
}
/// Lus ici : les pilotes de Battery Hub n'y touchent pas.
pub fn connu(vendeur: u16, produit: u16) -> bool {
    MODELES.iter().any(|m| m.est(vendeur, produit)) || nom_manette(vendeur, produit).is_some()
}
pub fn casques() -> Vec<Batterie> {
    let mut fiches = hid::chercher(|v, p| MODELES.iter().any(|m| m.est(v, p)));
    let mut v = vec![];
    while let Some(premier) = fiches.first().map(|f| (f.vendeur, f.produit)) {
        // Les parties du même casque : la première qui répond suffit.
        let (siennes, autres): (Vec<Fiche>, Vec<Fiche>) = fiches.into_iter().partition(|f| (f.vendeur, f.produit) == premier);
        fiches = autres;
        let Some(c) = MODELES.iter().find(|m| m.est(premier.0, premier.1)) else { continue };
        v.extend(siennes.iter().filter(|h| h.page >= 0xFF00 && h.sortie >= c.question.len()).find_map(|h| {
            let r = h.demander(&[c.question_pour(c.niveau[0]), c.question_pour(c.charge[0])], |i, x| c.est_reponse(if i == 0 { c.niveau } else { c.charge }, x), c.prelecture);
            c.decoder(&h.nom, r[0].as_deref(), r[1].as_deref())
        }));
    }
    v
}

// ------------------------------------------------------------- Manettes PlayStation ------

const MANETTES: [(u16, &str); 4] = [(0x0CE6, "Manette DualSense"), (0x0DF2, "Manette DualSense Edge"), (0x05C4, "Manette DualShock 4"), (0x09CC, "Manette DualShock 4")];
pub fn nom_manette(vendeur: u16, produit: u16) -> Option<&'static str> {
    MANETTES.iter().find(|m| vendeur == 0x054C && m.0 == produit).map(|m| m.1)
}
fn decoder_manette(produit: u16, r: &[u8]) -> Option<Batterie> {
    let ancienne = produit == 0x05C4 || produit == 0x09CC;
    let usb = r.len() == 64 && r[0] == 1;
    let sans_fil = r.len() >= 78 && r[0] == if ancienne { 0x11 } else { 0x31 };
    if !usb && !sans_fil {
        return None; // message court du Bluetooth : la batterie n'y est pas
    }
    let octet = r[match (ancienne, usb) {
        (true, true) => 30,
        (true, false) => 32,
        (false, true) => 53,
        (false, false) => 54,
    }];
    let (niveau, etat) = (octet as i32 & 15, octet >> 4);
    if !ancienne && etat > 2 {
        return None; // trop chaud, ou erreur
    }
    let charge = if ancienne { etat & 1 == 1 } else { etat > 0 };
    let pourcent = if niveau >= 10 || !ancienne && etat == 2 { 100 } else { niveau * 10 + 5 };
    Some(Batterie { nom: nom_manette(0x054C, produit)?.into(), genre: "manette".into(), source: "Opti Monor", pourcent, charge, ..Default::default() })
}
pub fn playstation() -> Vec<Batterie> {
    let ecouter = |h: &Fiche| decoder_manette(h.produit, &h.converser(false)?.recevoir(Duration::from_millis(400))?);
    hid::chercher(|v, p| nom_manette(v, p).is_some()).iter().filter(|h| h.page == 1 && h.usage == 5).filter_map(ecouter).collect()
}

// -------------------------------------------------------------------- Manettes Xbox ------

pub fn xbox() -> Vec<Batterie> {
    type Demander = unsafe extern "system" fn(u32, u8, *mut [u8; 2]) -> u32;
    static FONCTION: std::sync::OnceLock<Option<Demander>> = std::sync::OnceLock::new();
    // Demandée à Windows au besoin : le programme s'ouvre même s'il ne l'a pas.
    let f = FONCTION.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(m, s!("XInputGetBatteryInformation")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Demander>(f))
    });
    let Some(demander) = f else { return vec![] };
    (0..4)
        .filter_map(|i| {
            let mut pile = [0u8; 2]; // sa sorte, son niveau
            // 2 et 3 : piles ou batterie.
            if unsafe { demander(i, 0, &mut pile) } != 0 || !matches!(pile[0], 2 | 3) {
                return None;
            }
            let pourcent = *[5, 25, 60, 100].get(pile[1] as usize)?;
            Some(Batterie { nom: if i == 0 { "Manette Xbox".into() } else { format!("Manette Xbox {}", i + 1) }, genre: "manette".into(), source: "Windows", pourcent, environ: true, ..Default::default() })
        })
        .collect()
}

// ---------------------------------------------------------- Bluetooth, vu par Windows ------

const NIVEAU: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
const CONNECTE: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };
pub const NOM: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 14 };

/// Un casque apparaît plusieurs fois (musique, appels...), avec la même adresse à la fin de son identifiant.
pub fn adresse_de(id: &str) -> Option<String> {
    let id = id.to_ascii_uppercase();
    let hexa = |s: &str| s.bytes().all(|c| c.is_ascii_hexdigit());
    let sans = id.len().checked_sub(10).and_then(|n| id.get(n..)).filter(|f| f.starts_with("_C") && hexa(&f[2..])).map_or(id.as_str(), |f| &id[..id.len() - f.len()]);
    [sans, &id].iter().find_map(|s| s.len().checked_sub(12).and_then(|n| s.get(n..)).filter(|a| hexa(a)).map(str::to_string))
}
pub fn nom_bluetooth(nom: &str) -> String {
    let bas = nom.to_lowercase();
    const FINS: [&str; 6] = ["hands-free ag audio", "hands-free audio", "hands-free ag", "hands-free", "avrcp transport", "stereo"];
    // La mise en minuscules garde la longueur de ces mots-là ; ailleurs, on coupe seulement si c'est une vraie limite de lettre.
    FINS.iter().find(|f| bas.ends_with(**f)).and_then(|f| nom.get(..nom.len().checked_sub(f.len())?)).unwrap_or(nom).trim().to_string()
}
pub fn texte_de(o: &[u8]) -> String {
    crate::base::etroit(&o.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
}
/// Les appareils présents de cette famille.
pub fn presents(famille: &str) -> Vec<String> {
    let options = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    let f = large(famille);
    unsafe {
        let mut n = 0;
        if CM_Get_Device_ID_List_SizeW(&mut n, p(&f), options) != CR_SUCCESS || n < 2 {
            return vec![];
        }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_ID_ListW(p(&f), &mut b, options) == CR_SUCCESS { plusieurs(&b) } else { vec![] }
    }
}
pub fn bluetooth() -> Vec<Batterie> {
    let mut connectes = vec![];
    let mut lues: Vec<(String, Batterie)> = vec![];
    for id in ["BTHLE", "BTHENUM"].iter().flat_map(|f| presents(f)) {
        let Some((adresse, noeud)) = adresse_de(&id).zip(hid::noeud(&id)) else { continue };
        if propriete(noeud, &CONNECTE).is_some_and(|c| c[0] != 0) {
            connectes.push(adresse.clone());
        }
        let Some(niveau) = propriete(noeud, &NIVEAU).map(|n| n[0]).filter(|n| *n <= 100) else { continue };
        if lues.iter().any(|l| l.0 == adresse) {
            continue;
        }
        let nom = propriete(noeud, &NOM).map_or("Appareil Bluetooth".into(), |n| nom_bluetooth(&texte_de(&n)));
        lues.push((adresse, Batterie { genre: genre_de(&nom).into(), nom, source: "Windows", pourcent: niveau as i32, ..Default::default() }));
    }
    // Débranché, Windows garde l'ancien niveau : on ne le montre pas.
    lues.into_iter().filter(|l| connectes.contains(&l.0)).map(|l| l.1).collect()
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Seulement écouter : rien n'est envoyé.
    #[test]
    #[ignore]
    fn vraie_manette() {
        for h in hid::chercher(|v, p| nom_manette(v, p).is_some()).iter().filter(|h| h.page == 1 && h.usage == 5) {
            for _ in 0..3 {
                let r = h.converser(false).and_then(|mut c| c.recevoir(Duration::from_millis(400))).unwrap_or_default();
                println!("{:04X} {} octets, état {:02X?}", h.produit, r.len(), r.get(50..60));
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    }
    #[test]
    fn casques_connus() {
        let c = &MODELES[0];
        assert_eq!(c.question_pour(3)[14..], [0xBB, 3]);
        let r = |niveau: u8| [&[0x0Bu8, 0, 0xBB, 2, 0, 0, 0, niveau][..], &[0; 12]].concat();
        assert!(c.est_reponse(c.niveau, &r(80)) && !c.est_reponse(c.charge, &r(80)) && !c.est_reponse(c.niveau, &[0x0B, 0, 0xBB, 2]));
        let charge = [0x0B, 0, 0xBB, 3, 1, 0, 0, 0];
        let b = c.decoder("Autre", Some(&r(80)), Some(&charge)).unwrap();
        assert_eq!((b.nom.as_str(), b.pourcent, b.charge), ("HyperX Cloud II Wireless", 80, true));
        assert!(c.decoder("", Some(&r(0)), None).is_none() && c.decoder("", Some(&r(101)), None).is_none() && c.decoder("", None, None).is_none());
        assert_eq!(c.decoder("", Some(&r(0)), Some(&charge)).unwrap().pourcent, 0, "vide mais en charge");
        assert!(connu(0x054C, 0x0DF2) && connu(0x03F0, 0x1743) && !connu(0x046D, 0xC547));
    }
    #[test]
    fn manettes_playstation() {
        let mut usb = [0u8; 64];
        (usb[0], usb[53]) = (1, 0x18);
        let b = decoder_manette(0x0DF2, &usb).unwrap();
        assert_eq!((b.nom.as_str(), b.pourcent, b.charge), ("Manette DualSense Edge", 85, true));
        let mut air = [0u8; 78];
        (air[0], air[54]) = (0x31, 0x03);
        let b = decoder_manette(0x0CE6, &air).unwrap();
        assert_eq!((b.pourcent, b.charge), (35, false));
        air[54] = 0x20;
        assert_eq!(decoder_manette(0x0CE6, &air).unwrap().pourcent, 100, "pleine");
        air[54] = 0xB0;
        assert!(decoder_manette(0x0CE6, &air).is_none() && decoder_manette(0x0CE6, &[1; 10]).is_none());
        (air[0], air[32]) = (0x11, 0x1A);
        let b = decoder_manette(0x09CC, &air).unwrap();
        assert_eq!((b.pourcent, b.charge), (100, true));
    }
    #[test]
    fn noms_bluetooth() {
        assert_eq!(adresse_de(r"BTHENUM\{0000111E}_LOCALMFG&000F\7&1&0&AC80FB12AB34_C00000000").unwrap(), "AC80FB12AB34");
        assert_eq!(adresse_de(r"BTHLE\DEV_ac80fb12ab34\7&2").as_deref(), None);
        assert_eq!(adresse_de(r"BTHLE\Dev_ac80fb12ab34").unwrap(), "AC80FB12AB34");
        assert_eq!(["WH-1000XM4 Hands-Free AG Audio", "Buds Stereo", "Écouteurs Hands-free", "Stéréo", "AirPods"].map(nom_bluetooth), ["WH-1000XM4", "Buds", "Écouteurs", "Stéréo", "AirPods"]);
    }
}
