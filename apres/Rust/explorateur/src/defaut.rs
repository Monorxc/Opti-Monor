//! « Ouvrir mes dossiers ici » : dit à Windows d'ouvrir les dossiers et les disques avec ce programme. Éteint au départ, jamais sans un clic, et pour la personne connectée seulement.
//!
//! Tout est écrit dans `HKEY_CURRENT_USER\Software\Classes` : `Directory`, `Drive`, et deux endroits que personne d'autre n'a pris, Windows + E et « Ce PC ». L'icône de la Corbeille et le Panneau de configuration restent à Windows, et rien de ce que Windows ou un autre programme a écrit n'est effacé.
//! Ce qui était là avant est noté dans notre propre clé, et rendu d'un clic. Un petit fichier fait la même chose sans ce programme.
//!
//! Windows n'appelle pas ce programme mais le relais (`relais.rs`), rangé ailleurs : si ce programme disparaît ou plante, le relais ouvre le dossier avec l'Explorateur.
use crate::chemins::large;
use crate::langue::{mot, t};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

/// Le nom de notre action, dans le registre et dans le menu de Windows.
pub const VERBE: &str = "OptiMonorDossiers";
/// Dit que Windows nous passe un dossier : voir `main`.
pub const MARQUE: &str = "--ouvrir";
/// Dit que Windows nous demande l'accueil : Windows + E, « Ce PC ».
pub const ACCUEIL: &str = "--accueil";
/// Livré à côté de ce programme, copié hors de son dossier quand le réglage s'allume.
pub const RELAIS: &str = "Dossiers-relais.exe";
const CLASSES: [&str; 2] = ["Directory", "Drive"];
/// Ce qu'un programme demande en toutes lettres : « ouvre ce dossier », sans passer par l'action par défaut.
const OUVRIR: &str = "open";
/// Windows + E et « Ce PC » : l'objet de Windows, et où s'écrit la commande.
const OBJETS: [(&str, &str); 2] = [("CLSID\\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}", "opennewwindow"), ("CLSID\\{20D04FE0-3AEA-1069-A2D8-08002B30309D}", VERBE)];
/// La version d'essai écrit à côté : elle ne change jamais ce qui ouvre les dossiers.
pub const BASE: &str = if cfg!(feature = "scenario") { "Software\\OptiMonorEssai\\Classes" } else { "Software\\Classes" };
/// Le fichier de secours, en français et en anglais.
const SECOURS: [&str; 2] = ["Rendre les dossiers à Windows.cmd", "Give folders back to Windows.cmd"];
/// Après autant d'échecs de suite, les dossiers reviennent à Windows.
const ECHECS: u32 = 2;

