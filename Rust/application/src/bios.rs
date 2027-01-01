//! Ce que l'onglet Mises à jour montre sans pouvoir le vérifier : le BIOS de la carte mère et Windows. Lit seulement.
use crate::pc::{self, lire_texte};
use windows::core::{w, HSTRING};
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

/// La clé de secours du disque, dans le compte Microsoft.
pub const PAGE_CLE: &str = "https://account.microsoft.com/devices/recoverykey";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CarteMere {
    marque: String,
    modele: String,
    pub bios: String,
    /// « 2026-05-14 » ; vide : illisible.
    pub date: String,
    intel: bool,
    pc: String,
    produit: String,
}
/// Ce qui ne change pas tant que le PC est allumé.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fixe {
    pub mere: CarteMere,
    pub chiffre: bool,
    pub windows: String,
}
impl Fixe {
    pub fn lire() -> Fixe {
        Fixe { mere: CarteMere::lire(), chiffre: disque_chiffre(), windows: version_windows() }
    }
}

/// PC de marque et portables : le BIOS vient de la marque du PC, et le nom de leur carte mère est un code interne.
fn page_marque(marque: &str) -> Option<&'static str> {
    let m = marque.to_lowercase();
    let debut = |v: &[&str]| v.iter().any(|x| m.starts_with(x));
    if m == "hp" || debut(&["hp ", "hp-", "hp,", "hewlett"]) {
        Some("https://support.hp.com/fr-fr/drivers")
    } else if m.contains("dell") || m.contains("alienware") {
        Some("https://www.dell.com/support")
    } else if m.contains("lenovo") {
        Some("https://pcsupport.lenovo.com")
    } else if debut(&["acer", "gateway", "packard bell"]) {
        Some("https://www.acer.com/fr-fr/support")
    } else {
        None
    }
}
/// Un morceau d'adresse.
fn echapper(s: &str) -> String {
    s.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-_.~".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect()
}
impl CarteMere {
    /// Le registre répond tout de suite ; WMI mettrait une seconde.
    fn lire() -> CarteMere {
        let un = |n: &str| lire_texte("HKLM:\\HARDWARE\\DESCRIPTION\\System\\BIOS", n).trim().to_string();
        let (pc, produit, version) = (un("SystemManufacturer"), un("SystemProductName"), un("SystemVersion"));
        // Lenovo met un code à la place du nom.
        let produit = if pc.eq_ignore_ascii_case("LENOVO") && !version.is_empty() { format!("{version} ({produit})") } else { produit };
        CarteMere { marque: un("BaseBoardManufacturer"), modele: un("BaseBoardProduct"), bios: un("BIOSVersion"), date: date_bios(&un("BIOSReleaseDate")), intel: lire_texte("HKLM:\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "VendorIdentifier") == "GenuineIntel", pc, produit }
    }
    /// Beaucoup de PC montés à la main ne disent pas leur nom.
    fn nommee(&self) -> bool {
        let s = format!("{} {}", self.pc, self.produit).to_lowercase();
        !self.produit.is_empty() && !["to be filled", "system manufacturer", "system product", "default string", "o.e.m", "not applicable"].iter().any(|x| s.contains(x))
    }
    fn portable_msi(&self) -> bool {
        let m = self.modele.to_uppercase();
        m.strip_prefix("MS-").is_some_and(|x| !x.is_empty() && x.chars().all(|c| c.is_alphanumeric() || c == '_'))
    }
    /// Le nom à chercher sur le site du fabricant.
    pub fn nom(&self) -> String {
        if self.nommee() && (self.portable_msi() || page_marque(&self.marque).is_some()) {
            return format!("{} {}", self.pc, self.produit);
        }
        format!("{} {}", self.marque, self.modele).trim().to_string()
    }
    /// ASRock, MSI et Gigabyte refusent la lecture par un programme : on ouvre la bonne page, et la comparaison se fait à l'œil.
    pub fn page(&self) -> String {
        let (m, modele) = (self.marque.to_lowercase(), &self.modele);
        if let Some(p) = page_marque(&self.marque) {
            return p.into();
        }
        if self.portable_msi() {
            return "https://www.msi.com/support".into();
        }
        if m.contains("asrock") {
            return format!("https://www.asrock.com/mb/{}/{}/index.asp#BIOS", if self.intel { "Intel" } else { "AMD" }, echapper(&modele.replace('/', "")));
        }
        if m.contains("asus") {
            return format!("https://www.asus.com/supportonly/{}/helpdesk_bios/", echapper(modele));
        }
        if m.contains("micro-star") || m.contains("msi") {
            // « B650 TOMAHAWK WIFI (MS-7D75) » : la parenthèse n'est pas dans l'adresse.
            let nom = match (modele.find('('), modele.rfind(')')) {
                (Some(a), Some(b)) if a < b => format!("{}{}", modele[..a].trim_end(), &modele[b + 1..]),
                _ => modele.clone(),
            };
            return format!("https://www.msi.com/Motherboard/{}/support#bios", echapper(&nom.split_whitespace().collect::<Vec<_>>().join("-")));
        }
        if m.contains("gigabyte") {
            return format!("https://www.gigabyte.com/Search?kw={}", echapper(modele));
        }
        let nom = if self.nommee() { format!("{} {}", self.pc, self.produit) } else { format!("{} {modele}", self.marque) };
        format!("https://www.google.com/search?q={}", echapper(&format!("{nom} BIOS")))
    }
}
/// « 05/14/2026 » → « 2026-05-14 »
fn date_bios(s: &str) -> String {
    let v: Vec<&str> = s.split('/').collect();
    let bon = v.len() == 3 && v[0].len() == 2 && v[1].len() == 2 && v[2].len() == 4 && v.iter().all(|x| x.bytes().all(|c| c.is_ascii_digit()));
    if bon { format!("{}-{}-{}", v[2], v[0], v[1]) } else { String::new() }
}
/// BitLocker protège le disque de Windows, ou est en train de le faire.
fn disque_chiffre() -> bool {
    pc::com();
    let f = || -> windows::core::Result<i32> {
        unsafe {
            let d: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()))), None)?;
            let mut cle = Default::default();
            windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName(w!("System.Volume.BitLockerProtection"), &mut cle)?;
            d.GetInt32(&cle)
        }
    };
    // 1 actif, 3 en cours, 5 suspendu, 6 verrouillé.
    matches!(f(), Ok(1 | 3 | 5 | 6))
}
fn version_windows() -> String {
    const V: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build = lire_texte(V, "CurrentBuild");
    format!("Windows {} {} ({build}.{})", if build.parse::<u32>().unwrap_or(0) >= 22000 { 11 } else { 10 }, lire_texte(V, "DisplayVersion"), pc::lire_nombre(V, "UBR").unwrap_or(0))
}

