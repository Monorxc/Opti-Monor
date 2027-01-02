//! Les disques, avec leur place libre, et les dossiers habituels de la personne. Un disque réseau ou une clé qui ne répond pas ne retient que son propre fil.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS};
use crate::langue::t;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Fixe,
    Cle,
    Reseau,
    Cd,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Disque {
    pub racine: PathBuf,
    pub nom: String,
    pub genre: Genre,
    /// Libre, puis total. `None` : pas encore répondu, ou rien dedans.
    pub place: Option<(u64, u64)>,
}
static EN_COURS: AtomicUsize = AtomicUsize::new(0);
/// Une question posée à un disque. Google Drive bloque un programme qui se ferme au milieu : il reste alors dans la liste des programmes jusqu'au redémarrage. La fin attend donc un peu, voir `finir`.
pub struct Question;
impl Question {
    pub fn poser() -> Question {
        sans_fenetre();
        EN_COURS.fetch_add(1, Ordering::SeqCst);
        Question
    }
}
impl Drop for Question {
    fn drop(&mut self) {
        EN_COURS.fetch_sub(1, Ordering::SeqCst);
    }
}
/// La fenêtre est déjà fermée : laisse finir les questions en route, deux secondes au plus.
pub fn finir() {
    let fin = Instant::now() + Duration::from_secs(2);
    while EN_COURS.load(Ordering::SeqCst) > 0 && Instant::now() < fin {
        std::thread::sleep(Duration::from_millis(5));
    }
}
/// Dans ce fil, un lecteur vide répond non, sans fenêtre « Insérez un disque ».
pub fn sans_fenetre() {
    let _ = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, None) };
}
/// Les lettres qui existent : cette question-là ne touche aucun disque.
pub fn lettres() -> Vec<Disque> {
    // Les photos des essais ne montrent pas les disques de la personne.
    if cfg!(feature = "scenario") {
        return [("Windows", 'C', Genre::Fixe, 312, 953), ("Jeux", 'D', Genre::Fixe, 74, 1863), ("Clé USB", 'E', Genre::Cle, 21, 58)].into_iter().map(|(n, l, genre, libre, total)| Disque { racine: format!("{l}:\\").into(), nom: nommer(n, l, genre), genre, place: Some((libre << 30, total << 30)) }).collect();
    }
    let m = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| m >> i & 1 != 0).filter_map(|i| {
        let lettre = (b'A' + i as u8) as char;
        let racine = PathBuf::from(format!("{lettre}:\\"));
        let genre = match unsafe { GetDriveTypeW(&HSTRING::from(racine.as_os_str())) } {
            2 => Genre::Cle,
            3 | 6 => Genre::Fixe,
            4 => Genre::Reseau,
            5 => Genre::Cd,
            _ => return None,
        };
        Some(Disque { nom: nommer("", lettre, genre), racine, genre, place: None })
    }).collect()
}
fn nommer(nom: &str, lettre: char, genre: Genre) -> String {
    let n = match genre {
        _ if !nom.is_empty() => nom,
        Genre::Fixe => t("Disque local"),
        Genre::Cle => t("Clé ou carte"),
        Genre::Reseau => t("Disque réseau"),
        Genre::Cd => t("Lecteur de CD"),
    };
    format!("{n} ({lettre}:)")
}
/// Le nom et la place d'un disque. Peut prendre du temps : jamais depuis la fenêtre.
pub fn demander(d: &Disque) -> Disque {
    let mut d = d.clone();
    if cfg!(feature = "scenario") {
        return d;
    }
    let _q = Question::poser();
    let r = HSTRING::from(d.racine.as_os_str());
    let (mut nom, mut libre, mut total) = ([0u16; 256], 0, 0);
    unsafe {
        if GetVolumeInformationW(&r, Some(&mut nom), None, None, None, None).is_ok() {
            let n = String::from_utf16_lossy(&nom[..nom.iter().position(|c| *c == 0).unwrap_or(0)]);
            d.nom = nommer(&n, d.racine.to_string_lossy().chars().next().unwrap_or('?'), d.genre);
        }
        if GetDiskFreeSpaceExW(&r, Some(&mut libre), Some(&mut total), None).is_ok() && total > 0 {
            d.place = Some((libre, total));
        }
    }
    d
}
/// Le même disque : c'est ce qui décide, au glisser-déposer, entre déplacer et copier.
#[derive(Clone, Debug, PartialEq)]
pub struct Connu {
    pub nom: &'static str,
    pub chemin: PathBuf,
    pub picto: char,
}
pub fn connus() -> Vec<Connu> {
    [(t("Bureau"), FOLDERID_Desktop, '\u{E770}'), (t("Téléchargements"), FOLDERID_Downloads, '\u{E896}'), (t("Documents"), FOLDERID_Documents, '\u{E8A5}'), (t("Images"), FOLDERID_Pictures, '\u{EB9F}'), (t("Musique"), FOLDERID_Music, '\u{E8D6}'), (t("Vidéos"), FOLDERID_Videos, '\u{E8B2}')]
        .into_iter()
        .filter_map(|(nom, id, picto)| Some(Connu { nom, chemin: connu(&id)?, picto }))
        .collect()
}
/// Où est ce dossier, sans le créer ni vérifier qu'il est là.
fn connu(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        crate::chemins::net(s?.as_ref())
    }
}
/// La personne a-t-elle demandé à Windows de montrer les fichiers cachés ?
pub fn caches_montres() -> bool {
    let mut e = SHELLSTATEA::default();
    unsafe { SHGetSetSettings(Some(&mut e), SSF_SHOWALLOBJECTS, false) };
    e._bitfield1 & 1 != 0
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn ce_pc() {
        let v = lettres();
        assert!(!v.is_empty());
        let c = v.iter().find(|d| d.genre == Genre::Fixe).map(demander).unwrap();
        let (libre, total) = c.place.unwrap();
        assert!(libre <= total && total > 1 << 30 && c.nom.ends_with(":)"), "{c:?}");
        assert!(connus().iter().all(|c| c.chemin.is_absolute()) && !connus().is_empty());
        let _ = caches_montres();
    }
}
