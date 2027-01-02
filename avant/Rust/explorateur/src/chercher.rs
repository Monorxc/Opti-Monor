//! La recherche par le nom, dans un dossier et tout ce qu'il contient. Rien n'est gardé après : pas d'index, pas de service.
use crate::liste::{self, Liste, Sorte};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::LPARAM;
use windows::Win32::Globalization::*;

/// Au-delà, mieux vaut préciser : la recherche s'arrête là, et le dit.
pub const MAX: usize = 50_000;
/// Des lettres simples : ni majuscules, ni accents. « Été » se trouve en écrivant « ete ».
pub fn simple(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut o = vec![0u16; u.len() * 4 + 8];
    let n = unsafe { FoldStringW(MAP_COMPOSITE, &u, Some(&mut o)) }.max(0) as usize;
    let o = if n == 0 { &u[..] } else { &o[..n] };
    // Les accents, une fois séparés de leur lettre.
    let sans: Vec<u16> = o.iter().copied().filter(|c| !(0x300..0x370).contains(c)).collect();
    String::from_utf16_lossy(&sans).to_lowercase().replace('œ', "oe").replace('æ', "ae")
}
/// Ce que la personne cherche : tous les mots, dans n'importe quel ordre. « *.jpg » veut dire « finit par .jpg ».
#[derive(Clone, Debug, PartialEq)]
pub struct Mots(Vec<Mot>);
#[derive(Clone, Debug, PartialEq)]
enum Mot {
    Dedans(String),
    /// Des morceaux qui se suivent ; et si le premier commence, et le dernier finit le nom.
    Etoile(Vec<String>, bool, bool),
}
impl Mots {
    pub fn de(s: &str) -> Mots {
        Mots(s.split_whitespace().map(|m| {
            let m = simple(m);
            if m.contains('*') {
                Mot::Etoile(m.split('*').filter(|x| !x.is_empty()).map(String::from).collect(), !m.starts_with('*'), !m.ends_with('*'))
            } else {
                Mot::Dedans(m)
            }
        }).collect())
    }
    pub fn vide(&self) -> bool {
        self.0.is_empty()
    }
    pub fn trouve(&self, nom: &str) -> bool {
        let n = simple(nom);
        self.0.iter().all(|m| match m {
            Mot::Dedans(x) => n.contains(x.as_str()),
            Mot::Etoile(v, debut, fin) => {
                let mut reste = n.as_str();
                for (i, x) in v.iter().enumerate() {
                    let dernier = i + 1 == v.len() && *fin;
                    let p = match (i == 0 && *debut, dernier) {
                        (true, true) if v.len() == 1 => return n == *x || (n.starts_with(x.as_str()) && n.len() == x.len()),
                        (true, _) => reste.starts_with(x.as_str()).then_some(0),
                        (_, true) => reste.ends_with(x.as_str()).then(|| reste.len() - x.len()),
                        _ => reste.find(x.as_str()),
                    };
                    let Some(p) = p else { return false };
                    reste = &reste[p + x.len()..];
                }
                true
            }
        })
    }
}
#[derive(Default)]
struct File {
    /// Un dossier à lire, et sa part de toute la recherche.
    v: Vec<(PathBuf, f64)>,
    /// Combien de fils lisent un dossier en ce moment : tant qu'il y en a, d'autres dossiers peuvent arriver.
    au_travail: usize,
}
/// Où elle en est.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Avancee {
    pub dossiers: usize,
    /// Ce qui est déjà lu, de 0 à 1. Chaque dossier partage sa part avec ceux qu'il contient : elle ne recule jamais.
    pub part: f32,
    /// Windows ne les a pas laissé lire.
    pub fermes: usize,
    pub trop: bool,
}
/// Cherche, en montrant ce qui est trouvé au fur et à mesure. Les liens ne sont pas suivis, et rien n'est pris sur Internet.
pub fn chercher(racine: &Path, mots: &Mots, caches: bool, arret: &AtomicBool, avancer: &(dyn Fn(&Liste, Avancee) + Sync)) -> (Liste, Avancee) {
    let file = Mutex::new(File { v: vec![(racine.into(), 1.0)], au_travail: 0 });
    let cloche = Condvar::new();
    let trouve = Mutex::new((Liste::vide(Sorte::Recherche), Instant::now(), 0usize, 0f64, 0f64));
    let (lus, fermes, trop) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
    let ou_en_est = |part: f64| Avancee { part: part.min(1.0) as f32, dossiers: lus.load(Ordering::Relaxed), fermes: fermes.load(Ordering::Relaxed), trop: trop.load(Ordering::Relaxed) };
    let fini = || arret.load(Ordering::Relaxed) || trop.load(Ordering::Relaxed);
    let un = || {
        let mut tampon = liste::Tampon::default();
        loop {
            let (d, part) = {
                let mut f = file.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if fini() {
                        return cloche.notify_all();
                    }
                    if let Some(d) = f.v.pop() {
                        f.au_travail += 1;
                        break d;
                    }
                    if f.au_travail == 0 {
                        return cloche.notify_all();
                    }
                    f = cloche.wait_timeout(f, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
                }
            };
            let (mut dedans, mut bons) = (vec![], vec![]);
            let r = liste::parcourir(&d, &mut tampon, &mut |nom, a, m, taille, date| {
                if !caches && a & 2 != 0 {
                    return !fini();
                }
                let s = String::from_utf16_lossy(nom);
                if mots.trouve(&s) {
                    bons.push((nom.to_vec(), a, m, taille, date));
                }
                let lien = a & 0x400 != 0 && m & 0x2000_0000 != 0;
                if a & liste::DOSSIER != 0 && !lien && a & liste::EN_LIGNE == 0 {
                    use std::os::windows::ffi::OsStringExt;
                    dedans.push(d.join(std::ffi::OsString::from_wide(nom)));
                }
                !fini()
            });
            lus.fetch_add(1, Ordering::Relaxed);
            if matches!(&r, Err(s) if *s != liste::Souci::Arrete) {
                fermes.fetch_add(1, Ordering::Relaxed);
            }
            let part = part / (dedans.len() + 1) as f64;
            let mut t = trouve.lock().unwrap_or_else(|e| e.into_inner());
            t.3 += part;
            if !bons.is_empty() {
                t.0.dossiers.push(d);
                let ou = t.0.dossiers.len() as u32 - 1;
                for (nom, a, m, taille, date) in bons {
                    if t.0.v.len() >= MAX {
                        trop.store(true, Ordering::Relaxed);
                        break;
                    }
                    t.0.ajouter(&nom, a, m, taille, date, ou);
                }
            }
            if t.1.elapsed() > Duration::from_millis(300) {
                if t.0.v.len() != t.2 || lus.load(Ordering::Relaxed) % 8 == 0 || t.3 - t.4 > 0.01 {
                    avancer(&t.0, ou_en_est(t.3));
                    (t.2, t.4) = (t.0.v.len(), t.3);
                }
                t.1 = Instant::now();
            }
            drop(t);
            let mut f = file.lock().unwrap_or_else(|e| e.into_inner());
            f.au_travail -= 1;
            f.v.extend(dedans.into_iter().map(|d| (d, part)));
            drop(f);
            cloche.notify_all();
        }
    };
    // Un disque qui tourne n'a qu'une tête : lui demander plusieurs choses à la fois le ralentit.
    let fils = if racine.to_str().is_some_and(|r| r.as_bytes().get(1) == Some(&b':') && !espace::lire::tourne(&r[..2])) { std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6) } else { 1 };
    std::thread::scope(|s| {
        for _ in 1..fils {
            let _ = std::thread::Builder::new().stack_size(256 << 10).spawn_scoped(s, un);
        }
        un();
    });
    let (mut l, _, _, part, _) = trouve.into_inner().unwrap_or_else(|e| e.into_inner());
    l.serrer();
    // Tout est lu : pas 0,9999.
    (l, ou_en_est(if fini() { part.min(0.99) } else { 1.0 }))
}
/// `nom` commence-t-il par ce que la personne tape ? Comme l'Explorateur : majuscules et accents ne comptent pas.
pub fn commence(nom: &[u16], par: &[u16]) -> bool {
    nom.len() >= par.len() && unsafe { CompareStringEx(PCWSTR::null(), COMPARE_STRING_FLAGS(LINGUISTIC_IGNORECASE.0 | LINGUISTIC_IGNOREDIACRITIC.0), &nom[..par.len()], par, None, None, Some(LPARAM(0))) } == CSTR_EQUAL
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::liste::essais::Bac;
    #[test]
    fn les_mots() {
        let t = |m: &str, n: &str| Mots::de(m).trouve(n);
        assert!(t("ete PHOTO", "Photos d'Été.jpg") && t("*.jpg", "a.JPG") && t("img*2026*", "IMG_01_2026.png") && t("oeuf", "Œuf") && t("*", "x"));
        assert!(!t("ete hiver", "Été") && !t("*.jpg", "a.jpg.txt") && !t("img*", "mon img") && !t("a*a", "a"));
        assert!(Mots::de("  ").vide() && t("naïve", "NAIVE") && t("notes.txt*", "notes.txt"));
    }
    #[test]
    fn dans_les_sous_dossiers() {
        let b = Bac::new("chercher");
        for n in ["a/deux/Vacances été.jpg", "a/vacances.txt", "b/c/d/e/VACANCES.png", "b/autre.txt"] {
            b.fichier(n, b"1234");
        }
        std::fs::create_dir_all(b.0.join("b/vacances d'hiver")).unwrap();
        let non = AtomicBool::new(false);
        let (l, a) = chercher(&b.0, &Mots::de("vacances"), false, &non, &|_, _| {});
        let mut v: Vec<PathBuf> = (0..l.v.len() as u32).map(|i| l.chemin(i)).collect();
        v.sort();
        assert_eq!(v, ["a/deux/Vacances été.jpg", "a/vacances.txt", "b/c/d/e/VACANCES.png", "b/vacances d'hiver"].map(|x| b.0.join(x.replace('/', "\\"))));
        assert_eq!((a.dossiers, a.fermes, a.trop, a.part), (8, 0, false, 1.0));
        let (l, _) = chercher(&b.0, &Mots::de("vacances"), false, &AtomicBool::new(true), &|_, _| {});
        assert_eq!(l.v.len(), 0);
    }
    #[test]
    fn commence_par() {
        let c = |a: &str, b: &str| commence(&a.encode_utf16().collect::<Vec<_>>(), &b.encode_utf16().collect::<Vec<_>>());
        assert!(c("Élan.txt", "ela") && c("abc", "ABC") && !c("ab", "abc") && !c("zab", "ab"));
    }
}
