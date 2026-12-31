//! La lecture ordinaire : tout un disque, dossier par dossier. Rien n'est écrit ni effacé, et aucun droit n'est demandé.
use crate::arbre::{Arbre, Vu, EN_LIGNE, LIEN};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;

/// « C:\Users », tel que Windows accepte de l'ouvrir même au-delà de 260 caractères. Sans la fin qu'il attend : `ouvert` l'ajoute.
pub(crate) fn large(chemin: &str) -> Vec<u16> {
    format!("\\\\?\\{chemin}").encode_utf16().collect()
}
fn sous(dossier: &[u16], nom: &[u16]) -> Vec<u16> {
    let mut v = Vec::with_capacity(dossier.len() + nom.len() + 2);
    v.extend_from_slice(dossier);
    if v.last() != Some(&92) {
        v.push(92);
    }
    v.extend_from_slice(nom);
    v
}
/// Une date de Windows, en secondes depuis 1970.
pub(crate) fn secondes(t: i64) -> u32 {
    (t / 10_000_000 - 11_644_473_600).clamp(0, u32::MAX as i64) as u32
}
const EN_LIGNE_DOSSIER: u32 = FILE_ATTRIBUTE_RECALL_ON_OPEN.0;
const EN_LIGNE_FICHIER: u32 = FILE_ATTRIBUTE_RECALL_ON_OPEN.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0;
/// Le genre d'un nom, d'après ses attributs et sa marque : est-ce un dossier à lire, et que faut-il en retenir ?
/// - Une jonction ou un lien mène ailleurs : y entrer compterait deux fois, ou tournerait en rond.
/// - Un dossier en ligne n'est pas ouvert non plus : Windows irait le chercher sur Internet.
pub(crate) fn genre(attributs: u32, marque: u32) -> (bool, u8) {
    let dossier = attributs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    if attributs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && marque & 0x2000_0000 != 0 {
        return (false, LIEN);
    }
    if attributs & if dossier { EN_LIGNE_DOSSIER } else { EN_LIGNE_FICHIER } != 0 {
        return (false, EN_LIGNE);
    }
    (dossier, 0)
}

