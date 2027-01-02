//! L'icône, le nom et la compatibilité du programme. Sans les outils de Windows (rc.exe), le programme se fabrique quand même, sans icône.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=ressources");
    let Some(rc) = outil() else {
        println!("cargo:warning=rc.exe introuvable : le programme n'aura pas d'icône.");
        return;
    };
    let ici = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let sortie = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    let virgules = v.replace('.', ",");
    for (prog, dit) in [("Taches", "Opti Monor Gestionnaire des tâches"), ("Taches-relais", "Opti Monor Gestionnaire des tâches, relais")] {
    let texte = format!(
        r#"#pragma code_page(65001)
1 ICON "Taches.ico"
1 24 "Taches.manifest"
1 VERSIONINFO
FILEVERSION {virgules},0
PRODUCTVERSION {virgules},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040C04B0"
    BEGIN
      VALUE "CompanyName", "Monorxc"
      VALUE "FileDescription", "{dit}"
      VALUE "FileVersion", "{v}"
      VALUE "ProductName", "Opti Monor"
      VALUE "ProductVersion", "{v}"
      VALUE "OriginalFilename", "{prog}.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x040C, 1200
  END
END
"#
    );
    let (de, res) = (sortie.join(format!("{prog}.rc")), sortie.join(format!("{prog}.res")));
    std::fs::write(&de, texte).unwrap();
    let fait = Command::new(&rc).arg("/nologo").arg("/i").arg(ici.join("ressources")).arg("/fo").arg(&res).arg(&de).output();
    match fait {
        Ok(o) if o.status.success() => println!("cargo:rustc-link-arg-bin={prog}={}", res.display()),
        Ok(o) => println!("cargo:warning=icône : {}", String::from_utf8_lossy(&o.stdout).replace(['\r', '\n'], " ")),
        Err(e) => println!("cargo:warning=icône : {e}"),
    }
    }
}
/// Le rc.exe le plus récent des outils de Windows.
fn outil() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var("ProgramFiles(x86)").ok()?).join(r"Windows Kits\10\bin");
    let mut v: Vec<PathBuf> = std::fs::read_dir(base).ok()?.flatten().map(|d| d.path().join(r"x64\rc.exe")).filter(|p| p.is_file()).collect();
    v.sort();
    v.pop()
}
