//! Ouvrir Opti Monor depuis le bureau ou le menu Démarrer. Même logique que Liens.ps1.
//! Un raccourci se reconnaît à ce qu'il ouvre, pas à son nom : celui fait à la main compte aussi, et ceux des autres programmes ne sont jamais touchés.
use crate::donnees::{effet, Dossier};
use crate::pc::{self, Rendu};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Bureau,
    Demarrer,
}
pub const PLACES: [Place; 2] = [Place::Bureau, Place::Demarrer];
impl Place {
    pub fn cle(self) -> &'static str {
        if self == Place::Bureau { "Bureau" } else { "Demarrer" }
    }
    pub fn de(cle: &str) -> Option<Place> {
        PLACES.into_iter().find(|p| p.cle() == cle)
    }
    pub fn nom(self) -> &'static str {
        if self == Place::Bureau { "Raccourci sur le bureau" } else { "Dans le menu Démarrer" }
    }
    pub fn court(self) -> &'static str {
        if self == Place::Bureau { "bureau" } else { "menu Démarrer" }
    }
    pub fn dossier(self) -> Option<PathBuf> {
        let quoi = if self == Place::Bureau { FOLDERID_Desktop } else { FOLDERID_Programs };
        unsafe {
            let p = SHGetKnownFolderPath(&quoi, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s.map(PathBuf::from)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lien {
    pub fichier: PathBuf,
    /// Faux : il mène à un dossier déplacé ou supprimé depuis.
    pub ici: bool,
}
/// Ce que Windows a répondu pour les deux places, dans l'ordre de `PLACES`.
pub type Lus = [Vec<Lien>; 2];

/// Ce qu'un raccourci fait d'ici doit ouvrir : cette version-ci, et pas la 1.11.3 posée à côté d'elle.
fn ouvre(d: &Dossier) -> PathBuf {
    std::env::current_exe().ok().filter(|x| x.file_name().is_some_and(|n| n.eq_ignore_ascii_case(APERCU))).unwrap_or_else(|| d.exe())
}
/// Un programme livré avec Opti Monor (compagnons.rs), dans le menu Démarrer : il s'y ouvre tout seul, avec son icône.
pub fn a_son_lien(exe: &Path) -> bool {
    Place::Demarrer.dossier().is_some_and(|x| lire_de(&x, exe).iter().any(|l| l.ici))
}
pub fn regler_le_sien(exe: &Path, titre: &str, oui: bool) -> Rendu<()> {
    let x = Place::Demarrer.dossier().ok_or_else(|| crate::langue::t("Windows n'a pas répondu."))?;
    if oui { ajouter_sous(&x, exe, titre) } else { enlever_de(&x, exe) }
}
const APERCU: &str = crate::donnees::PROGRAMME;

fn cible(f: &Path) -> Option<String> {
    pc::com();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(f), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(pc::u16z(&b))
    }
}
/// Les raccourcis d'un dossier qui ouvrent Opti Monor.
pub fn lire_de(dossier: &Path, exe: &Path) -> Vec<Lien> {
    let exe = exe.display().to_string().to_lowercase();
    // Un lien cassé n'est à nous que s'il menait au même programme : « Barre.exe » tout court peut venir d'ailleurs.
    let noms: Vec<String> = match exe.rsplit_once("\\application\\lanceur\\") {
        Some((_, nom)) => vec![format!("\\application\\lanceur\\{nom}")],
        None => ["\\opti monor.exe", "\\optimonorrust.exe"].map(String::from).to_vec(),
    };
    let mut v: Vec<PathBuf> = std::fs::read_dir(dossier).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) && f.is_file()).collect();
    v.sort();
    v.into_iter().filter_map(|fichier| {
        let c = cible(&fichier)?;
        let bas = c.to_lowercase();
        if bas == exe {
            Some(Lien { fichier, ici: true })
        } else {
            (noms.iter().any(|x| bas.ends_with(x)) && !Path::new(&c).is_file()).then_some(Lien { fichier, ici: false })
        }
    }).collect()
}
/// Les dossiers que les raccourcis du bureau et du menu Démarrer ouvrent encore.
pub fn dossiers_connus() -> Vec<PathBuf> {
    let liens = PLACES.into_iter().filter_map(|p| p.dossier()).flat_map(|x| std::fs::read_dir(x).into_iter().flatten().flatten()).map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")));
    liens.filter_map(|f| cible(&f)).map(PathBuf::from).filter(|c| c.file_name().is_some_and(|n| n.eq_ignore_ascii_case(crate::donnees::PROGRAMME))).filter_map(|c| c.parent().map(Path::to_path_buf)).collect()
}
pub fn lire(d: &Dossier) -> Lus {
    PLACES.map(|p| p.dossier().map(|x| lire_de(&x, &ouvre(d))).unwrap_or_default())
}
/// Pour « Retirer Opti Monor » : ceux des deux versions du dossier.
pub fn lire_tous(d: &Dossier) -> Lus {
    PLACES.map(|p| p.dossier().map(|x| [ouvre(d), d.ancien()].iter().flat_map(|e| lire_de(&x, e)).collect()).unwrap_or_default())
}
fn ajouter(dossier: &Path, exe: &Path) -> Rendu<()> {
    ajouter_sous(dossier, exe, if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(APERCU)) { "Opti Monor Rust" } else { "Opti Monor" })
}
fn ajouter_sous(dossier: &Path, exe: &Path, titre: &str) -> Rendu<()> {
    let lus = lire_de(dossier, exe);
    if lus.iter().any(|l| l.ici) {
        return Ok(());
    }
    // Celui qui ne mène plus nulle part est réparé, sans en ajouter un deuxième. Sinon, un nom que rien d'autre n'a pris.
    let fichier = lus.first().map(|l| l.fichier.clone()).unwrap_or_else(|| {
        let nom = |n: u32| dossier.join(if n < 2 { format!("{titre}.lnk") } else { format!("{titre} ({n}).lnk") });
        (1..).map(nom).find(|f| !f.exists()).unwrap_or_else(|| nom(1))
    });
    effet(&format!("raccourci écrit : {}", fichier.display()), || {
        pc::com();
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let chemin = HSTRING::from(exe);
            l.SetPath(&chemin)?;
            l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
            l.SetIconLocation(&chemin, 0)?;
            l.SetDescription(&HSTRING::from(titre))?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(fichier.as_path()), true)
        }
    })
}
fn enlever_de(dossier: &Path, exe: &Path) -> Rendu<()> {
    // Un raccourci tenu par un autre programme n'empêche pas d'enlever les autres.
    lire_de(dossier, exe).into_iter().filter(|l| l.ici).fold(Ok(()), |r, l| r.and(effet(&format!("raccourci enlevé : {}", l.fichier.display()), || std::fs::remove_file(&l.fichier))))
}
pub fn regler(p: Place, d: &Dossier, oui: bool) -> Rendu<()> {
    let x = p.dossier().ok_or_else(|| crate::langue::t("Windows n'a pas répondu."))?;
    if oui { ajouter(&x, &ouvre(d)) } else { enlever_de(&x, &ouvre(d)) }
}
pub fn enlever(d: &Dossier) -> Rendu<()> {
    PLACES.into_iter().fold(Ok(()), |r, p| r.and(regler(p, d, false)).and(p.dossier().map_or(Ok(()), |x| enlever_de(&x, &d.ancien()))))
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Un raccourci comme en ferait la personne, vers ce qu'elle veut.
    fn lien(f: &Path, vers: &str) {
        pc::com();
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            l.SetPath(&HSTRING::from(vers)).unwrap();
            l.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(f), true).unwrap();
        }
    }
    #[test]
    fn un_programme_livre_avec() {
        let base = std::env::temp_dir().join(format!("OptiMonorEssai-liens2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (menu, exe) = (base.join("Menu"), base.join("Opti\\Application\\Lanceur\\Barre.exe"));
        std::fs::create_dir_all(&menu).unwrap();
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "x").unwrap();
        // Ni la barre d'un autre logiciel, partie, ni un Opti Monor parti ne sont repris.
        lien(&menu.join("Ailleurs.lnk"), &base.join("Autre\\Barre.exe").display().to_string());
        lien(&menu.join("Opti Monor.lnk"), &base.join("Parti\\Opti Monor.exe").display().to_string());
        ajouter_sous(&menu, &exe, "Barre d'Opti Monor").unwrap();
        ajouter_sous(&menu, &exe, "Barre d'Opti Monor").unwrap();
        assert_eq!(lire_de(&menu, &exe), [Lien { fichier: menu.join("Barre d'Opti Monor.lnk"), ici: true }]);
        enlever_de(&menu, &exe).unwrap();
        // Opti Monor déplacé : le sien est réparé, pas doublé.
        lien(&menu.join("La barre.lnk"), &base.join("Ancien\\Application\\Lanceur\\Barre.exe").display().to_string());
        ajouter_sous(&menu, &exe, "Barre d'Opti Monor").unwrap();
        assert_eq!(lire_de(&menu, &exe), [Lien { fichier: menu.join("La barre.lnk"), ici: true }]);
        enlever_de(&menu, &exe).unwrap();
        assert!(menu.join("Ailleurs.lnk").exists() && menu.join("Opti Monor.lnk").exists() && std::fs::read_dir(&menu).unwrap().count() == 2);
        std::fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn seulement_les_notres() {
        let base = std::env::temp_dir().join(format!("OptiMonorEssai-liens-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (bureau, d) = (base.join("Bureau é [1]"), Dossier(base.join("Opti Monor")));
        std::fs::create_dir_all(&bureau).unwrap();
        std::fs::create_dir_all(&d.0).unwrap();
        std::fs::write(d.ancien(), "x").unwrap();
        lien(&bureau.join("Bloc.lnk"), "C:\\Windows\\notepad.exe");
        std::fs::write(bureau.join("Cassé.lnk"), "pas un raccourci").unwrap();
        assert!(lire_de(&bureau, &d.ancien()).is_empty() && lire_de(&base.join("absent"), &d.ancien()).is_empty());

        ajouter(&bureau, &d.ancien()).unwrap();
        ajouter(&bureau, &d.ancien()).unwrap(); // une deuxième fois : pas de doublon
        let l = lire_de(&bureau, &d.ancien());
        assert_eq!(l, [Lien { fichier: bureau.join("Opti Monor.lnk"), ici: true }]);
        // Renommé par la personne : toujours reconnu, puis enlevé. Les autres restent.
        std::fs::rename(bureau.join("Opti Monor.lnk"), bureau.join("Mon jeu.lnk")).unwrap();
        assert!(lire_de(&bureau, &d.ancien())[0].ici);
        enlever_de(&bureau, &d.ancien()).unwrap();
        assert!(!bureau.join("Mon jeu.lnk").exists() && bureau.join("Bloc.lnk").exists() && bureau.join("Cassé.lnk").exists());

        // Il menait à un ancien dossier : réparé au même endroit.
        lien(&bureau.join("Vieux.lnk"), &base.join("Parti\\Opti Monor.exe").display().to_string());
        assert!(!lire_de(&bureau, &d.ancien())[0].ici);
        enlever_de(&bureau, &d.ancien()).unwrap();
        assert!(bureau.join("Vieux.lnk").exists(), "celui d'un autre dossier n'est pas à nous");
        ajouter(&bureau, &d.ancien()).unwrap();
        assert_eq!(lire_de(&bureau, &d.ancien()), [Lien { fichier: bureau.join("Vieux.lnk"), ici: true }]);
        enlever_de(&bureau, &d.ancien()).unwrap();

        // Ce nom est déjà pris par autre chose. Un autre Opti Monor, bien présent, n'est pas à nous non plus.
        let autre = base.join("Autre\\Opti Monor.exe");
        std::fs::create_dir_all(autre.parent().unwrap()).unwrap();
        std::fs::write(&autre, "x").unwrap();
        lien(&bureau.join("Opti Monor.lnk"), &autre.display().to_string());
        ajouter(&bureau, &d.ancien()).unwrap();
        assert_eq!(lire_de(&bureau, &d.ancien()), [Lien { fichier: bureau.join("Opti Monor (2).lnk"), ici: true }]);

        // La version en Rust, dans le même dossier : son raccourci porte son nom, et chacun garde le sien.
        let apercu = d.0.join(APERCU);
        std::fs::write(&apercu, "x").unwrap();
        ajouter(&bureau, &apercu).unwrap();
        assert_eq!(lire_de(&bureau, &apercu), [Lien { fichier: bureau.join("Opti Monor Rust.lnk"), ici: true }]);
        enlever_de(&bureau, &apercu).unwrap();
        assert!(lire_de(&bureau, &apercu).is_empty() && lire_de(&bureau, &d.ancien())[0].ici);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
