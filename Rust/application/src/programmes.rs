//! Les programmes que connaît Opti Monor (`Applis.psd1`), réduits à ceux de ce PC : leurs réglages (accélération matérielle, overlay, envoi de données), les lire, et les changer,
//! en fermant puis rouvrant le programme s'il le faut. Sert à l'onglet Applis, à l'onglet Confidentialité, et à qui veut l'icône d'un programme (`icones::icone`).
//!
//! Pour montrer et changer un genre de réglage dans un autre onglet :
//! 1. à part : `catalogue(&dossier)`, puis `catalogue.du(Genre::Confidentialite)` donne les programmes, et `reglage.etat(..)` l'état de chacun ;
//! 2. dans `page` : `ligne(programme, genre, etat, page)` fait la ligne ; son interrupteur demande « programme » avec `[id, genre, oui]`, son bouton demande « programme-ouvrir » ;
//! 3. dans `agir` : `Demande::de(&catalogue, v, etat)`, puis à part `demande.faire(false)`. `None` : le programme est ouvert, montrer `demande.question(..)`, et `demande.faire(true)` si la personne dit oui.
pub mod fichiers;
pub mod icones;

use crate::app::Action;
use crate::choix::{self, Fiche};
use crate::donnees::{effet, liste, lire_psd1, maintenant, mot, vrai, Dossier, Value};
use crate::etat::Page;
use crate::langue::{t, tf};
use crate::moteur::{self, Lu, Reglages, Voulu};
use crate::onglets::{Droite, Ligne, Ton, B};
use crate::pc::{self, a_blanc, Reg, Rendu};
use crate::systeme::{processus, Processus};
use crate::motif::joker;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// ------------------------------------------------------------- Le catalogue ------

