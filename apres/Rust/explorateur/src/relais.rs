//! Le relais : le petit programme que Windows appelle pour ouvrir un dossier, quand « Ouvrir mes dossiers ici » est allumé.
//!
//! Il ouvre Dossiers, s'assure que sa fenêtre arrive, et s'en va quelques secondes après. Si Dossiers n'est plus là, est bloqué ou plante, il ouvre le dossier avec l'Explorateur ; à la deuxième fois de suite, il rend les dossiers à Windows et le dit.
//! Il est rangé hors du dossier d'Opti Monor : effacer ou déplacer celui-ci n'empêche donc aucun dossier de s'ouvrir.
//!
//! Tant qu'il est là, il se présente à Windows comme une fenêtre de dossier : c'est ainsi qu'un programme qui demande « Ouvrir l'emplacement du fichier » nous dit quel fichier choisir. Sans réponse, ce programme attendrait vingt secondes. L'idée vient du lanceur de Files (files-community, licence MIT).
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(dead_code)]
mod chemins;
mod defaut;
mod droits;
mod langue;

use langue::t;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Une fenêtre qui n'est pas là après ce temps ne viendra pas.
const TROP_LONG: Duration = Duration::from_secs(15);
/// Le temps laissé à l'Explorateur, qui doit parfois démarrer.
const FINIR: Duration = Duration::from_secs(6);
/// Le temps laissé à un programme pour dire quel fichier choisir.
const RESTER: Duration = Duration::from_secs(4);