fn shell(base: &str, classe: &str) -> String {
    format!("{base}\\{classe}\\shell")
}
/// Notre clé, où sont aussi nos notes.
fn notes(base: &str) -> String {
    format!("{}\\{VERBE}", shell(base, CLASSES[0]))
}
fn lire(cle: &str, nom: &str) -> Option<String> {
    let (c, v) = (large(cle), large(nom));
    let mut n = 0u32;
    unsafe {
        let q = |o: Option<*mut u16>, n: &mut u32| RegGetValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND, None, o.map(|p| p.cast()), Some(n));
        q(None, &mut n).ok().ok()?;
        let mut o = vec![0u16; n as usize / 2 + 1];
        n = o.len() as u32 * 2;
        q(Some(o.as_mut_ptr()), &mut n).ok().ok()?;
        Some(String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(o.len())]))
    }
}
fn ecrire(cle: &str, nom: &str, valeur: &str) -> Result<()> {
    let (c, n, v) = (large(cle), large(nom), large(valeur));
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(n.as_ptr()), REG_SZ.0, Some(v.as_ptr().cast()), v.len() as u32 * 2).ok() }
}
/// Ce qui n'était déjà plus là va aussi bien.
fn absent_ou(r: WIN32_ERROR) -> Result<()> {
    if r == ERROR_FILE_NOT_FOUND || r == ERROR_PATH_NOT_FOUND { Ok(()) } else { r.ok() }
}
fn oublier(cle: &str, nom: &str) -> Result<()> {
    let (c, n) = (large(cle), large(nom));
    absent_ou(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(c.as_ptr()), PCWSTR(n.as_ptr())) })
}
fn tout_oublier(cle: &str) -> Result<()> {
    absent_ou(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(large(cle).as_ptr())) })
}
/// Combien de clés et de valeurs dedans. `None` : elle n'existe pas.
fn contenu(cle: &str) -> Option<(u32, u32)> {
    let mut k = HKEY::default();
    let (mut cles, mut valeurs) = (0, 0);
    unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(large(cle).as_ptr()), None, KEY_READ, &mut k).ok().ok()?;
        let r = RegQueryInfoKeyW(k, None, None, None, Some(&mut cles), None, None, Some(&mut valeurs), None, None, None, None);
        let _ = RegCloseKey(k);
        // Illisible : on ne la croit pas vide.
        Some(if r.is_ok() { (cles, valeurs) } else { (1, 1) })
    }
}
fn a_nous(cle: &str) -> bool {
    lire(cle, "").is_some_and(|v| v.eq_ignore_ascii_case(VERBE))
}
fn commande(exe: &Path) -> String {
    format!("\"{}\" {MARQUE} \"%1\"", exe.display())
}
fn commande_objet(base: &str, (objet, verbe): (&str, &str)) -> String {
    format!("{base}\\{objet}\\shell\\{verbe}\\command")
}
/// La clé de `open`, si elle est à nous ou à personne.
fn ouvrir_libre(base: &str, classe: &str) -> Option<String> {
    let k = format!("{}\\{OUVRIR}", shell(base, classe));
    (contenu(&k).is_none() || ouvrir_a_nous(&k)).then_some(k)
}
fn ouvrir_a_nous(k: &str) -> bool {
    lire(&format!("{k}\\command"), "").is_some_and(|c| c.contains(RELAIS))
}
fn objet_a_nous(base: &str, o: (&str, &str)) -> bool {
    lire(&commande_objet(base, o), "").is_some_and(|c| c.contains(RELAIS))
}
/// Le programme d'une ligne de commande.
fn de_la_ligne(l: &str) -> Option<PathBuf> {
    l.split('"').nth(1).map(PathBuf::from)
}
fn allume(base: &str) -> bool {
    CLASSES.iter().any(|c| a_nous(&shell(base, c)))
}
/// Qui ouvre les dossiers.
#[derive(Debug, PartialEq)]
pub enum Etat {
    Nous,
    Windows,
    /// Un autre programme : le nom de son action.
    Autre(String),
}
fn etat_dans(base: &str) -> Etat {
    if allume(base) {
        return Etat::Nous;
    }
    // « none » : ce que Windows écrit lui-même, sa propre façon.
    CLASSES.iter().filter_map(|c| lire(&shell(base, c), "")).find(|v| !v.is_empty() && !v.eq_ignore_ascii_case("none")).map_or(Etat::Windows, Etat::Autre)
}
/// Les clés qui n'existaient pas avant nous, la plus haute d'abord.
fn absentes(base: &str) -> String {
    let mut v = vec![];
    for c in CLASSES {
        v.extend([c.to_string(), format!("{c}\\shell")]);
    }
    v.push("CLSID".into());
    v.retain(|c| contenu(&format!("{base}\\{c}")).is_none());
    v.join(";")
}
fn poser(base: &str, relais: &Path, programme: &Path) -> Result<()> {
    let n = notes(base);
    if !allume(base) {
        let absentes = absentes(base);
        for c in CLASSES {
            tout_oublier(&format!("{}\\{VERBE}", shell(base, c)))?;
        }
        ecrire(&n, "Absentes", &absentes)?;
    }
    ecrire(&n, "Programme", &programme.to_string_lossy())?;
    for c in CLASSES {
        let s = shell(base, c);
        let k = format!("{s}\\{VERBE}");
        // Déjà à nous : ce qui était noté reste ce qu'il y avait avant.
        if !a_nous(&s) {
            match lire(&s, "") {
                Some(avant) => ecrire(&k, "Avant", &avant)?,
                None => oublier(&k, "Avant")?,
            }
        }
        ecrire(&k, "", t("Ouvrir avec Opti Monor"))?;
        ecrire(&k, "Icon", &format!("\"{}\",0", programme.display()))?;
        ecrire(&format!("{k}\\command"), "", &commande(relais))?;
        if let Some(o) = ouvrir_libre(base, c) {
            ecrire(&format!("{o}\\command"), "DelegateExecute", "")?;
            ecrire(&format!("{o}\\command"), "", &commande(relais))?;
        }
        // En dernier : à aucun moment Windows ne cherche une action qui n'est pas finie d'écrire.
        ecrire(&s, "", VERBE)?;
    }
    for o in OBJETS {
        // Seulement si personne n'y a rien écrit : le rendre, c'est alors tout enlever.
        if contenu(&format!("{base}\\{}", o.0)).is_some() && !objet_a_nous(base, o) {
            continue;
        }
        let c = commande_objet(base, o);
        // Vide : sans quoi Windows garde la sienne, écrite pour tout le PC.
        ecrire(&c, "DelegateExecute", "")?;
        ecrire(&c, "", &format!("\"{}\" {ACCUEIL}", relais.display()))?;
        if o.1 == VERBE {
            let s = format!("{base}\\{}\\shell", o.0);
            ecrire(&format!("{s}\\{VERBE}"), "", t("Ouvrir avec Opti Monor"))?;
            ecrire(&s, "", VERBE)?;
        }
    }
    Ok(())
}
fn retirer(base: &str) -> Result<()> {
    let absentes = lire(&notes(base), "Absentes").unwrap_or_default();
    let mut souci = Ok(());
    for o in OBJETS.into_iter().filter(|o| objet_a_nous(base, *o)) {
        souci = souci.and(tout_oublier(&format!("{base}\\{}", o.0)));
    }
    // `Directory`, où sont les notes, en dernier.
    for c in CLASSES.into_iter().rev() {
        let s = shell(base, c);
        let k = format!("{s}\\{VERBE}");
        // Un autre programme a pris la place depuis : la sienne ne nous regarde pas.
        let r = if !a_nous(&s) {
            Ok(())
        } else if let Some(avant) = lire(&k, "Avant") {
            ecrire(&s, "", &avant)
        } else {
            oublier(&s, "")
        };
        let o = format!("{s}\\{OUVRIR}");
        if ouvrir_a_nous(&o) {
            souci = souci.and(tout_oublier(&o));
        }
        // Notre clé ne part que si plus rien n'y mène.
        souci = souci.and(r.and_then(|_| tout_oublier(&k)));
    }
    // Ce que nous avions dû créer, si rien ne s'y est ajouté.
    for c in absentes.split(';').rev().filter(|c| !c.is_empty()) {
        let k = format!("{base}\\{c}");
        if contenu(&k) == Some((0, 0)) {
            let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(large(&k).as_ptr())) };
        }
    }
    souci
}
/// Le même retour en arrière, pour `cmd` : il ne demande ni ce programme, ni des droits d'administrateur.
fn secours(base: &str) -> String {
    let mut o = String::from("@echo off\r\nset S=%SystemRoot%\\System32\r\n\"%S%\\chcp.com\" 65001 >nul\r\n");
    for x in OBJETS {
        o += &format!("\"%S%\\reg.exe\" query \"HKCU\\{}\" /ve 2>nul | \"%S%\\find.exe\" /i \"{RELAIS}\" >nul && \"%S%\\reg.exe\" delete \"HKCU\\{base}\\{}\" /f >nul\r\n", commande_objet(base, x), x.0);
    }
    for c in CLASSES {
        let s = shell(base, c);
        let k = format!("HKCU\\{s}");
        o += &format!("\"%S%\\reg.exe\" query \"{k}\\{OUVRIR}\\command\" /ve 2>nul | \"%S%\\find.exe\" /i \"{RELAIS}\" >nul && \"%S%\\reg.exe\" delete \"{k}\\{OUVRIR}\" /f >nul\r\n");
        // Rien d'autre qu'un nom simple n'entre dans une ligne de commande.
        let avant = lire(&format!("{s}\\{VERBE}"), "Avant").filter(|v| v.chars().all(|c| c.is_alphanumeric() || " ._-,".contains(c)));
        let rendre = match avant {
            Some(v) => format!("\"%S%\\reg.exe\" add \"{k}\" /ve /t REG_SZ /d \"{v}\" /f"),
            None => format!("\"%S%\\reg.exe\" delete \"{k}\" /ve /f"),
        };
        o += &format!("\"%S%\\reg.exe\" query \"{k}\" /ve 2>nul | \"%S%\\find.exe\" /i \"{VERBE}\" >nul && {rendre} >nul\r\n\"%S%\\reg.exe\" delete \"{k}\\{VERBE}\" /f >nul 2>nul\r\n");
    }
    // Ce que nous avions dû créer, si c'est resté vide.
    for c in lire(&notes(base), "Absentes").unwrap_or_default().split(';').rev().filter(|c| !c.is_empty()) {
        let k = format!("HKCU\\{base}\\{c}");
        o += &format!("\"%S%\\reg.exe\" query \"{k}\" 2>nul | \"%S%\\find.exe\" \"HK\" >nul || \"%S%\\reg.exe\" delete \"{k}\" /f >nul 2>nul\r\n");
    }
    o + &format!("echo {}\r\npause\r\n", t("C'est fait : tes dossiers s'ouvrent de nouveau avec Windows."))
}
fn connu(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let r = PathBuf::from(p.to_string().unwrap_or_default());
        CoTaskMemFree(Some(p.as_ptr() as _));
        Some(r).filter(|r| r.is_absolute())
    }
}
/// Loin du programme, pour rester là s'il disparaît. À défaut, avec ses réglages.
fn places_du_secours(donnees: &Path, nom: &str) -> Vec<PathBuf> {
    let documents = connu(&FOLDERID_Documents).filter(|_| !cfg!(any(test, feature = "scenario"))).map(|d| d.join("Opti Monor"));
    documents.into_iter().chain([donnees.into()]).map(|d| d.join(nom)).collect()
}
fn garder_le_secours(places: &[PathBuf], texte: &str) -> Option<PathBuf> {
    places.iter().find(|p| p.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(p, texte).is_ok()).cloned()
}
/// Un programme lancé d'une clé USB, du réseau ou d'un ZIP ouvert ne sera plus là demain.
fn bien_range(exe: &Path) -> bool {
    let racine = large(crate::chemins::racine(exe));
    let fixe = unsafe { GetDriveTypeW(PCWSTR(racine.as_ptr())) } == 3;
    fixe && !crate::chemins::dedans(exe, &std::env::temp_dir())
}
fn prevenir() {
    if cfg!(not(any(test, feature = "scenario"))) {
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
}
/// Où va le relais : dans le dossier de Windows pour les programmes de la personne, pas dans celui d'Opti Monor.
fn place_du_relais(donnees: &Path) -> Option<PathBuf> {
    if cfg!(any(test, feature = "scenario")) {
        return Some(donnees.join("relais").join(RELAIS));
    }
    connu(&FOLDERID_LocalAppData).map(|d| d.join("Opti Monor").join(RELAIS))
}
/// Le relais livré à côté de ce programme, copié à sa place s'il n'y est pas déjà.
fn installer_le_relais(programme: &Path, place: &Path) -> std::io::Result<()> {
    let neuf = std::fs::read(programme.with_file_name(RELAIS))?;
    if std::fs::read(place).is_ok_and(|v| v == neuf) {
        return Ok(());
    }
    std::fs::create_dir_all(place.parent().unwrap_or(place))?;
    let (a_cote, ancien) = (place.with_extension("neuf"), place.with_extension("ancien"));
    std::fs::write(&a_cote, neuf)?;
    // Celui d'avant travaille peut-être : Windows veut bien le renommer, pas l'écraser.
    let _ = std::fs::remove_file(&ancien);
    let _ = std::fs::rename(place, &ancien);
    let r = std::fs::rename(&a_cote, place);
    if r.is_err() {
        let _ = std::fs::rename(&ancien, place);
    }
    let _ = std::fs::remove_file(&ancien);
    r
}

pub fn etat() -> Etat {
    etat_dans(BASE)
}
/// Où est le fichier de secours, ou pourquoi rien n'a changé.
pub fn prendre(donnees: &Path) -> std::result::Result<PathBuf, &'static str> {
    const RATE: &str = mot("Windows n'a pas gardé ce réglage : rien n'a changé.");
    let exe = std::env::current_exe().map_err(|_| RATE)?;
    if cfg!(not(feature = "scenario")) && !bien_range(&exe) {
        return Err(mot("Range d'abord Opti Monor dans un vrai dossier de ce PC : depuis une clé USB ou un ZIP, tes dossiers ne s'ouvriraient plus une fois parti."));
    }
    let relais = place_du_relais(donnees).ok_or(RATE)?;
    if installer_le_relais(&exe, &relais).is_err() {
        return Err(mot("Il manque un fichier d'Opti Monor, Dossiers-relais.exe : rien n'a changé. Remets Opti Monor en entier, puis recommence."));
    }
    let fait = poser(BASE, &relais, &exe).ok().and_then(|_| garder_le_secours(&places_du_secours(donnees, SECOURS[crate::langue::anglais() as usize]), &secours(BASE)));
    if fait.is_none() {
        let _ = retirer(BASE);
    }
    prevenir();
    fait.ok_or(RATE)
}
/// Rendu. `Etat::Autre` : un autre programme avait pris la place, la sienne reste.
pub fn rendre(donnees: &Path) -> std::result::Result<Etat, &'static str> {
    let r = retirer(BASE);
    prevenir();
    if r.is_err() || allume(BASE) {
        return Err(mot("Windows n'a pas rendu tous les dossiers : ouvre « Rendre les dossiers à Windows », dans Documents, Opti Monor."));
    }
    // Ils ne servent plus. Seulement les nôtres : le fichier de secours est reconnu à ce qu'il contient.
    for p in SECOURS.iter().flat_map(|n| places_du_secours(donnees, n)) {
        if std::fs::read_to_string(&p).is_ok_and(|s| s.contains(VERBE)) {
            let _ = std::fs::remove_file(p);
        }
    }
    if let Some(p) = place_du_relais(donnees) {
        let _ = std::fs::remove_file(&p);
        let _ = p.parent().map(std::fs::remove_dir); // seulement s'il est vide
    }
    Ok(etat())
}
/// Le dossier d'Opti Monor a été déplacé ou mis à jour : ce programme prend la suite de l'ancien, et le relais est remis à neuf.
pub fn suivre(donnees: &Path) {
    let (Ok(exe), Some(relais)) = (std::env::current_exe(), place_du_relais(donnees)) else { return };
    if !a_suivre(BASE, &exe) {
        return;
    }
    if installer_le_relais(&exe, &relais).is_err() {
        // Sans relais nulle part, plus aucun dossier ne s'ouvrirait. Celui de la version d'avant n'en avait pas besoin.
        if !relais.is_file() && lire(&notes(BASE), "Programme").is_some() {
            let _ = retirer(BASE);
            prevenir();
        }
    } else if !pose(BASE, &relais, &exe) && poser(BASE, &relais, &exe).is_ok() {
        // Écrit de nouveau : celui d'une version d'avant ne connaît pas tout ce que celle-ci écrit.
        garder_le_secours(&places_du_secours(donnees, SECOURS[crate::langue::anglais() as usize]), &secours(BASE));
        prevenir();
    }
}
/// Celui qui est noté, ou celui que la version 0.1.0 appelait sans relais.
fn programme_dans(base: &str) -> Option<PathBuf> {
    lire(&notes(base), "Programme").map(PathBuf::from).or_else(|| CLASSES.iter().find_map(|c| de_la_ligne(&lire(&format!("{}\\{VERBE}\\command", shell(base, c)), "")?)))
}
/// Allumé, et c'est à celui-ci de s'en occuper : aucun autre n'est encore là.
fn a_suivre(base: &str, exe: &Path) -> bool {
    allume(base) && programme_dans(base).is_none_or(|p| crate::chemins::meme(&p, exe) || !p.is_file())
}
/// Tout est déjà écrit comme il faut.
fn pose(base: &str, relais: &Path, programme: &Path) -> bool {
    lire(&notes(base), "Programme").is_some_and(|p| Path::new(&p) == programme)
        && CLASSES.iter().all(|c| !a_nous(&shell(base, c)) || lire(&format!("{}\\{VERBE}\\command", shell(base, c)), "").as_deref() == Some(&commande(relais)))
}

