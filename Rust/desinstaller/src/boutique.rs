//! Les applications du Store de ce compte. Windows les retire lui-même, avec leurs réglages : il n'y a pas de restes à chercher.
use crate::dire;
use crate::programmes::{Moyen, Nature, Programme};
use std::path::PathBuf;
use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::PackageManager;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows_core::{Result, HSTRING};

pub const PREFIXE: &str = "Store\\";

/// À part : Windows met un moment à répondre.
pub fn lire() -> std::result::Result<Vec<Programme>, String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let f = || -> Result<Vec<Programme>> {
        // Un compte vide : celui qui est ouvert. Pas besoin de droits.
        let v = PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?;
        Ok(v.into_iter().filter_map(|p| une(&p).ok().flatten()).collect())
    };
    let mut v = f().map_err(dire)?;
    crate::programmes::ranger(&mut v);
    Ok(v)
}
/// Celles dont Windows ou les autres applications ont besoin, même si Windows laisse parfois les retirer.
fn nature(nom: &str) -> Nature {
    let n = nom.to_lowercase();
    let windows = ["microsoft.sechealthui", "microsoft.desktopappinstaller", "microsoft.windowsstore", "microsoft.storepurchaseapp", "microsoft.microsoftedge", "microsoft.languageexperiencepack", "microsoftwindows.", "windows.", "microsoft.windows.shell", "microsoft.windows.cloud", "microsoft.windows.start", "microsoft.accountscontrol", "microsoft.aad"];
    let partage = ["microsoft.gamingservices", "microsoft.xboxidentityprovider", "microsoft.xbox.tcui", "microsoft.winappruntime", "microsoftcorporationii.winappruntime", "microsoft.windowsappruntime", "microsoft.vclibs", "microsoft.ui.xaml", "microsoft.net.native"];
    if windows.iter().any(|x| n.starts_with(x)) {
        Nature::Windows
    } else if partage.iter().any(|x| n.starts_with(x)) || n.contains("extension") {
        Nature::Partage
    } else {
        Nature::Normal
    }
}
/// `None` : un morceau de Windows, ou un fichier commun à plusieurs applications.
fn une(p: &Package) -> Result<Option<Programme>> {
    if p.IsFramework()? || p.IsResourcePackage()? || p.IsBundle()? || p.IsOptional().unwrap_or(false) || p.SignatureKind()? == PackageSignatureKind::System {
        return Ok(None);
    }
    // Sans entrée dans le menu Démarrer, ce n'est pas une application que la personne connaît.
    let entrees = p.GetAppListEntries()?;
    if entrees.Size()? == 0 {
        return Ok(None);
    }
    let id = p.Id()?;
    let complet = id.FullName()?.to_string();
    let v = id.Version()?;
    let nom = p.DisplayName()?.to_string();
    if nom.is_empty() || nom.starts_with("ms-resource:") {
        return Ok(None);
    }
    let date = p.InstalledDate().ok().map(|d| crate::programmes::jour_de(crate::dossiers::secondes(d.UniversalTime as u64)));
    Ok(Some(Programme {
        cle: format!("{PREFIXE}{complet}"),
        nom,
        editeur: p.PublisherDisplayName().map(|s| s.to_string()).unwrap_or_default(),
        version: format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision),
        date,
        octets: None,
        dossier: p.InstalledPath().ok().map(|s| PathBuf::from(s.to_string())),
        icone: entrees.GetAt(0).and_then(|e| e.AppUserModelId()).map(|i| format!("shell:AppsFolder\\{i}")).unwrap_or_default(),
        moyen: Moyen::Boutique(complet),
        nature: nature(&id.Name()?.to_string()),
        garde: false,
    }))
}
/// Encore installée pour ce compte.
pub fn presente(complet: &str) -> bool {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    PackageManager::new().and_then(|m| m.FindPackageByUserSecurityIdPackageFullName(&HSTRING::new(), &HSTRING::from(complet))).is_ok()
}
/// Pour ce compte seulement. Windows ferme l'application, et efface ses réglages.
pub fn retirer(complet: &str) -> std::result::Result<(), String> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let f = || -> Result<String> {
        let r = PackageManager::new()?.RemovePackageAsync(&HSTRING::from(complet))?.join()?;
        r.ExtendedErrorCode()?.ok().map(|_| String::new()).or_else(|e| Ok(r.ErrorText().map(|s| s.to_string()).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| dire(e))))
    };
    match f().map_err(dire)? {
        s if s.is_empty() => Ok(()),
        s => Err(s.trim().trim_end_matches('.').into()),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn celles_de_windows() {
        for n in ["Microsoft.SecHealthUI", "Microsoft.WindowsStore", "Microsoft.DesktopAppInstaller", "MicrosoftWindows.Client.WebExperience", "Microsoft.MicrosoftEdge.Stable"] {
            assert_eq!(nature(n), Nature::Windows, "{n}");
        }
        assert_eq!((nature("Microsoft.GamingServices"), nature("Microsoft.HEVCVideoExtension"), nature("Microsoft.WindowsCalculator"), nature("Editeur.Truc")), (Nature::Partage, Nature::Partage, Nature::Normal, Nature::Normal));
    }
    #[test]
    fn celles_du_pc() {
        // Un Windows de serveur (GitHub) n'en a presque pas : la lecture doit quand même réussir.
        let v = lire().unwrap();
        assert!(v.iter().all(|p| p.boutique() && !p.nom.is_empty() && matches!(&p.moyen, Moyen::Boutique(c) if presente(c))));
        assert!(!presente("Rien.DuTout_1.0.0.0_x64__0000000000000"));
    }
}
