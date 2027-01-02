//! Ce que contient un dossier : sa taille, un lien vers ailleurs, des choses à la personne. Jamais suivi au-delà d'un lien.
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT};

pub(crate) const LIEN: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0;
pub(crate) const DOSSIER: u32 = FILE_ATTRIBUTE_DIRECTORY.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contenu {
    pub octets: u64,
    pub fichiers: u64,
    /// Un lien ou une jonction dedans : il mène peut-être ailleurs.
    pub lien: Option<PathBuf>,
    /// Une sauvegarde, un document, des mots de passe : le premier trouvé.
    pub personnel: Option<PathBuf>,
    /// Un dossier au nom trop général pour le dire (« config ») : le premier trouvé.
    pub vague: Option<PathBuf>,
    /// Un pilote de Windows : le premier trouvé.
    pub pilote: Option<PathBuf>,
    /// Trop long, ou un dossier interdit : on n'a pas tout vu.
    pub incomplet: bool,
}
/// Le temps de Windows (100 ns depuis 1601) en secondes depuis 1970.
pub(crate) fn secondes(filetime: u64) -> i64 {
    (filetime / 10_000_000) as i64 - 11_644_473_600
}

/// La règle est large exprès : elle ne fait que décocher. Ce qu'un désinstallateur a laissé est souvent ce que la personne y a mis.
const DOSSIERS_A_ELLE: &[&str] = &[
    "save", "saves", "savegame", "savegames", "saved games", "save games", "savedata", "savedgames", "saveddata", "saved", "sauvegarde", "sauvegardes", "worlds", "user data", "userdata", "user", "users", "utilisateurs", "profile", "profiles", "profil", "profils", "my games", "screenshots", "captures", "recordings", "enregistrements", "replays", "clips", "documents", "my documents", "mes documents", "projects", "projets", "mes projets", "workspace", "workspaces",
    "backup", "backups", "wallets", "data", "datas", "donnees", "données", "database", "databases", "db", "pgdata", "account", "accounts", "comptes", "photos", "videos", "vidéos", "music", "musique", "downloads", "téléchargements", "telechargements", "exports", "export", "output", "notes", "uploads",
];
/// Beaucoup de programmes livrent un dossier de ce nom : dans Program Files, c'est ce qu'il contient qui compte. Ailleurs, le nom suffit pour douter.
const DOSSIERS_VAGUES: &[&str] = &["config", "configs", "configuration", "conf", "settings", "reglages", "réglages", "preferences", "préférences", "session", "sessions", "history", "historique", "library", "bibliotheque", "bibliothèque"];
const FICHIERS_A_ELLE: &[&str] = &["login data", "places.sqlite", "key4.db", "logins.json", "wallet.dat", "bookmarks", "pg_version", "postgresql.conf", "ibdata1", "mongod.lock", "wiredtiger", "dump.rdb", "id_rsa", "id_ed25519"];
/// Toujours, où qu'ils soient : sauvegardes, documents, bases de données, vidéos, boîtes aux lettres, clés, disques virtuels.
const GENRES_A_ELLE: &[&str] = &[
    "sav", "save", "savegame", "docx", "doc", "docm", "xlsx", "xls", "xlsm", "pptx", "ppt", "odt", "ods", "odp", "odg", "rtf", "pages", "numbers", "one", "ipynb", "csv", "psd", "psb", "ai", "indd", "blend", "als", "flp", "prproj", "aep", "veg", "kra", "xcf", "rpp", "ptx", "cpr", "aup3", "drp", "dwg", "dxf", "skp", "3ds", "max", "stl", "step", "f3d",
    "db", "db3", "sqlite", "sqlite3", "sqlitedb", "mdb", "accdb", "mdf", "ldf", "ndf", "frm", "ibd", "myd", "myi", "fdb", "gdb", "dbf", "edb", "realm", "lmdb", "ldb", "rdb", "aof", "wt", "sql", "sqlite-journal", "sqlite-wal", "db-journal", "db-wal", "db-shm", "wal",
    "mp4", "mkv", "mov", "avi", "wmv", "m4v", "webm", "mts", "m2ts", "flv", "heic", "heif", "raw", "cr2", "cr3", "nef", "arw", "dng", "orf", "rw2", "raf", "kdbx", "kdb", "gpg", "pgp", "pem", "pfx", "p12", "ppk", "key", "pst", "ost", "mbox", "eml", "msg", "vhd", "vhdx", "vdi", "vmdk", "qcow2", "ova", "bak", "backup", "torrent",
];
/// Les siens, ou ceux du programme : comptés seulement hors de ses dossiers d'images et d'aide.
const GENRES_MELES: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "tif", "tiff", "bmp", "pdf", "mp3", "wav", "flac", "ogg", "m4a", "aac", "opus", "aiff", "mid", "zip", "7z", "rar", "tar", "gz", "iso", "epub"];
const DECOR: &[&str] = &["assets", "resources", "resource", "res", "icons", "icon", "images", "image", "img", "pictures", "skins", "skin", "themes", "theme", "textures", "sprites", "sounds", "sound", "audio", "media", "locales", "locale", "lang", "languages", "help", "aide", "doc", "docs", "manual", "www", "web", "html", "static", "ui", "gfx", "fonts", "node_modules", "lib", "samples", "templates"];
/// Un réglage, quand le nom et le genre du fichier le disent ensemble : « comptes.json », « Settings.ini ».
const REGLAGES: &[&str] = &["config", "conf", "settings", "setting", "prefs", "preferences", "options", "user", "users", "account", "accounts", "profile", "profiles", "comptes", "compte", "reglages", "parametres", "session", "sessions", "history", "historique", "favoris", "favorites", "bookmarks", "database", "data", "state", "servers", "sites", "hosts", "local"];
/// Rien que le nom : c'est peut-être à la personne, donc ce ne sera jamais coché d'avance. `decor` : on est dans les images ou l'aide du programme.
pub fn a_elle(nom: &str, dossier: bool, decor: bool) -> bool {
    let n = nom.to_lowercase();
    if dossier {
        return DOSSIERS_A_ELLE.contains(&n.as_str());
    }
    if FICHIERS_A_ELLE.contains(&n.as_str()) {
        return true;
    }
    let Some((debut, genre)) = n.rsplit_once('.') else { return false };
    // Livrés avec le programme : sa licence, les textes de son désinstallateur (Inno Setup), du code au même nom que des vidéos.
    if n.ends_with(".d.mts") || (genre == "rtf" && ["license", "licence", "eula"].iter().any(|m| debut.starts_with(m))) || (genre == "msg" && debut.strip_prefix("unins").is_some_and(|x| x.len() == 3 && x.bytes().all(|c| c.is_ascii_digit()))) {
        return false;
    }
    let reglage = || ["json", "ini", "cfg", "conf", "xml", "yaml", "yml", "toml", "dat", "txt", "bin", "plist", "properties"].contains(&genre) && debut.split(['.', '_', '-', ' ']).any(|m| REGLAGES.contains(&m));
    GENRES_A_ELLE.contains(&genre) || (!decor && (GENRES_MELES.contains(&genre) || reglage()))
}

