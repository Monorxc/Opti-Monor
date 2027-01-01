//! Un faux PC agréable à regarder, pour photographier l'écran : programmes et éditeurs inventés. `faux_pc <dossier EssaiDesinstaller-…> <Software\OptiMonorEssai\…>`, ou `faux_pc effacer <dossier> <clé>`.
use desinstaller::{coffre, lieux::effacer_essai, raccourcis, taches, Lieux};
use std::path::{Path, PathBuf};

const U: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
fn fichier(f: PathBuf, n: usize) -> PathBuf {
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, vec![1u8; n]).unwrap();
    f
}
fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let effacer = a[0] == "effacer";
    if effacer {
        a.remove(0);
    }
    let (base, cle) = (PathBuf::from(&a[0]), a[1].as_str());
    assert!(base.is_absolute() && base.file_name().unwrap().to_string_lossy().starts_with("EssaiDesinstaller-") && cle.starts_with("Software\\OptiMonorEssai\\"));
    let _ = std::fs::remove_dir_all(&base);
    effacer_essai(cle);
    if effacer {
        return;
    }
    let l = Lieux::essai(&base, cle);
    l.racines.iter().chain(&l.temporaires).for_each(|r| std::fs::create_dir_all(r).unwrap());
    let t = |c: &str, nom: &str, s: &str| l.registre.ecrire_texte_essai(c, nom, s).unwrap();
    l.registre.ecrire_nombre_essai("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\faux", "MaxCapacity", 1024).unwrap();
    std::fs::create_dir_all(base.join("Corbeille")).unwrap();
    // Fabriqué par « cargo build », à côté du dossier des exemples.
    let ici = std::env::current_exe().unwrap().ancestors().map(|d| d.join("faux_desinstalleur.exe")).find(|f| f.is_file()).expect("lance d'abord « cargo build --bins --examples »");
    let windows = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");
    // Nom, éditeur, version, date, Mo annoncés, icône empruntée, ce que fait son désinstallateur.
    for (nom, editeur, version, date, mo, dessin, quoi) in [
        ("Tambourin", "Vague Bleue", "4.2.0", "20261103", 312, "sndvol.exe", "copie"),
        ("Papier Plume", "Studio Boréal", "2.8.1", "20260918", 96, "notepad.exe", "annuler"),
        ("Loupe Claire", "Studio Boréal", "1.4", "20260402", 41, "magnify.exe", "copie"),
        ("Calculine", "Petit Chiffre", "10.0.3", "20251220", 18, "calc.exe", "absent"),
        ("Carnet de Formes", "Ateliers Mirabelle", "3.1", "20260627", 540, "charmap.exe", "copie"),
        ("Microsoft Visual C++ 2015-2022 Redistributable (x64)", "Microsoft Corporation", "14.44", "20260110", 21, "", "copie"),
    ] {
        let k = format!("{U}\\{}", nom.replace(' ', ""));
        let d = l.programmes[0].join(editeur).join(nom);
        let exe = d.join("fauxprog.exe");
        fichier(d.join("donnees\\contenu.bin"), 400_000);
        if dessin.is_empty() || std::fs::copy(windows.join(dessin), &exe).is_err() {
            fichier(exe.clone(), 1000);
        } else {
            t(&k, "DisplayIcon", &exe.display().to_string());
        }
        std::fs::copy(&ici, d.join("uninst.exe")).unwrap();
        for (n, v) in [("DisplayName", nom), ("Publisher", editeur), ("DisplayVersion", version), ("InstallDate", date), ("InstallLocation", &d.display().to_string())] {
            t(&k, n, v);
        }
        let outil = d.join(if quoi == "absent" { "parti.exe" } else { "uninst.exe" });
        t(&k, "UninstallString", &format!("\"{}\" {quoi} \"{}\" \"{cle}\\HKLM\\{}\" \"{}\"", outil.display(), d.display(), &k[5..], l.temporaires[0].display()));
        l.registre.ecrire_nombre_essai(&k, "EstimatedSize", mo * 1024).unwrap();
    }
    // Ce que Tambourin laisse derrière lui.
    let d = l.programmes[0].join("Vague Bleue\\Tambourin");
    let exe = d.join("fauxprog.exe");
    fichier(l.donnees[1].join("Tambourin\\reglages.json"), 24_000);
    fichier(l.donnees[0].join("Tambourin\\Saves\\morceau.sav"), 900_000);
    fichier(l.donnees[2].join("Vague Bleue\\Tambourin\\cache.bin"), 6_300_000);
    for m in [l.menus[1].join("Tambourin.lnk"), l.bureaux[0].join("Tambourin.lnk")] {
        std::fs::create_dir_all(m.parent().unwrap()).unwrap();
        raccourcis::ecrire(Path::new(&m), &exe).unwrap();
    }
    t("HKLM\\SOFTWARE\\Tambourin", "Dossier", &d.display().to_string());
    t("HKCU\\Software\\Vague Bleue\\Tambourin", "Langue", "fr");
    t("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "Tambourin", &format!("\"{}\" --discret", exe.display()));
    let s = "HKLM\\SYSTEM\\CurrentControlSet\\Services\\TambourinSon";
    t(s, "ImagePath", &format!("\"{}\" -service", exe.display()));
    l.registre.ecrire_nombre_essai(s, "Type", 0x10).unwrap();
    taches::remettre(&l, &taches::Tache { chemin: "\\Tambourin mise à jour".into(), xml: format!("<Task><Exec><Command>\"{}\"</Command></Exec></Task>", exe.display()) }).unwrap();
    // D'anciennes sauvegardes, deux vieilles et une récente.
    let ici = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    for (jours, octets) in [(90, 700_000), (45, 300_000), (3, 200_000)] {
        let c = coffre::neuf(&format!("{}-0", ici - jours * 86400), &l).unwrap();
        fichier(c.dossier.join("registre-pc.reg"), octets);
    }
}
