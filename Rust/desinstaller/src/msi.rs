//! Où Windows Installer a mis les fichiers de ses programmes. Beaucoup n'écrivent aucun dossier dans la liste de Windows : sans ça, on croirait que leur dossier n'est à personne.
//! Windows garde, pour chaque composant installé, son fichier principal et les programmes qui s'en servent. Lecture seule.
use crate::lieux::net;
use crate::registre::Cle;
use crate::Lieux;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const RACINE: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Installer\\UserData";

/// Pour chaque programme de Windows Installer, par son numéro : son nom, et les dossiers où il a des fichiers.
#[derive(Debug, Default)]
pub struct Installes(HashMap<String, (String, Vec<PathBuf>)>);
impl Installes {
    pub fn dossiers(&self, numero: &str) -> &[PathBuf] {
        self.0.get(&serrer(numero)).map_or(&[], |x| &x.1)
    }
    /// Tous, sauf ces numéros.
    pub fn sauf<'a>(&'a self, numeros: &[&str]) -> impl Iterator<Item = (&'a str, &'a [PathBuf])> {
        let non: Vec<String> = numeros.iter().map(|n| serrer(n)).collect();
        self.0.iter().filter(move |x| !non.contains(x.0)).map(|(_, (nom, v))| (nom.as_str(), v.as_slice()))
    }
}
/// « {12345678-ABCD-…} » tel que Windows Installer l'écrit : sans tirets, chaque morceau à l'envers.
fn serrer(numero: &str) -> String {
    let n = numero.trim_matches(['{', '}']).to_uppercase();
    let m: Vec<&str> = n.split('-').collect();
    if !n.is_ascii() || !m.iter().map(|x| x.len()).eq([8, 4, 4, 4, 12]) {
        return n;
    }
    let mut r: String = m[..3].iter().flat_map(|x| x.chars().rev()).collect();
    for x in &m[3..] {
        x.as_bytes().chunks(2).for_each(|p| r.extend([p[1] as char, p[0] as char]));
    }
    r
}
/// « C:\… », « C?\… » pour un fichier partagé ; « 02:\SOFTWARE\… » est une clé du registre. Un nom qui finit par « \ » est un dossier.
fn dossier(s: &str) -> Option<PathBuf> {
    let o = s.as_bytes();
    if o.len() < 4 || !o[0].is_ascii_alphabetic() || ![b':', b'?'].contains(&o[1]) || o[2] != b'\\' {
        return None;
    }
    let f = format!("{}:{}", &s[..1], &s[2..]);
    Some(PathBuf::from(f.rsplit_once('\\')?.0)).filter(|d| d.as_os_str().len() > 3)
}

type Gardes = Option<(String, Arc<Installes>)>;
/// Relu seulement quand Windows Installer a changé quelque chose : c'est la plus longue des lectures.
pub fn lire(l: &Lieux) -> Result<Arc<Installes>, String> {
    static DERNIER: Mutex<Gardes> = Mutex::new(None);
    let g = &l.registre;
    let Some(r) = g.essayer(RACINE)? else { return Ok(Arc::default()) };
    let mut marque = format!("{g:?}");
    let mut comptes = vec![];
    for c in r.cles()? {
        let c = format!("{RACINE}\\{c}");
        let ouvrir = |x: &str| g.essayer(&format!("{c}\\{x}"));
        let (composants, produits) = (ouvrir("Components")?, ouvrir("Products")?);
        marque += &format!("|{c} {:?} {:?}", composants.as_ref().and_then(Cle::changement), produits.as_ref().and_then(Cle::changement));
        comptes.push((c, composants, produits));
    }
    let mut garde = DERNIER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, r)) = garde.as_ref().filter(|x| x.0 == marque) {
        return Ok(r.clone());
    }
    let mut r = HashMap::new();
    for (c, composants, produits) in comptes {
        // Un programme de Windows Installer n'existe que s'il est ici : les autres numéros sont de vieux restes.
        for p in produits.map_or(Ok(vec![]), |k| k.cles())? {
            let nom = g.essayer(&format!("{c}\\Products\\{p}\\InstallProperties"))?.map(|k| k.texte("DisplayName")).filter(|n| !n.is_empty());
            r.entry(p.to_uppercase()).or_insert((nom.unwrap_or_else(|| "Windows Installer".into()), vec![]));
        }
        for (p, d) in composants.map_or(Ok(HashSet::new()), |k| un_compte(l, &k))? {
            if let Some(x) = r.get_mut(&p) {
                x.1.push(d);
            }
        }
    }
    r.values_mut().for_each(|x| {
        x.1.sort();
        x.1.dedup();
    });
    let r = Arc::new(Installes(r));
    *garde = Some((marque, r.clone()));
    Ok(r)
}
/// Des dizaines de milliers de petites clés : à plusieurs.
fn un_compte(l: &Lieux, k: &Cle) -> Result<HashSet<(String, PathBuf)>, String> {
    let cles = k.cles()?;
    let (n, rate, tout) = (AtomicUsize::new(0), AtomicBool::new(false), Mutex::new(HashSet::new()));
    let lire = || {
        let mut v = HashSet::new();
        while let Some(bout) = cles.chunks(256).nth(n.fetch_add(1, Ordering::Relaxed)) {
            for c in bout {
                match k.dedans(c) {
                    Ok(Some(x)) => match x.valeurs() {
                        // Le nom est le numéro du programme ; le texte, le fichier.
                        Ok(w) => v.extend(w.iter().filter_map(|w| Some((w.nom.to_uppercase(), dossier(&w.texte()?)?)))),
                        Err(_) => rate.store(true, Ordering::Relaxed),
                    },
                    Ok(None) => {}
                    Err(_) => rate.store(true, Ordering::Relaxed),
                }
            }
        }
        tout.lock().unwrap_or_else(|e| e.into_inner()).extend(v);
    };
    std::thread::scope(|s| {
        (1..std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 6)).for_each(|_| {
            s.spawn(lire);
        });
        lire();
    });
    if rate.into_inner() {
        return Err("Windows Installer ne se lit pas en entier".into());
    }
    let mut vus: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    let mut r = HashSet::new();
    for (p, d) in tout.into_inner().unwrap_or_else(|e| e.into_inner()) {
        // Dans Windows, rien ne se supprime jamais : inutile de le garder.
        for d in vus.entry(d.clone()).or_insert_with(|| if crate::lieux::sous(&d, &l.windows) { vec![] } else { net(&d) }) {
            r.insert((p.clone(), d.clone()));
        }
    }
    Ok(r)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn numeros_et_dossiers() {
        assert_eq!(serrer("{12345678-9ABC-DEF0-1234-56789ABCDEF0}"), "87654321CBA90FED21436587A9CBED0F");
        assert_eq!((dossier("C:\\A\\B\\x.exe"), dossier("C?\\A\\x.dll"), dossier("C:\\A\\B\\")), (Some("C:\\A\\B".into()), Some("C:\\A".into()), Some("C:\\A\\B".into())));
        assert_eq!((dossier("02:\\SOFTWARE\\x"), dossier("<\\Microsoft"), dossier(""), dossier("C:\\x.exe")), (None, None, None, None));
    }
    #[test]
    fn ceux_de_ce_pc() {
        let l = Lieux::du_pc();
        let a = lire(&l).unwrap();
        assert!(Arc::ptr_eq(&a, &lire(&l).unwrap()) || !a.0.is_empty(), "la deuxième fois, rien n'est relu");
        assert!(a.0.values().flat_map(|x| &x.1).all(|d| d.is_absolute()));
    }
}
