//! Ce PC, vu par les conseils : processeur, mémoire, cartes graphiques, BIOS et protections. Lecture seule, sans droits administrateur. Même lecture que Read-EtatPc de la 1.11.3.
use crate::donnees::{liste, mot};
use crate::gpu::{self, Branchee};
use crate::pc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Barrette {
    pub reference: String,
    /// En MHz : sa vitesse de base, et celle de maintenant.
    pub base: i64,
    pub actuelle: i64,
}
/// La carte mère et son BIOS.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bios {
    pub marque: String,
    pub modele: String,
    pub version: String,
    pub date: Option<i64>,
}
impl Bios {
    pub fn carte(&self) -> String {
        format!("{} {}", self.marque, self.modele).trim().into()
    }
}
/// Partagé par `Etat::poser` : `e.lu::<EtatPc>()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EtatPc {
    pub processeur: String,
    pub intel: bool,
    pub barrettes: Vec<Barrette>,
    pub cartes: Vec<Branchee>,
    pub hags_possible: bool,
    pub hags: bool,
    /// L'intégrité de la mémoire est active.
    pub noyau: bool,
    pub uefi: bool,
    pub secure_boot: bool,
    pub bios: Bios,
    /// Le disque de Windows est chiffré par BitLocker.
    pub chiffre: bool,
}

const PROCESSEUR: &str = "HKLM:\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0";
const BIOS: &str = "HKLM:\\HARDWARE\\DESCRIPTION\\System\\BIOS";
const SECURE_BOOT: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Control\\SecureBoot\\State";

/// Une demi-seconde environ : à faire à part.
pub fn lire() -> EtatPc {
    std::thread::scope(|s| {
        let barrettes = s.spawn(barrettes);
        let noyau = s.spawn(|| {
            let v = pc::wmi("ROOT\\Microsoft\\Windows\\DeviceGuard", "SELECT SecurityServicesRunning FROM Win32_DeviceGuard").unwrap_or_default();
            // 2 : intégrité de la mémoire.
            v.first().is_some_and(|x| liste(&x["SecurityServicesRunning"]).iter().any(|n| n.as_i64() == Some(2)))
        });
        let chiffre = s.spawn(chiffre);
        let cartes = s.spawn(gpu::lire);
        let secure_boot = pc::lire_nombre(SECURE_BOOT, "UEFISecureBootEnabled");
        let m = cartes.join().unwrap_or_default();
        EtatPc {
            processeur: pc::lire_texte(PROCESSEUR, "ProcessorNameString").split_whitespace().collect::<Vec<_>>().join(" "),
            intel: pc::lire_texte(PROCESSEUR, "VendorIdentifier") == "GenuineIntel",
            barrettes: barrettes.join().unwrap_or_default(),
            cartes: m.cartes,
            hags_possible: m.hags_possible,
            hags: m.hags,
            noyau: noyau.join().unwrap_or_default(),
            uefi: secure_boot.is_some() || std::env::var("firmware_type").is_ok_and(|x| x.eq_ignore_ascii_case("UEFI")),
            secure_boot: secure_boot == Some(1),
            bios: bios(),
            chiffre: chiffre.join().unwrap_or_default(),
        }
    })
}
/// Le registre répond tout de suite ; Win32_BaseBoard mettrait une seconde.
fn bios() -> Bios {
    let un = |n: &str| pc::lire_texte(BIOS, n).trim().to_string();
    // « 04/18/2024 » : toujours mois, jour, année.
    let date = un("BIOSReleaseDate");
    let d: Vec<&str> = date.split('/').collect();
    let date = if let [m, j, a] = d[..] { crate::dates::lire(&format!("{a}-{m}-{j}T00:00:00")) } else { None };
    Bios { marque: un("BaseBoardManufacturer"), modele: un("BaseBoardProduct"), version: un("BIOSVersion"), date }
}
fn barrettes() -> Vec<Barrette> {
    let v = pc::wmi("ROOT\\CIMV2", "SELECT PartNumber, Speed, ConfiguredClockSpeed, SMBIOSMemoryType FROM Win32_PhysicalMemory").unwrap_or_default();
    v.iter()
        .map(|x| {
            let n = |k: &str| x.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
            let genre = n("SMBIOSMemoryType");
            Barrette { reference: x.get("PartNumber").map(mot).unwrap_or_default().trim().into(), base: vitesse(n("Speed"), genre), actuelle: vitesse(n("ConfiguredClockSpeed"), genre) }
        })
        .collect()
}
/// L'Explorateur sait si le disque est chiffré, sans droits administrateur : 1 actif, 3 en cours, 5 suspendu, 6 verrouillé.
fn chiffre() -> bool {
    use windows::core::{w, HSTRING};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
    use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let lire = || -> windows::core::Result<i32> {
            let disque: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(pc::etendre("%SystemDrive%") + "\\"), None)?;
            let mut cle = Default::default();
            PSGetPropertyKeyFromName(w!("System.Volume.BitLockerProtection"), &mut cle)?;
            disque.GetInt32(&cle)
        };
        let v = lire();
        if com.is_ok() {
            CoUninitialize();
        }
        v.is_ok_and(|v| [1, 3, 5, 6].contains(&v))
    }
}

/// Le numéro de Windows : « 26200 ».
pub fn build() -> String {
    pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber")
}

