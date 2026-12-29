//! Les archives (.zip, .7z, .rar, .tar…) sans WinRAR : la bibliothèque que Windows 11 a déjà pour les ouvrir (libarchive, dans `archiveint.dll`), appelée directement.
//! Les fichiers sont écrits ici, un par un : une archive ne peut rien poser en dehors de son dossier, et ne remplace jamais un fichier déjà là.
use crate::donnees::effet;
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
use std::collections::HashSet;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use crate::app::Action;
use crate::choix::Fiche;
use crate::donnees::{mot, Dossier, Value};
use crate::etat::Page;
use crate::onglets::{prendre, Bloc, Ctx, Droite, Ligne, Partie, Resultat, Ton, B};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{s, w, HSTRING, PCSTR, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

pub const TEXTES: &[(&str, &str)] = &[
    ("Ce Windows n'a pas de quoi ouvrir les archives : il faut Windows 11 à jour.", "This Windows cannot open archives: an up-to-date Windows 11 is needed."),
    ("Ce fichier n'est pas une archive, ou il est abîmé. %1", "This file is not an archive, or it is damaged. %1"),
    ("Cette archive a un mot de passe : Opti Monor ne sait pas l'ouvrir. 7-Zip, gratuit, le fait.", "This archive has a password: Opti Monor cannot open it. 7-Zip, which is free, can."),
    ("L'archive s'arrête au milieu : télécharge-la à nouveau. %1", "The archive stops halfway: download it again. %1"),
    ("Arrêté. Ce qui était déjà sorti est resté dans le dossier.", "Stopped. What was already extracted stayed in the folder."),
    ("%1 n'a pas pu être écrit : %2", "%1 could not be written: %2"),
    ("Rien à mettre dans l'archive.", "Nothing to put in the archive."),
    ("Arrêté. Rien n'a été créé.", "Stopped. Nothing was created."),
    ("Archives : .zip, .7z, .rar", "Archives: .zip, .7z, .rar"),
    ("Ouvrir une archive", "Open an archive"),
    ("Sort ce qu'il y a dedans dans un dossier neuf, juste à côté. WinRAR n'est pas nécessaire : Windows 11 a déjà ce qu'il faut, et rien ne reste ouvert ensuite.", "Extracts what is inside into a new folder, right next to it. WinRAR is not needed: Windows 11 already has what it takes, and nothing stays open afterwards."),
    ("Créer une archive", "Create an archive"),
    ("Met un dossier entier dans un seul fichier, pour l'envoyer ou le ranger. Le dossier n'est pas touché.", "Puts a whole folder into a single file, to send it or store it. The folder is not touched."),
    ("Choisir une archive", "Choose an archive"),
    ("Choisir un dossier", "Choose a folder"),
    ("Archives", "Archives"),
    ("Dans le clic droit de Windows", "In the Windows right-click menu"),
    ("Ajoute « Extraire » sur les archives et « Compresser » sur les dossiers. Avec Windows 11, ils sont dans « Afficher plus d'options ».", "Adds \"Extract\" on archives and \"Compress\" on folders. On Windows 11, they are under \"Show more options\"."),
    ("Extraire avec Opti Monor", "Extract with Opti Monor"),
    ("Compresser avec Opti Monor", "Compress with Opti Monor"),
    ("1 fichier, %1.", "1 file, %1."),
    ("%1 fichiers, %2.", "%1 files, %2."),
    ("et %1 de plus", "and %1 more"),
    ("Extraire", "Extract"),
    ("En .zip", "As .zip"),
    ("En .7z", "As .7z"),
    ("Tout le monde peut ouvrir un .zip. Un .7z est souvent plus petit, mais plus long à faire.", "Anyone can open a .zip. A .7z is often smaller, but takes longer to make."),
    ("Extraction : %1", "Extracting: %1"),
    ("Création : %1", "Creating: %1"),
    ("%1 sur %2", "%1 of %2"),
    ("Sorti dans « %1 ».", "Extracted to \"%1\"."),
    ("Créée : « %1 ».", "Created: \"%1\"."),
    ("clic droit de Windows (archives)", "Windows right-click menu (archives)"),
];
/// Ce que les archives savent ouvrir. Les deux premières se créent aussi.
pub const GENRES: &[&str] = &["zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "xz", "zst", "cab", "iso"];

type A = *mut c_void;
type E = *mut c_void;
macro_rules! bibliotheque {
    ($($nom:ident: fn($($a:ty),*) -> $r:ty;)*) => {
        #[allow(dead_code)]
        struct Lib { $($nom: unsafe extern "C" fn($($a),*) -> $r),* }
        impl Lib {
            fn ouvrir() -> Option<Lib> {
                unsafe {
                    let d: HMODULE = LoadLibraryExW(w!("archiveint.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                    Some(Lib { $($nom: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn($($a),*) -> $r>(GetProcAddress(d, PCSTR(concat!("archive_", stringify!($nom), "\0").as_ptr()))?)),* })
                }
            }
        }
    };
}
bibliotheque! {
    read_new: fn() -> A;
    read_support_format_all: fn(A) -> c_int;
    read_support_filter_all: fn(A) -> c_int;
    read_open_filename_w: fn(A, *const u16, usize) -> c_int;
    read_next_header: fn(A, *mut E) -> c_int;
    read_data: fn(A, *mut u8, usize) -> isize;
    read_has_encrypted_entries: fn(A) -> c_int;
    read_free: fn(A) -> c_int;
    error_string: fn(A) -> *const c_char;
    entry_pathname_w: fn(E) -> *const u16;
    entry_pathname_utf8: fn(E) -> *const c_char;
    entry_pathname: fn(E) -> *const c_char;
    entry_size: fn(E) -> i64;
    entry_filetype: fn(E) -> u32;
    entry_mtime: fn(E) -> i64;
    entry_is_encrypted: fn(E) -> c_int;
    entry_new: fn() -> E;
    entry_free: fn(E) -> ();
    entry_copy_pathname_w: fn(E, *const u16) -> ();
    entry_set_size: fn(E, i64) -> ();
    entry_set_filetype: fn(E, u32) -> ();
    entry_set_perm: fn(E, u32) -> ();
    entry_set_mtime: fn(E, i64, i32) -> ();
    write_new: fn() -> A;
    write_set_format_zip: fn(A) -> c_int;
    write_set_format_7zip: fn(A) -> c_int;
    write_set_options: fn(A, *const c_char) -> c_int;
    write_open_filename_w: fn(A, *const u16) -> c_int;
    write_header: fn(A, E) -> c_int;
    write_data: fn(A, *const u8, usize) -> isize;
    write_close: fn(A) -> c_int;
    write_free: fn(A) -> c_int;
}
const FIN: c_int = 1;
/// En dessous : raté pour de bon. Entre les deux, un simple avertissement.
const PASSABLE: c_int = -20;
const FICHIER: u32 = 0o100000;
const DOSSIER: u32 = 0o040000;

fn lib() -> Rendu<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(Lib::ouvrir).as_ref().ok_or_else(|| t("Ce Windows n'a pas de quoi ouvrir les archives : il faut Windows 11 à jour."))
}
fn erreur(l: &Lib, a: A) -> String {
    let p = unsafe { (l.error_string)(a) };
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
struct Lecture<'a>(&'a Lib, A);
impl Drop for Lecture<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.read_free)(self.1) };
    }
}
struct Entree {
    nom: String,
    taille: u64,
    genre: u32,
    date: i64,
}
impl<'a> Lecture<'a> {
    fn ouvrir(f: &Path) -> Rendu<Lecture<'a>> {
        let l = lib()?;
        unsafe {
            let a = Lecture(l, (l.read_new)());
            (l.read_support_filter_all)(a.1);
            (l.read_support_format_all)(a.1);
            if (l.read_open_filename_w)(a.1, HSTRING::from(f.as_os_str()).as_ptr(), 1 << 16) < PASSABLE {
                return Err(tf("Ce fichier n'est pas une archive, ou il est abîmé. %1", &[&erreur(l, a.1)]));
            }
            Ok(a)
        }
    }
    fn protegee(&self) -> bool {
        unsafe { (self.0.read_has_encrypted_entries)(self.1) > 0 }
    }
    fn suivante(&self, premiere: bool) -> Rendu<Option<Entree>> {
        let l = self.0;
        let mut e = std::ptr::null_mut();
        unsafe {
            let r = (l.read_next_header)(self.1, &mut e);
            if r == FIN {
                return Ok(None);
            }
            if r < PASSABLE || e.is_null() {
                if self.protegee() {
                    return Err(t("Cette archive a un mot de passe : Opti Monor ne sait pas l'ouvrir. 7-Zip, gratuit, le fait."));
                }
                let modele = if premiere { "Ce fichier n'est pas une archive, ou il est abîmé. %1" } else { "L'archive s'arrête au milieu : télécharge-la à nouveau. %1" };
                return Err(tf(modele, &[&erreur(l, self.1)]));
            }
            if (l.entry_is_encrypted)(e) > 0 || self.protegee() {
                return Err(t("Cette archive a un mot de passe : Opti Monor ne sait pas l'ouvrir. 7-Zip, gratuit, le fait."));
            }
            // Selon le genre d'archive, le nom n'est lisible que d'une des trois façons. La dernière : une vieille archive, avec les lettres d'un autre pays.
            let (u, p, c) = ((l.entry_pathname_utf8)(e), (l.entry_pathname_w)(e), (l.entry_pathname)(e));
            let nom = if let Some(s) = (!u.is_null()).then(|| CStr::from_ptr(u).to_str().ok()).flatten() {
                s.to_string()
            } else if !p.is_null() {
                HSTRING::from_wide(std::slice::from_raw_parts(p, (0..).take_while(|i| *p.add(*i) != 0).count())).to_string_lossy()
            } else if !c.is_null() {
                pc::decoder(CStr::from_ptr(c).to_bytes())
            } else {
                String::new()
            };
            Ok(Some(Entree { nom, taille: (l.entry_size)(e).max(0) as u64, genre: (l.entry_filetype)(e), date: (l.entry_mtime)(e) }))
        }
    }
    fn lire(&self, o: &mut [u8]) -> Rendu<usize> {
        let n = unsafe { (self.0.read_data)(self.1, o.as_mut_ptr(), o.len()) };
        if n < 0 { Err(tf("L'archive s'arrête au milieu : télécharge-la à nouveau. %1", &[&erreur(self.0, self.1)])) } else { Ok(n as usize) }
    }
}

