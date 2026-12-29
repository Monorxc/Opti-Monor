//! Obtenir Soloist, le moteur officiel de Spotify. Il n'est jamais livré avec nous (Spotify l'interdit) : il vient de son adresse officielle, sur un clic de la personne, et n'est lancé que si Spotify l'a signé.
use crate::langue::{t, tf};
use crate::web;
use std::fs::File;
use std::io::Read;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle, process::CommandExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Security::WinTrust::*;

const ARCHIVE: &str = "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip";
pub const PAGE: &str = "https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates";
pub const PAGE_CLE: &str = "https://developer.spotify.com/dashboard/soloist";
pub const PROGRAMME: &str = "soloist.exe";
/// Le nom de l'entreprise, écrit par l'autorité qui a vérifié son identité.
const SPOTIFY: [&str; 2] = ["Spotify AB", "Spotify USA Inc."];
const MICROSOFT: [&str; 1] = ["Microsoft Corporation"];
/// Bien plus que ce qu'il pèse : au-delà, ce n'est pas lui.
const MAX: usize = 400 << 20;
pub const SANS_FENETRE: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub nom: String,
    /// En secondes depuis 1970 ; 0 : il ne l'a pas dit.
    pub faite: u64,
}
fn maintenant() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
impl Version {
    /// Chaque version s'arrête 90 jours après avoir été faite. Zéro ou moins : c'est passé.
    pub fn jours(&self) -> Option<i64> {
        self.jours_a(maintenant())
    }
    fn jours_a(&self, a: u64) -> Option<i64> {
        (self.faite > 0).then(|| (self.faite as i64 + 90 * 86_400 - a as i64).div_euclid(86_400))
    }
    /// « soloist 2.1.0 build 1789000000 (...) » : la date est le seul nombre de cette taille.
    pub fn lire(texte: &str) -> Option<Version> {
        let v: Vec<&str> = texte.split_whitespace().collect();
        let nom = v.iter().map(|m| m.trim_start_matches('v')).find(|m| m.contains('.') && m.starts_with(|c: char| c.is_ascii_digit()) && m.len() < 24)?;
        let faite = v.iter().filter_map(|m| m.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok()).find(|n| (1_600_000_000..5_000_000_000u64).contains(n)).unwrap_or(0);
        Some(Version { nom: nom.into(), faite })
    }
    pub fn gardee(programme: &Path) -> Option<Version> {
        Version::lire(&std::fs::read_to_string(programme.join("version.txt")).ok()?)
    }
}

/// Le fichier, ouvert pour que personne ne le change entre le contrôle et le lancement.
pub fn tenir(f: &Path) -> std::io::Result<File> {
    std::fs::OpenOptions::new().read(true).share_mode(1).open(f)
}
/// Vrai si Windows confirme la signature et si elle est au nom d'une de ces entreprises. `en_ligne` : Windows peut aller chercher un certificat qui lui manque.
fn signe(f: &File, chemin: &Path, maisons: &[&str], en_ligne: bool) -> bool {
    let c = HSTRING::from(chemin.as_os_str());
    let mut fi = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(c.as_ptr()), hFile: HANDLE(f.as_raw_handle()), ..Default::default() };
    let mut d = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut fi },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: if en_ligne { WINTRUST_DATA_PROVIDER_FLAGS(0) } else { WTD_CACHE_ONLY_URL_RETRIEVAL },
        ..Default::default()
    };
    let mut g = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let personne = HWND(-1isize as _);
    unsafe {
        let bon = WinVerifyTrust(personne, &mut g, &mut d as *mut _ as _) == 0;
        let nom = bon.then(|| {
            let p = WTHelperProvDataFromStateData(d.hWVTStateData);
            let s = if p.is_null() { return String::new() } else { WTHelperGetProvSignerFromChain(p, 0, false, 0) };
            let c = if s.is_null() { return String::new() } else { WTHelperGetProvCertFromChain(s, 0) };
            if c.is_null() {
                return String::new();
            }
            let mut o = [0u16; 200];
            let n = CertGetNameStringW((*c).pCert, CERT_NAME_ATTR_TYPE, 0, Some(s!("2.5.4.10").0 as _), Some(&mut o));
            String::from_utf16_lossy(&o[..(n as usize).saturating_sub(1)])
        });
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(personne, &mut g, &mut d as *mut _ as _);
        nom.is_some_and(|n| maisons.contains(&n.as_str()))
    }
}
pub fn de_spotify(f: &File, chemin: &Path, en_ligne: bool) -> bool {
    signe(f, chemin, &SPOTIFY, en_ligne)
}

