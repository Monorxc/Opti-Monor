//! Les petits outils communs : fichiers, dates, textes pour Windows.
use serde_json::Value;
use std::cmp::Ordering;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::NetworkManagement::IpHelper::{GetTcpTable, MIB_TCPTABLE, MIB_TCP_STATE_LISTEN};

/// En millisecondes depuis 1970.
pub fn maintenant() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
/// Le dossier de ce programme : Application\Lanceur.
pub fn ici() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default()
}
fn variable(nom: &str) -> PathBuf {
    std::env::var_os(nom).map(PathBuf::from).unwrap_or_default()
}
pub fn donnees_itinerantes() -> PathBuf {
    variable("APPDATA")
}
pub fn donnees_locales() -> PathBuf {
    variable("LOCALAPPDATA")
}

/// Un texte prêt pour Windows. À garder en vie le temps de l'appel.
pub fn large(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn p(s: &[u16]) -> PCWSTR {
    PCWSTR(s.as_ptr())
}
/// Un texte rendu par Windows, jusqu'à son zéro.
pub fn etroit(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}
/// Une suite de textes séparés par des zéros.
pub fn plusieurs(b: &[u16]) -> Vec<String> {
    b.split(|c| *c == 0).filter(|m| !m.is_empty()).map(String::from_utf16_lossy).collect()
}
/// L'ordre alphabétique d'ici : « é » à côté de « e ».
pub fn comparer(a: &str, b: &str) -> Ordering {
    use windows::Win32::Globalization::{CompareStringEx, COMPARE_STRING_FLAGS, CSTR_GREATER_THAN, CSTR_LESS_THAN};
    let (x, y): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    let r = unsafe { CompareStringEx(PCWSTR::null(), COMPARE_STRING_FLAGS(0), &x, &y, None, None, None) };
    if r == CSTR_LESS_THAN { Ordering::Less } else if r == CSTR_GREATER_THAN { Ordering::Greater } else { Ordering::Equal }
}

// ------------------------------------------------------------------------ Fichiers ------

/// Un fichier de texte, même pendant qu'un autre programme l'écrit. `fin` : seulement ses derniers octets, 0 pour tout.
pub fn lire_texte(f: &Path, fin: u64) -> Option<String> {
    let mut x = std::fs::File::open(f).ok()?;
    if fin > 0 && x.metadata().is_ok_and(|m| m.len() > fin) {
        x.seek(SeekFrom::End(-(fin as i64))).ok()?;
    }
    let mut o = vec![];
    x.read_to_end(&mut o).ok()?;
    Some(String::from_utf8_lossy(&o).trim_start_matches('\u{feff}').to_string())
}
pub fn lire_json(f: &Path) -> Option<Value> {
    serde_json::from_str(&lire_texte(f, 0)?).ok()
}
/// Ajoute une ligne à un petit journal. Trop gros, il repart de rien.
pub fn noter(f: &Path, texte: &str) {
    use std::io::Write;
    if std::fs::metadata(f).is_ok_and(|m| m.len() > 200_000) {
        let _ = std::fs::remove_file(f);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = writeln!(f, "{} {texte}", maintenant());
    }
}
/// Écrit à côté, puis prend la place de l'ancien : personne ne lit un fichier à moitié écrit.
pub fn poser(f: &Path, contenu: &[u8]) -> std::io::Result<()> {
    let mut neuf = f.as_os_str().to_owned();
    neuf.push(format!(".{}", std::process::id()));
    let neuf = PathBuf::from(neuf);
    let r = std::fs::write(&neuf, contenu).and_then(|_| std::fs::rename(&neuf, f));
    if r.is_err() {
        let _ = std::fs::remove_file(&neuf);
    }
    r
}

// ---------------------------------------------------------------------------- JSON ------

pub fn mot(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        x => x.to_string(),
    }
}
pub fn nombre(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).unwrap_or(0.0)
}
pub fn vrai(v: &Value) -> bool {
    *v == Value::Bool(true) || v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("true"))
}

// --------------------------------------------------------------------------- Dates ------

/// « 2026-12-27T09:12:03.123Z », avec ou sans fuseau, en millisecondes depuis 1970. Sans fuseau : heure universelle.
pub fn date(s: &str) -> Option<i64> {
    let s = s.trim();
    let (jour, reste) = s.split_once(['T', ' ']).unwrap_or((s, "00:00:00"));
    let mut d = jour.splitn(3, '-').map(|x| x.parse::<i64>().ok());
    let (a, m, j) = (d.next()??, d.next()??, d.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&j) {
        return None;
    }
    let fuseau = reste.find(['Z', '+', '-']);
    let heure = &reste[..fuseau.unwrap_or(reste.len())];
    let mut h = heure.split(':');
    let (hh, mm) = (h.next()?.parse::<i64>().ok()?, h.next()?.parse::<i64>().ok()?);
    let ss = h.next().map_or(Some(0.0), |x| x.parse::<f64>().ok())?;
    // Jours depuis 1970, à la façon de Howard Hinnant.
    let y = if m <= 2 { a - 1 } else { a };
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + j - 1;
    let yoe = y - y.div_euclid(400) * 400;
    let jours = y.div_euclid(400) * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    let mut ms = (jours * 86400 + hh * 3600 + mm * 60) * 1000 + (ss * 1000.0) as i64;
    if let Some(f) = fuseau.map(|i| &reste[i..]).filter(|f| *f != "Z") {
        let mut x = f[1..].split(':').map(|x| x.parse::<i64>().unwrap_or(0));
        let ecart = (x.next().unwrap_or(0) * 60 + x.next().unwrap_or(0)) * 60_000;
        ms += if f.starts_with('+') { -ecart } else { ecart };
    }
    Some(ms)
}

// -------------------------------------------------------------------------- Réseau ------

/// Un programme de ce PC attend-il des appels sur ce numéro ?
pub fn ecoute(port: u16) -> bool {
    unsafe {
        let mut n = 0;
        GetTcpTable(None, &mut n, false);
        let mut b = vec![0u32; n as usize / 4 + 64];
        n = b.len() as u32 * 4;
        if GetTcpTable(Some(b.as_mut_ptr() as *mut MIB_TCPTABLE), &mut n, false) != 0 {
            return false;
        }
        let t = &*(b.as_ptr() as *const MIB_TCPTABLE);
        std::slice::from_raw_parts(t.table.as_ptr(), t.dwNumEntries as usize).iter().any(|l| l.Anonymous.dwState == MIB_TCP_STATE_LISTEN.0 as u32 && u16::from_be(l.dwLocalPort as u16) == port)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn dates() {
        assert_eq!(date("1970-01-02T00:00:01.5Z"), Some(86_401_500));
        assert_eq!(date("2026-12-28T14:33:00+01:00"), date("2026-12-28T13:33:00Z"));
        assert_eq!(date("2026-12-28 13:33:00"), date("2026-12-28T13:33:00Z"));
        assert_eq!([date("hier"), date(""), date("2026-13-01")], [None; 3]);
    }
    #[test]
    fn ordre() {
        let mut v = ["Zoo", "école", "Eau", "Été"];
        v.sort_by(|a, b| comparer(a, b));
        assert_eq!(v, ["Eau", "école", "Été", "Zoo"]);
    }
    #[test]
    fn ecoute_ici() {
        let s = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = s.local_addr().unwrap().port();
        assert!(ecoute(port));
        drop(s);
        assert!(!ecoute(port));
    }
}
