//! La Corbeille, lue et servie ici, sans l'Explorateur de Windows.
//!
//! Sur chaque disque, Windows range ce qui est jeté dans un dossier caché, un par personne. Chaque élément y a deux fichiers du même numéro : `$R…`, l'élément lui-même, et `$I…`, sa fiche (d'où il vient, quand, et combien il pèse).
//!
//! - Remettre à sa place : le disque change seulement son nom, d'un coup. Rien n'est copié, donc ni coupure ni disque plein ne laissent un fichier à moitié. Windows refuse ce changement si la place est prise : rien n'est jamais remplacé.
//! - L'élément d'abord, sa fiche ensuite : coupé entre les deux, il reste une fiche sans rien, que personne ne montre. Jamais l'inverse.
//! - Rien n'est touché hors de ces dossiers-là. Dans les essais, ce sont de faux dossiers : la vraie Corbeille n'est même pas appelable.
use crate::chemins;
use crate::chercher::Mots;
use crate::langue::{t, tf};
use crate::liste::{self, Liste, Sorte, Souci, Tampon};
use crate::operations::{deplacer_un, dire, existe, noms, passer, Bilan, Trace, Voisins};
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, GetNamedSecurityInfoW, SetNamedSecurityInfoW, SE_FILE_OBJECT};
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::*;

/// Le nom que Windows lui donne, d'un programme à l'autre.
pub const MARQUE: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
/// Est-ce d'elle qu'on parle ? « corbeille », `shell:RecycleBinFolder` ou sa marque.
pub fn est_elle(s: &OsStr) -> bool {
    let s = s.to_string_lossy().trim().trim_matches('"').trim().to_lowercase();
    let s = s.strip_prefix("shell:").unwrap_or(&s);
    [MARQUE, "corbeille", "RecycleBinFolder", t("Corbeille")].iter().any(|x| x.to_lowercase() == s)
}

// --------------------------------------------------------------------- Où elle est ------
/// Le numéro de la personne connectée, tel que Windows nomme son dossier.
fn personne() -> Option<String> {
    unsafe {
        let mut j = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j).ok()?;
        let j = Owned::new(j);
        // Aligné comme Windows le demande.
        let (mut o, mut n) = ([0u64; 32], 0);
        GetTokenInformation(*j, TokenUser, Some(o.as_mut_ptr().cast()), size_of_val(&o) as u32, &mut n).ok()?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*o.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut s).ok()?;
        let r = s.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(s.0.cast())));
        r
    }
}
/// Sur chaque disque qui a une lettre : le dossier de la personne, puis celui qui les contient tous, où certains disques rangent tout.
#[allow(dead_code)] // les essais n'y touchent que pour compter, à la main
fn les_vrais() -> Vec<PathBuf> {
    let Some(qui) = personne() else { return vec![] };
    let m = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| m >> i & 1 != 0).map(|i| format!("{}:\\", (b'A' + i as u8) as char)).filter(|r| matches!(unsafe { GetDriveTypeW(&HSTRING::from(r.as_str())) }, 2 | 3 | 6)).flat_map(|r| {
        let tous = PathBuf::from(r).join("$Recycle.Bin");
        [tous.join(&qui), tous]
    }).collect()
}
#[cfg(not(any(test, feature = "scenario")))]
pub fn dossiers() -> Vec<PathBuf> {
    les_vrais()
}
/// Les fausses : deux, comme sur un PC à deux disques.
#[cfg(any(test, feature = "scenario"))]
pub fn dossiers() -> Vec<PathBuf> {
    crate::operations::ESSAI.get().into_iter().flat_map(|r| ["fausse-corbeille", "fausse-corbeille-2"].map(|n| r.join(n))).collect()
}
/// Un élément de la Corbeille, et rien d'autre : `$R…`, directement dans un de ses dossiers.
pub fn dedans(p: &Path, ou: &[PathBuf]) -> bool {
    let nom = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    nom.len() > 2 && nom.starts_with("$r") && nom != "$recycle.bin" && p.components().all(|c| !matches!(c, Component::ParentDir)) && p.parent().is_some_and(|d| ou.iter().any(|o| chemins::meme(o, d)))
}

// ---------------------------------------------------------------------- Les fiches ------
/// Ce que Windows a noté en jetant.
#[derive(Clone, Debug, PartialEq)]
pub struct Fiche {
    pub origine: PathBuf,
    pub taille: u64,
    pub quand: i64,
}
/// `$RABC.txt` a sa fiche dans `$IABC.txt`.
pub fn fiche_de(p: &Path) -> PathBuf {
    let mut u: Vec<u16> = p.file_name().unwrap_or_default().encode_wide().collect();
    if let Some(c) = u.get_mut(1) {
        *c = b'I' as u16;
    }
    p.with_file_name(OsString::from_wide(&u))
}
/// Un chemin entier, sans détour ni signe que Windows refuse. Un nom qui finit par un point reste tel quel : il a existé.
fn sain(u: &[u16]) -> Option<PathBuf> {
    let s = OsString::from_wide(u);
    let s: OsString = match s.to_str().and_then(|s| s.strip_prefix("\\\\?\\")) {
        Some(r) => r.strip_prefix("UNC\\").map_or_else(|| r.into(), |r| format!("\\\\{r}").into()),
        None => s,
    };
    let p = PathBuf::from(s);
    let mut c = p.components();
    let debut = match c.next() {
        Some(Component::Prefix(x)) => matches!(x.kind(), Prefix::Disk(_) | Prefix::UNC(..)),
        _ => false,
    };
    let mauvais = |n: &OsStr| n.encode_wide().any(|c| c < 32 || "/:*?\"<>|".encode_utf16().any(|x| x == c));
    let ok = debut && c.next() == Some(Component::RootDir) && p.file_name().is_some() && !p.as_os_str().encode_wide().any(|c| c == b'/' as u16) && c.all(|c| matches!(c, Component::Normal(n) if !mauvais(n)));
    ok.then_some(p)
}
pub fn lire_fiche(o: &[u8]) -> Option<Fiche> {
    let n = |i: usize| Some(u64::from_le_bytes(o.get(i..i + 8)?.try_into().ok()?));
    let (debut, long) = match n(0)? {
        // Windows Vista, 7 et 8 : toujours 260 lettres.
        1 => (24, 260),
        // Depuis Windows 10 : sa longueur d'abord.
        2 => (28, u32::from_le_bytes(o.get(24..28)?.try_into().ok()?) as usize),
        _ => return None,
    };
    let u: Vec<u16> = o.get(debut..)?.chunks_exact(2).take(long).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(Fiche { origine: sain(&u)?, taille: n(8)?, quand: n(16)? as i64 })
}
#[cfg(any(test, feature = "scenario"))]
pub fn ecrire_fiche(f: &Fiche) -> Vec<u8> {
    let u = chemins::large(&f.origine);
    let mut o: Vec<u8> = [2, f.taille, f.quand as u64].iter().flat_map(|n| n.to_le_bytes()).collect();
    o.extend((u.len() as u32).to_le_bytes());
    o.extend(u.iter().flat_map(|c| c.to_le_bytes()));
    o
}
/// Un disque branché ailleurs change de lettre : ce qui en vient y retourne, si l'ancienne lettre n'est plus à personne.
fn ramener(origine: PathBuf, ici: &Path, lettres: u32) -> PathBuf {
    let lettre = |p: &Path| match p.components().next() {
        Some(Component::Prefix(x)) => match x.kind() {
            Prefix::Disk(l) | Prefix::VerbatimDisk(l) => Some(l.to_ascii_uppercase()),
            _ => None,
        },
        _ => None,
    };
    match (lettre(&origine), lettre(ici)) {
        (Some(a), Some(b)) if a.is_ascii_uppercase() && lettres >> (a - b'A') & 1 == 0 => PathBuf::from(format!("{}:\\", b as char)).join(origine.components().skip(2).collect::<PathBuf>()),
        _ => origine,
    }
}
/// La fiche de cet élément. `None` : perdue, ou illisible.
pub fn fiche(p: &Path) -> Option<Fiche> {
    fiche_en(p, &mut Duration::from_millis(300))
}
/// Une fiche toute neuve est parfois tenue un instant par Windows ou l'antivirus : elle est redemandée, tant qu'il reste de la patience.
fn fiche_en(p: &Path, patience: &mut Duration) -> Option<Fiche> {
    use std::io::Read;
    let mut o = vec![];
    let f = loop {
        match std::fs::File::open(chemins::pour_ouvrir(&fiche_de(p))) {
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32) && !patience.is_zero() => {
                let n = Duration::from_millis(20).min(*patience);
                std::thread::sleep(n);
                *patience -= n;
            }
            r => break r.ok()?,
        }
    };
    // Une vraie fiche ne dépasse pas la longueur d'un chemin.
    f.take(80_000).read_to_end(&mut o).ok()?;
    let mut f = lire_fiche(&o)?;
    f.origine = ramener(f.origine, p, unsafe { GetLogicalDrives() });
    Some(f)
}
/// L'élément n'est plus là : sa fiche ne sert plus. Tant qu'il y est, elle reste.
pub fn oublier(p: &Path) {
    if dedans(p, &dossiers()) {
        jeter_la_fiche(p);
    }
}
fn jeter_la_fiche(p: &Path) {
    if parti(p) {
        let _ = std::fs::remove_file(chemins::pour_ouvrir(&fiche_de(p)));
    }
}
/// Parti pour de vrai. Un disque qui ne répond plus ne dit pas cela.
fn parti(p: &Path) -> bool {
    matches!(std::fs::symlink_metadata(chemins::pour_ouvrir(p)), Err(e) if e.kind() == std::io::ErrorKind::NotFound) && p.parent().is_some_and(existe)
}

