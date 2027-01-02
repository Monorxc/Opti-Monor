//! Notre bureau, inscrit dans la liste des fenêtres de l'Explorateur (`IShellWindows`) : c'est par là que les installateurs passent pour
//! lancer un programme sans leurs droits d'administrateur. Sans bureau dans la liste, leur programme ne s'ouvre pas, ou garde ces droits.
//!
//! Le programme part d'ici, avec les droits ordinaires de la personne, jamais plus : un bureau ouvert en administrateur ne s'inscrit pas.
//! Rien n'est donné que la vue du bureau, et seulement aux programmes de la même personne, dans la même session, qui ne sont pas enfermés
//! (une page Internet, une application du Store) : ceux-là s'en serviraient pour sortir. L'inscription s'en va avec le bureau.
use crate::noter;
use std::cell::RefCell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::{IOleWindow_Impl, OLEMENUGROUPWIDTHS};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken};
use windows::Win32::System::Variant::{InitVariantFromBuffer, VariantClear, VARIANT};
use windows::Win32::UI::Controls::TBBUTTON;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// ------------------------------------------------------------ Qui demande ? ------

/// Ce qui distingue une personne et ses droits.
#[derive(Clone, PartialEq, Debug)]
struct Qui {
    personne: Vec<u8>,
    session: u32,
    /// 0x2000 : un programme ordinaire ; 0x3000 : administrateur ; en dessous : enfermé.
    niveau: u32,
    enferme: bool,
}
fn information(j: HANDLE, quoi: TOKEN_INFORMATION_CLASS) -> Option<Vec<u64>> {
    let mut n = 0;
    unsafe {
        let _ = GetTokenInformation(j, quoi, None, 0, &mut n);
        let mut b = vec![0u64; (n as usize).div_ceil(8).max(1)]; // rangé comme il faut pour les adresses qu'il contient
        GetTokenInformation(j, quoi, Some(b.as_mut_ptr() as _), (b.len() * 8) as u32, &mut n).ok()?;
        Some(b)
    }
}
fn lire(j: HANDLE) -> Option<Qui> {
    let nombre = |quoi| information(j, quoi).map(|b| b[0] as u32);
    unsafe {
        let p = information(j, TokenUser)?;
        let sid = (*(p.as_ptr() as *const TOKEN_USER)).User.Sid;
        let personne = std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize).to_vec();
        let i = information(j, TokenIntegrityLevel)?;
        let sid = (*(i.as_ptr() as *const TOKEN_MANDATORY_LABEL)).Label.Sid;
        let niveau = *GetSidSubAuthority(sid, (*GetSidSubAuthorityCount(sid)).checked_sub(1)? as u32);
        Some(Qui { personne, session: nombre(TokenSessionId)?, niveau, enferme: nombre(TokenIsAppContainer)? != 0 })
    }
}
fn notre_jeton<T>(lire: impl Fn(HANDLE) -> Option<T>) -> Option<T> {
    let mut j = HANDLE::default();
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j).ok()?;
        let q = lire(j);
        let _ = CloseHandle(j);
        q
    }
}
fn nous() -> Option<Qui> {
    notre_jeton(lire)
}
/// Des droits d'administrateur demandés, alors que la personne en a de plus petits. Sans le contrôle de compte de Windows, il n'y en a qu'une sorte.
fn au_dessus() -> bool {
    notre_jeton(|j| information(j, TokenElevationType)).is_none_or(|b| b[0] as u32 == TokenElevationTypeFull.0 as u32)
}
/// Le programme qui est en train de nous appeler. Rien : on ne sait pas, donc non.
fn demandeur() -> Option<Qui> {
    unsafe {
        CoImpersonateClient().ok()?;
        let mut j = HANDLE::default();
        let r = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut j).ok().and_then(|_| lire(j));
        let _ = CoRevertToSelf();
        if !j.is_invalid() {
            let _ = CloseHandle(j);
        }
        r
    }
}
fn permis(nous: &Qui, lui: &Qui) -> bool {
    lui.personne == nous.personne && lui.session == nous.session && lui.niveau >= nous.niveau && !lui.enferme
}

// ------------------------------------------------------------ Ce qui est donné ------

/// Ce que la liste garde. Il n'a qu'une chose à donner : de quoi atteindre la vue du bureau.
/// `Agile = false` : Windows la fait répondre depuis le fil du bureau, le seul où la vue existe.
#[implement(IDispatch, IServiceProvider, Agile = false)]
struct Carte {
    f: HWND,
    nous: Qui,
}
#[allow(non_snake_case)]
impl IDispatch_Impl for Carte_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
#[allow(non_snake_case)]
impl IServiceProvider_Impl for Carte_Impl {
    fn QueryService(&self, quoi: *const GUID, riid: *const GUID, vers: *mut *mut core::ffi::c_void) -> Result<()> {
        unsafe {
            if vers.is_null() || quoi.is_null() || riid.is_null() {
                return Err(E_POINTER.into());
            }
            *vers = std::ptr::null_mut();
            if *quoi != SID_STopLevelBrowser || *riid != IShellBrowser::IID {
                return Err(E_NOINTERFACE.into());
            }
            if !demandeur().is_some_and(|lui| permis(&self.nous, &lui)) {
                noter("un programme d'une autre personne, ou enfermé, a demandé le bureau : refusé");
                return Err(E_ACCESSDENIED.into());
            }
            let v: IShellBrowser = Vitre { f: self.f }.into();
            *vers = v.into_raw();
            Ok(())
        }
    }
}
/// La fenêtre du bureau vue de l'extérieur : elle montre sa vue, et ne fait rien d'autre.
#[implement(IShellBrowser, Agile = false)]
struct Vitre {
    f: HWND,
}
#[allow(non_snake_case)]
impl IOleWindow_Impl for Vitre_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(self.f)
    }
    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
