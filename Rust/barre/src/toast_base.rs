//! Les notifications que Windows garde, et ses réglages, en lecture seule.
//!
//! Sans l'Explorateur, Windows accepte toujours les notifications des programmes et les range dans sa base ; seul leur dessin manque. La base est
//! ouverte avec la bibliothèque SQLite de Windows, le temps d'une question, et refermée. Rien n'y est jamais écrit, et ce qu'elle contient ne va
//! dans aucun fichier de la barre. L'idée vient de mnotify (MIT) ; aucun code n'en est repris.
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::*;

use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Registry::*;

/// Une notification telle que Windows l'a rangée.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rangee {
    pub numero: i64,
    /// L'identité de son programme.
    pub de: String,
    pub xml: String,
    pub marque: String,
    pub groupe: String,
    /// En secondes depuis 1970.
    pub quand: i64,
    /// Son programme la veut dans la liste, sans l'afficher.
    pub discrete: bool,
    /// Ce que valent les « {mots} » de son texte.
    pub valeurs: Vec<(String, String)>,
}

type Base = *mut c_void;
type Question = *mut c_void;
/// Ce qu'il faut de la bibliothèque de Windows.
struct Sqlite {
    ouvrir: unsafe extern "system" fn(*const c_char, *mut Base, c_int, *const c_char) -> c_int,
    fermer: unsafe extern "system" fn(Base) -> c_int,
    patience: unsafe extern "system" fn(Base, c_int) -> c_int,
    preparer: unsafe extern "system" fn(Base, *const c_char, c_int, *mut Question, *mut *const c_char) -> c_int,
    donner: unsafe extern "system" fn(Question, c_int, i64) -> c_int,
    avancer: unsafe extern "system" fn(Question) -> c_int,
    entier: unsafe extern "system" fn(Question, c_int) -> i64,
    octets: unsafe extern "system" fn(Question, c_int) -> *const u8,
    combien: unsafe extern "system" fn(Question, c_int) -> c_int,
    finir: unsafe extern "system" fn(Question) -> c_int,
}
fn sqlite() -> Option<&'static Sqlite> {
    static S: OnceLock<Option<Sqlite>> = OnceLock::new();
    S.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! f {
            ($n:literal) => {
                std::mem::transmute(GetProcAddress(m, s!($n))?)
            };
        }
        Some(Sqlite { ouvrir: f!("sqlite3_open_v2"), fermer: f!("sqlite3_close_v2"), patience: f!("sqlite3_busy_timeout"), preparer: f!("sqlite3_prepare_v2"), donner: f!("sqlite3_bind_int64"), avancer: f!("sqlite3_step"), entier: f!("sqlite3_column_int64"), octets: f!("sqlite3_column_blob"), combien: f!("sqlite3_column_bytes"), finir: f!("sqlite3_finalize") })
    })
    .as_ref()
}
const LIGNE: c_int = 100;
const FINI: c_int = 101;
const LECTURE_SEULE: c_int = 1;
const UN_SEUL_FIL: c_int = 0x8000;

