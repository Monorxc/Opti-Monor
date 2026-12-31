//! Un programme à fermer, pour les essais : `temoin.exe [fenetre|tetu|fige|cache] [enfants]`. Il s'en va tout seul après deux minutes.
#![windows_subsystem = "windows"]
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_CLOSE if std::env::args().nth(1).as_deref() == Some("tetu") => return LRESULT(0),
            WM_TIMER => std::process::exit(9),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(f, m, w, l),
        }
        LRESULT(0)
    }
}
fn main() -> Result<()> {
    let mots: Vec<String> = std::env::args().skip(1).collect();
    let quoi = mots.first().map_or("fenetre", |s| s.as_str());
    let n: u32 = mots.get(1).and_then(|n| n.parse().ok()).unwrap_or(0);
    for _ in 0..n {
        let _ = std::process::Command::new(std::env::current_exe().unwrap()).args(["cache", &(n / 2).to_string()]).spawn();
    }
    if quoi == "cache" {
        std::thread::sleep(std::time::Duration::from_secs(120));
        return Ok(());
    }
    unsafe {
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: i, lpszClassName: w!("OptiMonorTemoin"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let f = CreateWindowExW(Default::default(), w!("OptiMonorTemoin"), &HSTRING::from(format!("Témoin {quoi}")), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 40, 40, 360, 200, None, None, Some(i), None)?;
        SetTimer(Some(f), 1, 120_000, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            if quoi == "fige" {
                std::thread::sleep(std::time::Duration::from_secs(120));
            }
        }
    }
    Ok(())
}