/// Certains BIOS notent la fréquence réelle, moitié moins que la vitesse écrite sur la boîte. Une DDR4 (26) à 1600 ou une DDR5 (34) à 3000, ça n'existe pas.
fn vitesse(n: i64, genre: i64) -> i64 {
    if (genre == 26 && n < 2100) || (genre == 34 && n <= 3200) { 2 * n } else { n }
}
/// La vitesse que le fabricant annonce, lue dans la référence : CMH32GX5M2B6000Z30, F5-6000J3038F16G, KF560C30-16.
pub fn vitesse_annoncee(reference: &str) -> Option<i64> {
    let r: Vec<char> = reference.to_uppercase().chars().collect();
    let chiffre = |i: usize| r.get(i).is_some_and(|c| c.is_ascii_digit());
    let nombre = |a: usize, b: usize| r[a..b].iter().collect::<String>().parse::<i64>().ok();
    // Crucial colle d'autres chiffres à la vitesse : CT16G4DFD8266 est une 2666.
    if r.starts_with(&['C', 'T']) && chiffre(2) {
        return None;
    }
    if r.starts_with(&['K', 'F']) && matches!(r.get(2), Some('3'..='5')) && chiffre(3) && chiffre(4) && matches!(r.get(5), Some('C' | 'S')) {
        return nombre(3, 5).map(|n| n * 100);
    }
    (0..r.len().saturating_sub(3)).find_map(|i| {
        let seul = (i == 0 || !chiffre(i - 1)) && (i..i + 4).all(chiffre) && !chiffre(i + 4);
        nombre(i, i + 4).filter(|n| seul && *n >= 2000 && [0, 33, 66].contains(&(n % 100)))
    })
}
/// Une puce graphique dans le processeur, pas une vraie carte.
pub fn carte_integree(nom: &str) -> bool {
    let n = nom.to_lowercase();
    let radeon = n.match_indices("radeon").any(|(i, m)| {
        let r = n[i + m.len()..].trim_start_matches("(tm)");
        let Some(r) = r.strip_prefix(' ') else { return false };
        let o = r.as_bytes();
        if o.len() >= 4 && o[..3].iter().all(u8::is_ascii_digit) && o[3] == b'm' {
            return true;
        }
        let r = r.strip_prefix("rx ").unwrap_or(r);
        let r = r.strip_prefix("vega ").map_or(r, |x| x.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start());
        r.starts_with("graphics")
    });
    radeon || ["hd graphics", "iris", "intel(r) graphics", "intel(r) arc(tm) graphics"].iter().any(|x| n.contains(x))
}
/// `serie` : 5 pour un Ryzen 5000, etc. ; rien avant les 5000 ni chez Intel. `bride` : un X3D dont la fréquence est bloquée d'usine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ryzen {
    pub serie: Option<u8>,
    pub x3d: bool,
    pub bride: bool,
}
pub fn ryzen(processeur: &str) -> Ryzen {
    let p = processeur.to_lowercase();
    let serie = p.match_indices("ryzen ").find_map(|(i, m)| {
        let r = p[i + m.len()..].strip_prefix(|c: char| c.is_ascii_digit())?.strip_prefix(' ')?;
        let r = r.strip_prefix("pro ").unwrap_or(r).as_bytes();
        (r.len() >= 4 && matches!(r[0], b'5'..=b'9') && r[1..4].iter().all(u8::is_ascii_digit)).then(|| r[0] - b'0')
    });
    let x3d = p.contains("x3d");
    Ryzen { serie, x3d, bride: x3d && serie.is_some_and(|s| s <= 7) }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn memoire() {
        let v = ["CMH32GX5M2B6000Z30", "F5-6000J3038F16G", "F4-3600C16-16GTZNC", "KF560C30-16", "KF436C17BB/8", "CT16G4DFRA32A", "CT16G4DFD8266", ""].map(vitesse_annoncee);
        assert_eq!(v, [Some(6000), Some(6000), Some(3600), Some(6000), Some(3600), None, None, None]);
        assert_eq!([(1600, 26), (3200, 26), (3000, 34), (4800, 34), (3600, 34), (1600, 24), (0, 0)].map(|(a, b)| vitesse(a, b)), [3200, 3200, 6000, 4800, 3600, 1600, 0]);
    }
    #[test]
    fn puces() {
        for n in ["AMD Radeon(TM) Graphics", "AMD Radeon 780M Graphics", "AMD Radeon(TM) RX Vega 11 Graphics", "Intel(R) UHD Graphics 770", "Intel(R) Iris(R) Xe Graphics", "Intel(R) Arc(TM) Graphics"] {
            assert!(carte_integree(n), "{n}");
        }
        for n in ["AMD Radeon RX 7900 XTX", "AMD Radeon RX 6700M", "NVIDIA GeForce RTX 4070", "Intel(R) Arc(TM) A770 Graphics"] {
            assert!(!carte_integree(n), "{n}");
        }
        let r = |p: &str| {
            let r = ryzen(p);
            (r.serie, r.x3d, r.bride)
        };
        assert_eq!(r("AMD Ryzen 7 7800X3D 8-Core Processor"), (Some(7), true, true));
        assert_eq!(r("AMD Ryzen 7 9800X3D 8-Core Processor"), (Some(9), true, false));
        assert_eq!(r("AMD Ryzen 5 PRO 5650G"), (Some(5), false, false));
        assert_eq!(r("AMD Ryzen 5 3600 6-Core Processor"), (None, false, false));
        assert_eq!(r("Intel(R) Core(TM) i7-14700K"), (None, false, false));
    }
    #[test]
    fn ce_pc() {
        let debut = std::time::Instant::now();
        let e = lire();
        println!("{:?} en {:?}", e, debut.elapsed());
        assert!(!e.processeur.is_empty() && !e.barrettes.is_empty() && e.bios.date.is_some());
        // Une machine virtuelle, comme celles de GitHub, n'a pas de carte graphique.
        assert!(!e.cartes.is_empty() || e.bios.modele.contains("Virtual"));
    }
}
