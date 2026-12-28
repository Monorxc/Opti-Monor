//! Tous les fichiers d'un disque, lus dossier par dossier : ce qui prend de la place, et où. Rien n'est écrit ni effacé ici.
//! La liste reste en mémoire le temps de s'en servir : environ 60 octets par fichier.
pub mod chercher;

use crate::pc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;

/// Un fichier ou un dossier.
#[derive(Clone, Copy, Debug, Default)]
struct Entree {
    /// La place prise sur le disque. Un dossier : tout ce qu'il contient.
    taille: u64,
    /// Où commence son nom, et sa longueur.
    nom: u32,
    long: u16,
    /// Le dossier où il est : son numéro dans `dossiers`.
    parent: u32,
    /// Sa dernière modification, en secondes depuis 1970.
    date: u32,
    /// Un dossier : son numéro dans `dossiers`. Un fichier : `FICHIER`.
    dossier: u32,
}
const FICHIER: u32 = u32::MAX;
#[derive(Clone, Copy, Debug, Default)]
struct Dossier {
    entree: u32,
    /// Ce qu'il contient : ses entrées se suivent.
    premier: u32,
    nombre: u32,
    /// Tous les fichiers dessous.
    fichiers: u32,
    ferme: bool,
}
pub struct Arbre {
    /// « C:\ »
    pub racine: String,
    noms: Vec<u8>,
    entrees: Vec<Entree>,
    dossiers: Vec<Dossier>,
    /// Quand il a été lu.
    pub date: i64,
}
/// Un fichier ou un dossier, prêt à montrer.
#[derive(Clone, Debug, PartialEq)]
pub struct Objet {
    pub nom: String,
    pub chemin: String,
    pub taille: u64,
    /// En secondes depuis 1970, à l'heure du PC.
    pub date: i64,
    /// Un dossier : son numéro, et combien de fichiers dessous.
    pub dossier: Option<(u32, u32)>,
    /// Windows ne l'a pas laissé lire.
    pub ferme: bool,
}

// ------------------------------------------------------------ La lecture ------