/// Refermée quand on la lâche.
struct Ouverte(&'static Sqlite, Base);
impl Drop for Ouverte {
    fn drop(&mut self) {
        unsafe { (self.0.fermer)(self.1) };
    }
}
impl Ouverte {
    fn ouvrir(ou: &Path) -> std::result::Result<Ouverte, String> {
        // Sans la base, SQLite répondrait « introuvable » : pas la peine de charger sa bibliothèque.
        if !ou.is_file() {
            return Err("Windows n'a pas de base de notifications".into());
        }
        let s = sqlite().ok_or("winsqlite3.dll manque")?;
        let nom = CString::new(ou.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        let mut b = std::ptr::null_mut();
        let r = unsafe { (s.ouvrir)(nom.as_ptr(), &mut b, LECTURE_SEULE | UN_SEUL_FIL, std::ptr::null()) };
        let o = Ouverte(s, b);
        if r != 0 {
            return Err(format!("la base ne s'ouvre pas ({r})"));
        }
        unsafe { (s.patience)(b, 150) };
        Ok(o)
    }
    /// Une question, avec ses nombres ; `une` reçoit chaque ligne.
    fn lire(&self, quoi: &str, nombres: &[i64], mut une: impl FnMut(&Sqlite, Question)) -> std::result::Result<(), String> {
        let texte = CString::new(quoi).map_err(|e| e.to_string())?;
        let mut q = std::ptr::null_mut();
        unsafe {
            let r = (self.0.preparer)(self.1, texte.as_ptr(), -1, &mut q, std::ptr::null_mut());
            if r != 0 {
                return Err(format!("la base de Windows a changé de forme ({r})"));
            }
            for (n, v) in nombres.iter().enumerate() {
                (self.0.donner)(q, n as c_int + 1, *v);
            }
            let r = loop {
                match (self.0.avancer)(q) {
                    LIGNE => une(self.0, q),
                    r => break r,
                }
            };
            (self.0.finir)(q);
            if r == FINI { Ok(()) } else { Err(format!("la base ne se lit pas ({r})")) }
        }
    }
}
unsafe fn octets(s: &Sqlite, q: Question, n: c_int) -> Vec<u8> {
    let p = (s.octets)(q, n);
    let l = (s.combien)(q, n);
    if p.is_null() || l <= 0 { vec![] } else { std::slice::from_raw_parts(p, l as usize).to_vec() }
}
/// UTF-8 d'ordinaire ; UTF-16 si le programme l'a donné ainsi.
fn texte(o: Vec<u8>) -> String {
    let seize = o.starts_with(&[0xff, 0xfe]) || o.len() > 3 && o[1] == 0 && o[3] == 0;
    if seize {
        let u: Vec<u16> = o.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8(o).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}
/// Les heures de Windows (depuis 1601, par dixièmes de microseconde) en secondes depuis 1970.
fn en_secondes(t: i64) -> i64 {
    t / 10_000_000 - 11_644_473_600
}

/// Là où Windows range ses notifications.
pub fn la_base() -> Option<PathBuf> {
    #[cfg(any(test, feature = "scenario"))]
    return None;
    #[cfg(not(any(test, feature = "scenario")))]
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Microsoft\\Windows\\Notifications\\wpndatabase.db"))
}
/// Le numéro de la dernière : tout ce qui a un numéro plus grand sera neuf.
pub fn derniere(ou: &Path) -> std::result::Result<i64, String> {
    let mut n = 0;
    Ouverte::ouvrir(ou)?.lire("SELECT ifnull(max(Id), 0) FROM Notification", &[], |s, q| n = unsafe { (s.entier)(q, 0) })?;
    Ok(n)
}
/// Celles arrivées après ce numéro et encore valables, de la plus ancienne à la plus récente, `au_plus` à la fois.
pub fn apres(ou: &Path, numero: i64, au_plus: usize) -> std::result::Result<Vec<Rangee>, String> {
    let la = (crate::maintenant() + 11_644_473_600) * 10_000_000;
    // Les plus récentes d'abord : s'il y en a trop, ce sont les vieilles qui manquent.
    let question = |discrete: &str, jointe: &str| {
        format!(
            "SELECT n.Id, h.PrimaryId, n.Payload, n.Tag, n.\"Group\", n.ArrivalTime, {discrete} FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId {jointe} \
             WHERE n.Type = 'toast' AND n.Id > ?1 AND (ifnull(n.ExpiryTime, 0) <= 0 OR n.ExpiryTime > ?2) ORDER BY n.Id DESC LIMIT ?3"
        )
    };
    let b = Ouverte::ouvrir(ou)?;
    let mut v = vec![];
    let mut lire = |q: &str| {
        b.lire(q, &[numero, la, au_plus as i64], |s, q| unsafe {
            v.push(Rangee { numero: (s.entier)(q, 0), de: texte(octets(s, q, 1)), xml: texte(octets(s, q, 2)), marque: texte(octets(s, q, 3)), groupe: texte(octets(s, q, 4)), quand: en_secondes((s.entier)(q, 5)), discrete: (s.entier)(q, 6) != 0, valeurs: vec![] });
        })
    };
    // La seconde table n'est pas la même dans tous les Windows : sans elle, le reste se lit quand même.
    lire(&question("ifnull(t.SuppressPopup, 0) IN (1, '1', 'TRUE', 'true')", "LEFT JOIN TransientTable t ON t.NotificationId = n.Id")).or_else(|_| lire(&question("0", "")))?;
    for r in v.iter_mut().filter(|r| r.xml.contains('{')) {
        let _ = b.lire("SELECT Key, Value FROM NotificationData WHERE NotificationId = ?1", &[r.numero], |s, q| r.valeurs.push(unsafe { (texte(octets(s, q, 0)), texte(octets(s, q, 1))) }));
    }
    v.reverse();
    Ok(v)
}
/// Celles qui y sont encore : un programme retire les siennes quand on a lu le message.
pub fn vivantes(ou: &Path) -> std::result::Result<Vec<i64>, String> {
    let mut v = vec![];
    Ouverte::ouvrir(ou)?.lire("SELECT Id FROM Notification WHERE Type = 'toast'", &[], |s, q| v.push(unsafe { (s.entier)(q, 0) }))?;
    Ok(v)
}

// ------------------------------------------------------ Les réglages de Windows ------

pub const REGLAGES: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings");

/// Ce que la personne a choisi dans les Paramètres de Windows pour ce programme.
#[derive(Clone, Debug, PartialEq)]
pub struct Regle {
    /// Ses notifications sont permises.
    pub permise: bool,
    /// Elles s'affichent à l'écran ; sinon elles vont seulement dans la liste.
    pub banniere: bool,
    /// Elles restent dans la liste.
    pub liste: bool,
    pub son: bool,
}
pub fn nombre(racine: HKEY, cle: &str, nom: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(racine, &HSTRING::from(cle), nom, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
pub fn mot(racine: HKEY, cle: &str, nom: PCWSTR) -> Option<String> {
    let mut n = 0u32;
    let cle = HSTRING::from(cle);
    unsafe {
        RegGetValueW(racine, &cle, nom, RRF_RT_REG_SZ, None, None, Some(&mut n)).ok().ok()?;
        let mut t = vec![0u16; n as usize / 2 + 1];
        n = t.len() as u32 * 2;
        RegGetValueW(racine, &cle, nom, RRF_RT_REG_SZ, None, Some(t.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        Some(String::from_utf16_lossy(&t).trim_end_matches('\0').to_string())
    }
}
/// Une identité de programme sert de nom de clé : rien d'autre ne doit pouvoir s'y glisser.
fn sous(cle: PCWSTR, de: &str) -> String {
    format!("{}\\{}", unsafe { cle.to_string() }.unwrap_or_default(), de.trim_matches('\\'))
}
pub fn regle(de: &str) -> Regle {
    let cle = sous(REGLAGES, de);
    let oui = |nom| nombre(HKEY_CURRENT_USER, &cle, nom).is_none_or(|v| v != 0);
    // Un son vide : la personne a coupé celui de ce programme.
    let muet = mot(HKEY_CURRENT_USER, &cle, w!("SoundFile")).is_some_and(|s| s.is_empty());
    Regle { permise: oui(w!("Enabled")), banniere: oui(w!("ShowBanner")), liste: oui(w!("ShowInActionCenter")), son: !muet }
}
/// Le nom et l'image qu'un programme a donnés pour ses notifications : (nom, fichier de l'image).
pub fn identite(de: &str) -> (Option<String>, Option<String>) {
    let cle = format!("Software\\Classes\\AppUserModelId\\{}", de.trim_matches('\\'));
    let lire = |nom| [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|r| mot(r, &cle, nom)).filter(|s| !s.is_empty());
    let nom = lire(w!("DisplayName")).and_then(|n| if n.starts_with('@') { indirect(&n) } else { Some(n) });
    (nom, lire(w!("IconUri")))
}
/// Un texte rangé dans un programme de Windows : « @{...} ».
fn indirect(t: &str) -> Option<String> {
    let mut u = [0u16; 512];
    unsafe { windows::Win32::UI::Shell::SHLoadIndirectString(&HSTRING::from(t), &mut u, None) }.ok()?;
    Some(String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0)?])).filter(|s| !s.is_empty())
}
/// Une bulle passée par l'Explorateur : le programme derrière ce nom fabriqué.
pub fn programme_de_bulle(de: &str) -> Option<String> {
    let n = de.strip_prefix("NotifyIconGeneratedAumid_").filter(|n| n.chars().all(|c| c.is_ascii_digit()))?;
    mot(HKEY_CURRENT_USER, &format!("Control Panel\\NotifyIconSettings\\{n}"), w!("ExecutablePath"))
}
/// Les notifications sont permises dans Windows.
pub fn permises() -> bool {
    nombre(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\PushNotifications", w!("ToastEnabled")).is_none_or(|v| v != 0)
}
/// « Autoriser les notifications à émettre des sons ».
pub fn sons_permis() -> bool {
    nombre(HKEY_CURRENT_USER, unsafe { &REGLAGES.to_string() }.as_deref().unwrap_or_default(), w!("NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND")).is_none_or(|v| v != 0)
}

#[cfg(test)]
pub mod essais {
    use super::*;
    /// Une fausse base, de la même forme que celle de Windows. Jamais la vraie.
    pub fn fausse_base(nom: &str, lignes: &[(i64, &str, &str, i64)]) -> PathBuf {
        let ou = std::env::temp_dir().join(format!("opti-barre-{nom}-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&ou);
        let s = sqlite().unwrap();
        let mut b = std::ptr::null_mut();
        let n = CString::new(ou.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(unsafe { (s.ouvrir)(n.as_ptr(), &mut b, 2 | 4, std::ptr::null()) }, 0);
        let o = Ouverte(s, b);
        let faire = |q: &str| o.lire(q, &[], |_, _| {}).unwrap_or_else(|e| panic!("{q} : {e}"));
        faire("CREATE TABLE NotificationHandler (RecordId INTEGER PRIMARY KEY, PrimaryId TEXT)");
        faire("CREATE TABLE Notification (\"Order\" INTEGER, Id INTEGER PRIMARY KEY, HandlerId INTEGER, Type TEXT, Payload BLOB, Tag TEXT, \"Group\" TEXT, ExpiryTime INT64, ArrivalTime INT64)");
        faire("CREATE TABLE NotificationData (NotificationId INTEGER, Key TEXT, Value TEXT)");
        for (id, de, xml, fin) in lignes {
            faire(&format!("INSERT OR IGNORE INTO NotificationHandler SELECT ifnull(max(RecordId), 0) + 1, '{de}' FROM NotificationHandler WHERE NOT EXISTS (SELECT 1 FROM NotificationHandler WHERE PrimaryId = '{de}') HAVING count(*) >= 0 AND NOT EXISTS (SELECT 1 FROM NotificationHandler WHERE PrimaryId = '{de}')"));
            faire(&format!("INSERT INTO Notification SELECT {id}, {id}, RecordId, 'toast', CAST('{xml}' AS BLOB), 'm', 'g', {fin}, 134116447000000000 FROM NotificationHandler WHERE PrimaryId = '{de}'"));
        }
        ou
    }
    #[test]
    fn lecture_d_une_fausse_base() {
        let ou = fausse_base("lecture", &[(3, "A.Un", "<toast/>", 0), (7, "B.Deux", "<toast>é</toast>", i64::MAX), (9, "A.Un", "vieille", 1000), (12, "A.Un", "<toast a=\"1\"/>", 0)]);
        assert_eq!(derniere(&ou), Ok(12));
        let v = apres(&ou, 3, 50).unwrap();
        assert_eq!(v.iter().map(|r| (r.numero, r.de.as_str(), r.xml.as_str())).collect::<Vec<_>>(), [(7, "B.Deux", "<toast>é</toast>"), (12, "A.Un", "<toast a=\"1\"/>")]);
        assert_eq!((v[0].marque.as_str(), v[0].groupe.as_str(), v[0].quand), ("m", "g", 1_767_171_100));
        assert_eq!(apres(&ou, 0, 1).unwrap()[0].numero, 12, "trop nombreuses : les plus récentes");
        assert_eq!(vivantes(&ou).unwrap().len(), 4);
        assert!(!v[0].discrete, "sans la table des bannières retenues, on lit quand même");
        // En lecture seule : une écriture est refusée.
        assert!(Ouverte::ouvrir(&ou).unwrap().lire("DELETE FROM Notification", &[], |_, _| {}).is_err());
        let _ = std::fs::remove_file(&ou);
        assert!(derniere(&ou).is_err());
    }
    #[test]
    fn base_d_une_autre_forme() {
        let ou = std::env::temp_dir().join(format!("opti-barre-forme-{}.db", std::process::id()));
        std::fs::write(&ou, b"pas une base du tout, mais un fichier assez long pour en avoir l'air").unwrap();
        assert!(apres(&ou, 0, 5).is_err());
        let _ = std::fs::remove_file(&ou);
        assert_eq!(texte(vec![0xff, 0xfe, 65, 0]).trim_start_matches('\u{feff}'), "A");
        assert_eq!(texte(vec![60, 0, 97, 0]), "<a");
    }
}
