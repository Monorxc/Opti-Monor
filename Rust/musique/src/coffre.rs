//! Ce que Spotify donne après la connexion, chiffré par Windows (DPAPI) pour cette session seulement. Un autre compte de ce PC, ou un autre PC, ne peut pas le lire.
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

/// Mélangé au secret : un autre programme qui prendrait le fichier devrait aussi connaître ce mot.
const SEL: &[u8] = b"Opti Monor Musique 1";

#[derive(Clone, Debug, PartialEq)]
pub struct Jeton {
    pub nom: String,
    pub sorte: i32,
    pub secret: Vec<u8>,
}
fn fichier(d: &Path) -> PathBuf {
    d.join("musique-compte.bin")
}
fn passer(o: &[u8], chiffrer: bool) -> Result<Vec<u8>> {
    let b = |o: &[u8]| CRYPT_INTEGER_BLOB { cbData: o.len() as u32, pbData: o.as_ptr() as *mut u8 };
    let (entree, sel, mut sortie) = (b(o), b(SEL), CRYPT_INTEGER_BLOB::default());
    unsafe {
        if chiffrer {
            CryptProtectData(&entree, w!("Opti Monor Musique"), Some(&sel), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sortie)?;
        } else {
            CryptUnprotectData(&entree, None, Some(&sel), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sortie)?;
        }
        let v = std::slice::from_raw_parts_mut(sortie.pbData, sortie.cbData as usize);
        let r = v.to_vec();
        v.fill(0);
        LocalFree(Some(HLOCAL(sortie.pbData as _)));
        Ok(r)
    }
}
pub fn ranger(d: &Path, j: &Jeton) -> std::result::Result<(), String> {
    let mut o = vec![1u8];
    o.extend(j.sorte.to_le_bytes());
    o.extend((j.nom.len() as u32).to_le_bytes());
    o.extend(j.nom.as_bytes());
    o.extend(&j.secret);
    let c = passer(&o, true).map_err(|e| e.message())?;
    o.fill(0);
    crate::reglages::ecrire(&fichier(d), &c).map_err(|e| e.to_string())
}
pub fn lire(d: &Path) -> Option<Jeton> {
    let o = passer(&std::fs::read(fichier(d)).ok()?, false).ok()?;
    let n = u32::from_le_bytes(o.get(5..9)?.try_into().ok()?) as usize;
    if o[0] != 1 {
        return None;
    }
    Some(Jeton { sorte: i32::from_le_bytes(o[1..5].try_into().ok()?), nom: String::from_utf8(o.get(9..9 + n)?.to_vec()).ok()?, secret: o[9 + n..].to_vec() })
}
/// librespot ferme tout le programme si le compte n'est pas Premium, sans un mot. Une marque posée le temps de la connexion permet de le dire au lancement suivant.
fn marque(d: &Path) -> PathBuf {
    d.join("connexion-en-cours.txt")
}
pub fn connexion_commence(d: &Path) {
    let _ = crate::reglages::ecrire(&marque(d), b"1");
}
/// Vrai si elle n'était pas finie. La marque est retirée.
pub fn connexion_finie(d: &Path) -> bool {
    std::fs::remove_file(marque(d)).is_ok()
}
pub fn existe(d: &Path) -> bool {
    fichier(d).exists()
}
/// Le nom d'appareil donné à Spotify, tiré au hasard.
pub fn appareil(d: &Path) -> PathBuf {
    d.join("appareil.txt")
}
/// Le jeton, ce qu'une écriture interrompue a pu laisser, le nom d'appareil et la marque. Déjà absents : c'est bien aussi.
pub fn effacer(d: &Path) -> std::result::Result<(), String> {
    let j = fichier(d);
    let mut r = Ok(());
    for f in [j.with_extension("neuf"), j, appareil(d).with_extension("neuf"), appareil(d), marque(d).with_extension("neuf"), marque(d)] {
        if let Err(e) = std::fs::remove_file(f) {
            if e.kind() != std::io::ErrorKind::NotFound {
                r = Err(e.to_string());
            }
        }
    }
    r
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn chiffre_puis_efface() {
        let d = std::env::temp_dir().join(format!("opti-musique-coffre-{}", std::process::id()));
        let j = Jeton { nom: "quelqu'un".into(), sorte: 1, secret: b"secret-a-ne-pas-voir".to_vec() };
        assert_eq!(lire(&d), None);
        ranger(&d, &j).unwrap();
        let brut = std::fs::read(fichier(&d)).unwrap();
        assert!(![&b"secret-a-ne"[..], b"quelqu"].iter().any(|m| brut.windows(m.len()).any(|w| w == *m)), "rien n'est en clair");
        assert_eq!(lire(&d), Some(j));
        let mut faux = brut.clone();
        let n = faux.len() / 2;
        faux[n] ^= 1;
        std::fs::write(fichier(&d), faux).unwrap();
        assert_eq!(lire(&d), None, "un fichier abîmé est refusé");
        for f in ["musique-compte.neuf", "appareil.txt"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        std::fs::write(d.join("musique.json"), "{}").unwrap();
        assert!(existe(&d));
        effacer(&d).unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().flatten().map(|f| f.file_name()).collect::<Vec<_>>(), ["musique.json"], "il ne reste que les réglages");
        effacer(&d).unwrap();
        assert!(!connexion_finie(&d));
        connexion_commence(&d);
        assert!(connexion_finie(&d) && !connexion_finie(&d), "dite une seule fois");
        assert!(!existe(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