/// Le nom d'un fichier de l'archive, rendu sans danger : ni « .. », ni disque, ni nom que Windows réserve. `None` : il n'en reste rien.
fn chemin_sur(nom: &str) -> Option<PathBuf> {
    let mut p = PathBuf::new();
    for x in nom.split(['/', '\\']) {
        let propre: String = x.chars().map(|c| if c < ' ' || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        let propre = propre.trim_end_matches(['.', ' ']);
        if propre.is_empty() {
            // « . », « .. » et les barres en double disparaissent : tout reste dans le dossier.
            continue;
        }
        let base = propre.split('.').next().unwrap_or("").trim().to_uppercase();
        let reserve = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || (base.chars().count() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && !base.ends_with('0'));
        p.push(if reserve { format!("_{propre}") } else { propre.to_string() });
    }
    (!p.as_os_str().is_empty()).then_some(p)
}
/// « photos.tar.gz » → « photos ».
fn sans_suite(f: &Path) -> String {
    let n = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut s = n.as_str();
    for _ in 0..2 {
        if let Some((a, b)) = s.rsplit_once('.').filter(|(a, b)| !a.is_empty() && GENRES.iter().any(|g| b.eq_ignore_ascii_case(g))) {
            let _ = b;
            s = a;
        }
    }
    s.trim_end_matches(['.', ' ']).into()
}
/// Une place libre : « photos », puis « photos (2) ».
fn libre(dossier: &Path, nom: &str, suite: &str) -> PathBuf {
    (1..).map(|n| dossier.join(if n == 1 { format!("{nom}{suite}") } else { format!("{nom} ({n}){suite}") })).find(|p| !p.exists()).unwrap_or_default()
}

/// Ce qu'une archive contient.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contenu {
    pub fichiers: usize,
    pub octets: u64,
    /// Ce qu'on voit en l'ouvrant : nom, taille, dossier.
    pub racine: Vec<(String, u64, bool)>,
}
pub fn contenu(f: &Path) -> Rendu<Contenu> {
    let a = Lecture::ouvrir(f)?;
    let (mut c, mut premiere) = (Contenu::default(), true);
    while let Some(e) = a.suivante(premiere)? {
        premiere = false;
        let Some(p) = chemin_sur(&e.nom) else { continue };
        let mut parties = p.iter();
        let tete = parties.next().unwrap_or_default().to_string_lossy().into_owned();
        let dossier = parties.next().is_some() || e.genre == DOSSIER;
        if e.genre == FICHIER {
            c.fichiers += 1;
            c.octets += e.taille;
        }
        match c.racine.iter_mut().find(|x| x.0 == tete) {
            Some(x) => x.1 += e.taille,
            None => c.racine.push((tete, e.taille, dossier)),
        }
    }
    c.racine.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    Ok(c)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sorti {
    pub dossier: PathBuf,
    pub fichiers: usize,
    /// Des raccourcis d'un autre système, laissés de côté.
    pub ignores: usize,
}
/// Sort tout dans un dossier neuf, à côté de l'archive. `suivre(octets)` rend faux pour arrêter.
pub fn extraire(f: &Path, suivre: &mut dyn FnMut(u64) -> bool) -> Rendu<Sorti> {
    let parent = f.parent().unwrap_or(Path::new("."));
    let a = Lecture::ouvrir(f)?;
    // Venue d'Internet : ses fichiers le restent, pour que Windows les contrôle à l'ouverture comme il le ferait pour l'archive.
    let marque = std::fs::read(format!("{}:Zone.Identifier", f.display())).ok();
    let vers = libre(parent, &sans_suite(f), "");
    let mut s = Sorti { dossier: vers.clone(), ..Default::default() };
    if pc::a_blanc() {
        let _ = effet(&format!("extraire {} vers {}", f.display(), vers.display()), || Ok::<(), String>(()));
        return Ok(s);
    }
    let (mut premiere, mut total) = (true, 0);
    let mut o = vec![0u8; 1 << 18];
    let mut faits = HashSet::new();
    while let Some(e) = a.suivante(premiere)? {
        premiere = false;
        let Some(p) = chemin_sur(&e.nom).map(|p| vers.join(p)) else {
            s.ignores += usize::from(e.genre == FICHIER);
            continue;
        };
        let dit = |x: std::io::Error| tf("%1 n'a pas pu être écrit : %2", &[&p.display(), &x]);
        match e.genre {
            DOSSIER => std::fs::create_dir_all(&p).map_err(dit)?,
            FICHIER => {
                if let Some(d) = p.parent() {
                    std::fs::create_dir_all(d).map_err(dit)?;
                }
                // Le même nom deux fois, aux majuscules près : le deuxième ne remplace pas le premier.
                let p = if faits.insert(p.to_string_lossy().to_lowercase()) { p.clone() } else { libre(p.parent().unwrap_or(&vers), &p.file_stem().unwrap_or_default().to_string_lossy(), &p.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default()) };
                let mut w = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(dit)?;
                loop {
                    let n = a.lire(&mut o)?;
                    if n == 0 {
                        break;
                    }
                    w.write_all(&o[..n]).map_err(dit)?;
                    total += n as u64;
                    if !suivre(total) {
                        return Err(t("Arrêté. Ce qui était déjà sorti est resté dans le dossier."));
                    }
                }
                if e.date > 0 {
                    let _ = w.set_modified(UNIX_EPOCH + Duration::from_secs(e.date as u64));
                }
                drop(w);
                if let Some(m) = &marque {
                    let _ = std::fs::write(format!("{}:Zone.Identifier", p.display()), m);
                }
                s.fichiers += 1;
            }
            _ => s.ignores += 1,
        }
    }
    Ok(s)
}

/// Tous les fichiers d'un dossier, avec leur nom dans l'archive. Les liens vers ailleurs ne sont pas suivis.
fn ramasser(p: &Path, nom: String, v: &mut Vec<(PathBuf, String, bool, u64)>) {
    use std::os::windows::fs::MetadataExt;
    let Ok(m) = std::fs::symlink_metadata(p) else { return };
    if m.file_attributes() & 0x400 != 0 && !m.is_file() {
        return;
    }
    v.push((p.into(), nom.clone(), m.is_dir(), m.len()));
    if m.is_dir() {
        let mut dedans: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().collect();
        dedans.sort_by_key(|x| x.file_name());
        for x in dedans {
            ramasser(&x.path(), format!("{nom}/{}", x.file_name().to_string_lossy()), v);
        }
    }
}
/// Met un fichier ou un dossier dans une archive neuve, à côté de lui. `genre` : « zip » ou « 7z ».
pub fn creer(source: &Path, genre: &str, suivre: &mut dyn FnMut(u64, u64) -> bool) -> Rendu<PathBuf> {
    let l = lib()?;
    let nom = source.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| t("Rien à mettre dans l'archive."))?;
    let base = if source.is_dir() { nom.clone() } else { source.file_stem().unwrap_or_default().to_string_lossy().into_owned() };
    let vers = libre(source.parent().unwrap_or(Path::new(".")), &base, &format!(".{genre}"));
    if pc::a_blanc() {
        let _ = effet(&format!("créer {}", vers.display()), || Ok::<(), String>(()));
        return Ok(vers);
    }
    let mut v = vec![];
    ramasser(source, nom, &mut v);
    let total: u64 = v.iter().filter(|x| !x.2).map(|x| x.3).sum();
    if v.is_empty() {
        return Err(t("Rien à mettre dans l'archive."));
    }
    // Sous un autre nom tant qu'elle n'est pas finie : une archive coupée ne se confond pas avec une bonne.
    let partiel = PathBuf::from(format!("{}.partiel", vers.display()));
    let r = unsafe { ecrire(l, &v, &partiel, genre, total, suivre) }.and_then(|_| std::fs::rename(&partiel, &vers).map_err(|e| e.to_string()));
    if r.is_err() {
        let _ = std::fs::remove_file(&partiel);
    }
    r.map(|_| vers)
}
unsafe fn ecrire(l: &Lib, v: &[(PathBuf, String, bool, u64)], vers: &Path, genre: &str, total: u64, suivre: &mut dyn FnMut(u64, u64) -> bool) -> Rendu<()> {
    struct Ecriture<'a>(&'a Lib, A, E);
    impl Drop for Ecriture<'_> {
        fn drop(&mut self) {
            unsafe {
                (self.0.entry_free)(self.2);
                (self.0.write_free)(self.1);
            }
        }
    }
    unsafe {
        let a = Ecriture(l, (l.write_new)(), (l.entry_new)());
        let bon = |r: c_int| if r < PASSABLE { Err(erreur(l, a.1)) } else { Ok(()) };
        bon(if genre == "7z" { (l.write_set_format_7zip)(a.1) } else { (l.write_set_format_zip)(a.1) })?;
        if genre != "7z" {
            // Des noms que tous les logiciels liront, accents compris.
            bon((l.write_set_options)(a.1, s!("hdrcharset=UTF-8").0 as _))?;
        }
        bon((l.write_open_filename_w)(a.1, HSTRING::from(vers.as_os_str()).as_ptr()))?;
        let (mut o, mut fait) = (vec![0u8; 1 << 18], 0u64);
        for (p, nom, dossier, _) in v {
            let dit = |e: std::io::Error| format!("{} : {e}", p.display());
            let mut f = if *dossier { None } else { Some(std::fs::File::open(p).map_err(dit)?) };
            let m = match &f {
                Some(f) => f.metadata(),
                None => std::fs::metadata(p),
            }
            .map_err(dit)?;
            let date = m.modified().unwrap_or(SystemTime::now()).duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            let taille = if *dossier { 0 } else { m.len() };
            (l.entry_copy_pathname_w)(a.2, HSTRING::from(nom.as_str()).as_ptr());
            (l.entry_set_filetype)(a.2, if *dossier { DOSSIER } else { FICHIER });
            (l.entry_set_perm)(a.2, if *dossier { 0o755 } else { 0o644 });
            (l.entry_set_size)(a.2, taille as i64);
            (l.entry_set_mtime)(a.2, date as i64, 0);
            bon((l.write_header)(a.1, a.2))?;
            let mut reste = taille;
            while let Some(f) = f.as_mut().filter(|_| reste > 0) {
                let n = f.read(&mut o).map_err(dit)?.min(reste as usize);
                if n == 0 {
                    break;
                }
                if (l.write_data)(a.1, o.as_ptr(), n) < 0 {
                    return Err(erreur(l, a.1));
                }
                (reste, fait) = (reste - n as u64, fait + n as u64);
                if !suivre(fait, total) {
                    return Err(t("Arrêté. Rien n'a été créé."));
                }
            }
        }
        bon((l.write_close)(a.1))
    }
}

