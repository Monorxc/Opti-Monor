//! Un faux désinstallateur pour les essais, sans fenêtre. Comme beaucoup de vrais : il se copie ailleurs, lance sa copie et se ferme ; c'est la copie qui travaille.
//! Il refuse tout ce qui n'est pas un dossier d'essai et une clé d'essai.
#![windows_subsystem = "windows"]
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [quoi, dossier, cle, temp] = &a[..] else { std::process::exit(2) };
    if !dossier.contains("\\EssaiDesinstaller-") || !cle.starts_with("Software\\OptiMonorEssai\\") {
        std::process::exit(3);
    }
    match quoi.as_str() {
        "annuler" => std::process::exit(1602),
        "copie" => {
            let c = PathBuf::from(temp).join("Au_.exe");
            std::fs::copy(std::env::current_exe().unwrap(), &c).unwrap();
            Command::new(&c).args(["vrai", dossier, cle, temp]).spawn().unwrap();
        }
        "vrai" => {
            std::thread::sleep(std::time::Duration::from_millis(700));
            // Il oublie le reste, comme les vrais.
            let _ = std::fs::remove_file(PathBuf::from(dossier).join("fauxprog.exe"));
            let _ = std::fs::remove_file(PathBuf::from(dossier).join("uninst.exe"));
            let ok = Command::new("reg.exe").args(["delete", &format!("HKCU\\{cle}"), "/f"]).creation_flags(0x0800_0000).status();
            std::process::exit(if ok.is_ok_and(|s| s.success()) { 0 } else { 1 });
        }
        _ => std::process::exit(2),
    }
}