struct Travail {
    pile: Mutex<(Vec<PathBuf>, usize)>,
    reveil: Condvar,
    total: Mutex<Contenu>,
    fin: AtomicBool,
}
/// Tout le dossier, à plusieurs. `duree` : au bout de ce temps, ce qui est vu est vu.
pub fn regarder(dossier: &Path, duree: Duration, arret: &AtomicBool) -> Contenu {
    let limite = Instant::now() + duree;
    let t = Travail { pile: Mutex::new((vec![dossier.into()], 0)), reveil: Condvar::new(), total: Mutex::default(), fin: AtomicBool::new(false) };
    let un = || {
        let mut c = Contenu::default();
        loop {
            let d = {
                let mut p = t.pile.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if t.fin.load(Ordering::Relaxed) {
                        break None;
                    }
                    if let Some(d) = p.0.pop() {
                        p.1 += 1;
                        break Some(d);
                    }
                    if p.1 == 0 {
                        break None;
                    }
                    p = t.reveil.wait(p).unwrap_or_else(|e| e.into_inner());
                }
            };
            let Some(d) = d else { break };
            let suite = lire(dossier, &d, &mut c);
            let trop = Instant::now() >= limite || arret.load(Ordering::Relaxed);
            let mut p = t.pile.lock().unwrap_or_else(|e| e.into_inner());
            p.1 -= 1;
            if trop {
                c.incomplet |= !suite.is_empty() || !p.0.is_empty() || p.1 > 0;
                t.fin.store(true, Ordering::Relaxed);
            }
            p.0.extend(suite);
            drop(p);
            t.reveil.notify_all();
        }
        t.reveil.notify_all();
        let mut r = t.total.lock().unwrap_or_else(|e| e.into_inner());
        r.octets += c.octets;
        r.fichiers += c.fichiers;
        r.incomplet |= c.incomplet;
        r.lien = r.lien.take().or(c.lien);
        r.personnel = r.personnel.take().or(c.personnel);
        r.vague = r.vague.take().or(c.vague);
        r.pilote = r.pilote.take().or(c.pilote);
    };
    std::thread::scope(|s| {
        for _ in 1..std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 6) {
            s.spawn(un);
        }
        un();
    });
    t.total.into_inner().unwrap_or_else(|e| e.into_inner())
}
/// Un seul dossier. Rend ceux qu'il contient.
fn lire(base: &Path, d: &Path, c: &mut Contenu) -> Vec<PathBuf> {
    let mut v = vec![];
    // Une image parmi celles du programme n'est pas une photo ; la même, ailleurs, en est peut-être une.
    let decor = d.strip_prefix(base).is_ok_and(|d| d.components().any(|c| DECOR.contains(&c.as_os_str().to_string_lossy().to_lowercase().as_str())));
    let Ok(contenu) = std::fs::read_dir(d) else {
        c.incomplet = true;
        return v;
    };
    for e in contenu {
        // Avec les attributs déjà donnés par Windows : aucun fichier n'est ouvert.
        let Some((e, m)) = e.ok().and_then(|e| e.metadata().ok().map(|m| (e, m))) else {
            c.incomplet = true;
            continue;
        };
        let a = m.file_attributes();
        let nom = e.file_name();
        if c.personnel.is_none() && a_elle(&nom.to_string_lossy(), a & DOSSIER != 0, decor) {
            c.personnel = Some(e.path());
        }
        if c.vague.is_none() && a & DOSSIER != 0 && DOSSIERS_VAGUES.contains(&nom.to_string_lossy().to_lowercase().as_str()) {
            c.vague = Some(e.path());
        }
        if a & LIEN != 0 {
            c.lien.get_or_insert_with(|| e.path());
        } else if a & DOSSIER != 0 {
            v.push(e.path());
        } else {
            if c.pilote.is_none() && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("sys")) {
                c.pilote = Some(e.path());
            }
            c.octets += m.len();
            c.fichiers += 1;
        }
    }
    v
}

