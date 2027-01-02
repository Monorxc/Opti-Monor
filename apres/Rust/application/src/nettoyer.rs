//! Le nettoyage : dossiers temporaires, appareils débranchés, nettoyage de disque (`disque.rs`). Tout est fait ici, sans lancer aucun outil de Windows. Il travaille avec les droits, dans un Opti Monor à part : la fenêtre peut se fermer, le compte rendu (`nettoyage.txt`, écrit en français au fur et à mesure) est leur seul lien.
use crate::disque;
use crate::donnees::*;
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
use serde_json::json;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::*;

pub const COMPTE: &str = "nettoyage.txt";
/// Ce que rend le travail à part, une fois fini : personne n'attend cette réponse, elle est effacée.
const REPONSE: &str = "nettoyage-reponse.txt";
/// Dans les dossiers temporaires : un programme ouvert peut encore se servir de ce qu'il vient d'y mettre.
pub const HEURES: u64 = 12;
pub const ETAPES: [&str; 3] = ["Temp", "Peripheriques", "Disque"];
const LIEN: u32 = FILE_ATTRIBUTE_REPARSE_POINT.0;
const DOSSIER: u32 = FILE_ATTRIBUTE_DIRECTORY.0;

fn il_y_a(heures: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(heures * 3600)
}

// --------------------------------------------------------- Les dossiers ------

#[derive(Debug, Default, PartialEq)]
pub struct Bilan {
    pub octets: u64,
    pub gardes: u32,
    pub recents: u32,
}
/// Ouvre un vrai dossier, jamais un lien, et empêche qu'il soit remplacé par autre chose pendant qu'on le vide.
fn tenir(dossier: &Path) -> Option<std::fs::File> {
    let f = std::fs::OpenOptions::new().access_mode(FILE_LIST_DIRECTORY.0).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0).open(dossier).ok()?;
    (f.metadata().ok()?.file_attributes() & (LIEN | DOSSIER) == DOSSIER).then_some(f)
}
/// Où se trouve vraiment ce qui est ouvert, liens compris.
fn endroit(f: &std::fs::File) -> Option<Vec<u16>> {
    let mut v = vec![0u16; 1024];
    loop {
        let n = unsafe { GetFinalPathNameByHandleW(HANDLE(f.as_raw_handle()), &mut v, GETFINALPATHNAMEBYHANDLE_FLAGS(VOLUME_NAME_NT.0 | FILE_NAME_OPENED.0)) } as usize;
        if n == 0 {
            return None;
        }
        if n < v.len() {
            v.truncate(n);
            return Some(v);
        }
        v.resize(n + 1, 0);
    }
}
fn dedans(dossier: &[u16], nom: &std::ffi::OsStr) -> Vec<u16> {
    dossier.iter().copied().chain([u16::from(b'\\')]).chain(nom.encode_wide()).collect()
}
/// Efface ce qui se trouve vraiment à cet endroit. Un programme peut changer un dossier vide en lien pendant le nettoyage : le chemin mènerait alors ailleurs, avec nos droits.
fn effacer(f: &Path, attendu: &[u16], attributs: u32) -> bool {
    let protege = attributs & FILE_ATTRIBUTE_READONLY.0 != 0;
    let acces = DELETE.0 | if protege { FILE_WRITE_ATTRIBUTES.0 } else { 0 };
    let Ok(x) = std::fs::OpenOptions::new().access_mode(acces).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0).open(f) else { return false };
    if endroit(&x).as_deref() != Some(attendu) {
        return false;
    }
    fn regler<T>(x: &std::fs::File, quoi: FILE_INFO_BY_HANDLE_CLASS, v: &T) -> bool {
        unsafe { SetFileInformationByHandle(HANDLE(x.as_raw_handle()), quoi, (v as *const T).cast(), size_of::<T>() as u32) }.is_ok()
    }
    if protege {
        regler(&x, FileBasicInfo, &FILE_BASIC_INFO { FileAttributes: FILE_ATTRIBUTE_NORMAL.0, ..Default::default() });
    }
    // La deuxième façon : un disque en FAT ne connaît pas la première.
    regler(&x, FileDispositionInfoEx, &FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_INFO_EX_FLAGS(FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0) }) || regler(&x, FileDispositionInfo, &FILE_DISPOSITION_INFO { DeleteFile: true })
}
impl std::ops::AddAssign for Bilan {
    fn add_assign(&mut self, x: Bilan) {
        self.octets += x.octets;
        self.gardes += x.gardes;
        self.recents += x.recents;
    }
}
/// Vide un dossier sans supprimer le dossier lui-même (il garde ses droits). Les fichiers utilisés, et ce qui est plus récent que `limite`, restent en place. Un lien vers un autre dossier est retiré, jamais suivi.
/// À plusieurs : effacer un fichier, c'est surtout attendre Windows et l'antivirus.
pub fn vider(dossier: &Path, limite: Option<SystemTime>) -> Bilan {
    let coeurs = std::thread::available_parallelism().map_or(4, |n| n.get());
    vider_a(dossier, None, limite, &AtomicIsize::new(coeurs.clamp(2, 8) as isize - 1))
}
fn prendre(places: &AtomicIsize) -> bool {
    let oui = places.fetch_sub(1, Ordering::Relaxed) > 0;
    if !oui {
        places.fetch_add(1, Ordering::Relaxed);
    }
    oui
}
/// `places` : combien de fils peuvent encore venir aider.
/// `attendu` : où doit se trouver ce dossier. `None` pour le premier.
fn vider_a(dossier: &Path, attendu: Option<&[u16]>, limite: Option<SystemTime>, places: &AtomicIsize) -> Bilan {
    let mut b = Bilan::default();
    let contenu = tenir(dossier).and_then(|tenu| {
        let ici = endroit(&tenu).filter(|x| attendu.is_none_or(|a| a == x))?;
        Some((tenu, ici, std::fs::read_dir(dossier).ok()?))
    });
    let Some((_tenu, ici, contenu)) = contenu else {
        b.gardes += 1;
        return b;
    };
    let ici = ici.as_slice();
    let contenu: Vec<std::fs::DirEntry> = contenu.flatten().collect();
    // Un sous-dossier peut être énorme : chacun est une tâche. Les fichiers vont par paquets.
    let (dossiers, fichiers): (Vec<_>, Vec<_>) = contenu.iter().partition(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    std::thread::scope(|s| {
        let mut aides = vec![];
        for paquet in dossiers.chunks(1).chain(fichiers.chunks(64)) {
            if prendre(places) {
                aides.push(s.spawn(move || {
                    let b = vider_paquet(paquet, ici, limite, places);
                    places.fetch_add(1, Ordering::Relaxed);
                    b
                }));
            } else {
                b += vider_paquet(paquet, ici, limite, places);
            }
        }
        aides.into_iter().for_each(|a| b += a.join().unwrap_or(Bilan { gardes: 1, ..Default::default() }));
    });
    b
}
fn vider_paquet(contenu: &[&std::fs::DirEntry], ici: &[u16], limite: Option<SystemTime>, places: &AtomicIsize) -> Bilan {
    let mut b = Bilan::default();
    for e in contenu {
        let (f, vrai) = (e.path(), dedans(ici, &e.file_name()));
        // Lu avant de vider : enlever un fichier change la date de son dossier.
        let Ok(m) = f.symlink_metadata() else {
            b.gardes += 1;
            continue;
        };
        // Un fichier sorti d'un ZIP garde sa vieille date de modification, un fichier repris sa vieille date de création : la plus récente compte.
        let recent = limite.is_some_and(|l| [m.modified(), m.created()].into_iter().flatten().any(|d| d > l));
        let a = m.file_attributes();
        if a & DOSSIER != 0 && a & LIEN == 0 {
            let x = vider_a(&f, Some(&vrai), limite, places);
            let reste = x.gardes + x.recents > 0;
            b += x;
            if reste {
                continue;
            }
        }
        if recent {
            b.recents += 1;
            continue;
        }
        match effacer(&f, &vrai, a) {
            true if a & DOSSIER == 0 => b.octets += m.len(),
            true => {}
            false => b.gardes += 1,
        }
    }
    b
}

/// Ce que vider ce dossier libérerait, sans rien effacer. Un dossier énorme n'est compté qu'en partie.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesure {
    pub libere: u64,
    pub garde: u64,
    pub complet: bool,
}
pub fn mesurer(dossier: &Path, duree: Duration) -> Mesure {
    let (limite, fin) = (il_y_a(HEURES), Instant::now() + duree);
    let mut r = Mesure { libere: 0, garde: 0, complet: true };
    let mut pile = vec![dossier.to_path_buf()];
    while let Some(d) = pile.pop() {
        if Instant::now() >= fin {
            r.complet = false;
            break;
        }
        // Interdit, ou effacé entre-temps : on passe.
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_attributes() & DOSSIER != 0 {
                if m.file_attributes() & LIEN == 0 {
                    pile.push(e.path());
                }
            } else if [m.modified(), m.created()].into_iter().flatten().any(|x| x > limite) {
                r.garde += m.len();
            } else {
                r.libere += m.len();
            }
        }
    }
    r
}

