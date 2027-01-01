//! Le nettoyage de disque, sans l'outil de Windows (cleanmgr). Cet outil n'est qu'une fenêtre : le vrai travail est fait par de petits nettoyeurs que Windows range dans le registre.
//! Ils sont appelés ici directement, plusieurs à la fois : les mêmes choses partent, sans l'attente. Les cases sont celles de cleanmgr.
use crate::donnees::{effet, Dossier, Value};
use crate::langue::t;
use crate::pc::{self, Rendu};
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::{CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Com::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::LegacyWindowsEnvironmentFeatures::*;
use windows::Win32::UI::Shell::SHLoadIndirectString;

const VOLUMES: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VolumeCaches";
/// Les cases déjà choisies dans l'outil de Windows : son réglage nº 50, celui de « Clean Up Tout-en-un ».
const CASES: &str = "StateFlags0050";
/// Les choix faits ici : `{ "Recycle Bin": true, "Disques": { "D:\\": false } }`. Ceux de l'outil de Windows ne sont jamais changés.
const CHOIX: &str = "nettoyage.json";
const DISQUES: &str = "Disques";
/// Jamais proposés. Les petits rapports d'écran bleu servent à l'onglet Événements, et le dossier Téléchargements est à la personne : il ne se vide pas en passant.
const JAMAIS: [&str; 2] = ["System error minidump files", "DownloadsFolder"];
fn jamais(cle: &str) -> bool {
    dans(&JAMAIS, cle)
}
/// Rien ne les ramène. Cochées d'avance dans l'outil de Windows, elles sont demandées une fois ici avant d'être vidées.
const SANS_RETOUR: [&str; 7] = ["Windows ESD installation files", "Recycle Bin", "Previous Installations", "Old ChkDsk Files", "User file versions", "Device Driver Packages", "Upgrade Discarded Files"];
/// Celles du compte qui travaille : avec l'autorisation d'un autre compte, ce serait les siennes.
const PERSONNELLES: [&str; 7] = ["Recycle Bin", "User file versions", "Thumbnail Cache", "Internet Cache Files", "D3D Shader Cache", "Offline Pages Files", "Temporary Sync Files"];
fn dans(liste: &[&str], cle: &str) -> bool {
    liste.iter().any(|x| x.eq_ignore_ascii_case(cle))
}
pub fn personnelle(cle: &str) -> bool {
    dans(&PERSONNELLES, cle)
}
/// Le plus long : Windows compare toutes ses mises à jour. Il passe en premier, pendant que les autres avancent.
const LONG: &str = "Update Cleanup";
const ENSEMBLE: usize = 6;

/// Le nom de Windows, le nôtre, ce que c'est, et si c'est conseillé. Dans l'ordre où la page les montre.
const CONNUS: &[(&str, &str, &str, bool)] = &[
    (LONG, "Nettoyage de Windows Update", "Les anciennes mises à jour, que Windows garde après les avoir remplacées. C'est la partie la plus longue quand il y en a : Windows fait ce tri lui-même.", true),
    ("Windows Defender", "Antivirus Microsoft Defender", "Ses copies de travail. La protection ne change pas.", true),
    ("Temporary Files", "Fichiers temporaires de Windows", "Ceux qui n'ont pas servi depuis sept jours, et les journaux de Windows. Le reste part avec l'étape « Fichiers temporaires », en haut.", true),
    ("Delivery Optimization Files", "Fichiers d'optimisation de livraison", "Des morceaux de mises à jour que Windows partage avec d'autres PC.", true),
    ("Internet Cache Files", "Fichiers Internet temporaires", "Ceux de Windows et de ses applis, pas ceux de Chrome ou de Firefox.", true),
    ("D3D Shader Cache", "Cache de nuanceur DirectX", "Le cache des jeux. Refait par chaque jeu : le premier lancement suivant peut saccader un peu.", false),
    ("Thumbnail Cache", "Miniatures", "Les petites images des photos et des vidéos. Windows les refait quand tu rouvres un dossier.", true),
    ("Recycle Bin", "Corbeille", "Ce qu'elle contient ne pourra plus être repris.", false),
    ("Windows Error Reporting Files", "Rapports d'erreurs Windows", "Ce que Windows note quand un programme plante.", true),
    ("System error memory dump files", "Vidage mémoire d'erreurs système", "Le gros rapport d'écran bleu, MEMORY.DMP. Les petits rapports sont toujours gardés, pour l'onglet Événements.", true),
    ("Setup Log Files", "Journaux d'installation", "Ce que Windows a noté pendant son installation.", true),
    ("Diagnostic Data Viewer database files", "Données de diagnostic", "La copie que Windows garde de ce qu'il envoie à Microsoft.", true),
    ("Feedback Hub Archive log files", "Journaux du Hub de commentaires", "", true),
    ("Downloaded Program Files", "Fichiers programmes téléchargés", "D'anciens modules de sites web, pour Internet Explorer. Ce n'est pas ton dossier Téléchargements.", true),
    ("Active Setup Temp Folders", "Dossiers temporaires d'installation", "Laissés par d'anciennes installations.", true),
    ("RetailDemo Offline Content", "Démonstration pour les magasins", "", true),
    ("BranchCache", "Fichiers partagés en entreprise", "BranchCache : ne sert que sur le réseau d'une entreprise.", true),
    ("Language Pack", "Langues de Windows qui ne servent pas", "", false),
    ("Old ChkDsk Files", "Anciens fichiers Chkdsk", "Les restes d'une réparation de disque. Ils peuvent contenir des morceaux de tes fichiers récupérés.", false),
    ("User file versions", "Historique des fichiers", "Les anciennes versions de tes fichiers, en attente d'être copiées par Windows.", false),
    ("Device Driver Packages", "Packages de pilotes de périphériques", "Les anciens pilotes. Tu ne pourras plus revenir au pilote d'avant.", false),
    ("Previous Installations", "Précédentes installations de Windows", "Le dossier Windows.old. Tu ne pourras plus revenir à la version d'avant.", false),
    ("Windows ESD installation files", "Fichiers d'installation Windows ESD", "« Réinitialiser ce PC » en a besoin.", false),
    ("Temporary Setup Files", "Fichiers d'installation temporaires de Windows", "", false),
    ("Upgrade Discarded Files", "Fichiers ignorés par la mise à niveau de Windows", "Des fichiers que Windows n'a pas su où remettre : ils peuvent être à toi.", false),
    ("Windows Upgrade Log Files", "Journaux de la mise à niveau de Windows", "Ils servent à comprendre une mise à niveau ratée.", false),
    ("Windows Reset Log Files", "Journaux de réinitialisation", "", false),
    ("Temporary Sync Files", "Restes de synchronisation", "", false),
    ("Offline Pages Files", "Pages web hors connexion", "", false),
    ("Content Indexer Cleaner", "Ancien index de recherche", "", false),
];
pub const TEXTES: &[(&str, &str)] = &[
    ("Nettoyage de Windows Update", "Windows Update Cleanup"),
    ("Les anciennes mises à jour, que Windows garde après les avoir remplacées. C'est la partie la plus longue quand il y en a : Windows fait ce tri lui-même.", "Old updates, which Windows keeps after replacing them. This is the longest part when there is something to clear: Windows does the sorting itself."),
    ("Antivirus Microsoft Defender", "Microsoft Defender Antivirus"),
    ("Ses copies de travail. La protection ne change pas.", "Its working copies. Protection does not change."),
    ("Fichiers temporaires de Windows", "Windows temporary files"),
    ("Ceux qui n'ont pas servi depuis sept jours, et les journaux de Windows. Le reste part avec l'étape « Fichiers temporaires », en haut.", "Those that have not been used for seven days, and the Windows logs. The rest goes with the \"Temporary files\" step, above."),
    ("Fichiers d'optimisation de livraison", "Delivery Optimization Files"),
    ("Des morceaux de mises à jour que Windows partage avec d'autres PC.", "Pieces of updates that Windows shares with other PCs."),
    ("Fichiers Internet temporaires", "Temporary Internet Files"),
    ("Ceux de Windows et de ses applis, pas ceux de Chrome ou de Firefox.", "Those of Windows and its apps, not those of Chrome or Firefox."),
    ("Cache de nuanceur DirectX", "DirectX Shader Cache"),
    ("Le cache des jeux. Refait par chaque jeu : le premier lancement suivant peut saccader un peu.", "The game cache. Rebuilt by each game: the next first launch may stutter a little."),
    ("Miniatures", "Thumbnails"),
    ("Les petites images des photos et des vidéos. Windows les refait quand tu rouvres un dossier.", "The small pictures of your photos and videos. Windows makes them again when you open a folder."),
    ("Corbeille", "Recycle Bin"),
    ("Ce qu'elle contient ne pourra plus être repris.", "What it contains can no longer be restored."),
    ("Rapports d'erreurs Windows", "Windows error reports"),
    ("Ce que Windows note quand un programme plante.", "What Windows writes down when a program crashes."),
    ("Vidage mémoire d'erreurs système", "System error memory dump files"),
    ("Le gros rapport d'écran bleu, MEMORY.DMP. Les petits rapports sont toujours gardés, pour l'onglet Événements.", "The large blue screen report, MEMORY.DMP. The small reports are always kept, for the Events tab."),
    ("Journaux d'installation", "Setup log files"),
    ("Ce que Windows a noté pendant son installation.", "What Windows wrote down while it was being installed."),
    ("Données de diagnostic", "Diagnostic data"),
    ("La copie que Windows garde de ce qu'il envoie à Microsoft.", "The copy Windows keeps of what it sends to Microsoft."),
    ("Journaux du Hub de commentaires", "Feedback Hub logs"),
    ("Fichiers programmes téléchargés", "Downloaded Program Files"),
    ("D'anciens modules de sites web, pour Internet Explorer. Ce n'est pas ton dossier Téléchargements.", "Old website add-ons, for Internet Explorer. This is not your Downloads folder."),
    ("Dossiers temporaires d'installation", "Temporary setup folders"),
    ("Laissés par d'anciennes installations.", "Left behind by old installations."),
    ("Démonstration pour les magasins", "Store demo content"),
    ("Fichiers partagés en entreprise", "Files shared inside a company"),
    ("BranchCache : ne sert que sur le réseau d'une entreprise.", "BranchCache: only used on a company network."),
    ("Langues de Windows qui ne servent pas", "Unused Windows languages"),
    ("Anciens fichiers Chkdsk", "Old Chkdsk files"),
    ("Les restes d'une réparation de disque. Ils peuvent contenir des morceaux de tes fichiers récupérés.", "What a disk repair left behind. They may contain recovered pieces of your files."),
    ("Historique des fichiers", "File History"),
    ("Les anciennes versions de tes fichiers, en attente d'être copiées par Windows.", "Old versions of your files, waiting to be copied by Windows."),
    ("Packages de pilotes de périphériques", "Device driver packages"),
    ("Les anciens pilotes. Tu ne pourras plus revenir au pilote d'avant.", "Old drivers. You will no longer be able to go back to the previous driver."),
    ("Précédentes installations de Windows", "Previous Windows installations"),
    ("Le dossier Windows.old. Tu ne pourras plus revenir à la version d'avant.", "The Windows.old folder. You will no longer be able to go back to the previous version."),
    ("Fichiers d'installation Windows ESD", "Windows ESD installation files"),
    ("« Réinitialiser ce PC » en a besoin.", "\"Reset this PC\" needs them."),
    ("Fichiers d'installation temporaires de Windows", "Temporary Windows installation files"),
    ("Fichiers ignorés par la mise à niveau de Windows", "Files discarded by Windows upgrade"),
    ("Des fichiers que Windows n'a pas su où remettre : ils peuvent être à toi.", "Files Windows did not know where to put back: they may be yours."),
    ("Journaux de la mise à niveau de Windows", "Windows upgrade log files"),
    ("Ils servent à comprendre une mise à niveau ratée.", "They help understand a failed upgrade."),
    ("Journaux de réinitialisation", "Reset logs"),
    ("Restes de synchronisation", "Sync leftovers"),
    ("Pages web hors connexion", "Offline web pages"),
    ("Ancien index de recherche", "Old search index"),
    ("Ajouté par un autre logiciel.", "Added by another program."),
    ("Nettoyage de Windows Update : Windows fait ce tri, ça peut être long", "Windows Update Cleanup: Windows does this sorting, it can take a while"),
    ("== Nettoyage de Windows Update : Windows fait ce tri, ça peut être long", "== Windows Update Cleanup: Windows does this sorting, it can take a while"),
];

// ----------------------------------------------------------- Les cases ------

#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    /// Son nom dans le registre : celui que Windows et le réglage nº 50 connaissent.
    pub cle: String,
    /// En français : c'est aussi ce qu'écrit le compte rendu.
    pub nom: String,
    pub quoi: String,
    pub choisie: bool,
    /// Rien ne ramène ce qu'elle vide, ou bien on ne sait pas ce que c'est.
    pub sans_retour: bool,
    /// Cochée par le réglage de Windows, et rien ne la ramène : à demander avant.
    pub a_demander: bool,
}
/// Une valeur comme « @C:\Windows\System32\x.dll,-12 » : le texte qu'elle désigne.
fn texte_windows(s: &str) -> String {
    let mut v = [0u16; 512];
    if s.starts_with('@') && unsafe { SHLoadIndirectString(&HSTRING::from(s), &mut v, None) }.is_ok() { pc::u16z(&v) } else { s.into() }
}
/// `choix` : ce que la personne a choisi ici. Sans choix : les cases du réglage nº 50, s'il y en a. Sinon ce qui est conseillé.
fn ranger(presents: &[String], choix: &Value, windows: &BTreeMap<String, bool>, nommer: &dyn Fn(&str) -> String) -> Vec<Case> {
    let connue = |cle: &str| CONNUS.iter().position(|x| x.0.eq_ignore_ascii_case(cle));
    let deja = windows.values().any(|x| *x);
    let mut v: Vec<(usize, Case)> = presents.iter().filter(|cle| !jamais(cle)).map(|cle| {
        let n = connue(cle);
        let (nom, quoi, conseil) = n.map_or_else(|| (nommer(cle), "Ajouté par un autre logiciel.".to_string(), false), |n| (CONNUS[n].1.into(), CONNUS[n].2.into(), CONNUS[n].3));
        let ici = choix[cle.as_str()].as_bool();
        let choisie = ici.unwrap_or(if deja { windows.get(cle).copied().unwrap_or(false) } else { conseil });
        let sans_retour = n.is_none() || dans(&SANS_RETOUR, cle);
        (n.unwrap_or(usize::MAX), Case { cle: cle.clone(), nom, quoi, choisie, sans_retour, a_demander: choisie && ici.is_none() && sans_retour })
    }).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.nom.cmp(&b.1.nom)));
    v.into_iter().map(|x| x.1).collect()
}
pub fn cases(d: &Dossier) -> Vec<Case> {
    let presents = pc::cles(VOLUMES);
    let windows = presents.iter().map(|k| (k.clone(), pc::lire_nombre(&format!("{VOLUMES}\\{k}"), CASES) == Some(2))).collect();
    ranger(&presents, &d.lire(CHOIX), &windows, &|k| Some(texte_windows(&pc::lire_texte(&format!("{VOLUMES}\\{k}"), "Display"))).filter(|s| !s.is_empty()).unwrap_or_else(|| k.into()))
}
fn garder(d: &Dossier, f: impl FnOnce(&mut Value)) -> std::result::Result<(), String> {
    let mut v = d.lire(CHOIX);
    if !v.is_object() {
        v = json!({});
    }
    f(&mut v);
    d.ecrire(CHOIX, &v).map_err(|e| e.to_string())
}
pub fn choisir(d: &Dossier, cles: &[String], oui: bool) -> std::result::Result<(), String> {
    garder(d, |v| cles.iter().for_each(|c| v[c.as_str()] = json!(oui)))
}
pub fn choisir_disque(d: &Dossier, racine: &str, oui: bool) -> std::result::Result<(), String> {
    garder(d, |v| {
        if !v[DISQUES].is_object() {
            v[DISQUES] = json!({});
        }
        v[DISQUES][racine] = json!(oui);
    })
}
pub fn est_long(cle: &str) -> bool {
    cle.eq_ignore_ascii_case(LONG)
}
/// Le compte rendu porte le nom français : c'est lui qui est traduit à la lecture.
pub fn nom(cle: &str) -> String {
    CONNUS.iter().find(|x| x.0.eq_ignore_ascii_case(cle)).map_or_else(|| cle.into(), |x| x.1.into())
}
/// Le nom d'une case, traduit. `None` : ce n'est pas une case connue.
pub fn traduire(nom: &str) -> Option<String> {
    CONNUS.iter().any(|x| x.1 == nom).then(|| t(nom))
}
pub fn dire_quoi(c: &Case) -> String {
    if c.quoi.is_empty() { String::new() } else { t(&c.quoi) }
}

