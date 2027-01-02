//! Lire où mène un raccourci, sans l'ouvrir ni le réparer.
use crate::{etendre, u16z};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};
use windows_core::{Interface, Result, HSTRING};

pub fn cible(f: &Path) -> Option<PathBuf> {
    let lire = || -> Result<String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            s.cast::<IPersistFile>()?.Load(&HSTRING::from(f.as_os_str()), STGM_READ)?;
            let mut v = [0u16; 1024];
            s.GetPath(&mut v, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            Ok(u16z(&v))
        }
    };
    lire().ok().filter(|s| !s.is_empty()).map(|s| PathBuf::from(etendre(&s)))
}
/// Pour fabriquer un faux PC.
pub fn ecrire(f: &Path, cible: &Path) -> std::result::Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(crate::dire)?;
        s.SetPath(&HSTRING::from(cible.as_os_str())).map_err(crate::dire)?;
        s.cast::<IPersistFile>().and_then(|p| p.Save(&HSTRING::from(f.as_os_str()), true)).map_err(crate::dire)
    }
}