fn main() {
    // Windows nous lance dans le dossier à ouvrir : y rester empêcherait de l'effacer, ou de retirer la clé USB.
    let _ = std::env::set_current_dir(std::env::var_os("SystemRoot").unwrap_or_default());
    let mut mots = std::env::args_os().skip(1);
    let voulu = match mots.next().and_then(|m| m.into_string().ok()).as_deref() {
        Some(defaut::MARQUE) => mots.next(),
        Some(defaut::ACCUEIL) => None,
        _ => return,
    };
    let programme = defaut::programme();
    langue::charger(&programme.as_deref().map(|p| chemins::places(p).1).unwrap_or_default(), None);
    unsafe { let _ = OleInitialize(None); }
    let lieu = match &voulu {
        // Un téléphone, une bibliothèque : ce n'est pas un vrai dossier, l'Explorateur seul sait l'ouvrir.
        Some(brut) => match chemins::de_windows(brut) {
            Some(p) => Some(p),
            None => {
                avec_windows(Some(Path::new(brut)));
                return patienter(FINIR);
            }
        },
        None => None,
    };
    if programme.is_some_and(|p| p.is_file() && ouvrir(&p, lieu.as_deref())) {
        return defaut::reussi();
    }
    // Noté d'abord : la suite dure quelques secondes.
    let rendu = defaut::echec();
    avec_windows(lieu.as_deref());
    let debut = Instant::now();
    if rendu {
        // Après le dossier, pour ne pas finir derrière lui. La boîte répond elle aussi à Windows.
        patienter(Duration::from_millis(1200));
        let s = [t("Dossiers n'a pas pu s'ouvrir deux fois de suite : tes dossiers s'ouvrent de nouveau avec Windows."), t("Pour réessayer, ouvre Dossiers et rallume le réglage dans la roue dentée.")];
        let s = HSTRING::from(s.join("\n\n"));
        unsafe { MessageBoxW(None, &s, w!("Opti Monor · Dossiers"), MB_ICONINFORMATION | MB_SETFOREGROUND) };
    }
    // Windows répond avant d'avoir fini d'ouvrir : partir tout de suite annulerait l'ouverture.
    patienter(FINIR.saturating_sub(debut.elapsed()));
}
/// Reste là en répondant à Windows.
fn patienter(temps: Duration) {
    let debut = Instant::now();
    while debut.elapsed() < temps {
        repondre();
    }
}
/// Attend un peu ce que Windows a à nous dire, et y répond.
fn repondre() {
    unsafe {
        MsgWaitForMultipleObjects(None, false, 25, QS_ALLINPUT);
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
    }
}
/// L'Explorateur, sans repasser par nous : la classe `Folder` est la sienne, et nous n'y touchons pas.
fn avec_windows(p: Option<&Path>) {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        if let Some(p) = p {
            let c = chemins::large(p);
            let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_CLASSNAME | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: w!("open"), lpFile: PCWSTR(c.as_ptr()), lpClass: w!("Folder"), nShow: SW_SHOWNORMAL.0, ..Default::default() };
            if ShellExecuteExW(&mut i).is_ok() {
                return;
            }
        }
    }
    // « Ce PC » en toutes lettres : sans rien, l'Explorateur nous rappellerait.
    let quoi = p.map_or("shell:MyComputerFolder".into(), |p| p.as_os_str().to_owned());
    let _ = Command::new(std::env::var_os("SystemRoot").map_or("explorer.exe".into(), |w| PathBuf::from(w).join("explorer.exe"))).arg(quoi).spawn();
}
/// Ouvre Dossiers. Faux : sa fenêtre n'est pas venue, ou il est tombé juste après.
fn ouvrir(programme: &Path, lieu: Option<&Path>) -> bool {
    let mut mots = vec![if lieu.is_some() { defaut::MARQUE } else { defaut::ACCUEIL }.to_string()];
    mots.extend(lieu.map(|p| p.to_string_lossy().into_owned()));
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    // Notre propre place dans Windows, avant même que Dossiers soit prêt : qui attend nous trouve plus tôt.
    let Some(mut p) = droits::lancer(programme, &mots) else { return false };
    let affiche = lieu.and_then(Affiche::nouvelle);
    let (debut, mut fenetre, mut choisi, mut envoye) = (Instant::now(), None, None::<Instant>, false);
    let mut fini = None;
    loop {
        repondre();
        unsafe {
            let mut code = 0;
            if fini.is_none() && WaitForSingleObject(p.0, 0) == WAIT_OBJECT_0 && GetExitCodeProcess(p.0, &mut code).is_ok() {
                // 0 : l'a passé à la fenêtre déjà ouverte, ou refermé par la personne. Le reste est un plantage, ou une fenêtre qui ne répond plus.
                if code != 0 || fenetre.is_some() {
                    return code == 0;
                }
                fini = Some(());
            }
        }
        if fenetre.is_none() {
            fenetre = if fini.is_some() { fenetre_de(None) } else { fenetre_de(Some(p.id())) };
            match (fenetre, fini) {
                (None, Some(_)) => return true, // ouvert puis refermé
                (None, None) if debut.elapsed() > TROP_LONG => return false,
                (None, None) => continue,
                (Some(f), _) => {
                    affiche.iter().for_each(|a| a.montre(f));
                    // Celle qui était déjà ouverte : ce dossier peut la faire tomber aussi.
                    if fini.is_some() {
                        p = droits::prise(f).unwrap_or(p);
                        fini = None;
                    }
                }
            }
        }
        let vus = affiche.as_ref().map_or(0, |a| a.vue.choisis.borrow().len());
        if vus > 0 && !envoye && choisi.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(120) {
            choisir(fenetre.unwrap_or_default(), &affiche.as_ref().unwrap().vue.choisis.borrow());
            envoye = true;
        }
        if envoye || affiche.is_none() && debut.elapsed() > Duration::from_secs(1) || debut.elapsed() > RESTER {
            return true;
        }
    }
}
/// La fenêtre visible de ce programme, ou de n'importe lequel des nôtres.
fn fenetre_de(pid: Option<u32>) -> Option<HWND> {
    let mut f = None;
    loop {
        f = Some(unsafe { FindWindowExW(None, f, CLASSE, None) }.ok()?);
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(f?, Some(&mut p)) };
        if pid.is_none_or(|x| x == p) && unsafe { IsWindowVisible(f?) }.as_bool() {
            return f;
        }
    }
}
const CLASSE: PCWSTR = w!("OptiMonorDossiers");
/// Dit à Dossiers quels fichiers choisir : leurs chemins, séparés par un zéro.
fn choisir(f: HWND, v: &[PathBuf]) {
    let u: Vec<u16> = v.iter().take(100).flat_map(chemins::large).collect();
    let c = COPYDATASTRUCT { dwData: chemins::CHOISIR, cbData: u.len() as u32 * 2, lpData: u.as_ptr() as _ };
    unsafe { SendMessageTimeoutW(f, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 5000, None) };
}