struct Vu {
    nom: String,
    taille: u64,
    date: u32,
    dossier: bool,
    /// Le numéro du fichier sur le disque : deux noms peuvent mener au même.
    id: i64,
}
fn etendu(chemin: &str) -> HSTRING {
    HSTRING::from(format!("\\\\?\\{chemin}"))
}
fn secondes(t: i64) -> u32 {
    (t / 10_000_000 - 11_644_473_600).clamp(0, u32::MAX as i64) as u32
}
/// Un raccourci vers un autre endroit : y entrer compterait deux fois. Un dossier en ligne n'est pas ouvert non plus : Windows irait le chercher sur Internet.
fn ailleurs(attributs: u32, marque: u32) -> bool {
    (attributs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && marque & 0x2000_0000 != 0) || attributs & FILE_ATTRIBUTE_RECALL_ON_OPEN.0 != 0
}
/// Ce qu'il y a dans un dossier. `None` : Windows ne le laisse pas lire.
fn lire(chemin: &str) -> Option<Vec<Vu>> {
    let mut v = vec![];
    unsafe {
        let h = CreateFileW(&etendu(chemin), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None).ok()?;
        // Aligné sur 8, comme Windows le demande.
        let mut o = vec![0u64; 8192];
        loop {
            if let Err(e) = GetFileInformationByHandleEx(h, FileIdBothDirectoryInfo, o.as_mut_ptr().cast(), (o.len() * 8) as u32) {
                let _ = CloseHandle(h);
                return match e.code() {
                    c if c == ERROR_NO_MORE_FILES.to_hresult() => Some(v),
                    c if c == ERROR_ACCESS_DENIED.to_hresult() => None,
                    // Une clé USB ou un disque réseau ne connaît pas toujours cette question.
                    _ => simple(chemin),
                };
            }
            let mut p = o.as_ptr().cast::<u8>();
            loop {
                let i = &*p.cast::<FILE_ID_BOTH_DIR_INFO>();
                let nom = std::slice::from_raw_parts(i.FileName.as_ptr(), i.FileNameLength as usize / 2);
                if nom != [46] && nom != [46, 46] {
                    let dossier = i.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                    let suivre = dossier && !ailleurs(i.FileAttributes, i.EaSize);
                    v.push(Vu { nom: String::from_utf16_lossy(nom), taille: if dossier { 0 } else { i.AllocationSize.max(0) as u64 }, date: secondes(i.LastWriteTime), dossier: suivre, id: i.FileId });
                }
                if i.NextEntryOffset == 0 {
                    break;
                }
                p = p.add(i.NextEntryOffset as usize);
            }
        }
    }
}
fn simple(chemin: &str) -> Option<Vec<Vu>> {
    use std::os::windows::fs::MetadataExt;
    let v = std::fs::read_dir(format!("\\\\?\\{chemin}")).ok()?.flatten().filter_map(|x| {
        let m = x.metadata().ok()?;
        let dossier = m.is_dir() && !m.is_symlink();
        Some(Vu { nom: x.file_name().to_string_lossy().into_owned(), taille: if m.is_dir() { 0 } else { m.len() }, date: secondes(m.last_write_time() as i64), dossier, id: 0 })
    });
    Some(v.collect())
}
/// Un disque qui tourne : sa tête ne peut être qu'à un endroit à la fois, lui demander douze choses en même temps le ralentit.
fn tourne(racine: &str) -> bool {
    const QUESTION: u32 = 0x002D_1400; // IOCTL_STORAGE_QUERY_PROPERTY
    let nom = HSTRING::from(format!("\\\\.\\{}", racine.trim_end_matches('\\')));
    unsafe {
        let Ok(h) = CreateFileW(&nom, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false };
        // Le temps de déplacement de la tête (7), question simple (0) ; la réponse : une version, une taille, puis oui ou non.
        let (q, mut r, mut n) = ([7u32, 0, 0], [0u32; 3], 0u32);
        let ok = DeviceIoControl(h, QUESTION, Some(q.as_ptr().cast()), 12, Some(r.as_mut_ptr().cast()), 12, Some(&mut n), None).is_ok();
        let _ = CloseHandle(h);
        ok && n >= 9 && r[2] & 0xFF != 0
    }
}