/// Le dossier temporaire du compte ouvert, en entier (pas « C:\Users\PRENOM~1 »).
pub fn temp_ici() -> PathBuf {
    let court = HSTRING::from(std::env::temp_dir().as_os_str());
    let mut v = [0u16; 1024];
    let n = unsafe { GetLongPathNameW(&court, Some(&mut v)) } as usize;
    let s = if n > 0 && n < v.len() { String::from_utf16_lossy(&v[..n]) } else { court.to_string() };
    PathBuf::from(s.trim_end_matches('\\'))
}
/// Garde-fou : seulement un vrai dossier nommé « Temp », sur un disque de ce PC.
pub fn permis(dossier: &Path) -> bool {
    let s = dossier.to_string_lossy();
    let local = s.as_bytes().get(1..3) == Some(b":\\") && s.as_bytes()[0].is_ascii_alphabetic() && !s.split(['\\', '/']).any(|m| m == "." || m == "..");
    local && dossier.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Temp")) && dossier.symlink_metadata().is_ok_and(|m| m.file_attributes() & (LIEN | DOSSIER) == DOSSIER)
}
/// Celui de tout le monde. Déplacé ailleurs, il peut aussi contenir les affaires de la personne.
pub fn habituel(temp: &Path) -> bool {
    let s = temp.to_string_lossy().to_lowercase();
    s.ends_with("\\appdata\\local\\temp") || s.ends_with("\\windows\\temp")
}
fn dossiers(windows: &Path, utilisateur: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    for d in [windows.join("Temp"), utilisateur.to_path_buf()] {
        if permis(&d) && !v.iter().any(|x| x.as_os_str().eq_ignore_ascii_case(&d)) {
            v.push(d);
        }
    }
    v.extend(Some(windows.join("Prefetch")).filter(|p| p.is_dir()));
    v
}

// -------------------------------------------------------- Les appareils ------

