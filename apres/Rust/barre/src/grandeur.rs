//! Une fenêtre montrée en vraie grandeur, là où elle est, pendant que la souris reste sur son aperçu. C'est Windows qui la dessine,
//! dans une fenêtre à nous que la souris traverse et qui n'existe qu'à ce moment-là. La vraie fenêtre ne bouge pas.
use crate::fenetres;
use crate::surface::CLASSE;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Grandeur {
    f: HWND,
    lien: isize,
    /// La fenêtre montrée.
    pub de: isize,
    opacite: u8,
}

impl Grandeur {
    /// `sous` : nos fenêtres, qui restent devant.
    pub fn nouvelle(de: isize, sous: &[HWND], tout_de_suite: bool) -> Result<Grandeur> {
        let r = fenetres::place(de);
        unsafe {
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
            let f = CreateWindowExW(ex, CLASSE, w!("Barre Opti Monor - vraie grandeur"), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            let mut g = Grandeur { f, lien: 0, de, opacite: if tout_de_suite { 255 } else { 0 } };
            SetLayeredWindowAttributes(f, COLORREF(0), 255, LWA_ALPHA)?;
            g.lien = DwmRegisterThumbnail(f, HWND(de as _))?;
            g.regler()?;
            #[cfg(feature = "scenario")]
            let dessous = crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed);
            #[cfg(not(feature = "scenario"))]
            let dessous = false;
            let apres = if dessous { HWND_BOTTOM } else { la_plus_basse(sous).unwrap_or(HWND_TOPMOST) };
            SetWindowPos(f, Some(apres), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW)?;
            Ok(g)
        }
    }
    fn regler(&self) -> Result<()> {
        let mut r = RECT::default();
        unsafe {
            GetClientRect(self.f, &mut r)?;
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: r, opacity: self.opacite, fVisible: true.into(), ..Default::default() };
            DwmUpdateThumbnailProperties(self.lien, &p)
        }
    }
    /// Un peu plus visible. Vrai s'il en reste.
    pub fn apparaitre(&mut self) -> bool {
        self.opacite = self.opacite.saturating_add(43);
        self.regler().is_ok() && self.opacite < 255
    }
    #[cfg(feature = "scenario")]
    pub fn a_l_ecran(&self) -> (bool, RECT) {
        let mut r = RECT::default();
        unsafe { (GetWindowRect(self.f, &mut r).is_ok() && IsWindowVisible(self.f).as_bool(), r) }
    }
}
impl Drop for Grandeur {
    fn drop(&mut self) {
        unsafe {
            if self.lien != 0 {
                let _ = DwmUnregisterThumbnail(self.lien);
            }
            let _ = DestroyWindow(self.f);
        }
    }
}
/// Celle de ces fenêtres qui a toutes les autres au-dessus d'elle.
fn la_plus_basse(v: &[HWND]) -> Option<HWND> {
    let rang = |f: HWND| {
        let mut p = f;
        (0..2000).take_while(|_| unsafe { GetWindow(p, GW_HWNDPREV) }.is_ok_and(|x| { p = x; !x.is_invalid() })).count()
    };
    v.iter().copied().max_by_key(|f| rang(*f))
}