// ------------------------------------------------------ Une fenêtre de dossier, pour Windows ------
struct Affiche {
    vue: ComObject<Vue>,
    fenetres: IShellWindows,
    numeros: Vec<i32>,
}
impl Affiche {
    fn nouvelle(p: &Path) -> Option<Affiche> {
        unsafe {
            let c = chemins::large(p);
            let liste = Liste(ILCreateFromPathW(PCWSTR(c.as_ptr())));
            if liste.0.is_null() {
                return None;
            }
            let ou = InitVariantFromBuffer(liste.0 as _, ILGetSize(Some(liste.0))).ok()?;
            let vide = VARIANT::default();
            let fenetres: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
            // Une fenêtre à nous, jamais montrée : elle vaut pour nous tant que celle de Dossiers n'est pas connue.
            let f = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).ok()?;
            let vue = ComObject::new(Vue { liste, choisis: RefCell::default(), fenetre: Cell::new(f) });
            let mut a = Affiche { vue, fenetres, numeros: vec![] };
            let d: IDispatch = a.vue.to_interface::<IWebBrowserApp>().into();
            a.numeros.extend(a.fenetres.RegisterPending(GetCurrentThreadId() as i32, &ou, &vide, SWC_BROWSER));
            let n = a.fenetres.Register(&d, f.0 as usize as i32, SWC_BROWSER).ok()?;
            if !a.numeros.contains(&n) {
                a.numeros.push(n);
            }
            let _ = a.fenetres.OnNavigate(n, &ou);
            Some(a)
        }
    }
    fn montre(&self, f: HWND) {
        self.vue.fenetre.set(f);
    }
}
impl Drop for Affiche {
    fn drop(&mut self) {
        for n in &self.numeros {
            let _ = unsafe { self.fenetres.Revoke(*n) };
        }
    }
}
struct Liste(*mut ITEMIDLIST);
impl Drop for Liste {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0)) };
    }
}
#[implement(IWebBrowserApp, IServiceProvider, IShellView)]
struct Vue {
    liste: Liste,
    choisis: RefCell<Vec<PathBuf>>,
    fenetre: Cell<HWND>,
}
fn rien<T>() -> Result<T> {
    Err(E_NOTIMPL.into())
}
impl Vue_Impl {
    fn objet(&self) -> IDispatch {
        self.to_interface::<IWebBrowserApp>().into()
    }
}
impl IDispatch_Impl for Vue_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        rien()
    }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> {
        Err(DISP_E_UNKNOWNNAME.into())
    }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> {
        Err(DISP_E_MEMBERNOTFOUND.into())
    }
}
impl IWebBrowser_Impl for Vue_Impl {
    fn GoBack(&self) -> Result<()> { rien() }
    fn GoForward(&self) -> Result<()> { rien() }
    fn GoHome(&self) -> Result<()> { rien() }
    fn GoSearch(&self) -> Result<()> { rien() }
    fn Navigate(&self, _: &BSTR, _: *const VARIANT, _: *const VARIANT, _: *const VARIANT, _: *const VARIANT) -> Result<()> { rien() }
    fn Refresh(&self) -> Result<()> { Ok(()) }
    fn Refresh2(&self, _: *const VARIANT) -> Result<()> { Ok(()) }
    fn Stop(&self) -> Result<()> { Ok(()) }
    fn Application(&self) -> Result<IDispatch> { Ok(self.objet()) }
    fn Parent(&self) -> Result<IDispatch> { Ok(self.objet()) }
    fn Container(&self) -> Result<IDispatch> { Ok(self.objet()) }
    fn Document(&self) -> Result<IDispatch> { Ok(self.objet()) }
    fn TopLevelContainer(&self) -> Result<VARIANT_BOOL> { Ok(true.into()) }
    fn Type(&self) -> Result<BSTR> { Ok("Dossiers".into()) }
    fn Left(&self) -> Result<i32> { Ok(0) }
    fn SetLeft(&self, _: i32) -> Result<()> { rien() }
    fn Top(&self) -> Result<i32> { Ok(0) }
    fn SetTop(&self, _: i32) -> Result<()> { rien() }
    fn Width(&self) -> Result<i32> { Ok(0) }
    fn SetWidth(&self, _: i32) -> Result<()> { rien() }
    fn Height(&self) -> Result<i32> { Ok(0) }
    fn SetHeight(&self, _: i32) -> Result<()> { rien() }
    fn LocationName(&self) -> Result<BSTR> { Ok(BSTR::new()) }
    fn LocationURL(&self) -> Result<BSTR> { Ok(BSTR::new()) }
    fn Busy(&self) -> Result<VARIANT_BOOL> { Ok(false.into()) }
}
impl IWebBrowserApp_Impl for Vue_Impl {
    fn Quit(&self) -> Result<()> { rien() }
    fn ClientToWindow(&self, _: *mut i32, _: *mut i32) -> Result<()> { Ok(()) }
    fn PutProperty(&self, _: &BSTR, _: &VARIANT) -> Result<()> { rien() }
    fn GetProperty(&self, _: &BSTR) -> Result<VARIANT> { rien() }
    fn Name(&self) -> Result<BSTR> { Ok("Dossiers".into()) }
    fn HWND(&self) -> Result<SHANDLE_PTR> { Ok(SHANDLE_PTR(self.fenetre.get().0 as isize)) }
    fn FullName(&self) -> Result<BSTR> { Ok(BSTR::new()) }
    fn Path(&self) -> Result<BSTR> { Ok(BSTR::new()) }
    fn Visible(&self) -> Result<VARIANT_BOOL> { Ok(true.into()) }
    fn SetVisible(&self, _: VARIANT_BOOL) -> Result<()> { Ok(()) }
    fn StatusBar(&self) -> Result<VARIANT_BOOL> { Ok(false.into()) }
    fn SetStatusBar(&self, _: VARIANT_BOOL) -> Result<()> { rien() }
    fn StatusText(&self) -> Result<BSTR> { Ok(BSTR::new()) }
    fn SetStatusText(&self, _: &BSTR) -> Result<()> { rien() }
    fn ToolBar(&self) -> Result<i32> { Ok(0) }
    fn SetToolBar(&self, _: i32) -> Result<()> { rien() }
    fn MenuBar(&self) -> Result<VARIANT_BOOL> { Ok(false.into()) }
    fn SetMenuBar(&self, _: VARIANT_BOOL) -> Result<()> { rien() }
    fn FullScreen(&self) -> Result<VARIANT_BOOL> { Ok(false.into()) }
    fn SetFullScreen(&self, _: VARIANT_BOOL) -> Result<()> { rien() }
}
impl IServiceProvider_Impl for Vue_Impl {
    fn QueryService(&self, _: *const GUID, riid: *const GUID, o: *mut *mut core::ffi::c_void) -> Result<()> {
        let u: IUnknown = self.objet().into();
        unsafe { u.query(riid, o).ok() }
    }
}
impl IOleWindow_Impl for Vue_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(self.fenetre.get())
    }
    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> { rien() }
}
impl IShellView_Impl for Vue_Impl {
    fn TranslateAccelerator(&self, _: *const MSG) -> HRESULT { E_NOTIMPL }
    fn EnableModeless(&self, _: BOOL) -> Result<()> { Ok(()) }
    fn UIActivate(&self, _: u32) -> Result<()> { Ok(()) }
    fn Refresh(&self) -> Result<()> { Ok(()) }
    fn CreateViewWindow(&self, _: Ref<IShellView>, _: *const FOLDERSETTINGS, _: Ref<IShellBrowser>, _: *const RECT) -> Result<HWND> { rien() }
    fn DestroyViewWindow(&self) -> Result<()> { Ok(()) }
    fn GetCurrentInfo(&self) -> Result<FOLDERSETTINGS> { Ok(FOLDERSETTINGS::default()) }
    fn AddPropertySheetPages(&self, _: u32, _: windows::Win32::UI::Controls::LPFNSVADDPROPSHEETPAGE, _: LPARAM) -> Result<()> { rien() }
    fn SaveViewState(&self) -> Result<()> { Ok(()) }
    /// Le fichier à choisir, dit par rapport au dossier.
    fn SelectItem(&self, un: *const ITEMIDLIST, quoi: u32) -> Result<()> {
        if un.is_null() || quoi & (SVSI_SELECT.0 | SVSI_FOCUSED.0 | SVSI_ENSUREVISIBLE.0 | SVSI_EDIT.0) as u32 == 0 {
            return Ok(());
        }
        unsafe {
            let entier = Liste(ILCombine(Some(self.liste.0), Some(un)));
            let o: IShellItem = SHCreateItemFromIDList(entier.0)?;
            let n = o.GetDisplayName(SIGDN_FILESYSPATH)?;
            let p = PathBuf::from(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(n.as_wide()));
            CoTaskMemFree(Some(n.as_ptr() as _));
            if !self.choisis.borrow().contains(&p) {
                self.choisis.borrow_mut().push(p);
            }
        }
        Ok(())
    }
    fn GetItemObject(&self, _: &_SVGIO, _: *const GUID, _: *mut *mut core::ffi::c_void) -> Result<()> { Err(E_NOINTERFACE.into()) }
}
