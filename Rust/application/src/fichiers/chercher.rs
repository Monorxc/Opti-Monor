//! Chercher un fichier par son nom, dans ce que `fichiers.rs` a lu. Tous les mots écrits doivent être dans le nom ; les accents et les majuscules ne comptent pas.
use super::{Arbre, Objet, FICHIER};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Genre {
    #[default]
    Tout,
    Dossiers,
    Images,
    Videos,
    Musique,
    Documents,
    Programmes,
    Archives,
}
impl Genre {
    pub const TOUS: [(Genre, &'static str); 8] = [
        (Genre::Tout, "Tout"),
        (Genre::Dossiers, "Dossiers"),
        (Genre::Images, "Images"),
        (Genre::Videos, "Vidéos"),
        (Genre::Musique, "Musique"),
        (Genre::Documents, "Documents"),
        (Genre::Programmes, "Programmes"),
        (Genre::Archives, "Archives"),
    ];
    pub fn de(fin: &str) -> Genre {
        match fin.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" | "svg" | "ico" | "raw" | "dng" | "cr2" | "arw" | "nef" | "psd" | "avif" | "jxl" => Genre::Images,
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" | "mpg" | "mpeg" | "flv" | "mts" => Genre::Videos,
            "mp3" | "flac" | "wav" | "m4a" | "ogg" | "opus" | "aac" | "wma" => Genre::Musique,
            "pdf" | "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "xls" | "xlsx" | "ods" | "csv" | "ppt" | "pptx" | "odp" | "epub" => Genre::Documents,
            "exe" | "msi" | "msix" | "appx" | "bat" | "cmd" | "ps1" | "lnk" | "url" => Genre::Programmes,
            "zip" | "rar" | "7z" | "iso" | "gz" | "tar" | "xz" | "cab" => Genre::Archives,
            _ => Genre::Tout,
        }
    }
}
/// Un seul caractère, sans accent ni majuscule. Les autres écritures restent telles quelles.
fn plat(c: char) -> char {
    match c {
        'A'..='Z' => c.to_ascii_lowercase(),
        'à'..='å' | 'À'..='Å' => 'a',
        'ç' | 'Ç' => 'c',
        'è'..='ë' | 'È'..='Ë' => 'e',
        'ì'..='ï' | 'Ì'..='Ï' => 'i',
        'ñ' | 'Ñ' => 'n',
        'ò'..='ö' | 'Ò'..='Ö' => 'o',
        'ù'..='ü' | 'Ù'..='Ü' => 'u',
        'ý' | 'ÿ' | 'Ý' => 'y',
        '\u{2019}' => '\'',
        _ if c.is_ascii() => c,
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}
/// Les accents écrits à part (« e » puis « ́  »), comme sur un Mac, disparaissent.
fn aplatir(s: &str) -> String {
    s.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(plat).collect()
}
/// Les mots demandés. « *.mp4 » est compris comme « .mp4 ».
pub fn mots(s: &str) -> Vec<String> {
    let mut v: Vec<String> = aplatir(s).split(|c: char| c.is_whitespace() || c == '*' || c == '"').filter(|m| !m.is_empty()).map(String::from).collect();
    // Le plus long d'abord : il écarte presque tout.
    v.sort_by_key(|m| std::cmp::Reverse(m.len()));
    v
}
/// Où commence ce mot, sans tenir compte des majuscules. Les deux sont en ASCII.
fn ascii(nom: &[u8], mot: &[u8]) -> Option<usize> {
    let premier = mot[0];
    let fin = nom.len().checked_sub(mot.len())?;
    (0..=fin).find(|i| nom[*i].to_ascii_lowercase() == premier && nom[*i..*i + mot.len()].eq_ignore_ascii_case(mot))
}
/// Une note : plus elle est petite, plus il est probable que ce soit lui. `None` : ce n'est pas lui.
fn noter(nom: &str, mots: &[String]) -> Option<u32> {
    let plate;
    let nom = if nom.is_ascii() { nom } else { plate = aplatir(nom); &plate };
    let o = nom.as_bytes();
    let mut note = 0;
    for m in mots {
        let i = if m.is_ascii() { ascii(o, m.as_bytes()) } else { nom.find(m.as_str()) }?;
        // Le début du nom, puis le début d'un mot, puis n'importe où.
        note += if i == 0 { 0 } else if !o[i - 1].is_ascii_alphanumeric() { 200 } else { 400 };
    }
    let long = nom.rfind('.').filter(|i| *i > 0).unwrap_or(nom.len());
    let demande: usize = mots.iter().map(|m| m.len()).sum();
    Some(note + (long.saturating_sub(demande) as u32).min(150))
}
/// Les pièces de Windows et les fichiers de travail des logiciels passent après ceux de la personne.
fn loin(chemin: &str) -> u32 {
    let c = chemin.to_ascii_lowercase();
    let c = c.get(2..).unwrap_or_default();
    if c.starts_with("\\windows\\") || c.contains("\\appdata\\") || c.contains("\\node_modules\\") || c.contains("\\.git\\") || c.starts_with("\\programdata\\") || c.contains("\\$recycle.bin\\") { 1000 } else { 0 }
}
impl Arbre {
    /// Les meilleurs, avec leur note, et combien il y en a en tout.
    pub fn chercher(&self, mots: &[String], genre: Genre, combien: usize) -> (Vec<(u32, Objet)>, usize) {
        if mots.is_empty() {
            return (vec![], 0);
        }
        let ensemble = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
        let taille = self.entrees.len().div_ceil(ensemble).max(1);
        // La première entrée est le disque lui-même.
        let morceaux: Vec<Vec<(u32, u32)>> = std::thread::scope(|s| {
            let v: Vec<_> = self.entrees.chunks(taille).enumerate().map(|(k, v)| s.spawn(move || v.iter().enumerate().filter_map(|(i, e)| {
                let n = (k * taille + i) as u32;
                let nom = self.nom(e);
                let va = match genre {
                    Genre::Tout => true,
                    Genre::Dossiers => e.dossier != FICHIER,
                    _ => e.dossier == FICHIER && nom.rsplit_once('.').is_some_and(|x| Genre::de(x.1) == genre),
                };
                (va && n != 0).then(|| noter(nom, mots)).flatten().map(|x| (x, n))
            }).collect::<Vec<_>>())).collect();
            v.into_iter().map(|x| x.join().unwrap_or_default()).collect()
        });
        let mut v = morceaux.concat();
        let total = v.len();
        // À note égale, le plus récent. L'endroit ne se regarde que pour les meilleurs : retrouver un chemin prend du temps.
        let cle = |x: &(u32, u32)| (x.0, std::cmp::Reverse(self.entrees[x.1 as usize].date));
        let garder = 4000.max(combien);
        if v.len() > garder {
            v.select_nth_unstable_by_key(garder, cle);
            v.truncate(garder);
        }
        v.sort_by_key(cle);
        let mut v: Vec<(u32, Objet)> = v.into_iter().map(|(note, n)| (note, self.objet(n))).map(|(note, o)| (note + loin(&o.chemin), o)).collect();
        v.sort_by_key(|x| x.0);
        v.truncate(combien);
        (v, total)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::sync::atomic::AtomicBool;
    fn note(nom: &str, demande: &str) -> Option<u32> {
        noter(nom, &mots(demande))
    }
    #[test]
    fn reconnaitre() {
        assert!(note("Été à la mer.MP4", "ete mer").is_some() && note("Facture_2026.pdf", "2026 FACTURE").is_some() && note("clip.mp4", "*.mp4").is_some());
        assert!(note("Facture.pdf", "facture 2026").is_none() && note("a", "abc").is_none());
        // Le début du nom d'abord, puis le début d'un mot, puis le plus court.
        assert!(note("photo.jpg", "photo") < note("photo de vacances.jpg", "photo") && note("photo de vacances.jpg", "photo") < note("ma photo.jpg", "photo") && note("ma photo.jpg", "photo") < note("telephoto.jpg", "photo"));
        assert_eq!((note("e\u{301}te\u{301}.txt", "été").is_some(), mots("  * \" ")), (true, vec![]));
        assert_eq!([Genre::de("JPG"), Genre::de("mkv"), Genre::de("xyz")], [Genre::Images, Genre::Videos, Genre::Tout]);
        assert!(loin("C:\\Windows\\x.txt") > 0 && loin("C:\\Users\\A\\AppData\\Local\\x") > 0 && loin("C:\\Users\\A\\Desktop\\x") == 0);
    }
    #[test]
    fn dans_un_dossier() {
        let d = std::env::temp_dir().join(format!("opti-chercher-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Vacances d'été\\AppData")).unwrap();
        for f in ["Vacances d'été\\plage.jpg", "Vacances d'été\\AppData\\plage.jpg", "plage.txt", "autre.txt"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        let a = super::super::parcourir(&d.to_string_lossy(), &AtomicBool::new(false), &|_| ()).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        let nom = |v: Vec<(u32, Objet)>| v.into_iter().map(|x| x.1.chemin.rsplit_once('\\').map(|c| format!("{}/{}", c.0.rsplit('\\').next().unwrap(), c.1)).unwrap()).collect::<Vec<_>>();
        let (v, n) = a.chercher(&mots("plage"), Genre::Images, 10);
        assert!(n == 2 && v[0].1.chemin.ends_with("été\\plage.jpg"));
        assert_eq!(a.chercher(&mots("plage"), Genre::Tout, 2).0.len(), 2);
        assert_eq!(nom(a.chercher(&mots("ete vacances"), Genre::Dossiers, 10).0).len(), 1);
        assert_eq!(a.chercher(&[], Genre::Tout, 10).1, 0);
    }
}
