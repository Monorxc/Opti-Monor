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
    /// Il est dans le menu Démarrer : on saura l'ouvrir par son identité.
    pub au_menu: bool,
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
    Recette { activateur: au_registre.or_else(au_menu), programme: programme().filter(|p| Path::new(p).is_absolute()), au_menu: du_menu.is_some() }
}
/// Rend ce texte au programme. Rien : il n'a pas d'activateur.
pub fn rendre(r: &Recette, de: &str, texte: &str) -> Option<Result<()>> {
    let c = r.activateur?;
    Some(demander(&c, de, texte))
}
fn demander(c: &GUID, de: &str, texte: &str) -> Result<()> {
    unsafe {
        let a: INotificationActivationCallback = CoCreateInstance(c, None, CLSCTX_LOCAL_SERVER)?;
        // Il doit pouvoir montrer sa fenêtre.
        let _ = CoAllowSetForegroundWindow(&a, None);
        a.Activate(&HSTRING::from(de), &HSTRING::from(texte), &[])
    }
}

/// Ce programme peut-il recevoir le clic d'un bouton ? Sans cela, la barre ne montre pas ses boutons.
pub fn repond(de: &str) -> bool {
    recette(de).activateur.is_some()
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
    use std::sync::Mutex;
    use windows::Win32::UI::Notifications::{INotificationActivationCallback_Impl, NOTIFICATION_USER_INPUT_DATA};
    static RECU: Mutex<Vec<(String, String, u32)>> = Mutex::new(vec![]);
    #[implement(INotificationActivationCallback)]
    struct Temoin;
    impl INotificationActivationCallback_Impl for Temoin_Impl {
        fn Activate(&self, de: &PCWSTR, texte: &PCWSTR, _: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> Result<()> {
            unsafe { RECU.lock().unwrap().push((de.to_string()?, texte.to_string()?, n)) };
            Ok(())
        }
    }
    #[implement(IClassFactory)]
    struct Fabrique;
    impl IClassFactory_Impl for Fabrique_Impl {
        fn CreateInstance(&self, _: Ref<IUnknown>, quoi: *const GUID, ou: *mut *mut core::ffi::c_void) -> Result<()> {
            let t: IUnknown = Temoin.into();
            unsafe { t.query(quoi, ou).ok() }
        }
        fn LockServer(&self, _: BOOL) -> Result<()> {
            Ok(())
        }
    }
    /// Un programme témoin, dans un autre appartement : le clic passe par Windows, comme vers un autre programme. Rien n'est inscrit.
    #[test]
    fn un_programme_recoit_le_clic() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let numero = GUID::new().unwrap();
        let (dit, pret) = std::sync::mpsc::channel();
        let fil = std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
            let f: IClassFactory = Fabrique.into();
            let n = CoRegisterClassObject(&numero, &f, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            dit.send(windows::Win32::System::Threading::GetCurrentThreadId()).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
            CoRevokeClassObject(n).unwrap();
            CoUninitialize();
        });
        let lui = pret.recv().unwrap();
        let _com = Com::ouvrir();
        let r = Recette { activateur: Some(numero), ..Default::default() };
        let v = rendre(&r, "Essai.Clic", "ouvrir=42&x=é");
        unsafe { PostThreadMessageW(lui, WM_QUIT, Default::default(), Default::default()).unwrap() };
        fil.join().unwrap();
        assert_eq!(v, Some(Ok(())));
        assert_eq!(*RECU.lock().unwrap(), [("Essai.Clic".to_string(), "ouvrir=42&x=é".to_string(), 0)]);
    }
    #[test]
    fn un_inconnu_n_a_rien() {
        let _com = Com::ouvrir();
        let r = recette("OptiMonor.Essai.Inconnu.7f3a");
        assert!(r.activateur.is_none() && r.programme.is_none());
        assert!(rendre(&r, "x", "y").is_none() && !r.au_menu);
        assert_eq!(guid("pas un numéro"), None);
        assert_eq!(guid("{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}"), Some(GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3)));
    }
}