struct Chantier {
    a: Arbre,
    /// Les dossiers pas encore lus.
    reste: Vec<(u32, String)>,
    /// Combien sont en train d'être lus.
    en_cours: usize,
    /// Dans le dossier de Windows, beaucoup de fichiers ont deux noms : le numéro du fichier, si le nom est celui du magasin, et son entrée.
    doubles: Vec<(i64, bool, u32)>,
}
/// Lit tout un disque. `dire` reçoit le nombre de fichiers vus, quatre fois par seconde ; `arret` l'interrompt.
pub fn parcourir(racine: &str, arret: &AtomicBool, dire: &dyn Fn(u64)) -> Option<Arbre> {
    let mut a = Arbre { racine: racine.into(), noms: vec![], entrees: vec![], dossiers: vec![Dossier::default()], date: crate::dates::ici() };
    a.ajouter(&Vu { nom: racine.trim_end_matches('\\').into(), taille: 0, date: 0, dossier: true, id: 0 }, 0, 0);
    let windows = pc::etendre("%SystemRoot%").to_lowercase() + "\\";
    let magasin = format!("{windows}winsxs\\");
    let chantier = Mutex::new(Chantier { a, reste: vec![(0, racine.into())], en_cours: 0, doubles: vec![] });
    let (reveil, vus) = (Condvar::new(), AtomicU64::new(0));
    let prendre = || chantier.lock().unwrap_or_else(PoisonError::into_inner);
    let ensemble = if tourne(racine) { 2 } else { std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 12) };
    let ouvrier = || loop {
        let (numero, chemin) = {
            let mut g = prendre();
            loop {
                if arret.load(Ordering::Relaxed) {
                    return reveil.notify_all();
                }
                if let Some(x) = g.reste.pop() {
                    g.en_cours += 1;
                    break x;
                }
                if g.en_cours == 0 {
                    return reveil.notify_all();
                }
                g = reveil.wait_timeout(g, Duration::from_millis(200)).unwrap_or_else(PoisonError::into_inner).0;
            }
        };
        let v = lire(&chemin);
        let bas = chemin.to_lowercase();
        let (dans_windows, du_magasin) = (bas.starts_with(&windows) || format!("{bas}\\") == windows, bas.starts_with(&magasin));
        let mut g = prendre();
        let premier = g.a.entrees.len() as u32;
        g.a.dossiers[numero as usize].premier = premier;
        match &v {
            None => g.a.dossiers[numero as usize].ferme = true,
            Some(v) => {
                vus.fetch_add(v.iter().filter(|x| !x.dossier).count() as u64, Ordering::Relaxed);
                g.a.dossiers[numero as usize].nombre = v.len() as u32;
                for x in v {
                    let n = g.a.entrees.len() as u32;
                    if x.dossier {
                        let d = g.a.dossiers.len() as u32;
                        g.a.dossiers.push(Dossier { entree: n, ..Default::default() });
                        g.a.ajouter(x, numero, d);
                        g.reste.push((d, format!("{}\\{}", chemin.trim_end_matches('\\'), x.nom)));
                    } else {
                        g.a.ajouter(x, numero, FICHIER);
                        if dans_windows && x.id != 0 {
                            g.doubles.push((x.id, du_magasin, n));
                        }
                    }
                }
            }
        }
        g.en_cours -= 1;
        reveil.notify_all();
    };
    std::thread::scope(|s| {
        let v: Vec<_> = (0..ensemble).map(|_| s.spawn(ouvrier)).collect();
        while v.iter().any(|x| !x.is_finished()) {
            dire(vus.load(Ordering::Relaxed));
            let g = prendre();
            let t = Instant::now();
            // Réveillé à chaque dossier : ne reparle qu'au bout d'un quart de seconde.
            let _g = reveil.wait_timeout_while(g, Duration::from_millis(250), |g| t.elapsed() < Duration::from_millis(250) && (g.en_cours > 0 || !g.reste.is_empty()));
        }
    });
    if arret.load(Ordering::Relaxed) {
        return None;
    }
    let mut c = chantier.into_inner().unwrap_or_else(PoisonError::into_inner);
    c.doubles.sort_unstable();
    for x in c.doubles.windows(2).filter(|x| x[0].0 == x[1].0) {
        c.a.entrees[x[1].2 as usize].taille = 0;
    }
    c.a.compter();
    Some(c.a)
}

