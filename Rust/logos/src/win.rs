//! Les fenêtres et les écrans, vus par Windows.
use crate::base::{etroit, large, p};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, GetMonitorInfoW, GetWindowRgnBox, MonitorFromWindow, DISPLAY_DEVICEW, HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST, RGN_ERROR};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Le numéro d'une fenêtre, qui peut passer d'un fil à l'autre.
pub type Fen = isize;
pub fn h(f: Fen) -> HWND {
    HWND(f as _)
}
pub fn n(f: HWND) -> Fen {
    f.0 as isize
}
pub fn place(f: Fen) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h(f), &mut r) }.is_ok().then_some(r)
}
pub fn visible(f: Fen) -> bool {
    unsafe { IsWindowVisible(h(f)) }.as_bool()
}
pub fn existe(f: Fen) -> bool {
    unsafe { IsWindow(Some(h(f))) }.as_bool()
}
/// La fenêtre de cette classe dans une autre, après une première.
pub fn dedans(parent: Option<HWND>, apres: Fen, classe: &str) -> Option<Fen> {
    let c = large(classe);
    unsafe { FindWindowExW(parent, (apres != 0).then(|| h(apres)), p(&c), PCWSTR::null()) }.ok().map(n)
}
fn de_classe(c: &str) -> impl Iterator<Item = Fen> + '_ {
    std::iter::successors(dedans(None, 0, c), move |f| dedans(None, *f, c))
}
/// La fenêtre où la barre d'Opti Monor (Rust/barre) reçoit les icônes des programmes : elle a la même classe que celle de Windows, et cette marque.
fn d_opti_monor(f: Fen) -> bool {
    !unsafe { GetPropW(h(f), w!("OptiMonor.Plateau")) }.is_invalid()
}
/// Les barres des tâches de Windows : la principale, puis celles des autres écrans.
pub fn barres() -> Vec<Fen> {
    ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"].iter().flat_map(|c| de_classe(c)).filter(|f| !d_opti_monor(*f)).collect()
}
/// La barre d'Opti Monor tient la place de celle de Windows : elle montre déjà les batteries, et c'est elle qui cache et qui rend.
pub fn remplacee() -> bool {
    de_classe("Shell_TrayWnd").any(d_opti_monor)
}
pub fn echelle(f: Fen) -> f32 {
    unsafe { GetDpiForWindow(h(f)) }.max(96) as f32 / 96.0
}
/// Découpée jusqu'au vide : elle est là, mais rien ne se voit.
pub fn vide(f: Fen) -> bool {
    let mut r = RECT::default();
    let sorte = unsafe { GetWindowRgnBox(h(f), &mut r) };
    const RIEN: i32 = 1;
    sorte != RGN_ERROR && sorte.0 == RIEN
}
pub fn titre(f: Fen) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetWindowTextW(h(f), &mut b) };
    etroit(&b[..n.max(0) as usize])
}
pub fn chaque_fenetre(mut quoi: impl FnMut(Fen)) {
    unsafe extern "system" fn une(f: HWND, l: LPARAM) -> windows::core::BOOL {
        (*(l.0 as *mut &mut dyn FnMut(Fen)))(n(f));
        true.into()
    }
    let mut quoi: &mut dyn FnMut(Fen) = &mut quoi;
    unsafe { _ = EnumWindows(Some(une), LPARAM(&mut quoi as *mut _ as isize)) };
}
pub fn envoyer(f: Fen, message: u32) {
    unsafe { _ = PostMessageW(Some(h(f)), message, WPARAM(0), LPARAM(0)) };
}

pub fn moniteur(f: Fen) -> HMONITOR {
    unsafe { MonitorFromWindow(h(f), MONITOR_DEFAULTTONEAREST) }
}
fn infos(m: HMONITOR) -> Option<MONITORINFOEXW> {
    let mut i = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
    unsafe { GetMonitorInfoW(m, &mut i.monitorInfo) }.as_bool().then_some(i)
}
/// Tout l'écran, puis la place laissée aux fenêtres.
pub fn ecran(m: HMONITOR) -> Option<(RECT, RECT)> {
    infos(m).map(|i| (i.monitorInfo.rcMonitor, i.monitorInfo.rcWork))
}
/// Identifiant stable de l'écran : le même que dans l'onglet Écrans.
pub fn nom_ecran(m: HMONITOR) -> String {
    let Some(i) = infos(m) else { return String::new() };
    const NOM_COMPLET: u32 = 1;
    let mut a = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    let oui = unsafe { EnumDisplayDevicesW(PCWSTR(i.szDevice.as_ptr()), 0, &mut a, NOM_COMPLET) }.as_bool();
    let id = etroit(&a.DeviceID);
    if oui && !id.is_empty() { id } else { etroit(&i.szDevice) }
}
/// La fenêtre de devant couvre-t-elle tout son écran ? Un jeu, souvent.
pub fn plein_ecran() -> bool {
    let f = n(unsafe { GetForegroundWindow() });
    let (Some(r), Some((e, _))) = (place(f), ecran(moniteur(f))) else { return false };
    f != 0 && r.left <= e.left && r.top <= e.top && r.right >= e.right && r.bottom >= e.bottom
}
/// Le thème de la barre des tâches.
pub fn clair() -> bool {
    crate::registre::Cle::moi("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", false).and_then(|c| c.nombre("SystemUsesLightTheme")).unwrap_or(0) != 0
}