// ------------------------------------------- Les nettoyeurs de Windows ------

/// Ce que les fils à part racontent : la case, et un signe de vie ou sa fin sur un disque.
enum Nouvelle {
    Vivant(usize),
    Fini(usize, String, Part),
}
/// Une case sur un disque.
#[derive(Default)]
struct Part {
    octets: u64,
    /// Vidée, sans que Windows sache dire combien.
    inconnu: bool,
    souci: Option<Souci>,
}
/// Les nettoyeurs disent où ils en sont, et ne marchent pas sans personne à qui le dire.
#[implement(IEmptyVolumeCacheCallBack)]
struct Oreille(usize, Sender<Nouvelle>);
impl IEmptyVolumeCacheCallBack_Impl for Oreille_Impl {
    fn ScanProgress(&self, _: u64, _: u32, _: &PCWSTR) -> Result<()> {
        let _ = self.1.send(Nouvelle::Vivant(self.0));
        Ok(())
    }
    fn PurgeProgress(&self, _: u64, _: u64, _: u32, _: &PCWSTR) -> Result<()> {
        let _ = self.1.send(Nouvelle::Vivant(self.0));
        Ok(())
    }
}

/// Un nettoyeur ouvert pour un disque. La clé du registre et les deux noms doivent rester là tant qu'il sert.
struct Nettoyeur {
    objet: IEmptyVolumeCache,
    cle: HKEY,
    disque: HSTRING,
    nom: HSTRING,
}
impl Nettoyeur {
    /// `None` : il n'a rien à faire sur ce disque.
    fn ouvrir(racine: HKEY, chemin: &str, nom: &str, disque: &str) -> Result<Option<Nettoyeur>> {
        unsafe {
            let mut cle = HKEY::default();
            RegOpenKeyExW(racine, &HSTRING::from(chemin), None, KEY_READ, &mut cle).ok()?;
            let mut brut = [0u16; 64];
            let mut n = size_of_val(&brut) as u32;
            let lu = RegGetValueW(cle, None, None, RRF_RT_REG_SZ, None, Some(brut.as_mut_ptr().cast()), Some(&mut n)).ok();
            let objet = lu.and_then(|_| CLSIDFromString(PCWSTR(brut.as_ptr()))).and_then(|id| CoCreateInstance::<_, IEmptyVolumeCache>(&id, None, CLSCTX_INPROC_SERVER));
            let objet = match objet {
                Ok(o) => o,
                Err(e) => {
                    let _ = RegCloseKey(cle);
                    return Err(e);
                }
            };
            let moi = Nettoyeur { objet, cle, disque: disque.into(), nom: nom.into() };
            let (disque, nom) = (PCWSTR(moi.disque.as_ptr()), PCWSTR(moi.nom.as_ptr()));
            let (mut a, mut b, mut c) = (PWSTR::null(), PWSTR::null(), PWSTR::null());
            // La personne a déjà dit oui dans Opti Monor.
            let mut drapeaux = EVCF_USERCONSENTOBTAINED;
            // Appelés à la main : « oui » et « rien à faire » sont deux réussites différentes, que l'appel ordinaire confond.
            let r = match moi.objet.cast::<IEmptyVolumeCache2>() {
                Ok(o) => (Interface::vtable(&o).InitializeEx)(o.as_raw(), cle, disque, nom, &mut a, &mut b, &mut c, &mut drapeaux),
                Err(_) => (Interface::vtable(&moi.objet).Initialize)(moi.objet.as_raw(), cle, disque, &mut a, &mut b, &mut drapeaux),
            };
            [a, b, c].into_iter().for_each(|x| CoTaskMemFree(Some(x.0 as *const _)));
            r.ok()?;
            Ok((r == S_OK).then_some(moi))
        }
    }
    /// `None` : il ne sait pas combien.
    fn occupe(&self, oreille: &IEmptyVolumeCacheCallBack) -> Result<Option<u64>> {
        let mut n = 0u64;
        let r = unsafe { (Interface::vtable(&self.objet).GetSpaceUsed)(self.objet.as_raw(), &mut n, oreille.as_raw()) };
        // Ici, « réussi mais faux » veut dire que le calcul a raté.
        if r == S_FALSE { Err(Error::from_hresult(r)) } else { r.ok().map(|_| (n != u64::MAX).then_some(n)) }
    }
    /// −1 : tout ce qu'il a trouvé.
    fn vider(&self, oreille: &IEmptyVolumeCacheCallBack) -> Result<()> {
        unsafe { (Interface::vtable(&self.objet).Purge)(self.objet.as_raw(), u64::MAX, oreille.as_raw()) }.ok()
    }
}
impl Drop for Nettoyeur {
    fn drop(&mut self) {
        unsafe {
            let mut drapeaux = EMPTY_VOLUME_CACHE_FLAGS(0);
            let _ = (Interface::vtable(&self.objet).Deactivate)(self.objet.as_raw(), &mut drapeaux);
            let _ = RegCloseKey(self.cle);
        }
    }
}

