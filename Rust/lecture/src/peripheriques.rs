//! Les périphériques branchés : audio, vidéo et jeux (A), système (S), sorties son et micros (E), et ceux que Windows utilise en ce moment (D).
use crate::base::{etroit, ligne};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

const AUDIO: u128 = 0x4d36e96c_e325_11ce_bfc1_08002be10318;
const SYSTEME: u128 = 0x4d36e97d_e325_11ce_bfc1_08002be10318;
const SORTIES: u128 = 0xc166523c_fe0c_4a94_a586_f1a80cfbbf3e;
const ECRAN: u128 = 0x4d36e968_e325_11ce_bfc1_08002be10318;
/// Les familles où Windows range ce qu'il sait d'un appareil.
const GENERAL: u128 = 0xa45c254e_df1c_4efd_8020_67d146a850e0;
const LIEN: u128 = 0x4340a6c5_93fa_4706_972c_7b648008a5a7;
const BUS: u128 = 0x540b947e_8b40_45bc_a8a2_6a0b894cbda2;

#[derive(Clone, Debug, Default)]
struct Appareil {
    id: String,
    nom: String,
    fabricant: String,
    service: String,
    parent: String,
    /// Le nom que l'appareil se donne lui-même.
    bus: String,
    probleme: u32,
    numero_bus: i32,
    adresse: i32,
    /// 1 = désactivé, même si ça attend un redémarrage.
    config: i32,
}

pub fn lire() -> String {
    let (systeme, ecrans) = (classe(SYSTEME), classe(ECRAN));
    rediger(&classe(AUDIO), &systeme, &ecrans, &classe(SORTIES), &[actuel(eRender), actuel(eCapture)])
}
fn rediger(audio: &[Appareil], systeme: &[Appareil], ecrans: &[Appareil], sorties: &[Appareil], actuels: &[String; 2]) -> String {
    let mut texte = String::new();
    for a in audio {
        let carte = carte_du_son(a, systeme, ecrans).map_or("", |c| &c.nom);
        texte += &ligne(&[&"A", &a.id, &a.nom, &a.probleme, &a.fabricant, &a.service, &a.config, &a.bus, &carte]);
    }
    for a in systeme.iter().filter(|a| commence(&a.id, "ROOT\\")) {
        texte += &ligne(&[&"S", &a.id, &a.nom, &a.probleme, &a.fabricant, &a.service, &a.config]);
    }
    for a in sorties {
        texte += &ligne(&[&"E", &a.id, &a.nom, &a.probleme, &a.parent]);
    }
    texte += &ligne(&[&"D", &"sortie", &actuels[0]]);
    texte += &ligne(&[&"D", &"micro", &actuels[1]]);
    texte + "FIN\r\n"
}

/// Le son d'une carte graphique vient du même fabricant qu'elle. S'il y en a deux, on compare l'emplacement PCI.
fn carte_du_son<'a>(a: &Appareil, systeme: &[Appareil], ecrans: &'a [Appareil]) -> Option<&'a Appareil> {
    let marque = fabricant(&a.id).filter(|_| commence(&a.id, "HDAUDIO"))?;
    let cartes: Vec<&Appareil> = ecrans.iter().filter(|x| fabricant(&x.id).as_ref() == Some(&marque)).collect();
    if let [seule] = cartes.as_slice() {
        return Some(seule);
    }
    let controleur = systeme.iter().find(|s| s.id.to_uppercase() == a.parent.to_uppercase())?;
    cartes.into_iter().find(|x| x.numero_bus == controleur.numero_bus && x.adresse >> 16 == controleur.adresse >> 16)
}
/// `PCI\VEN_1002&DEV_744C...` ou `HDAUDIO\FUNC_01&VEN_1002...` : 1002
fn fabricant(id: &str) -> Option<String> {
    let id = id.to_uppercase();
    let i = id.find("VEN_")? + 4;
    id.get(i..i + 4).map(String::from)
}
fn commence(texte: &str, debut: &str) -> bool {
    texte.get(..debut.len()).is_some_and(|x| x.eq_ignore_ascii_case(debut))
}

// ------------------------------------------------------------ Ce que dit Windows ------

/// Les appareils de cette classe, seulement ceux qui sont branchés.
fn classe(genre: u128) -> Vec<Appareil> {
    let mut v = vec![];
    unsafe {
        let Ok(liste) = SetupDiGetClassDevsW(Some(&GUID::from_u128(genre)), None, None, DIGCF_PRESENT) else { return v };
        let liste = Owned::new(liste);
        let mut info = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        for i in 0.. {
            if SetupDiEnumDeviceInfo(*liste, i, &mut info).is_err() {
                break;
            }
            let mut id = [0u16; 400];
            if SetupDiGetDeviceInstanceIdW(*liste, &info, Some(&mut id), None).is_err() {
                continue;
            }
            let texte = |famille, numero| {
                let u: Vec<u16> = propriete(*liste, &info, famille, numero).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                etroit(&u)
            };
            let nombre = |numero| propriete(*liste, &info, GENERAL, numero).first_chunk::<4>().map_or(-1, |b| i32::from_le_bytes(*b));
            let (mut etat, mut probleme) = (CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0));
            let _ = CM_Get_DevNode_Status(&mut etat, &mut probleme, info.DevInst, 0);
            let joli = texte(GENERAL, 14);
            v.push(Appareil {
                id: etroit(&id),
                nom: if joli.is_empty() { texte(GENERAL, 2) } else { joli },
                fabricant: texte(GENERAL, 13),
                service: texte(GENERAL, 6),
                parent: texte(LIEN, 8),
                bus: texte(BUS, 4),
                probleme: probleme.0,
                numero_bus: nombre(23),
                adresse: nombre(30),
                config: nombre(12).max(0),
            });
        }
    }
    v
}
/// Vide si Windows ne sait pas.
fn propriete(liste: HDEVINFO, info: &SP_DEVINFO_DATA, famille: u128, numero: u32) -> Vec<u8> {
    let cle = DEVPROPKEY { fmtid: GUID::from_u128(famille), pid: numero };
    let (mut genre, mut utile) = (DEVPROPTYPE(0), 0);
    unsafe {
        let _ = SetupDiGetDevicePropertyW(liste, info, &cle, &mut genre, None, Some(&mut utile), 0);
        let mut b = vec![0u8; utile as usize];
        if utile == 0 || SetupDiGetDevicePropertyW(liste, info, &cle, &mut genre, Some(&mut b), None, 0).is_err() {
            return vec![];
        }
        b
    }
}