/// Ce qu'on règle dans un programme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Genre {
    Acceleration,
    Overlay,
    Confidentialite,
}
impl Genre {
    pub const TOUS: [Genre; 3] = [Genre::Acceleration, Genre::Overlay, Genre::Confidentialite];
    pub fn cle(self) -> &'static str {
        ["Acceleration", "Overlay", "Confidentialite"][self as usize]
    }
    pub fn de(s: &str) -> Option<Genre> {
        Genre::TOUS.into_iter().find(|g| g.cle() == s)
    }
    pub fn nom(self) -> String {
        t(["Accélération matérielle", "Overlay", "Envoi de données"][self as usize])
    }
    /// Dans une phrase : « activée ».
    fn dire(self, etat: Lu) -> String {
        t(match (etat, self) {
            (Lu::Active, Genre::Acceleration) => "activée",
            (Lu::Desactive, Genre::Acceleration) => "désactivée",
            (Lu::Active, _) => "activé",
            (Lu::Desactive, _) => "désactivé",
            _ => "en partie",
        })
    }
    /// Tout seul, à côté de l'interrupteur.
    pub fn dire_seul(self, etat: Lu) -> String {
        t(match (etat, self) {
            (Lu::Active, Genre::Acceleration) => "Activée",
            (Lu::Desactive, Genre::Acceleration) => "Désactivée",
            (Lu::Partiel, Genre::Acceleration) => return tf("Activé%1 en partie", &[&"e"]),
            (Lu::Active, _) => "Activé",
            (Lu::Desactive, _) => "Désactivé",
            (Lu::Partiel, _) => "Activé en partie",
            (Lu::Absent, _) => "Jamais ouvert",
            _ => "Illisible",
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// Pas d'interrupteur : `aide` dit où le changer.
    #[default]
    Aide,
    Json,
    Ligne,
    Yaml,
    Vdf,
    Registre,
    /// L'emplacement est rangé sous un autre nom.
    RegistreNom,
    /// Un réglage de Windows, que l'application connaît déjà.
    Moteur,
}
#[derive(Clone, Debug, Default)]
pub struct Reglage {
    pub format: Format,
    fichiers: Vec<String>,
    chemin: String,
    cles: Vec<String>,
    pub avant: String,
    pub apres: String,
    pub section: String,
    oui: Value,
    non: Value,
    en_partie: Vec<String>,
    pub commentaires: bool,
    creer: bool,
    sans_fermer: bool,
    suite: String,
    detail: String,
    aide: String,
    ouvrir: String,
    bouton: String,
    /// Le programme qui dessine l'overlay, quand il est à part.
    pub processus: Vec<String>,
}
fn textes(v: &Value) -> Vec<String> {
    liste(v).into_iter().map(mot).collect()
}
impl Reglage {
    fn de(v: &Value) -> Reglage {
        let s = |k: &str| mot(&v[k]);
        let ou = |k: &str, d: bool| if v[k].is_null() { json!(d.to_string()) } else { v[k].clone() };
        Reglage {
            format: match s("Format").as_str() {
                "Json" => Format::Json,
                "Ligne" => Format::Ligne,
                "Yaml" => Format::Yaml,
                "Vdf" => Format::Vdf,
                "Registre" => Format::Registre,
                "RegistreNom" => Format::RegistreNom,
                "Moteur" => Format::Moteur,
                _ => Format::Aide,
            },
            fichiers: textes(&v["Fichier"]),
            chemin: s("Chemin"),
            cles: textes(&v["Cle"]),
            avant: s("Avant"),
            apres: s("Apres"),
            section: s("Section"),
            oui: ou("Oui", true),
            non: ou("Non", false),
            en_partie: textes(&v["EnPartie"]),
            commentaires: vrai(&v["Commentaires"]),
            creer: vrai(&v["Creer"]),
            sans_fermer: vrai(&v["SansFermer"]),
            suite: s("Suite"),
            detail: s("Detail"),
            aide: s("Aide"),
            ouvrir: s("Ouvrir"),
            bouton: s("Bouton"),
            processus: textes(&v["Processus"]),
        }
    }
    pub fn cle(&self) -> &str {
        self.cles.first().map_or("", |s| s)
    }
    /// Opti Monor sait le changer.
    pub fn se_change(&self) -> bool {
        self.format != Format::Aide
    }
    /// Ce qui est écrit sous le nom du programme.
    pub fn detail(&self) -> String {
        t(if self.se_change() { &self.detail } else { &self.aide })
    }
}

/// Comment le fermer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fermer {
    /// Comme à l'arrêt de Windows : il garde sa session.
    #[default]
    Session,
    /// Comme un clic sur sa croix.
    Fenetre,
    /// Avec son propre argument d'arrêt.
    Arret,
}
#[derive(Clone, Debug, Default)]
pub struct Programme {
    pub id: String,
    pub nom: String,
    processus: Vec<String>,
    /// Ses .exe trouvés sur ce PC.
    pub chemins: Vec<String>,
    motifs: Vec<String>,
    arguments: String,
    fermer: Fermer,
    forcer: bool,
    argument_arret: String,
    jeu_ouvert: Option<(String, String)>,
    avertir: String,
    reglages: [Option<Reglage>; 3],
}
impl Programme {
    fn de(v: &Value) -> Programme {
        let s = |k: &str| mot(&v[k]);
        Programme {
            id: s("Id"),
            nom: s("Nom"),
            processus: textes(&v["Processus"]),
            chemins: textes(&v["Exe"]).iter().filter_map(|c| resoudre(c)).filter(|c| present(c)).collect(),
            motifs: textes(&v["Motifs"]),
            arguments: s("Arguments"),
            fermer: match s("Fermer").as_str() {
                "Arret" => Fermer::Arret,
                "Fenetre" => Fermer::Fenetre,
                _ => Fermer::Session,
            },
            forcer: vrai(&v["Forcer"]),
            argument_arret: s("ArgumentArret"),
            jeu_ouvert: (!v["JeuOuvert"].is_null()).then(|| (mot(&v["JeuOuvert"]["Chemin"]), mot(&v["JeuOuvert"]["Nom"]))),
            avertir: s("Avertir"),
            reglages: Genre::TOUS.map(|g| v.get(g.cle()).map(Reglage::de)),
        }
    }
    pub fn reglage(&self, g: Genre) -> Option<&Reglage> {
        self.reglages[g as usize].as_ref()
    }
    /// Ce programme ouvert est-il celui-ci ? `chemin` est vide quand Windows ne veut pas le dire.
    pub fn possede(&self, nom: &str, chemin: &str) -> bool {
        if !self.processus.iter().any(|p| p.eq_ignore_ascii_case(nom)) {
            return false;
        }
        let dossier = |c: &String| Path::new(c).parent().is_some_and(|d| dans(chemin, &d.to_string_lossy()));
        chemin.is_empty() || self.chemins.iter().any(dossier) || self.motifs.iter().any(|m| joker(m, chemin)) || (self.chemins.is_empty() && self.motifs.is_empty())
    }
    pub fn ouverts(&self) -> Vec<Ouvert> {
        ouverts(&self.processus).into_iter().filter(|o| self.possede(&o.nom, &o.chemin)).collect()
    }
}
/// Ce chemin est dans ce dossier.
pub fn dans(chemin: &str, dossier: &str) -> bool {
    !dossier.is_empty() && chemin.to_lowercase().strip_prefix(dossier.trim_end_matches('\\').to_lowercase().as_str()).is_some_and(|r| r.starts_with('\\'))
}

/// Un nom plus clair que celui du fichier, pour la liste en direct.
struct NomConnu {
    nom: String,
    chemin: String,
    processus: Vec<String>,
}
#[derive(Default)]
pub struct Catalogue {
    pub programmes: Vec<Arc<Programme>>,
    noms: Vec<NomConnu>,
    windows: HashMap<String, String>,
}
/// Le catalogue, réduit aux programmes de ce PC. À lire à part.
pub fn catalogue(d: &Dossier) -> Catalogue {
    comprendre(&lire_psd1(&d.0.join("Application\\Applis.psd1")))
}
#[cfg(test)]
pub fn pour_essais(v: &Value) -> Catalogue {
    comprendre(v)
}
fn comprendre(v: &Value) -> Catalogue {
    let installe = |v: &&Value| textes(&v["Presence"]).iter().filter_map(|c| resoudre(c)).any(|c| present(&c));
    let programme = |v: &Value| Some(Programme::de(v)).filter(|p| !p.chemins.is_empty() || installe(&v)).map(Arc::new);
    Catalogue {
        programmes: liste(&v["Programmes"]).into_iter().filter_map(programme).collect(),
        noms: liste(&v["Noms"]).into_iter().map(|n| NomConnu { nom: mot(&n["Nom"]), chemin: mot(&n["Chemin"]), processus: textes(&n["Processus"]) }).collect(),
        windows: v["Windows"].as_object().into_iter().flatten().map(|(k, n)| (k.to_lowercase(), mot(n))).collect(),
    }
}
impl Catalogue {
    /// Les programmes qui ont ce genre de réglage : ceux qui se changent d'un clic d'abord.
    pub fn du(&self, g: Genre) -> Vec<Arc<Programme>> {
        let ceux = |oui: bool| self.programmes.iter().filter(move |p| p.reglage(g).is_some_and(|r| r.se_change() == oui)).cloned();
        ceux(true).chain(ceux(false)).collect()
    }
    pub fn trouver(&self, id: &str) -> Option<&Arc<Programme>> {
        self.programmes.iter().find(|p| p.id == id)
    }
    /// Un morceau de Windows, avec un nom simple.
    pub fn de_windows(&self, nom: &str) -> Option<String> {
        self.windows.get(&nom.to_lowercase()).map(|n| t(n))
    }
    pub fn nom_connu(&self, nom: &str, chemin: &str) -> Option<String> {
        self.noms.iter().find(|n| (!n.chemin.is_empty() && joker(&n.chemin, chemin)) || n.processus.iter().any(|p| p.eq_ignore_ascii_case(nom))).map(|n| t(&n.nom))
    }
    /// Les noms des programmes du catalogue ouverts en ce moment.
    pub fn ouverts(&self) -> Vec<String> {
        let noms: Vec<String> = self.programmes.iter().flat_map(|p| p.processus.clone()).collect();
        let v = ouverts(&noms);
        self.programmes.iter().filter(|p| v.iter().any(|o| p.possede(&o.nom, &o.chemin))).map(|p| p.id.clone()).collect()
    }
    /// L'état de tous les réglages d'un genre. `reglages` : ceux de Windows, pour les quelques-uns qui en dépendent.
    pub fn etats(&self, g: Genre, reglages: &Reglages) -> HashMap<String, Lu> {
        self.programmes.iter().filter_map(|p| Some((p.id.clone(), p.reglage(g).filter(|r| r.se_change())?.etat(reglages)))).collect()
    }
    /// Un de ces réglages dépend de ceux de Windows.
    pub fn du_moteur(&self) -> bool {
        self.programmes.iter().any(|p| p.reglages.iter().flatten().any(|r| r.format == Format::Moteur))
    }
}

// ---------------------------------------------------------------- Chemins ------

fn profil_firefox() -> Option<String> {
    let base = pc::etendre("%APPDATA%\\Mozilla\\Firefox");
    let texte = std::fs::read_to_string(format!("{base}\\profiles.ini")).ok()?;
    let c = profil_defaut(&texte)?.replace('/', "\\");
    Some(if Path::new(&c).is_absolute() { c } else { format!("{base}\\{c}") })
}
/// Le profil de la version installée, sinon celui marqué par défaut.
fn profil_defaut(ini: &str) -> Option<String> {
    let sections: Vec<(&str, Vec<(&str, &str)>)> = ini.split("\n[").map(|s| s.trim_start_matches('[')).map(|s| (s, s.lines().skip(1).filter_map(|l| l.trim_end().split_once('=')).collect())).collect();
    let vaut = |v: &[(&str, &str)], k: &str| v.iter().find(|x| x.0 == k).map(|x| x.1.trim().to_string()).filter(|x| !x.is_empty());
    let installe = sections.iter().filter(|s| s.0.starts_with("Install")).find_map(|s| vaut(&s.1, "Default"));
    installe.or_else(|| sections.iter().filter(|s| vaut(&s.1, "Default").as_deref() == Some("1")).find_map(|s| vaut(&s.1, "Path")))
}
/// Remplace {Steam}, {Firefox}, {Installe:...} et %VARIABLE%. Rien si le programme n'est pas là.
fn resoudre(c: &str) -> Option<String> {
    let Some((debut, fin)) = c.find('{').and_then(|i| Some((i, i + c[i..].find('}')?))) else { return Some(pc::etendre(c)) };
    let dossier = match &c[debut + 1..fin] {
        "Steam" => pc::lire_texte("HKCU:\\Software\\Valve\\Steam", "SteamPath"),
        "Firefox" => profil_firefox()?,
        x => {
            let nom = x.strip_prefix("Installe:")?;
            let ici = |r: &&str| pc::lire_texte(&format!("{r}\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{nom}"), "InstallLocation");
            ["HKLM:\\SOFTWARE\\WOW6432Node", "HKLM:\\SOFTWARE", "HKCU:\\Software"].iter().map(ici).find(|s| !s.is_empty())?
        }
    };
    let dossier = dossier.replace('/', "\\");
    (!dossier.is_empty()).then(|| pc::etendre(&[&c[..debut], dossier.trim_end_matches('\\'), &c[fin + 1..]].concat()))
}
fn present(c: &str) -> bool {
    if c.starts_with("HK") && c.contains(":\\") { pc::existe(c) } else { Path::new(c).exists() }
}
/// Les fichiers de ce nom. Seule l'étoile est un motif : un dossier « Jeux [SSD] » est à prendre tel quel.
fn chercher(c: &str) -> Vec<PathBuf> {
    let mut v = vec![PathBuf::new()];
    for m in Path::new(c).components() {
        let nom = m.as_os_str().to_string_lossy();
        if nom.contains('*') {
            v = v.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().filter(|f| joker(&nom, &f.file_name().to_string_lossy())).map(|f| f.path()).collect();
            v.sort();
        } else {
            v.iter_mut().for_each(|d| d.push(m));
        }
    }
    v.retain(|f| fichiers::existe(f));
    v
}

// --------------------------------------------------------- Lire et changer ------

impl Reglage {
    fn voulu(&self, actif: bool) -> &Value {
        if actif { &self.oui } else { &self.non }
    }
    fn ses_fichiers(&self) -> Vec<PathBuf> {
        self.fichiers.iter().filter_map(|f| resoudre(f)).flat_map(|f| chercher(&f)).collect()
    }
    /// Ce programme marche sans fichier de réglages, tout y est alors d'office. Le fichier est créé au premier changement.
    fn a_creer(&self) -> Option<PathBuf> {
        self.fichiers.iter().filter(|_| self.creer).filter_map(|f| resoudre(f)).map(PathBuf::from).find(|f| f.parent().is_some_and(Path::is_dir))
    }
    fn cache(&self) -> String {
        format!("{}.OptiMonor", self.cle())
    }
    /// L'état du réglage. Un réglage jamais touché n'est pas dans le fichier : tous ces programmes l'activent alors d'office.
    pub fn etat(&self, reglages: &Reglages) -> Lu {
        match self.format {
            Format::Moteur => reglages.catalogue.trouver(self.cle()).map_or(Lu::Absent, |_| reglages.lu(self.cle())),
            Format::RegistreNom if pc::lire(&self.chemin, self.cle()).is_some() => Lu::Active,
            Format::RegistreNom if pc::lire(&self.chemin, &self.cache()).is_some() => Lu::Desactive,
            Format::RegistreNom | Format::Aide => Lu::Absent,
            Format::Registre => self.ensemble(self.cles.iter().map(|n| pc::lire(&self.chemin, n).map(|r| r.texte())).collect()),
            _ => {
                let v: Rendu<Vec<_>> = self.ses_fichiers().iter().map(|f| fichiers::valeur(&fichiers::lire(f)?.0, self)).collect();
                match v {
                    Ok(v) if v.is_empty() => if self.a_creer().is_some() { Lu::Active } else { Lu::Absent },
                    Ok(v) => self.ensemble(v),
                    Err(_) => Lu::Inconnu,
                }
            }
        }
    }
    /// Un seul état pour plusieurs valeurs (plusieurs comptes, plusieurs clés).
    fn ensemble(&self, v: Vec<Option<String>>) -> Lu {
        let un = |v: &Option<String>| match v {
            None => Lu::Active,
            Some(v) if v.eq_ignore_ascii_case(&mot(&self.oui)) => Lu::Active,
            Some(v) if v.eq_ignore_ascii_case(&mot(&self.non)) => Lu::Desactive,
            Some(v) if self.en_partie.iter().any(|e| e.eq_ignore_ascii_case(v)) => Lu::Partiel,
            _ => Lu::Inconnu,
        };
        let v: Vec<Lu> = v.iter().map(un).collect();
        match v.first() {
            Some(e) if v.iter().all(|x| x == e) => *e,
            _ if v.contains(&Lu::Inconnu) => Lu::Inconnu,
            _ => Lu::Partiel,
        }
    }
    /// Change le réglage, puis vérifie. Le programme doit être fermé.
    fn regler(&self, actif: bool) -> Rendu<()> {
        match self.format {
            Format::RegistreNom => {
                // L'emplacement est gardé sous un autre nom : le réactiver le remet exactement comme avant.
                let (nom, cache) = (self.cle().to_string(), self.cache());
                let (de, vers) = if actif { (cache, nom) } else { (nom, cache) };
                let v = pc::lire(&self.chemin, &de).ok_or_else(|| t("rien à changer"))?;
                pc::ecrire(&self.chemin, &vers, &v)?;
                pc::enlever(&self.chemin, &de)?;
            }
            Format::Registre => {
                let v = self.voulu(actif);
                let v = v.as_u64().map_or_else(|| Reg::Texte(mot(v)), |n| Reg::Mot(n as u32));
                self.cles.iter().try_for_each(|n| pc::ecrire(&self.chemin, n, &v))?;
            }
            Format::Aide | Format::Moteur => return Err(t("rien à changer")),
            _ => self.regler_fichiers(&mot(self.voulu(actif)), actif)?,
        }
        let voulu = if actif { Lu::Active } else { Lu::Desactive };
        if self.etat(&Reglages::default()) == voulu { Ok(()) } else { Err(t("le réglage n'a pas été gardé")) }
    }
    fn regler_fichiers(&self, voulu: &str, actif: bool) -> Rendu<()> {
        let mut v = self.ses_fichiers();
        if let (true, Some(f)) = (v.is_empty(), self.a_creer()) {
            fichiers::creer(&f)?;
            v.push(f);
        }
        if v.is_empty() {
            return Err(t("ouvre-le une première fois, puis réessaie"));
        }
        // Tout est préparé avant d'écrire : un fichier inattendu ne laisse pas un compte changé et l'autre non.
        let mut prets = vec![];
        for f in v {
            if std::fs::symlink_metadata(&f).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(t("son fichier de réglages est un lien vers un autre : change-le dans l'appli"));
            }
            let (mut texte, marque) = fichiers::lire(&f)?;
            if self.format == Format::Json && texte.trim().is_empty() {
                texte = fichiers::VIDE.into(); // vide : comme s'il n'y avait encore aucun réglage
            }
            let actuelle = fichiers::valeur(&texte, self)?;
            if actuelle.as_deref() == Some(voulu) || (actif && actuelle.is_none()) {
                continue;
            }
            let neuf = fichiers::mettre(&texte, self, voulu)?;
            if fichiers::valeur(&neuf, self)?.as_deref() != Some(voulu) {
                return Err(fichiers::inattendu());
            }
            prets.push((f, neuf, marque));
        }
        prets.iter().try_for_each(|(f, neuf, marque)| fichiers::ecrire(f, neuf, *marque))
    }
}