// ----------------------------------------------------------- Les disques ------

/// Celui de Windows : « C:\ ».
fn systeme() -> String {
    format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase())
}
/// Un disque en ligne (Google Drive...) se dit fixe, mais n'occupe aucune place sur un vrai disque : ce qui est dessus n'est pas sur ce PC.
fn vrai_disque(racine: &str) -> bool {
    const MORCEAUX: u32 = 0x0056_0000; // IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS
    let nom = HSTRING::from(format!("\\\\.\\{}", racine.trim_end_matches('\\')));
    let Ok(h) = (unsafe { CreateFileW(&nom, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }) else { return false };
    // Un nombre de morceaux, puis pour chacun : le disque, le début, la longueur.
    let (mut lu, mut recu) = ([0u64; 4], 0u32);
    let r = unsafe { DeviceIoControl(h, MORCEAUX, None, 0, Some(lu.as_mut_ptr().cast()), 32, Some(&mut recu), None) };
    let _ = unsafe { CloseHandle(h) };
    match r {
        Ok(()) => lu[0] as u32 > 0 && lu[3] > 0,
        // Étalé sur plusieurs disques : trop long pour cette réponse, donc bien réel.
        Err(e) => e.code() == ERROR_MORE_DATA.to_hresult(),
    }
}
/// Celui de Windows, puis les autres disques du PC. Ni les clés USB, ni les disques en ligne.
fn disques() -> Vec<String> {
    choisis(&[3])
}
/// Par genre : 3, un disque fixe ; 2, une clé USB ou une carte.
fn choisis(genres: &[u32]) -> Vec<String> {
    let mut v = vec![systeme()];
    let presents = unsafe { GetLogicalDrives() };
    for n in 0..26u8 {
        let d = format!("{}:\\", (b'A' + n) as char);
        if presents & (1 << n) != 0 && d != v[0] && genres.contains(&unsafe { GetDriveTypeW(&HSTRING::from(d.as_str())) }) && vrai_disque(&d) {
            v.push(d);
        }
    }
    v
}
/// Un disque à nettoyer, ou à laisser.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lecteur {
    /// « D:\ »
    pub racine: String,
    /// Le nom que la personne lui a donné.
    pub nom: String,
    pub libre: u64,
    pub total: u64,
    pub windows: bool,
    pub choisi: bool,
}
pub fn lecteurs(d: &Dossier) -> Vec<Lecteur> {
    decrire(disques(), &d.lire(CHOIX))
}
/// Aussi les clés USB et les cartes, si quelque chose est dedans.
pub fn tous_les_lecteurs() -> Vec<Lecteur> {
    decrire(choisis(&[3, 2]), &Value::Null).into_iter().filter(|l| l.total > 0).collect()
}
fn decrire(v: Vec<String>, choix: &Value) -> Vec<Lecteur> {
    let systeme = systeme();
    v.into_iter().map(|racine| {
        let (r, mut nom, mut libre, mut total) = (HSTRING::from(racine.as_str()), [0u16; 261], 0, 0);
        unsafe {
            let _ = GetVolumeInformationW(&r, Some(&mut nom), None, None, None, None);
            let _ = GetDiskFreeSpaceExW(&r, Some(&mut libre), Some(&mut total), None);
        }
        let choisi = choix[DISQUES][racine.as_str()].as_bool().unwrap_or(true);
        Lecteur { nom: pc::u16z(&nom), libre, total, windows: racine == systeme, choisi, racine }
    }).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Souci {
    /// Ce que Windows a répondu.
    Refus(String),
    /// Il n'a plus rien dit depuis longtemps.
    Muet,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fait {
    pub cle: String,
    pub octets: u64,
    /// Quelque chose est parti, sans que Windows sache dire combien.
    pub inconnu: bool,
    pub souci: Option<Souci>,
    /// Combien sur chaque disque, quand il y en a.
    pub sur: BTreeMap<String, u64>,
}
struct Travail {
    racine: isize,
    chemin: String,
    cles: Vec<String>,
    disques: Vec<String>,
    vider: bool,
}
impl Travail {
    fn un(&self, n: usize, disque: &str, dire: &Sender<Nouvelle>) -> Part {
        let (racine, cle) = (HKEY(self.racine as *mut _), &self.cles[n]);
        let chemin = format!("{}\\{cle}", self.chemin);
        let refus = |e: Error| Some(Souci::Refus(format!("0x{:08X}", e.code().0)));
        // Beaucoup ne connaissent que le disque de Windows, et le disent par une erreur sur les autres.
        let rate = |e: Error| Part { souci: refus(e).filter(|_| disque == systeme()), ..Default::default() };
        let oreille: IEmptyVolumeCacheCallBack = Oreille(n, dire.clone()).into();
        let moi = match Nettoyeur::ouvrir(racine, &chemin, cle, disque) {
            Ok(Some(x)) => x,
            Ok(None) => return Part::default(),
            Err(e) => return rate(e),
        };
        let avant = match moi.occupe(&oreille) {
            Ok(x) => x,
            Err(e) => return rate(e),
        };
        if !self.vider || avant == Some(0) {
            return Part { octets: avant.unwrap_or(0), inconnu: avant.is_none(), souci: None };
        }
        let r = moi.vider(&oreille);
        drop(moi);
        // Regarder ce qui reste : un fichier ouvert n'est pas parti. Pas pour les mises à jour, dont le tri recommencerait.
        let reste = if est_long(cle) { if r.is_ok() { Some(0) } else { avant } } else { Nettoyeur::ouvrir(racine, &chemin, cle, disque).ok().flatten().map_or(Some(0), |x| x.occupe(&oreille).ok().flatten()) };
        let octets = avant.zip(reste.or(if r.is_ok() { Some(0) } else { avant })).map_or(0, |(a, b)| a.saturating_sub(b));
        Part { octets, inconnu: avant.is_none() && r.is_ok(), souci: r.err().and_then(refus) }
    }
    /// Le programme de Windows qui s'occupe d'une case. Beaucoup en partagent un.
    fn programme(&self, cle: &str) -> String {
        let racine = if HKEY(self.racine as *mut _) == HKEY_CURRENT_USER { "HKCU:" } else { "HKLM:" };
        let id = pc::lire_texte(&format!("{racine}\\{}\\{cle}", self.chemin), "");
        let dll = pc::lire_texte(&format!("HKLM:\\SOFTWARE\\Classes\\CLSID\\{id}\\InprocServer32"), "");
        if dll.is_empty() { id } else { dll }.to_lowercase()
    }
}
/// Chaque case sur chaque disque. Les cases d'un même programme passent l'une après l'autre, comme chez Windows ; les différents programmes, en même temps.
/// `dire` reçoit chaque case finie, `attendre` est appelé quand il ne reste que les anciennes mises à jour.
/// `silence` : sans aucun signe de vie pendant ce temps, on n'attend plus (le premier pour les cases ordinaires, le second pour les mises à jour).
fn passer(t: Travail, silence: [Duration; 2], dire: &mut dyn FnMut(Fait), attendre: &mut dyn FnMut()) {
    let mut groupes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (n, cle) in t.cles.iter().enumerate() {
        groupes.entry(t.programme(cle)).or_default().push(n);
    }
    let mut groupes: Vec<Vec<usize>> = groupes.into_values().collect();
    groupes.sort_by_key(|g| !g.iter().any(|n| est_long(&t.cles[*n])));
    let combien = groupes.len().min(ENSEMBLE);
    let mut faits: Vec<Fait> = t.cles.iter().map(|c| Fait { cle: c.clone(), ..Default::default() }).collect();
    let mut restent: BTreeMap<usize, usize> = (0..t.cles.len()).map(|n| (n, t.disques.len())).collect();
    let (t, file) = (Arc::new(t), Arc::new(Mutex::new(VecDeque::from(groupes))));
    let (parler, ecouter) = std::sync::mpsc::channel();
    for _ in 0..combien {
        let (t, file, parler) = (t.clone(), file.clone(), parler.clone());
        // Un fil bloqué est laissé là : il s'arrête avec le programme.
        std::thread::spawn(move || {
            // Chaque nettoyeur vit dans un fil à lui, comme dans l'outil de Windows.
            let pret = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
            loop {
                let Some(groupe) = file.lock().unwrap_or_else(PoisonError::into_inner).pop_front() else { break };
                for n in groupe {
                    for disque in &t.disques {
                        let p = t.un(n, disque, &parler);
                        let _ = parler.send(Nouvelle::Fini(n, disque.clone(), p));
                    }
                }
            }
            if pret {
                unsafe { CoUninitialize() };
            }
        });
    }
    drop(parler);
    let long = |n: usize| est_long(&t.cles[n]) as usize;
    let (mut signes, mut prevenu) = ([Instant::now(); 2], false);
    while !restent.is_empty() {
        if !prevenu && restent.keys().all(|n| long(*n) == 1) {
            prevenu = true;
            attendre();
        }
        let nouvelle = ecouter.recv_timeout(silence[0].min(Duration::from_secs(1)));
        // Plus personne au bout : tous les fils se sont arrêtés.
        let seuls = matches!(nouvelle, Err(RecvTimeoutError::Disconnected));
        match nouvelle {
            Ok(Nouvelle::Vivant(n)) => signes[long(n)] = Instant::now(),
            Ok(Nouvelle::Fini(n, disque, p)) => {
                signes[long(n)] = Instant::now();
                // Trop tard : on ne l'attendait plus.
                let Some(disques) = restent.get_mut(&n) else { continue };
                *disques -= 1;
                let (f, fini) = (&mut faits[n], *disques == 0);
                (f.octets, f.inconnu) = (f.octets + p.octets, f.inconnu | p.inconnu);
                f.souci = f.souci.take().or(p.souci);
                if p.octets > 0 {
                    f.sur.insert(disque, p.octets);
                }
                if fini {
                    restent.remove(&n);
                    dire(faits[n].clone());
                }
            }
            Err(_) => {}
        }
        // Regardé à chaque tour : une case bavarde ne cache pas le silence des autres.
        let muets: Vec<usize> = restent.keys().copied().filter(|n| seuls || signes[long(*n)].elapsed() >= silence[long(*n)]).collect();
        for n in muets {
            restent.remove(&n);
            faits[n].souci = Some(Souci::Muet);
            dire(faits[n].clone());
        }
    }
}
/// Opti Monor relancé pour mesurer (`--disque`) : répond en JSON et rend vrai. Un nettoyeur qui planterait n'emporte pas la fenêtre avec lui.
pub fn executer(args: &[String]) -> bool {
    if args.first().is_none_or(|a| a != "--disque") {
        return false;
    }
    windows::core::link!("kernel32.dll" "system" fn SetErrorMode(mode: u32) -> u32);
    unsafe { SetErrorMode(3) };
    // Sans les cases jamais proposées : le dossier Téléchargements peut être énorme.
    let cles: Vec<String> = pc::cles(VOLUMES).into_iter().filter(|c| !jamais(c)).collect();
    println!("{}", json!(mesurer(&cles)));
    true
}
/// Pour chaque disque, ce que chaque case y libérerait.
pub type Tailles = BTreeMap<String, BTreeMap<String, u64>>;
/// Mesure sans rien effacer. À lancer à part. Sans les droits, Windows ne dit rien de ses anciennes mises à jour.
pub fn tailles() -> Option<Tailles> {
    let exe = std::env::current_exe().ok()?;
    let s = pc::commande(&exe.to_string_lossy(), &["--disque"], 30).ok()?;
    serde_json::from_str(s.texte.trim()).ok()
}
fn mesurer(cles: &[String]) -> Tailles {
    let disques = disques();
    let mut v: Tailles = disques.iter().map(|d| (d.clone(), BTreeMap::new())).collect();
    passer(travail(cles.to_vec(), disques, false), [Duration::from_secs(15); 2], &mut |f| for (d, n) in f.sur {
        v.entry(d).or_default().insert(f.cle.clone(), n);
    }, &mut || ());
    v
}
fn travail(cles: Vec<String>, disques: Vec<String>, vider: bool) -> Travail {
    Travail { racine: HKEY_LOCAL_MACHINE.0 as isize, chemin: VOLUMES.trim_start_matches("HKLM:\\").into(), cles, disques, vider }
}
/// Vide les cases données, sur les disques donnés (`None` : tous). Refuse ce que Windows ne connaît pas, et ce qui ne se vide jamais. Rend ce qui est parti de chaque disque, et le temps passé.
/// `attendre` : il ne reste que les anciennes mises à jour, qui peuvent être longues.
pub fn vider(cles: &[String], sur: Option<&[String]>, dire: &mut dyn FnMut(Fait), attendre: &mut dyn FnMut()) -> Rendu<(BTreeMap<String, u64>, Duration)> {
    let bonnes: Vec<String> = pc::cles(VOLUMES).into_iter().filter(|p| cles.iter().any(|c| c.eq_ignore_ascii_case(p)) && !jamais(p)).collect();
    let disques: Vec<String> = disques().into_iter().filter(|d| sur.is_none_or(|v| v.iter().any(|x| x.eq_ignore_ascii_case(d)))).collect();
    if disques.is_empty() {
        return Err("aucun disque choisi n'est là".into());
    }
    let (debut, mut partis) = (Instant::now(), disques.iter().map(|d| (d.clone(), 0)).collect::<BTreeMap<_, _>>());
    effet(&format!("nettoyage de disque sur {} : {}", disques.join(" "), bonnes.join(", ")), || {
        passer(travail(bonnes, disques, true), [Duration::from_secs(15 * 60), Duration::from_secs(2 * 3600)], &mut |f| {
            f.sur.iter().for_each(|(d, n)| *partis.entry(d.clone()).or_default() += n);
            dire(f);
        }, attendre);
        Ok::<_, String>(())
    })?;
    Ok((partis, debut.elapsed()))
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::fs;

    #[test]
    fn quelles_cases() {
        let presents: Vec<String> = ["Recycle Bin", "Update Cleanup", "DownloadsFolder", "System error minidump files", "Thumbnail Cache", "Autre Logiciel"].map(String::from).into();
        let vide = BTreeMap::new();
        let dire = |choix: Value, w: &BTreeMap<String, bool>| ranger(&presents, &choix, w, &|k| format!("<{k}>")).into_iter().map(|c| format!("{}{}", c.nom, if c.choisie { "+" } else { "" })).collect::<Vec<_>>().join(", ");
        // Jamais les petits rapports d'écran bleu, ni les téléchargements, même cochés.
        assert_eq!(dire(Value::Null, &vide), "Nettoyage de Windows Update+, Miniatures+, Corbeille, <Autre Logiciel>");
        let mut w: BTreeMap<String, bool> = presents.iter().map(|k| (k.clone(), false)).collect();
        assert_eq!(dire(json!({ "DownloadsFolder": true }), &w), "Nettoyage de Windows Update+, Miniatures+, Corbeille, <Autre Logiciel>", "rien de coché chez Windows : les conseillées");
        w.insert("Recycle Bin".into(), true);
        w.insert("DownloadsFolder".into(), true);
        assert_eq!(dire(Value::Null, &w), "Nettoyage de Windows Update, Miniatures, Corbeille+, <Autre Logiciel>", "les cases de Windows");
        assert_eq!(dire(json!({ "Recycle Bin": false, "Autre Logiciel": true }), &w), "Nettoyage de Windows Update, Miniatures, Corbeille, <Autre Logiciel>+", "un choix fait ici passe avant");
    }
    #[test]
    fn demander_avant() {
        let presents: Vec<String> = ["Recycle Bin", "Thumbnail Cache", "Autre Logiciel"].map(String::from).into();
        let w: BTreeMap<String, bool> = presents.iter().map(|k| (k.clone(), true)).collect();
        let demandees = |choix: Value| ranger(&presents, &choix, &w, &|k| k.into()).into_iter().filter(|c| c.a_demander).map(|c| c.cle).collect::<Vec<_>>();
        assert_eq!(demandees(Value::Null), ["Recycle Bin", "Autre Logiciel"], "cochées chez Windows, jamais confirmées ici");
        assert_eq!(demandees(json!({ "Recycle Bin": true, "Autre Logiciel": false })), Vec::<String>::new(), "la personne a répondu");
        assert!(SANS_RETOUR.iter().chain(&PERSONNELLES).chain(&JAMAIS[..0]).all(|x| CONNUS.iter().any(|c| c.0 == *x)));
    }
    #[test]
    fn quels_disques() {
        assert!(vrai_disque(&systeme()));
        assert!(!vrai_disque("?:\\"));
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorDisques-{}", std::process::id())));
        fs::create_dir_all(d.donnee("")).unwrap();
        let v = lecteurs(&d);
        assert!(v[0].windows && v[0].total > v[0].libre && v[0].libre > 0 && v.iter().all(|x| x.choisi), "{:?}", v[0].racine);
        choisir(&d, &["Recycle Bin".into(), "Thumbnail Cache".into()], true).unwrap();
        choisir_disque(&d, &v[0].racine, false).unwrap();
        assert!(!lecteurs(&d)[0].choisi);
        assert_eq!(d.lire(CHOIX), json!({ "Recycle Bin": true, "Thumbnail Cache": true, "Disques": { &v[0].racine: false } }), "l'un ne change pas l'autre");
        choisir_disque(&d, &v[0].racine, true).unwrap();
        assert!(lecteurs(&d)[0].choisi);
        // Un disque débranché entre-temps : rien n'est vidé à sa place.
        assert!(vider(&["Thumbnail Cache".into()], Some(&["?:\\".into()]), &mut |_| panic!(), &mut || panic!()).is_err());
        fs::remove_dir_all(&d.0).unwrap();
    }
    /// Un nettoyeur qui ne répond plus ne retient ni les autres, ni la fin.
    #[test]
    fn un_nettoyeur_muet() {
        let t = Travail { racine: HKEY_CURRENT_USER.0 as isize, chemin: "Software\\OptiMonorEssai-rien".into(), cles: vec!["A".into(), LONG.into()], disques: vec![], vider: false };
        // Sans disque, personne ne finit jamais.
        let (mut v, mut prevenu, debut) = (vec![], 0, Instant::now());
        passer(t, [Duration::from_millis(200), Duration::from_millis(400)], &mut |f| v.push(f), &mut || prevenu += 1);
        assert!(debut.elapsed() < Duration::from_secs(5) && v.len() == 2 && prevenu <= 1, "{v:?}");
        assert!(v.iter().all(|f| f.souci == Some(Souci::Muet)));
    }
    #[test]
    fn textes_traduits() {
        for (_, nom, quoi, _) in CONNUS {
            for x in [nom, quoi].into_iter().filter(|x| !x.is_empty()) {
                assert_eq!(TEXTES.iter().filter(|y| y.0 == *x).count(), 1, "{x}");
            }
        }
        assert_eq!(nom("recycle bin"), "Corbeille");
        assert_eq!(nom("Truc"), "Truc");
    }
    /// Une fausse case, dans le registre du compte, qui vise un faux dossier : le vrai nettoyeur de Windows y travaille.
    struct Fausse(String, std::path::PathBuf);
    impl Fausse {
        fn nouvelle(nom: &str, liste: &str, drapeaux: u32) -> Fausse {
            let d = std::env::temp_dir().join(format!("OptiMonorDisque-{nom}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(d.join("sous")).unwrap();
            for (f, n) in [("a.log", 3000), ("b.log", 2000), ("garde.txt", 100), ("sous\\c.log", 1000)] {
                fs::write(d.join(f), vec![1; n]).unwrap();
            }
            let racine = format!("HKCU:\\Software\\OptiMonorEssai-{}-{nom}", std::process::id());
            let cle = format!("{racine}\\Fausse case");
            // Celui des dossiers ordinaires (« Data Driven Cleaner »).
            pc::ecrire(&cle, "", &pc::Reg::Texte("{C0E13E61-0CC6-11d1-BBB6-0060978B2AE6}".into())).unwrap();
            pc::ecrire(&cle, "Folder", &pc::Reg::Texte(d.display().to_string())).unwrap();
            pc::ecrire(&cle, "FileList", &pc::Reg::Texte(liste.into())).unwrap();
            pc::ecrire(&cle, "Flags", &pc::Reg::Mot(drapeaux)).unwrap();
            Fausse(racine, d)
        }
        fn passer(&self, vider: bool) -> Vec<Fait> {
            let mut v = vec![];
            let t = Travail { racine: HKEY_CURRENT_USER.0 as isize, chemin: self.0.trim_start_matches("HKCU:\\").into(), cles: vec!["Fausse case".into(), "Absente".into()], disques: disques()[..1].to_vec(), vider };
            passer(t, [Duration::from_secs(20); 2], &mut |f| v.push(f), &mut || panic!("aucune mise à jour ici"));
            v.sort_by(|a, b| b.cle.cmp(&a.cle));
            v
        }
    }
    impl Drop for Fausse {
        fn drop(&mut self) {
            let _ = pc::enlever_cle(&format!("{}\\Fausse case", self.0));
            let _ = pc::enlever_cle(&self.0);
            let _ = fs::remove_dir_all(&self.1);
        }
    }
    #[test]
    fn le_vrai_nettoyeur_sur_un_faux_dossier() {
        // 1 : aussi dans les sous-dossiers.
        let f = Fausse::nouvelle("liste", "*.log", 1);
        let r = f.passer(false);
        assert_eq!((r[0].cle.as_str(), r[0].octets > 0, &r[0].souci), ("Fausse case", true, &None), "{r:?}");
        assert!(f.1.join("a.log").is_file(), "mesurer n'efface rien");
        assert_eq!(r[1].souci, Some(Souci::Refus("0x80070002".into())), "une case qui n'existe pas");
        let vides = f.passer(true);
        assert_eq!(vides[0].octets, r[0].octets);
        assert!(!f.1.join("a.log").exists() && !f.1.join("b.log").exists() && !f.1.join("sous\\c.log").exists());
        assert!(f.1.join("garde.txt").is_file(), "seulement ce que la case désigne");
        assert_eq!(f.passer(true)[0], Fait { cle: "Fausse case".into(), ..Default::default() }, "la deuxième fois, plus rien");
    }
    #[test]
    fn un_fichier_ouvert_ne_compte_pas() {
        let f = Fausse::nouvelle("ouvert", "*.log", 0);
        let avant = f.passer(false)[0].octets;
        use std::os::windows::fs::OpenOptionsExt;
        let tenu = fs::OpenOptions::new().read(true).share_mode(1).open(f.1.join("a.log")).unwrap();
        let r = f.passer(true);
        assert!(f.1.join("a.log").is_file() && r[0].octets < avant, "{r:?} {avant}");
        drop(tenu);
    }
    /// Un nettoyeur qui ne regarderait pas le disque donné serait compté plusieurs fois. `cargo test par_disque -- --ignored --nocapture`.
    #[test]
    #[ignore = "lit ce PC"]
    fn par_disque() {
        let cles: Vec<String> = pc::cles(VOLUMES).into_iter().filter(|c| !jamais(c)).collect();
        for d in disques() {
            let mut v = vec![];
            passer(travail(cles.clone(), vec![d.clone()], false), [Duration::from_secs(15); 2], &mut |f| if f.octets > 0 || f.inconnu { v.push(format!("{} {}{}", f.cle, f.octets, if f.inconnu { " ?" } else { "" })) }, &mut || ());
            println!("{d} {v:?}");
        }
    }
    /// Lit les vraies cases de ce PC. N'efface rien.
    #[test]
    fn ce_pc() {
        let d = disques();
        assert!(d[0].ends_with(":\\") && !d[1..].contains(&d[0]), "{d:?}");
        let cles: Vec<String> = pc::cles(VOLUMES).into_iter().filter(|c| !jamais(c)).collect();
        let debut = Instant::now();
        let m = mesurer(&cles);
        assert_eq!(m.keys().collect::<Vec<_>>().len(), d.len());
        println!("{} cases, {} disques, {:?}", cles.len(), d.len(), debut.elapsed());
        for (d, k, n) in m.iter().flat_map(|(d, v)| v.iter().map(move |(k, n)| (d, k, n))) {
            println!("  {d} {} : {}", nom(k), pc::taille(*n));
        }
    }
}