fn appareils(presents: bool) -> Vec<String> {
    let genre = if presents { CM_GETIDLIST_FILTER_PRESENT } else { CM_GETIDLIST_FILTER_NONE };
    unsafe {
        let mut n = 0;
        if CM_Get_Device_ID_List_SizeW(&mut n, PCWSTR::null(), genre) != CR_SUCCESS {
            return vec![];
        }
        // Un appareil peut se brancher entre les deux questions.
        let mut v = vec![0u16; n as usize + 4096];
        if CM_Get_Device_ID_ListW(PCWSTR::null(), &mut v, genre) != CR_SUCCESS {
            return vec![];
        }
        v.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}
/// Le Bluetooth reste, pour garder les appairages, et ce que Windows crée lui-même. Les imprimantes aussi, absentes dès que l'impression est coupée, et les sorties de son, qui portent leurs réglages.
fn a_retirer(id: &str) -> bool {
    let id = id.to_uppercase();
    let famille = id.split('\\').next().unwrap_or("");
    id.contains('\\') && famille != "ROOT" && famille != "HTREE" && !famille.starts_with("BTH") && !["SWD\\PRINTENUM\\", "SWD\\MMDEVAPI\\"].iter().any(|x| id.starts_with(x))
}
/// Les traces des appareils qui ne sont plus branchés. Rien si les appareils branchés n'ont pas pu être lus : tous passeraient pour débranchés.
pub fn debranches() -> Vec<String> {
    let presents: std::collections::HashSet<String> = appareils(true).into_iter().map(|s| s.to_uppercase()).collect();
    if presents.is_empty() {
        return vec![];
    }
    appareils(false).into_iter().filter(|id| a_retirer(id) && !presents.contains(&id.to_uppercase())).collect()
}
/// Retire la trace d'un appareil débranché, comme `pnputil /remove-device`, sans lancer un programme à chaque fois.
/// Lui seul : `DiUninstallDevice` emporterait aussi ce qui en dépend, donc les appairages derrière une clé Bluetooth, et peut ouvrir une fenêtre de redémarrage.
fn oublier(id: &str) -> Rendu<()> {
    // Rebranché entre-temps : on n'y touche pas.
    if branche(id) {
        return Ok(());
    }
    effet(&format!("appareil {id} oublié"), || retirer(id, true))
}
fn branche(id: &str) -> bool {
    let mut noeud = 0;
    unsafe { CM_Locate_DevNodeW(&mut noeud, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS }
}
/// `vraiment` : faux pour tout préparer sans rien retirer.
fn retirer(id: &str, vraiment: bool) -> Result<()> {
    unsafe {
        let nom = HSTRING::from(id);
        let liste = SetupDiCreateDeviceInfoList(None, None)?;
        let mut a = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        let quoi = SP_REMOVEDEVICE_PARAMS { ClassInstallHeader: SP_CLASSINSTALL_HEADER { cbSize: size_of::<SP_CLASSINSTALL_HEADER>() as u32, InstallFunction: DIF_REMOVE }, Scope: DI_REMOVEDEVICE_GLOBAL, HwProfile: 0 };
        let r = SetupDiOpenDeviceInfoW(liste, &nom, None, 0, Some(&mut a))
            .and_then(|_| SetupDiSetClassInstallParamsW(liste, Some(&a), Some(&quoi.ClassInstallHeader), size_of_val(&quoi) as u32))
            .and_then(|_| if vraiment { SetupDiCallClassInstaller(DIF_REMOVE, liste, Some(&a)) } else { Ok(()) });
        let _ = SetupDiDestroyDeviceInfoList(liste);
        r
    }
}
fn nom_appareil(id: &str) -> String {
    unsafe {
        let mut noeud = 0;
        if CM_Locate_DevNodeW(&mut noeud, &HSTRING::from(id), CM_LOCATE_DEVNODE_PHANTOM) != CR_SUCCESS {
            return id.into();
        }
        for quoi in [CM_DRP_FRIENDLYNAME, CM_DRP_DEVICEDESC] {
            let mut v = [0u16; 512];
            let mut n = size_of_val(&v) as u32;
            if CM_Get_DevNode_Registry_PropertyW(noeud, quoi, None, Some(v.as_mut_ptr().cast()), &mut n, 0) == CR_SUCCESS {
                // « @oem1.inf,%nom%;Le nom ».
                let s = pc::u16z(&v);
                return s.rsplit(';').next().unwrap_or(&s).into();
            }
        }
    }
    id.into()
}

/// En Go, une décimale au plus, avec un point.
fn espace_libre() -> f64 {
    let disque = format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()));
    let mut n = 0;
    let _ = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(disque), Some(&mut n), None, None) };
    (n as f64 / (1u64 << 30) as f64 * 10.0).round() / 10.0
}

// ------------------------------------------------------- Le compte rendu ------

