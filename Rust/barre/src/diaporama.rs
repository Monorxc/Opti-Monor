//! Le diaporama du fond d'écran, tel qu'il est choisi dans les Paramètres de Windows. L'Explorateur le faisait avancer : sans lui, il
//! restait sur son image. Un seul réveil, à l'heure prévue. Rien n'est écrit dans les réglages : au retour de l'Explorateur, le sien reprend.
//!
//! La forme de `slideshow.ini` a été comprise grâce à WinRust (MIT ou Apache-2.0) ; aucun code n'en vient.
use crate::{lieux, noter};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{SHGetPathFromIDListW, StrCmpLogicalW};
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    static MINUTERIE: Cell<usize> = const { Cell::new(0) };
    /// Mélangées : celles qui restent à montrer avant d'en revoir une.
    static RESTE: RefCell<Vec<PathBuf>> = const { RefCell::new(vec![]) };
}
fn nombre(cle: PCWSTR, nom: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, cle, nom, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
const REGLAGES: PCWSTR = w!("Control Panel\\Personalization\\Desktop Slideshow");
const FONDS: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Wallpapers");
/// Image, couleur, diaporama, Windows à la une.
fn choisi() -> bool {
    match nombre(FONDS, w!("BackgroundType")) {
        Some(n) => n == 2,
        // Choisi par un programme et non dans les Paramètres : Windows montre alors sa copie, et garde la liste des images.
        None => {
            let ici = crate::fond::commune();
            let la_notre = || std::fs::read_to_string(temoin()).is_ok_and(|t| t == ici);
            (ici.to_lowercase().ends_with("\\transcodedwallpaper") || la_notre()) && !source().is_empty()
        }
    }
}
fn themes() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Microsoft\\Windows\\Themes"))
}
/// Quand la dernière image est arrivée, la sienne ou la nôtre.
fn temoin() -> PathBuf {
    lieux::donnees().join("diaporama.tsv")
}
/// Appelé à la prise de la place, à son retour, et quand les réglages changent.
pub fn tenir(oui: bool) {
    let n = MINUTERIE.replace(0);
    if n != 0 {
        let _ = unsafe { KillTimer(None, n) };
    }
    if !oui {
        RESTE.take();
    } else if choisi() {
        prevoir();
    }
}
fn intervalle() -> Duration {
    Duration::from_millis(nombre(REGLAGES, w!("Interval")).unwrap_or(1_800_000).max(10_000) as u64)
}
fn prevoir() {
    let quand = |p: PathBuf| p.metadata().and_then(|m| m.modified()).ok();
    let derniere = [themes().map(|t| t.join("TranscodedWallpaper")), Some(temoin())].into_iter().flatten().filter_map(quand).max();
    // En retard : pas tout de suite, la barre vient de s'ouvrir.
    let reste = derniere.and_then(|d| SystemTime::now().duration_since(d).ok()).map_or(intervalle(), |d| intervalle().saturating_sub(d)).max(Duration::from_secs(20));
    armer(reste);
}
fn armer(dans: Duration) {
    let n = MINUTERIE.replace(unsafe { SetTimer(None, 0, dans.as_millis().min(i32::MAX as u128) as u32, Some(avancer)) });
    if n != 0 {
        let _ = unsafe { KillTimer(None, n) };
    }
}
extern "system" fn avancer(_: HWND, _: u32, _: usize, _: u32) {
    if !choisi() {
        return tenir(false);
    }
    let mut s = SYSTEM_POWER_STATUS::default();
    let batterie = unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0;
    // Pas pendant un jeu ; sur batterie, Windows l'arrête aussi.
    if batterie || crate::batterie::un_jeu_devant() {
        return armer(Duration::from_secs(300));
    }
    let images = source();
    let actuelle = PathBuf::from(crate::fond::commune());
    if let Some(p) = RESTE.with(|r| suivante(&images, &actuelle, nombre(REGLAGES, w!("Shuffle")) == Some(1), &mut r.borrow_mut(), au_hasard)) {
        let c = HSTRING::from(p.as_os_str());
        // Sans l'écrire dans les réglages : seulement jusqu'au retour de l'Explorateur.
        if let Err(e) = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(c.as_ptr() as _), SPIF_SENDCHANGE) } {
            noter(&format!("diaporama : {} refusée ({e})", p.display()));
        }
        let _ = std::fs::write(temoin(), p.to_string_lossy().as_bytes());
    }
    armer(intervalle());
}
fn au_hasard(n: usize) -> usize {
    let g = GUID::new().map_or(0, |g| g.to_u128());
    (g % n.max(1) as u128) as usize
}
fn suivante(images: &[PathBuf], actuelle: &Path, melange: bool, reste: &mut Vec<PathBuf>, hasard: impl Fn(usize) -> usize) -> Option<PathBuf> {
    let meme = |p: &Path| p.to_string_lossy().eq_ignore_ascii_case(&actuelle.to_string_lossy());
    if !melange {
        let n = images.iter().position(|p| meme(p)).map_or(0, |n| n + 1);
        return images.get(n % images.len().max(1)).filter(|p| !meme(p)).cloned();
    }
    reste.retain(|p| images.contains(p) && !meme(p));
    if reste.is_empty() {
        *reste = images.iter().filter(|p| !meme(p)).cloned().collect();
    }
    (!reste.is_empty()).then(|| reste.swap_remove(hasard(reste.len()) % reste.len()))
}
/// Les images choisies : un dossier entier, ou quelques-unes de ce dossier.
fn source() -> Vec<PathBuf> {
    let Some(t) = themes().and_then(|t| std::fs::read(t.join("slideshow.ini")).ok()) else { return vec![] };
    // Écrit en un ou deux octets par lettre selon les Windows.
    let t: String = if t.starts_with(&[0xff, 0xfe]) { String::from_utf16_lossy(&t[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(&t).into() };
    let listes = listes(&t);
    let Some(dossier) = listes.first().and_then(|l| chemin(l)) else { return vec![] };
    let seules: Vec<PathBuf> = listes[1..].iter().filter_map(|l| chemin(&[&listes[0][..listes[0].len() - 2], l].concat())).filter(|p| est_une_image(p)).collect();
    if !seules.is_empty() {
        return seules;
    }
    use std::os::windows::fs::MetadataExt;
    let montree = |e: &std::fs::DirEntry| e.metadata().is_ok_and(|m| m.is_file() && m.file_attributes() & 2 == 0);
    let mut v: Vec<PathBuf> = std::fs::read_dir(dossier).into_iter().flatten().flatten().filter(montree).map(|e| e.path()).filter(|p| est_une_image(p)).collect();
    v.sort_by(|a, b| unsafe { StrCmpLogicalW(&HSTRING::from(a.as_os_str()), &HSTRING::from(b.as_os_str())) }.cmp(&0));
    v
}
fn est_une_image(p: &Path) -> bool {
    p.extension().is_some_and(|e| ["jpg", "jpeg", "png", "bmp", "gif", "tif", "tiff", "jfif", "heic", "webp", "dib", "wdp", "jxr"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}
/// La liste du dossier, puis celles des images choisies à la main.
fn listes(ini: &str) -> Vec<Vec<u8>> {
    let lire = |nom: &str| ini.lines().filter_map(|l| l.split_once('=')).find(|x| x.0.trim().eq_ignore_ascii_case(nom)).and_then(|x| decoder(x.1.trim()));
    let Some(racine) = lire("ImagesRootPIDL") else { return vec![] };
    std::iter::once(racine).chain((0..).map_while(|n| lire(&format!("Item{n}")))).collect()
}
/// Une liste d'identifiants écrite en lettres, six bits par lettre, les plus petits d'abord ; les deux premiers octets sont sa taille.
/// Windows croit les tailles qui sont dedans : elles sont vérifiées ici.
fn decoder(t: &str) -> Option<Vec<u8>> {
    const LETTRES: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut o, mut garde, mut bits) = (vec![], 0u32, 0);
    for c in t.bytes() {
        garde |= (LETTRES.iter().position(|l| *l == c)? as u32) << bits;
        bits += 6;
        if bits >= 8 {
            o.push(garde as u8);
            garde >>= 8;
            bits -= 8;
        }
    }
    let taille = u16::from_le_bytes([*o.first()?, *o.get(1)?]) as usize;
    let l = o.get(2..2 + taille)?.to_vec();
    let mut n = 0;
    loop {
        match u16::from_le_bytes([*l.get(n)?, *l.get(n + 1)?]) as usize {
            0 => return (n + 2 == l.len()).then_some(l),
            t if t < 2 => return None,
            t => n += t,
        }
    }
}
fn chemin(l: &[u8]) -> Option<PathBuf> {
    let mut t = [0u16; MAX_PATH as usize];
    unsafe { SHGetPathFromIDListW(l.as_ptr() as *const ITEMIDLIST, &mut t) }.as_bool().then(|| PathBuf::from(String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(0)])))
}

#[cfg(test)]
mod essais {
    use super::*;
    fn ecrire(l: &[u8]) -> String {
        const LETTRES: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let o: Vec<u8> = (l.len() as u16).to_le_bytes().iter().chain(l).copied().collect();
        let bits: Vec<u8> = o.iter().flat_map(|b| (0..8).map(move |n| b >> n & 1)).collect();
        bits.chunks(6).map(|c| LETTRES[c.iter().enumerate().map(|(n, b)| (*b as usize) << n).sum::<usize>()] as char).collect()
    }
    #[test]
    fn listes_ecrites_par_windows() {
        let l = [5, 0, 1, 2, 3, 4, 0, 9, 9, 0, 0];
        let ini = format!("[Slideshow]\r\nImagesRootPIDL={}\r\nItem0={}\r\n", ecrire(&l), ecrire(&[3, 0, 7, 0, 0]));
        assert_eq!(listes(&ini), [l.to_vec(), vec![3, 0, 7, 0, 0]]);
        // Abîmée : une taille qui sort de la liste, ou pas de fin.
        assert_eq!(decoder(&ecrire(&[50, 0, 1, 0, 0])), None);
        assert_eq!(decoder(&ecrire(&[3, 0, 7])), None);
        assert_eq!(decoder("é"), None);
        assert_eq!(decoder(""), None);
    }
    #[test]
    fn ordre_et_melange() {
        let v: Vec<PathBuf> = ["a.jpg", "b.jpg", "c.jpg"].map(PathBuf::from).into();
        let s = |ici: &str| suivante(&v, Path::new(ici), false, &mut vec![], |_| 0);
        assert_eq!([s("A.JPG"), s("c.jpg"), s("ailleurs.png")], [Some(v[1].clone()), Some(v[0].clone()), Some(v[0].clone())]);
        let (mut reste, mut ici, mut vues) = (vec![], v[0].clone(), vec![]);
        for _ in 0..2 {
            ici = suivante(&v, &ici, true, &mut reste, |n| n - 1).unwrap();
            vues.push(ici.clone());
        }
        vues.sort();
        assert_eq!(vues, v[1..], "chacune une fois");
        assert_eq!(suivante(&v[..1], &v[0], true, &mut vec![], |_| 0), None);
        assert_eq!(suivante(&[], &v[0], false, &mut vec![], |_| 0), None);
    }
}
