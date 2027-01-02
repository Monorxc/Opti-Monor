//! Les programmes ouverts, en une seule question à Windows : aucun n'est ouvert pour ça.
use std::collections::HashSet;
use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows_core::{HSTRING, PWSTR};

#[derive(Clone, Debug, PartialEq)]
pub struct Processus {
    pub numero: u32,
    pub parent: u32,
    /// Quand il s'est ouvert, en temps de Windows : deux programmes peuvent porter le même numéro, l'un après l'autre.
    pub debut: u64,
    pub nom: String,
}
windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformation(quoi: u32, ou: *mut core::ffi::c_void, taille: u32, besoin: *mut u32) -> i32);

/// Une question sans réponse est une erreur : « aucun programme ouvert » laisserait tout supprimer.
pub fn lire() -> Result<Vec<Processus>, String> {
    // La taille change d'une question à l'autre : un peu de marge. En mots de 8 octets, pour l'alignement.
    let mut o = vec![0u64; 64 * 1024];
    let taille = loop {
        let (place, mut besoin) = ((o.len() * 8) as u32, 0);
        match unsafe { NtQuerySystemInformation(5, o.as_mut_ptr() as _, place, &mut besoin) } {
            0 => break (besoin.min(place)) as usize,
            -1073741820 if o.len() < 8 << 20 => o.resize((besoin as usize / 8 + 8192).max(o.len() * 2), 0), // STATUS_INFO_LENGTH_MISMATCH
            e => return Err(format!("0x{e:08X}")),
        }
    };
    let base = o.as_ptr() as *const u8;
    let mut v = vec![];
    let mut ici = 0usize;
    // Les places de SYSTEM_PROCESS_INFORMATION en 64 bits.
    while ici + 96 <= taille {
        unsafe {
            let p = base.add(ici);
            let (longueur, texte) = (*(p.add(56) as *const u16) as usize / 2, *(p.add(64) as *const *const u16));
            let dedans = !texte.is_null() && texte as usize >= base as usize && texte as usize + longueur * 2 <= base as usize + taille;
            v.push(Processus {
                debut: *(p.add(32) as *const u64),
                numero: *(p.add(80) as *const usize) as u32,
                parent: *(p.add(88) as *const usize) as u32,
                nom: if dedans { String::from_utf16_lossy(std::slice::from_raw_parts(texte, longueur)) } else { String::new() },
            });
            match *(p as *const u32) {
                0 => break,
                n => ici += n as usize,
            }
        }
    }
    if v.is_empty() { Err("aucun programme ouvert".into()) } else { Ok(v) }
}
/// Le fichier d'un programme ouvert, même s'il a plus de droits que nous.
pub fn chemin(numero: u32) -> Option<PathBuf> {
    unsafe {
        let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, numero).ok()?;
        let (mut v, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(v.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok().map(|_| PathBuf::from(String::from_utf16_lossy(&v[..n as usize])))
    }
}
/// Le même, sans ouvrir le programme : pour ceux que Windows ne laisse pas ouvrir. `None` : il n'a pas de fichier (« Registry »), ou il vient de se fermer.
fn chemin_du_noyau(numero: u32) -> Option<String> {
    #[repr(C)]
    struct Question(usize, u16, u16, *mut u16);
    let mut nom = vec![0u16; 1024];
    let mut q = Question(numero as usize, 0, 2048, nom.as_mut_ptr());
    // 88 : SystemProcessIdInformation.
    let r = unsafe { NtQuerySystemInformation(88, &mut q as *mut _ as _, size_of::<Question>() as u32, std::ptr::null_mut()) };
    (r == 0 && q.1 > 0).then(|| String::from_utf16_lossy(&nom[..q.1 as usize / 2]))
}
/// « \Device\HarddiskVolume3 » et sa lettre, pour chaque disque.
fn disques() -> Vec<(String, String)> {
    (b'A'..=b'Z')
        .filter_map(|c| {
            let lettre = format!("{}:", c as char);
            let mut v = [0u16; 512];
            let n = unsafe { QueryDosDeviceW(&HSTRING::from(&lettre), Some(&mut v)) };
            (n > 0).then(|| (crate::u16z(&v) + "\\", lettre))
        })
        .collect()
}
/// Les fichiers de tous les programmes ouverts.
pub fn chemins() -> Result<Vec<PathBuf>, String> {
    let mut d = None;
    let mut v = vec![];
    for p in lire()?.iter().filter(|p| p.numero > 4) {
        v.extend(chemin(p.numero).or_else(|| {
            let n = chemin_du_noyau(p.numero)?;
            let (debut, lettre) = d.get_or_insert_with(disques).iter().find(|x| n.starts_with(&x.0))?;
            Some(PathBuf::from(format!("{lettre}\\{}", &n[debut.len()..])))
        }));
    }
    v.sort();
    v.dedup();
    if v.is_empty() { Err("aucun programme ouvert".into()) } else { Ok(v) }
}
/// Ceux qu'un programme a ouverts, et ceux qu'ils ont ouverts à leur tour, même si celui du milieu est déjà fermé.
#[derive(Debug, Default)]
pub struct Famille {
    /// Numéro et début de chacun, ouverts ou non.
    vus: HashSet<(u32, u64)>,
}
impl Famille {
    pub fn de(numero: u32, debut: u64) -> Famille {
        Famille { vus: HashSet::from([(numero, debut)]) }
    }
    /// Relit, et rend ceux de la famille qui sont encore ouverts.
    pub fn suivre(&mut self, tous: &[Processus]) -> Vec<Processus> {
        // Un numéro sert plusieurs fois : le parent est toujours plus vieux que l'enfant.
        loop {
            let neufs: Vec<_> = tous.iter().filter(|p| !self.vus.contains(&(p.numero, p.debut)) && self.vus.iter().any(|v| v.0 == p.parent && v.1 <= p.debut && !tous.iter().any(|t| t.numero == v.0 && t.debut != v.1 && t.debut <= p.debut))).map(|p| (p.numero, p.debut)).collect();
            if neufs.is_empty() {
                break;
            }
            self.vus.extend(neufs);
        }
        tous.iter().filter(|p| self.vus.contains(&(p.numero, p.debut))).cloned().collect()
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn programmes_ouverts() {
        let v = lire().unwrap();
        let moi = v.iter().find(|p| p.numero == std::process::id()).unwrap();
        assert!(v.len() > 20 && moi.nom.to_lowercase().starts_with("desinstaller") && moi.debut > 0 && moi.parent > 0);
        assert_eq!(chemin(moi.numero).unwrap(), std::env::current_exe().unwrap());
        let tous = chemins().unwrap();
        assert!(tous.contains(&std::env::current_exe().unwrap()));
        // Sans l'ouvrir, on trouve le même fichier. Et tous ceux qui ont un fichier sont connus.
        let n = chemin_du_noyau(moi.numero).unwrap();
        let d = disques();
        let (debut, lettre) = d.iter().find(|x| n.starts_with(&x.0)).unwrap();
        assert_eq!(PathBuf::from(format!("{lettre}\\{}", &n[debut.len()..])), std::env::current_exe().unwrap());
        assert!(tous.iter().all(|f| f.is_absolute()));
    }
    #[test]
    fn familles() {
        let p = |numero, parent, debut| Processus { numero, parent, debut, nom: String::new() };
        let mut f = Famille::de(10, 100);
        let n = |v: Vec<Processus>| v.iter().map(|p| p.numero).collect::<Vec<_>>();
        assert_eq!(n(f.suivre(&[p(10, 1, 100), p(11, 10, 110), p(12, 11, 120), p(13, 1, 130)])), [10, 11, 12]);
        // Le premier et celui du milieu sont fermés : leurs enfants restent de la famille.
        assert_eq!(n(f.suivre(&[p(12, 11, 120), p(14, 11, 140)])), [12, 14]);
        // Le numéro 10 a resservi à un autre : ses enfants à lui ne sont pas de la famille.
        assert_eq!(n(f.suivre(&[p(10, 1, 500), p(15, 10, 510), p(12, 11, 120)])), [12]);
        // Un enfant plus vieux que son parent n'est pas son enfant.
        assert!(n(Famille::de(20, 900).suivre(&[p(21, 20, 800)])).is_empty());
    }
}