// ------------------------------------------------------- Le clic droit de Windows ------

const CLASSES: &str = "HKCU:\\Software\\Classes";
/// Celles qu'on ouvre d'un clic droit : pas les .iso ni les .cab, qui servent à autre chose.
const CLIC: &[&str] = &["zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "xz", "zst"];
fn places() -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = CLIC.iter().map(|g| (format!("{CLASSES}\\SystemFileAssociations\\.{g}\\shell\\OptiMonor"), true)).collect();
    v.push((format!("{CLASSES}\\Directory\\shell\\OptiMonor"), false));
    v
}
pub fn clic_droit() -> bool {
    pc::existe(&places()[0].0)
}
pub fn mettre_clic_droit(oui: bool) -> Rendu<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
    for (cle, archive) in places() {
        if !oui {
            pc::enlever_cle(&cle)?;
            continue;
        }
        let texte = |s: String| pc::Reg::Texte(s);
        pc::ecrire(&cle, "", &texte(t(if archive { "Extraire avec Opti Monor" } else { "Compresser avec Opti Monor" })))?;
        pc::ecrire(&cle, "Icon", &texte(format!("\"{exe}\"")))?;
        pc::ecrire(&format!("{cle}\\command"), "", &texte(format!("\"{exe}\" {} \"%1\"", if archive { "--extraire" } else { "--compresser" })))?;
    }
    Ok(())
}
/// `CLSID_ProgressDialog` : elle n'a pas de nom dans la bibliothèque.
const AVANCEMENT: windows::core::GUID = windows::core::GUID::from_u128(0xf8383852_fcd3_11d1_a6b9_006097df5bd4);
/// Lancé depuis le clic droit : la petite fenêtre d'avancement de Windows, puis le dossier s'ouvre. Rien d'autre d'Opti Monor.
pub fn executer(args: &[String]) -> bool {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{IProgressDialog, PROGDLG_AUTOTIME};
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};
    let Some((extraire_, f)) = ["--extraire", "--compresser"].iter().enumerate().find_map(|(n, x)| args.iter().position(|a| a == x).and_then(|i| args.get(i + 1)).map(|f| (n == 0, PathBuf::from(f)))) else { return false };
    if args.iter().any(|a| a == "--a-blanc") {
        crate::donnees::A_BLANC.store(true, Ordering::Relaxed);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    crate::langue::charger(Dossier::trouver(&exe).as_ref().map(|d| d.0.as_path()).unwrap_or(&exe));
    pc::com();
    let nom = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let fenetre: Option<IProgressDialog> = unsafe { CoCreateInstance(&AVANCEMENT, None, CLSCTX_INPROC_SERVER).ok() };
    if let Some(p) = &fenetre {
        unsafe {
            let _ = p.SetTitle(w!("Opti Monor"));
            let _ = p.SetLine(1, &HSTRING::from(tf(if extraire_ { "Extraction : %1" } else { "Création : %1" }, &[&nom])), false, None);
            let _ = p.StartProgressDialog(None, None, PROGDLG_AUTOTIME, None);
        }
    }
    let mut suivre = |n: u64, total: u64| match &fenetre {
        Some(p) => unsafe {
            let _ = p.SetProgress64(n, total.max(1));
            !p.HasUserCancelled().as_bool()
        },
        None => true,
    };
    let r = if extraire_ {
        contenu(&f).and_then(|c| extraire(&f, &mut |n| suivre(n, c.octets))).map(|s| s.dossier)
    } else {
        creer(&f, "zip", &mut suivre)
    };
    if let Some(p) = &fenetre {
        let _ = unsafe { p.StopProgressDialog() };
    }
    match r {
        Ok(p) => {
            let _ = crate::onglets::fichiers::montrer_dans_windows(&p.display().to_string());
        }
        Err(e) if !pc::a_blanc() => unsafe {
            MessageBoxW(None, &HSTRING::from(e), PCWSTR(HSTRING::from(nom).as_ptr()), MB_OK | MB_ICONWARNING);
        },
        Err(_) => {}
    }
    true
}

