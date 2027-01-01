//! Retirer une clé ou un disque USB : demandé directement à Windows, comme le faisait l'icône de l'Explorateur. Windows vide ce qui restait à
//! écrire, puis dit oui, ou non si un programme s'en sert encore. Rien n'est jamais forcé.
use crate::langue::{t, tf};
use crate::noter;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::IO::DeviceIoControl;

/// À part : Windows peut prendre plusieurs secondes. Le résultat se dit au bas de l'écran.
pub fn retirer(lettre: char, nom: String) {
    std::thread::spawn(move || {
        let mot = match demander(lettre) {
            Ok(()) => tf("Tu peux débrancher %1", &[&nom]),
            Err(Refus::Occupe) => tf("%1 est encore utilisé : ferme ce qui s'en sert, puis réessaie", &[&nom]),
            Err(Refus::Autre(e)) => {
                noter(&format!("retirer {lettre}: refusé ({e})"));
                t("Windows n'a pas pu le retirer : éteins le PC avant de le débrancher").to_string()
            }
        };
        crate::capture::dire_a_part(&mot);
    });
}
#[derive(Debug, PartialEq)]
enum Refus {
    Occupe,
    Autre(String),
}
fn autre(e: impl std::fmt::Display) -> Refus {
    Refus::Autre(e.to_string())
}
/// Le numéro du disque physique derrière un nom que Windows sait ouvrir.
fn numero(chemin: &HSTRING) -> Result<(u32, u32)> {
    unsafe {
        let d = Owned::new(CreateFileW(chemin, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None)?);
        let mut n = STORAGE_DEVICE_NUMBER::default();
        DeviceIoControl(*d, IOCTL_STORAGE_GET_DEVICE_NUMBER, None, 0, Some(&mut n as *mut _ as _), size_of::<STORAGE_DEVICE_NUMBER>() as u32, None, None)?;
        Ok((n.DeviceType, n.DeviceNumber))
    }
}
/// Le même disque, dans la liste des appareils de Windows.
fn appareil(voulu: (u32, u32)) -> Result<Option<u32>> {
    unsafe {
        let g = GUID_DEVINTERFACE_DISK;
        let l = SetupDiGetClassDevsW(Some(&g), None, None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)?;
        let trouve = (0..).map_while(|n| {
            let mut i = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            SetupDiEnumDeviceInterfaces(l, None, &g, n, &mut i).ok().map(|_| i)
        });
        let r = trouve.into_iter().find_map(|i| {
            // La taille d'abord, puis le nom : une petite structure suivie du texte.
            let mut o = [0u32; 512];
            let d = o.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*d).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut a = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            SetupDiGetDeviceInterfaceDetailW(l, &i, Some(d), size_of_val(&o) as u32, None, Some(&mut a)).ok()?;
            let nom = PCWSTR(&raw const (*d).DevicePath as *const u16).to_hstring();
            (numero(&nom).ok()? == voulu).then_some(a.DevInst)
        });
        let _ = SetupDiDestroyDeviceInfoList(l);
        Ok(r)
    }
}
/// Ce qu'il faut retirer : au-dessus d'un disque USB, la clé ou le boîtier entier. Au-dessus d'une carte SD, il y a le lecteur du PC, à ne
/// surtout pas éteindre : la carte seule, si elle se dit amovible.
fn a_retirer(disque: u32) -> Option<u32> {
    unsafe {
        let (mut p, mut nom) = (0, [0u16; 200]);
        if CM_Get_Parent(&mut p, disque, 0) == CR_SUCCESS && CM_Get_Device_IDW(p, &mut nom, 0) == CR_SUCCESS && String::from_utf16_lossy(&nom[..4]).eq_ignore_ascii_case("USB\\") {
            return Some(p);
        }
        let (mut capacites, mut n) = (0u32, 4u32);
        let lu = CM_Get_DevNode_Registry_PropertyW(disque, CM_DRP_CAPABILITIES, None, Some(&mut capacites as *mut _ as _), &mut n, 0) == CR_SUCCESS;
        (lu && capacites & CM_DEVCAP_REMOVABLE.0 != 0).then_some(disque)
    }
}
fn demander(lettre: char) -> std::result::Result<(), Refus> {
    let n = numero(&HSTRING::from(format!("\\\\.\\{lettre}:"))).map_err(autre)?;
    let a = appareil(n).map_err(autre)?.ok_or_else(|| autre("disque introuvable"))?;
    let voulu = a_retirer(a).ok_or_else(|| autre("ne se retire pas"))?;
    for essai in 0..3 {
        let (mut raison, mut qui) = (PNP_VETO_TYPE(0), [0u16; 260]);
        let r = unsafe { CM_Request_Device_EjectW(voulu, Some(&mut raison), Some(&mut qui), 0) };
        if r == CR_SUCCESS && raison == PNP_VetoTypeUnknown {
            return Ok(());
        }
        noter(&format!("retirer {lettre}: {r:?}, raison {}, {}", raison.0, String::from_utf16_lossy(&qui[..qui.iter().position(|c| *c == 0).unwrap_or(0)])));
        if r != CR_REMOVE_VETOED && r != CR_SUCCESS {
            return Err(autre(format!("{r:?}")));
        }
        // Un antivirus ou l'index de Windows le lit parfois encore un instant.
        if essai < 2 {
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
    }
    Err(Refus::Occupe)
}

#[cfg(test)]
mod essais {
    use super::*;
    /// En lecture seulement : le disque de Windows se retrouve dans la liste des appareils. Rien n'est demandé.
    #[test]
    fn le_disque_se_retrouve() {
        let c = std::env::var("SystemDrive").unwrap_or("C:".into());
        let Ok(n) = numero(&HSTRING::from(format!("\\\\.\\{c}"))) else { return };
        let a = appareil(n).unwrap().unwrap_or_else(|| panic!("{n:?}"));
        // Celui de Windows n'est pas une clé : rien à retirer.
        assert!(a_retirer(a).is_none() || std::env::var_os("GITHUB_ACTIONS").is_some());
    }
    #[test]
    fn une_lettre_sans_disque() {
        assert!(numero(&HSTRING::from("\\\\.\\?:")).is_err());
    }
}