/// Range le contenu de l'archive dans `d`. Rien ne sort de ce dossier, et un contenu abîmé est refusé.
pub fn deballer(o: &[u8], d: &Path) -> Option<()> {
    let n2 = |i: usize| Some(u16::from_le_bytes(o.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize);
    let n4 = |i: usize| Some(u32::from_le_bytes(o.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize);
    let fin = (o.len().saturating_sub(65_557)..=o.len().checked_sub(22)?).rev().find(|i| o[*i..].starts_with(b"PK\x05\x06"))?;
    let (nombre, mut i) = (n2(fin + 10)?, n4(fin + 16)?);
    let (mut v, mut total) = (vec![], 0usize);
    if nombre > 300 {
        return None;
    }
    for _ in 0..nombre {
        if !o.get(i..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (sorte, crc, court, long, ln, droits, ou) = (n2(i + 10)?, n4(i + 16)?, n4(i + 20)?, n4(i + 24)?, n2(i + 28)?, n4(i + 38)?, n4(i + 42)?);
        let nom = std::str::from_utf8(o.get(i + 46..i + 46 + ln)?).ok()?.to_string();
        i += 46 + ln + n2(i + 30)? + n2(i + 32)?;
        if nom.ends_with('/') {
            continue;
        }
        total = total.checked_add(long)?;
        let sain = !nom.contains(['\\', ':']) && Path::new(&nom).components().all(|c| matches!(c, Component::Normal(_)));
        // Ni un chemin qui s'échappe, ni un raccourci, ni un géant.
        if !sain || droits >> 28 == 0xA || total > MAX || !o.get(ou..)?.starts_with(b"PK\x03\x04") {
            return None;
        }
        let de = ou + 30 + n2(ou + 26)? + n2(ou + 28)?;
        v.push((nom, sorte, crc, o.get(de..de.checked_add(court)?)?, long));
    }
    // Il peut être dans un sous-dossier de l'archive : on garde ce qui est à côté de lui.
    let lui = v.iter().map(|x| x.0.as_str()).find(|n| n.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(PROGRAMME)))?;
    let racine = lui[..lui.len() - PROGRAMME.len()].to_string();
    for (nom, sorte, crc, contenu, long) in v {
        let Some(nom) = nom.strip_prefix(&racine) else { continue };
        let clair = match sorte {
            0 => contenu.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(contenu, long).ok()?,
            _ => return None,
        };
        if clair.len() != long || crc32fast::hash(&clair) as usize != crc {
            return None;
        }
        let f = d.join(nom);
        std::fs::create_dir_all(f.parent()?).ok()?;
        std::fs::write(f, clair).ok()?;
    }
    Some(())
}
fn programmes(d: &Path, v: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()) {
        if f.is_dir() {
            programmes(&f, v);
        } else if f.extension().is_some_and(|e| ["exe", "dll", "sys", "com", "scr"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
            v.push(f);
        }
    }
}
/// Attend la fin de ce programme, jusqu'à `max`. Après, il est arrêté.
pub fn attendre(e: &mut Child, max: Duration) -> Option<i32> {
    let fin = Instant::now() + max;
    loop {
        match e.try_wait() {
            Ok(Some(s)) => return s.code(),
            Ok(None) if Instant::now() < fin => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                let _ = e.kill();
                let _ = e.wait();
                return None;
            }
        }
    }
}
pub enum Source {
    Spotify,
    /// Déjà téléchargé par la personne, sur la page officielle.
    Fichier(PathBuf),
}
/// Ce qui n'a pas marché, et si c'est la signature.
pub type Rate = (bool, String);

/// Prend Soloist, le contrôle, et le range dans `d`. `controle` : faux seulement pour les essais, avec un faux Soloist.
pub fn installer(source: Source, d: &Path, controle: bool, arret: &AtomicBool, progres: &dyn Fn(u32, u32)) -> std::result::Result<Version, Rate> {
    let non = |s: &str| (false, s.to_string());
    let abime = || non(t("Ce fichier n'est pas Soloist, ou il est abîmé."));
    let _ = std::fs::remove_dir_all(d);
    let o = match &source {
        Source::Spotify => {
            let mut o: Vec<u8> = vec![];
            let mut dit = u32::MAX;
            web::descendre(ARCHIVE, 30, &mut |m, total| {
                o.extend_from_slice(m);
                let mo = (o.len() >> 20) as u32;
                if std::mem::replace(&mut dit, mo) != mo {
                    progres(mo, (total >> 20) as u32);
                }
                !arret.load(Relaxed) && o.len() <= MAX
            }).map_err(|e| (false, if arret.load(Relaxed) { String::new() } else { e.1 }))?;
            o
        }
        Source::Fichier(f) => {
            let mut o = vec![];
            File::open(f).and_then(|f| f.take(MAX as u64).read_to_end(&mut o)).map_err(|e| (false, e.to_string()))?;
            o
        }
    };
    let ecrit = |e: std::io::Error| (false, tf("Soloist n'a pas pu être rangé sur ce PC : %1", &[&e]));
    std::fs::create_dir_all(d).map_err(ecrit)?;
    if o.starts_with(b"MZ") {
        std::fs::write(d.join(PROGRAMME), &o).map_err(ecrit)?;
    } else {
        deballer(&o, d).ok_or_else(abime)?;
    }
    drop(o);
    let lui = d.join(PROGRAMME);
    let mut v = vec![];
    programmes(d, &mut v);
    if !lui.is_file() {
        return Err(abime());
    }
    for f in v.iter().filter(|_| controle) {
        let tenu = tenir(f).map_err(ecrit)?;
        // Une bibliothèque de Microsoft peut l'accompagner. Lui doit venir de Spotify.
        if !de_spotify(&tenu, f, true) && (*f == lui || !signe(&tenu, f, &MICROSOFT, true)) {
            return Err((true, t("Ce programme n'est pas signé par Spotify : il n'a pas été lancé.").into()));
        }
    }
    let _tenu = tenir(&lui).map_err(ecrit)?;
    let mut e = Command::new(&lui).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(SANS_FENETRE).spawn().map_err(ecrit)?;
    let mut sortie = e.stdout.take();
    let code = attendre(&mut e, Duration::from_secs(10));
    let mut texte = String::new();
    if let Some(s) = &mut sortie {
        let _ = s.take(4096).read_to_string(&mut texte);
    }
    let version = Version::lire(&texte).ok_or_else(|| non(t("Soloist n'a pas pu démarrer sur ce PC.")))?;
    if code == Some(10) || version.jours().is_some_and(|j| j <= 0) {
        return Err(non(t("Cette version de Soloist a déjà expiré. Spotify n'en a pas encore publié de plus récente : réessaie plus tard.")));
    }
    std::fs::write(d.join("version.txt"), format!("{} {}", version.nom, version.faite)).map_err(ecrit)?;
    Ok(version)
}

#[cfg(test)]
pub mod essais {
    use super::*;
    /// Une archive toute simple : chaque fichier, et s'il est comprimé.
    pub fn archive(v: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut o, mut fin) = (vec![], vec![]);
        for (nom, clair, serre) in v {
            let c = if *serre { miniz_oxide::deflate::compress_to_vec(clair, 6) } else { clair.to_vec() };
            let ou = o.len() as u32;
            let mut commun = vec![20, 0, 0, 0, if *serre { 8 } else { 0 }, 0, 0, 0, 0, 0];
            commun.extend(crc32fast::hash(clair).to_le_bytes());
            commun.extend((c.len() as u32).to_le_bytes());
            commun.extend((clair.len() as u32).to_le_bytes());
            commun.extend((nom.len() as u16).to_le_bytes());
            commun.extend([0, 0]);
            o.extend(b"PK\x03\x04");
            o.extend(&commun);
            o.extend(nom.as_bytes());
            o.extend(c);
            fin.extend(b"PK\x01\x02\x14\x00");
            fin.extend(&commun);
            fin.extend([0u8; 10]);
            fin.extend(ou.to_le_bytes());
            fin.extend(nom.as_bytes());
        }
        let ou = o.len() as u32;
        let n = (v.len() as u16).to_le_bytes();
        let long = (fin.len() as u32).to_le_bytes();
        o.extend(fin);
        o.extend(b"PK\x05\x06\0\0\0\0");
        o.extend([n, n].concat());
        o.extend(long);
        o.extend(ou.to_le_bytes());
        o.extend([0, 0]);
        o
    }
    fn dossier(n: &str) -> PathBuf {
        std::env::temp_dir().join(format!("opti-musique-{n}-{}", std::process::id()))
    }
    #[test]
    fn deballer_une_archive() {
        let d = dossier("archive");
        let gros = b"abcd".repeat(5000);
        let bon = archive(&[("soloist_release/soloist.exe", &gros, true), ("soloist_release/CHANGELOG.md", b"v", false), ("ailleurs/x.txt", b"x", false)]);
        deballer(&bon, &d).unwrap();
        assert_eq!(std::fs::read(d.join(PROGRAMME)).unwrap(), gros);
        assert!(d.join("CHANGELOG.md").is_file() && !d.join("ailleurs").exists());
        std::fs::remove_dir_all(&d).unwrap();
        for nom in ["../soloist.exe", "/soloist.exe", "C:/soloist.exe", "a\\soloist.exe", "x/../../soloist.exe"] {
            assert!(deballer(&archive(&[(nom, b"MZ", false)]), &d).is_none(), "{nom}");
            assert!(deballer(&archive(&[("soloist.exe", b"MZ", false), (nom, b"MZ", false)]), &d).is_none(), "{nom}");
        }
        let mut faux = bon.clone();
        faux[60] ^= 1;
        assert!(deballer(&faux, &d).is_none(), "abîmée");
        // Coupée ou changée n'importe où : refusée, jamais une panne.
        for i in 0..bon.len() {
            let _ = deballer(&bon[..i], &d);
        }
        for i in bon.len() - 250..bon.len() {
            let mut b = bon.clone();
            b[i] = b[i].wrapping_add(0x7f);
            let _ = deballer(&b, &d);
        }
        assert!(deballer(b"<html>", &d).is_none() && deballer(&archive(&[("autre.exe", b"MZ", false)]), &d).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn la_version_et_sa_fin() {
        let v = Version::lire("soloist 2.1.0 build 1789000000 (2026-09-09) abcdef12 windows x86_64").unwrap();
        assert_eq!(v, Version { nom: "2.1.0".into(), faite: 1_789_000_000 });
        assert_eq!((v.jours_a(1_789_000_000), v.jours_a(1_789_000_000 + 89 * 86_400 + 5), v.jours_a(1_789_000_000 + 90 * 86_400 + 5)), (Some(90), Some(0), Some(-1)));
        assert_eq!(Version::lire("Soloist v3.0").unwrap(), Version { nom: "3.0".into(), faite: 0 });
        assert_eq!(Version::lire("Soloist v3.0").unwrap().jours(), None);
        assert!(Version::lire("rien").is_none());
    }
    /// Le contrôle de Windows : un vrai programme signé, le même changé d'un octet, et une autre entreprise.
    #[test]
    fn la_signature() {
        let w = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("explorer.exe");
        let d = dossier("signature");
        std::fs::create_dir_all(&d).unwrap();
        assert!(signe(&tenir(&w).unwrap(), &w, &MICROSOFT, false), "signé par Microsoft");
        assert!(!de_spotify(&tenir(&w).unwrap(), &w, false), "mais pas par Spotify");
        let mut o = std::fs::read(&w).unwrap();
        let n = o.len() / 2;
        o[n] ^= 1;
        let f = d.join("change.exe");
        std::fs::write(&f, o).unwrap();
        assert!(!signe(&tenir(&f).unwrap(), &f, &MICROSOFT, false), "changé depuis");
        let nous = std::env::current_exe().unwrap();
        assert!(!de_spotify(&tenir(&nous).unwrap(), &nous, false), "sans signature");
        // Tenu : personne ne peut le remplacer pendant ce temps.
        let tenu = tenir(&f).unwrap();
        assert!(std::fs::write(&f, b"autre").is_err() && std::fs::remove_file(&f).is_err());
        drop(tenu);
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Un programme sans la signature de Spotify n'est jamais lancé, même pour lui demander sa version.
    #[test]
    fn refuse_sans_signature() {
        let (d, z) = (dossier("refus"), dossier("refus-zip"));
        std::fs::write(&z, archive(&[(PROGRAMME, &std::fs::read(std::env::current_exe().unwrap()).unwrap()[..200_000], true)])).unwrap();
        let r = installer(Source::Fichier(z.clone()), &d, true, &AtomicBool::new(false), &|_, _| {});
        assert!(matches!(r, Err((true, _))), "{r:?}");
        std::fs::remove_file(&z).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
}