// ---------------------------------------------------- Dans l'onglet Fichiers ------

/// Ce que montre l'onglet : le travail en cours, et si le clic droit est en place.
#[derive(Default)]
pub struct Ici {
    clic: bool,
    travail: Option<(String, u64, u64, Arc<AtomicBool>)>,
}
fn action(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(Page::Fichiers, quoi, v)
}
impl Ici {
    pub fn lire(&mut self) {
        self.clic = clic_droit();
    }
    pub fn partie(&self) -> Partie {
        let libre = self.travail.is_none();
        let mut v = vec![];
        if let Some((phrase, n, total, _)) = &self.travail {
            let detail = if *total > 0 { tf("%1 sur %2", &[&pc::taille(*n), &pc::taille(*total)]) } else { String::new() };
            v.push(Ligne::nouvelle(phrase.clone(), detail).droite(Droite::Jauge(*n as f32 / (*total).max(1) as f32, Ton::Accent)).bouton(B::simple(t("Arrêter"), action("voir archive-arret", Value::Null))));
        }
        v.push(
            Ligne::nouvelle(t("Ouvrir une archive"), t("Sort ce qu'il y a dedans dans un dossier neuf, juste à côté. WinRAR n'est pas nécessaire : Windows 11 a déjà ce qu'il faut, et rien ne reste ouvert ensuite."))
                .bouton(B::simple(t("Choisir une archive"), action("archive-ouvrir", Value::Null)).si(libre))
                .mots("winrar 7-zip 7zip rar zip extraire décompresser"),
        );
        v.push(
            Ligne::nouvelle(t("Créer une archive"), t("Met un dossier entier dans un seul fichier, pour l'envoyer ou le ranger. Le dossier n'est pas touché."))
                .bouton(B::simple(t("Choisir un dossier"), action("archive-dossier", Value::Null)).si(libre))
                .mots("winrar 7-zip zip compresser"),
        );
        v.push(Ligne::nouvelle(t("Dans le clic droit de Windows"), t("Ajoute « Extraire » sur les archives et « Compresser » sur les dossiers. Avec Windows 11, ils sont dans « Afficher plus d'options ».")).bascule(self.clic, action("archive-clic", !self.clic)));
        Partie::lignes(t("Archives : .zip, .7z, .rar"), v)
    }
    /// Vrai : c'était pour les archives.
    pub fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) -> bool {
        match quoi {
            "archive-ouvrir" => c.choisir_fichier("archive-choisie", &t("Choisir une archive"), &t("Archives"), &GENRES.iter().map(|g| format!("*.{g}")).collect::<Vec<_>>().join(";")),
            "archive-dossier" => c.choisir_dossier("archive-dossier-choisi", &t("Choisir un dossier")),
            "archive-extraire" => {
                c.fermer_fiche();
                let (f, total) = (PathBuf::from(mot(&v["Fichier"])), v["Octets"].as_u64().unwrap_or(0));
                self.lancer(tf("Extraction : %1", &[&f.file_name().unwrap_or_default().to_string_lossy()]), c, move |suivre| extraire(&f, &mut |n| suivre(n, total)).map(|s| (tf("Sorti dans « %1 ».", &[&s.dossier.file_name().unwrap_or_default().to_string_lossy()]), s.dossier)));
            }
            "archive-creer" => {
                c.fermer_fiche();
                let (f, genre) = (PathBuf::from(mot(&v["Dossier"])), mot(&v["Genre"]));
                self.lancer(tf("Création : %1", &[&f.file_name().unwrap_or_default().to_string_lossy()]), c, move |suivre| creer(&f, &genre, suivre).map(|p| (tf("Créée : « %1 ».", &[&p.file_name().unwrap_or_default().to_string_lossy()]), p)));
            }
            "voir archive-arret" => {
                if let Some(x) = &self.travail {
                    x.3.store(true, Ordering::Relaxed);
                }
            }
            "archive-clic" => {
                let oui = crate::donnees::vrai(v);
                match mettre_clic_droit(oui) {
                    Ok(()) => self.clic = oui,
                    Err(e) => c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e])),
                }
            }
            _ => return false,
        }
        true
    }
    fn lancer(&mut self, phrase: String, c: &mut Ctx, f: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> Rendu<(String, PathBuf)> + Send + 'static) {
        if self.travail.is_some() {
            return;
        }
        let arret = Arc::new(AtomicBool::new(false));
        self.travail = Some((phrase, 0, 0, arret.clone()));
        c.faire_suivi("archive", move |s| {
            let mut dernier = std::time::Instant::now();
            f(&mut |n, total| {
                if dernier.elapsed() > Duration::from_millis(200) {
                    dernier = std::time::Instant::now();
                    s.dire((n, total));
                }
                !arret.load(Ordering::Relaxed)
            })
        });
    }
    pub fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "archive-choisie" => {
                if let Some(f) = prendre::<Option<String>>(r).flatten() {
                    c.faire("archive-lue", move || (contenu(Path::new(&f)), f));
                }
            }
            "archive-lue" => match prendre::<(Rendu<Contenu>, String)>(r) {
                Some((Ok(x), f)) => c.fiche(fiche_contenu(&x, &f)),
                Some((Err(e), _)) => c.dire(e),
                None => c.dire(t("Ce travail s'est arrêté avant la fin.")),
            },
            "archive-dossier-choisi" => {
                if let Some(f) = prendre::<Option<String>>(r).flatten() {
                    let faire = |genre: &str| action("archive-creer", serde_json::json!({ "Dossier": f, "Genre": genre }));
                    let titre = Path::new(&f).file_name().unwrap_or_default().to_string_lossy().into_owned();
                    c.fiche(Fiche {
                        titre,
                        texte: t("Tout le monde peut ouvrir un .zip. Un .7z est souvent plus petit, mais plus long à faire."),
                        boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("En .7z"), false, faire("7z")), (t("En .zip"), true, faire("zip"))],
                        ..Default::default()
                    });
                }
            }
            "+archive" => {
                if let (Some(x), Some((n, total))) = (self.travail.as_mut(), prendre::<(u64, u64)>(r)) {
                    (x.1, x.2) = (n, total);
                }
            }
            "archive" => {
                self.travail = None;
                match prendre::<Rendu<(String, PathBuf)>>(r) {
                    Some(Ok((phrase, p))) => {
                        c.dire(phrase);
                        let p = p.display().to_string();
                        c.faire("montre", move || crate::onglets::fichiers::montrer_dans_windows(&p));
                    }
                    Some(Err(e)) => c.dire(e),
                    None => c.dire(t("Ce travail s'est arrêté avant la fin.")),
                }
            }
            _ => {}
        }
    }
}
fn fiche_contenu(x: &Contenu, f: &str) -> Fiche {
    const LIGNES: usize = 12;
    let mut lignes: Vec<Ligne> = x.racine.iter().take(LIGNES).map(|(nom, taille, dossier)| Ligne::nouvelle(nom.clone(), "").signe(if *dossier { '\u{E8B7}' } else { '\u{E8A5}' }, Ton::Discret).droite(Droite::Etat(pc::taille(*taille), Ton::Discret))).collect();
    if x.racine.len() > LIGNES {
        lignes.push(Ligne::nouvelle(tf("et %1 de plus", &[&(x.racine.len() - LIGNES)]), "").ton(Ton::Discret));
    }
    let taille = pc::taille(x.octets);
    Fiche {
        titre: Path::new(f).file_name().unwrap_or_default().to_string_lossy().into_owned(),
        texte: if x.fichiers == 1 { tf("1 fichier, %1.", &[&taille]) } else { tf("%1 fichiers, %2.", &[&x.fichiers, &taille]) },
        blocs: vec![Bloc::Lignes(lignes)],
        boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Extraire"), true, action("archive-extraire", serde_json::json!({ "Fichier": f, "Octets": x.octets })))],
        ..Default::default()
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn ici(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("opti-archives-{}-{nom}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn aller_et_retour() {
        let d = ici("retour");
        let s = d.join("Été 日本");
        std::fs::create_dir_all(s.join("vide")).unwrap();
        std::fs::write(s.join("déjà vu €.txt"), "bonjour").unwrap();
        std::fs::write(s.join("gros.bin"), (0..700_000u32).map(|i| (i % 251) as u8).collect::<Vec<_>>()).unwrap();
        for g in ["zip", "7z"] {
            let mut dernier = (0, 0);
            let a = creer(&s, g, &mut |n, t| { dernier = (n, t); true }).unwrap();
            assert_eq!((a.file_name().unwrap().to_string_lossy().into_owned(), dernier), (format!("Été 日本.{g}"), (700_007, 700_007)));
            let c = contenu(&a).unwrap();
            assert_eq!((c.fichiers, c.octets, c.racine.clone()), (2, 700_007, vec![("Été 日本".to_string(), 700_007, true)]), "{g}");
            std::fs::write(format!("{}:Zone.Identifier", a.display()), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
            let r = extraire(&a, &mut |_| true).unwrap();
            assert!(r.dossier.ends_with(if g == "zip" { "Été 日本 (2)" } else { "Été 日本 (3)" }) && r.fichiers == 2, "{r:?}");
            let dedans = r.dossier.join("Été 日本");
            assert_eq!(std::fs::read(dedans.join("gros.bin")).unwrap(), std::fs::read(s.join("gros.bin")).unwrap());
            assert!(dedans.join("vide").is_dir() && std::fs::read_to_string(format!("{}:Zone.Identifier", dedans.join("déjà vu €.txt").display())).unwrap().contains("ZoneId=3"));
        }
        assert!(creer(&s, "zip", &mut |_, _| false).is_err() && !d.join("Été 日本 (2).zip").exists() && std::fs::read_dir(&d).unwrap().flatten().all(|x| !x.file_name().to_string_lossy().ends_with(".partiel")));
        std::fs::write(d.join("faux.rar"), "pas une archive").unwrap();
        assert!(contenu(&d.join("faux.rar")).is_err() && extraire(&d.join("faux.rar"), &mut |_| true).is_err() && !d.join("faux").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Un .rar tout petit, fait à la main : « Été/déjà 日本.txt », et un fichier qui voudrait sortir du dossier.
    #[test]
    fn un_rar() {
        const RAR: &str = "526172211a070100c51a333203010000d97937f124020207040720c8f0b6a5000017c38974c3a92f64c3a96ac3a020e697a5e69cac2e747874626f6e6a6f7572b5d0ed4a190202030403200f0467f500000c2e2e2f736f7274692e7478746e6f6e19b23a3503050000";
        let d = ici("rar");
        let f = d.join("petit.rar");
        std::fs::write(&f, (0..RAR.len() / 2).map(|i| u8::from_str_radix(&RAR[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>()).unwrap();
        assert_eq!(contenu(&f).unwrap().racine, [("Été".to_string(), 7, true), ("sorti.txt".to_string(), 3, false)]);
        let r = extraire(&f, &mut |_| true).unwrap();
        assert_eq!((std::fs::read_to_string(r.dossier.join("Été").join("déjà 日本.txt")).unwrap(), r.dossier.join("sorti.txt").is_file(), d.join("sorti.txt").exists()), ("bonjour".into(), true, false));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn rien_ne_sort_du_dossier() {
        let p = |s: &str| chemin_sur(s).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(p("../../Windows/x.dll").as_deref(), Some("Windows\\x.dll"));
        assert_eq!(p("C:\\Windows\\x.dll").as_deref(), Some("C_\\Windows\\x.dll"));
        assert_eq!(p("\\\\serveur\\a:b. ").as_deref(), Some("serveur\\a_b"));
        assert_eq!((p("nul.txt").as_deref(), p("COM1").as_deref(), p("commun").as_deref()), (Some("_nul.txt"), Some("_COM1"), Some("commun")));
        assert!(p("..").is_none() && p("/").is_none() && p("").is_none());
        assert_eq!((sans_suite(Path::new("a/photos.tar.gz")), sans_suite(Path::new("a/v1.2.zip")), sans_suite(Path::new("a/.zip"))), ("photos".into(), "v1.2".into(), ".zip".into()));
    }
}