/// Toujours en français, comme la 1.11.3 l'écrivait.
fn taille(octets: u64) -> String {
    if octets >= 1 << 30 { format!("{:.1} Go", octets as f64 / (1u64 << 30) as f64).replace('.', ",") } else { format!("{:.0} Mo", octets as f64 / (1u64 << 20) as f64) }
}
fn ligne_dossier(d: &Path, b: &Bilan) -> String {
    let mut gardes = vec![];
    if b.recents > 0 {
        gardes.push(format!("{} de moins de {HEURES} heures", b.recents));
    }
    if b.gardes > 0 {
        gardes.push(format!("{} en cours d'utilisation", b.gardes));
    }
    let gardes = if gardes.is_empty() { String::new() } else { format!(". Gardés : {}", gardes.join(", ")) };
    format!("[OK] {} : {} libérés{gardes}", d.display(), taille(b.octets))
}
/// Ce qui est parti, puis ce qui n'a pas marché : les deux arrivent, sur deux disques.
fn lignes_case(f: &disque::Fait) -> Vec<String> {
    let nom = disque::nom(&f.cle);
    let mut v = vec![];
    if f.octets > 0 {
        v.push(format!("[OK] {nom} : {} libérés", taille(f.octets)));
    } else if f.inconnu {
        v.push(format!("[OK] {nom} : vidé"));
    }
    v.extend(f.souci.as_ref().map(|s| match s {
        disque::Souci::Refus(e) => format!("[--] {nom} : Windows a refusé ({e})"),
        disque::Souci::Muet => format!("[!] {nom} : pas de réponse"),
    }));
    v
}
const AUTRE_COMPTE: &str = "pas touché, l'autorisation vient d'un autre compte";
/// L'autorisation a été donnée avec un autre compte que celui de la personne.
fn autre_compte() -> bool {
    let c = pc::COMPTE.read().unwrap_or_else(|e| e.into_inner());
    !c.is_empty() && *c != pc::sid()
}
fn duree(d: Duration) -> String {
    if d.as_secs() >= 60 { format!("{} min {} s", d.as_secs() / 60, d.as_secs() % 60) } else { format!("{} s", (d.as_secs_f32().ceil() as u32).max(1)) }
}
fn tout_faire(etapes: &[&str], cases: &[String], disques: Option<&[String]>, utilisateur: &Path, dire: &mut dyn FnMut(String)) -> Rendu<()> {
    let avant = espace_libre();
    if etapes.contains(&"Temp") {
        dire("== Fichiers temporaires".into());
        let windows = PathBuf::from(std::env::var("SystemRoot").map_err(|e| e.to_string())?);
        for d in dossiers(&windows, utilisateur) {
            // Prefetch n'appartient à aucun programme ouvert : Windows le refait tout seul.
            let limite = if d.ends_with("Prefetch") { None } else { Some(il_y_a(HEURES)) };
            let b = effet(&format!("vider {}", d.display()), || Ok::<_, String>(vider(&d, limite)))?;
            dire(ligne_dossier(&d, &b));
        }
    }
    if etapes.contains(&"Peripheriques") {
        dire("== Périphériques débranchés".into());
        let trouves = debranches();
        trouves.iter().for_each(|id| _ = oublier(id));
        let mut restants = if trouves.is_empty() { vec![] } else { debranches() };
        // Ceux qui résistent : l'outil de Windows, une fois.
        if !restants.is_empty() {
            restants.iter().take(20).for_each(|id| _ = pc::faire_commande(&pc::systeme32("pnputil.exe"), &["/remove-device", id], 30));
            restants = debranches();
        }
        dire(format!("[OK] {} retirés sur {}", trouves.len().saturating_sub(restants.len()), trouves.len()));
        restants.iter().for_each(|id| dire(format!("[--] Non retiré : {}", nom_appareil(id))));
    }
    if etapes.contains(&"Disque") {
        dire("== Nettoyage de disque".into());
        if cases.is_empty() {
            dire("[!] Aucune case cochée : rien n'a été nettoyé".into());
        } else {
            let autre = autre_compte();
            let (laissees, cases): (Vec<String>, Vec<String>) = cases.iter().cloned().partition(|c| autre && disque::personnelle(c));
            laissees.iter().for_each(|c| dire(format!("[--] {} : {AUTRE_COMPTE}", disque::nom(c))));
            let suite = std::cell::RefCell::new(&mut *dire);
            let (partis, temps) = disque::vider(&cases, disques, &mut |f| lignes_case(&f).into_iter().for_each(|l| (suite.borrow_mut())(l)), &mut || (suite.borrow_mut())("== Nettoyage de Windows Update : Windows fait ce tri, ça peut être long".into()))?;
            dire("== En tout".into());
            totaux(&partis, temps).into_iter().for_each(&mut *dire);
        }
    }
    dire(format!("ESPACE {avant} {}", espace_libre()));
    Ok(())
}
/// Avec plusieurs disques, chacun a sa ligne.
fn totaux(partis: &BTreeMap<String, u64>, temps: Duration) -> Vec<String> {
    let mut v: Vec<String> = if partis.len() > 1 { partis.iter().map(|(d, n)| format!("[OK] {d} : {} libérés", taille(*n))).collect() } else { vec![] };
    v.push(format!("[OK] {} libérés en tout, en {}", taille(partis.values().sum()), duree(temps)));
    v
}
/// Pendant un essai : les mêmes lignes, sans rien toucher.
fn faire_semblant(etapes: &[&str], cases: &[String], disques: Option<&[String]>, utilisateur: &Path, dire: &mut dyn FnMut(String)) -> Rendu<()> {
    let pause = || std::thread::sleep(Duration::from_millis(1200));
    if etapes.contains(&"Temp") {
        dire("== Fichiers temporaires".into());
        pause();
        dire(ligne_dossier(Path::new("C:\\Windows\\Temp"), &Bilan { octets: 3 << 20, ..Default::default() }));
        dire(ligne_dossier(utilisateur, &Bilan { octets: 12 << 30, recents: 41, gardes: 27 }));
    }
    if etapes.contains(&"Peripheriques") {
        dire("== Périphériques débranchés".into());
        pause();
        dire("[OK] 2 retirés sur 3".into());
        dire("[--] Non retiré : Clé USB".into());
    }
    if etapes.contains(&"Disque") {
        dire("== Nettoyage de disque".into());
        pause();
        if cases.is_empty() {
            dire("[!] Aucune case cochée : rien n'a été nettoyé".into());
        }
        cases.iter().enumerate().flat_map(|(n, c)| lignes_case(&disque::Fait { cle: c.clone(), octets: if n % 2 == 0 { (n as u64 + 1) * 40 << 20 } else { 0 }, inconnu: n == 5, souci: [(3, disque::Souci::Refus("0x80070005".into())), (7, disque::Souci::Muet)].into_iter().find(|x| x.0 == n).map(|x| x.1), ..Default::default() })).for_each(&mut *dire);
        dire("== En tout".into());
        let partis = disques.unwrap_or_default().iter().enumerate().map(|(n, d)| (d.clone(), if n == 0 { 1200 << 20 } else { 30 << 20 })).collect();
        totaux(&partis, Duration::from_secs(3)).into_iter().for_each(&mut *dire);
    }
    dire("ESPACE 1428.7 1440".into());
    Ok(())
}

// ------------------------------------------------------ Avec les droits ------