// ---------------------------------------------- Fermer, changer, rouvrir ------

/// Un programme ouvert dans la session de la personne.
#[derive(Clone, Debug)]
pub struct Ouvert {
    pub numero: u32,
    pub nom: String,
    /// Vide quand Windows ne veut pas le dire.
    pub chemin: String,
}
pub fn session(numero: u32) -> u32 {
    let mut s = u32::MAX;
    let _ = unsafe { ProcessIdToSessionId(numero, &mut s) };
    s
}
/// Ceux de ces noms, dans la session de la personne.
pub fn ouverts(noms: &[String]) -> Vec<Ouvert> {
    let ici = session(std::process::id());
    let noms: Vec<&str> = noms.iter().map(|n| n.as_str()).collect();
    processus(&noms).into_iter().filter(|p| session(p.numero) == ici).map(Ouvert::de).collect()
}
impl Ouvert {
    fn de(p: Processus) -> Ouvert {
        Ouvert { chemin: p.chemin().unwrap_or_default(), numero: p.numero, nom: p.nom }
    }
}
/// Tous les programmes ouverts, même ceux de Windows et des autres comptes.
pub fn tous_ouverts() -> Vec<Ouvert> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Prise) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut encore = Process32FirstW(s.0, &mut e).is_ok();
        while encore {
            let nom = pc::u16z(&e.szExeFile);
            let nom = nom.get(..nom.len().saturating_sub(4)).filter(|_| nom.to_lowercase().ends_with(".exe")).map_or(nom.clone(), |n| n.into());
            v.push(Ouvert::de(Processus { numero: e.th32ProcessID, nom }));
            encore = Process32NextW(s.0, &mut e).is_ok();
        }
    }
    v
}
struct Prise(HANDLE);
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Quand il a été ouvert.
pub fn naissance(numero: u32) -> u64 {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, numero).map(Prise) else { return u64::MAX };
        let mut d = [FILETIME::default(); 4];
        let [a, b, c, e] = &mut d;
        let _ = GetProcessTimes(p.0, a, b, c, e);
        ((d[0].dwHighDateTime as u64) << 32) | d[0].dwLowDateTime as u64
    }
}
/// Toutes les fenêtres de ces programmes, même cachées.
fn fenetres(numeros: &[u32]) -> Vec<HWND> {
    unsafe extern "system" fn une(h: HWND, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut Vec<HWND>) };
        v.push(h);
        true.into()
    }
    let mut v: Vec<HWND> = vec![];
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&mut v as *mut _ as isize)) };
    v.retain(|h| {
        let mut n = 0;
        unsafe { GetWindowThreadProcessId(*h, Some(&mut n)) };
        numeros.contains(&n)
    });
    v
}
/// La même demande qu'à l'arrêt de Windows : les programmes gardent leur session. Faux si l'un d'eux refuse (un travail pas enregistré).
fn fin_de_session(numeros: &[u32]) -> bool {
    let v = fenetres(numeros);
    let demander = |h: &HWND, message, w| unsafe {
        let mut r = 0usize;
        (SendMessageTimeoutW(*h, message, WPARAM(w), LPARAM(1), SMTO_ABORTIFHUNG, 3000, Some(&mut r)).0 != 0, r)
    };
    if v.iter().any(|h| demander(h, WM_QUERYENDSESSION, 0) == (true, 0)) {
        return false;
    }
    v.iter().for_each(|h| {
        demander(h, WM_ENDSESSION, 1);
    });
    true
}
/// Ferme ces programmes comme à l'arrêt de Windows. `forcer` : de force s'ils ne répondent pas ; seulement s'il n'y a jamais de travail à perdre.
fn fermer_session(v: &[Ouvert], secondes: u64, forcer: bool) -> bool {
    let numeros: Vec<u32> = v.iter().map(|o| o.numero).collect();
    // Tenus pendant l'attente : leur numéro ne peut pas passer à un autre programme.
    let droits = |n: &u32| unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, *n).or_else(|_| OpenProcess(PROCESS_SYNCHRONIZE, false, *n)) }.map(Prise);
    let tenus: Vec<_> = numeros.iter().map(droits).collect();
    let ouverts = || tenus.iter().filter(|p| match p {
        Ok(p) => (unsafe { WaitForSingleObject(p.0, 0) }) != WAIT_OBJECT_0,
        Err(e) => e.code() != ERROR_INVALID_PARAMETER.to_hresult(), // déjà fermé
    });
    if !fin_de_session(&numeros) {
        return false;
    }
    for _ in 0..secondes * 4 {
        if ouverts().next().is_none() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if forcer {
        ouverts().flatten().for_each(|p| {
            let _ = unsafe { TerminateProcess(p.0, 0) };
        });
        std::thread::sleep(Duration::from_millis(700));
    }
    ouverts().next().is_none()
}
impl Programme {
    fn attendre_fermeture(&self, secondes: i64) -> bool {
        let fin = maintenant() + secondes;
        while !self.ouverts().is_empty() {
            if maintenant() > fin {
                return false;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        true
    }
    fn se_fermer(&self, v: &[Ouvert]) -> Rendu<()> {
        if self.jeu_ouvert.as_ref().is_some_and(|(c, n)| pc::lire(c, n).is_some_and(|r| r.nombre().unwrap_or(1) != 0)) {
            return Err(t("un jeu est ouvert, ferme-le d'abord"));
        }
        let ferme = effet(&format!("{} se ferme", self.nom), || -> Rendu<bool> {
            Ok(match self.fermer {
                Fermer::Arret => {
                    lancer(self.chemins.first().map_or("", |c| c), &self.argument_arret, "")?;
                    self.attendre_fermeture(30)
                }
                Fermer::Fenetre => {
                    let principale = |h: &HWND| unsafe { IsWindowVisible(*h).as_bool() && GetWindow(*h, GW_OWNER).is_err() && GetWindowLongW(*h, GWL_STYLE) as u32 & WS_DISABLED.0 == 0 };
                    for o in v {
                        if let Some(h) = fenetres(&[o.numero]).into_iter().find(principale) {
                            let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                        }
                    }
                    self.attendre_fermeture(12)
                }
                Fermer::Session => fermer_session(v, 8, self.forcer),
            })
        })?;
        if ferme || a_blanc() { Ok(()) } else { Err(t("il ne s'est pas fermé. Ferme-le toi-même (son logo est peut-être près de l'horloge), puis réessaie")) }
    }
    /// Rend ce qui n'a pas marché, à ajouter au bilan.
    fn se_rouvrir(&self, chemin: &str) -> Option<String> {
        let rate = |quoi: &str| Some(tf("%1 : %2", &[&self.nom, &t(quoi)]));
        if !a_blanc() && ouverts(&self.processus).iter().any(|o| o.chemin.eq_ignore_ascii_case(chemin)) {
            return None;
        }
        // Une appli du Store se lance par son identifiant, pas par son .exe.
        if let Some(f) = famille(chemin) {
            let Some(id) = identifiant(&f) else { return rate("introuvable, à rouvrir à la main") };
            let _ = lancer(&format!("shell:AppsFolder\\{id}"), "", "");
            return None;
        }
        if !Path::new(chemin).exists() {
            return rate("introuvable (mise à jour ?), à rouvrir à la main");
        }
        let dossier = Path::new(chemin).parent().unwrap_or(Path::new("")).to_string_lossy().to_string();
        lancer(chemin, &self.arguments, &dossier).err().map(|e| tf("%1 : %2", &[&self.nom, &e]))
    }
    /// Ferme, change et rouvre. Rend la suite du bilan.
    fn changer(&self, r: &Reglage, actif: bool) -> Rendu<String> {
        let v = self.ouverts();
        let chemin = match self.fermer {
            Fermer::Arret => self.chemins.first().cloned(),
            _ => v.iter().filter(|o| !o.chemin.is_empty()).min_by_key(|o| naissance(o.numero)).map(|o| o.chemin.clone()),
        };
        if !v.is_empty() {
            self.se_fermer(&v)?;
        }
        // Rouvert même si le changement échoue : la personne retrouve son programme.
        let fait = r.regler(actif);
        let suite = chemin.and_then(|c| self.se_rouvrir(&c)).unwrap_or_default();
        fait.map(|_| suite)
    }
}

/// « Éditeur.Appli_code » pour un programme rangé dans WindowsApps.
pub fn famille(chemin: &str) -> Option<String> {
    let i = chemin.to_lowercase().find("\\windowsapps\\")? + 13;
    let (paquet, _) = chemin[i..].split_once('\\')?;
    let (nom, reste) = paquet.split_once('_')?;
    Some(format!("{nom}_{}", reste.rsplit_once("__")?.1)).filter(|_| !nom.is_empty())
}
/// L'identifiant qui ouvre une appli du Store, comme dans le menu Démarrer.
pub fn identifiant(famille: &str) -> Option<String> {
    pc::com();
    let debut = format!("{}!", famille.to_lowercase());
    unsafe {
        let d: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None).ok()?;
        let e: IEnumShellItems = d.BindToHandler(None, &BHID_EnumItems).ok()?;
        loop {
            let mut un = [None];
            e.Next(&mut un, None).ok()?;
            let nom = un[0].take()?.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok()?;
            let s = nom.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(nom.0 as _));
            if s.to_lowercase().starts_with(&debut) {
                return Some(s);
            }
        }
    }
}
/// Comme un double clic, dans ce dossier.
pub fn lancer(cible: &str, arguments: &str, dossier: &str) -> Rendu<()> {
    effet(&format!("ouvre {cible} {arguments}"), || {
        let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(cible), &HSTRING::from(arguments), &HSTRING::from(dossier), SW_SHOWNORMAL) };
        if r.0 as usize > 32 { Ok(()) } else { Err(Error::from_thread().message()) }
    })
}