// ------------------------------------------------------------------ Pour le relais ------
/// Le programme à ouvrir.
pub fn programme() -> Option<PathBuf> {
    programme_dans(BASE)
}
/// Un dossier de plus n'a pas pu s'ouvrir ici. Vrai : c'est trop, les dossiers viennent d'être rendus à Windows.
pub fn echec() -> bool {
    let r = echec_dans(BASE);
    if r {
        prevenir();
    }
    r
}
fn echec_dans(base: &str) -> bool {
    if !allume(base) {
        return false;
    }
    let n = lire(&notes(base), "Echecs").and_then(|n| n.parse().ok()).unwrap_or(0) + 1;
    if n >= ECHECS {
        return retirer(base).is_ok();
    }
    let _ = ecrire(&notes(base), "Echecs", &n.to_string());
    false
}
pub fn reussi() {
    if lire(&notes(BASE), "Echecs").is_some() {
        let _ = oublier(&notes(BASE), "Echecs");
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Un coin du registre à part, effacé à la fin.
    struct Coin(String);
    impl Coin {
        fn new(nom: &str) -> Coin {
            let c = Coin(format!("Software\\OptiMonorEssai\\{nom}{}", std::process::id()));
            c.effacer();
            c
        }
        fn effacer(&self) {
            let _ = tout_oublier(&self.0);
        }
        /// Tout ce qu'il y a dedans, pour comparer.
        fn photo(&self) -> String {
            let s = std::process::Command::new(r"C:\Windows\System32\reg.exe").args(["query", &format!("HKCU\\{}", self.0), "/s"]).output().unwrap();
            // Les lettres accentuées dépendent de la console : elles ne disent rien ici.
            String::from_utf8_lossy(&s.stdout).chars().filter(|c| c.is_ascii()).collect()
        }
    }
    impl Drop for Coin {
        fn drop(&mut self) {
            self.effacer();
        }
    }
    const R: &str = r"C:\Un coin\Dossiers-relais.exe";
    const P: &str = r"C:\Mes jeux\Dossiers.exe";
    fn poser_ici(c: &Coin) {
        poser(&c.0, Path::new(R), Path::new(P)).unwrap();
    }
    #[test]
    fn prendre_puis_rendre_laisse_tout_comme_avant() {
        let c = Coin::new("aller-retour");
        let (d, v) = (shell(&c.0, "Directory"), shell(&c.0, "Drive"));
        ecrire(&d, "", "Autre").unwrap();
        ecrire(&format!("{d}\\VSCode"), "", "Ouvrir avec Code").unwrap();
        ecrire(&format!("{v}\\VSCode"), "", "Ouvrir avec Code").unwrap();
        ecrire(&format!("{}\\CLSID\\{{a}}", c.0), "", "x").unwrap();
        let avant = c.photo();
        assert_eq!(etat_dans(&c.0), Etat::Autre("Autre".into()));
        // Deux fois : la seconde ne prend pas la nôtre pour celle d'avant.
        for _ in 0..2 {
            poser_ici(&c);
        }
        assert!(allume(&c.0) && a_nous(&d) && a_nous(&v) && OBJETS.iter().all(|o| objet_a_nous(&c.0, *o)));
        assert_eq!((etat_dans(&c.0), pose(&c.0, Path::new(R), Path::new(P))), (Etat::Nous, true));
        assert_eq!(lire(&format!("{d}\\{VERBE}\\command"), "").unwrap(), r#""C:\Un coin\Dossiers-relais.exe" --ouvrir "%1""#);
        assert_eq!(lire(&format!("{v}\\open\\command"), "").unwrap(), r#""C:\Un coin\Dossiers-relais.exe" --ouvrir "%1""#);
        assert_eq!(programme_dans(&c.0), Some(P.into()));
        let s = secours(&c.0);
        assert!(s.contains(&format!("add \"HKCU\\{d}\" /ve /t REG_SZ /d \"Autre\" /f")) && s.contains(&format!("delete \"HKCU\\{v}\" /ve /f")), "{s}");
        retirer(&c.0).unwrap();
        assert_eq!(c.photo(), avant);
        retirer(&c.0).unwrap();
        assert_eq!(c.photo(), avant);
    }
    #[test]
    fn un_registre_vide_le_redevient() {
        let c = Coin::new("vide");
        ecrire(&c.0, "x", "y").unwrap();
        let avant = c.photo();
        poser_ici(&c);
        retirer(&c.0).unwrap();
        assert_eq!((c.photo(), contenu(&c.0)), (avant, Some((0, 1))));
        assert_eq!(etat_dans(&c.0), Etat::Windows);
        // Ce qui s'est ajouté entre-temps dans une clé que nous avions créée reste.
        poser_ici(&c);
        ecrire(&format!("{}\\Un autre", shell(&c.0, "Directory")), "", "z").unwrap();
        retirer(&c.0).unwrap();
        assert_eq!(lire(&format!("{}\\Un autre", shell(&c.0, "Directory")), "").as_deref(), Some("z"));
    }
    #[test]
    fn la_place_d_un_autre_est_laissee() {
        let c = Coin::new("autre");
        let d = shell(&c.0, "Directory");
        let wine = commande_objet(&c.0, OBJETS[0]);
        ecrire(&wine, "", "autre.exe").unwrap();
        let ouvrir = format!("{d}\\open\\command");
        ecrire(&ouvrir, "", "autre.exe").unwrap();
        poser_ici(&c);
        assert_eq!((lire(&wine, "").as_deref(), lire(&wine, "DelegateExecute")), (Some("autre.exe"), None), "Windows + E était déjà pris");
        ecrire(&d, "", "UnAutre").unwrap();
        retirer(&c.0).unwrap();
        assert_eq!(lire(&ouvrir, "").as_deref(), Some("autre.exe"));
        assert_eq!(etat_dans(&c.0), Etat::Autre("UnAutre".into()));
        assert_eq!((lire(&format!("{d}\\{VERBE}"), ""), lire(&wine, "").as_deref()), (None, Some("autre.exe")));
    }
    #[test]
    fn deux_echecs_de_suite_rendent_la_main() {
        let c = Coin::new("echecs");
        assert!(!echec_dans(&c.0), "éteint : rien à rendre");
        poser_ici(&c);
        assert!(!echec_dans(&c.0) && allume(&c.0));
        // Un dossier s'ouvre : on repart de zéro.
        oublier(&notes(&c.0), "Echecs").unwrap();
        assert!(!echec_dans(&c.0) && allume(&c.0));
        assert!(echec_dans(&c.0) && !allume(&c.0));
    }
    #[test]
    fn un_programme_deplace_est_suivi() {
        let c = Coin::new("suivi");
        let ici = std::env::current_exe().unwrap();
        assert!(!a_suivre(&c.0, &ici), "éteint : rien ne s'écrit");
        poser(&c.0, Path::new(R), Path::new(r"Q:\parti\Dossiers.exe")).unwrap();
        assert!(a_suivre(&c.0, &ici) && !pose(&c.0, Path::new(R), &ici));
        poser(&c.0, Path::new(R), &ici).unwrap();
        assert!(a_suivre(&c.0, &ici) && pose(&c.0, Path::new(R), &ici));
        assert!(!a_suivre(&c.0, Path::new(r"C:\copie\Dossiers.exe")), "l'autre est toujours là : on ne prend pas sa place");
    }
    /// Allumé par la version d'avant, qui n'avait ni relais ni notes : repris, puis rendu comme elle l'aurait fait.
    #[test]
    fn le_reglage_de_la_version_d_avant_est_repris() {
        let c = Coin::new("ancienne");
        let ici = std::env::current_exe().unwrap();
        for (k, avant) in [("Directory", Some("none")), ("Drive", None)] {
            let s = shell(&c.0, k);
            if let Some(a) = avant {
                ecrire(&format!("{s}\\{VERBE}"), "Avant", a).unwrap();
            }
            ecrire(&format!("{s}\\{VERBE}\\command"), "", &format!("\"{}\" --ouvrir \"%1\"", ici.display())).unwrap();
            ecrire(&s, "", VERBE).unwrap();
        }
        assert_eq!((programme_dans(&c.0), a_suivre(&c.0, &ici), pose(&c.0, Path::new(R), &ici)), (Some(ici.clone()), true, false));
        poser(&c.0, Path::new(R), &ici).unwrap();
        assert!(pose(&c.0, Path::new(R), &ici) && lire(&format!("{}\\{VERBE}\\command", shell(&c.0, "Drive")), "").unwrap().contains(RELAIS));
        retirer(&c.0).unwrap();
        assert_eq!((lire(&shell(&c.0, "Directory"), "").as_deref(), lire(&shell(&c.0, "Drive"), "")), (Some("none"), None));
    }
    #[test]
    fn le_fichier_de_secours_marche_sans_nous() {
        let c = Coin::new("secours");
        let b = crate::liste::essais::Bac::new("secours");
        let (d, v) = (shell(&c.0, "Directory"), shell(&c.0, "Drive"));
        ecrire(&d, "", "none").unwrap();
        ecrire(&format!("{v}\\VSCode"), "", "x").unwrap();
        ecrire(&c.0, "x", "y").unwrap();
        let avant = c.photo();
        poser_ici(&c);
        let p = garder_le_secours(&[PathBuf::from(r"Q:\rien\x.cmd"), b.0.join("Rendre à Windows.cmd")], &secours(&c.0)).unwrap();
        let s = std::process::Command::new("cmd").arg("/c").arg(&p).stdin(std::process::Stdio::null()).output().unwrap();
        assert_eq!(c.photo(), avant, "{s:?}");
    }
    #[test]
    fn le_relais_se_copie_et_se_remplace() {
        let b = crate::liste::essais::Bac::new("relais");
        let (prog, place) = (b.0.join("Dossiers.exe"), b.0.join("ailleurs").join(RELAIS));
        assert!(installer_le_relais(&prog, &place).is_err() && !place.exists(), "pas livré");
        for t in ["un", "un", "deux"] {
            std::fs::write(b.0.join(RELAIS), t).unwrap();
            installer_le_relais(&prog, &place).unwrap();
            assert_eq!(std::fs::read_to_string(&place).unwrap(), t);
        }
        assert_eq!(std::fs::read_dir(place.parent().unwrap()).unwrap().count(), 1);
    }
    #[test]
    fn un_programme_de_passage_ne_prend_rien() {
        assert!(!bien_range(&std::env::temp_dir().join("x\\Dossiers.exe")));
        assert!(!bien_range(Path::new(r"\\serveur\partage\Dossiers.exe")));
        assert!(bien_range(Path::new(r"C:\Opti\Dossiers.exe")));
    }
}