/// La sortie ou le micro choisi dans Windows, sous la forme `SWD\MMDEVAPI\{...}`. Vide s'il n'y en a pas.
fn actuel(sens: EDataFlow) -> String {
    let lire = || -> Result<String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let liste: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let id = liste.GetDefaultAudioEndpoint(sens, eMultimedia)?.GetId()?;
            let texte = String::from_utf16_lossy(id.as_wide());
            CoTaskMemFree(Some(id.0 as _));
            Ok(format!("SWD\\MMDEVAPI\\{texte}"))
        }
    };
    lire().unwrap_or_default()
}

#[cfg(test)]
mod essais {
    use super::*;
    fn un(id: &str, nom: &str) -> Appareil {
        Appareil { id: id.into(), nom: nom.into(), ..Default::default() }
    }
    fn place(id: &str, nom: &str, numero_bus: i32, adresse: i32) -> Appareil {
        Appareil { numero_bus, adresse, ..un(id, nom) }
    }
    fn son(id: &str, parent: &str) -> Appareil {
        Appareil { parent: parent.into(), ..un(id, "Audio") }
    }
    #[test]
    fn fabricants() {
        assert_eq!(fabricant("PCI\\VEN_1002&DEV_744C").as_deref(), Some("1002"));
        assert_eq!(fabricant("hdaudio\\func_01&ven_10de&dev_1").as_deref(), Some("10DE"));
        assert_eq!((fabricant("USB\\VID_1"), fabricant("PCI\\VEN_10"), fabricant("")), (None, None, None));
    }
    #[test]
    fn carte_d_un_son() {
        let nom = |a: &Appareil, s: &[Appareil], e: &[Appareil]| carte_du_son(a, s, e).map(|c| c.nom.clone());
        let amd = son("HDAUDIO\\FUNC_01&VEN_1002&DEV_1\\5&1", "pci\\b");
        let seule = [un("PCI\\VEN_1002&DEV_1", "Carte"), un("PCI\\VEN_10DE&DEV_1", "Autre")];
        // Une seule carte de cette marque : c'est elle, sans regarder l'emplacement.
        assert_eq!(nom(&amd, &[], &seule).as_deref(), Some("Carte"));
        assert_eq!(nom(&son("HDAUDIO\\FUNC_01&VEN_10EC", ""), &[], &seule), None);
        // Le même fabricant, mais pas un son de carte graphique.
        assert_eq!(nom(&son("USB\\VEN_1002", ""), &[], &seule), None);
        // Deux cartes de la même marque : celle qui est au même endroit que le contrôleur du son.
        let deux = [place("PCI\\VEN_1002&DEV_1", "Carte", 3, 0), place("PCI\\VEN_1002&DEV_2", "Puce du processeur", 9, 0x10000)];
        let systeme = [place("PCI\\A", "", 3, 1), place("PCI\\B", "", 9, 0x10001)];
        assert_eq!(nom(&amd, &systeme, &deux).as_deref(), Some("Puce du processeur"));
        assert_eq!(nom(&son(&amd.id, "PCI\\A"), &systeme, &deux).as_deref(), Some("Carte"));
        assert_eq!(nom(&son(&amd.id, "PCI\\C"), &systeme, &deux), None);
    }
    #[test]
    fn colonnes() {
        let a = Appareil { probleme: 22, fabricant: "AMD".into(), service: "Ati".into(), bus: "Nom\tdu bus".into(), config: 1, ..son("HDAUDIO\\FUNC_01&VEN_1002", "") };
        let s = Appareil { service: "Vid".into(), ..un("root\\VID\\0000", "Virtualisation") };
        let e = Appareil { parent: "USB\\X".into(), ..un("SWD\\MMDEVAPI\\{0}", "Haut-parleurs") };
        let texte = rediger(&[a], &[s, un("PCI\\B", "Contrôleur")], &[un("PCI\\VEN_1002", "Carte")], &[e], &["SWD\\MMDEVAPI\\{0}".into(), String::new()]);
        assert_eq!(
            texte,
            "A\tHDAUDIO\\FUNC_01&VEN_1002\tAudio\t22\tAMD\tAti\t1\tNom du bus\tCarte\r\nS\troot\\VID\\0000\tVirtualisation\t0\t\tVid\t0\r\nE\tSWD\\MMDEVAPI\\{0}\tHaut-parleurs\t0\tUSB\\X\r\nD\tsortie\tSWD\\MMDEVAPI\\{0}\r\nD\tmicro\t\r\nFIN\r\n"
        );
    }
    /// Les vrais appareils de ce PC, en lecture seule.
    #[test]
    fn lecture_reelle() {
        let texte = lire();
        assert!(texte.ends_with("FIN\r\n"));
        for l in texte.split_terminator("\r\n") {
            let n = l.split('\t').count();
            assert!(matches!((&l[..1], n), ("A", 9) | ("S", 7) | ("E", 5) | ("D", 3) | ("F", 1)), "{l}");
        }
    }
}