#[cfg(test)]
mod essais {
    use super::*;
    fn c(marque: &str, modele: &str, pc: &str, produit: &str) -> CarteMere {
        CarteMere { marque: marque.into(), modele: modele.into(), pc: pc.into(), produit: produit.into(), ..Default::default() }
    }
    #[test]
    fn pages_des_bios() {
        let a = c("ASRock", "B650M Pro RS/M.2", "To Be Filled By O.E.M.", "To Be Filled By O.E.M.");
        assert_eq!((a.nom().as_str(), a.page().as_str()), ("ASRock B650M Pro RS/M.2", "https://www.asrock.com/mb/AMD/B650M%20Pro%20RSM.2/index.asp#BIOS"));
        assert_eq!(CarteMere { intel: true, ..c("ASRock", "Z790", "", "") }.page(), "https://www.asrock.com/mb/Intel/Z790/index.asp#BIOS");
        assert_eq!(c("Micro-Star International Co., Ltd.", "MAG B650 TOMAHAWK WIFI (MS-7D75)", "", "").page(), "https://www.msi.com/Motherboard/MAG-B650-TOMAHAWK-WIFI/support#bios");
        assert_eq!(c("ASUSTeK COMPUTER INC.", "ROG STRIX B650-A", "", "").page(), "https://www.asus.com/supportonly/ROG%20STRIX%20B650-A/helpdesk_bios/");
        assert_eq!(c("Gigabyte Technology Co., Ltd.", "B550 AORUS", "", "").page(), "https://www.gigabyte.com/Search?kw=B550%20AORUS");
        let hp = c("HP", "8A4F", "HP", "OMEN by HP");
        assert_eq!((hp.nom().as_str(), hp.page().as_str()), ("HP OMEN by HP", "https://support.hp.com/fr-fr/drivers"));
        let msi = c("Micro-Star International Co., Ltd.", "MS-17K2", "Micro-Star International Co., Ltd.", "GP76 Leopard");
        assert_eq!((msi.nom().ends_with("GP76 Leopard"), msi.page().as_str()), (true, "https://www.msi.com/support"));
        assert_eq!(c("Truc", "X1", "Truc", "Mini PC").page(), "https://www.google.com/search?q=Truc%20Mini%20PC%20BIOS");
        assert_eq!((date_bios("05/14/2026"), date_bios("14 mai")), ("2026-05-14".into(), String::new()));
    }
    #[test]
    fn ce_pc() {
        let f = Fixe::lire();
        assert!(f.windows.starts_with("Windows 1") && f.windows.ends_with(')') && f.mere.page().starts_with("https://"));
    }
}
