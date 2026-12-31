//! Le clic sur une notification : rendre la main à son programme, comme le ferait Windows.
//!
//! Un programme qui sait répondre a déposé un « activateur » (`INotificationActivationCallback`), avec ses réglages ou dans son raccourci du
//! menu Démarrer : Windows le démarre au besoin et lui rend le texte de la notification. C'est la voie documentée, et la seule qui ouvre la
//! bonne conversation. Un programme qui n'en a pas écoute seulement sa propre notification, ce que personne d'autre ne peut imiter : il passe
//! alors devant, sans plus.
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ToastActivatorCLSID;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Notifications::INotificationActivationCallback;
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

/// Le programme que vise un raccourci (`System.Link.TargetParsingPath`).
const CIBLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };

/// Ce qu'un programme a déposé pour qu'on puisse lui rendre un clic.
#[derive(Debug, Default)]
pub struct Recette {
    activateur: Option<GUID>,
    /// Son fichier, pour retrouver sa fenêtre.
    pub programme: Option<String>,
}
fn guid(t: &str) -> Option<GUID> {
    unsafe { CLSIDFromString(&HSTRING::from(t)) }.ok()
}
pub fn recette(de: &str) -> Recette {
    let cle = format!("Software\\Classes\\AppUserModelId\\{}", de.trim_matches('\\'));
    let au_registre = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|r| guid(&crate::toast_base::mot(r, &cle, w!("CustomActivator"))?));
    let du_menu: Option<IShellItem2> = unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{de}")), None) }.ok();
    let au_menu = || unsafe { du_menu.as_ref()?.GetCLSID(&PKEY_AppUserModel_ToastActivatorCLSID) }.ok();
    let programme = || unsafe { crate::fenetres::prendre(du_menu.as_ref()?.GetString(&CIBLE).ok()?) };
    Recette { activateur: au_registre.or_else(au_menu), programme: programme().filter(|p| Path::new(p).is_absolute()) }
}
/// Rend ce texte au programme. Vrai s'il l'a pris.
pub fn rendre(r: &Recette, de: &str, texte: &str) -> bool {
    let Some(c) = r.activateur else { return false };
    unsafe {
        let Ok(a) = CoCreateInstance::<_, INotificationActivationCallback>(&c, None, CLSCTX_LOCAL_SERVER) else { return false };
        // Il doit pouvoir montrer sa fenêtre.
        let _ = CoAllowSetForegroundWindow(&a, None);
        a.Activate(&HSTRING::from(de), &HSTRING::from(texte), &[]).is_ok()
    }
}

/// Le temps d'un fil, COM est ouvert.
pub struct Com(bool);
impl Com {
    pub fn ouvrir() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn un_inconnu_n_a_rien() {
        let _com = Com::ouvrir();
        let r = recette("OptiMonor.Essai.Inconnu.7f3a");
        assert!(r.activateur.is_none() && r.programme.is_none());
        assert!(!rendre(&r, "x", "y"));
        assert_eq!(guid("pas un numéro"), None);
        assert_eq!(guid("{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}"), Some(GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3)));
    }
}
