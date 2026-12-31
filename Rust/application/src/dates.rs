//! Les dates telles qu'on les lit sur l'horloge du PC, écrites comme la 1.11.3 (« aujourd'hui à 14:03 », « 27/12/2026 »).
//! Une date est un nombre de secondes depuis 1970, à l'heure d'ici : c'est ainsi que la 1.11.3 les compare et les enregistre.
use crate::donnees::secondes;
use crate::langue::t;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

pub const JOUR: i64 = 86400;

/// Jours depuis 1970, à la façon de Howard Hinnant.
fn jours(a: i64, m: i64, j: i64) -> i64 {
    let y = if m <= 2 { a - 1 } else { a };
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + j - 1;
    y.div_euclid(400) * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
/// Année, mois, jour.
fn civil(date: i64) -> (i64, i64, i64) {
    let z = date.div_euclid(JOUR) + 719468;
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + z.div_euclid(146097) * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
fn de_systeme(d: &SYSTEMTIME) -> i64 {
    jours(d.wYear as i64, d.wMonth as i64, d.wDay as i64) * JOUR + d.wHour as i64 * 3600 + d.wMinute as i64 * 60 + d.wSecond as i64
}
pub fn ici() -> i64 {
    de_systeme(&unsafe { GetLocalTime() })
}
/// Minuit, ce matin.
pub fn ce_matin() -> i64 {
    ici().div_euclid(JOUR) * JOUR
}
/// Une date de Windows (heure universelle), à l'heure d'ici : l'heure d'été est celle de ce jour-là.
pub fn de_windows(f: u64) -> Option<i64> {
    let f = FILETIME { dwLowDateTime: f as u32, dwHighDateTime: (f >> 32) as u32 };
    let (mut u, mut l) = Default::default();
    unsafe {
        FileTimeToSystemTime(&f, &mut u).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &u, &mut l).ok()?;
    }
    (l.wYear <= 9999).then(|| de_systeme(&l))
}
/// La date d'un fichier, à l'heure d'ici.
pub fn de_fichier(d: std::time::SystemTime) -> i64 {
    let s = d.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    de_windows((s + 11_644_473_600) * 10_000_000).unwrap_or(0)
}
/// « 2026-12-27T14:03:05 », comme `ToString('s')`.
pub fn iso(date: i64) -> String {
    format(date, "yyyy-MM-ddTHH:mm:ss")
}
/// L'inverse. Avec un fuseau, la date est ramenée à l'heure d'ici.
pub fn lire(s: &str) -> Option<i64> {
    let s = s.trim();
    let (_, heure) = s.split_once('T')?;
    if heure.contains(['Z', '+', '-']) {
        return de_windows((secondes(s)?.max(0) as u64 + 11_644_473_600) * 10_000_000);
    }
    secondes(&format!("{s}Z"))
}
/// Écrit une date avec un modèle de .NET : yyyy, MM, dd, HH, mm, ss ; ce qui est entre apostrophes reste tel quel.
pub fn format(date: i64, modele: &str) -> String {
    let (a, m, j) = civil(date);
    let s = date.rem_euclid(JOUR);
    let mut r = String::new();
    let mut reste = modele;
    'suite: while !reste.is_empty() {
        for (nom, v) in [("yyyy", a), ("MM", m), ("dd", j), ("HH", s / 3600), ("mm", s / 60 % 60), ("ss", s % 60)] {
            if let Some(x) = reste.strip_prefix(nom) {
                r += &format!("{v:0n$}", n = nom.len());
                reste = x;
                continue 'suite;
            }
        }
        if let Some((mot, x)) = reste.strip_prefix('\'').and_then(|x| x.split_once('\'')) {
            r += mot;
            reste = x;
            continue;
        }
        let c = reste.chars().next().unwrap_or_default();
        r.push(c);
        reste = &reste[c.len_utf8()..];
    }
    r
}
/// « 27/12/2026 », ou « 2026-12-27 » en anglais.
pub fn jour(date: i64) -> String {
    format(date, &t("dd/MM/yyyy"))
}
/// Un texte de la 1.11.3 avec une date dedans : « depuis le {0:dd/MM/yyyy} ».
pub fn dans(modele: &str, date: i64) -> String {
    let (mut r, texte) = (String::new(), t(modele));
    let mut reste = texte.as_str();
    while let Some((avant, x)) = reste.split_once("{0:") {
        let (quoi, apres) = x.split_once('}').unwrap_or((x, ""));
        r += avant;
        r += &format(date, quoi);
        reste = apres;
    }
    r + reste
}
/// « aujourd'hui à 14:03 », « hier à 09:00 », « le 24/12 à 21:05 ».
pub fn moment(date: i64) -> String {
    let matin = ce_matin();
    let j = (matin - date.div_euclid(JOUR) * JOUR) / JOUR;
    let quand = match j {
        0 => t("aujourd'hui"),
        1 => t("hier"),
        _ => t("le {0}").replace("{0}", &format(date, &t(if civil(date).0 == civil(matin).0 { "dd/MM" } else { "dd/MM/yyyy" }))),
    };
    quand + &format(date, &t(" à HH:mm"))
}
#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn dates() {
        crate::langue::forcer(None);
        let d = lire("2024-02-29T21:05:09").unwrap();
        assert_eq!(iso(d), "2024-02-29T21:05:09");
        assert_eq!(moment(d), "le 29/02/2024 à 21:05");
        assert_eq!(dans("Dernier point : le {0:dd/MM/yyyy à HH:mm}.", d), "Dernier point : le 29/02/2024 à 21:05.");
        for j in (-200_000..200_000).step_by(37) {
            let (a, m, x) = civil(j * JOUR);
            assert_eq!(jours(a, m, x), j);
        }
        let n = ici();
        assert!(moment(n).starts_with("aujourd'hui à ") && moment(n - JOUR).starts_with("hier à "));
        // 2026-07-01T12:00:00Z, quelle que soit l'heure d'été d'aujourd'hui.
        let ete = lire("2026-07-01T12:00:00Z").unwrap() - lire("2026-07-01T12:00:00").unwrap();
        assert_eq!(ete % 900, 0);
        assert!(de_windows(u64::MAX).is_none());
    }
}