#[allow(non_snake_case)]
impl IShellBrowser_Impl for Vitre_Impl {
    fn QueryActiveShellView(&self) -> Result<IShellView> {
        crate::bureau::vue().ok_or(E_FAIL.into())
    }
    fn InsertMenusSB(&self, _: HMENU, _: *mut OLEMENUGROUPWIDTHS) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SetMenuSB(&self, _: HMENU, _: isize, _: HWND) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn RemoveMenusSB(&self, _: HMENU) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SetStatusTextSB(&self, _: &PCWSTR) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn EnableModelessSB(&self, _: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn TranslateAcceleratorSB(&self, _: *const MSG, _: u16) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn BrowseObject(&self, _: *const ITEMIDLIST, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetViewStateStream(&self, _: u32) -> Result<IStream> {
        Err(E_NOTIMPL.into())
    }
    fn GetControlWindow(&self, _: u32) -> Result<HWND> {
        Err(E_NOTIMPL.into())
    }
    fn SendControlMsg(&self, _: u32, _: u32, _: WPARAM, _: LPARAM, _: *mut LRESULT) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn OnViewWindowActive(&self, _: Ref<IShellView>) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SetToolbarItems(&self, _: *const TBBUTTON, _: u32, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

// ------------------------------------------------------------ L'inscription ------

struct Guichet {
    liste: IShellWindows,
    numero: i32,
}
impl Guichet {
    fn ouvrir(f: HWND) -> Option<Guichet> {
        if au_dessus() {
            noter("bureau ouvert en administrateur : les installateurs ne passent pas par lui");
            return None;
        }
        let r = unsafe {
            (|| {
                let liste: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
                let carte: IDispatch = Carte { f, nous: nous().ok_or(E_ACCESSDENIED)? }.into();
                let numero = liste.Register(&carte, f.0 as isize as i32, SWC_DESKTOP)?;
                let g = Guichet { liste, numero };
                // Sa place dans la liste : le bureau, dont le chemin est vide (deux zéros). C'est par elle que les programmes le cherchent.
                let mut ou = InitVariantFromBuffer([0u8; 2].as_ptr() as _, 2)?;
                let r = g.liste.OnNavigate(numero, &ou);
                let _ = VariantClear(&mut ou);
                r?;
                Ok::<_, Error>(g)
            })()
        };
        r.map_err(|e| noter(&format!("bureau non inscrit parmi les fenêtres de l'Explorateur : {e}"))).ok()
    }
}
impl Drop for Guichet {
    fn drop(&mut self) {
        let _ = unsafe { self.liste.Revoke(self.numero) };
    }
}

thread_local! { static ICI: RefCell<Option<Guichet>> = const { RefCell::new(None) }; }
/// Libre dans `bureau`.
const T_INSCRIRE: usize = 22;
/// Une fois le bureau devenu celui de Windows, et un peu après : la liste est tenue par un petit programme de Windows, long à ouvrir.
pub fn tenir(f: HWND) {
    unsafe { SetTimer(Some(f), T_INSCRIRE, 1500, None) };
}
/// Vrai : c'était pour nous.
pub fn recevoir(f: HWND, m: u32, w: WPARAM) -> bool {
    if m != WM_TIMER || w.0 != T_INSCRIRE {
        return false;
    }
    let _ = unsafe { KillTimer(Some(f), T_INSCRIRE) };
    let g = Guichet::ouvrir(f);
    ICI.with(|i| *i.borrow_mut() = g);
    true
}
pub fn fermer(f: HWND) {
    let _ = unsafe { KillTimer(Some(f), T_INSCRIRE) };
    drop(ICI.with(|i| i.borrow_mut().take()));
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn seulement_la_meme_personne() {
        let nous = nous().expect("notre propre jeton se lit");
        assert!(nous.personne.len() >= 8 && nous.niveau >= 0x1000 && !nous.enferme);
        assert!(permis(&nous, &nous));
        assert!(permis(&nous, &Qui { niveau: 0x3000, ..nous.clone() }), "un installateur, au-dessus de nous");
        for lui in [Qui { niveau: 0x1000, ..nous.clone() }, Qui { enferme: true, ..nous.clone() }, Qui { session: nous.session + 1, ..nous.clone() }, Qui { personne: vec![1, 5], ..nous.clone() }] {
            assert!(nous.niveau <= 0x1000 && lui.niveau == 0x1000 || !permis(&nous, &lui), "{lui:?}");
        }
    }
    #[test]
    fn sans_appel_personne_ne_demande() {
        assert_eq!(demandeur(), None);
    }
}