struct Voulu {
    etapes: Vec<&'static str>,
    cases: Vec<String>,
    /// `None` : tous.
    disques: Option<Vec<String>>,
    temp: PathBuf,
}
/// Vérifiés ici aussi : ces droits ne servent qu'à ces trois étapes, dans ces dossiers. Les cases et les disques le sont par `disque::vider`.
fn verifier(arg: &Value) -> Rendu<Voulu> {
    let voulues: Vec<String> = liste(&arg["etapes"]).into_iter().map(mot).collect();
    let etapes: Vec<&str> = ETAPES.into_iter().filter(|e| voulues.iter().any(|v| v == e)).collect();
    if etapes.is_empty() || etapes.len() != voulues.len() {
        return Err("étapes inconnues".into());
    }
    let mots = |v: &Value| liste(v).into_iter().map(mot).collect::<Vec<_>>();
    Ok(Voulu { etapes, cases: mots(&arg["cases"]), disques: arg["disques"].is_array().then(|| mots(&arg["disques"])), temp: PathBuf::from(mot(&arg["temp"])) })
}
/// L'autorisation est donnée : relance Opti Monor à part, avec ces droits, et rend tout de suite la main. Rend son numéro.
pub fn lancer(arg: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    verifier(arg)?;
    let _ = std::fs::create_dir_all(d.donnee(""));
    for f in [COMPTE, REPONSE] {
        let _ = std::fs::remove_file(d.donnee(f));
    }
    // Resté là, il passerait pour celui de ce nettoyage-ci.
    if d.donnee(COMPTE).exists() {
        return Err(t("Le dernier compte rendu est ouvert ailleurs : ferme-le, puis réessaie."));
    }
    if pc::a_blanc() {
        let _ = effet(&format!("nettoyer {}", arg["etapes"]), || Ok::<(), String>(()));
        let (arg, d) = (arg.clone(), d.clone());
        std::thread::spawn(move || travailler(&arg, &d, &mut |_| ()));
        return Ok(json!(std::process::id()));
    }
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Celui de la personne, pas celui qui a donné l'autorisation.
    let compte = Some(pc::COMPTE.read().unwrap_or_else(|e| e.into_inner()).clone()).filter(|c| !c.is_empty()).unwrap_or_else(pc::sid);
    let p = effet("lancer le nettoyage", || {
        std::process::Command::new(&exe)
            .args(["--admin", "nettoyer-suite", "--arg", &arg.to_string(), "--dossier", &d.0.to_string_lossy(), "--sid", &compte, "--reponse", &d.donnee(REPONSE).to_string_lossy()])
            .creation_flags(0x0800_0000)
            .spawn()
            .map(|p| p.id())
    })?;
    Ok(json!(p))
}
/// Le nettoyage lui-même. Écrit ligne par ligne : si une étape échoue, le compte rendu garde les précédentes. PID et FIN : la fenêtre sait qu'il travaille encore, même rouverte entre-temps.
pub fn travailler(arg: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    use std::io::Write;
    let v = verifier(arg)?;
    let mut f = std::fs::OpenOptions::new().create_new(true).append(true).open(d.donnee(COMPTE)).map_err(|e| e.to_string())?;
    let mut dire = |s: String| {
        let _ = f.write_all(format!("{s}\r\n").as_bytes());
    };
    dire(format!("\u{feff}PID {}", std::process::id()));
    let faire = if pc::a_blanc() { faire_semblant } else { tout_faire };
    let r = faire(&v.etapes, &v.cases, v.disques.as_deref(), &v.temp, &mut dire);
    if let Err(e) = r {
        dire(format!("[!] {e}"));
    }
    dire("FIN".into());
    Ok(Value::Null)
}

// --------------------------------------------------------- Ce que lit la fenêtre ------