/// La taille de plusieurs dossiers, l'un après l'autre par fil ; `suite` reçoit chacun dès qu'il est connu.
pub fn mesurer(dossiers: &[(String, PathBuf)], arret: &AtomicBool, suite: &(dyn Fn(&str, u64) + Sync)) {
    let n = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                while let Some((cle, d)) = dossiers.get(n.fetch_add(1, Ordering::Relaxed)).filter(|_| !arret.load(Ordering::Relaxed)) {
                    let c = regarder(d, Duration::from_secs(20), arret);
                    // Vu en partie seulement : une taille fausse serait pire que rien.
                    if !c.incomplet {
                        suite(cle, c.octets);
                    }
                }
            });
        }
    });
}
/// Un vrai dossier, sans lien nulle part sur le chemin.
pub fn sans_lien(p: &Path) -> bool {
    p.ancestors().filter(|a| a.parent().is_some()).all(|a| a.symlink_metadata().is_ok_and(|m| m.file_attributes() & LIEN == 0))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn contenu_d_un_dossier() {
        let d = std::env::temp_dir().join(format!("OptiMonorEssai-dossiers-{}", std::process::id()));
        for (f, n) in [("a.bin", 10), ("x\\b.bin", 20), ("x\\y\\c.bin", 30), ("z\\d.bin", 40)] {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), vec![0; n]).unwrap();
        }
        let non = AtomicBool::new(false);
        let r = regarder(&d, Duration::from_secs(9), &non);
        assert_eq!(r, Contenu { octets: 100, fichiers: 4, ..Default::default() });
        std::fs::create_dir(d.join("z\\Saves")).unwrap();
        assert_eq!(regarder(&d, Duration::from_secs(9), &non).personnel, Some(d.join("z\\Saves")));
        // Une jonction n'est pas suivie : ses 100 octets ne comptent pas deux fois.
        let j = d.join("x\\lien");
        std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&j).arg(d.join("z")).output().unwrap();
        let r = regarder(&d, Duration::from_secs(9), &non);
        assert_eq!((r.octets, r.lien.as_deref()), (100, Some(j.as_path())));
        assert!(sans_lien(&d.join("z")) == sans_lien(&d) && !sans_lien(&j.join("Saves")), "derrière une jonction");
        assert!(regarder(&d.join("absent"), Duration::from_secs(1), &non).incomplet);
        assert!(regarder(&d, Duration::ZERO, &non).incomplet);
        let vus = Mutex::new(vec![]);
        mesurer(&[("z".into(), d.join("z")), ("non".into(), d.join("absent"))], &non, &|c, n| vus.lock().unwrap().push((c.to_string(), n)));
        assert_eq!(vus.into_inner().unwrap(), [("z".to_string(), 40)]);
        std::fs::remove_dir(&j).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn choses_a_elle() {
        for d in ["SaveGames", "data", "pgdata", "Mes projets", "comptes"] {
            assert!(a_elle(d, true, false), "{d}");
        }
        for f in ["partie.SAV", "Login Data", "notes.docx", "PG_VERSION", "base.db", "base.sqlite-wal", "vacances.mp4", "photo.jpg", "cle.pem", "comptes.json", "Settings.ini", "disque.vhdx", "archive.zip", "journal.bak", "Roman.rtf", "unins.msg", "courrier.msg", "camera.mts", "user_prefs.xml", "ibdata1"] {
            assert!(a_elle(f, false, false), "{f}");
        }
        assert!(["bin", "locales", "resources", "plugins", "config", "library"].iter().all(|d| !a_elle(d, true, false)));
        assert!(["app.exe", "saves", "lib.dll", "package.json", "LICENSE.txt", "resources.pak", "icudtl.dat", "License_fr.rtf", "unins000.msg", "index.d.mts"].iter().all(|f| !a_elle(f, false, false)));
        // Les images du programme, à leur place habituelle. Une vidéo ou une base de données reste une donnée partout.
        assert!(!a_elle("logo.png", false, true) && a_elle("logo.png", false, false) && a_elle("film.mkv", false, true) && a_elle("base.db", false, true));
    }
}
