//! L'icône est-elle bien posée près de l'horloge ? Demande à Windows, ne clique sur rien.
use windows::core::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
fn main() {
    unsafe {
        let f = FindWindowW(w!("Monorxc.Melangeur"), None).expect("mélangeur fermé");
        let n = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: f, uID: 1, ..Default::default() };
        println!("{:?}", Shell_NotifyIconGetRect(&n));
    }
}
