//! Ouvre un fichier ZIP, sans programme à part. Seulement ce que contient le paquet d'Opti Monor : des fichiers rangés tels quels ou compressés (« deflate »).
//! Chaque fichier est comparé à sa somme de contrôle, et rien ne s'écrit hors du dossier demandé.
use crate::langue::t;
use crate::pc::Rendu;
use std::path::{Path, PathBuf};

/// Bien plus que le paquet : un fichier piégé ne remplit pas le disque.
const MAXI: usize = 600 << 20;

struct Bits<'a> {
    o: &'a [u8],
    i: usize,
    tampon: u32,
    n: u32,
}
impl Bits<'_> {
    fn lire(&mut self, combien: u32) -> Option<u32> {
        while self.n < combien {
            self.tampon |= (*self.o.get(self.i)? as u32) << self.n;
            self.i += 1;
            self.n += 8;
        }
        let v = self.tampon & ((1u32 << combien) - 1);
        self.tampon >>= combien;
        self.n -= combien;
        Some(v)
    }
}
/// Combien de codes de chaque longueur, et à quoi ils correspondent, dans l'ordre.
struct Codes {
    nombre: [u16; 16],
    valeurs: Vec<u16>,
}
impl Codes {
    fn de(longueurs: &[u8]) -> Codes {
        let mut nombre = [0; 16];
        longueurs.iter().for_each(|l| nombre[*l as usize] += 1);
        nombre[0] = 0;
        let mut valeurs: Vec<u16> = (0..longueurs.len() as u16).filter(|n| longueurs[*n as usize] > 0).collect();
        valeurs.sort_by_key(|n| longueurs[*n as usize]);
        Codes { nombre, valeurs }
    }
    fn lire(&self, b: &mut Bits) -> Option<u16> {
        let (mut code, mut premier, mut rang) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= b.lire(1)? as i32;
            let n = self.nombre[l] as i32;
            if code - n < premier {
                return self.valeurs.get((rang + code - premier) as usize).copied();
            }
            rang += n;
            premier = (premier + n) << 1;
            code <<= 1;
        }
        None
    }
}
const LONGUEURS: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
const DISTANCES: [(u16, u8); 30] = [(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13)];
/// La méthode « deflate » (RFC 1951). Rien si c'est abîmé, ou plus long que prévu.
fn degonfler(o: &[u8], prevu: usize) -> Option<Vec<u8>> {
    let mut b = Bits { o, i: 0, tampon: 0, n: 0 };
    let mut r: Vec<u8> = Vec::with_capacity(prevu);
    loop {
        let fin = b.lire(1)? == 1;
        let (lettres, distances) = match b.lire(2)? {
            0 => {
                (b.tampon, b.n) = (0, 0); // le reste de l'octet ne sert pas
                let n = u16::from_le_bytes([*o.get(b.i)?, *o.get(b.i + 1)?]) as usize;
                r.extend_from_slice(o.get(b.i + 4..b.i + 4 + n)?);
                b.i += 4 + n;
                if fin { break } else { continue }
            }
            1 => {
                let mut l = [8u8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                (Codes::de(&l), Codes::de(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (b.lire(5)? as usize + 257, b.lire(5)? as usize + 1, b.lire(4)? as usize + 4);
                let mut c = [0u8; 19];
                for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(nc) {
                    c[i] = b.lire(3)? as u8;
                }
                let c = Codes::de(&c);
                let mut l: Vec<u8> = vec![];
                while l.len() < nl + nd {
                    let (quoi, fois) = match c.lire(&mut b)? {
                        16 => (*l.last()?, 3 + b.lire(2)?),
                        17 => (0, 3 + b.lire(3)?),
                        18 => (0, 11 + b.lire(7)?),
                        n => (n as u8, 1),
                    };
                    l.extend(std::iter::repeat_n(quoi, fois as usize));
                }
                (Codes::de(&l[..nl]), Codes::de(&l[nl..nl + nd]))
            }
            _ => return None,
        };
        loop {
            match lettres.lire(&mut b)? {
                256 => break,
                x if x < 256 => r.push(x as u8),
                x => {
                    let (n, plus) = *LONGUEURS.get(x as usize - 257)?;
                    let n = n as usize + b.lire(plus as u32)? as usize;
                    let (d, plus) = *DISTANCES.get(distances.lire(&mut b)? as usize)?;
                    let debut = r.len().checked_sub(d as usize + b.lire(plus as u32)? as usize)?;
                    (debut..debut + n).for_each(|i| r.push(r[i]));
                }
            }
            if r.len() > prevu {
                return None;
            }
        }
        if fin {
            break;
        }
    }
    (r.len() == prevu).then_some(r)
}
fn somme(o: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|n| (0..8).fold(n as u32, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 }));
    !o.iter().fold(!0u32, |c, x| table[((c ^ *x as u32) & 0xff) as usize] ^ (c >> 8))
}

/// Le nom d'un fichier du paquet, seulement s'il reste dans le dossier où on le déballe.
fn sain(nom: &str) -> Option<PathBuf> {
    let v: Vec<&str> = nom.split(['/', '\\']).collect();
    let bon = |x: &&str| !x.is_empty() && !x.ends_with(['.', ' ']) && !x.contains([':', '*', '?', '"', '<', '>', '|']) && !x.contains(|c: char| c.is_control());
    v.iter().all(bon).then(|| v.iter().collect())
}
/// Déballe tout dans ce dossier, et rend le nom de chaque fichier. Rien n'est écrit si le paquet est abîmé.
pub fn deballer(zip: &Path, vers: &Path) -> Rendu<Vec<PathBuf>> {
    let o = std::fs::read(zip).map_err(|e| e.to_string())?;
    let v = lire(&o).ok_or_else(|| t("le fichier reçu est incomplet"))?;
    for (nom, contenu) in &v {
        let f = vers.join(nom);
        std::fs::create_dir_all(f.parent().unwrap_or(vers)).and_then(|_| std::fs::write(&f, contenu)).map_err(|e| e.to_string())?;
    }
    Ok(v.into_iter().map(|x| x.0).collect())
}
/// Tout y est, jusqu'au dernier octet.
pub fn entier(o: &[u8]) -> bool {
    let fin = (o.len().saturating_sub(22 + 65535)..=o.len().saturating_sub(22)).rev().find(|i| o[*i..].starts_with(b"PK\x05\x06"));
    fin.is_some_and(|i| o.get(i + 20..i + 22).is_some_and(|x| i + 22 + u16::from_le_bytes([x[0], x[1]]) as usize == o.len())) && lire(o).is_some()
}
/// Un seul fichier du paquet, en texte.
pub fn un(o: &[u8], fin: &str) -> Option<String> {
    String::from_utf8(lire(o)?.into_iter().find(|x| x.0.ends_with(fin))?.1).ok()
}
fn lire(o: &[u8]) -> Option<Vec<(PathBuf, Vec<u8>)>> {
    let deux = |i: usize| o.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let quatre = |i: usize| o.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    // La fin du fichier dit où est la liste. Un commentaire peut la suivre.
    let fin = (o.len().saturating_sub(22 + 65535)..=o.len().checked_sub(22)?).rev().find(|i| o[*i..].starts_with(b"PK\x05\x06"))?;
    let (nombre, mut i) = (deux(fin + 10)?, quatre(fin + 16)?);
    let (mut v, mut total) = (vec![], 0usize);
    for _ in 0..nombre {
        if !o.get(i..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (methode, crc, serre, taille, long) = (deux(i + 10)?, quatre(i + 16)?, quatre(i + 20)?, quatre(i + 24)?, deux(i + 28)?);
        let nom = std::str::from_utf8(o.get(i + 46..i + 46 + long)?).ok()?;
        let la = quatre(i + 42)?;
        i += 46 + long + deux(i + 30)? + deux(i + 32)?;
        if nom.ends_with(['/', '\\']) {
            continue; // un dossier
        }
        total = total.checked_add(taille).filter(|n| *n <= MAXI)?;
        if !o.get(la..)?.starts_with(b"PK\x03\x04") {
            return None;
        }
        let debut = la + 30 + deux(la + 26)? + deux(la + 28)?;
        let brut = o.get(debut..debut.checked_add(serre)?)?;
        let contenu = match methode {
            0 if serre == taille => brut.to_vec(),
            8 => degonfler(brut, taille)?,
            _ => return None,
        };
        if somme(&contenu) as usize != crc {
            return None;
        }
        v.push((sain(nom)?, contenu));
    }
    (!v.is_empty()).then_some(v)
}

/// Un petit paquet, sans compression, pour les essais.
#[cfg(test)]
pub fn emballer(fichiers: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut o, mut liste) = (vec![], vec![]);
    for (nom, c) in fichiers {
        let commun = |v: &mut Vec<u8>| {
            v.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            v.extend(somme(c).to_le_bytes());
            v.extend((c.len() as u32).to_le_bytes());
            v.extend((c.len() as u32).to_le_bytes());
            v.extend((nom.len() as u16).to_le_bytes());
            v.extend([0, 0]);
        };
        liste.extend(b"PK\x01\x02\x14\x00");
        commun(&mut liste);
        liste.extend([0; 10]);
        liste.extend((o.len() as u32).to_le_bytes());
        liste.extend(nom.as_bytes());
        o.extend(b"PK\x03\x04");
        commun(&mut o);
        o.extend(nom.as_bytes());
        o.extend(*c);
    }
    let debut = o.len() as u32;
    let n = (fichiers.len() as u16).to_le_bytes();
    o.extend(&liste);
    o.extend(b"PK\x05\x06\0\0\0\0");
    o.extend([n, n].concat());
    o.extend((liste.len() as u32).to_le_bytes());
    o.extend(debut.to_le_bytes());
    o.extend([0, 0]);
    o
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn paquet_simple() {
        let base = std::env::temp_dir().join(format!("OptiMonorEssai-zip-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let (f, vers) = (base.join("a.zip"), base.join("contenu"));
        std::fs::write(&f, emballer(&[("MODE JEU/Opti Monor.exe", b"x"), ("MODE JEU/Application/a é.txt", b"bonjour")])).unwrap();
        assert_eq!(deballer(&f, &vers).unwrap().len(), 2);
        assert_eq!(std::fs::read(vers.join("MODE JEU\\Application\\a é.txt")).unwrap(), b"bonjour");
        std::fs::remove_dir_all(&vers).unwrap();
        // Abîmé, piégé, ou pas un paquet : rien n'est écrit.
        let mut casse = emballer(&[("a.txt", b"bonjour")]);
        casse[36] ^= 1;
        for o in [casse, emballer(&[("a.txt", b"x"), ("../dehors.txt", b"x")]), emballer(&[("C:/x.txt", b"x")]), emballer(&[("/x.txt", b"x")]), vec![], b"<!doctype html>".repeat(40)] {
            std::fs::write(&f, o).unwrap();
            assert!(deballer(&f, &vers).is_err() && !vers.exists());
        }
        std::fs::remove_dir_all(&base).unwrap();
        assert!(!std::env::temp_dir().join("dehors.txt").exists());
    }
    #[test]
    fn compresse() {
        // « deflate » avec les codes fixes, puis avec les siens : écrits par zlib.
        let fixe = [0x4b, 0xca, 0xcf, 0xcb, 0xca, 0x2f, 0x2d, 0x52, 0x48, 0x82, 0xd0, 0x00];
        assert_eq!(degonfler(&fixe, 15).unwrap(), b"bonjour bonjour");
        assert!(degonfler(&fixe, 14).is_none() && degonfler(&fixe[..6], 15).is_none());
        assert_eq!(somme(b"123456789"), 0xcbf4_3926);
        // Un vrai paquet, si l'essai en reçoit un : `ZIP=<fichier>`.
        if let Ok(z) = std::env::var("ZIP") {
            let vers = std::env::temp_dir().join(format!("OptiMonorEssai-vrai-{}", std::process::id()));
            let v = deballer(Path::new(&z), &vers).unwrap();
            eprintln!("{} fichiers", v.len());
            if let Ok(garder) = std::env::var("VERS") {
                std::fs::rename(&vers, garder).unwrap();
            } else {
                std::fs::remove_dir_all(&vers).unwrap();
            }
        }
    }
}