// ------------------------------------------------ Ce que montrent les onglets ------

/// La ligne d'un programme, pour l'onglet qui montre ce genre de réglage. `etat` : rien tant qu'il n'est pas lu.
pub fn ligne(p: &Programme, g: Genre, etat: Option<Lu>, page: Page) -> Option<Ligne> {
    let r = p.reglage(g)?;
    let mut l = Ligne::nouvelle(t(&p.nom), r.detail());
    if !r.se_change() && g == Genre::Confidentialite {
        l = l.droite(Droite::Etat(t("À vérifier dans l'appli"), Ton::Texte));
    }
    if let Some(e) = etat.filter(|_| r.se_change()) {
        l = l.droite(Droite::Etat(g.dire_seul(e), if matches!(e, Lu::Partiel | Lu::Inconnu) { Ton::Alerte } else { Ton::Texte }));
        l = l.droite(bascule(p, g, e, page));
        l.inactif = !matches!(e, Lu::Active | Lu::Desactive | Lu::Partiel);
    }
    if !r.ouvrir.is_empty() {
        l = l.bouton(B::simple(t(&r.bouton), Action::faire(page, "programme-ouvrir", json!([p.id, g.cle()]))).nom(format!("{} : {}", t(&p.nom), t(&r.bouton))));
    }
    Some(l)
}
/// Son interrupteur : demande « programme » à l'onglet.
pub fn bascule(p: &Programme, g: Genre, etat: Lu, page: Page) -> Droite {
    let oui = match etat {
        Lu::Active => Some(true),
        Lu::Desactive => Some(false),
        _ => None,
    };
    Droite::Bascule(oui, t(&p.nom), Action::faire(page, "programme", json!([p.id, g.cle(), oui != Some(true)])))
}
/// Ce que le bouton d'une ligne ouvre.
pub fn a_ouvrir(c: &Catalogue, v: &Value) -> Option<(String, String)> {
    let p = c.trouver(&mot(&v[0]))?;
    let r = p.reglage(Genre::de(&mot(&v[1]))?)?;
    (!r.ouvrir.is_empty()).then(|| (t(&p.nom), pc::etendre(&r.ouvrir)))
}

