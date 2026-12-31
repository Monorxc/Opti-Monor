//! Un fichier tiré au-dessus de la barre. Elle ne le prend jamais : elle s'ouvre, et met devant le programme survolé.
use crate::M_DEPOT;
use std::cell::Cell;
use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::{HWND, LPARAM, POINTL, WPARAM};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, DROPEFFECT, DROPEFFECT_NONE};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[implement(IDropTarget)]
struct Depot {
    f: HWND,
    vu: Cell<Option<(i32, i32)>>,
}
impl Depot_Impl {
    fn dire(&self, p: Option<&POINTL>, effet: *mut DROPEFFECT) {
        let p = p.map(|p| (p.x, p.y));
        if self.vu.replace(p) != p {
            let ou = p.map_or(0, |p| (p.0 as u32 as u64) | (p.1 as u32 as u64) << 32);
            let _ = unsafe { PostMessageW(Some(self.f), M_DEPOT, WPARAM(p.is_some() as usize), LPARAM(ou as isize)) };
        }
        if !effet.is_null() {
            unsafe { *effet = DROPEFFECT_NONE };
        }
    }
}
impl IDropTarget_Impl for Depot_Impl {
    fn DragEnter(&self, _: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, effet: *mut DROPEFFECT) -> Result<()> {
        self.dire(Some(p), effet);
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, effet: *mut DROPEFFECT) -> Result<()> {
        self.dire(Some(p), effet);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.dire(None, std::ptr::null_mut());
        Ok(())
    }
    fn Drop(&self, _: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effet: *mut DROPEFFECT) -> Result<()> {
        self.dire(None, effet);
        Ok(())
    }
}
/// Cette fenêtre sera prévenue des fichiers tirés au-dessus d'elle. Windows l'oublie avec elle.
pub fn ecouter(f: HWND) -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        RegisterDragDrop(f, &IDropTarget::from(Depot { f, vu: Cell::new(None) }))
    }
}
/// Où elle est, d'après le message.
pub fn point(w: WPARAM, l: LPARAM) -> Option<windows::Win32::Foundation::POINT> {
    (w.0 != 0).then(|| windows::Win32::Foundation::POINT { x: l.0 as u64 as u32 as i32, y: (l.0 as u64 >> 32) as u32 as i32 })
}
