//! Le faux PC des essais, dans le dossier temporaire et sous HKCU\Software\OptiMonorEssai. Rien de vrai n'est touché.
#![allow(dead_code)]
use desinstaller::programmes;
use desinstaller::restes::{chercher, Empreinte};
use desinstaller::supprimer::{supprimer, Suite};
use desinstaller::{coffre, raccourcis, taches, Lieux, Niveau, Programme, Reste, Restes};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const NON: AtomicBool = AtomicBool::new(false);
pub const U: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
pub const S: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Services";
pub const RUN: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub struct Pc {
    pub base: PathBuf,
    pub cle: String,
    pub l: Lieux,
}
impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
        desinstaller::lieux::effacer_essai(&self.cle);
    }
}
impl std::ops::Deref for Pc {
    type Target = Lieux;
    fn deref(&self) -> &Lieux {
        &self.l
    }
}
impl Pc {
    pub fn neuf() -> Pc {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let base = PathBuf::from(temp.to_string_lossy().trim_start_matches("\\\\?\\")).join(format!("EssaiDesinstaller-{n}"));
        let cle = format!("Software\\OptiMonorEssai\\pc-{n}");
        let l = Lieux::essai(&base, &cle);
        l.racines.iter().chain(&l.temporaires).for_each(|r| std::fs::create_dir_all(r).unwrap());
        std::fs::create_dir_all(base.join("Corbeille")).unwrap();
        let pc = Pc { base, cle, l };
        pc.place(1024);
        pc
    }
    /// La place de sa Corbeille, en mégaoctets.
    pub fn place(&self, mo: u32) {
        self.registre.ecrire_nombre_essai("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\faux", "MaxCapacity", mo).unwrap();
    }
    /// Une nouvelle sauvegarde : le dossier du compte. Celui du coffre porte le même nom.
    pub fn sauvegarde(&self) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = self.base.join(format!("Sauvegardes\\essai-{}", N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    /// Un programme écrit dans la liste de Windows, et rien d'autre.
    pub fn ecrit(&self, cle: &str, nom: &str, editeur: &str, dossier: Option<&Path>) {
        let k = format!("{U}\\{cle}");
        self.t(&k, "DisplayName", nom);
        self.t(&k, "Publisher", editeur);
        if let Some(d) = dossier {
            self.t(&k, "InstallLocation", &d.display().to_string());
        }
    }
    /// Un fichier que Windows Installer a posé pour ce programme.
    pub fn composant(&self, n: u32, numero: &str, fichier: &str) {
        let r = "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Installer\\UserData\\S-1-5-18";
        let m: Vec<&str> = numero.trim_matches(['{', '}']).split('-').collect();
        let serre: String = m[..3].iter().map(|x| x.chars().rev().collect()).chain(m[3..].iter().map(|x| x.as_bytes().chunks(2).map(|p| format!("{}{}", p[1] as char, p[0] as char)).collect::<String>())).collect();
        self.t(&format!("{r}\\Products\\{serre}\\InstallProperties"), "DisplayName", "Posé par Windows Installer");
        self.t(&format!("{r}\\Components\\{n:032X}"), &serre, fichier);
    }
    pub fn dossier(&self, r: &Restes, d: &Path) -> Option<Reste> {
        r.trouves.iter().find(|x| Path::new(&x.chemin) == d).cloned()
    }
    pub fn fichier(&self, f: PathBuf, n: usize) -> PathBuf {
        assert!(f.starts_with(&self.base));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, vec![1u8; n]).unwrap();
        f
    }
    pub fn t(&self, cle: &str, nom: &str, s: &str) {
        self.registre.ecrire_texte_essai(cle, nom, s).unwrap();
    }
    pub fn pf(&self) -> &Path {
        &self.programmes[0]
    }
    /// Un programme complet, avec tout ce que les vrais laissent derrière eux.
    pub fn installer(&self, quoi: &str) -> Programme {
        let d = self.pf().join("Studio Essai\\Fauxprog");
        let exe = self.fichier(d.join("fauxprog.exe"), 1000);
        self.fichier(d.join("bin\\gros.bin"), 50_000);
        std::fs::copy(env!("CARGO_BIN_EXE_faux_desinstalleur"), d.join("uninst.exe")).unwrap();
        let k = format!("{U}\\Fauxprog");
        self.t(&k, "DisplayName", "Fauxprog 2.1.0 (x64)");
        self.t(&k, "Publisher", "Studio Essai SARL");
        self.t(&k, "DisplayVersion", "2.1.0");
        self.t(&k, "InstallDate", "20260312");
        self.t(&k, "InstallLocation", &format!("{}\\", d.display()));
        self.t(&k, "DisplayIcon", &format!("\"{}\",0", exe.display()));
        self.t(&k, "UninstallString", &format!("\"{}\" {quoi} \"{}\" \"{}\\HKLM\\{}\" \"{}\"", d.join("uninst.exe").display(), d.display(), self.cle, &k[5..], self.temporaires[0].display()));
        self.registre.ecrire_nombre_essai(&k, "EstimatedSize", 51).unwrap();
        self.fichier(self.donnees[0].join("Fauxprog\\Saves\\partie.sav"), 10); // ProgramData : une sauvegarde
        self.fichier(self.donnees[1].join("Fauxprog\\reglages.json"), 20); // Roaming : son nom seulement
        self.fichier(self.donnees[2].join("Studio Essai\\Fauxprog\\cache.bin"), 30); // Local : éditeur et nom
        self.fichier(self.donnees[2].join("Fauxprog Extra\\x.bin"), 5); // un nom proche
        self.fichier(self.personnels[0].join("Fauxprog\\roman.docx"), 7); // ses documents : même pas regardés
        for m in [self.menus[0].join("Fauxprog.lnk"), self.menus[1].join("Studio Essai\\Fauxprog.lnk"), self.bureaux[0].join("Fauxprog.lnk")] {
            std::fs::create_dir_all(m.parent().unwrap()).unwrap();
            raccourcis::ecrire(&m, &exe).unwrap();
        }
        raccourcis::ecrire(&self.bureaux[0].join("Fauxprog mais ailleurs.lnk"), &self.pf().join("Studio Essai\\Voisin\\voisin.exe")).unwrap();
        self.t("HKLM\\SOFTWARE\\Fauxprog\\Reglages", "Chemin", &d.display().to_string());
        self.t("HKCU\\Software\\Studio Essai\\Fauxprog", "Langue", "fr");
        self.t("HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\fauxprog.exe", "", &exe.display().to_string());
        self.t(RUN, "Fauxprog", &format!("\"{}\" --discret", exe.display()));
        self.t(RUN, "Fauxprog qui ment", "C:\\Ailleurs\\fauxprog.exe");
        self.service("FauxprogService", 0x10, &format!("\"{}\" -service", exe.display()));
        let t = |c: &str, f: &Path| taches::remettre(self, &taches::Tache { chemin: c.into(), xml: format!("<Task><Exec><Command>\"{}\"</Command></Exec></Task>", f.display()) }).unwrap();
        t("\\Studio Essai\\Mise a jour", &exe);
        t("\\Fauxprog mais a un autre", Path::new("C:\\Ailleurs\\x.exe"));
        self.programme("Fauxprog 2.1.0 (x64)")
    }
    pub fn service(&self, n: &str, genre: u32, image: &str) {
        self.t(&format!("{S}\\{n}"), "ImagePath", image);
        self.registre.ecrire_nombre_essai(&format!("{S}\\{n}"), "Type", genre).unwrap();
    }
    /// Un autre programme du même éditeur, qui doit sortir intact.
    pub fn voisin(&self) {
        let d = self.pf().join("Studio Essai\\Voisin");
        self.fichier(d.join("voisin.exe"), 100);
        self.ecrit("Voisin", "Voisin", "Studio Essai SARL", Some(&d));
        self.t("HKCU\\Software\\Studio Essai\\Voisin", "x", "y");
    }
    pub fn programme(&self, nom: &str) -> Programme {
        programmes::lire(self).unwrap().into_iter().find(|p| p.nom == nom).unwrap()
    }
    pub fn chercher(&self, e: &Empreinte, forcer: bool) -> Restes {
        chercher(e, self, forcer, &NON).unwrap()
    }
    pub fn court(&self, s: &str) -> String {
        s.replace(&format!("{}\\C\\", self.base.display()), "").replace("Users\\Moi\\AppData\\", "").replace("Microsoft\\Windows\\Start Menu\\Programs", "Menu")
    }
    pub fn vus(&self, r: &Restes, n: Niveau) -> Vec<String> {
        let mut v: Vec<String> = r.trouves.iter().filter(|x| x.niveau == n).map(|x| format!("{:?} {}{}", x.genre, self.court(&x.chemin), if x.valeur.is_empty() { String::new() } else { format!(" [{}]", x.valeur) })).collect();
        v.sort();
        v
    }
    /// Tout ce qui existe sur le faux PC, pour comparer.
    pub fn photo(&self) -> (Vec<String>, String) {
        fn un(d: &Path, v: &mut Vec<String>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                v.push(e.path().display().to_string());
                if e.file_type().unwrap().is_dir() {
                    un(&e.path(), v);
                }
            }
        }
        let mut v = vec![];
        un(&self.base.join("C"), &mut v);
        un(&self.base.join("Taches"), &mut v);
        v.sort();
        let r = ["HKLM\\SOFTWARE", "HKCU\\Software", "HKLM\\SYSTEM"].map(|c| desinstaller::registre::en_reg(&self.registre.arbre(c).into_iter().collect::<Vec<_>>())).concat();
        (v, r)
    }
}
pub fn les_deux(pc: &Pc, e: &Empreinte, v: &[Reste], forcer: bool) -> Vec<(String, Suite)> {
    dans(pc, e, v, forcer, &pc.sauvegarde())
}
/// La partie du compte, puis celle de tout le PC, dans cette sauvegarde.
pub fn dans(pc: &Pc, e: &Empreinte, v: &[Reste], forcer: bool, sauvegarde: &Path) -> Vec<(String, Suite)> {
    let mut r = vec![];
    for droits in [false, true] {
        let v: Vec<Reste> = v.iter().filter(|x| x.droits == droits).cloned().collect();
        let coffre = droits.then(|| coffre::neuf(&sauvegarde.file_name().unwrap().to_string_lossy(), pc).unwrap());
        let ou = coffre.as_ref().map_or(sauvegarde, |c| &c.dossier);
        let s = supprimer(e, &v, forcer, droits, pc, ou, &mut |_| {}).unwrap();
        r.extend(v.iter().map(|x| pc.court(&x.chemin)).zip(s));
    }
    r
}
