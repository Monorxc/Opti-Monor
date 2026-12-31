//! Les bureaux virtuels de Windows, lus juste avant que l'Explorateur parte : la barre reprend les mêmes, avec les mêmes fenêtres.
//!
//! `IVirtualDesktopManager` est la voie officielle, et ne dit que l'identifiant du bureau d'une fenêtre. Leur nombre et leur ordre sont dans le
//! registre, à un endroit que Microsoft ne documente pas : s'il change, rien n'est repris et tout reste sur un seul bureau.
use crate::fenetres::{self, h};
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWM_CLOAKED_SHELL};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY};
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Default, PartialEq)]
pub struct Anciens {
    pub nombre: usize,
    pub ici: usize,
    pub ou: Vec<(isize, usize)>,
}
fn valeur(nom: PCWSTR) -> Option<Vec<u8>> {
    let mut v = vec![0u8; 16 * 256];
    let mut n = v.len() as u32;
    let cle = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops");
    unsafe { RegGetValueW(HKEY_CURRENT_USER, cle, nom, RRF_RT_REG_BINARY, None, Some(v.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    v.truncate(n as usize);
    Some(v)
}
/// Des identifiants de seize octets, à la suite. Une longueur bancale : ce n'est plus ce que nous connaissons.
fn identifiants(v: &[u8]) -> Vec<GUID> {
    if v.len() % 16 != 0 {
        return vec![];
    }
    let un = |c: &[u8]| {
        let n = |d: usize| u16::from_le_bytes([c[d], c[d + 1]]);
        GUID { data1: u32::from_le_bytes([c[0], c[1], c[2], c[3]]), data2: n(4), data3: n(6), data4: std::array::from_fn(|i| c[8 + i]) }
    };
    v.chunks_exact(16).map(un).collect()
}
fn ranger(tous: &[GUID], courant: Option<GUID>, fenetres: &[(isize, GUID)]) -> Option<Anciens> {
    let rang = |g: &GUID| tous.iter().position(|t| t == g);
    let ici = rang(&courant?)?;
    (tous.len() > 1).then(|| Anciens { nombre: tous.len(), ici, ou: fenetres.iter().filter_map(|(f, g)| Some((*f, rang(g)?))).collect() })
}
fn directeur() -> Option<IVirtualDesktopManager> {
    // Un Explorateur figé ferait attendre la barre.
    let b = *crate::explorateur::barres().first()?;
    if unsafe { IsHungAppWindow(HWND(b as _)) }.as_bool() {
        return None;
    }
    unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL) }.ok()
}
/// Rien quand il n'y en a qu'un, ou que Windows ne dit plus lesquels.
pub fn lire() -> Option<Anciens> {
    let tous = identifiants(&valeur(w!("VirtualDesktopIDs"))?);
    if tous.len() < 2 {
        return None;
    }
    let d = directeur()?;
    let v: Vec<(isize, GUID)> = fenetres::toutes()
        .into_iter()
        .filter(|f| unsafe { IsWindowVisible(h(*f)) }.as_bool() && fenetres::meme_masquee(h(*f)))
        .filter_map(|f| Some((f, unsafe { d.GetWindowDesktopId(h(f)) }.ok()?)))
        .collect();
    let courant = valeur(w!("CurrentVirtualDesktop")).and_then(|c| identifiants(&c).first().copied());
    // Pas écrit sur toutes les versions : celui d'une fenêtre qui est à l'écran.
    let vu = || v.iter().find(|(f, _)| !fenetres::masquee(h(*f))).map(|x| x.1);
    ranger(&tous, courant.or_else(vu), &v)
}
/// Les fenêtres ouvertes que Windows masque parce qu'elles sont sur un autre de ses bureaux. Mesuré : si l'Explorateur partait maintenant, elles
/// resteraient masquées, et aucun programme n'a le droit de retirer ce masque.
pub fn masquees() -> Vec<isize> {
    let v: Vec<isize> = fenetres::toutes().into_iter().filter(|f| unsafe { IsWindowVisible(h(*f)) }.as_bool() && par_windows(h(*f))).collect();
    let Some(d) = (!v.is_empty()).then(directeur).flatten() else { return vec![] };
    v.into_iter().filter(|f| unsafe { d.IsWindowOnCurrentVirtualDesktop(h(*f)) }.is_ok_and(|ici| !ici.as_bool())).collect()
}
/// Masquée par l'Explorateur, et pas par son propre programme.
pub fn par_windows(f: HWND) -> bool {
    let mut m = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(f, DWMWA_CLOAKED, &mut m as *mut _ as _, 4) };
    m & DWM_CLOAKED_SHELL != 0
}
/// Cette fenêtre masquée l'est parce qu'elle est sur un autre bureau de Windows, et pas parce que son programme dort.
pub fn sur_un_autre(f: HWND) -> bool {
    directeur().and_then(|d| unsafe { d.IsWindowOnCurrentVirtualDesktop(f) }.ok()).is_some_and(|ici| !ici.as_bool())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn dans_leur_ordre() {
        let o: Vec<u8> = (0..48).collect();
        let g = identifiants(&o);
        assert_eq!((g.len(), g[0]), (3, GUID::from_u128(0x03020100_0504_0706_0809_0a0b0c0d0e0f)));
        assert!(identifiants(&o[..40]).is_empty(), "une autre forme : rien n'est repris");
        let a = ranger(&g, Some(g[1]), &[(10, g[2]), (11, g[1]), (12, GUID::zeroed())]).unwrap();
        assert_eq!(a, Anciens { nombre: 3, ici: 1, ou: vec![(10, 2), (11, 1)] });
        assert_eq!(ranger(&g, None, &[]), None);
        assert_eq!(ranger(&g[..1], Some(g[0]), &[]), None);
    }
}
