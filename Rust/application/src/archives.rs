//! Les archives (.zip, .7z, .rar, .tar…) sans WinRAR : la bibliothèque que Windows 11 a déjà pour les ouvrir (libarchive, dans `archiveint.dll`), appelée directement.
//! Les fichiers sont écrits ici, un par un : une archive ne peut rien poser en dehors de son dossier, et ne remplace jamais un fichier déjà là.
use crate::donnees::effet;
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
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
use windows::core::{s, w, HSTRING, PCSTR};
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
    ("1 fichier.", "1 file."),
    ("Il n'y a pas assez de place sur ce disque : il reste %1.", "There is not enough space on this drive: %1 left."),
    ("Le dossier « %1 » est incomplet.", "The \"%1\" folder is incomplete."),
    ("Laissés de côté, car Windows ne peut pas les écrire : %1.", "Left out, because Windows cannot write them: %1."),
    ("Des liens vers d'autres dossiers n'y sont pas : %1.", "Links to other folders are not included: %1."),
    ("%1 ne peut pas être lu : rien n'a été créé. %2", "%1 cannot be read: nothing was created. %2"),
    ("1 fichier, %1.", "1 file, %1."),
    ("%1 fichiers, %2.", "%1 files, %2."),
    ("et %1 de plus", "and %1 more"),
    ("Extraire", "Extract"),
    ("En .zip", "As .zip"),
    ("En .7z", "As .7z"),
    ("Tout le monde peut ouvrir un .zip. Un .7z est souvent plus petit, mais plus long à faire.", "Anyone can open a .zip. A .7z is often smaller, but takes longer to make."),
    ("Extraction : %1", "Extracting: %1"),
    ("Lecture : %1", "Reading: %1"),
    ("Cette archive est en plusieurs morceaux : Opti Monor ne sait pas encore l'ouvrir. 7-Zip, gratuit, le fait.", "This archive is in several parts: Opti Monor cannot open it yet. 7-Zip, which is free, can."),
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
    read_support_format_raw: fn(A) -> c_int;
    format: fn(A) -> c_int;
    filter_code: fn(A, c_int) -> c_int;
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
    entry_size_is_set: fn(E) -> c_int;
    entry_hardlink_utf8: fn(E) -> *const c_char;
    entry_hardlink_w: fn(E) -> *const u16;
    // Un nombre court sous Windows : le reste du registre ne veut rien dire.
    entry_filetype: fn(E) -> u16;
    entry_mtime: fn(E) -> i64;
    entry_is_encrypted: fn(E) -> c_int;
    entry_new: fn() -> E;
    entry_free: fn(E) -> ();
    entry_copy_pathname_w: fn(E, *const u16) -> ();
    entry_set_size: fn(E, i64) -> ();
    entry_set_filetype: fn(E, u32) -> ();
    entry_set_perm: fn(E, u16) -> ();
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
/// Un seul fichier compressé, sans archive autour : « notes.txt.gz ».
const SEUL: c_int = 0x90000;
const SEULS: &[&str] = &["gz", "bz2", "xz", "zst"];
/// La place à laisser sur le disque.
const MARGE: u64 = 1 << 30;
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
    /// Sa taille est annoncée : ce qui sort doit la faire.
    annoncee: bool,
    /// Le même fichier qu'un autre de l'archive, déjà sorti.
    comme: Option<String>,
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
            // Il accepte n'importe quoi : seulement pour les noms qui l'annoncent.
            let suite = f.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if en_morceaux(f) {
                return Err(t("Cette archive est en plusieurs morceaux : Opti Monor ne sait pas encore l'ouvrir. 7-Zip, gratuit, le fait."));
            }
            if SEULS.contains(&suite.as_str()) {
                (l.read_support_format_raw)(a.1);
            }
            if (l.read_open_filename_w)(a.1, HSTRING::from(f.as_os_str()).as_ptr(), 1 << 16) < PASSABLE {
                return Err(tf("Ce fichier n'est pas une archive, ou il est abîmé. %1", &[&erreur(l, a.1)]));
            }
            Ok(a)
        }
    }
    fn protegee(&self) -> bool {
        unsafe { (self.0.read_has_encrypted_entries)(self.1) > 0 }
    }
    fn seul(&self) -> bool {
        unsafe { (self.0.format)(self.1) & 0xff0000 == SEUL }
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
            if self.seul() && (l.filter_code)(self.1, 0) == 0 {
                return Err(tf("Ce fichier n'est pas une archive, ou il est abîmé. %1", &[&""]));
            }
            if (l.entry_is_encrypted)(e) > 0 || self.protegee() {
                return Err(t("Cette archive a un mot de passe : Opti Monor ne sait pas l'ouvrir. 7-Zip, gratuit, le fait."));
            }
            // Selon le genre d'archive, le nom n'est lisible que d'une des trois façons. La dernière : une vieille archive, avec les lettres d'un autre pays.
            let large = |p: *const u16| (!p.is_null()).then(|| HSTRING::from_wide(std::slice::from_raw_parts(p, (0..).take_while(|i| *p.add(*i) != 0).count())).to_string_lossy());
            let etroit = |p: *const c_char| if p.is_null() { None } else { CStr::from_ptr(p).to_str().ok().map(String::from) };
            let nom = etroit((l.entry_pathname_utf8)(e)).or_else(|| large((l.entry_pathname_w)(e))).unwrap_or_else(|| {
                let c = (l.entry_pathname)(e);
                if c.is_null() { String::new() } else { pc::decoder(CStr::from_ptr(c).to_bytes()) }
            });
            let comme = etroit((l.entry_hardlink_utf8)(e)).or_else(|| large((l.entry_hardlink_w)(e)));
            Ok(Some(Entree { nom, comme, annoncee: (l.entry_size_is_set)(e) != 0, taille: (l.entry_size)(e).max(0) as u64, genre: u32::from((l.entry_filetype)(e)), date: (l.entry_mtime)(e) }))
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
        let reserve = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || (base.chars().count() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c| "123456789¹²³".contains(c)));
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
/// « jeu.part1.rar » avec « jeu.part2.rar » à côté, ou « jeu.rar » avec « jeu.r00 ». Un morceau tout seul est ouvert quand même : il en manque.
fn en_morceaux(f: &Path) -> bool {
    let n = f.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let Some(base) = n.strip_suffix(".rar") else { return false };
    let suivant = match base.rsplit_once(".part").and_then(|(a, b)| Some((a, b.len(), b.parse::<u32>().ok()?))) {
        Some((_, _, x)) if x > 1 => return true,
        Some((a, l, x)) => format!("{a}.part{:0l$}.rar", x + 1),
        None => format!("{base}.r00"),
    };
    f.with_file_name(suivant).is_file()
}
/// Un dossier neuf, créé tout de suite : deux extractions lancées ensemble ne prennent pas le même.
fn dossier_neuf(parent: &Path, nom: &str) -> Rendu<PathBuf> {
    loop {
        let p = libre(parent, nom, "");
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(tf("%1 n'a pas pu être écrit : %2", &[&p.display(), &e])),
        }
    }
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
/// `continuer` rend faux pour arrêter : une grosse archive se lit en entier avant de se laisser compter.
pub fn contenu(f: &Path, continuer: &mut dyn FnMut() -> bool) -> Rendu<Contenu> {
    let a = Lecture::ouvrir(f)?;
    let (mut c, mut premiere) = (Contenu::default(), true);
    while let Some(e) = a.suivante(premiere)? {
        premiere = false;
        if !continuer() {
            return Err(t("Arrêté. Rien n'a été créé."));
        }
        let nom = if a.seul() { sans_suite(f) } else { e.nom };
        let Some(p) = chemin_sur(&nom) else { continue };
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
const ARRETEE: &str = "Arrêté. Ce qui était déjà sorti est resté dans le dossier.";
/// Assez de place pour ce qui vient, avec une marge : Windows vit mal un disque plein.
fn place(dossier: &Path, octets: u64) -> Rendu<()> {
    let mut libre = 0u64;
    let lu = unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&HSTRING::from(dossier.as_os_str()), Some(&mut libre), None, None) };
    if lu.is_ok() && libre < octets.saturating_add(MARGE) { Err(tf("Il n'y a pas assez de place sur ce disque : il reste %1.", &[&pc::taille(libre)])) } else { Ok(()) }
}
/// Sort tout dans un dossier neuf, à côté de l'archive. `suivre(octets)` rend faux pour arrêter.
pub fn extraire(f: &Path, suivre: &mut dyn FnMut(u64) -> bool) -> Rendu<Sorti> {
    let parent = f.parent().unwrap_or(Path::new("."));
    let a = Lecture::ouvrir(f)?;
    // Venue d'Internet : ses fichiers le restent, pour que Windows les contrôle à l'ouverture comme il le ferait pour l'archive.
    let marque = std::fs::read(format!("{}:Zone.Identifier", f.display())).ok();
    // « notes.txt.gz » donne un dossier « notes », avec « notes.txt » dedans.
    let nom = sans_suite(f);
    let seul = SEULS.iter().any(|x| f.extension().is_some_and(|e| e.eq_ignore_ascii_case(x))).then(|| Path::new(&nom).file_stem().map(|x| x.to_string_lossy().into_owned())).flatten();
    let nom = seul.as_deref().unwrap_or(&nom);
    if pc::a_blanc() {
        let vers = libre(parent, nom, "");
        let _ = effet(&format!("extraire {} vers {}", f.display(), vers.display()), || Ok::<(), String>(()));
        return Ok(Sorti { dossier: vers, ..Default::default() });
    }
    place(parent, 0)?;
    let vers = dossier_neuf(parent, nom)?;
    let mut s = Sorti { dossier: vers.clone(), ..Default::default() };
    match sortir(&a, f, &vers, marque.as_deref(), &mut s, suivre) {
        Ok(()) => Ok(s),
        Err(e) if s.fichiers == 0 => {
            // Rien n'est sorti : le dossier, créé à l'instant, ne sert à rien.
            let _ = std::fs::remove_dir_all(&vers);
            Err(if e == t(ARRETEE) { t("Arrêté. Rien n'a été créé.") } else { e })
        }
        Err(e) if e == t(ARRETEE) => Err(e),
        Err(e) => Err(format!("{e} {}", tf("Le dossier « %1 » est incomplet.", &[&vers.file_name().unwrap_or_default().to_string_lossy()]))),
    }
}
fn sortir(a: &Lecture, f: &Path, vers: &Path, marque: Option<&[u8]>, s: &mut Sorti, suivre: &mut dyn FnMut(u64) -> bool) -> Rendu<()> {
    let (mut premiere, mut total, mut compte) = (true, 0u64, 0u64);
    let mut o = vec![0u8; 1 << 18];
    while let Some(e) = a.suivante(premiere)? {
        premiere = false;
        let nom = if a.seul() { sans_suite(f) } else { e.nom.clone() };
        let Some(p) = chemin_sur(&nom).map(|p| vers.join(p)) else {
            s.ignores += usize::from(e.genre != DOSSIER);
            continue;
        };
        let dit = |x: std::io::Error| tf("%1 n'a pas pu être écrit : %2", &[&p.display(), &x]);
        if e.genre == DOSSIER {
            std::fs::create_dir_all(&p).map_err(dit)?;
            continue;
        }
        if e.genre != FICHIER && e.comme.is_none() {
            s.ignores += 1;
            continue;
        }
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(dit)?;
        }
        // Le même nom deux fois, aux majuscules près, ou déjà donné à un autre : le deuxième ne remplace pas le premier.
        let p = if !p.exists() { p.clone() } else { libre(p.parent().unwrap_or(vers), &p.file_stem().unwrap_or_default().to_string_lossy(), &p.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default()) };
        if let Some(c) = &e.comme {
            match chemin_sur(c).map(|c| vers.join(c)).filter(|c| c.is_file() && !p.exists()) {
                Some(c) => {
                    total += std::fs::copy(&c, &p).map_err(dit)?;
                    s.fichiers += 1;
                }
                None => s.ignores += 1,
            }
            continue;
        }
        let mut w = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(dit)?;
        let mut fait = 0u64;
        let r = loop {
            let n = match a.lire(&mut o) {
                Ok(0) if e.annoncee && !a.seul() && fait != e.taille => break Err(tf("L'archive s'arrête au milieu : télécharge-la à nouveau. %1", &[&nom])),
                Ok(0) => break Ok(()),
                Ok(n) => n,
                Err(x) => break Err(x),
            };
            if let Err(x) = w.write_all(&o[..n]) {
                break Err(dit(x));
            }
            (fait, total, compte) = (fait + n as u64, total + n as u64, compte + n as u64);
            if compte > MARGE / 4 {
                compte = 0;
                if let Err(x) = place(vers, 0) {
                    break Err(x);
                }
            }
            if !suivre(total) {
                break Err(t(ARRETEE));
            }
        };
        if let Err(x) = r {
            // Coupé au milieu : un morceau de fichier passerait pour un vrai.
            drop(w);
            let _ = std::fs::remove_file(&p);
            return Err(x);
        }
        if let Some(m) = marque {
            let _ = std::fs::write(format!("{}:Zone.Identifier", p.display()), m);
        }
        if let Some(d) = u64::try_from(e.date).ok().filter(|d| *d > 0).and_then(|d| UNIX_EPOCH.checked_add(Duration::from_secs(d))) {
            let _ = w.set_modified(d);
        }
        s.fichiers += 1;
    }
    Ok(())
}