impl Arbre {
    fn ajouter(&mut self, x: &Vu, parent: u32, dossier: u32) {
        let nom = self.noms.len() as u32;
        self.noms.extend_from_slice(x.nom.as_bytes());
        self.entrees.push(Entree { taille: x.taille, nom, long: x.nom.len() as u16, parent, date: x.date, dossier });
    }
    /// Un dossier est toujours rangé après celui qui le contient : en remontant, chacun est déjà complet.
    fn compter(&mut self) {
        for n in (0..self.dossiers.len()).rev() {
            let d = self.dossiers[n];
            let (mut taille, mut fichiers) = (0, 0);
            for e in &self.entrees[d.premier as usize..(d.premier + d.nombre) as usize] {
                taille += e.taille;
                fichiers += if e.dossier == FICHIER { 1 } else { self.dossiers[e.dossier as usize].fichiers };
            }
            self.dossiers[n].fichiers = fichiers;
            self.entrees[d.entree as usize].taille = taille;
        }
        self.noms.shrink_to_fit();
        self.entrees.shrink_to_fit();
        self.dossiers.shrink_to_fit();
    }
    fn nom(&self, e: &Entree) -> &str {
        std::str::from_utf8(&self.noms[e.nom as usize..e.nom as usize + e.long as usize]).unwrap_or_default()
    }
    /// « C:\ », « C:\Users ».
    pub fn chemin(&self, dossier: u32) -> String {
        let (mut v, mut d) = (vec![], dossier);
        while d != 0 {
            let e = &self.entrees[self.dossiers[d as usize].entree as usize];
            v.push(self.nom(e));
            d = e.parent;
        }
        v.push(self.racine.trim_end_matches('\\'));
        v.reverse();
        if v.len() == 1 { self.racine.clone() } else { v.join("\\") }
    }
    fn objet(&self, n: u32) -> Objet {
        let e = &self.entrees[n as usize];
        let nom = self.nom(e).to_string();
        let chemin = if e.dossier == FICHIER { format!("{}\\{nom}", self.chemin(e.parent).trim_end_matches('\\')) } else { self.chemin(e.dossier) };
        Objet { nom, chemin, taille: e.taille, date: e.date as i64, dossier: (e.dossier != FICHIER).then(|| (e.dossier, self.dossiers[e.dossier as usize].fichiers)), ferme: e.dossier != FICHIER && self.dossiers[e.dossier as usize].ferme }
    }
    /// Le dossier lui-même.
    pub fn dossier(&self, d: u32) -> Objet {
        self.objet(self.dossiers[d as usize].entree)
    }
    pub fn parent(&self, d: u32) -> u32 {
        self.entrees[self.dossiers[d as usize].entree as usize].parent
    }
    /// Combien de dossiers Windows n'a pas laissé lire.
    pub fn fermes(&self) -> usize {
        self.dossiers.iter().filter(|d| d.ferme).count()
    }
    /// Ce que contient ce dossier, le plus gros d'abord : `combien` au plus, puis le nombre et la taille de ce qui n'est pas montré. Passé les dix premiers, ce qui ne compte pas dans le total n'est pas montré non plus.
    pub fn dedans(&self, d: u32, combien: usize) -> (Vec<Objet>, usize, u64) {
        let d = self.dossiers[d as usize];
        let taille = |n: &u32| self.entrees[*n as usize].taille;
        let seuil = self.entrees[d.entree as usize].taille / 10_000;
        let mut v: Vec<u32> = (d.premier..d.premier + d.nombre).collect();
        v.sort_by_key(|n| std::cmp::Reverse(taille(n)));
        let visibles = v.iter().enumerate().take_while(|(i, n)| *i < combien && (*i < 10 || taille(n) > seuil)).count();
        let reste = v.split_off(visibles);
        (v.into_iter().map(|n| self.objet(n)).collect(), reste.len(), reste.iter().map(taille).sum())
    }
    /// Les plus gros fichiers de ce dossier, et de tout ce qu'il contient.
    pub fn plus_gros(&self, d: u32, combien: usize) -> Vec<Objet> {
        let mut dessous = vec![false; self.dossiers.len()];
        for n in d as usize..self.dossiers.len() {
            dessous[n] = n == d as usize || dessous[self.entrees[self.dossiers[n].entree as usize].parent as usize];
        }
        let mut v: Vec<u32> = (0..self.entrees.len() as u32).filter(|n| {
            let e = &self.entrees[*n as usize];
            e.dossier == FICHIER && e.taille > 0 && dessous[e.parent as usize]
        }).collect();
        let grand = |n: &u32| std::cmp::Reverse(self.entrees[*n as usize].taille);
        if v.len() > combien {
            v.select_nth_unstable_by_key(combien, grand);
            v.truncate(combien);
        }
        v.sort_by_key(grand);
        v.into_iter().map(|n| self.objet(n)).collect()
    }
    /// Le dossier de ce chemin, ou le plus proche qui existe encore : après une nouvelle lecture, on reste où on était.
    pub fn trouver(&self, chemin: &str) -> u32 {
        let mut d = 0;
        for m in chemin.split('\\').skip(1).filter(|m| !m.is_empty()) {
            let x = self.dossiers[d as usize];
            let Some(e) = self.entrees[x.premier as usize..(x.premier + x.nombre) as usize].iter().find(|e| e.dossier != FICHIER && self.nom(e).eq_ignore_ascii_case(m)) else { break };
            d = e.dossier;
        }
        d
    }
    pub fn compte(&self) -> (u64, u32) {
        (self.entrees[0].taille, self.dossiers[0].fichiers)
    }
    /// Ce qu'il occupe en mémoire.
    #[cfg(test)]
    pub fn poids(&self) -> usize {
        self.noms.len() + self.entrees.len() * size_of::<Entree>() + self.dossiers.len() * size_of::<Dossier>()
    }
}
/// Les disques du PC et les clés USB. Jamais un disque en ligne : il faudrait tout demander à Internet.
pub fn lecteurs() -> Vec<crate::disque::Lecteur> {
    crate::disque::tous_les_lecteurs()
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Un petit disque : un dossier, un fichier à deux noms, un raccourci vers un autre dossier.
    #[test]
    fn un_dossier() {
        let d = std::env::temp_dir().join(format!("opti-fichiers-{}", std::process::id()));
        std::fs::create_dir_all(d.join("a\\b")).unwrap();
        std::fs::create_dir_all(d.join("c")).unwrap();
        std::fs::write(d.join("a\\b\\gros.bin"), vec![1u8; 300_000]).unwrap();
        std::fs::write(d.join("a\\été.txt"), vec![1u8; 50_000]).unwrap();
        std::fs::write(d.join("c\\rien.txt"), "").unwrap();
        let racine = d.to_string_lossy().into_owned();
        let vus = AtomicU64::new(0);
        let a = parcourir(&racine, &AtomicBool::new(false), &|n| vus.store(n, Ordering::Relaxed)).unwrap();
        let _ = std::fs::remove_dir_all(&d);
        let (taille, fichiers) = a.compte();
        assert!(fichiers == 3 && (350_000..380_000).contains(&taille), "{fichiers} {taille}");
        let (v, reste, _) = a.dedans(0, 1);
        assert_eq!((v[0].nom.as_str(), v[0].dossier.unwrap().1, reste), ("a", 2, 1));
        let (n, _) = v[0].dossier.unwrap();
        assert_eq!(a.chemin(n), format!("{racine}\\a"));
        let gros: Vec<String> = a.plus_gros(n, 5).into_iter().map(|x| x.chemin).collect();
        assert_eq!(gros, [format!("{racine}\\a\\b\\gros.bin"), format!("{racine}\\a\\été.txt")]);
        assert_eq!((a.parent(n), a.fermes()), (0, 0));
        assert!(parcourir(&racine, &AtomicBool::new(true), &|_| ()).is_none(), "interrompu");
    }
    /// Les vrais disques. Lit seulement.
    #[test]
    #[ignore = "lit ce PC"]
    fn en_vrai() {
        for l in lecteurs() {
            let t = Instant::now();
            let a = parcourir(&l.racine, &AtomicBool::new(false), &|_| ()).unwrap();
            let s = t.elapsed().as_secs_f32();
            let (taille, n) = a.compte();
            println!("{} {s:.1} s, {n} fichiers, {} sur {} utilisés, {} fermés, {} en mémoire, tourne : {}", l.racine, pc::taille(taille), pc::taille(l.total - l.libre), a.fermes(), pc::taille(a.poids() as u64), tourne(&l.racine));
            let t = Instant::now();
            let _ = (a.dedans(0, 40), a.plus_gros(0, 40));
            println!("   les listes en {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
            for m in ["a", "batteries", "facture 2026", "été", "introuvable-ici"] {
                let t = Instant::now();
                let n = a.chercher(&chercher::mots(m), chercher::Genre::Tout, 60).1;
                println!("   « {m} » : {n} en {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
            }
        }
    }
}