/// De quoi lire un dossier après l'autre sans redemander de mémoire.
pub(crate) struct Tampon {
    /// Aligné sur 8, comme Windows le demande.
    o: Vec<u64>,
    /// Les noms des dossiers vus, tels que Windows les écrit : un nom bizarre doit pouvoir être rouvert.
    noms: Vec<u16>,
    ou: Vec<(u32, u32)>,
}
impl Default for Tampon {
    fn default() -> Self {
        // 64 Ko : au-delà, rien de mesurable n'est gagné.
        Tampon { o: vec![0; 8192], noms: vec![], ou: vec![] }
    }
}
/// La vraie place d'un fichier que Windows a compressé (« CompactOS ») : le dossier annonce zéro.
fn vraie_place(dossier: &[u16], nom: &[u16]) -> u64 {
    let mut c = sous(dossier, nom);
    c.push(0);
    unsafe {
        let mut haut = 0;
        let bas = GetCompressedFileSizeW(PCWSTR(c.as_ptr()), Some(&mut haut));
        if bas == u32::MAX && GetLastError() != NO_ERROR { 0 } else { (haut as u64) << 32 | bas as u64 }
    }
}
/// Ce qu'il y a dans un dossier, ajouté à `v` et `noms`. Faux : Windows ne le laisse pas lire, ou pas jusqu'au bout.
pub(crate) fn lire(chemin: &[u16], t: &mut Tampon, v: &mut Vec<Vu>, noms: &mut Vec<u8>) -> bool {
    (t.noms.clear(), t.ou.clear());
    let mut c = chemin.to_vec();
    c.push(0);
    unsafe {
        let Ok(h) = CreateFileW(PCWSTR(c.as_ptr()), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) else { return false };
        let h = Owned::new(h);
        loop {
            if let Err(e) = GetFileInformationByHandleEx(*h, FileIdBothDirectoryInfo, t.o.as_mut_ptr().cast(), (t.o.len() * 8) as u32) {
                return match e.code() {
                    c if c == ERROR_NO_MORE_FILES.to_hresult() => true,
                    // Une clé USB ou un disque réseau ne connaît pas toujours cette question.
                    c if c != ERROR_ACCESS_DENIED.to_hresult() && v.is_empty() => simple(chemin, t, v, noms),
                    _ => false,
                };
            }
            let mut p = t.o.as_ptr().cast::<u8>();
            loop {
                let i = &*p.cast::<FILE_ID_BOTH_DIR_INFO>();
                let nom = std::slice::from_raw_parts(i.FileName.as_ptr(), i.FileNameLength as usize / 2);
                if nom != [46] && nom != [46, 46] {
                    // Pour un nom qui mène ailleurs, `EaSize` est la marque : c'est écrit ainsi dans la documentation de Windows.
                    let (dossier, marques) = genre(i.FileAttributes, i.EaSize);
                    let mut taille = if i.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 { 0 } else { i.AllocationSize.max(0) as u64 };
                    // Un petit fichier tient dans la table du disque : zéro est alors juste.
                    if taille == 0 && i.EndOfFile > 1024 && !dossier && marques == 0 {
                        taille = vraie_place(chemin, nom);
                    }
                    let long = if i.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 { 0 } else { i.EndOfFile.max(0) as u64 };
                    ajouter(nom, Vu { taille, contenu: long.max(taille), marques, date: secondes(i.LastWriteTime), dossier, id: if i.FileId == -1 { 0 } else { i.FileId }, ..Default::default() }, v, noms);
                    if dossier {
                        t.ou.push((t.noms.len() as u32, nom.len() as u32));
                        t.noms.extend_from_slice(nom);
                    }
                }
                if i.NextEntryOffset == 0 {
                    break;
                }
                p = p.add(i.NextEntryOffset as usize);
            }
        }
    }
}
fn ajouter(nom: &[u16], mut x: Vu, v: &mut Vec<Vu>, noms: &mut Vec<u8>) {
    x.nom = noms.len() as u32;
    if nom.iter().all(|c| *c < 128) {
        noms.extend(nom.iter().map(|c| *c as u8));
    } else {
        noms.extend_from_slice(String::from_utf16_lossy(nom).as_bytes());
    }
    x.long = (noms.len() - x.nom as usize) as u16;
    v.push(x);
}
fn simple(chemin: &[u16], t: &mut Tampon, v: &mut Vec<Vu>, noms: &mut Vec<u8>) -> bool {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::MetadataExt;
    let Ok(d) = std::fs::read_dir(std::ffi::OsString::from_wide(chemin)) else { return false };
    // Un nom qui ne se lit pas manque à la carte : le dossier est alors dit « pas lu jusqu'au bout ».
    let mut entier = true;
    for x in d {
        let Some((x, m)) = x.ok().and_then(|x| x.metadata().ok().map(|m| (x, m))) else {
            entier = false;
            continue;
        };
        let nom: Vec<u16> = x.file_name().encode_wide().collect();
        let (dossier, marques) = genre(m.file_attributes(), if m.is_symlink() { 0x2000_0000 } else { 0 });
        let taille = if m.is_dir() || marques != 0 { 0 } else { m.len() };
        ajouter(&nom, Vu { taille, contenu: if m.is_dir() { 0 } else { m.len() }, marques, date: secondes(m.last_write_time() as i64), dossier, ..Default::default() }, v, noms);
        if dossier {
            t.ou.push((t.noms.len() as u32, nom.len() as u32));
            t.noms.extend_from_slice(&nom);
        }
    }
    entier
}
/// Le numéro de ce fichier sur le disque. `Err(true)` : il n'existe plus. `Err(false)` : Windows ne le dit pas.
pub(crate) fn numero(chemin: &str) -> std::result::Result<i64, bool> {
    let mut c = large(chemin);
    c.push(0);
    unsafe {
        let h = CreateFileW(PCWSTR(c.as_ptr()), FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None).map_err(|e| absent(e.code()))?;
        let h = Owned::new(h);
        let mut i = BY_HANDLE_FILE_INFORMATION::default();
        GetFileInformationByHandle(*h, &mut i).map_err(|_| false)?;
        Ok(((i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64) as i64)
    }
}
fn absent(e: HRESULT) -> bool {
    e == ERROR_FILE_NOT_FOUND.to_hresult() || e == ERROR_PATH_NOT_FOUND.to_hresult()
}
/// Rien à cet endroit. Un refus de Windows n'est pas une absence.
pub(crate) fn disparu(chemin: &str) -> bool {
    numero(chemin) == Err(true)
}
/// Un fichier seul : la place qu'il prend, et la longueur de son contenu.
pub(crate) fn un_fichier(chemin: &str) -> Option<(u64, u64)> {
    let mut c = large(chemin);
    c.push(0);
    unsafe {
        let h = CreateFileW(PCWSTR(c.as_ptr()), FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT, None).ok()?;
        let h = Owned::new(h);
        let mut i = FILE_STANDARD_INFO::default();
        GetFileInformationByHandleEx(*h, FileStandardInfo, (&raw mut i).cast(), size_of_val(&i) as u32).ok()?;
        let (place, long) = (i.AllocationSize.max(0) as u64, i.EndOfFile.max(0) as u64);
        let place = if place == 0 && long > 1024 {
            let (dossier, nom) = c.split_at(c.iter().rposition(|x| *x == 92)?);
            vraie_place(dossier, &nom[1..nom.len() - 1])
        } else {
            place
        };
        Some((place, long.max(place)))
    }
}
/// Un disque qui tourne : sa tête ne peut être qu'à un endroit à la fois, lui demander douze choses en même temps le ralentit.
pub fn tourne(racine: &str) -> bool {
    const QUESTION: u32 = 0x002D_1400; // IOCTL_STORAGE_QUERY_PROPERTY
    let nom = HSTRING::from(format!("\\\\.\\{}", racine.trim_end_matches('\\')));
    unsafe {
        let Ok(h) = CreateFileW(&nom, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false };
        let h = Owned::new(h);
        // Le temps de déplacement de la tête (7), question simple (0) ; la réponse : une version, une taille, puis oui ou non.
        let (q, mut r, mut n) = ([7u32, 0, 0], [0u32; 3], 0u32);
        let ok = DeviceIoControl(*h, QUESTION, Some(q.as_ptr().cast()), 12, Some(r.as_mut_ptr().cast()), 12, Some(&mut n), None).is_ok();
        ok && n >= 9 && r[2] & 0xFF != 0
    }
}
/// Un fichier peut-il y avoir plusieurs noms ? Sinon, son numéro ne veut rien dire.
pub(crate) fn plusieurs_noms(racine: &str) -> bool {
    let (r, mut f) = (HSTRING::from(format!("{}\\", racine.get(..2).unwrap_or(racine))), 0);
    unsafe { GetVolumeInformationW(&r, None, None, None, Some(&mut f), None).is_ok() && f & FILE_SUPPORTS_HARD_LINKS != 0 }
}
const FILE_SUPPORTS_HARD_LINKS: u32 = 0x0040_0000;
/// Ce que prend un disque, selon Windows : utilisé, libre, total.
pub fn place(racine: &str) -> Option<(u64, u64, u64)> {
    let (mut libre, mut total) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(racine), None, Some(&mut total), Some(&mut libre)).ok()? };
    Some((total.saturating_sub(libre), libre, total))
}
/// Un disque a toujours besoin d'un peu de place pour se ranger lui-même. Au-delà, quelque chose manque à ce qui a été lu.
pub fn ecart_normal(ecart: u64, utilise: u64) -> bool {
    ecart <= (utilise / 50).min(8 << 30) + (1 << 30)
}