/// Une ligne du compte rendu, dans la langue de l'application. Le nom d'une case et une taille se traduisent aussi.
fn traduire(l: &str) -> String {
    let case = || {
        let (debut, reste) = l.split_once(" : ")?;
        let (signe, nom) = debut.split_once("] ")?;
        let quoi = match reste.split_once(" libérés") {
            Some((n, "")) => tf("%1 libérés", &[&taille_traduite(n)]),
            Some((n, suite)) => {
                let gardes: Vec<String> = suite.strip_prefix(". Gardés : ")?.split(", ").map(|x| match x.split_once(" de moins de ") {
                    Some((n, h)) => tf("%1 de moins de %2", &[&n, &crate::langue::lire(h)]),
                    None => crate::langue::lire(x),
                }).collect();
                tf("%1 libérés. Gardés : %2", &[&taille_traduite(n), &gardes.join(", ")])
            }
            None if ["vidé", "pas de réponse", AUTRE_COMPTE].contains(&reste) => t(reste),
            None => tf("Windows a refusé (%1)", &[&reste.strip_prefix("Windows a refusé (")?.strip_suffix(')')?]),
        };
        let traduit = disque::traduire(nom).unwrap_or_else(|| nom.into());
        Some(format!("{signe}] {traduit}{}{quoi}", if crate::langue::anglais() { ": " } else { " : " }))
    };
    let total = || {
        let (n, temps) = l.strip_prefix("[OK] ")?.split_once(" libérés en tout, en ")?;
        Some(tf("[OK] %1 libérés en tout, en %2", &[&taille_traduite(n), &temps]))
    };
    case().or_else(total).unwrap_or_else(|| crate::langue::lire(l))
}
fn taille_traduite(s: &str) -> String {
    if crate::langue::anglais() { s.replace(" Go", " GB").replace(" Mo", " MB").replace(',', ".") } else { s.into() }
}
/// Où en est le compte rendu, dans la langue de l'application.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rapport {
    pub lignes: Vec<String>,
    /// Le nom de l'étape en cours.
    pub etape: String,
    /// Elle vide encore les dossiers temporaires, ou n'a pas commencé.
    pub temp: bool,
    pub fini: bool,
    /// Le programme qui l'écrit travaille encore.
    pub vivant: bool,
    pub debut: i64,
    pub date: i64,
}
impl Rapport {
    /// « Espace libre sur C : 1428,7 Go → 1440 Go. »
    pub fn bilan(&self) -> String {
        let nombres = self.lignes.iter().find_map(|l| {
            let mut m = l.strip_prefix("ESPACE ")?.split_whitespace();
            Some((m.next()?, m.next()?))
        });
        let virgule = |n: &str| if crate::langue::anglais() { n.to_string() } else { n.replace('.', ",") };
        match nombres {
            Some((a, b)) => crate::langue::tf("Espace libre sur %1 : %2 Go → %3 Go.", &[&std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).trim_end_matches(':'), &virgule(a), &virgule(b)]),
            None => t("Il s'est arrêté avant la fin."),
        }
    }
}
/// Le nettoyage lancé par cette version ou par la 1.11.3.
fn en_marche(pid: u32) -> bool {
    if pid == 0 || (pid == std::process::id() && !pc::a_blanc()) {
        return false;
    }
    let nous = std::env::current_exe().ok().and_then(|e| Some(e.file_stem()?.to_string_lossy().into_owned())).unwrap_or_default();
    crate::systeme::processus(&["powershell", &nous]).iter().any(|p| p.numero == pid)
}
pub fn lire(d: &Dossier) -> Option<Rapport> {
    let f = d.donnee(COMPTE);
    let texte = pc::decoder(&std::fs::read(&f).ok()?);
    let brutes: Vec<&str> = texte.trim_start_matches('\u{feff}').lines().filter(|l| !l.is_empty()).collect();
    let etape = brutes.iter().rev().find_map(|l| l.strip_prefix("== ")).unwrap_or("");
    let pid = brutes.first().and_then(|l| l.strip_prefix("PID ")).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    let m = f.metadata().ok()?;
    let secondes = |x: std::io::Result<SystemTime>| x.ok().map_or(0, crate::dates::de_fichier);
    Some(Rapport {
        etape: crate::langue::lire(etape),
        temp: etape.is_empty() || etape == "Fichiers temporaires",
        fini: brutes.contains(&"FIN"),
        vivant: en_marche(pid),
        debut: secondes(m.created()),
        date: secondes(m.modified()),
        lignes: brutes.into_iter().map(traduire).collect(),
    })
}
/// La réponse du travail fini ne sert à personne.
pub fn ranger(d: &Dossier) {
    std::thread::sleep(Duration::from_millis(500));
    let _ = std::fs::remove_file(d.donnee(REPONSE));
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::fs;

    /// Un faux dossier à soi, effacé à la fin.
    struct Faux(PathBuf);
    impl Faux {
        fn nouveau(nom: &str) -> Faux {
            let d = std::env::temp_dir().join(format!("OptiMonorEssai-{nom}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Faux(d)
        }
        fn fichier(&self, nom: &str, octets: usize, heures: u64) -> PathBuf {
            let f = self.0.join(nom);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(&f, vec![0; octets]).unwrap();
            vieillir(&f, heures);
            f
        }
    }
    impl Drop for Faux {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn vieillir(f: &Path, heures: u64) {
        use std::os::windows::fs::FileTimesExt;
        let quand = il_y_a(heures);
        let x = fs::OpenOptions::new().access_mode(FILE_WRITE_ATTRIBUTES.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0).open(f).unwrap();
        x.set_times(fs::FileTimes::new().set_modified(quand).set_created(quand)).unwrap();
    }
    fn jonction(lien: &Path, vers: &Path) {
        let s = pc::commande(&pc::systeme32("cmd.exe"), &["/c", "mklink", "/J", &lien.display().to_string(), &vers.display().to_string()], 20).unwrap();
        assert_eq!(s.code, 0, "{}", s.erreur);
    }

    #[test]
    fn vide_sans_suivre_les_liens() {
        let (faux, dehors) = (Faux::nouveau("vider"), Faux::nouveau("dehors"));
        let precieux = dehors.fichier("photos\\une.jpg", 10, 99);
        faux.fichier("vieux.tmp", 1000, 20);
        faux.fichier("neuf.tmp", 50, 1);
        faux.fichier("dossier\\vieux.tmp", 500, 20);
        faux.fichier("mixte\\neuf.tmp", 5, 1);
        faux.fichier("mixte\\vieux.tmp", 7, 20);
        let protege = faux.fichier("protege.tmp", 3, 20);
        let mut p = fs::metadata(&protege).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&protege, p).unwrap();
        // Une date de création récente suffit à le garder, comme un fichier sorti d'un ZIP.
        let zip = faux.fichier("zip.tmp", 9, 20);
        fs::File::options().write(true).open(&zip).unwrap().set_modified(il_y_a(1000)).unwrap();
        let ouvert = faux.fichier("ouvert.tmp", 11, 20);
        let _tenu = fs::OpenOptions::new().read(true).share_mode(1).open(&ouvert).unwrap();
        let lien = faux.0.join("lien");
        jonction(&lien, &dehors.0);
        vieillir(&lien, 20);
        for d in ["dossier", "mixte"] {
            vieillir(&faux.0.join(d), 20);
        }

        let m = mesurer(&faux.0, Duration::from_secs(10));
        assert_eq!(m, Mesure { libere: 1000 + 500 + 7 + 3 + 9 + 11, garde: 55, complet: true }, "le lien n'est pas compté");
        assert!(!mesurer(&faux.0, Duration::ZERO).complet);

        let b = vider(&faux.0, Some(il_y_a(HEURES)));
        assert_eq!(b, Bilan { octets: 1000 + 500 + 7 + 3 + 9, gardes: 1, recents: 2 });
        assert!(precieux.is_file(), "ce qui est derrière un lien ne bouge pas");
        assert!(lien.symlink_metadata().is_err(), "le lien, lui, est retiré");
        let mut reste: Vec<String> = fs::read_dir(&faux.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        reste.sort();
        assert_eq!(reste, ["mixte", "neuf.tmp", "ouvert.tmp"]);
        // Un lien donné comme dossier : refusé.
        jonction(&lien, &dehors.0);
        assert_eq!(vider(&lien, None), Bilan { gardes: 1, ..Default::default() });
        assert!(precieux.is_file());
        // Un dossier changé en lien pendant le nettoyage : son chemin mène dehors, rien n'y est effacé.
        let ici = dedans(&endroit(&tenir(&faux.0).unwrap()).unwrap(), "lien".as_ref());
        assert_eq!(vider_a(&lien.join("photos"), Some(&dedans(&ici, "photos".as_ref())), None, &AtomicIsize::new(0)), Bilan { gardes: 1, ..Default::default() });
        assert!(!effacer(&lien.join("photos\\une.jpg"), &dedans(&dedans(&ici, "photos".as_ref()), "une.jpg".as_ref()), 0));
        assert!(precieux.is_file());
        fs::remove_dir(&lien).unwrap();
        // Sans limite, comme Prefetch : tout part, sauf ce qui sert.
        assert_eq!(vider(&faux.0, None), Bilan { octets: 55, gardes: 1, recents: 0 });
        assert!(faux.0.is_dir(), "le dossier lui-même reste");
        assert_eq!(vider(&faux.0.join("absent"), None).gardes, 1);
    }

    /// Beaucoup de fichiers, à plusieurs : le compte reste juste, et c'est plus rapide que seul. `cargo test vite -- --ignored --nocapture` pour le temps.
    #[test]
    fn beaucoup_de_fichiers() {
        let faux = Faux::nouveau("beaucoup");
        for n in 0..400 {
            faux.fichier(&format!("d{}\\s{}\\{n}.tmp", n % 7, n % 3), 10, if n % 10 == 0 { 1 } else { 20 });
        }
        fs::create_dir_all(faux.0.join("vide\\vide")).unwrap();
        for d in ["vide\\vide", "vide"] {
            vieillir(&faux.0.join(d), 20);
        }
        assert_eq!(vider(&faux.0, Some(il_y_a(HEURES))), Bilan { octets: 3600, gardes: 0, recents: 40 });
        assert!(!faux.0.join("vide").exists());
        assert_eq!(vider(&faux.0, None), Bilan { octets: 400, ..Default::default() });
        assert_eq!(fs::read_dir(&faux.0).unwrap().count(), 0);
    }
    #[test]
    #[ignore = "mesure un temps"]
    fn vite() {
        for (qui, aides) in [("seul", 0), ("à plusieurs", 7), ("seul", 0), ("à plusieurs", 7)] {
            let faux = Faux::nouveau("vite");
            std::thread::scope(|s| {
                for t in 0..8 {
                    let faux = &faux;
                    s.spawn(move || (0..60).for_each(|d| {
                        let d = faux.0.join(format!("{t}-{d}"));
                        fs::create_dir_all(&d).unwrap();
                        (0..40).for_each(|n| fs::write(d.join(n.to_string()), [0; 6000]).unwrap());
                    }));
                }
            });
            let t = Instant::now();
            let b = vider_a(&faux.0, None, Some(SystemTime::now() + Duration::from_secs(60)), &AtomicIsize::new(aides));
            println!("{qui} : {:?} pour 19200 fichiers, {:?}", t.elapsed(), b);
        }
    }

    #[test]
    fn seulement_les_dossiers_prevus() {
        let faux = Faux::nouveau("windows");
        for d in ["Temp", "Prefetch", "moi\\Temp", "moi\\Documents"] {
            fs::create_dir_all(faux.0.join(d)).unwrap();
        }
        let noms = |moi: &str| dossiers(&faux.0, &if moi.is_empty() { PathBuf::new() } else { faux.0.join(moi) }).iter().map(|d| d.strip_prefix(&faux.0).unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(noms("moi\\Temp"), ["Temp", "moi\\Temp", "Prefetch"]);
        assert_eq!(noms("moi\\Documents"), ["Temp", "Prefetch"], "seulement un dossier nommé Temp");
        assert_eq!(noms("temp"), ["Temp", "Prefetch"], "une seule fois");
        assert_eq!(noms("moi\\..\\moi\\Temp"), ["Temp", "Prefetch"]);
        assert_eq!(noms(""), ["Temp", "Prefetch"]);
        jonction(&faux.0.join("lien-Temp"), &faux.0.join("moi\\Documents"));
        fs::create_dir_all(faux.0.join("autre")).unwrap();
        jonction(&faux.0.join("autre\\Temp"), &faux.0.join("moi\\Documents"));
        assert_eq!(noms("autre\\Temp"), ["Temp", "Prefetch"], "jamais un lien");
        for d in ["lien-Temp", "autre\\Temp"] {
            fs::remove_dir(faux.0.join(d)).unwrap();
        }
        assert!(habituel(Path::new("C:\\Users\\Zoé\\AppData\\Local\\Temp")) && !habituel(Path::new("D:\\Temp")));
        assert!(!permis(Path::new("\\\\serveur\\Temp")) && !permis(Path::new("Temp")));
    }

    #[test]
    fn les_appareils() {
        for (id, oui) in [("USB\\VID_046D&PID_C547\\1", true), ("HID\\X\\1", true), ("ROOT\\SYSTEM\\1", false), ("htree\\ROOT\\0", false), ("BTHENUM\\DEV_1\\2", false), ("BTHLE\\DEV\\1", false), ("BTH\\MS\\1", false), ("SWD\\X\\1", true), ("SWD\\PRINTENUM\\{1}", false), ("swd\\mmdevapi\\{0}", false), ("rien", false)] {
            assert_eq!(a_retirer(id), oui, "{id}");
        }
        let v = debranches();
        println!("{} appareils débranchés, le premier : {}", v.len(), v.first().map(|i| nom_appareil(i)).unwrap_or_default());
        assert!(v.len() < appareils(false).len());
    }

    #[test]
    fn lignes_des_cases() {
        let fait = |cle: &str, octets, erreur: Option<&str>| lignes_case(&disque::Fait { cle: cle.into(), octets, souci: erreur.map(|e| disque::Souci::Refus(e.into())), ..Default::default() });
        assert!(fait("Recycle Bin", 0, None).is_empty(), "rien à dire");
        assert_eq!(fait("Recycle Bin", 5 << 20, Some("0x1")), ["[OK] Corbeille : 5 Mo libérés", "[--] Corbeille : Windows a refusé (0x1)"], "un disque vidé, un autre non");
        assert_eq!(lignes_case(&disque::Fait { cle: "Recycle Bin".into(), inconnu: true, souci: Some(disque::Souci::Muet), ..Default::default() }), ["[OK] Corbeille : vidé", "[!] Corbeille : pas de réponse"]);
        let l = [fait("Recycle Bin", 1_300_000_000, None).remove(0), fait("Update Cleanup", 0, Some("0x80070005")).remove(0), "[OK] 1,2 Go libérés en tout, en 3 s".into(), "== Nettoyage de disque".into()];
        crate::langue::forcer(None);
        assert_eq!(l.iter().map(|x| traduire(x)).collect::<Vec<_>>(), ["[OK] Corbeille : 1,2 Go libérés", "[--] Nettoyage de Windows Update : Windows a refusé (0x80070005)", "[OK] 1,2 Go libérés en tout, en 3 s", "== Nettoyage de disque"]);
        // La langue est la même pour tous les tests : celui en anglais se passe dans un programme à part.
        let ok = std::process::Command::new(std::env::current_exe().unwrap()).args(["--ignored", "--exact", "nettoyer::essais::lignes_en_anglais"]).output().unwrap();
        assert!(ok.status.success() && String::from_utf8_lossy(&ok.stdout).contains("1 passed"), "{}", String::from_utf8_lossy(&ok.stdout));
        assert_eq!([0, 300, 2100, 125_000].map(|ms| duree(Duration::from_millis(ms))), ["1 s", "1 s", "3 s", "2 min 5 s"]);
    }
    /// Prépare le retrait de chaque appareil débranché de ce PC, sans en retirer aucun.
    #[test]
    #[ignore = "lit ce PC"]
    fn retraits_prepares() {
        let v = debranches();
        println!("{} débranchés", v.len());
        for id in &v {
            assert!(!branche(id) && retirer(id, false).is_ok(), "{id}");
        }
        assert_eq!(debranches().len(), v.len());
        assert!(retirer("USB\\RIEN\\0", false).is_err() && branche("HTREE\\ROOT\\0"));
    }
    #[test]
    #[ignore = "lancé par lignes_des_cases"]
    fn lignes_en_anglais() {
        crate::langue::forcer(Some(""));
        let l = ["[OK] Corbeille : 1,2 Go libérés", "[--] Nettoyage de Windows Update : Windows a refusé (0x80070005)", "[OK] 1,2 Go libérés en tout, en 3 s", "== Nettoyage de disque", "[OK] Autre Logiciel : 3 Mo libérés"];
        assert_eq!(traduire("== Nettoyage de Windows Update : Windows fait ce tri, ça peut être long"), "== Windows Update Cleanup: Windows does this sorting, it can take a while");
        assert_eq!(traduire(&ligne_dossier(Path::new("C:\\T"), &Bilan { octets: 3 << 30, recents: 41, gardes: 27 })), "[OK] C:\\T: 3.0 GB freed. Kept: 41 less than 12 hours old, 27 in use");
        assert_eq!(traduire(&ligne_dossier(Path::new("C:\\T"), &Bilan { octets: 3 << 20, recents: 0, gardes: 1 })), "[OK] C:\\T: 3 MB freed. Kept: 1 in use");
        assert_eq!([format!("[--] Corbeille : {AUTRE_COMPTE}"), "[!] Miniatures : pas de réponse".into(), "[OK] Corbeille : vidé".into(), "== En tout".into()].map(|x| traduire(&x)), ["[--] Recycle Bin: not touched, the permission comes from another account", "[!] Thumbnails: no answer", "[OK] Recycle Bin: cleared", "== Total"]);
        assert_eq!(l.map(traduire), ["[OK] Recycle Bin: 1.2 GB freed", "[--] Windows Update Cleanup: Windows refused (0x80070005)", "[OK] 1.2 GB freed in total, in 3 s", "== Disk cleanup", "[OK] Autre Logiciel: 3 MB freed"]);
    }
    #[test]
    fn compte_rendu() {
        crate::langue::forcer(None);
        assert_eq!(ligne_dossier(Path::new("C:\\T"), &Bilan { octets: 12_134_567_890, recents: 2, gardes: 1 }), "[OK] C:\\T : 11,3 Go libérés. Gardés : 2 de moins de 12 heures, 1 en cours d'utilisation");
        assert_eq!(ligne_dossier(Path::new("C:\\T"), &Bilan::default()), "[OK] C:\\T : 0 Mo libérés");
        let faux = Faux::nouveau("compte");
        let d = Dossier(faux.0.clone());
        assert_eq!(lire(&d), None);
        assert!(verifier(&json!({ "etapes": ["Temp", "Autre"], "temp": "C:\\x\\Temp" })).is_err() && verifier(&json!({ "etapes": [] })).is_err());
        fs::create_dir_all(d.donnee("")).unwrap();
        let ecrire = |s: &str| fs::write(d.donnee(COMPTE), format!("\u{feff}{s}")).unwrap();
        // Celui qui l'écrivait n'est plus là.
        ecrire("PID 4\r\n== Fichiers temporaires\r\n");
        let r = lire(&d).unwrap();
        assert_eq!((r.etape.as_str(), r.temp, r.fini, r.vivant), ("Fichiers temporaires", true, false, false));
        assert_eq!(r.bilan(), "Il s'est arrêté avant la fin.");
        ecrire("PID 4\r\n== Fichiers temporaires\r\n[OK] x\r\n== Nettoyage de disque Windows\r\n[OK] Terminé\r\nESPACE 1428.7 1440\r\nFIN\r\n");
        let r = lire(&d).unwrap();
        assert!(r.fini && !r.temp && r.lignes.len() == 7);
        assert!(r.bilan().ends_with(" : 1428,7 Go → 1440 Go."));
        assert!((0..60).contains(&(crate::dates::ici() - r.date)), "{}", r.date);
        assert!(espace_libre() > 0.0);
    }
}