/// Un interrupteur touché.
#[derive(Clone, Debug)]
pub struct Demande {
    pub programme: Arc<Programme>,
    pub genre: Genre,
    pub actif: bool,
    pub avant: Lu,
}
impl Demande {
    /// `v` : ce que donne l'interrupteur. `etat` : ce que dit la page en ce moment.
    pub fn de(c: &Catalogue, v: &Value, etat: impl Fn(Genre, &str) -> Option<Lu>) -> Option<Demande> {
        let (id, genre) = (mot(&v[0]), Genre::de(&mot(&v[1]))?);
        let programme = c.trouver(&id)?.clone();
        programme.reglage(genre).filter(|r| r.se_change())?;
        Some(Demande { avant: etat(genre, &id)?, programme, genre, actif: v[2].as_bool()? })
    }
    fn reglage(&self) -> &Reglage {
        self.programme.reglages[self.genre as usize].as_ref().expect("vérifié dans `de`")
    }
    fn apres(&self) -> Lu {
        if self.actif { Lu::Active } else { Lu::Desactive }
    }
    /// Un réglage de Windows : il se change avec `moteur::changer`, pas ici.
    pub fn du_moteur(&self) -> Option<moteur::Demande> {
        let r = self.reglage();
        (r.format == Format::Moteur).then(|| (r.cle().to_string(), if self.actif { Voulu::Active } else { Voulu::Desactive }))
    }
    /// « Fermer et rouvrir Steam ? »
    pub fn question(&self, oui: Action) -> Fiche {
        let (p, g) = (&self.programme, self.genre);
        let avertir = if p.avertir.is_empty() { String::new() } else { t(&p.avertir) };
        Fiche {
            titre: tf("Fermer et rouvrir %1 ?", &[&t(&p.nom)]),
            texte: tf("%1 ne lit ce réglage qu'à son ouverture. Opti Monor va le fermer, changer le réglage, puis le rouvrir. %2", &[&t(&p.nom), &avertir]).trim().into(),
            lignes: vec![choix::Ligne { nom: g.nom(), avant: g.dire(self.avant), apres: g.dire(self.apres()), souci: String::new() }],
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Fermer et changer"), true, oui)],
            ..Default::default()
        }
    }
    /// Ce qui est dit pendant ce temps, si le programme doit se fermer.
    pub fn attente(&self) -> String {
        tf("%1 se ferme, change de réglage puis se rouvre...", &[&t(&self.programme.nom)])
    }
    /// Change le réglage et rend la phrase du bilan. À part. `None` : le programme est ouvert, il faut d'abord demander (`question`), puis revenir avec `fermer`.
    pub fn faire(&self, fermer: bool) -> Option<String> {
        let (p, r) = (&self.programme, self.reglage());
        let fait = if fermer {
            p.changer(r, self.actif)
        } else if !r.sans_fermer && !p.ouverts().is_empty() {
            return None;
        } else {
            r.regler(self.actif).map(|_| if r.suite.is_empty() { String::new() } else { t(&r.suite) })
        };
        let nom = t(&p.nom);
        Some(match fait {
            Ok(suite) => format!("{} {suite}", tf("%1 de %2 : %3 → %4.", &[&self.genre.nom(), &nom, &self.genre.dire(self.avant), &self.genre.dire(self.apres())])).trim().into(),
            Err(e) => tf("%1 n'a pas été changé : %2.", &[&nom, &e.trim_end_matches('.')]),
        })
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn r(v: Value) -> Reglage {
        Reglage::de(&v)
    }
    fn acceleration(oui: &str) -> Value {
        json!({ "Format": "Json", "Cle": oui })
    }
    /// Coupe puis remet, et regarde le texte à chaque fois.
    fn aller_retour(v: Value, depart: &str, coupe: &str, remis: &str) {
        let r = r(v);
        let a = fichiers::mettre(depart, &r, &mot(&r.non)).unwrap();
        assert_eq!(a, coupe);
        assert_eq!(fichiers::valeur(&a, &r).unwrap().unwrap(), mot(&r.non));
        assert_eq!(fichiers::mettre(&a, &r, &mot(&r.oui)).unwrap(), remis);
    }
    #[test]
    fn json_seule_la_valeur_change() {
        let c = "hardware_acceleration_mode/enabled";
        aller_retour(acceleration(c), r#"{"a":{"enabled":true}}"#, r#"{"hardware_acceleration_mode":{"enabled":false},"a":{"enabled":true}}"#, r#"{"hardware_acceleration_mode":{"enabled":true},"a":{"enabled":true}}"#);
        aller_retour(acceleration(c), "{}", r#"{"hardware_acceleration_mode":{"enabled":false}}"#, r#"{"hardware_acceleration_mode":{"enabled":true}}"#);
        aller_retour(acceleration(c), r#"{"x":[1,{"hardware_acceleration_mode":{"enabled":true}}],"hardware_acceleration_mode":{"v":2}}"#, r#"{"x":[1,{"hardware_acceleration_mode":{"enabled":true}}],"hardware_acceleration_mode":{"enabled":false,"v":2}}"#, r#"{"x":[1,{"hardware_acceleration_mode":{"enabled":true}}],"hardware_acceleration_mode":{"enabled":true,"v":2}}"#);
        aller_retour(acceleration("featureOverlay"), r#"{"x":{"featureOverlay":true},"featureOverlay":true}"#, r#"{"x":{"featureOverlay":true},"featureOverlay":false}"#, r#"{"x":{"featureOverlay":true},"featureOverlay":true}"#);
        aller_retour(acceleration("brave/p3a/enabled"), r#"{"brave":{"p3a":{"n":1}}}"#, r#"{"brave":{"p3a":{"enabled":false,"n":1}}}"#, r#"{"brave":{"p3a":{"enabled":true,"n":1}}}"#);
        // Battle.net : des textes, et sa mise en page.
        let b = json!({ "Format": "Json", "Cle": "Client/HardwareAcceleration", "Oui": "\"true\"", "Non": "\"false\"" });
        aller_retour(b, "{\r\n    \"Client\": {\r\n        \"Lang\": \"fr\"\r\n    }\r\n}", "{\r\n    \"Client\": {\r\n        \"HardwareAcceleration\": \"false\",\r\n        \"Lang\": \"fr\"\r\n    }\r\n}", "{\r\n    \"Client\": {\r\n        \"HardwareAcceleration\": \"true\",\r\n        \"Lang\": \"fr\"\r\n    }\r\n}");
    }
    #[test]
    fn json_avec_commentaires() {
        let v = json!({ "Format": "Json", "Cle": "disable-hardware-acceleration", "Oui": "false", "Non": "true", "Commentaires": true });
        let depart = "// é \"disable-hardware-acceleration\": 1\r\n{\r\n\t/* \"a\": { */\r\n\t// \"disable-hardware-acceleration\": true,\r\n\t\"u\": \"http://x\", // fin\r\n}";
        let coupe = depart.replacen("{\r\n\t/*", "{\r\n\t\"disable-hardware-acceleration\": true,\r\n\t/*", 1);
        assert_eq!(fichiers::valeur(depart, &r(v.clone())), Ok(None));
        assert_eq!(fichiers::mettre(depart, &r(v), "true").unwrap(), coupe);
    }
    #[test]
    fn json_refuse() {
        let r = r(acceleration("x"));
        for s in ["{\"x\":tru", "[1]", "\"x\""] {
            assert_eq!(fichiers::mettre(s, &r, "false"), Err(fichiers::inattendu()), "{s}");
        }
    }
    #[test]
    fn texte_yaml_et_steam() {
        let firefox = json!({ "Format": "Ligne", "Avant": "user_pref(\"layers.acceleration.disabled\", ", "Apres": ");", "Oui": "false", "Non": "true" });
        aller_retour(firefox, "user_pref(\"a\", 1);\r\n", "user_pref(\"a\", 1);\r\nuser_pref(\"layers.acceleration.disabled\", true);\r\n", "user_pref(\"a\", 1);\r\nuser_pref(\"layers.acceleration.disabled\", false);\r\n");
        let obs = json!({ "Format": "Ligne", "Section": "General", "Avant": "BrowserHWAccel=", "Oui": "true", "Non": "false" });
        aller_retour(obs.clone(), "[A]\nx=1\n[General]\ny=2\n", "[A]\nx=1\n[General]\nBrowserHWAccel=false\ny=2\n", "[A]\nx=1\n[General]\nBrowserHWAccel=true\ny=2\n");
        aller_retour(obs, "[A]\nx=1", "[A]\nx=1\n[General]\nBrowserHWAccel=false\n", "[A]\nx=1\n[General]\nBrowserHWAccel=true\n");
        let ubi = json!({ "Format": "Yaml", "Cle": "overlay/enabled" });
        aller_retour(ubi.clone(), "misc:\n  enabled: true\noverlay:\n  fps: 1\n  enabled: true # é\nz: 1\n", "misc:\n  enabled: true\noverlay:\n  fps: 1\n  enabled: false # é\nz: 1\n", "misc:\n  enabled: true\noverlay:\n  fps: 1\n  enabled: true # é\nz: 1\n");
        assert!(fichiers::mettre("misc:\n  enabled: true\n", &r(ubi), "false").is_err());
        let steam = json!({ "Format": "Vdf", "Cle": "system/EnableGameOverlay", "Oui": "1", "Non": "0" });
        aller_retour(steam.clone(), "\"U\"\n{\n\t\"system\"\n\t{\n\t\t\"a\"\t\t\"1\"\n\t}\n}\n", "\"U\"\n{\n\t\"system\"\n\t{\n\t\t\"EnableGameOverlay\"\t\t\"0\"\n\t\t\"a\"\t\t\"1\"\n\t}\n}\n", "\"U\"\n{\n\t\"system\"\n\t{\n\t\t\"EnableGameOverlay\"\t\t\"1\"\n\t\t\"a\"\t\t\"1\"\n\t}\n}\n");
        aller_retour(steam.clone(), "\"U\"\n{\n\t\"b\"\t\t\"1\"\n}\n", "\"U\"\n{\n\t\"b\"\t\t\"1\"\n\t\"system\"\n\t{\n\t\t\"EnableGameOverlay\"\t\t\"0\"\n\t}\n}\n", "\"U\"\n{\n\t\"b\"\t\t\"1\"\n\t\"system\"\n\t{\n\t\t\"EnableGameOverlay\"\t\t\"1\"\n\t}\n}\n");
        assert!(fichiers::mettre("n'importe quoi", &r(steam), "0").is_err());
    }
    /// De vrais fichiers, dans un dossier à nous.
    #[test]
    fn programmes_fichiers() {
        crate::langue::forcer(None);
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target\\essai-programmes-{}", std::process::id()));
        let ecrire = |n: &str, o: &[u8]| {
            let f = d.join(n);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, o).unwrap();
            f.display().to_string()
        };
        let lire = |f: &str| std::fs::read(f).unwrap();
        let vide = Reglages::default();
        // La marque du début reste.
        let f = ecrire("a.json", b"\xef\xbb\xbf{\"x\":true}");
        let x = r(json!({ "Format": "Json", "Cle": "x", "Fichier": f }));
        assert_eq!(x.etat(&vide), Lu::Active);
        x.regler(false).unwrap();
        assert_eq!((x.etat(&vide), lire(&f)), (Lu::Desactive, b"\xef\xbb\xbf{\"x\":false}".to_vec()));
        // Illisible, d'un autre encodage, jamais ouvert : rien n'est touché.
        for (o, etat) in [(&b"{\"x\":tru"[..], Lu::Inconnu), (b"\xff\xfe{\0", Lu::Inconnu)] {
            let f = ecrire("b.json", o);
            let x = r(json!({ "Format": "Json", "Cle": "x", "Fichier": f }));
            assert!(x.etat(&vide) == etat && x.regler(false).is_err() && lire(&f) == o);
        }
        let x = r(json!({ "Format": "Json", "Cle": "x", "Fichier": d.join("rien\\c.json").display().to_string() }));
        assert_eq!((x.etat(&vide), x.regler(false)), (Lu::Absent, Err("ouvre-le une première fois, puis réessaie".into())));
        // Créé au premier changement.
        let x = r(json!({ "Format": "Json", "Cle": "t/disable", "Oui": "false", "Non": "true", "Creer": true, "Fichier": d.join("neuf.json").display().to_string() }));
        assert_eq!(x.etat(&vide), Lu::Active);
        x.regler(false).unwrap();
        assert_eq!(lire(&d.join("neuf.json").display().to_string()), b"{\r\n\"t\": { \"disable\": true }\r\n}\r\n");
        // Steam : deux comptes, dans un dossier avec des crochets ; un fichier inattendu, et aucun n'est changé.
        let compte = |v: &str| format!("\"U\"\n{{\n\t\"system\"\n\t{{\n\t\t\"EnableGameOverlay\"\t\t\"{v}\"\n\t}}\n}}\n");
        let (f1, _) = (ecrire("Jeux [SSD]\\1\\l.vdf", compte("0").as_bytes()), ecrire("Jeux [SSD]\\2\\l.vdf", compte("1").as_bytes()));
        let x = r(json!({ "Format": "Vdf", "Cle": "system/EnableGameOverlay", "Oui": "1", "Non": "0", "Fichier": d.join("Jeux [SSD]\\*\\l.vdf").display().to_string() }));
        assert_eq!(x.etat(&vide), Lu::Partiel);
        x.regler(true).unwrap();
        assert_eq!((x.etat(&vide), lire(&f1)), (Lu::Active, compte("1").into_bytes()));
        ecrire("Jeux [SSD]\\3\\l.vdf", b"abc");
        assert!(x.regler(false).is_err() && lire(&f1) == compte("1").into_bytes());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn programmes_catalogue() {
        crate::langue::forcer(None);
        let v = json!({ "Programmes": [
            { "Id": "Faux", "Nom": "Faux", "Processus": ["faux"], "Exe": ["%SystemRoot%\\explorer.exe", "C:\\rien.exe"], "Acceleration": { "Aide": "a" } },
            { "Id": "Store", "Nom": "Store", "Processus": ["store"], "Presence": ["%SystemRoot%"], "Motifs": ["*\\WindowsApps\\Store_*"], "Acceleration": { "Format": "Json", "Cle": "x", "Fichier": "C:\\rien\\x" } },
            { "Id": "Parti", "Nom": "Parti", "Exe": ["C:\\rien.exe"], "Acceleration": { "Aide": "a" } }
        ], "Noms": [{ "Nom": "G HUB", "Chemin": "*\\LGHUB\\*" }], "Windows": { "dwm": "Affichage" } });
        let c = comprendre(&v);
        assert_eq!(c.du(Genre::Acceleration).iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["Store", "Faux"]);
        let (f, s) = (c.trouver("Faux").unwrap(), c.trouver("Store").unwrap());
        assert!(f.possede("FAUX", &pc::etendre("%SystemRoot%\\bin\\faux.exe")) && f.possede("faux", "") && !f.possede("faux", "D:\\faux.exe") && !f.possede("autre", ""));
        assert!(s.possede("store", "C:\\Program Files\\WindowsApps\\Store_1_x64__abc\\store.exe") && !s.possede("store", "C:\\store.exe"));
        assert_eq!((c.de_windows("DWM"), c.nom_connu("x", "C:\\a\\lghub\\x.exe")), (Some("Affichage".into()), Some("G HUB".into())));
        assert_eq!(c.etats(Genre::Acceleration, &Reglages::default()), HashMap::from([("Store".to_string(), Lu::Absent)]));
        assert_eq!(famille("C:\\Program Files\\WindowsApps\\SpotifyAB.SpotifyMusic_1.2_x64__zpd\\Spotify.exe").unwrap(), "SpotifyAB.SpotifyMusic_zpd");
        assert_eq!(profil_defaut("[Install1]\r\nDefault=Profiles/a\r\nLocked=1\r\n\r\n[Profile0]\r\nPath=Profiles/b\r\nDefault=1\r\n").unwrap(), "Profiles/a");
        assert_eq!(profil_defaut("[Profile1]\nPath=x\n\n[Profile0]\nName=d\nPath=Profiles/b\nDefault=1\n").unwrap(), "Profiles/b");
    }
    /// Les vrais programmes de ce PC, sans rien changer.
    #[test]
    fn programmes_lecture() {
        crate::langue::forcer(None);
        let d = Dossier(Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\donnees\\fr"));
        let c = catalogue(&d);
        let r = moteur::lire(&d, None);
        let ouverts = c.ouverts();
        for g in Genre::TOUS {
            let etats = c.etats(g, &r);
            for p in c.du(g) {
                println!("PRG|{}|{}|{}|{:?}|{}", g.cle(), p.id, p.nom, etats.get(&p.id), ouverts.contains(&p.id));
            }
        }
    }
}