/// Tous les fichiers d'un dossier, avec leur nom dans l'archive. Les liens vers ailleurs ne sont pas suivis, seulement comptés. Un dossier illisible arrête tout : une archive incomplète passerait pour une bonne.
fn ramasser(p: &Path, nom: String, v: &mut Vec<(PathBuf, String, bool, u64)>, liens: &mut usize) -> Rendu<()> {
    let dit = |e: std::io::Error| tf("%1 ne peut pas être lu : rien n'a été créé. %2", &[&p.display(), &e]);
    let m = std::fs::symlink_metadata(p).map_err(dit)?;
    if m.file_type().is_symlink() {
        *liens += 1;
        return Ok(());
    }
    v.push((p.into(), nom.clone(), m.is_dir(), m.len()));
    if m.is_dir() {
        let mut dedans = std::fs::read_dir(p).map_err(dit)?.collect::<Result<Vec<_>, _>>().map_err(dit)?;
        dedans.sort_by_key(|x| x.file_name());
        for x in dedans {
            ramasser(&x.path(), format!("{nom}/{}", x.file_name().to_string_lossy()), v, liens)?;
        }
    }
    Ok(())
}
/// Lui donne son vrai nom, sans jamais prendre la place d'un fichier arrivé entre-temps.
fn poser(partiel: &Path, dossier: &Path, base: &str, suite: &str) -> Rendu<PathBuf> {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};
    loop {
        let vers = libre(dossier, base, suite);
        match unsafe { MoveFileExW(&HSTRING::from(partiel.as_os_str()), &HSTRING::from(vers.as_os_str()), MOVE_FILE_FLAGS(0)) } {
            Ok(()) => return Ok(vers),
            Err(e) if [ERROR_ALREADY_EXISTS.to_hresult(), ERROR_FILE_EXISTS.to_hresult()].contains(&e.code()) => {}
            Err(e) => return Err(e.message()),
        }
    }
}
/// L'archive créée, et le nombre de liens laissés de côté.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Creee {
    pub fichier: PathBuf,
    pub liens: usize,
}
/// Met un fichier ou un dossier dans une archive neuve, à côté de lui. `genre` : « zip » ou « 7z ».
pub fn creer(source: &Path, genre: &str, suivre: &mut dyn FnMut(u64, u64) -> bool) -> Rendu<Creee> {
    let l = lib()?;
    let nom = source.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| t("Rien à mettre dans l'archive."))?;
    let base = if source.is_dir() { nom.clone() } else { source.file_stem().unwrap_or_default().to_string_lossy().into_owned() };
    let (dossier, suite) = (source.parent().unwrap_or(Path::new(".")), format!(".{genre}"));
    if pc::a_blanc() {
        let vers = libre(dossier, &base, &suite);
        let _ = effet(&format!("créer {}", vers.display()), || Ok::<(), String>(()));
        return Ok(Creee { fichier: vers, liens: 0 });
    }
    place(dossier, 0)?;
    let (mut v, mut liens) = (vec![], 0);
    ramasser(source, nom, &mut v, &mut liens)?;
    let total: u64 = v.iter().filter(|x| !x.2).map(|x| x.3).sum();
    if v.is_empty() {
        return Err(t("Rien à mettre dans l'archive."));
    }
    // Sous un autre nom tant qu'elle n'est pas finie : une archive coupée ne se confond pas avec une bonne.
    static RANG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let partiel = dossier.join(format!("{base}{suite}.{}-{}.partiel", std::process::id(), RANG.fetch_add(1, Ordering::Relaxed)));
    let r = unsafe { ecrire(l, &v, &partiel, genre, total, suivre) }.and_then(|_| poser(&partiel, dossier, &base, &suite));
    if r.is_err() {
        let _ = std::fs::remove_file(&partiel);
    }
    r.map(|fichier| Creee { fichier, liens })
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
        let (mut o, mut fait, mut compte) = (vec![0u8; 1 << 18], 0u64, 0u64);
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
                (reste, fait, compte) = (reste - n as u64, fait + n as u64, compte + n as u64);
                if compte > MARGE / 4 {
                    compte = 0;
                    place(vers.parent().unwrap_or(vers), 0)?;
                }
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
        contenu(&f, &mut || suivre(0, 1))
            .and_then(|c| place(f.parent().unwrap_or(&f), c.octets).map(|_| c))
            .and_then(|c| extraire(&f, &mut |n| suivre(n, c.octets)))
            .map(|s| (s.dossier.clone(), if s.ignores > 0 { dire_sorti(&s) } else { String::new() }))
    } else {
        creer(&f, "zip", &mut suivre).map(|x| (x.fichier.clone(), if x.liens > 0 { dire_creee(&x) } else { String::new() }))
    };
    if let Some(p) = &fenetre {
        let _ = unsafe { p.StopProgressDialog() };
    }
    let dire = |s: &str| {
        if !pc::a_blanc() {
            unsafe { MessageBoxW(None, &HSTRING::from(s), &HSTRING::from(nom.as_str()), MB_OK | MB_ICONWARNING) };
        }
    };
    match r {
        Ok((p, reste)) => {
            let _ = crate::onglets::fichiers::montrer_dans_windows(&p.display().to_string());
            if !reste.is_empty() {
                dire(&reste);
            }
        }
        Err(e) => dire(&e),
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
fn nom_court(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
/// « Sorti dans « x ». », avec ce qui n'a pas suivi.
fn dire_sorti(s: &Sorti) -> String {
    let dit = tf("Sorti dans « %1 ».", &[&nom_court(&s.dossier)]);
    if s.ignores == 0 { dit } else { format!("{dit} {}", tf("Laissés de côté, car Windows ne peut pas les écrire : %1.", &[&s.ignores])) }
}
fn dire_creee(x: &Creee) -> String {
    let dit = tf("Créée : « %1 ».", &[&nom_court(&x.fichier)]);
    if x.liens == 0 { dit } else { format!("{dit} {}", tf("Des liens vers d'autres dossiers n'y sont pas : %1.", &[&x.liens])) }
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
            let l = Ligne::nouvelle(phrase.clone(), detail);
            let l = if *total > 0 { l.droite(Droite::Jauge(*n as f32 / *total as f32, Ton::Accent)) } else { l };
            v.push(l.bouton(B::simple(t("Arrêter"), action("voir archive-arret", Value::Null))));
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
                self.lancer(tf("Extraction : %1", &[&nom_court(&f)]), c, move |suivre| {
                    place(f.parent().unwrap_or(&f), total)?;
                    extraire(&f, &mut |n| suivre(n, total)).map(|s| (dire_sorti(&s), s.dossier))
                });
            }
            "archive-creer" => {
                c.fermer_fiche();
                let (f, genre) = (PathBuf::from(mot(&v["Dossier"])), mot(&v["Genre"]));
                self.lancer(tf("Création : %1", &[&nom_court(&f)]), c, move |suivre| creer(&f, &genre, suivre).map(|x| (dire_creee(&x), x.fichier)));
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
                    if self.travail.is_some() {
                        return;
                    }
                    // Certaines se lisent en entier avant de se laisser compter : ça se voit, et ça s'arrête.
                    let arret = Arc::new(AtomicBool::new(false));
                    self.travail = Some((tf("Lecture : %1", &[&nom_court(Path::new(&f))]), 0, 0, arret.clone()));
                    c.faire("archive-lue", move || (contenu(Path::new(&f), &mut || !arret.load(Ordering::Relaxed)), f));
                }
            }
            "archive-lue" => {
                self.travail = None;
                match prendre::<(Rendu<Contenu>, String)>(r) {
                    Some((Ok(x), f)) => c.fiche(fiche_contenu(&x, &f)),
                    Some((Err(e), _)) => c.dire(e),
                    None => c.dire(t("Ce travail s'est arrêté avant la fin.")),
                }
            }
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
    let mut lignes: Vec<Ligne> = x.racine.iter().take(LIGNES).map(|(nom, taille, dossier)| Ligne::nouvelle(nom.clone(), "").signe(if *dossier { '\u{E8B7}' } else { '\u{E8A5}' }, Ton::Discret).droite(Droite::Etat(if *taille > 0 || *dossier { pc::taille(*taille) } else { String::new() }, Ton::Discret))).collect();
    if x.racine.len() > LIGNES {
        lignes.push(Ligne::nouvelle(tf("et %1 de plus", &[&(x.racine.len() - LIGNES)]), "").ton(Ton::Discret));
    }
    let taille = pc::taille(x.octets);
    Fiche {
        titre: Path::new(f).file_name().unwrap_or_default().to_string_lossy().into_owned(),
        texte: if x.fichiers == 1 && x.octets == 0 { t("1 fichier.") } else if x.fichiers == 1 { tf("1 fichier, %1.", &[&taille]) } else { tf("%1 fichiers, %2.", &[&x.fichiers, &taille]) },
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
            let a = creer(&s, g, &mut |n, t| { dernier = (n, t); true }).unwrap().fichier;
            assert_eq!((a.file_name().unwrap().to_string_lossy().into_owned(), dernier), (format!("Été 日本.{g}"), (700_007, 700_007)));
            let c = contenu(&a, &mut || true).unwrap();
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
        assert!(contenu(&d.join("faux.rar"), &mut || true).is_err() && extraire(&d.join("faux.rar"), &mut |_| true).is_err() && !d.join("faux").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Un .rar tout petit, fait à la main : « Été/déjà 日本.txt », et un fichier qui voudrait sortir du dossier.
    #[test]
    fn un_rar() {
        const RAR: &str = "526172211a070100c51a333203010000d97937f124020207040720c8f0b6a5000017c38974c3a92f64c3a96ac3a020e697a5e69cac2e747874626f6e6a6f7572b5d0ed4a190202030403200f0467f500000c2e2e2f736f7274692e7478746e6f6e19b23a3503050000";
        let d = ici("rar");
        let f = d.join("petit.rar");
        std::fs::write(&f, (0..RAR.len() / 2).map(|i| u8::from_str_radix(&RAR[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>()).unwrap();
        assert_eq!(contenu(&f, &mut || true).unwrap().racine, [("Été".to_string(), 7, true), ("sorti.txt".to_string(), 3, false)]);
        let r = extraire(&f, &mut |_| true).unwrap();
        assert_eq!((std::fs::read_to_string(r.dossier.join("Été").join("déjà 日本.txt")).unwrap(), r.dossier.join("sorti.txt").is_file(), d.join("sorti.txt").exists()), ("bonjour".into(), true, false));
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Un fichier d'un .tar : son en-tête, puis ce qu'il contient.
    fn tar(nom: &str, genre: u8, lien: &str, dedans: &[u8]) -> Vec<u8> {
        let mut e = [0u8; 512];
        let mut poser = |ou: usize, s: &[u8]| e[ou..ou + s.len()].copy_from_slice(s);
        poser(0, nom.as_bytes());
        poser(100, b"0000644\0");
        poser(108, b"0000000\0");
        poser(116, b"0000000\0");
        poser(124, format!("{:011o}\0", dedans.len()).as_bytes());
        poser(136, b"14000000000\0");
        poser(148, b"        ");
        poser(156, &[genre]);
        poser(157, lien.as_bytes());
        poser(257, b"ustar\x0000");
        let somme: u32 = e.iter().map(|b| u32::from(*b)).sum();
        e[148..156].copy_from_slice(format!("{somme:06o}\0 ").as_bytes());
        let mut v = e.to_vec();
        v.extend(dedans);
        v.resize(v.len().next_multiple_of(512), 0);
        v
    }
    #[test]
    fn cas_a_part() {
        let d = ici("cas");
        // Un seul fichier compressé, sans archive autour.
        const GZ: &str = "1f8b08000000000000ff4bcacfcbca2f2d0200c8f0b6a507000000";
        std::fs::write(d.join("notes.txt.gz"), (0..GZ.len() / 2).map(|i| u8::from_str_radix(&GZ[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>()).unwrap();
        assert_eq!(contenu(&d.join("notes.txt.gz"), &mut || true).unwrap().racine[0].0, "notes.txt");
        let r = extraire(&d.join("notes.txt.gz"), &mut |_| true).unwrap();
        assert!(r.dossier.ends_with("notes") && std::fs::read_to_string(r.dossier.join("notes.txt")).unwrap() == "bonjour", "{r:?}");
        std::fs::write(d.join("faux.gz"), "pas une archive").unwrap();
        assert!(contenu(&d.join("faux.gz"), &mut || true).is_err());
        // Le même fichier sous deux noms, un raccourci d'un autre système, et une date impossible.
        let v = [tar("un.txt", b'0', "", b"bonjour"), tar("deux.txt", b'1', "un.txt", b""), tar("vers", b'2', "/etc/passwd", b""), vec![0; 1024]].concat();
        std::fs::write(d.join("liens.tar"), v).unwrap();
        let r = extraire(&d.join("liens.tar"), &mut |_| true).unwrap();
        assert!(r.fichiers == 2 && r.ignores == 1 && std::fs::read_to_string(r.dossier.join("deux.txt")).unwrap() == "bonjour", "{r:?}");
        // Coupée au milieu : le premier fichier reste, le deuxième, tronqué, n'est pas laissé là.
        let v = [tar("un.txt", b'0', "", b"bonjour"), tar("deux.bin", b'0', "", &[7; 4000])].concat();
        std::fs::write(d.join("coupee.tar"), &v[..v.len() - 2000]).unwrap();
        crate::langue::forcer(None);
        let e = extraire(&d.join("coupee.tar"), &mut |_| true).unwrap_err();
        assert!(e.contains("incomplet") && d.join("coupee").join("un.txt").is_file() && !d.join("coupee").join("deux.bin").exists(), "{e}");
        // Arrêtée avant le premier fichier : rien ne reste.
        assert!(extraire(&d.join("liens.tar"), &mut |_| false).is_err() && !d.join("liens (2)").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn deux_a_la_fois_et_noms_en_double() {
        let d = ici("double");
        // « photo.jpg » devient « photo (2).jpg » : le vrai « photo (2).jpg » trouve quand même sa place.
        let mut o: Vec<u8> = vec![];
        for (n, x) in [("Photo.jpg", b"un"), ("photo.jpg", b"de"), ("photo (2).jpg", b"tr")] {
            o.extend(tar(n, b'0', "", x));
        }
        o.extend([0; 1024]);
        std::fs::write(d.join("album.tar"), &o).unwrap();
        // Deux extractions ensemble : chacune son dossier.
        let f = d.join("album.tar");
        let v: Vec<Sorti> = std::thread::scope(|s| [0; 4].map(|_| s.spawn(|| extraire(&f, &mut |_| true).unwrap())).map(|x| x.join().unwrap()).into());
        let mut noms: Vec<_> = v.iter().map(|x| x.dossier.clone()).collect();
        noms.sort();
        noms.dedup();
        assert!(noms.len() == 4 && v.iter().all(|x| x.fichiers == 3), "{v:?}");
        // En plusieurs morceaux : dit franchement.
        for n in ["jeu.part1.rar", "jeu.part2.rar", "vieux.rar", "vieux.r00", "seul.part01.rar"] {
            std::fs::write(d.join(n), "x").unwrap();
        }
        assert_eq!(["jeu.part1.rar", "jeu.part2.rar", "vieux.rar", "seul.part01.rar", "album.tar"].map(|n| en_morceaux(&d.join(n))), [true, true, true, false, false]);
        assert!(contenu(&d.join("jeu.part1.rar"), &mut || true).unwrap_err().contains("morceaux"));
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn rien_ne_sort_du_dossier() {
        let p = |s: &str| chemin_sur(s).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(p("../../Windows/x.dll").as_deref(), Some("Windows\\x.dll"));
        assert_eq!(p("C:\\Windows\\x.dll").as_deref(), Some("C_\\Windows\\x.dll"));
        assert_eq!(p("\\\\serveur\\a:b. ").as_deref(), Some("serveur\\a_b"));
        assert_eq!((p("nul.txt").as_deref(), p("COM1").as_deref(), p("commun").as_deref()), (Some("_nul.txt"), Some("_COM1"), Some("commun")));
        assert_eq!(p("comp/comm.py/com0/lpt9.txt").as_deref(), Some("comp\\comm.py\\com0\\_lpt9.txt"), "des noms ordinaires");
        assert!(p("..").is_none() && p("/").is_none() && p("").is_none());
        assert_eq!((sans_suite(Path::new("a/photos.tar.gz")), sans_suite(Path::new("a/v1.2.zip")), sans_suite(Path::new("a/.zip"))), ("photos".into(), "v1.2".into(), ".zip".into()));
    }
}
