//! Le contenu d'un dossier : lu loin de la fenêtre, gardé serré (32 octets par élément, plus son nom), trié comme dans l'Explorateur.
use crate::chemins;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Storage::FileSystem::*;

pub const DOSSIER: u32 = FILE_ATTRIBUTE_DIRECTORY.0;
const CACHE: u32 = FILE_ATTRIBUTE_HIDDEN.0;
/// Notre propre marque, dans un attribut que Windows n'utilise pas : mène ailleurs (jonction ou lien).
const LIEN: u32 = 1 << 31;
/// Le contenu n'est que sur Internet : l'ouvrir le ferait venir.
pub const EN_LIGNE: u32 = FILE_ATTRIBUTE_RECALL_ON_OPEN.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Entree {
    nom: u32,
    long: u16,
    pub ext: u16,
    pub attributs: u32,
    /// Le dossier où il est, dans une recherche ; ou son chemin entier, dans l'accueil.
    ou: u32,
    pub taille: u64,
    /// Comme Windows l'écrit : des dixièmes de microseconde depuis 1601.
    pub date: i64,
}
impl Entree {
    pub fn dossier(&self) -> bool {
        self.attributs & DOSSIER != 0
    }
    pub fn cache(&self) -> bool {
        self.attributs & CACHE != 0
    }
    pub fn en_ligne(&self) -> bool {
        self.attributs & EN_LIGNE != 0
    }
    /// Un dossier avec une icône à lui : Windows le marque « lecture seule » ou « système ».
    pub fn habille(&self) -> bool {
        self.dossier() && self.attributs & (FILE_ATTRIBUTE_READONLY.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sorte {
    #[default]
    Dossier,
    Recherche,
    /// Chaque élément a son chemin à lui, et un nom à montrer.
    Accueil,
    /// Le nom et le dossier d'avant ; son vrai chemin est à part.
    Corbeille,
}
#[derive(Clone, Default)]
pub struct Liste {
    pub sorte: Sorte,
    noms: Vec<u8>,
    pub v: Vec<Entree>,
    /// Les fins de noms déjà vues, en minuscules. La première est vide.
    pub exts: Vec<Box<str>>,
    /// Pour un dossier : lui seul. Pour une recherche : tous ceux où quelque chose a été trouvé.
    pub dossiers: Vec<PathBuf>,
    /// Dans la Corbeille : où est vraiment chaque élément.
    vrais: Vec<PathBuf>,
}
impl Liste {
    pub fn de(dossier: &Path) -> Liste {
        Liste { exts: vec!["".into()], dossiers: vec![dossier.into()], ..Default::default() }
    }
    pub fn vide(sorte: Sorte) -> Liste {
        Liste { sorte, exts: vec!["".into()], ..Default::default() }
    }
    pub fn nom_brut(&self, i: u32) -> &OsStr {
        let e = &self.v[i as usize];
        // Écrit par `ajouter`, à partir d'un vrai nom.
        unsafe { OsStr::from_encoded_bytes_unchecked(&self.noms[e.nom as usize..e.nom as usize + e.long as usize]) }
    }
    pub fn nom(&self, i: u32) -> std::borrow::Cow<'_, str> {
        self.nom_brut(i).to_string_lossy()
    }
    pub fn ext(&self, i: u32) -> &str {
        &self.exts[self.v[i as usize].ext as usize]
    }
    pub fn chemin(&self, i: u32) -> PathBuf {
        if let Some(p) = self.vrais.get(i as usize) {
            return p.clone();
        }
        let d = &self.dossiers[self.v[i as usize].ou as usize];
        if self.sorte == Sorte::Accueil { d.clone() } else { d.join(self.nom_brut(i)) }
    }
    pub fn dossier_de(&self, i: u32) -> &Path {
        &self.dossiers[self.v[i as usize].ou as usize]
    }
    /// Ce qui a changé de place (`Some`) ou disparu (`None`), avec tout ce que cela contient. Personne ne change de rang ; rend ceux qui ne sont plus là.
    pub fn suivre(&mut self, partis: &HashMap<String, Option<PathBuf>>) -> Vec<bool> {
        let cles: Vec<String> = self.dossiers.iter().map(|d| chemins::cle(d)).collect();
        // Un dossier est parti avec le premier de ses parents qui l'est.
        let sort = |c: &str| c.match_indices('\\').map(|x| x.0).chain([c.len()]).find_map(|n| partis.get(&c[..n]).map(|v| (Path::new(&c[..n]).components().count(), v)));
        let mut perdus = vec![false; self.dossiers.len()];
        for (n, c) in cles.iter().enumerate() {
            match sort(c) {
                None => {}
                Some((_, None)) => perdus[n] = true,
                Some((k, Some(vers))) => {
                    let r: PathBuf = self.dossiers[n].components().skip(k).collect();
                    self.dossiers[n] = if r.as_os_str().is_empty() { vers.clone() } else { vers.join(r) };
                }
            }
        }
        (0..self.v.len()).map(|i| {
            let ou = self.v[i].ou as usize;
            if perdus[ou] {
                return true;
            }
            match partis.get(&format!("{}\\{}", cles[ou], self.nom(i as u32).to_lowercase())) {
                None => false,
                Some(None) => true,
                Some(Some(vers)) => {
                    if let (Some(d), Some(nom)) = (vers.parent(), vers.file_name()) {
                        self.dossiers.push(d.into());
                        let e = Entree { ou: self.dossiers.len() as u32 - 1, ..self.v[i] };
                        self.pousser(nom, e);
                        self.v.swap_remove(i);
                    }
                    false
                }
            }
        }).collect()
    }
    fn pousser(&mut self, nom: &OsStr, e: Entree) {
        let o = nom.as_encoded_bytes();
        let ext = if e.dossier() { 0 } else { self.numero_ext(nom) };
        self.v.push(Entree { nom: self.noms.len() as u32, long: o.len() as u16, ext, ..e });
        self.noms.extend_from_slice(o);
    }
    fn numero_ext(&mut self, nom: &OsStr) -> u16 {
        let s = nom.to_string_lossy();
        let Some(x) = s.rfind('.').map(|p| s[p + 1..].to_lowercase()).filter(|x| !x.is_empty() && x.len() <= 24) else { return 0 };
        // Celle d'avant, le plus souvent.
        if let Some(e) = self.v.last().filter(|e| *self.exts[e.ext as usize] == *x) {
            return e.ext;
        }
        match self.exts.iter().position(|e| **e == *x) {
            Some(p) => p as u16,
            // Un dossier de fichiers aux fins toutes différentes : les suivantes sont sans genre.
            None if self.exts.len() >= 4000 => 0,
            None => {
                self.exts.push(x.into());
                self.exts.len() as u16 - 1
            }
        }
    }
    pub fn ajouter(&mut self, nom: &[u16], attributs: u32, marque: u32, taille: u64, date: i64, ou: u32) {
        let lien = attributs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && marque & 0x2000_0000 != 0;
        let a = attributs & !LIEN | if lien { LIEN } else { 0 };
        self.pousser(&std::ffi::OsString::from_wide(nom), Entree { attributs: a, taille: if attributs & DOSSIER != 0 { 0 } else { taille }, date, ou, ..Default::default() });
    }
    /// Un raccourci de l'accueil : un nom à montrer, et l'endroit où il mène.
    pub fn raccourci(&mut self, nom: &str, chemin: PathBuf) {
        self.dossiers.push(chemin);
        self.pousser(OsStr::new(nom), Entree { attributs: DOSSIER, ou: self.dossiers.len() as u32 - 1, ..Default::default() });
    }
    /// Un élément de la Corbeille : `date` est celle où il a été jeté, et un dossier y a sa taille.
    #[allow(clippy::too_many_arguments)]
    pub fn jete(&mut self, nom: &OsStr, attributs: u32, marque: u32, taille: u64, date: i64, ou: u32, vrai: &Path) {
        let lien = attributs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && marque & 0x2000_0000 != 0;
        self.pousser(nom, Entree { attributs: attributs & !LIEN | if lien { LIEN } else { 0 }, taille, date, ou, ..Default::default() });
        self.vrais.push(vrai.into());
    }
    #[cfg(test)]
    pub fn poids(&self) -> usize {
        self.noms.capacity() + self.v.capacity() * size_of::<Entree>()
    }
    pub fn serrer(&mut self) {
        self.noms.shrink_to_fit();
        self.v.shrink_to_fit();
        self.vrais.shrink_to_fit();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Par {
    Nom,
    Date,
    Genre,
    Taille,
    /// Le dossier d'avant, dans la Corbeille seulement.
    Ou,
}
pub const PARS: [Par; 4] = [Par::Nom, Par::Date, Par::Genre, Par::Taille];
pub const PARS_CORBEILLE: [Par; 4] = [Par::Nom, Par::Ou, Par::Date, Par::Taille];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tri {
    pub par: Par,
    pub inverse: bool,
}
/// La clé de Windows pour comparer deux noms : sans majuscules, et « 2 » avant « 10 ». `u` et `o` : de la place gardée d'un nom à l'autre.
fn cle(nom: &OsStr, u: &mut Vec<u16>, o: &mut Vec<u16>, vers: &mut Vec<u8>) {
    use std::os::windows::ffi::OsStrExt;
    u.clear();
    u.extend(nom.encode_wide());
    let drapeaux = LCMAP_SORTKEY | NORM_IGNORECASE.0 | NORM_IGNOREKANATYPE.0 | NORM_IGNOREWIDTH.0 | SORT_DIGITSASNUMBERS.0;
    // Windows compte ici en octets, un par case : la moitié de la place reste vide. Presque toujours assez ; sinon il dit combien il faut.
    let mut place = u.len() * 8 + 32;
    for _ in 0..2 {
        if o.len() < place {
            o.resize(place, 0);
        }
        let n = unsafe { LCMapStringEx(PCWSTR::null(), drapeaux, u, Some(o), None, None, LPARAM(0)) };
        if n > 0 {
            return vers.extend_from_slice(unsafe { std::slice::from_raw_parts(o.as_ptr().cast(), n as usize) });
        }
        place = unsafe { LCMapStringEx(PCWSTR::null(), drapeaux, u, None, None, None, LPARAM(0)) }.max(0) as usize;
    }
    // Un nom que Windows ne sait pas ranger : ses lettres telles quelles.
    vers.extend(nom.as_encoded_bytes());
}
/// L'ordre dans lequel montrer la liste. Les dossiers d'abord, sauf dans la Corbeille : c'est le dernier jeté qu'on y cherche. Rien n'y est caché non plus, la vider effacerait plus que ce qui se voit.
pub fn trier(l: &Liste, tri: Tri, caches: bool) -> Vec<u32> {
    let corbeille = l.sorte == Sorte::Corbeille;
    let caches = caches || corbeille;
    let mut o: Vec<u32> = (0..l.v.len() as u32).filter(|i| caches || !l.v[*i as usize].cache()).collect();
    if l.sorte == Sorte::Accueil {
        return o;
    }
    let (mut cles, mut ou, mut u) = (Vec::with_capacity(o.len() * 40), vec![(0u32, 0u32); l.v.len()], (vec![], vec![]));
    for i in &o {
        let d = cles.len() as u32;
        cle(l.nom_brut(*i), &mut u.0, &mut u.1, &mut cles);
        ou[*i as usize] = (d, cles.len() as u32);
    }
    let c = |i: u32| &cles[ou[i as usize].0 as usize..ou[i as usize].1 as usize];
    let e = |i: u32| &l.v[i as usize];
    // Le rang de chaque dossier d'avant, pour ne pas comparer les mêmes chemins mille fois.
    let mut rang = vec![0; l.dossiers.len()];
    if tri.par == Par::Ou {
        let cles: Vec<String> = l.dossiers.iter().map(|d| chemins::cle(d)).collect();
        let mut v: Vec<usize> = (0..cles.len()).collect();
        v.sort_by(|a, b| cles[*a].cmp(&cles[*b]));
        v.iter().enumerate().for_each(|(r, d)| rang[*d] = r);
    }
    o.sort_unstable_by(|a, b| {
        let (x, y) = (e(*a), e(*b));
        (!corbeille && y.dossier()).cmp(&(!corbeille && x.dossier())).then_with(|| {
            let r = match tri.par {
                Par::Nom => std::cmp::Ordering::Equal,
                // Le plus récent et le plus gros d'abord : c'est ce qu'on cherche en triant ainsi.
                Par::Date => y.date.cmp(&x.date),
                Par::Taille => y.taille.cmp(&x.taille),
                Par::Genre => l.ext(*a).cmp(l.ext(*b)),
                Par::Ou => rang[x.ou as usize].cmp(&rang[y.ou as usize]),
            };
            let r = if tri.inverse { r.reverse() } else { r };
            r.then_with(|| {
                let n = c(*a).cmp(c(*b)).then_with(|| l.nom_brut(*a).cmp(l.nom_brut(*b))).then(a.cmp(b));
                if tri.inverse && tri.par == Par::Nom { n.reverse() } else { n }
            })
        })
    });
    o
}

/// Pourquoi un dossier ne s'ouvre pas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Souci {
    Introuvable,
    Ferme,
    /// Lecteur vide, disque débranché ou réseau absent.
    Debranche,
    /// C'est un fichier.
    Fichier,
    Autre(String),
    Arrete,
}
impl Souci {
    pub fn de(e: &Error) -> Souci {
        const RESEAU: [WIN32_ERROR; 14] = [ERROR_NOT_READY, ERROR_BAD_NETPATH, ERROR_BAD_NET_NAME, ERROR_NETNAME_DELETED, ERROR_NETWORK_UNREACHABLE, ERROR_HOST_UNREACHABLE, ERROR_SEM_TIMEOUT, ERROR_DEV_NOT_EXIST, ERROR_UNEXP_NET_ERR, ERROR_DEVICE_NOT_CONNECTED, ERROR_NO_SUCH_DEVICE, ERROR_CONNECTION_UNAVAIL, ERROR_NO_NETWORK, ERROR_REM_NOT_LIST];
        let c = e.code();
        let est = |v: &[WIN32_ERROR]| v.iter().any(|x| x.to_hresult() == c);
        if est(&[ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_INVALID_NAME, ERROR_INVALID_DRIVE, ERROR_BAD_PATHNAME]) {
            Souci::Introuvable
        } else if est(&[ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOGON_FAILURE, ERROR_PRIVILEGE_NOT_HELD]) {
            Souci::Ferme
        } else if est(&RESEAU) {
            Souci::Debranche
        } else if est(&[ERROR_DIRECTORY]) {
            Souci::Fichier
        } else if est(&[ERROR_OPERATION_ABORTED, ERROR_CANCELLED]) {
            Souci::Arrete
        } else {
            Souci::Autre(e.message().trim().trim_end_matches('.').to_string())
        }
    }
}
/// De quoi lire un dossier après l'autre sans redemander de mémoire. Aligné sur 8, comme Windows le demande.
pub struct Tampon(Vec<u64>);
impl Default for Tampon {
    fn default() -> Self {
        Tampon(vec![0; 8192])
    }
}
/// Ouvre un dossier, sans empêcher personne de s'en servir ni de le jeter.
pub fn ouvrir(p: &Path, en_attente: bool) -> Result<Owned<HANDLE>> {
    let c = chemins::long(p);
    let plus = if en_attente { FILE_FLAG_OVERLAPPED } else { FILE_FLAGS_AND_ATTRIBUTES(0) };
    unsafe { Ok(Owned::new(CreateFileW(PCWSTR(c.as_ptr()), FILE_LIST_DIRECTORY.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | plus, None)?)) }
}
/// Lit un dossier et passe chaque élément à `voir` : nom, attributs, marque, taille, date. `voir` rend faux pour s'arrêter.
pub fn parcourir(p: &Path, t: &mut Tampon, voir: &mut dyn FnMut(&[u16], u32, u32, u64, i64) -> bool) -> std::result::Result<(), Souci> {
    let h = ouvrir(p, false).map_err(|e| Souci::de(&e))?;
    let mut rien_lu = true;
    unsafe {
        loop {
            if let Err(e) = GetFileInformationByHandleEx(*h, FileFullDirectoryInfo, t.0.as_mut_ptr().cast(), (t.0.len() * 8) as u32) {
                return match e.code() {
                    c if c == ERROR_NO_MORE_FILES.to_hresult() => Ok(()),
                    // Ce qui a été ouvert n'est pas un dossier.
                    c if rien_lu && c == ERROR_INVALID_PARAMETER.to_hresult() && est_fichier(*h) => Err(Souci::Fichier),
                    // La racine vide d'une clé, ou un disque réseau qui ne connaît pas cette question.
                    c if rien_lu && c == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
                    c if rien_lu && c != ERROR_ACCESS_DENIED.to_hresult() => simple(p, voir),
                    _ => Err(Souci::de(&e)),
                };
            }
            rien_lu = false;
            let mut o = t.0.as_ptr().cast::<u8>();
            loop {
                let i = &*o.cast::<FILE_FULL_DIR_INFO>();
                let nom = std::slice::from_raw_parts(i.FileName.as_ptr(), i.FileNameLength as usize / 2);
                // Pour un nom qui mène ailleurs, `EaSize` est la marque : c'est écrit ainsi dans la documentation de Windows.
                if nom != [46] && nom != [46, 46] && !voir(nom, i.FileAttributes, i.EaSize, i.EndOfFile.max(0) as u64, i.LastWriteTime) {
                    return Err(Souci::Arrete);
                }
                if i.NextEntryOffset == 0 {
                    break;
                }
                o = o.add(i.NextEntryOffset as usize);
            }
        }
    }
}
unsafe fn est_fichier(h: HANDLE) -> bool {
    let mut i = FILE_STANDARD_INFO::default();
    GetFileInformationByHandleEx(h, FileStandardInfo, (&raw mut i).cast(), size_of_val(&i) as u32).is_ok() && !i.Directory
}
/// La vieille façon, que tous les disques connaissent.
fn simple(p: &Path, voir: &mut dyn FnMut(&[u16], u32, u32, u64, i64) -> bool) -> std::result::Result<(), Souci> {
    let c = chemins::long(&p.join("*"));
    let mut d = WIN32_FIND_DATAW::default();
    unsafe {
        let h = match FindFirstFileExW(PCWSTR(c.as_ptr()), FindExInfoBasic, (&raw mut d).cast(), FindExSearchNameMatch, None, FIND_FIRST_EX_LARGE_FETCH) {
            Ok(h) => h,
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => return Ok(()),
            Err(e) => return Err(Souci::de(&e)),
        };
        let r = loop {
            let n = d.cFileName.iter().position(|c| *c == 0).unwrap_or(d.cFileName.len());
            let nom = &d.cFileName[..n];
            let date = (d.ftLastWriteTime.dwHighDateTime as i64) << 32 | d.ftLastWriteTime.dwLowDateTime as i64;
            if nom != [46] && nom != [46, 46] && !voir(nom, d.dwFileAttributes, d.dwReserved0, (d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64, date) {
                break Err(Souci::Arrete);
            }
            if let Err(e) = FindNextFileW(h, &mut d) {
                break if e.code() == ERROR_NO_MORE_FILES.to_hresult() { Ok(()) } else { Err(Souci::de(&e)) };
            }
        };
        let _ = FindClose(h);
        r
    }
}
/// Tout un dossier. `avancer` reçoit ce qui est déjà lu, de moins en moins souvent.
pub fn lire(p: &Path, arret: &AtomicBool, avancer: &dyn Fn(&Liste)) -> std::result::Result<Liste, Souci> {
    let mut l = Liste::de(p);
    let mut prochain = (std::time::Instant::now(), 250u64);
    let r = parcourir(p, &mut Tampon::default(), &mut |nom, a, m, t, d| {
        l.ajouter(nom, a, m, t, d, 0);
        if l.v.len() % 64 == 0 && prochain.0.elapsed().as_millis() as u64 > prochain.1 {
            avancer(&l);
            prochain = (std::time::Instant::now(), prochain.1 * 2);
        }
        !arret.load(Ordering::Relaxed)
    });
    r?;
    l.serrer();
    Ok(l)
}

#[cfg(test)]
pub mod essais {
    use super::*;
    /// Un dossier d'essai, à nous seuls, effacé à la fin.
    pub struct Bac(pub PathBuf);
    impl Bac {
        pub fn new(nom: &str) -> Bac {
            let d = std::env::temp_dir().join(format!("opti-dossiers-{nom}-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            Bac(d)
        }
        pub fn fichier(&self, nom: &str, o: &[u8]) -> PathBuf {
            let p = self.0.join(nom.replace('/', "\\"));
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, o).unwrap();
            p
        }
    }
    impl Drop for Bac {
        fn drop(&mut self) {
            assert!(self.0.starts_with(std::env::temp_dir()) && self.0.to_string_lossy().contains("opti-dossiers-"));
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    const NOM: Tri = Tri { par: Par::Nom, inverse: false };
    fn noms(l: &Liste, o: &[u32]) -> Vec<String> {
        o.iter().map(|i| l.nom(*i).into_owned()).collect()
    }
    #[test]
    fn un_vrai_dossier() {
        let b = Bac::new("liste");
        for n in ["photo10.jpg", "photo2.jpg", "Éléphant.txt", "eau.txt", "Zoo.TXT", ".cache"] {
            b.fichier(n, &vec![1; n.len()]);
        }
        std::fs::create_dir(b.0.join("zz dossier")).unwrap();
        let l = lire(&b.0, &AtomicBool::new(false), &|_| {}).unwrap();
        let o = trier(&l, NOM, false);
        assert_eq!(noms(&l, &o), ["zz dossier", ".cache", "eau.txt", "Éléphant.txt", "photo2.jpg", "photo10.jpg", "Zoo.TXT"]);
        let i = o[4];
        assert_eq!((l.v[i as usize].taille, l.ext(i), l.chemin(i)), (10, "jpg", b.0.join("photo2.jpg")));
        assert!(l.v[o[0] as usize].dossier() && l.v[i as usize].date > 130_000_000_000_000_000);
        let t = trier(&l, Tri { par: Par::Taille, inverse: false }, false);
        assert_eq!(noms(&l, &t)[..2], ["zz dossier", "Éléphant.txt"]);
        let inverse = trier(&l, Tri { par: Par::Nom, inverse: true }, false);
        assert_eq!(noms(&l, &inverse)[..2], ["zz dossier", "Zoo.TXT"], "les dossiers restent devant");
        let g = trier(&l, Tri { par: Par::Genre, inverse: false }, false);
        assert_eq!(noms(&l, &g)[1], ".cache");
    }
    #[test]
    fn les_refus() {
        let b = Bac::new("refus");
        let f = b.fichier("a.txt", b"x");
        let non = AtomicBool::new(false);
        let l = |p: &Path| lire(p, &non, &|_| {}).err();
        assert_eq!(l(&f), Some(Souci::Fichier));
        assert_eq!(l(&b.0.join("rien")), Some(Souci::Introuvable));
        assert_eq!(l(&b.0), None);
        assert_eq!(lire(&b.0, &AtomicBool::new(true), &|_| {}).err(), Some(Souci::Arrete));
        std::fs::create_dir(b.0.join("vide")).unwrap();
        assert_eq!(lire(&b.0.join("vide"), &non, &|_| {}).unwrap().v.len(), 0);
        let mut n = 0;
        simple(&b.0, &mut |_, _, _, _, _| { n += 1; true }).unwrap();
        assert_eq!(n, 2, "la vieille façon voit la même chose");
    }
    #[test]
    fn noms_bizarres_et_longs() {
        let b = Bac::new("longs");
        let mut p = b.0.clone();
        while p.as_os_str().len() < 400 {
            p = p.join("un nom de dossier assez long pour dépasser la limite");
        }
        let large = |p: &Path| PathBuf::from(std::ffi::OsString::from_wide(&chemins::long(p)[..chemins::long(p).len() - 1]));
        std::fs::create_dir_all(large(&p)).unwrap();
        // Une moitié de caractère : permise par Windows, impossible à écrire en texte ordinaire.
        let nom = std::ffi::OsString::from_wide(&[0x61, 0xD800, 0x62]);
        std::fs::write(large(&p.join(&nom)), b"x").unwrap();
        let l = lire(&p, &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!((l.v.len(), l.nom_brut(0), l.chemin(0)), (1, nom.as_os_str(), p.join(&nom)));
        std::fs::remove_dir_all(large(&b.0)).unwrap();
        std::fs::create_dir_all(&b.0).unwrap();
    }
    /// Mesure : cargo test --release -- --ignored --nocapture cent_mille
    #[test]
    #[ignore]
    fn cent_mille() {
        let mut l = Liste::de(Path::new("C:\\x"));
        for i in 0..100_000u32 {
            let n: Vec<u16> = format!("fichier numéro {} de l'essai.{}", i.wrapping_mul(7919) % 100_000, ["txt", "jpg", "pdf"][i as usize % 3]).encode_utf16().collect();
            l.ajouter(&n, 0, 0, i as u64, i as i64, 0);
        }
        l.serrer();
        let d = std::time::Instant::now();
        let o = trier(&l, NOM, false);
        println!("trier 100 000 : {:?}, liste {} Ko", d.elapsed(), l.poids() / 1024);
        assert_eq!(l.nom(o[2]), "fichier numéro 2 de l'essai.pdf".replace("pdf", l.ext(o[2])));
    }
}
