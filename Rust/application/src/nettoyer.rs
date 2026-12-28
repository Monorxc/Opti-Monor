//! Le nettoyage, comme Nettoyage.ps1 : dossiers temporaires, appareils débranchés, nettoyage de disque de Windows. Il travaille avec les droits, dans un Opti Monor à part : la fenêtre peut se fermer, le compte rendu (`nettoyage.txt`, écrit en français au fur et à mesure) est leur seul lien.
use crate::donnees::*;
use crate::langue::t;
use crate::pc::{self, Rendu};
use serde_json::json;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Storage::FileSystem::*;

pub const COMPTE: &str = "nettoyage.txt";
/// Ce que rend le travail à part, une fois fini : personne n'attend cette réponse, elle est effacée.
const REPONSE: &str = "nettoyage-reponse.txt";
/// Les cases enregistrées dans l'outil de Windows : son réglage nº 50.
const CASES: u32 = 50;
/// Dans les dossiers temporaires : un programme ouvert peut encore se servir de ce qu'il vient d'y mettre.
pub const HEURES: u64 = 12;
pub const ETAPES: [&str; 3] = ["Temp", "Peripheriques", "Disque"];
const VOLUMES: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VolumeCaches";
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
fn ecrivable(f: &Path, attributs: u32) {
    if attributs & FILE_ATTRIBUTE_READONLY.0 != 0 {
        let _ = unsafe { SetFileAttributesW(&HSTRING::from(f.as_os_str()), FILE_ATTRIBUTE_NORMAL) };
    }
}
/// Vide un dossier sans supprimer le dossier lui-même (il garde ses droits). Les fichiers utilisés, et ce qui est plus récent que `limite`, restent en place. Un lien vers un autre dossier est retiré, jamais suivi.
pub fn vider(dossier: &Path, limite: Option<SystemTime>) -> Bilan {
    let mut b = Bilan::default();
    let contenu = tenir(dossier).and_then(|tenu| Some((tenu, std::fs::read_dir(dossier).ok()?)));
    let Some((_tenu, contenu)) = contenu else {
        b.gardes += 1;
        return b;
    };
    for e in contenu.flatten() {
        let f = e.path();
        // Lu avant de vider : enlever un fichier change la date de son dossier.
        let Ok(m) = f.symlink_metadata() else {
            b.gardes += 1;
            continue;
        };
        // Un fichier sorti d'un ZIP garde sa vieille date de modification, un fichier repris sa vieille date de création : la plus récente compte.
        let recent = limite.is_some_and(|l| [m.modified(), m.created()].into_iter().flatten().any(|d| d > l));
        let a = m.file_attributes();
        if a & DOSSIER != 0 && a & LIEN == 0 {
            let x = vider(&f, limite);
            b.octets += x.octets;
            b.gardes += x.gardes;
            b.recents += x.recents;
            if x.gardes + x.recents > 0 {
                continue;
            }
        }
        if recent {
            b.recents += 1;
            continue;
        }
        ecrivable(&f, a);
        let r = if a & DOSSIER != 0 { std::fs::remove_dir(&f) } else { std::fs::remove_file(&f) };
        match r {
            Ok(()) if a & DOSSIER == 0 => b.octets += m.len(),
            Ok(()) => {}
            Err(_) => b.gardes += 1,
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
/// Le Bluetooth reste, pour garder les appairages, et ce que Windows crée lui-même.
fn a_retirer(id: &str) -> bool {
    let id = id.to_uppercase();
    let famille = id.split('\\').next().unwrap_or("");
    id.contains('\\') && famille != "ROOT" && famille != "HTREE" && !famille.starts_with("BTH")
}
/// Les traces des appareils qui ne sont plus branchés. Rien si les appareils branchés n'ont pas pu être lus : tous passeraient pour débranchés.
pub fn debranches() -> Vec<String> {
    let presents: std::collections::HashSet<String> = appareils(true).into_iter().map(|s| s.to_uppercase()).collect();
    if presents.is_empty() {
        return vec![];
    }
    appareils(false).into_iter().filter(|id| a_retirer(id) && !presents.contains(&id.to_uppercase())).collect()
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

// ------------------------------------------------ Le nettoyage de disque ------

fn case() -> String {
    format!("StateFlags{CASES:04}")
}
fn cases_choisies() -> bool {
    pc::cles(VOLUMES).iter().any(|k| pc::lire_nombre(&format!("{VOLUMES}\\{k}"), &case()) == Some(2))
}
/// Les petits rapports d'écran bleu restent : l'onglet Événements y trouve le pilote en cause. Le gros MEMORY.DMP, lui, peut partir.
fn proteger_rapports() -> Rendu<bool> {
    let cle = format!("{VOLUMES}\\System error minidump files");
    if pc::lire_nombre(&cle, &case()) != Some(2) {
        return Ok(false);
    }
    pc::ecrire(&cle, &case(), &pc::Reg::Mot(0)).map(|_| true)
}
/// Attend la fin, aussi longtemps qu'il faut : la personne y choisit ses cases.
fn cleanmgr(option: &str) -> Rendu<()> {
    let exe = pc::systeme32("cleanmgr.exe");
    effet(&format!("cleanmgr /{option}:{CASES}"), || std::process::Command::new(exe).arg(format!("/{option}:{CASES}")).status().map(|_| ()))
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
fn tout_faire(etapes: &[&str], utilisateur: &Path, dire: &mut dyn FnMut(String)) -> Rendu<()> {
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
        for id in &trouves {
            let _ = pc::faire_commande(&pc::systeme32("pnputil.exe"), &["/remove-device", id], 120);
        }
        let restants = if trouves.is_empty() { vec![] } else { debranches() };
        dire(format!("[OK] {} retirés sur {}", trouves.len().saturating_sub(restants.len()), trouves.len()));
        restants.iter().for_each(|id| dire(format!("[--] Non retiré : {}", nom_appareil(id))));
    }
    if etapes.contains(&"Disque") {
        dire("== Nettoyage de disque Windows".into());
        if !cases_choisies() {
            // Premier usage : choix des cases.
            cleanmgr("sageset")?;
        }
        if proteger_rapports()? {
            dire("[OK] Rapports d'écran bleu gardés, pour l'onglet Événements".into());
        }
        if cases_choisies() {
            cleanmgr("sagerun")?;
            dire("[OK] Terminé".into());
        } else {
            dire("[!] Aucune case cochée : rien n'a été nettoyé".into());
        }
    }
    dire(format!("ESPACE {avant} {}", espace_libre()));
    Ok(())
}
/// Pendant un essai : les mêmes lignes, sans rien toucher.
fn faire_semblant(etapes: &[&str], utilisateur: &Path, dire: &mut dyn FnMut(String)) -> Rendu<()> {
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
        dire("== Nettoyage de disque Windows".into());
        pause();
        dire("[!] Aucune case cochée : rien n'a été nettoyé".into());
    }
    dire("ESPACE 1428.7 1440".into());
    Ok(())
}

// ------------------------------------------------------ Avec les droits ------

/// Vérifiés ici aussi : ces droits ne servent qu'à ces trois étapes, dans ces dossiers.
fn verifier(arg: &Value) -> Rendu<(Vec<&'static str>, PathBuf)> {
    let voulues: Vec<String> = liste(&arg["etapes"]).into_iter().map(mot).collect();
    let etapes: Vec<&str> = ETAPES.into_iter().filter(|e| voulues.iter().any(|v| v == e)).collect();
    if etapes.is_empty() || etapes.len() != voulues.len() {
        return Err("étapes inconnues".into());
    }
    Ok((etapes, PathBuf::from(mot(&arg["temp"]))))
}
/// L'autorisation est donnée : relance Opti Monor à part, avec ces droits, et rend tout de suite la main. Rend son numéro.
pub fn lancer(arg: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    verifier(arg)?;
    let _ = std::fs::create_dir_all(d.donnee(""));
    for f in [COMPTE, REPONSE] {
        let _ = std::fs::remove_file(d.donnee(f));
    }
    if pc::a_blanc() {
        let _ = effet(&format!("nettoyer {}", arg["etapes"]), || Ok::<(), String>(()));
        let (arg, d) = (arg.clone(), d.clone());
        std::thread::spawn(move || travailler(&arg, &d, &mut |_| ()));
        return Ok(json!(std::process::id()));
    }
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let p = effet("lancer le nettoyage", || {
        std::process::Command::new(&exe)
            .args(["--admin", "nettoyer-suite", "--arg", &arg.to_string(), "--dossier", &d.0.to_string_lossy(), "--sid", &pc::sid(), "--reponse", &d.donnee(REPONSE).to_string_lossy()])
            .creation_flags(0x0800_0000)
            .spawn()
            .map(|p| p.id())
    })?;
    Ok(json!(p))
}
/// Le nettoyage lui-même. Écrit ligne par ligne : si une étape échoue, le compte rendu garde les précédentes. PID et FIN : la fenêtre sait qu'il travaille encore, même rouverte entre-temps.
pub fn travailler(arg: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    use std::io::Write;
    let (etapes, temp) = verifier(arg)?;
    let mut f = std::fs::OpenOptions::new().create_new(true).append(true).open(d.donnee(COMPTE)).map_err(|e| e.to_string())?;
    let mut dire = |s: String| {
        let _ = f.write_all(format!("{s}\r\n").as_bytes());
    };
    dire(format!("\u{feff}PID {}", std::process::id()));
    let r = if pc::a_blanc() { faire_semblant(&etapes, &temp, &mut dire) } else { tout_faire(&etapes, &temp, &mut dire) };
    if let Err(e) = r {
        dire(format!("[!] {e}"));
    }
    dire("FIN".into());
    Ok(Value::Null)
}

// --------------------------------------------------------- Ce que lit la fenêtre ------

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
    /// « Espace libre sur C: : 1428.7 Go → 1440 Go. »
    pub fn bilan(&self) -> String {
        let nombres = self.lignes.iter().find_map(|l| {
            let mut m = l.strip_prefix("ESPACE ")?.split_whitespace();
            Some((m.next()?, m.next()?))
        });
        match nombres {
            Some((a, b)) => crate::langue::tf("Espace libre sur %1 : %2 Go → %3 Go.", &[&std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()), &a, &b]),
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
        lignes: brutes.into_iter().map(crate::langue::lire).collect(),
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
        fs::remove_dir(&lien).unwrap();
        // Sans limite, comme Prefetch : tout part, sauf ce qui sert.
        assert_eq!(vider(&faux.0, None), Bilan { octets: 55, gardes: 1, recents: 0 });
        assert!(faux.0.is_dir(), "le dossier lui-même reste");
        assert_eq!(vider(&faux.0.join("absent"), None).gardes, 1);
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
        assert!(!permis(Path::new("\\\\serveur\\Temp")) && !permis(Path::new("Temp")));
    }

    #[test]
    fn les_appareils() {
        for (id, oui) in [("USB\\VID_046D&PID_C547\\1", true), ("HID\\X\\1", true), ("ROOT\\SYSTEM\\1", false), ("htree\\ROOT\\0", false), ("BTHENUM\\DEV_1\\2", false), ("BTHLE\\DEV\\1", false), ("BTH\\MS\\1", false), ("SWD\\X\\1", true), ("rien", false)] {
            assert_eq!(a_retirer(id), oui, "{id}");
        }
        let v = debranches();
        println!("{} appareils débranchés, le premier : {}", v.len(), v.first().map(|i| nom_appareil(i)).unwrap_or_default());
        assert!(v.len() < appareils(false).len());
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
        assert!(r.bilan().ends_with(" : 1428.7 Go → 1440 Go."));
        assert!((0..60).contains(&(crate::dates::ici() - r.date)), "{}", r.date);
        assert!(espace_libre() > 0.0);
    }
}
