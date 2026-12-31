//! L'icône, le nom et la compatibilité du programme. Sans les outils de Windows (rc.exe), le programme se fabrique quand même, sans icône.
use std::path::{Path, PathBuf};
use std::process::Command;

/// Ce que seule la barre ouverte utilise. Le secours et l'aide n'en ont pas besoin : sans ces bibliothèques, ils tiennent dans presque rien.
const PLUS_TARD: [&str; 20] = ["d2d1", "d3d11", "dwrite", "dxgi", "dcomp", "dwmapi", "gdi32", "ole32", "oleaut32", "propsys", "shell32", "shlwapi", "iphlpapi", "coremessaging", "powrprof",
    "combase", "userenv", "advapi32", "api-ms-win-core-winrt-l1-1-0", "api-ms-win-shcore-scaling-l1-1-1"];

fn main() {
    println!("cargo:rerun-if-changed=ressources");
    for d in PLUS_TARD {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{d}.dll");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    // Une bibliothèque de la liste que le programme n'utilise pas : rien à signaler.
    println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
    let Some(rc) = outil() else {
        println!("cargo:warning=rc.exe introuvable : le programme n'aura pas d'icône.");
        return;
    };
    let ici = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    // Le logo de l'application, là où il est déjà.
    let logo = ici.join(r"..\..\Application\Lanceur");
    for (nom, quoi) in [("Barre", "Opti Monor Barre des tâches"), ("Depart", "Opti Monor Ouverture de session")] {
        habiller(nom, quoi, &rc, &ici, &logo);
    }
}
/// L'icône et la fiche d'un de nos deux programmes.
fn habiller(nom: &str, quoi: &str, rc: &Path, ici: &Path, logo: &Path) {
    let sortie = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let v = std::env::var("CARGO_PKG_VERSION").unwrap();
    let virgules = v.replace('.', ",");
    let texte = format!(
        r#"#pragma code_page(65001)
1 ICON "Logo.ico"
1 24 "Barre.manifest"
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
      VALUE "FileDescription", "{quoi}"
      VALUE "FileVersion", "{v}"
      VALUE "ProductName", "Opti Monor"
      VALUE "ProductVersion", "{v}"
      VALUE "OriginalFilename", "{nom}.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x040C, 1200
  END
END
"#
    );
    let (de, res) = (sortie.join(format!("{nom}.rc")), sortie.join(format!("{nom}.res")));
    std::fs::write(&de, texte).unwrap();
    let fait = Command::new(rc).arg("/nologo").arg("/i").arg(ici.join("ressources")).arg("/i").arg(logo).arg("/fo").arg(&res).arg(&de).output();
    match fait {
        Ok(o) if o.status.success() => println!("cargo:rustc-link-arg-bin={nom}={}", res.display()),
        Ok(o) => println!("cargo:warning=icône : {}", String::from_utf8_lossy(&o.stdout).replace(['\r', '\n'], " ")),
        Err(e) => println!("cargo:warning=icône : {e}"),
    }
}
/// Le rc.exe le plus récent des outils de Windows.
fn outil() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var("ProgramFiles(x86)").ok()?).join(r"Windows Kits\10\bin");
    let mut v: Vec<PathBuf> = std::fs::read_dir(base).ok()?.flatten().map(|d| d.path().join(r"x64\rc.exe")).filter(|p| p.is_file()).collect();
    v.sort();
    v.pop()
}
