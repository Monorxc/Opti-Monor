//! Un programme témoin : il note ce qu'on lui rend au clic d'une notification. Pour l'essai seulement.
#![windows_subsystem = "windows"]
use std::io::Write;
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Notifications::*;
fn noter(t: String) {
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(r"C:\essai\recu.txt").and_then(|mut f| f.write_all(t.as_bytes()));
}
#[implement(INotificationActivationCallback)]
struct Temoin;
impl INotificationActivationCallback_Impl for Temoin_Impl {
    fn Activate(&self, de: &PCWSTR, texte: &PCWSTR, _: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> Result<()> {
        noter(unsafe { format!("[{}|{}|{n}]", de.to_string()?, texte.to_string()?) });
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
fn main() {
    unsafe {
        noter("(ouvert)".into());
        CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
        let f: IClassFactory = Fabrique.into();
        let r = CoRegisterClassObject(&GUID::from_u128(0x6E0F6B52_4E55_4B0B_9B1E_0C7A1D5F2A11), &f, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE);
        if r.is_err() {
            noter(format!("{r:?}"));
        }
        std::thread::sleep(std::time::Duration::from_secs(12));
    }
}