// --------------------------------------------------------------------------- Lire ------
/// Ce qu'elle contient en tout, même quand on n'en montre qu'une partie.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Etat {
    pub n: usize,
    /// Les disques dont Windows ne laisse pas lire la Corbeille.
    pub fermes: usize,
}
struct Brut {
    nom: Vec<u16>,
    attributs: u32,
    marque: u32,
    taille: u64,
}
/// Les dossiers qui ne répondent pas : on ne leur redemande rien tant que la première question attend encore.
static MUETS: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
/// Demande ce qu'il y a dans chacun de ses dossiers, à tous les disques en même temps : un disque endormi ne retarde pas les autres.
struct Demandes<'a>(Vec<(&'a PathBuf, Option<Receiver<Option<Vec<Brut>>>>)>, Instant);
impl<'a> Demandes<'a> {
    fn poser(ou: &'a [PathBuf], arret: &Arc<AtomicBool>) -> Demandes<'a> {
        let v = ou.iter().map(|d| {
            if MUETS.lock().unwrap().contains(d) {
                return (d, None);
            }
            let (dit, reponse) = channel();
            let (ici, arret) = (d.clone(), arret.clone());
            let lance = crate::appli::fil(move || {
                let _q = crate::disques::Question::poser();
                let r = lire_bruts(&ici, &arret);
                MUETS.lock().unwrap().retain(|m| *m != ici);
                let _ = dit.send(r);
            });
            (d, lance.then_some(reponse))
        }).collect();
        // Un disque endormi met quelques secondes à tourner.
        Demandes(v, Instant::now() + Duration::from_secs(15))
    }
    /// `None` : le dossier n'a pas pu être lu, ou son disque ne répond pas. `patienter` est appelé s'il faut attendre.
    fn reponse(&self, n: usize, patienter: &mut dyn FnMut()) -> Option<Vec<Brut>> {
        let (d, r) = &self.0[n];
        let r = r.as_ref()?;
        if let Ok(v) = r.recv_timeout(Duration::from_millis(100)) {
            return v;
        }
        patienter();
        if let Ok(v) = r.recv_timeout(self.1.saturating_duration_since(Instant::now())) {
            return v;
        }
        MUETS.lock().unwrap().push((*d).clone());
        // Arrivée juste à l'instant : elle ne l'enlèverait plus.
        let v = r.try_recv();
        if v.is_ok() {
            MUETS.lock().unwrap().retain(|m| m != *d);
        }
        v.ok()?
    }
}
fn lire_bruts(d: &Path, arret: &AtomicBool) -> Option<Vec<Brut>> {
    let mut v = vec![];
    let r = liste::parcourir(d, &mut Tampon::default(), &mut |nom, attributs, marque, taille, _| {
        if nom.len() > 2 && nom[0] == b'$' as u16 && (nom[1] | 32) == b'r' as u16 {
            v.push(Brut { nom: nom.into(), attributs, marque, taille });
        }
        !arret.load(Ordering::Relaxed)
    });
    // Pas de Corbeille sur ce disque, lecteur vide, disque retiré : rien à montrer, et rien d'anormal.
    matches!(r, Ok(()) | Err(Souci::Introuvable | Souci::Debranche | Souci::Arrete | Souci::Fichier)).then_some(v)
}
/// Combien d'éléments. Aucune fiche n'est ouverte : un coup d'œil par disque.
pub fn compter(ou: &[PathBuf]) -> Etat {
    let mut e = Etat::default();
    let r = Demandes::poser(ou, &Default::default());
    for n in 0..ou.len() {
        match r.reponse(n, &mut || {}) {
            Some(v) => e.n += v.len(),
            None => e.fermes += 1,
        }
    }
    e
}
/// Le contenu d'un dossier. Seulement quand personne n'en a noté la taille.
pub fn peser(d: &Path) -> u64 {
    let l = espace::Lecture::avec(&d.to_string_lossy(), Default::default());
    l.faire().map_or(0, |_| l.contenu())
}
/// Tout ce qu'elle contient, ou ce dont le nom ou l'ancien dossier contient ces mots. `avancer` reçoit ce qui est déjà lu.
pub fn lire(ou: &[PathBuf], mots: &Mots, arret: &Arc<AtomicBool>, avancer: &dyn Fn(&Liste, Etat)) -> (Liste, Etat) {
    let (mut l, mut e) = (Liste::vide(Sorte::Corbeille), Etat::default());
    let mut rangs: HashMap<PathBuf, u32> = HashMap::new();
    let mut prochain = (Instant::now(), 250u64);
    // Pour toutes ensemble : la page n'attend jamais longtemps.
    let mut patience = Duration::from_secs(1);
    let r = Demandes::poser(ou, arret);
    for (n, d) in ou.iter().enumerate() {
        // Ce qui est déjà lu se montre pendant qu'un disque se réveille.
        let Some(v) = r.reponse(n, &mut || if !l.v.is_empty() { avancer(&l, e) }) else {
            e.fermes += 1;
            continue;
        };
        e.n += v.len();
        for b in v {
            if arret.load(Ordering::Relaxed) {
                return (l, e);
            }
            let vrai = d.join(OsString::from_wide(&b.nom));
            let f = fiche_en(&vrai, &mut patience);
            // Sa fiche est perdue : montré quand même, sous le nom qu'il a ici. Sinon il prendrait de la place sans que personne ne le voie.
            let (nom, dossier, taille, quand) = match &f {
                Some(f) => (f.origine.file_name().unwrap_or_default(), f.origine.parent().unwrap_or(Path::new("")), f.taille, f.quand),
                // Windows en laisse quand on l'arrête en train de vider.
                None => (vrai.file_name().unwrap_or_default(), Path::new(""), if b.attributs & liste::DOSSIER != 0 { peser(&vrai) } else { b.taille }, 0),
            };
            if !mots.vide() && !mots.trouve(&nom.to_string_lossy()) && !mots.trouve(&dossier.to_string_lossy()) {
                continue;
            }
            let rang = match rangs.get(dossier) {
                Some(r) => *r,
                None => {
                    l.dossiers.push(dossier.into());
                    let r = l.dossiers.len() as u32 - 1;
                    rangs.insert(dossier.into(), r);
                    r
                }
            };
            l.jete(nom, b.attributs, b.marque, taille, quand, rang, &vrai);
            if l.v.len() % 64 == 0 && prochain.0.elapsed().as_millis() as u64 > prochain.1 {
                avancer(&l, e);
                prochain = (Instant::now(), prochain.1 * 2);
            }
        }
    }
    l.serrer();
    (l, e)
}

// --------------------------------------------------------------------------- Agir ------
/// L'icône de la Corbeille, sur le bureau de Windows et sur le nôtre, dit de nouveau vrai.
fn prevenir_windows() {
    #[cfg(not(any(test, feature = "scenario")))]
    {
        // Documentée par Windows, mais absente de la bibliothèque.
        #[link(name = "shell32", kind = "raw-dylib")]
        unsafe extern "system" {
            fn SHUpdateRecycleBinIcon();
        }
        unsafe { SHUpdateRecycleBinIcon() };
    }
}
/// Ce qui n'a pas marché, réuni par raison.
#[derive(Default)]
struct Rates(Vec<(String, Vec<PathBuf>)>);
impl Rates {
    fn noter(&mut self, raison: String, p: PathBuf) {
        match self.0.iter_mut().find(|x| x.0 == raison) {
            Some(x) => x.1.push(p),
            None => self.0.push((raison, vec![p])),
        }
    }
    fn dire(&self, partis: &[PathBuf]) -> String {
        let mut v: Vec<String> = self.0.iter().map(|(r, v)| tf("%1 Reste dans la Corbeille : %2.", &[r, &noms(v)])).collect();
        if !partis.is_empty() {
            v.push(tf("N'est plus dans la Corbeille : %1.", &[&noms(partis)]));
        }
        v.join(" ")
    }
}
fn raison(e: &Error) -> String {
    let c = e.code();
    let est = |v: &[WIN32_ERROR]| v.iter().any(|x| x.to_hresult() == c);
    if est(&[ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION, ERROR_USER_MAPPED_FILE]) {
        t("Ouvert dans un programme.").into()
    } else if est(&[ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL]) {
        t("Le disque est plein.").into()
    } else if est(&[ERROR_FILENAME_EXCED_RANGE, ERROR_BUFFER_OVERFLOW]) {
        t("Le nom est trop long pour ce disque.").into()
    } else if est(&[ERROR_WRITE_PROTECT]) {
        t("Le disque est protégé : on ne peut rien y écrire.").into()
    } else if est(&[ERROR_NOT_READY, ERROR_DEVICE_NOT_CONNECTED, ERROR_NO_SUCH_DEVICE, ERROR_BAD_NETPATH, ERROR_BAD_NET_NAME]) {
        t("Son disque ne répond pas.").into()
    } else {
        let s = dire(e);
        if s.ends_with('.') { s } else { s + "." }
    }
}
fn erreur(e: &std::io::Error) -> Error {
    Error::from_hresult(HRESULT::from_win32(e.raw_os_error().unwrap_or(ERROR_GEN_FAILURE.0 as i32) as u32))
}
/// « photo (2).jpg », puis « photo (3).jpg » : le premier nom libre, jamais plus long que Windows ne le permet.
fn a_cote(p: &Path, dossier: bool) -> PathBuf {
    let nom: Vec<u16> = p.file_name().unwrap_or_default().encode_wide().collect();
    let point = nom.iter().rposition(|c| *c == b'.' as u16).filter(|n| !dossier && *n > 0 && nom.len() - n < 40).unwrap_or(nom.len());
    (2..).map(|n| {
        let ajout: Vec<u16> = format!(" ({n})").encode_utf16().collect();
        let mut place = point.min(255usize.saturating_sub(ajout.len() + nom.len() - point));
        // Une lettre écrite en deux moitiés ne se coupe pas au milieu.
        if place < point && place > 0 && (0xD800..0xDC00).contains(&nom[place - 1]) {
            place -= 1;
        }
        p.with_file_name(OsString::from_wide(&[&nom[..place], &ajout[..], &nom[point..]].concat()))
    }).find(|p| !existe(p)).unwrap_or_default()
}
/// Refait le dossier d'origine s'il n'existe plus. Rend ceux qui ont été créés, du plus profond au premier.
fn refaire(d: &Path) -> std::io::Result<Vec<PathBuf>> {
    let absents: Vec<PathBuf> = d.ancestors().take_while(|a| !existe(a)).map(Path::to_path_buf).collect();
    if !absents.is_empty() {
        if let Err(e) = std::fs::create_dir_all(chemins::pour_ouvrir(d)) {
            defaire(&absents);
            return Err(e);
        }
    }
    Ok(absents)
}
/// Rien n'est venu dans ces dossiers créés pour rien : ils repartent. Windows garde de lui-même celui qui n'est pas vide.
fn defaire(v: &[PathBuf]) {
    for d in v {
        let _ = std::fs::remove_dir(chemins::pour_ouvrir(d));
    }
}
/// Change seulement de nom sur le disque. Échoue si la place est prise, ou si c'est un autre disque.
fn renommer(de: &Path, vers: &Path) -> Result<()> {
    let (a, b) = (chemins::long(de), chemins::long(vers));
    unsafe { MoveFileExW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()), MOVE_FILE_FLAGS(0)) }
}
/// En changeant seulement de nom, il garde les droits de la Corbeille : ceux de la personne seule. Il reprend ceux du dossier où il revient, comme quand Windows restaure. Ce qui lui est propre ne change pas.
fn reprendre_les_droits(p: &Path, lien: bool) {
    // Un raccourci vers un autre dossier : ce sont les droits de cet autre dossier qui changeraient.
    if lien {
        return;
    }
    let n = chemins::long(p);
    unsafe {
        let (mut liste, mut tout) = (std::ptr::null_mut(), PSECURITY_DESCRIPTOR::default());
        if GetNamedSecurityInfoW(PCWSTR(n.as_ptr()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, Some(&mut liste), None, &mut tout).is_err() {
            return;
        }
        let (mut c, mut version) = (0u16, 0);
        let lu = GetSecurityDescriptorControl(tout, &mut c, &mut version).is_ok();
        // Sans liste (FAT, exFAT), ou réglé pour ne rien reprendre de son dossier : rien à faire.
        if lu && !liste.is_null() && c & SE_DACL_PROTECTED.0 == 0 {
            // Refusé, il est revenu quand même : la personne, elle, y a toujours droit.
            let _ = SetNamedSecurityInfoW(PCWSTR(n.as_ptr()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION | UNPROTECTED_DACL_SECURITY_INFORMATION, None, None, Some(liste), None);
        }
        let _ = LocalFree(Some(HLOCAL(tout.0)));
    }
}
/// Tous doivent être dans la Corbeille, sinon rien n'est fait du tout.
fn refus(v: &[PathBuf]) -> Option<Bilan> {
    let ou = dossiers();
    (!v.iter().all(|p| dedans(p, &ou))).then(|| Bilan { arrete: true, souci: t("Ce n'est pas dans la Corbeille : rien n'a été fait.").into(), ..Default::default() })
}
/// Remet chacun d'où il vient. Ceux dont la place est prise restent, et reviennent dans `pris` avec une question. `cote` : la réponse a été oui, ils prennent un autre nom à côté.
pub fn restaurer(v: &[PathBuf], cote: bool) -> Bilan {
    if let Some(b) = refus(v) {
        return b;
    }
    let (mut b, mut rates, mut partis, mut pris) = (Bilan::default(), Rates::default(), vec![], vec![]);
    let mut l: Vec<(&PathBuf, Fiche)> = vec![];
    let mut patience = Duration::from_secs(3);
    for p in v {
        match fiche_en(p, &mut patience) {
            _ if parti(p) => partis.push(fiche(p).map_or(p.clone(), |f| f.origine)),
            Some(f) => l.push((p, f)),
            // Le dossier de la Corbeille lui-même ne se voit plus : le disque a été retiré.
            None if !p.parent().is_some_and(existe) => rates.noter(t("Son disque ne répond pas.").into(), p.clone()),
            None => rates.noter(t("On ne sait plus d'où il vient.").into(), p.clone()),
        }
    }
    // Deux fois le même nom : le dernier jeté reprend la place.
    l.sort_by_key(|x| std::cmp::Reverse(x.1.quand));
    let mut a_windows: Vec<(PathBuf, PathBuf, Vec<PathBuf>)> = vec![];
    for (p, f) in l {
        if hors_essai(&f.origine) {
            rates.noter("Hors du dossier d'essai.".into(), f.origine);
            continue;
        }
        if !cote && existe(&f.origine) {
            b.pris.push(p.clone());
            pris.push(f.origine);
            continue;
        }
        let crees = match refaire(f.origine.parent().unwrap_or(Path::new(""))) {
            Ok(c) => c,
            Err(e) => {
                let r = if existe(&chemins::racine(&f.origine)) { raison(&erreur(&e)) } else { t("Son disque ne répond pas.").into() };
                rates.noter(r, f.origine);
                continue;
            }
        };
        let (dossier, lien) = std::fs::symlink_metadata(chemins::pour_ouvrir(p)).map_or((false, true), |m| (std::os::windows::fs::MetadataExt::file_attributes(&m) & liste::DOSSIER != 0, m.file_type().is_symlink()));
        // Un autre programme peut prendre la place à l'instant : l'essai suivant en trouve une autre.
        for essai in 0.. {
            let vers = if cote { a_cote(&f.origine, dossier) } else { f.origine.clone() };
            match renommer(p, &vers) {
                Ok(()) => {
                    jeter_la_fiche(p);
                    reprendre_les_droits(&vers, lien);
                    b.traces.push(Trace::Cree(vers.clone()));
                    b.neufs.push(vers);
                }
                Err(e) if [ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS].iter().any(|x| x.to_hresult() == e.code()) => {
                    if cote && essai < 20 {
                        continue;
                    }
                    b.pris.push(p.clone());
                    pris.push(f.origine.clone());
                }
                // Un autre disque, ou un endroit réservé à l'administrateur : Windows sait copier, vérifier, et demander.
                Err(e) if [ERROR_NOT_SAME_DEVICE, ERROR_ACCESS_DENIED].iter().any(|x| x.to_hresult() == e.code()) => {
                    // Un seul par place : le suivant attendra son tour.
                    if a_windows.iter().any(|x| chemins::meme(&x.1, &vers)) {
                        b.pris.push(p.clone());
                        pris.push(f.origine.clone());
                        break;
                    }
                    a_windows.push((p.clone(), vers, crees));
                    break;
                }
                Err(e) => {
                    defaire(&crees);
                    rates.noter(raison(&e), f.origine.clone());
                }
            }
            break;
        }
    }
    if !a_windows.is_empty() {
        let w = passer(FILEOPERATION_FLAGS(0), false, |o, x| {
            let ou = Voisins::default();
            a_windows.iter().try_for_each(|(de, vers, _)| deplacer_un(o, x, &ou, de, vers))
        });
        for (de, vers, crees) in a_windows {
            // Seulement s'il est arrivé ET parti d'ici : coupé au milieu, il reste ici.
            if parti(&de) && existe(&vers) {
                jeter_la_fiche(&de);
                b.traces.push(Trace::Cree(vers.clone()));
                b.neufs.push(vers);
            } else {
                defaire(&crees);
                let r = if w.souci.is_empty() { t("Windows ne le permet pas.").into() } else { w.souci.clone() };
                rates.noter(if r.ends_with('.') { r } else { r + "." }, vers);
            }
        }
    }
    if !pris.is_empty() {
        let quoi = if let [p] = &pris[..] {
            tf("« %1 » existe déjà dans « %2 ».", &[&chemins::nom(p), &chemins::nom(p.parent().unwrap_or(p))])
        } else {
            tf("%1 éléments ont déjà leur place prise : %2.", &[&pris.len(), &noms(&pris)])
        };
        b.question = format!("{quoi}\n{}", t("Rien ne sera remplacé : ce qui revient de la Corbeille prendra un autre nom, à côté."));
    }
    b.souci = rates.dire(&partis);
    prevenir_windows();
    b
}
/// Efface pour de bon. Les raccourcis vers d'autres dossiers s'en vont seuls : ce qu'ils montraient n'est pas touché.
fn effacer_un(p: &Path) -> std::io::Result<()> {
    let l = chemins::pour_ouvrir(p);
    let m = std::fs::symlink_metadata(&l)?;
    let dossier = std::os::windows::fs::MetadataExt::file_attributes(&m) & liste::DOSSIER != 0;
    match (dossier, m.file_type().is_symlink()) {
        (true, true) => std::fs::remove_dir(&l),
        (true, false) => std::fs::remove_dir_all(&l),
        (false, _) => std::fs::remove_file(&l),
    }
}
/// La fenêtre ne l'envoie qu'après avoir demandé. Seulement ceux-là : ce qui arrive dans la Corbeille après la question y reste.
pub fn effacer(v: &[PathBuf]) -> Bilan {
    if let Some(b) = refus(v) {
        return b;
    }
    let (mut b, mut rates, mut a_windows) = (Bilan::default(), Rates::default(), vec![]);
    let origine = |p: &PathBuf| fiche(p).map_or(p.clone(), |f| f.origine);
    for p in v {
        match effacer_un(p) {
            _ if parti(p) => jeter_la_fiche(p),
            Err(e) if e.raw_os_error() == Some(ERROR_ACCESS_DENIED.0 as i32) => a_windows.push(p.clone()),
            Err(_) if !p.parent().is_some_and(existe) => rates.noter(t("Son disque ne répond pas.").into(), p.clone()),
            Err(e) => rates.noter(raison(&erreur(&e)), origine(p)),
            // Accepté, mais un programme le tient encore : il partira avec lui. Sa fiche reste jusque-là.
            Ok(()) => {}
        }
    }
    if !a_windows.is_empty() {
        // Réservé à l'administrateur, ou programme en marche : Windows demande, et dit pourquoi.
        let w = passer(FOF_NOCONFIRMATION, false, |o, x| a_windows.iter().try_for_each(|p| unsafe { o.DeleteItem(&x.de(p)?, None) }));
        for p in a_windows {
            if parti(&p) {
                jeter_la_fiche(&p);
            } else {
                let r = if w.souci.is_empty() { t("Windows ne le permet pas.").into() } else { w.souci.clone() };
                rates.noter(if r.ends_with('.') { r } else { r + "." }, origine(&p));
            }
        }
    }
    b.souci = rates.dire(&[]);
    prevenir_windows();
    b
}
#[cfg(any(test, feature = "scenario"))]
fn hors_essai(p: &Path) -> bool {
    !crate::operations::ESSAI.get().is_some_and(|r| chemins::dedans(p, r) && !chemins::meme(p, r))
}
#[cfg(not(any(test, feature = "scenario")))]
fn hors_essai(_: &Path) -> bool {
    false
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::operations::essais::{bac, rien};
    use crate::operations::{faire, Op};
    use std::sync::atomic::AtomicU32;

    /// Jette comme Windows : la fiche, puis l'élément, dans la fausse Corbeille du disque `n`.
    pub fn jeter(p: &Path, quand: i64, n: usize) -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = &dossiers()[n];
        std::fs::create_dir_all(d).unwrap();
        let e = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let r = d.join(format!("$Re{}-{}{e}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let taille = std::fs::metadata(chemins::pour_ouvrir(p)).map_or(0, |m| m.len());
        std::fs::write(chemins::pour_ouvrir(&fiche_de(&r)), ecrire_fiche(&Fiche { origine: p.into(), taille, quand })).unwrap();
        std::fs::rename(chemins::pour_ouvrir(p), chemins::pour_ouvrir(&r)).unwrap();
        r
    }
    fn vue(mots: &str) -> Liste {
        lire(&dossiers(), &Mots::de(mots), &Default::default(), &|_, _| {}).0
    }
    fn plus_rien(r: &Path) -> bool {
        !existe(r) && !existe(&fiche_de(r))
    }
    fn restaurer(v: &[&PathBuf], cote: bool) -> Bilan {
        faire(&Op::Restaurer { v: v.iter().map(|p| (*p).clone()).collect(), cote }, &rien)
    }
    fn vider(v: &[&PathBuf]) -> Bilan {
        faire(&Op::Vider { v: v.iter().map(|p| (*p).clone()).collect() }, &rien)
    }
    #[test]
    fn son_nom() {
        for s in [MARQUE, "::{645ff040-5081-101b-9f08-00aa002f954e}", "shell:RecycleBinFolder", "SHELL:recyclebinfolder", "corbeille", " Corbeille ", "\"corbeille\"", "shell:::{645FF040-5081-101B-9F08-00AA002F954E}"] {
            assert!(est_elle(s.as_ref()), "{s}");
        }
        for s in ["", "C:\\corbeille", "corbeilles", "shell:Downloads", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"] {
            assert!(!est_elle(s.as_ref()), "{s}");
        }
    }
    #[test]
    fn les_deux_sortes_de_fiches() {
        let f = Fiche { origine: "C:\\a b\\é 🎈.txt".into(), taille: 5 << 32, quand: 133_800_000_000_000_000 };
        let neuve = ecrire_fiche(&f);
        assert_eq!(lire_fiche(&neuve), Some(f.clone()));
        // L'ancienne : 260 lettres, toujours.
        let mut o: Vec<u8> = [1u64, 7, 9].iter().flat_map(|n| n.to_le_bytes()).collect();
        let mut u: Vec<u16> = "D:\\x.txt".encode_utf16().collect();
        u.resize(260, 0);
        o.extend(u.iter().flat_map(|c| c.to_le_bytes()));
        assert_eq!((o.len(), lire_fiche(&o)), (544, Some(Fiche { origine: "D:\\x.txt".into(), taille: 7, quand: 9 })));
        // Abîmée, coupée, vide, d'une version inconnue : jamais d'à-peu-près.
        for n in 0..neuve.len().min(34) {
            assert_eq!(lire_fiche(&neuve[..n]), None, "{n}");
        }
        assert_eq!(lire_fiche(&[0; 600]), None);
        let mut o = neuve.clone();
        o[0] = 3;
        assert_eq!(lire_fiche(&o), None);
        // Une longueur folle ne lit pas plus loin que la fiche.
        let mut o = neuve;
        o[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(lire_fiche(&o), Some(f));
    }
    #[test]
    fn une_fiche_trompeuse_n_emmene_nulle_part() {
        for s in ["", "a.txt", "\\a.txt", "C:a.txt", "C:\\", "C:\\a\\..\\b.txt", "C:\\a:flux", "C:\\a/b", "C:\\a\\b?.txt", "\\\\.\\C:\\x", "\\\\?\\GLOBALROOT\\x", "C:\\a\u{1}b"] {
            assert_eq!(sain(&s.encode_utf16().collect::<Vec<_>>()), None, "{s}");
        }
        for (s, r) in [("C:\\a", "C:\\a"), ("\\\\?\\C:\\a\\b", "C:\\a\\b"), ("\\\\s\\p\\x", "\\\\s\\p\\x"), ("\\\\?\\UNC\\s\\p\\x", "\\\\s\\p\\x"), ("C:\\fin.", "C:\\fin.")] {
            assert_eq!(sain(&s.encode_utf16().collect::<Vec<_>>()), Some(r.into()), "{s}");
        }
        // Son disque a changé de lettre : il suit. L'ancienne lettre est à un autre disque : on n'y touche pas.
        let ici = Path::new("F:\\$Recycle.Bin\\S\\$R1.txt");
        assert_eq!(ramener("E:\\a\\b.txt".into(), ici, 1 << 5), PathBuf::from("F:\\a\\b.txt"));
        assert_eq!(ramener("E:\\a\\b.txt".into(), ici, 1 << 5 | 1 << 4), PathBuf::from("E:\\a\\b.txt"));
        assert_eq!(ramener("\\\\s\\p\\x".into(), ici, 0), PathBuf::from("\\\\s\\p\\x"));
    }
    #[test]
    fn rien_hors_de_la_corbeille() {
        let b = bac("co-hors");
        let ou = dossiers();
        assert!(dedans(&ou[0].join("$R1.txt"), &ou) && dedans(&ou[1].join("$r1"), &ou));
        for p in [ou[0].clone(), ou[0].join("$I1.txt"), ou[0].join("$R"), ou[0].join("a.txt"), ou[0].join("$R1").join("dedans"), ou[0].join("$R1\\..\\$R2"), b.0.join("$R1.txt"), "C:\\$Recycle.Bin".into()] {
            assert!(!dedans(&p, &ou), "{p:?}");
        }
        // Un seul mauvais dans la liste, et rien n'est fait du tout.
        let (a, piege) = (b.fichier("hors-a.txt", b"a"), b.fichier("$Rpiege.txt", b"piege"));
        let r = jeter(&a, 1, 0);
        for x in [vider(&[&r, &piege]), restaurer(&[&r, &piege], true)] {
            assert!(x.arrete && !x.souci.is_empty() && x.traces.is_empty(), "{x:?}");
        }
        assert!(existe(&r) && existe(&piege) && existe(&fiche_de(&r)));
        vider(&[&r]);
        assert!(plus_rien(&r) && existe(&piege));
    }
    #[test]
    fn ce_qu_elle_montre() {
        let (b, z) = (bac("co-lire"), format!("zorglub{}", std::process::id()));
        let (a, d) = (b.fichier(&format!("{z} un.txt"), b"12345"), b.fichier(&format!("sous/{z} deux.txt"), b"1"));
        let (ra, rd) = (jeter(&a, 100, 0), jeter(&d, 200, 1));
        // Une fiche sans son élément n'est pas montrée ; un élément sans sa fiche l'est, sous le nom qu'il a.
        let seul = dossiers()[0].join(format!("$Rzorglub{}.txt", std::process::id()));
        std::fs::write(&seul, b"abc").unwrap();
        let fantome = dossiers()[0].join(format!("$Ifantome{}.txt", std::process::id()));
        std::fs::write(&fantome, ecrire_fiche(&Fiche { origine: b.0.join(format!("{z} fantome")), taille: 1, quand: 1 })).unwrap();
        let l = vue(&z);
        let o = liste::trier(&l, liste::Tri { par: liste::Par::Date, inverse: false }, false);
        let v: Vec<_> = o.iter().map(|i| (l.nom(*i).into_owned(), l.chemin(*i), l.dossier_de(*i).to_path_buf(), l.v[*i as usize].taille)).collect();
        let nom = seul.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(v, [(format!("{z} deux.txt"), rd.clone(), b.0.join("sous"), 1), (format!("{z} un.txt"), ra.clone(), b.0.clone(), 5), (nom, seul.clone(), PathBuf::new(), 3)]);
        assert!(compter(&dossiers()).n >= 3);
        // Le dossier d'avant se cherche aussi.
        assert_eq!(vue(&b.0.file_name().unwrap().to_string_lossy()).v.len(), 2);
        // Sans sa fiche, on ne devine pas où le remettre.
        let x = restaurer(&[&seul], false);
        assert!(x.traces.is_empty() && x.pris.is_empty() && !x.souci.is_empty() && existe(&seul), "{x:?}");
        std::fs::remove_file(&fantome).unwrap();
        vider(&[&ra, &rd, &seul]);
        assert_eq!(vue(&z).v.len(), 0);
        // Un dossier sans fiche dit quand même ce qu'il pèse.
        let seul = dossiers()[1].join(format!("$Rzorgdossier{}", std::process::id()));
        std::fs::create_dir_all(seul.join("x")).unwrap();
        std::fs::write(seul.join("x\\y.txt"), b"1234567").unwrap();
        let l = vue(&format!("zorgdossier{}", std::process::id()));
        assert!(l.v.len() == 1 && (7..=4096).contains(&l.v[0].taille), "{}", l.v[0].taille);
        vider(&[&seul]);
        assert!(!existe(&seul));
        // Un disque sans Corbeille n'est pas un souci.
        assert_eq!(compter(&[b.0.join("absent")]), Etat::default());
    }
    #[test]
    fn un_disque_muet_ne_bloque_pas_les_autres() {
        let b = bac("co-muet");
        let muet = b.0.join("muet");
        let a = b.fichier("tutu.txt", b"a");
        let r = jeter(&a, 1, 0);
        let ou = [muet.clone(), dossiers()[0].clone()];
        // Déjà connu pour ne pas répondre : aucune nouvelle question, et la page le dit.
        MUETS.lock().unwrap().push(muet.clone());
        let (l, e) = lire(&ou, &Mots::de("tutu"), &Default::default(), &|_, _| {});
        assert_eq!((l.v.len(), e.fermes), (1, 1));
        MUETS.lock().unwrap().retain(|m| *m != muet);
        // La réponse n'arrive jamais : passé le délai, il est noté, et on ne reste pas là.
        let (_garde, attente) = channel();
        let mut patience = 0;
        let d = Demandes(vec![(&muet, Some(attente))], Instant::now() + Duration::from_millis(300));
        assert!(d.reponse(0, &mut || patience += 1).is_none() && patience == 1 && MUETS.lock().unwrap().contains(&muet));
        MUETS.lock().unwrap().retain(|m| *m != muet);
        vider(&[&r]);
    }
    #[test]
    fn remettre_puis_annuler() {
        let b = bac("co-remettre");
        let (a, d) = (b.fichier("x/a.txt", b"un"), b.fichier("x/plein/y/z.txt", b"deux"));
        let plein = b.0.join("x").join("plein");
        let j = faire(&Op::Jeter { v: vec![a.clone(), plein.clone()], sur: true }, &rien);
        let r: Vec<PathBuf> = j.traces.iter().filter_map(|t| if let Trace::Jete(_, p) = t { Some(p.clone()) } else { None }).collect();
        assert_eq!(r.len(), 2, "{j:?}");
        assert_eq!(r.iter().map(|p| fiche(p).unwrap().origine).collect::<Vec<_>>(), [a.clone(), plein.clone()]);
        // Le dossier d'origine n'existe plus : il est refait.
        std::fs::remove_dir(b.0.join("x")).unwrap();
        let x = restaurer(&r.iter().collect::<Vec<_>>(), false);
        assert!(x.souci.is_empty() && x.pris.is_empty() && x.traces.len() == 2, "{x:?}");
        assert_eq!((std::fs::read(&a).unwrap(), std::fs::read(&d).unwrap()), (b"un".to_vec(), b"deux".to_vec()));
        assert!(r.iter().all(|p| plus_rien(p)));
        // Annuler les y remet, sans rien effacer.
        let y = faire(&Op::Annuler { v: x.traces, quand: i64::MAX, sur: false }, &rien);
        assert!(!existe(&a) && !existe(&plein), "{y:?}");
        let v = vue(&b.0.file_name().unwrap().to_string_lossy());
        assert_eq!(v.v.len(), 2);
        let z: Vec<PathBuf> = (0..2).map(|i| v.chemin(i)).collect();
        vider(&z.iter().collect::<Vec<_>>());
        // Défaire un simple « Supprimer » ne laisse pas de fiche orpheline.
        let c = b.fichier("c.txt", b"c");
        let j = faire(&Op::Jeter { v: vec![c.clone()], sur: true }, &rien);
        let Trace::Jete(_, rc) = &j.traces[0] else { panic!() };
        assert!(existe(&fiche_de(rc)));
        faire(&Op::Annuler { v: j.traces.clone(), quand: i64::MAX, sur: false }, &rien);
        assert!(existe(&c) && plus_rien(rc));
    }
    /// L'antivirus regarde la fiche au moment où on la demande.
    #[test]
    fn une_fiche_tenue_un_instant() {
        use std::os::windows::fs::OpenOptionsExt;
        let b = bac("corbeille-tenue");
        let a = b.fichier("tenue.txt", b"x");
        let r = jeter(&a, 1, 0);
        let tenir = |ms| {
            let f = std::fs::OpenOptions::new().read(true).share_mode(0).open(fiche_de(&r)).unwrap();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(ms));
                drop(f);
            })
        };
        let t = tenir(120);
        assert_eq!(fiche(&r).map(|f| f.origine), Some(a.clone()));
        t.join().unwrap();
        // Tenue trop longtemps : la page ne reste pas bloquée.
        let (t, d) = (tenir(700), Instant::now());
        assert!(fiche(&r).is_none() && d.elapsed() < Duration::from_millis(650));
        t.join().unwrap();
        let t = tenir(120);
        assert!(restaurer(&[&r], false).souci.is_empty() && a.is_file());
        t.join().unwrap();
    }
    /// Les droits d'un fichier, écrits comme Windows les écrit.
    fn droits(p: &Path) -> String {
        use windows::Win32::Security::Authorization::{ConvertSecurityDescriptorToStringSecurityDescriptorW, SDDL_REVISION_1};
        let n = chemins::long(p);
        unsafe {
            let (mut tout, mut s) = (PSECURITY_DESCRIPTOR::default(), PWSTR::null());
            GetNamedSecurityInfoW(PCWSTR(n.as_ptr()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, None, None, &mut tout).ok().unwrap();
            ConvertSecurityDescriptorToStringSecurityDescriptorW(tout, SDDL_REVISION_1, DACL_SECURITY_INFORMATION, &mut s, None).unwrap();
            let r = s.to_string().unwrap();
            let _ = (LocalFree(Some(HLOCAL(s.0.cast()))), LocalFree(Some(HLOCAL(tout.0))));
            r
        }
    }
    /// Dans un dossier partagé, le fichier restauré redevient lisible par les autres ; celui qui était fermé le reste.
    #[test]
    fn les_droits_du_dossier_reviennent() {
        let b = bac("corbeille-droits");
        let ou = b.0.join("partage");
        std::fs::create_dir_all(&ou).unwrap();
        let regler = |p: &Path, v: &[&str]| assert!(std::process::Command::new("icacls").arg(p).args(v).output().unwrap().status.success());
        regler(&ou, &["/grant", "*S-1-5-32-546:(OI)(CI)(M)"]);
        let (a, d, f) = (b.fichier("partage/a.txt", b"a"), b.fichier("partage/dossier/dedans.txt", b"d"), b.fichier("partage/ferme.txt", b"f"));
        regler(&f, &["/inheritance:d"]);
        regler(&f, &["/remove", "*S-1-5-32-546"]);
        let d_ = d.parent().unwrap().to_path_buf();
        let avant = [&a, &d_, &d, &f].map(|p| droits(p));
        assert!(avant[0].contains(";;;BG)") && !avant[3].contains(";;;BG)"), "{avant:?}");
        let r = [&a, &d_, &f].map(|p| jeter(p, 1, 1));
        // Ce que fait Windows en jetant : les droits deviennent ceux de la Corbeille.
        reprendre_les_droits(&r[0], false);
        reprendre_les_droits(&r[1], false);
        assert!(!droits(&r[0]).contains(";;;BG)"));
        let x = restaurer(&[&r[0], &r[1], &r[2]], false);
        assert_eq!((x.souci.as_str(), x.traces.len()), ("", 3));
        assert_eq!([&a, &d_, &d, &f].map(|p| droits(p)), avant);
    }
    #[test]
    fn jamais_par_dessus() {
        let b = bac("co-place");
        let a = b.fichier("a.txt", b"vieux");
        let r1 = jeter(&a, 100, 0);
        std::fs::write(&a, b"moyen").unwrap();
        let r2 = jeter(&a, 200, 0);
        std::fs::write(&a, b"neuf").unwrap();
        let x = restaurer(&[&r1, &r2], false);
        assert!(x.traces.is_empty() && x.pris.len() == 2 && !x.question.is_empty() && x.souci.is_empty(), "{x:?}");
        assert!(existe(&r1) && existe(&r2) && std::fs::read(&a).unwrap() == b"neuf");
        // Oui : à côté, chacun le sien, le dernier jeté d'abord.
        let x = restaurer(&[&r1, &r2], true);
        assert!(x.pris.is_empty() && x.traces.len() == 2, "{x:?}");
        let lu = |n: &str| std::fs::read(b.0.join(n)).unwrap();
        assert_eq!((lu("a.txt"), lu("a (2).txt"), lu("a (3).txt")), (b"neuf".to_vec(), b"moyen".to_vec(), b"vieux".to_vec()));
        assert!(plus_rien(&r1) && plus_rien(&r2));
        // Deux du même nom, place libre : le dernier jeté la prend, l'autre attend la réponse.
        let c = b.fichier("c.txt", b"un");
        let r1 = jeter(&c, 100, 0);
        std::fs::write(&c, b"deux").unwrap();
        let r2 = jeter(&c, 200, 1);
        let x = restaurer(&[&r1, &r2], false);
        assert_eq!((lu("c.txt"), x.pris.clone(), x.traces.len()), (b"deux".to_vec(), vec![r1.clone()], 1), "{x:?}");
        vider(&[&r1]);
        // Un dossier ne se mélange pas à celui qui a pris sa place.
        b.fichier("d.v1/x.txt", b"avant");
        let d = b.0.join("d.v1");
        let r = jeter(&d, 100, 0);
        b.fichier("d.v1/x.txt", b"apres");
        assert_eq!(restaurer(&[&r], false).pris, std::slice::from_ref(&r));
        restaurer(&[&r], true);
        assert_eq!((lu("d.v1\\x.txt"), lu("d.v1 (2)\\x.txt")), (b"apres".to_vec(), b"avant".to_vec()));
    }
    #[test]
    fn ce_qui_ne_revient_pas_reste() {
        use std::os::windows::fs::OpenOptionsExt;
        let b = bac("co-reste");
        // Ouvert dans un programme qui ne partage rien.
        let a = b.fichier("a.txt", b"a");
        let r = jeter(&a, 1, 0);
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(0).open(&r).unwrap();
        // Son dossier n'existait plus : celui refait pour rien repart.
        let parti = b.fichier("parti/loin/b.txt", b"b");
        let rb = jeter(&parti, 1, 0);
        std::fs::remove_dir_all(b.0.join("parti")).unwrap();
        let tenu_b = std::fs::OpenOptions::new().read(true).share_mode(0).open(&rb).unwrap();
        let x = restaurer(&[&r, &rb], false);
        assert!(x.traces.is_empty() && x.pris.is_empty() && x.souci.contains("a.txt") && x.souci.contains("b.txt"), "{x:?}");
        assert!(existe(&r) && existe(&fiche_de(&r)) && !existe(&b.0.join("parti")));
        // Pareil pour l'effacer : la fiche reste avec lui.
        let x = vider(&[&r]);
        assert!(!x.souci.is_empty() && existe(&r) && existe(&fiche_de(&r)), "{x:?}");
        drop((tenu, tenu_b));
        assert!(vider(&[&r, &rb]).souci.is_empty() && plus_rien(&r) && plus_rien(&rb));
        // Un fichier occupe la place du dossier d'avant : rien n'est touché.
        let c = b.fichier("ici/c.txt", b"c");
        let rc = jeter(&c, 1, 0);
        std::fs::remove_dir(b.0.join("ici")).unwrap();
        b.fichier("ici", b"un fichier");
        let x = restaurer(&[&rc], false);
        assert!(x.traces.is_empty() && !x.souci.is_empty() && existe(&rc), "{x:?}");
        assert_eq!(std::fs::read(b.0.join("ici")).unwrap(), b"un fichier");
        // Un disque qui n'existe pas, un nom que personne ne peut écrire.
        for faux in [format!("{}\\{}.txt", b.0.display(), "x".repeat(256)), "C:\\ailleurs\\x.txt".into()] {
            std::fs::write(fiche_de(&rc), ecrire_fiche(&Fiche { origine: faux.into(), taille: 1, quand: 1 })).unwrap();
            let x = restaurer(&[&rc], false);
            assert!(x.traces.is_empty() && !x.souci.is_empty() && existe(&rc) && existe(&fiche_de(&rc)), "{x:?}");
        }
        // Déjà parti, vidé ailleurs entre-temps : dit, sans rien d'autre.
        vider(&[&rc]);
        let x = restaurer(&[&rc], false);
        assert!(x.traces.is_empty() && !x.souci.is_empty(), "{x:?}");
        assert!(vider(&[&rc]).souci.is_empty());
    }
    #[test]
    fn noms_longs_et_bizarres() {
        let b = bac("co-longs");
        let mut d = b.0.clone();
        while d.as_os_str().len() < 300 {
            d.push("un dossier au nom plutôt long");
        }
        std::fs::create_dir_all(chemins::pour_ouvrir(&d)).unwrap();
        for n in ["fin.", "espace ", "🎈 é.txt"] {
            let p = d.join(n);
            std::fs::write(chemins::pour_ouvrir(&p), n).unwrap();
            let r = jeter(&p, 1, 0);
            let x = restaurer(&[&r], false);
            assert!(x.souci.is_empty() && plus_rien(&r), "{n:?} {x:?}");
            assert_eq!(std::fs::read(chemins::pour_ouvrir(&p)).unwrap(), n.as_bytes(), "{n:?}");
        }
        // 255 lettres et la place prise : le nom d'à côté est raccourci, jamais refusé, et l'emoji n'est pas coupé en deux.
        let long = b.0.join(format!("{}🎈.txt", "a".repeat(249)));
        std::fs::write(chemins::pour_ouvrir(&long), b"1").unwrap();
        let r = jeter(&long, 1, 0);
        std::fs::write(chemins::pour_ouvrir(&long), b"2").unwrap();
        let x = restaurer(&[&r], true);
        assert!(x.souci.is_empty() && x.neufs.len() == 1, "{x:?}");
        let nom = x.neufs[0].file_name().unwrap().to_str().expect("toujours une vraie lettre");
        assert!(nom.encode_utf16().count() <= 255 && nom.ends_with(" (2).txt"), "{nom}");
        assert_eq!((std::fs::read(chemins::pour_ouvrir(&long)).unwrap(), std::fs::read(chemins::pour_ouvrir(&x.neufs[0])).unwrap()), (b"2".to_vec(), b"1".to_vec()));
    }
    #[test]
    fn effacer_ne_suit_aucun_lien() {
        use std::os::windows::process::CommandExt;
        let b = bac("co-liens");
        let garde = b.fichier("garde/important.txt", b"important");
        b.fichier("jete/dedans/lu.txt", b"x");
        let jete = b.0.join("jete");
        let lien = |ou: &Path| {
            let ok = std::process::Command::new("cmd").raw_arg(format!("/c mklink /J \"{}\" \"{}\"", ou.display(), garde.parent().unwrap().display())).creation_flags(0x0800_0000).output().unwrap().status.success();
            assert!(ok && existe(&ou.join("important.txt")));
        };
        lien(&jete.join("lien"));
        let mut m = std::fs::metadata(jete.join("dedans\\lu.txt")).unwrap().permissions();
        m.set_readonly(true);
        std::fs::set_permissions(jete.join("dedans\\lu.txt"), m.clone()).unwrap();
        let seul = b.0.join("lien seul");
        lien(&seul);
        let lu = b.fichier("lu.txt", b"x");
        std::fs::set_permissions(&lu, m).unwrap();
        let r = [jeter(&jete, 1, 0), jeter(&seul, 1, 0), jeter(&lu, 1, 0)];
        let x = vider(&r.iter().collect::<Vec<_>>());
        assert!(x.souci.is_empty() && r.iter().all(|p| plus_rien(p)), "{x:?}");
        assert_eq!(std::fs::read(&garde).unwrap(), b"important");
        assert!(x.traces.is_empty() && x.reste.is_empty(), "rien à annuler");
    }
    #[test]
    fn coupe_au_milieu() {
        use std::os::windows::fs::OpenOptionsExt;
        let b = bac("co-coupe");
        // L'élément est revenu, la fiche n'a pas eu le temps de partir : personne ne montre un fantôme.
        let a = b.fichier("quenotte.txt", b"a");
        let r = jeter(&a, 1, 0);
        std::fs::rename(&r, &a).unwrap();
        assert_eq!(vue("quenotte").v.len(), 0);
        std::fs::remove_file(fiche_de(&r)).unwrap();
        // Un fichier du dossier est tenu : ce qui reste garde sa fiche, donc son nom et son dossier d'avant.
        b.fichier("quenottes/libre.txt", b"x");
        b.fichier("quenottes/tenu.txt", b"x");
        let d = b.0.join("quenottes");
        let r = jeter(&d, 1, 0);
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(0).open(r.join("tenu.txt")).unwrap();
        let x = vider(&[&r]);
        assert!(x.souci.contains("quenottes") && existe(&r.join("tenu.txt")), "{x:?}");
        assert_eq!(vue("quenottes").v.len(), 1);
        drop(tenu);
        let x = restaurer(&[&r], false);
        assert!(x.souci.is_empty() && existe(&d.join("tenu.txt")), "{x:?}");
    }
    /// À la main, sur ce PC : compte seulement, et compare à ce que dit Windows. N'écrit aucun nom.
    /// `cargo test -- --ignored compter_la_vraie --nocapture`
    #[test]
    #[ignore]
    fn compter_la_vraie() {
        let ou = les_vrais();
        let t0 = Instant::now();
        let e = compter(&ou);
        let t1 = t0.elapsed();
        let (l, _) = lire(&ou, &Mots::de(""), &Default::default(), &|_, _| {});
        let t2 = t0.elapsed() - t1;
        let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        unsafe { SHQueryRecycleBinW(None, &mut i).unwrap() };
        let sans = l.v.iter().filter(|e| e.date == 0).count();
        for i in (0..l.v.len()).filter(|i| l.v[*i].date == 0) {
            let (p, e) = (l.chemin(i as u32), l.v[i]);
            println!("sans fiche : attributs {:x}, {} octets, fiche présente {}, contenu {:?}", e.attributs, e.taille, existe(&fiche_de(&p)), std::fs::read_dir(&p).map(|r| r.count()).ok());
        }
        println!("compté {} en {t1:?} ; lu {} ({} octets, {sans} sans fiche) en {t2:?} ; Windows dit {} ({} octets) ; disques fermés {}", e.n, l.v.len(), l.v.iter().map(|e| e.taille).sum::<u64>(), { i.i64NumItems }, { i.i64Size }, e.fermes);
    }
}
