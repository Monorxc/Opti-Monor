//! La fenêtre « Exécuter » de Windows elle-même, une seule à la fois : redemandée, elle revient devant, comme sous l'Explorateur.
use crate::noter;
use std::cell::RefCell;
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! { static ICI: RefCell<Option<(Child, Instant)>> = const { RefCell::new(None) }; }

fn fenetre_de(pid: u32) -> Option<HWND> {
    let mut f = HWND::default();
    loop {
        f = unsafe { FindWindowExW(None, Some(f), w!("#32770"), None) }.ok()?;
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(f, Some(&mut p)) };
        if p == pid && unsafe { IsWindowVisible(f) }.as_bool() {
            return Some(f);
        }
    }
}
pub fn ouvrir() {
    ICI.with(|i| {
        let mut i = i.borrow_mut();
        if let Some((c, quand)) = i.as_mut().and_then(|(c, q)| matches!(c.try_wait(), Ok(None)).then_some((c, *q))) {
            if let Some(f) = fenetre_de(c.id()) {
                let _ = unsafe { SetForegroundWindow(f) };
                return;
            }
            // Elle s'ouvre. Au-delà, ce programme ne sert plus à rien pour nous : une autre le remplace.
            if quand.elapsed() < Duration::from_secs(3) {
                return;
            }
        }
        // Depuis le dossier de la personne, comme sous Windows : c'est là que s'ouvre une invite de commandes.
        let mut c = Command::new("rundll32.exe");
        if let Some(d) = std::env::var_os("USERPROFILE").filter(|d| std::path::Path::new(d).is_dir()) {
            c.current_dir(d);
        }
        match c.arg("shell32.dll,#61").spawn() {
            Ok(c) => {
                *i = Some((c, Instant::now()));
                // « calc » ou « ms-settings: » y sont souvent tapés, et c'est elle qui les ouvre, pas nous.
                crate::magasin::ouvrir(None);
            }
            Err(e) => noter(&format!("Exécuter : {e}")),
        }
    });
}