struct Chantier {
    a: Arbre,
    /// Le numéro de chaque entrée sur le disque.
    ids: Vec<i64>,
    /// Les dossiers pas encore lus.
    reste: Vec<(u32, Vec<u16>)>,
    /// Combien sont en train d'être lus.
    en_cours: usize,
}
/// La lecture d'un disque. Elle se partage entre celui qui lit (`faire`) et celui qui montre (`voir`) : l'arbre est juste à tout moment, seulement incomplet.
pub struct Lecture {
    pub racine: String,
    chantier: Mutex<Chantier>,
    reveil: Condvar,
    arret: Arc<AtomicBool>,
    vus: AtomicU64,
    contenu: AtomicU64,
    /// Sur ce disque, le numéro d'un fichier le désigne vraiment.
    numeros: bool,
}
impl Lecture {
    pub fn new(racine: &str) -> Lecture {
        Lecture::avec(racine, Arc::default())
    }
    /// Pareil, avec de quoi l'arrêter gardé par celui qui la demande.
    pub fn avec(racine: &str, arret: Arc<AtomicBool>) -> Lecture {
        let a = Arbre::vide(racine);
        Lecture { racine: racine.into(), chantier: Mutex::new(Chantier { ids: vec![0], a, reste: vec![(0, large(racine))], en_cours: 0 }), reveil: Condvar::new(), arret, vus: AtomicU64::new(0), contenu: AtomicU64::new(0), numeros: plusieurs_noms(racine) }
    }
    fn prendre(&self) -> MutexGuard<'_, Chantier> {
        self.chantier.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn arreter(&self) {
        self.arret.store(true, Ordering::Relaxed);
        self.reveil.notify_all();
    }
    /// Combien de fichiers ont été vus.
    pub fn vus(&self) -> u64 {
        self.vus.load(Ordering::Relaxed)
    }
    /// La longueur de tout ce qui a été vu, chaque nom compté : c'est ainsi que la Corbeille compte. Jamais moins que la place prise.
    pub fn contenu(&self) -> u64 {
        self.contenu.load(Ordering::Relaxed)
    }
    /// Ce qui a été lu jusqu'ici. La lecture attend pendant ce temps : ne faire qu'y regarder.
    pub fn voir<R>(&self, f: impl FnOnce(&Arbre) -> R) -> R {
        f(&self.prendre().a)
    }
    /// Lit tout. `None` : interrompue.
    pub fn faire(&self) -> Option<Arbre> {
        let ensemble = if tourne(&self.racine) { 2 } else { std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 12) };
        std::thread::scope(|s| {
            for _ in 0..ensemble {
                s.spawn(|| self.ouvrier());
            }
        });
        if self.arret.load(Ordering::Relaxed) {
            return None;
        }
        let mut g = self.prendre();
        let mut a = std::mem::replace(&mut g.a, Arbre::vide(&self.racine));
        let ids = std::mem::take(&mut g.ids);
        drop(g);
        if self.numeros {
            let magasin = std::env::var("SystemRoot").ok().and_then(|w| a.exact(&format!("{w}\\WinSxS"))).filter(|m| *m != 0);
            a.dedoubler(&ids, magasin);
        }
        a.finir();
        Some(a)
    }
    fn ouvrier(&self) {
        let (mut t, mut v, mut noms, mut neufs) = (Tampon::default(), vec![], vec![], vec![]);
        let mut fini = false;
        loop {
            let (numero, chemin) = {
                let mut g = self.prendre();
                g.en_cours -= std::mem::take(&mut fini) as usize;
                loop {
                    if self.arret.load(Ordering::Relaxed) || (g.reste.is_empty() && g.en_cours == 0) {
                        return self.reveil.notify_all();
                    }
                    if let Some(x) = g.reste.pop() {
                        g.en_cours += 1;
                        break x;
                    }
                    g = self.reveil.wait_timeout(g, Duration::from_millis(200)).unwrap_or_else(PoisonError::into_inner).0;
                }
            };
            fini = true;
            (v.clear(), noms.clear(), neufs.clear());
            let ouvert = lire(&chemin, &mut t, &mut v, &mut noms);
            if !self.numeros {
                v.iter_mut().for_each(|x| x.id = 0);
            }
            self.contenu.fetch_add(v.iter().fold(0, |n, x| n.saturating_add(x.contenu)), Ordering::Relaxed);
            let mut g = self.prendre();
            let g = &mut *g;
            let (taille, fichiers) = g.a.remplir(numero, &v, &noms, &mut neufs);
            g.a.monter(numero, taille, fichiers);
            g.a.dossiers[numero as usize].ferme = !ouvert as u32;
            g.ids.extend(v.iter().map(|x| x.id));
            self.vus.fetch_add(fichiers as u64, Ordering::Relaxed);
            // Le dernier trouvé est lu le premier : le tas de ceux qui attendent reste petit.
            for (x, (ou, long)) in neufs.iter().zip(&t.ou) {
                g.reste.push((x.0, sous(&chemin, &t.noms[*ou as usize..(*ou + *long) as usize])));
            }
            match neufs.len() {
                0 | 1 => {}
                _ => self.reveil.notify_all(),
            }
        }
    }
}
/// Tout d'un coup, sans rien montrer pendant.
pub fn parcourir(racine: &str) -> Option<Arbre> {
    Lecture::new(racine).faire()
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::arbre::DOUBLE;
    use crate::chercher;
    use std::path::PathBuf;
    use std::time::Instant;
    /// Un dossier à part, effacé à la fin. Il est fait ici, et ne contient que ce que l'essai y met.
    pub(crate) struct Bac(pub PathBuf);
    impl Bac {
        pub fn new(nom: &str) -> Bac {
            let d = std::env::temp_dir().join(format!("opti-espace-{nom}-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            Bac(d)
        }
        pub fn ecrire(&self, nom: &str, combien: usize) {
            let f = self.0.join(nom);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, vec![1u8; combien]).unwrap();
        }
        pub fn racine(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
    }
    impl Drop for Bac {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn un_dossier() {
        let b = Bac::new("lire");
        b.ecrire("a\\b\\gros.bin", 300_000);
        b.ecrire("a\\été.txt", 50_000);
        b.ecrire("c\\rien.txt", 0);
        let racine = b.racine();
        let a = parcourir(&racine).unwrap();
        let (taille, fichiers) = a.compte();
        assert!(fichiers == 3 && (350_000..380_000).contains(&taille), "{fichiers} {taille}");
        let (v, reste, _) = a.dedans(0, 1);
        assert_eq!((v[0].nom.as_str(), v[0].dossier.unwrap().1, reste), ("a", 2, 1));
        let (n, _) = v[0].dossier.unwrap();
        assert_eq!(a.chemin(n), format!("{racine}\\a"));
        let gros: Vec<String> = a.plus_gros(n, 5).into_iter().map(|x| x.chemin).collect();
        assert_eq!(gros, [format!("{racine}\\a\\b\\gros.bin"), format!("{racine}\\a\\été.txt")]);
        assert_eq!((a.parent(n), a.fermes()), (0, 0));
        assert_eq!((a.exact(&format!("{racine}\\A\\B")), a.exact(&format!("{racine}\\a\\z"))), (Some(a.trouver(&format!("{racine}\\a\\b"))), None));
        let l = Lecture::new(&racine);
        l.arreter();
        assert!(l.faire().is_none(), "interrompue");
    }
    /// Un deuxième nom ne compte pas deux fois, une jonction n'est pas suivie, un fichier à trous ne compte que ce qu'il prend.
    #[test]
    fn les_pieges() {
        let b = Bac::new("pieges");
        b.ecrire("vrai\\profond\\film.bin", 1 << 20);
        std::fs::hard_link(b.0.join("vrai\\profond\\film.bin"), b.0.join("vrai\\film.bin")).unwrap();
        let dit = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(b.0.join("retour")).arg(&b.0).output().unwrap();
        assert!(dit.status.success(), "la jonction");
        let trous = b.0.join("trous.bin");
        std::fs::write(&trous, "x").unwrap();
        let ok = std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&trous).output().unwrap().status.success();
        std::fs::File::options().write(true).open(&trous).unwrap().set_len(50 << 20).unwrap();
        let a = parcourir(&b.racine()).unwrap();
        // La jonction d'abord : sinon, l'effacement du bac passerait par elle.
        std::fs::remove_dir(b.0.join("retour")).unwrap();
        let (v, _, _) = a.dedans(0, 10);
        let un = |n: &str| v.iter().find(|x| x.nom == n).unwrap().clone();
        assert!(un("retour").lien && un("retour").dossier.is_none() && un("retour").taille == 0);
        assert_eq!(un("vrai").taille, 1 << 20, "deux noms, une seule place");
        let (dans, _, _) = a.dedans(un("vrai").dossier.unwrap().0, 10);
        assert!(dans[0].nom == "film.bin" && !dans[0].double && dans[1].taille == 0, "au nom le moins profond : {dans:?}");
        assert!(!ok || un("trous.bin").taille < 1 << 20, "{}", un("trous.bin").taille);
    }
    /// Pendant la lecture, ce qui est montré est toujours juste : le total est la somme de ce qui a été vu.
    #[test]
    fn pendant() {
        let b = Bac::new("pendant");
        for i in 0..60 {
            b.ecrire(&format!("d{}\\s{i}\\f.bin", i % 7), 9000);
        }
        let l = Lecture::new(&b.racine());
        let fin = AtomicBool::new(false);
        let a = std::thread::scope(|s| {
            let v = s.spawn(|| {
                while !fin.load(Ordering::Relaxed) {
                    l.voir(|a| {
                        let mut c = a.clone();
                        c.compter();
                        assert_eq!(c.compte(), a.compte());
                    });
                }
            });
            let a = l.faire().unwrap();
            fin.store(true, Ordering::Relaxed);
            v.join().unwrap();
            a
        });
        assert_eq!((a.compte().1, l.vus()), (60, 60));
    }
    /// Après un changement sur le disque, seul le dossier touché est relu ; le reste garde sa place.
    #[test]
    fn relire_un_dossier() {
        let b = Bac::new("relire");
        b.ecrire("a\\garde\\1.bin", 100_000);
        b.ecrire("a\\part\\dessous\\2.bin", 200_000);
        b.ecrire("a\\3.bin", 30_000);
        let mut a = parcourir(&b.racine()).unwrap();
        let d = a.exact(&format!("{}\\a", b.racine())).unwrap();
        std::fs::remove_dir_all(b.0.join("a\\part")).unwrap();
        std::fs::remove_file(b.0.join("a\\3.bin")).unwrap();
        b.ecrire("a\\neuf\\fond\\4.bin", 400_000);
        let va = AtomicBool::new(false);
        assert!(a.rafraichir(d, &va));
        let d = a.exact(&format!("{}\\a", b.racine())).unwrap();
        let neuf = parcourir(&b.racine()).unwrap();
        assert_eq!(a.compte(), neuf.compte());
        assert_eq!(a.dossier(a.exact(&format!("{}\\a\\garde", b.racine())).unwrap()).dossier.unwrap().1, 1);
        assert_eq!(a.chemin(a.exact(&format!("{}\\a\\neuf\\fond", b.racine())).unwrap()), format!("{}\\a\\neuf\\fond", b.racine()));
        assert_eq!(a.plus_gros(0, 9).len(), 2);
        assert!(a.exact(&format!("{}\\a\\part", b.racine())).is_none() && a.chercher(&chercher::mots("2.bin"), chercher::Genre::Tout, 9).1 == 0);
        // Et une deuxième fois, sans que rien n'ait bougé.
        assert!(a.rafraichir(d, &va));
        assert_eq!(a.compte(), neuf.compte());
    }
    /// Ce qui trompait la relecture : un dossier effacé puis refait sous le même nom, un fichier à deux noms dont le premier s'en va, et ce qui est parti qui restait en mémoire.
    #[test]
    fn relire_sans_se_tromper() {
        let b = Bac::new("tromper");
        let (r, va) = (b.racine(), AtomicBool::new(false));
        b.ecrire("x\\part\\1.bin", 100_000);
        b.ecrire("x\\refait\\vieux.bin", 5_000_000);
        b.ecrire("x\\n1.bin", 300_000);
        b.ecrire("x\\y\\seul.bin", 70_000);
        std::fs::hard_link(b.0.join("x\\n1.bin"), b.0.join("x\\y\\n2.bin")).unwrap();
        let mut a = parcourir(&r).unwrap();
        let relu = |a: &mut Arbre| {
            let x = a.exact(&format!("{r}\\x")).unwrap();
            assert!(a.rafraichir(x, &va));
            let vrai = parcourir(&r).unwrap();
            assert_eq!((a.compte(), a.nombre(), a.combien()), (vrai.compte(), vrai.nombre(), vrai.combien()));
            let tous = |a: &Arbre| a.plus_gros(0, 99).into_iter().map(|o| (o.taille, o.chemin, o.double)).collect::<Vec<_>>();
            assert_eq!(tous(a), tous(&vrai));
        };
        std::fs::remove_dir_all(b.0.join("x\\part")).unwrap();
        std::fs::remove_dir_all(b.0.join("x\\refait")).unwrap();
        b.ecrire("x\\refait\\neuf.bin", 1000);
        // Le nom qui portait la place s'en va : elle passe à l'autre, dans un dossier qui n'est pas relu.
        std::fs::remove_file(b.0.join("x\\n1.bin")).unwrap();
        relu(&mut a);
        // Il revient : un seul des deux la porte.
        std::fs::hard_link(b.0.join("x\\y\\n2.bin"), b.0.join("x\\n1.bin")).unwrap();
        relu(&mut a);
        // Relire cent fois ne fait rien grossir.
        let poids = a.poids();
        for _ in 0..100 {
            relu(&mut a);
        }
        assert_eq!(a.poids(), poids);
        // Le dossier relu n'est plus là lui-même.
        let y = a.exact(&format!("{r}\\x\\y")).unwrap();
        std::fs::remove_dir_all(b.0.join("x\\y")).unwrap();
        assert!(a.rafraichir(y, &va));
        assert_eq!((a.compte(), a.exact(&format!("{r}\\x\\y"))), (parcourir(&r).unwrap().compte(), None));
        // Arrêté en route : il le dit.
        b.ecrire("x\\encore\\1.bin", 10);
        assert!(!a.rafraichir(a.exact(&format!("{r}\\x")).unwrap(), &AtomicBool::new(true)));
    }
    /// Deux choses jetées de deux dossiers, dans une fausse Corbeille : la carte suit, et le total ne bouge pas.
    #[test]
    fn apres_la_corbeille() {
        let b = Bac::new("apres");
        let r = b.racine();
        for (n, k) in [("a\\1.bin", 90_000), ("b\\c\\2.bin", 80_000), ("b\\c\\d\\3.bin", 70_000), ("reste.bin", 5000), ("$Recycle.Bin\\S-1\\vieux.bin", 6000)] {
            b.ecrire(n, k);
        }
        let mut a = parcourir(&r).unwrap();
        let avant = a.compte();
        std::fs::rename(b.0.join("a\\1.bin"), b.0.join("$Recycle.Bin\\S-1\\$R1.bin")).unwrap();
        std::fs::rename(b.0.join("b\\c"), b.0.join("$Recycle.Bin\\S-1\\$R2")).unwrap();
        // Le deuxième est dans un dossier qui n'existe plus.
        assert!(a.apres_corbeille(&[format!("{r}\\a"), format!("{r}\\b\\c")], &AtomicBool::new(false)));
        assert_eq!((a.compte(), a.nombre()), (avant, parcourir(&r).unwrap().nombre()));
        assert_eq!((a.exact(&format!("{r}\\b\\c")), a.dossier(a.exact(&format!("{r}\\a")).unwrap()).taille), (None, 0));
    }
    /// Les droits retirés d'un dossier : il est dit fermé, et ce qui en était connu reste.
    #[test]
    fn dossier_ferme() {
        let b = Bac::new("ferme");
        b.ecrire("d\\f.bin", 40_000);
        let mut a = parcourir(&b.racine()).unwrap();
        let d = b.0.join("d");
        let icacls = |v: &[&str]| std::process::Command::new("icacls").arg(&d).args(v).output().unwrap().status.success();
        if !icacls(&["/deny", "*S-1-1-0:(RD)"]) {
            return;
        }
        let neuf = parcourir(&b.racine()).unwrap();
        let garde = a.rafraichir(1, &AtomicBool::new(false));
        icacls(&["/remove:d", "*S-1-1-0"]);
        assert_eq!((neuf.fermes(), garde, a.compte().1), (1, true, 1));
    }
    /// D'un programme à l'autre : le même, et jamais un fichier abîmé.
    #[test]
    fn passer() {
        let a = Arbre::inventer("C:\\", &[("a\\b\\é.bin", 100_000), ("a\\d.bin", 5000), ("e.bin", 77)]);
        let mut o = vec![];
        a.ecrire(&mut o).unwrap();
        let reprendre = |o: &[u8]| Arbre::reprendre(&mut &*o);
        let c = reprendre(&o).unwrap();
        assert_eq!((c.compte(), c.dedans(0, 9), &c.racine), (a.compte(), a.dedans(0, 9), &a.racine));
        assert!(reprendre(&o[..o.len() - 1]).is_err());
        // Chaque octet changé, puis des milliers de fois deux au hasard : refusé, ou sans danger pour tout ce qui s'en sert.
        let servir = |c: Arbre| {
            let _ = (c.dedans(0, 9), c.plus_gros(0, 9), c.chercher(&chercher::mots("e"), chercher::Genre::Tout, 9), c.fermes());
            let _ = (0..c.combien()).map(|d| (c.chemin(d), c.fil(d), crate::carte::Carte::new(&c, d, crate::carte::Cadre::de(900.0, 500.0), None).cases.len())).count();
        };
        for i in 0..o.len() {
            let mut x = o.clone();
            x[i] ^= 0xFF;
            let _ = reprendre(&x).map(servir);
        }
        let mut n = 99u64;
        for _ in 0..20_000 {
            let mut x = o.clone();
            for _ in 0..2 {
                n ^= n << 13;
                n ^= n >> 7;
                n ^= n << 17;
                let i = n as usize % x.len();
                x[i] = (n >> 32) as u8;
            }
            let _ = reprendre(&x).map(servir);
        }
        // Ce qu'un programme malveillant y mettrait : un nom qui sort du dossier, un total faux, une entrée comptée deux fois, un autre disque.
        let change = |f: &dyn Fn(&mut Arbre)| {
            let mut c = a.clone();
            f(&mut c);
            let mut o = vec![];
            c.ecrire(&mut o).unwrap();
            reprendre(&o).is_ok()
        };
        assert!(change(&|_| ()));
        assert!(!change(&|c| *c.noms.iter_mut().find(|x| **x == b'd').unwrap() = b'\\'));
        assert!(!change(&|c| c.entrees[0].taille += 1));
        assert!(!change(&|c| c.dossiers[0].fichiers += 1));
        assert!(!change(&|c| c.dossiers[2] = c.dossiers[1]));
        assert!(!change(&|c| c.dossiers[1].nombre -= 1));
        assert!(!change(&|c| c.racine = "\\\\x".into()));
        assert!(!change(&|c| c.racine = "D:\\".into()));
        // Un en-tête qui annonce des milliards d'entrées : refusé sans prendre leur place en mémoire.
        let mut x = o.clone();
        x[24..32].copy_from_slice(&4_000_000_000u64.to_le_bytes());
        x[32..40].copy_from_slice(&4_000_000_000u64.to_le_bytes());
        assert!(reprendre(&x).is_err());
        // Refusé dès l'en-tête : la suite n'est même pas attendue.
        struct Lu<'a>(&'a [u8], usize);
        impl std::io::Read for Lu<'_> {
            fn read(&mut self, v: &mut [u8]) -> std::io::Result<usize> {
                let n = self.0.read(v)?;
                self.1 += n;
                Ok(n)
            }
        }
        let essai = |noms: u64, entrees: u64| {
            let mut x = o.clone();
            x[16..24].copy_from_slice(&noms.to_le_bytes());
            x[24..32].copy_from_slice(&entrees.to_le_bytes());
            let mut l = Lu(&x, 0);
            assert!(Arbre::reprendre(&mut l).is_err());
            l.1
        };
        assert_eq!([essai(100, 4_000_000_000), essai(100, (1 << 26) + 1), essai(6 * 765 + 1, 6), essai(u64::MAX, 6)], [56; 4]);
        assert!(essai(100, 1 << 26) > 56 && c.table && !a.table);
    }
    /// Les vrais disques. Lit seulement, et n'écrit aucun nom.
    #[test]
    #[ignore = "lit ce PC"]
    fn en_vrai() {
        for l in ["C:\\", "D:\\", "E:\\", "F:\\"] {
            let Some((utilise, _, _)) = place(l) else { continue };
            let t = Instant::now();
            let x = Lecture::new(l);
            let mut a = std::thread::scope(|s| {
                let f = s.spawn(|| x.faire().unwrap());
                let mut plus = 0f32;
                while !f.is_finished() {
                    std::thread::sleep(Duration::from_millis(100));
                    let t = Instant::now();
                    x.voir(|a| crate::carte::Carte::new(a, 0, crate::carte::Cadre::de(1000.0, 600.0), Some(crate::carte::Autour { utilise, libre: 0, en_cours: true })));
                    plus = plus.max(t.elapsed().as_secs_f32() * 1000.0);
                }
                println!("{l} la carte pendant la lecture : {plus:.1} ms au plus");
                f.join().unwrap()
            });
            let s = t.elapsed().as_secs_f32();
            let (taille, n) = a.compte();
            println!("{l} {s:.2} s, {n} fichiers, {:.1} sur {:.1} Go utilisés, écart {:.2} Go, {} fermés, {} doubles, {:.0} Mo en mémoire", taille as f64 / 1e9, utilise as f64 / 1e9, (utilise as f64 - taille as f64) / 1e9, a.fermes(), a.entrees.iter().filter(|e| e.marques & DOUBLE != 0).count(), a.poids() as f64 / 1e6);
            let t = Instant::now();
            let _ = (a.dedans(0, 40), a.plus_gros(0, 40));
            println!("   les listes en {:.1} ms", t.elapsed().as_secs_f32() * 1000.0);
            let t = Instant::now();
            let c = crate::carte::Carte::new(&a, 0, crate::carte::Cadre::de(1000.0, 600.0), Some(crate::carte::Autour { utilise, libre: 0, en_cours: false }));
            println!("   la carte en {:.2} ms, {} rectangles", t.elapsed().as_secs_f32() * 1000.0, c.cases.len());
            let t = Instant::now();
            let _ = a.chercher(&chercher::mots("batteries"), chercher::Genre::Tout, 60);
            println!("   la recherche en {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
            let t = Instant::now();
            a.rafraichir(0, &AtomicBool::new(false));
            println!("   relire un dossier en {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
        }
    }
}
#[cfg(test)]
pub(crate) use essais::Bac;
