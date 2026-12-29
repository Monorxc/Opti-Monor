//! Les fichiers de musique de ce PC. Seul le dossier choisi est regardé, et seulement quand la page est ouverte ou qu'on y cherche.
use crate::catalogue::{Mot, Titre};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;

const SORTES: [&str; 7] = ["mp3", "m4a", "aac", "flac", "wav", "wma", "mp4a"];
const MAX: usize = 20_000;

pub fn est_musique(f: &Path) -> bool {
    f.extension().and_then(|e| e.to_str()).is_some_and(|e| SORTES.iter().any(|s| s.eq_ignore_ascii_case(e)))
}
/// Le dossier « Musique » de la personne.
pub fn dossier() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Music, KF_FLAG_DEFAULT, None).ok()?;
        let r = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as _));
        r
    }
}
fn cle(fmtid: u128, pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(fmtid), pid }
}
fn mot(m: &IPropertyStore, k: PROPERTYKEY) -> Option<Mot> {
    let v = unsafe { m.GetValue(&k) }.ok()?;
    let s = BSTR::try_from(&v).ok()?.to_string();
    Some(s.trim().replace("; ", ", ")).filter(|s| !s.is_empty()).map(|s| s.into())
}
/// Gardé en ligne seulement (OneDrive) : l'ouvrir, même pour lire ses étiquettes, le ferait descendre en entier.
fn en_ligne(f: &Path) -> bool {
    let a = unsafe { GetFileAttributesW(&HSTRING::from(f.as_os_str())) };
    a != INVALID_FILE_ATTRIBUTES && a & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS).0 != 0
}
/// Ce que Windows sait d'un fichier : titre, artiste, album, durée. À défaut, son nom.
pub fn lire(f: &Path) -> Titre {
    let nom = f.file_stem().unwrap_or_default().to_string_lossy();
    let chemin = f.to_string_lossy();
    let uri: Mot = format!("fichier:{chemin}").into();
    let mut t = Titre { nom: nom.as_ref().into(), pochette: uri.clone(), uri, ..Default::default() };
    if en_ligne(f) {
        t.pochette = "".into();
        return t;
    }
    unsafe {
        if let Ok(m) = SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(&HSTRING::from(f.as_os_str()), None, GPS_DEFAULT) {
            const MUSIQUE: u128 = 0x56A3372E_CE9C_11D2_9F0E_006097C686F6;
            if let Some(n) = mot(&m, cle(0xF29F85E0_4FF9_1068_AB91_08002B27B3D9, 2)) {
                t.nom = n;
            }
            t.artistes = mot(&m, cle(MUSIQUE, 2)).unwrap_or_default();
            t.album = mot(&m, cle(MUSIQUE, 4)).unwrap_or_default();
            t.duree = m.GetValue(&cle(0x64440490_4C8B_11D1_8B70_080036B11A03, 3)).ok().and_then(|v| u64::try_from(&v).ok()).map_or(0, |d| (d / 10_000) as u32);
        }
    }
    t
}
/// Tous les fichiers de musique d'un dossier et de ses sous-dossiers, dans l'ordre des noms.
pub fn trouver(d: &Path) -> Vec<PathBuf> {
    let (mut v, mut a_voir) = (vec![], vec![(d.to_path_buf(), 0)]);
    while let Some((d, n)) = a_voir.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            // Un raccourci vers un autre dossier n'est pas suivi : il pourrait tourner en rond.
            match e.file_type() {
                Ok(t) if t.is_dir() && n < 12 => a_voir.push((e.path(), n + 1)),
                Ok(t) if t.is_file() && est_musique(&e.path()) && v.len() < MAX => v.push(e.path()),
                _ => {}
            }
        }
    }
    v.sort();
    v
}
/// Fait choisir un dossier. Annulé : `None`.
pub fn choisir(f: windows::Win32::Foundation::HWND) -> Option<PathBuf> {
    demander(f, false)
}
/// L'archive de Soloist, téléchargée par la personne.
pub fn choisir_archive(f: windows::Win32::Foundation::HWND) -> Option<PathBuf> {
    demander(f, true)
}
fn demander(f: windows::Win32::Foundation::HWND, archive: bool) -> Option<PathBuf> {
    use windows::core::w;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(FOS_FORCEFILESYSTEM | if archive { FOS_FILEMUSTEXIST } else { FOS_PICKFOLDERS }).ok()?;
        if archive {
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Soloist"), pszSpec: w!("*.zip;*.exe") }]).ok()?;
        }
        d.Show(Some(f)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let r = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as _));
        r
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn dossier_d_essai() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let d = std::env::temp_dir().join(format!("opti-musique-fichiers-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sous")).unwrap();
        crate::lecteur::essais::wav(&d.join("sous").join("Un essai.WAV"), 1500);
        std::fs::write(d.join("note.txt"), "non").unwrap();
        std::fs::write(d.join("abîmé.mp3"), "pas de la musique").unwrap();
        let v = trouver(&d);
        assert_eq!(v.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>(), ["abîmé.mp3", "Un essai.WAV"]);
        let (a, b) = (lire(&v[0]), lire(&v[1]));
        assert_eq!((&*a.nom, a.duree), ("abîmé", 0));
        assert!(&*b.nom == "Un essai" && (1400..1600).contains(&b.duree), "{b:?}");
        // Marqué comme un fichier de OneDrive resté en ligne : son nom suffit, il n'est pas ouvert.
        unsafe { SetFileAttributesW(&HSTRING::from(v[1].as_os_str()), FILE_ATTRIBUTE_OFFLINE).unwrap() };
        let c = lire(&v[1]);
        assert_eq!((&*c.nom, c.duree, &*c.pochette, &c.uri), ("Un essai", 0, "", &b.uri));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
