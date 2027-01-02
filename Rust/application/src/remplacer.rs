//! La mise à jour d'Opti Monor en Rust : la nouvelle version vient de la page GitHub du projet, est comparée à l'empreinte donnée par GitHub, puis prend la place de l'ancienne. Même logique que MajApp.ps1 et Remplacer.ps1.
//! Rangée dans le dossier d'Opti Monor, elle remplace tout le dossier. Lancée à côté d'une version normale, elle ne remplace qu'elle-même et les programmes en Rust rangés à côté (logos, lecteur, barre, explorateur, mélangeur) : le reste est à l'autre.
//! Profils, réglages et sauvegardes (dossier Donnees) ne bougent pas. Rien n'est effacé : les fichiers remplacés vont dans Donnees\version-precedente, et reviennent à leur place au moindre problème.
use crate::adaptation::sha256;
use crate::donnees::{effet, mot, vrai, Dossier, Value};
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
use crate::{dates, deballer, systeme};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PAGE: &str = "https://github.com/Monorxc/Opti-Monor/releases";
/// Son nom dans le paquet.
const PROGRAMME: &str = crate::donnees::PROGRAMME;
/// Ce qu'elle change aussi quand elle est à côté.
const A_COTE: [&str; 10] = ["Application\\Lanceur\\Batteries.exe", "Application\\Lanceur\\Musique.exe", "Application\\Lanceur\\Licences-musique.txt", "Application\\Lanceur\\Barre.exe", "Application\\Lanceur\\Dossiers.exe", "Application\\Lanceur\\Dossiers-relais.exe", "Application\\Lanceur\\Melangeur.exe", "Application\\Lanceur\\Taches.exe", "Application\\Lanceur\\Taches-relais.exe", "Application\\Lanceur\\Depart.exe"];
/// `Config.psd1` tel qu'il est livré. Différent sur ce PC : la personne l'a modifié, et sa liste est gardée. À changer avec lui, comme dans MajApp.ps1 ; un essai le vérifie.
pub const LISTE: &str = "9b7f5fed543e912a0b7f8284bb3cfebff717fd46b4c7f3ebccb603e4106e2b23";
const NOUVELLE_LISTE: &str = "Config (nouvelle liste).psd1";
const BILAN: &str = "maj.json";
/// Ce qui est en train d'être échangé : si le PC s'éteint au milieu, la prochaine ouverture remet l'ancienne version.
const EN_COURS: &str = "maj-en-cours.json";
/// Ce qui suit le nom d'un nouveau fichier retiré parce que l'échange est défait : ouvert, il ne s'efface pas.
pub const RETIRE: &str = ".retire";
/// Un antivirus retire un fichier dans la seconde qui suit sa copie.
const ANTIVIRUS: Duration = Duration::from_millis(1500);

pub fn empreinte(f: &Path) -> Option<String> {
    Some(sha256(&std::fs::read(f).ok()?).iter().map(|b| format!("{b:02x}")).collect())
}
fn est(f: &Path, e: &str) -> bool {
    empreinte(f).is_some_and(|x| x.eq_ignore_ascii_case(e))
}
/// La personne a changé la liste du mode Jeu.
pub fn liste_modifiee(d: &Dossier) -> bool {
    !est(&d.0.join("Config.psd1"), LISTE)
}

// ------------------------------------------------------- La dernière version ------

/// Ce que la dernière recherche a trouvé (`mises-a-jour.json`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Derniere {
    pub version: String,
    pub fichier: String,
    pub empreinte: String,
    pub notes: String,
    page: String,
}
impl Derniere {
    pub fn lire(d: &Dossier) -> Derniere {
        let v = &d.lire("mises-a-jour.json")[crate::maj::OPTI];
        Derniere { version: mot(&v["Version"]), fichier: mot(&v["Fichier"]), empreinte: mot(&v["Empreinte"]), notes: mot(&v["Notes"]), page: mot(&v["Page"]) }
    }
    /// Où la prendre à la main.
    pub fn site(&self) -> String {
        if self.page.starts_with(PAGE) { self.page.clone() } else { PAGE.into() }
    }
    /// Une seule fois par version : déjà reçu, il n'est pas repris.
    fn zip(&self, d: &Dossier) -> PathBuf {
        let version: String = self.version.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).collect();
        d.donnee("maj").join(format!("Opti-Monor-Rust-{version}.zip"))
    }
}
/// Ce qui empêche de se mettre à jour d'un clic.
pub fn obstacle(d: &Dossier, m: &Derniere) -> Option<String> {
    let exe = std::env::current_exe().unwrap_or_default();
    if dedans(&exe, d) && d.0.join(".git").exists() {
        return Some(t("Ce dossier contient le code d'Opti Monor : il se met à jour avec Git."));
    }
    if m.empreinte.len() != 64 || !m.empreinte.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Some(t("GitHub ne donne pas l'empreinte du fichier pour l'instant, impossible de le vérifier. Relance la recherche dans une heure."));
    }
    let nom = format!("essai-{}.tmp", std::process::id());
    let ecrit = |f: PathBuf| patient(2, 300, || std::fs::write(&f, "").and_then(|_| std::fs::remove_file(&f))).is_ok();
    (!ecrit(d.0.join(&nom)) || !ecrit(exe.with_file_name(&nom))).then(|| t("Windows protège le dossier d'Opti Monor : impossible de le remplacer d'ici."))
}
/// Une nouveauté : son nom, et ce qu'elle apporte.
pub type Nouveaute = (String, String);
/// Écrites sur GitHub : « ## Nouveautés », puis une ligne « - **Titre** : explication » par nouveauté. En anglais, « ## What's new », ou le français s'il n'y a que lui.
pub fn nouveautes(notes: &str) -> Vec<Nouveaute> {
    let v = if crate::langue::anglais() { partie(notes, "what's new") } else { vec![] };
    if v.is_empty() { partie(notes, "nouveau") } else { v }
}
fn partie(notes: &str, titre: &str) -> Vec<Nouveaute> {
    let (mut v, mut dedans) = (Vec::<Nouveaute>::new(), false);
    for l in notes.lines() {
        if l.starts_with('#') {
            dedans = l.trim_start_matches('#').trim().to_lowercase().starts_with(titre);
            continue;
        }
        let Some(x) = l.trim().strip_prefix(['-', '*']).filter(|x| dedans && x.starts_with(char::is_whitespace)) else { continue };
        let x = sans_liens(&x.trim().replace('`', ""));
        // Une précision sous une nouveauté va avec elle.
        if let Some(d) = v.last_mut().filter(|_| l.starts_with(char::is_whitespace)) {
            d.1 = format!("{} {}", d.1, x.replace("**", "")).trim().into();
            continue;
        }
        let coupe = x.strip_prefix("**").and_then(|r| r.split_once("**")).filter(|c| !c.0.trim().is_empty());
        v.push(match coupe {
            Some((nom, reste)) => (nom.trim_end_matches([' ', ':', '\u{a0}']).to_string(), crate::moteur::majuscule(&reste.replace("**", "").trim_start_matches([' ', ':', '\u{a0}']))),
            None => (x.replace("**", ""), String::new()),
        });
    }
    v
}
/// « [la page](https://...) » : « la page »
fn sans_liens(s: &str) -> String {
    let (mut r, mut reste) = (String::new(), s);
    while let Some((avant, x)) = reste.split_once('[') {
        r += avant;
        match x.split_once("](").and_then(|(nom, y)| Some((nom, y.split_once(')')?.1))).filter(|c| !c.0.is_empty() && !c.0.contains(']')) {
            Some((nom, apres)) => {
                r += nom;
                reste = apres;
            }
            None => {
                r.push('[');
                reste = x;
            }
        }
    }
    r + reste
}

// ---------------------------------------------------------- Recevoir ------

pub fn recue(d: &Dossier, m: &Derniere) -> bool {
    est(&m.zip(d), &m.empreinte)
}
/// Reçoit le paquet et le compare à l'empreinte publiée. `suivre` : la phrase à montrer. Un fichier refusé est supprimé, jamais ouvert.
pub fn recevoir(d: &Dossier, m: &Derniere, suivre: &mut dyn FnMut(String)) -> Rendu<()> {
    let rate = |e: String| tf("Téléchargement impossible : %1. Essaie « Télécharger sur le site ».", &[&e.trim_end_matches('.')]);
    // Seulement le dépôt du projet : cette adresse vient d'un fichier que n'importe quel programme peut écrire.
    if !m.fichier.starts_with("https://github.com/Monorxc/Opti-Monor/") {
        return Err(rate(t("la réponse du site est illisible")));
    }
    let f = m.zip(d);
    let partiel = f.with_extension("zip.partiel");
    let mut vu = std::time::Instant::now() - Duration::from_secs(1);
    pc::telecharger(&m.fichier, &partiel, &mut |recu, total| {
        if vu.elapsed() >= Duration::from_millis(300) {
            vu = std::time::Instant::now();
            let sur = if total > 0 { tf(" sur %1", &[&pc::taille(total)]) } else { String::new() };
            suivre(tf("Téléchargement : %1, %2%3...", &[&format!("Opti Monor {}", m.version), &pc::taille(recu), &sur]));
        }
        true
    }).map_err(rate)?;
    if !est(&partiel, &m.empreinte) {
        let _ = std::fs::remove_file(&partiel);
        return Err(rate(t("le fichier reçu n'est pas celui publié sur GitHub, il a été supprimé.")));
    }
    std::fs::rename(&partiel, &f).map_err(|e| rate(e.to_string()))
}

// --------------------------------------------------------- Remplacer ------

/// Un fichier encore tenu quelques secondes par l'antivirus ou par un programme qui se ferme : on réessaie.
pub fn patient<T>(essais: u32, pause: u64, mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 1..essais {
        if let Ok(v) = f() {
            return Ok(v);
        }
        std::thread::sleep(Duration::from_millis(pause));
    }
    f()
}
fn tous(dossier: &Path, v: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for f in std::fs::read_dir(dossier)? {
        let f = f?;
        if f.file_type()?.is_dir() { tous(&f.path(), v)? } else { v.push(f.path()) }
    }
    Ok(())
}
/// Le paquet, déballé et complet. Rend le dossier de la nouvelle version.
fn preparer(d: &Dossier, m: &Derniere, pause: Duration) -> Rendu<PathBuf> {
    let mut contenu = d.donnee("maj").join("contenu");
    if contenu.exists() && std::fs::remove_dir_all(&contenu).is_err() {
        contenu = d.donnee("maj").join(format!("contenu-{}", dates::format(dates::ici(), "HHmmss"))); // un essai précédent, encore tenu par un programme
    }
    let v = deballer::deballer(&m.zip(d), &contenu)?;
    // Un antivirus peut retirer un programme à peine déballé : mieux vaut s'arrêter là que d'installer une version à laquelle il manque un morceau.
    std::thread::sleep(pause);
    if let Some(f) = v.iter().find(|f| !contenu.join(f).is_file()) {
        return Err(tf("%1 a été retiré, sans doute par ton antivirus", &[&court(f)]));
    }
    let exe = v.iter().find(|f| f.file_name().is_some_and(|n| n == PROGRAMME)).ok_or_else(|| t("le fichier reçu est incomplet"))?;
    let source = contenu.join(exe).parent().map(Path::to_path_buf).unwrap_or(contenu);
    if !source.join("Application").is_dir() {
        return Err(t("le fichier reçu est incomplet"));
    }
    Ok(source)
}
fn court(f: &Path) -> String {
    f.file_name().unwrap_or_default().to_string_lossy().into()
}
/// Écrit à côté, jusqu'au disque : il ne reste plus qu'à lui donner son nom. Une copie coupée ne prend jamais la place d'un bon fichier.
pub fn a_cote_de(cible: &Path) -> PathBuf {
    let mut n = cible.as_os_str().to_owned();
    n.push(".neuf");
    n.into()
}
fn preparer_neuf(source: &Path, neuf: &Path) -> std::io::Result<()> {
    std::fs::copy(source, neuf)?;
    std::fs::OpenOptions::new().write(true).open(neuf)?.sync_all()
}
/// Copie par-dessus un fichier, d'un coup : l'ancien reste entier si la copie ne va pas au bout.
pub fn copier_sur(source: &Path, cible: &Path) -> std::io::Result<()> {
    let neuf = a_cote_de(cible);
    preparer_neuf(source, &neuf).and_then(|_| std::fs::rename(&neuf, cible)).inspect_err(|_| _ = std::fs::remove_file(&neuf))
}
#[derive(Clone)]
struct Echange {
    cible: PathBuf,
    /// Où l'ancien fichier est gardé ; rien s'il n'y en avait pas.
    ancien: Option<PathBuf>,
}
/// Ce qui a été échangé, pour pouvoir revenir en arrière.
#[derive(Default)]
struct Echanges {
    faits: Vec<Echange>,
    garde: PathBuf,
    /// Les nouveaux, tant qu'ils attendent à côté.
    neufs: Vec<PathBuf>,
    journal: PathBuf,
    /// Un fichier n'est pas revenu à sa place.
    incomplet: bool,
}
impl Echanges {
    /// Tout revient comme avant. Rend la raison, avec les fichiers qui n'ont pas pu revenir.
    fn annuler(&mut self, raison: &str) -> String {
        let mut dit = format!("{}.", raison.trim_end_matches('.'));
        let mut restent = vec![];
        for e in std::mem::take(&mut self.faits).into_iter().rev() {
            let r = patient(20, 250, || ecarter(&e, &self.garde)).and_then(|_| match &e.ancien {
                Some(a) => patient(20, 250, || std::fs::rename(a, &e.cible)),
                None => Ok(()),
            });
            if r.is_err() {
                dit += &tf(" Un fichier n'est pas revenu à sa place : %1 (il est dans Application\\Donnees\\%2).", &[&court(&e.cible), &court(&self.garde)]);
                restent.push(e);
            }
        }
        for f in std::mem::take(&mut self.neufs) {
            let _ = std::fs::remove_file(f);
        }
        self.incomplet = !restent.is_empty();
        if self.incomplet {
            // Tenu par un antivirus, souvent : la prochaine ouverture essaiera encore.
            let _ = self.noter(&restent, true);
        } else {
            self.finir();
        }
        dit
    }
    fn noter(&self, faits: &[Echange], retour: bool) -> std::io::Result<()> {
        let faits: Vec<Value> = faits.iter().map(|e| json!({ "Cible": e.cible, "Ancien": e.ancien })).collect();
        std::fs::write(&self.journal, json!({ "Garde": self.garde, "Retour": retour, "Faits": faits }).to_string())?;
        std::fs::OpenOptions::new().write(true).open(&self.journal)?.sync_all()
    }
    fn finir(&self) {
        let _ = std::fs::remove_file(&self.journal);
    }
}
/// Un programme ouvert ne s'efface pas, mais il se déplace.
fn ecarter(e: &Echange, garde: &Path) -> std::io::Result<()> {
    if !e.cible.exists() {
        return Ok(());
    }
    std::fs::remove_file(&e.cible).or_else(|_| {
        let ou = e.ancien.as_deref().and_then(Path::parent).unwrap_or(garde);
        std::fs::create_dir_all(ou)?;
        std::fs::rename(&e.cible, ou.join(format!("{}{RETIRE}", court(&e.cible))))
    })
}
/// Avant l'installateur : un échange coupé au milieu est d'abord défait.
pub fn reparer_ici(d: &Dossier) -> Rendu<()> {
    let nom = d.0.join(format!("essai-{}.tmp", std::process::id()));
    if d.0.join(".git").exists() {
        return Err(t("Ce dossier contient le code d'Opti Monor : il se met à jour avec Git."));
    }
    if patient(2, 300, || std::fs::write(&nom, "").and_then(|_| std::fs::remove_file(&nom))).is_err() {
        return Err(t("Windows protège le dossier d'Opti Monor : impossible de le remplacer d'ici."));
    }
    if reparer_pour(d, &d.0.join(PROGRAMME)) { Ok(()) } else { Err(t("Un fichier de la mise à jour d'avant n'est pas revenu à sa place. Redémarre le PC, puis réessaie.")) }
}
/// À l'ouverture : un échange coupé au milieu est défait. Faux : il reste quelque chose à remettre.
pub fn reparer(d: &Dossier) -> bool {
    std::env::current_exe().is_ok_and(|exe| reparer_pour(d, &exe))
}
fn reparer_pour(d: &Dossier, exe: &Path) -> bool {
    let journal = d.donnee(EN_COURS);
    if !journal.is_file() {
        return true;
    }
    let v: Value = std::fs::read(&journal).ok().and_then(|o| serde_json::from_slice(&o).ok()).unwrap_or(Value::Null);
    // N'importe quel programme peut écrire ce fichier : rien ne bouge en dehors de nos dossiers.
    let a_nous = |p: &Path| !p.components().any(|c| c == std::path::Component::ParentDir) && (p.starts_with(&d.0) || exe.parent().is_some_and(|x| p.starts_with(x)));
    let chemin = |v: &Value| v.as_str().map(PathBuf::from);
    let faits: Vec<Echange> = v["Faits"].as_array().into_iter().flatten().filter_map(|x| Some(Echange { cible: chemin(&x["Cible"])?, ancien: chemin(&x["Ancien"]) })).filter(|e| a_nous(&e.cible) && e.ancien.as_deref().is_none_or(a_nous)).collect();
    let neufs: Vec<PathBuf> = faits.iter().map(|e| a_cote_de(&e.cible)).filter(|f| f.is_file()).collect();
    let mut x = Echanges { garde: chemin(&v["Garde"]).filter(|p| a_nous(p)).unwrap_or_else(|| d.donnee("version-precedente")), journal, ..Default::default() };
    if neufs.is_empty() && !vrai(&v["Retour"]) {
        x.finir(); // tout avait été échangé
        return true;
    }
    // Celui qui attend encore à côté, sans ancien mis de côté, n'a pas été touché.
    x.faits = faits.into_iter().filter(|e| e.ancien.as_ref().map_or(!neufs.contains(&a_cote_de(&e.cible)), |a| a.is_file())).collect();
    x.neufs = neufs;
    let message = x.annuler(&t("La mise à jour s'est arrêtée au milieu"));
    let _ = ecrire_bilan(d, json!({ "Avant": crate::maj::version_ici(), "Ok": false, "Liste": false, "Message": message, "Incomplet": x.incomplet }));
    !x.incomplet
}
/// `exe` : ce programme-ci. Rend vrai si la liste modifiée de la personne a été gardée.
fn echanger(source: &Path, d: &Dossier, exe: &Path, v: &mut Echanges, pause: Duration) -> Rendu<bool> {
    let dit = |e: std::io::Error| e.to_string();
    let tout = dedans(exe, d);
    if !d.exe().is_file() || !exe.is_file() {
        return Err(t("Le dossier d'Opti Monor n'a pas été trouvé."));
    }
    if !reparer_pour(d, exe) {
        return Err(t("Un fichier de la mise à jour d'avant n'est pas revenu à sa place. Redémarre le PC, puis réessaie."));
    }
    v.journal = d.donnee(EN_COURS);
    // La sauvegarde de la fois d'avant. Un programme en tient un fichier : elle attendra, la nouvelle va à côté.
    for f in std::fs::read_dir(d.donnee("")).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.is_dir() && court(f).starts_with("version-precedente")) {
        let _ = patient(8, 250, || std::fs::remove_dir_all(&f));
    }
    v.garde = d.donnee("version-precedente");
    if v.garde.exists() {
        v.garde = d.donnee(&format!("version-precedente-{}", dates::format(dates::ici(), "yyyyMMdd-HHmmss")));
    }
    // D'abord tout comparer. L'échange est ensuite très court, les programmes en dernier : si le PC s'éteint au milieu, c'est encore l'ancienne version qui s'annonce, et elle propose à nouveau la mise à jour.
    let mut fichiers = vec![];
    tous(source, &mut fichiers).map_err(dit)?;
    fichiers.sort_by_key(|f| (court(f) == PROGRAMME, court(f) == crate::donnees::ANCIEN, f.clone()));
    let (mut a_faire, mut liste) = (vec![], false);
    for f in fichiers {
        let nom = f.strip_prefix(source).map_err(|e| e.to_string())?.to_path_buf();
        if nom.starts_with("Application\\Donnees") {
            continue;
        }
        // La passerelle ne sert qu'aux versions d'avant celle-ci.
        if nom == Path::new(crate::donnees::ANCIEN) && pareils(&f, &source.join(PROGRAMME)) {
            continue;
        }
        let nous = nom == Path::new(PROGRAMME);
        let cible = if nous { exe.to_path_buf() } else { d.0.join(&nom) };
        // Le programme normal ne prend pas la place de celui-ci s'il porte son nom.
        if !nous && (cible == exe || !tout && !A_COTE.iter().any(|x| nom == Path::new(x))) {
            continue;
        }
        let mut ancien = None;
        if cible.is_file() {
            let ici = patient(20, 250, || std::fs::read(&cible)).map_err(dit)?;
            if ici == std::fs::read(&f).map_err(dit)? {
                continue;
            }
            if nom == Path::new("Config.psd1") && liste_modifiee(d) {
                std::fs::copy(&f, d.0.join(NOUVELLE_LISTE)).map_err(dit)?;
                liste = true;
                continue;
            }
            // Un programme ouvert se déplace, mais seulement sur le même disque.
            ancien = Some(if nous && !tout { exe.with_file_name("version-precedente").join(PROGRAMME) } else { v.garde.join(&nom) });
        }
        a_faire.push((f, Echange { cible, ancien }));
    }
    let dossier = |f: &Path| std::fs::create_dir_all(f.parent().unwrap_or(f));
    // Tout est d'abord écrit à côté : disque plein ou PC éteint, l'ancienne version est encore entière.
    for (f, e) in &a_faire {
        let neuf = a_cote_de(&e.cible);
        v.neufs.push(neuf.clone());
        dossier(&neuf).and_then(|_| patient(20, 250, || preparer_neuf(f, &neuf))).map_err(dit)?;
    }
    v.noter(&a_faire.iter().map(|x| x.1.clone()).collect::<Vec<_>>(), false).map_err(dit)?;
    for (_, e) in a_faire {
        if let Some(a) = &e.ancien {
            dossier(a).and_then(|_| patient(20, 250, || std::fs::rename(&e.cible, a))).map_err(dit)?;
        }
        let cible = e.cible.clone();
        v.faits.push(e);
        patient(20, 250, || std::fs::rename(a_cote_de(&cible), &cible)).map_err(dit)?;
    }
    std::thread::sleep(pause);
    match v.faits.iter().find(|e| !e.cible.is_file()) {
        Some(e) => Err(tf("Un fichier a été retiré, sans doute par ton antivirus : %1.", &[&court(&e.cible)])),
        None => Ok(liste),
    }
}
/// Opti Monor croit être déjà ouvert : un double-clic pendant l'échange ouvrirait un mélange des deux versions.
struct Verrous(Vec<windows::Win32::Foundation::HANDLE>);
impl Verrous {
    fn prendre() -> Verrous {
        use windows::core::HSTRING;
        Verrous(["OptiMonor.Application", "OptiMonor.Automatique"].iter().filter_map(|n| unsafe { windows::Win32::System::Threading::CreateMutexW(None, false, &HSTRING::from(*n)).ok() }).collect())
    }
}
impl Drop for Verrous {
    fn drop(&mut self) {
        for h in &self.0 {
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(*h) };
        }
    }
}
/// Ce programme-ci est dans le dossier d'Opti Monor : tout le dossier est à lui.
fn dedans(exe: &Path, d: &Dossier) -> bool {
    let plat = |p: &Path| std::fs::canonicalize(p).unwrap_or(p.into());
    plat(exe).starts_with(plat(&d.0))
}
/// Installe le paquet reçu, puis dit dans `maj.json` comment ça s'est passé. `Err` : rien n'a commencé. Vrai : la nouvelle version s'ouvre, cette fenêtre doit se fermer. Faux : rien n'a changé, cette fenêtre reste et le dit.
pub fn installer(d: &Dossier, m: &Derniere) -> Rendu<bool> {
    if !recue(d, m) {
        return Err(t("le fichier reçu est incomplet"));
    }
    let source = preparer(d, m, Duration::from_millis(1000))?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    mettre_en_place(d, &source, &exe, &crate::maj::version_ici(), &m.version)
}
/// Le même échange, depuis l'installateur (poser.rs) : `zip` est le paquet qu'il porte, et Opti Monor est déjà fermé.
pub fn installer_ici(d: &Dossier, zip: &[u8], version: &str) -> Rendu<bool> {
    let m = Derniere { version: version.into(), ..Default::default() };
    let f = m.zip(d);
    std::fs::create_dir_all(f.parent().unwrap_or(&f)).and_then(|_| std::fs::write(&f, zip)).map_err(|e| e.to_string())?;
    let source = preparer(d, &m, Duration::from_millis(1000))?;
    let exe = d.0.join(PROGRAMME);
    let avant = version_de(&exe);
    // Retiré par un antivirus : il revient d'abord, le reste suit comme d'habitude.
    let manquait = !exe.is_file();
    if manquait {
        patient(20, 250, || copier_sur(&source.join(PROGRAMME), &exe)).map_err(|e| e.to_string())?;
    }
    let r = mettre_en_place(d, &source, &exe, &avant, version);
    if manquait && !matches!(r, Ok(true)) {
        let _ = std::fs::remove_file(&exe);
    }
    r
}
/// La version écrite dans un programme d'Opti Monor.
pub fn version_de(exe: &Path) -> String {
    systeme::version_fichier(exe).map(|v| format!("{}.{}.{}", v[0], v[1], v[2])).unwrap_or_default()
}
fn mettre_en_place(d: &Dossier, source: &Path, exe: &Path, avant: &str, version: &str) -> Rendu<bool> {
    // Jusqu'au bout : rien ne rallume l'ouverture de session pendant l'échange.
    let _seul = crate::ouverture::seul();
    let bilan = effet(&format!("Opti Monor {avant} remplacé par la version {version}"), || -> Rendu<Value> {
        // Windows ne doit pas ouvrir la session avec un programme qui change. Pas éteint : rien ne commence.
        crate::ouverture::avant_la_mise_a_jour(&mut crate::ouverture::Vrai::nouveau(d))?;
        // Les logos de la barre des tâches tournent depuis ce dossier.
        let logos = d.batteries_exe().display().to_string();
        let ouverts: Vec<_> = systeme::processus(&["Batteries"]).into_iter().filter(|p| p.chemin().is_some_and(|c| c.eq_ignore_ascii_case(&logos))).collect();
        // La barre rend d'abord celle de Windows ; le lecteur peut continuer, il sera neuf à sa prochaine ouverture.
        let barre = crate::compagnons::barre_avant(d);
        let _ = crate::compagnons::fermer(crate::compagnons::Lequel::Barre, d);
        // Le mélangeur reste ouvert des semaines : sans ça, l'ancien continuerait.
        let melangeur = crate::compagnons::fermer(crate::compagnons::Lequel::Melangeur, d).unwrap_or(false);
        // Pareil pour le gestionnaire des tâches. Sa copie de Program Files, celle du raccourci de Windows, ne bouge pas : elle marche toujours, et « Nos programmes » propose de la mettre à jour.
        let taches = crate::compagnons::fermer(crate::compagnons::Lequel::Taches, d).unwrap_or(false);
        let b = {
            let _verrous = Verrous::prendre();
            ouverts.iter().for_each(|p| drop(p.arreter()));
            faire(source, d, exe, avant, ANTIVIRUS, &|| ouvrir_la_nouvelle(exe, Duration::from_secs(20)))
        };
        if !ouverts.is_empty() {
            let _ = systeme::ouvrir(&logos, "");
        }
        crate::compagnons::barre_apres(d, barre);
        if melangeur {
            let _ = crate::compagnons::relancer(crate::compagnons::Lequel::Melangeur, d);
        }
        if taches {
            let _ = crate::compagnons::relancer(crate::compagnons::Lequel::Taches, d);
        }
        Ok(b)
    })?;
    if bilan.is_null() {
        return Ok(false); // à blanc
    }
    let ecrit = ecrire_bilan(d, bilan.clone());
    if vrai(&bilan["Ok"]) {
        return Ok(true); // la nouvelle est ouverte, même si ce compte rendu manque
    }
    ecrit.map(|_| false).map_err(|_| mot(&bilan["Message"]))
}
fn signe(numero: u32) -> windows::core::HSTRING {
    format!("Local\\OptiMonor.Vivante.{numero}").into()
}
/// Ouvre la nouvelle version et attend qu'elle fasse signe. Windows accepte de lancer un programme qui s'arrête aussitôt : sans ce signe, la personne resterait sans application.
pub fn ouvrir_la_nouvelle(exe: &Path, patience: Duration) -> std::result::Result<(), String> {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    let ici = std::process::id();
    let e = unsafe { CreateEventW(None, true, false, &signe(ici)) }.map_err(|e| e.message())?;
    let r = std::process::Command::new(exe).args(["rouvrir", &ici.to_string()]).spawn().map_err(|e| e.to_string()).and_then(|mut p| {
        let fin = std::time::Instant::now() + patience;
        loop {
            if unsafe { WaitForSingleObject(e, 100) } == WAIT_OBJECT_0 {
                return Ok(());
            }
            if let Ok(Some(s)) = p.try_wait() {
                return Err(tf("elle s'est arrêtée aussitôt (code %1)", &[&format!("{:08X}", s.code().unwrap_or(-1))]));
            }
            if std::time::Instant::now() > fin {
                return Ok(()); // lente, mais bien ouverte
            }
        }
    });
    let _ = unsafe { CloseHandle(e) };
    r
}
/// L'échange, puis l'ouverture de la nouvelle version : si elle ne s'ouvre pas, l'ancienne, encore ouverte, reprend sa place.
fn faire(source: &Path, d: &Dossier, exe: &Path, avant: &str, pause: Duration, ouvrir: &dyn Fn() -> std::result::Result<(), String>) -> Value {
    let mut v = Echanges::default();
    let (mut liste, mut message) = (false, String::new());
    match echanger(source, d, exe, &mut v, pause) {
        Err(e) => message = v.annuler(&e),
        Ok(l) => {
            liste = l;
            if let Err(e) = ouvrir() {
                message = v.annuler(&tf("La nouvelle version n'a pas pu s'ouvrir : %1", &[&e]));
            }
        }
    }
    if message.is_empty() {
        v.finir();
    }
    let mut b = json!({ "Avant": avant, "Ok": message.is_empty(), "Liste": liste, "Message": message });
    if v.incomplet {
        b["Incomplet"] = json!(true);
    }
    b
}

/// Les versions 0.8.3 à 0.8.25 refusent un paquet sans « Opti Monor.exe ». Celui de la mise à jour en a donc un : ce programme-ci, sous ce nom-là.
/// Ouvert, il laisse la place au vrai. Vrai : c'est fait, il n'y a plus rien à ouvrir.
pub fn passerelle(args: &[String]) -> bool {
    let Ok(moi) = std::env::current_exe() else { return false };
    let vrai = moi.with_file_name(PROGRAMME);
    moi.file_name().is_some_and(|n| n.eq_ignore_ascii_case(crate::donnees::ANCIEN)) && pareils(&moi, &vrai) && std::process::Command::new(vrai).args(args).spawn().is_ok()
}
/// Une fois la mise à jour finie, elle ne sert plus. Le vrai « Opti Monor.exe » de la 1.11.x n'est pas le même fichier : il reste.
fn retirer_passerelle(d: &Dossier) {
    if pareils(&d.ancien(), &d.0.join(PROGRAMME)) {
        let _ = patient(8, 250, || std::fs::remove_file(d.ancien()));
    }
}
fn pareils(a: &Path, b: &Path) -> bool {
    let taille = |f: &Path| std::fs::metadata(f).ok().filter(|m| m.is_file()).map(|m| m.len());
    taille(a).is_some_and(|n| Some(n) == taille(b)) && std::fs::read(a).ok().is_some_and(|x| std::fs::read(b).is_ok_and(|y| x == y))
}

/// C'est l'ancienne version qui échange les fichiers : elle ne connaît pas ceux qui sont arrivés après elle. La nouvelle finit, avec le paquet déballé qui est encore là. Un fichier déjà en place ne bouge pas.
fn completer(d: &Dossier) {
    let paquets: Vec<PathBuf> = std::fs::read_dir(d.donnee("maj")).into_iter().flatten().flatten().filter(|x| x.file_name().to_string_lossy().starts_with("contenu")).flat_map(|x| std::fs::read_dir(x.path()).into_iter().flatten().flatten()).map(|x| x.path()).filter(|p| p.join(PROGRAMME).is_file()).collect();
    for nom in A_COTE {
        let cible = d.0.join(nom);
        if let Some(f) = paquets.iter().map(|p| p.join(nom)).find(|f| f.is_file() && !cible.exists()) {
            let _ = std::fs::create_dir_all(cible.parent().unwrap_or(&d.0)).and_then(|_| std::fs::copy(&f, &cible));
        }
    }
}
/// Dans `maj.json`, à côté du compte rendu : « Ouvrir Windows sans l'Explorateur » était allumé, et il est à rallumer. Reste là tant que ce n'est pas fait.
const DEPART: &str = "Depart";
/// La marque notée en l'éteignant (voir `ouverture::Monde::marque`), écrite en texte : un nombre aussi grand perdrait ses derniers chiffres ailleurs.
pub fn depart_note(d: &Dossier) -> Option<u64> {
    // Sans le fichier, `lire` rendrait sa copie d'avant.
    if d.donnee(BILAN).is_file() { d.lire(BILAN)[DEPART].as_str()?.parse().ok() } else { None }
}
pub fn noter_depart(d: &Dossier, marque: Option<u64>) -> Rendu<()> {
    // Tenu par un autre programme : on ne sait pas ce qu'il contient.
    if crate::donnees::lire_garde(&d.donnee(BILAN)) == crate::donnees::Lu::Occupe {
        return Err(crate::donnees::occupe(&d.donnee(BILAN)));
    }
    if depart_note(d) == marque {
        return Ok(());
    }
    let mut v = if d.donnee(BILAN).is_file() { d.lire(BILAN) } else { json!({}) };
    if !v.is_object() {
        v = json!({});
    }
    v[DEPART] = json!(marque.map(|n| n.to_string()));
    if marque.is_none() && v.as_object().is_some_and(|o| o.len() == 1) {
        oublier_bilan(d)
    } else {
        d.ecrire(BILAN, &v).and_then(|_| sans_copie(d))
    }
    .map_err(|e| e.to_string())
}
/// Le compte rendu, sans perdre ce qui est à rallumer.
fn ecrire_bilan(d: &Dossier, mut v: Value) -> std::io::Result<()> {
    if let Some(n) = depart_note(d) {
        v[DEPART] = json!(n.to_string());
    }
    d.ecrire(BILAN, &v)
}
fn partir(f: PathBuf) -> std::io::Result<()> {
    patient(20, 100, || if f.exists() { std::fs::remove_file(&f) } else { Ok(()) })
}
fn sans_copie(d: &Dossier) -> std::io::Result<()> {
    partir(d.donnee("maj.json.bak"))
}
fn oublier_bilan(d: &Dossier) -> std::io::Result<()> {
    partir(d.donnee(BILAN)).and(sans_copie(d))
}
/// Comment la mise à jour s'est passée, dit une seule fois.
#[derive(Clone, Debug, PartialEq)]
pub struct Bilan {
    pub ok: bool,
    pub avant: String,
    pub liste: bool,
    pub message: String,
    /// Un fichier manque encore : l'application n'est pas comme avant.
    pub incomplet: bool,
}
pub fn bilan(d: &Dossier) -> Option<Bilan> {
    retirer_passerelle(d);
    let f = d.donnee(BILAN);
    if !f.is_file() {
        return None;
    }
    let v = d.lire(BILAN);
    let depart = v[DEPART].is_string();
    if depart && v["Ok"].is_null() {
        return None; // déjà dit, ou arrêtée avant de commencer : il ne reste que l'ouverture de session
    }
    if depart && d.ecrire(BILAN, &json!({ DEPART: v[DEPART] })).is_ok() {
        let _ = sans_copie(d);
    } else if !depart {
        let _ = oublier_bilan(d);
    }
    if !v.is_object() {
        return None;
    }
    if vrai(&v["Ok"]) {
        completer(d);
    }
    let _ = std::fs::remove_dir_all(d.donnee("maj"));
    Some(Bilan { ok: vrai(&v["Ok"]), avant: mot(&v["Avant"]), liste: vrai(&v["Liste"]), incomplet: vrai(&v["Incomplet"]), message: crate::langue::lire(&mot(&v["Message"])) })
}
/// `rouvrir <numéro>` : la fenêtre d'avant finit de se fermer.
pub fn attendre(args: &[String]) {
    use windows::Win32::System::Threading::*;
    let Some(n) = args.iter().position(|a| a == "rouvrir").and_then(|i| args.get(i + 1)?.parse().ok()) else { return };
    unsafe {
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &signe(n)) {
            let _ = SetEvent(e);
            let _ = windows::Win32::Foundation::CloseHandle(e);
        }
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, n) {
            WaitForSingleObject(h, 30_000);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn base(nom: &str) -> (PathBuf, Dossier) {
        let b = std::env::temp_dir().join(format!("OptiMonorEssai-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        let d = Dossier(b.join("App"));
        for (f, x) in [("Opti Monor.exe", "ancien"), (PROGRAMME, "ancien rust"), ("Config.psd1", "ma liste"), ("Application\\a.ps1", "un"), ("Application\\pareil.ps1", "pareil"), ("Application\\Donnees\\profils.json", "mes profils"), ("Application\\Donnees\\version-precedente\\vieux.txt", "x")] {
            ecrire(&d.0.join(f), x);
        }
        (b, d)
    }
    fn ecrire(f: &Path, x: &str) {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, x).unwrap();
    }
    fn lire(f: PathBuf) -> String {
        std::fs::read_to_string(f).unwrap_or("absent".into())
    }
    const PAQUET: [(&str, &[u8]); 8] = [("MODE JEU/Opti Monor.exe", b"neuf"), ("MODE JEU/OptiMonorRust.exe", b"neuf rust"), ("MODE JEU/Application/Lanceur/Batteries.exe", b"logos"), ("MODE JEU/Config.psd1", b"nouvelle liste"), ("MODE JEU/Application/a.ps1", b"deux"), ("MODE JEU/Application/pareil.ps1", b"pareil"), ("MODE JEU/Application/Sous/b.ps1", b"plus"), ("MODE JEU/Application/Donnees/profils.json", b"PIEGE")];
    fn recu(d: &Dossier, o: &[u8]) -> Derniere {
        let mut m = Derniere { version: "2.2".into(), fichier: format!("{}/x.zip", crate::signaler::PAGE), ..Default::default() };
        let f = m.zip(d);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, o).unwrap();
        m.empreinte = empreinte(&f).unwrap().to_uppercase();
        m
    }
    #[test]
    fn remplacement() {
        crate::langue::forcer(None);
        let (b, d) = base("maj");
        let m = recu(&d, &deballer::emballer(&PAQUET));
        assert!(recue(&d, &m) && obstacle(&d, &m).is_none());
        let source = preparer(&d, &m, Duration::ZERO).unwrap();
        let r = faire(&source, &d, &d.0.join(PROGRAMME), "2.1", Duration::ZERO, &|| Ok(()));
        assert_eq!(r, json!({ "Avant": "2.1", "Ok": true, "Liste": true, "Message": "" }));
        let app = |f: &str| lire(d.0.join(f));
        assert_eq!([app("Opti Monor.exe"), app(PROGRAMME), app("Application\\a.ps1"), app("Application\\Sous\\b.ps1"), app("Application\\Donnees\\profils.json")], ["neuf", "neuf rust", "deux", "plus", "mes profils"]);
        assert_eq!([app("Config.psd1"), app(NOUVELLE_LISTE)], ["ma liste", "nouvelle liste"]);
        let garde = |f: &str| lire(d.donnee("version-precedente").join(f));
        assert_eq!([garde("Opti Monor.exe"), garde(PROGRAMME), garde("Application\\a.ps1"), garde("Application\\pareil.ps1"), garde("vieux.txt")], ["ancien", "ancien rust", "un", "absent", "absent"]);
        // Dit une seule fois ; le paquet part avec.
        d.ecrire(BILAN, &r).unwrap();
        assert_eq!(bilan(&d), Some(Bilan { ok: true, avant: "2.1".into(), liste: true, message: String::new(), incomplet: false }));
        assert!(bilan(&d).is_none() && !d.donnee("maj").exists());
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Ce qui est à rallumer survit à la fermeture de l'application, au compte rendu et à une mise à jour coupée ; et rien d'autre ne l'invente.
    #[test]
    fn ouverture_a_rallumer() {
        crate::langue::forcer(None);
        let (b, d) = base("rallumer");
        let fichiers = || [BILAN, "maj.json.bak"].map(|f| d.donnee(f).exists());
        let note = |d| depart_note(d) == Some(u64::MAX);
        assert!(depart_note(&d).is_none());
        noter_depart(&d, None).unwrap();
        assert_eq!(fichiers(), [false, false], "rien à écrire");
        // Éteint avant : le compte rendu n'ajoute rien.
        let fait = json!({ "Avant": "2.1", "Ok": true, "Liste": false, "Message": "" });
        ecrire_bilan(&d, fait.clone()).unwrap();
        assert!(depart_note(&d).is_none() && bilan(&d).is_some() && depart_note(&d).is_none());
        // Allumé, puis l'application se ferme avant le compte rendu.
        noter_depart(&d, Some(u64::MAX)).unwrap();
        assert!(bilan(&d).is_none() && note(&d));
        // Le compte rendu est dit une fois, la note reste.
        ecrire_bilan(&d, fait).unwrap();
        assert!(note(&d) && bilan(&d).is_some_and(|b| b.ok) && bilan(&d).is_none() && note(&d));
        // Rallumé : plus rien, pas même une copie qui reviendrait.
        noter_depart(&d, None).unwrap();
        assert_eq!((depart_note(&d), fichiers()), (None, [false, false]));
        // Coupée au milieu : défaite à l'ouverture d'après, et toujours à rallumer.
        noter_depart(&d, Some(u64::MAX)).unwrap();
        ecrire(&d.donnee(EN_COURS), &json!({ "Retour": true, "Faits": [] }).to_string());
        assert!(reparer_pour(&d, &d.0.join(PROGRAMME)) && note(&d));
        assert!(bilan(&d).is_some_and(|b| !b.ok) && note(&d));
        // Un compte rendu pas encore lu n'est pas perdu quand la note part.
        ecrire_bilan(&d, json!({ "Avant": "2.1", "Ok": false, "Message": "x" })).unwrap();
        noter_depart(&d, None).unwrap();
        assert!(depart_note(&d).is_none() && bilan(&d).is_some_and(|b| b.message == "x") && depart_note(&d).is_none());
        // Tenu par un autre programme : pas pris pour « rien de noté ».
        noter_depart(&d, Some(7)).unwrap();
        use std::os::windows::fs::OpenOptionsExt;
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.donnee(BILAN)).unwrap();
        assert!(noter_depart(&d, None).is_err());
        drop(tenu);
        noter_depart(&d, None).unwrap();
        assert!(depart_note(&d).is_none());
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// `Depart.exe` arrive avec la barre, même quand c'est une version d'avant lui qui a échangé les fichiers.
    #[test]
    fn depart_est_livre() {
        assert!(A_COTE.contains(&"Application\\Lanceur\\Depart.exe") && A_COTE.contains(&"Application\\Lanceur\\Barre.exe"));
    }
    /// Lancée à côté d'une version normale : elle ne change qu'elle-même et ses petits programmes.
    /// Une version d'avant pose la passerelle à la place de l'ancien programme ; celle-ci la retire, et ne la pose jamais. Le vrai programme de la 1.11.x n'est pas touché.
    #[test]
    fn la_passerelle() {
        let (b, d) = base("passerelle");
        let (ancien, neuf) = (d.ancien(), d.0.join(PROGRAMME));
        bilan(&d);
        assert_eq!(lire(ancien.clone()), "ancien");
        std::fs::copy(&neuf, &ancien).unwrap();
        bilan(&d);
        assert!(!ancien.exists() && neuf.is_file());
        // Le même paquet, reçu par cette version-ci.
        let m = recu(&d, &deballer::emballer(&[("X/Opti Monor.exe", b"neuf rust"), ("X/OptiMonorRust.exe", b"neuf rust"), ("X/Application/a.ps1", b"deux")]));
        let source = preparer(&d, &m, Duration::ZERO).unwrap();
        assert!(faire(&source, &d, &neuf, "2.1", Duration::ZERO, &|| Ok(()))["Ok"] == json!(true));
        assert_eq!([lire(ancien), lire(neuf), lire(d.0.join("Application\\a.ps1"))], ["absent", "neuf rust", "deux"]);
        std::fs::remove_dir_all(&b).unwrap();
    }
    #[test]
    fn a_cote() {
        crate::langue::forcer(None);
        let (b, d) = base("cote");
        let exe = b.join("Rust").join("Mon Opti.exe");
        ecrire(&exe, "ancien rust");
        ecrire(&exe.with_file_name("version-precedente").join(PROGRAMME), "encore avant");
        assert!(!dedans(&exe, &d) && dedans(&d.0.join(PROGRAMME), &d));
        let source = preparer(&d, &recu(&d, &deballer::emballer(&PAQUET)), Duration::ZERO).unwrap();
        let app = |f: &str| lire(d.0.join(f));
        // Elle ne s'ouvre pas : tout revient.
        assert_eq!(faire(&source, &d, &exe, "2.1", Duration::ZERO, &|| Err("non".into()))["Ok"], json!(false));
        assert_eq!([lire(exe.clone()), app(A_COTE[0])], ["ancien rust", "absent"]);
        assert_eq!(faire(&source, &d, &exe, "2.1", Duration::ZERO, &|| Ok(())), json!({ "Avant": "2.1", "Ok": true, "Liste": false, "Message": "" }));
        assert_eq!([lire(exe.clone()), app(A_COTE[0]), lire(exe.with_file_name("version-precedente").join(PROGRAMME))], ["neuf rust", "logos", "ancien rust"]);
        assert_eq!([app("Opti Monor.exe"), app(PROGRAMME), app("Application\\a.ps1"), app("Config.psd1"), app(NOUVELLE_LISTE)], ["ancien", "ancien rust", "un", "ma liste", "absent"], "le reste est à l'autre version");
        // Mise à la place de la version normale, sous son nom : c'est bien la version en Rust qui prend la suite.
        assert!(faire(&source, &d, &d.ancien(), "2.1", Duration::ZERO, &|| Ok(()))["Ok"] == json!(true) && app("Opti Monor.exe") == "neuf rust");
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Une version d'avant le lecteur de musique ne le copie pas : la nouvelle le fait, une fois, sans toucher à ce qui est déjà là.
    #[test]
    fn finir_la_copie() {
        let (b, d) = base("finir");
        let paquet = d.donnee("maj").join("contenu-120000").join("Opti Monor Rust");
        for (f, x) in [(PROGRAMME, "neuf rust"), (A_COTE[0], "logos neufs"), (A_COTE[1], "lecteur"), ("Application\\autre.ps1", "autre")] {
            ecrire(&paquet.join(f), x);
        }
        ecrire(&d.0.join(A_COTE[0]), "logos");
        let app = |f: &str| lire(d.0.join(f));
        let garde = |ok: bool| ecrire(&d.donnee(BILAN), &json!({ "Avant": "2.1", "Ok": ok, "Liste": false, "Message": "" }).to_string());
        completer(&Dossier(b.join("Vide")));
        garde(true);
        assert!(bilan(&d).unwrap().ok && !d.donnee("maj").exists());
        assert_eq!([app(A_COTE[0]), app(A_COTE[1]), app(A_COTE[3]), app("Application\\autre.ps1")], ["logos", "lecteur", "absent", "absent"]);
        // Ratée : rien n'est ajouté.
        std::fs::remove_file(d.0.join(A_COTE[1])).unwrap();
        ecrire(&paquet.join(PROGRAMME), "neuf rust");
        ecrire(&paquet.join(A_COTE[1]), "lecteur");
        garde(false);
        assert!(!bilan(&d).unwrap().ok && app(A_COTE[1]) == "absent");
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Un vrai remplacement : ce programme d'essai, copié sous le nom d'Opti Monor, change sa propre place pendant qu'il tourne, puis ouvre le nouveau. Lancé par essai-remplacement.sh.
    /// Un dossier qu'une vraie version d'avant vient de mettre à jour : celle-ci finit le travail. OPTI_ESSAI_ICI : ce dossier, toujours une copie.
    #[test]
    #[ignore = "demande un dossier mis à jour par une version d'avant"]
    fn apres_une_version_d_avant() {
        let d = Dossier(PathBuf::from(std::env::var("OPTI_ESSAI_ICI").unwrap()));
        let b = bilan(&d).unwrap();
        println!("{b:?}");
        assert!(b.ok && !b.incomplet && !d.donnee("maj").exists() && bilan(&d).is_none());
        for f in A_COTE {
            assert!(d.0.join(f).is_file(), "il manque {f}");
        }
    }
    #[test]
    #[ignore = "se remplace lui-même"]
    fn pour_de_vrai() {
        let d = Dossier(std::env::var_os("OPTI_ESSAI_DOSSIER").unwrap().into());
        let mut m = Derniere { version: "0.8.4".into(), ..Default::default() };
        m.empreinte = empreinte(&m.zip(&d)).unwrap();
        assert_eq!(obstacle(&d, &m), None);
        assert_eq!(installer(&d, &m), Ok(std::env::var_os("OPTI_ESSAI_RATE").is_none()));
        println!("{}", d.lire(BILAN));
    }
    /// Le chemin complet, avec la version publiée : chercher, recevoir, vérifier, remplacer. Seule l'ouverture de la nouvelle est laissée de côté. `OPTI_ESSAI_DOSSIER` : l'application ; `OPTI_ESSAI_EXE` : le programme à remplacer.
    #[test]
    #[ignore = "reçoit la version publiée"]
    fn depuis_github() {
        let d = Dossier(std::env::var_os("OPTI_ESSAI_DOSSIER").unwrap().into());
        let exe = PathBuf::from(std::env::var_os("OPTI_ESSAI_EXE").unwrap());
        d.ecrire("mises-a-jour.json", &json!({ crate::maj::OPTI: crate::sites::opti_monor().unwrap() })).unwrap();
        let m = Derniere::lire(&d);
        let mut n = 0;
        recevoir(&d, &m, &mut |_| n += 1).unwrap();
        assert!(recue(&d, &m), "l'empreinte donnée par GitHub");
        let source = preparer(&d, &m, Duration::ZERO).unwrap();
        println!("{} reçue, suivie {n} fois : {}", m.version, faire(&source, &d, &exe, "0.8.2", Duration::ZERO, &|| Ok(())));
    }
    #[test]
    fn retour_en_arriere() {
        crate::langue::forcer(None);
        let (b, d) = base("retour");
        let source = preparer(&d, &recu(&d, &deballer::emballer(&PAQUET)), Duration::ZERO).unwrap();
        let app = |f: &str| lire(d.0.join(f));
        let comme_avant = || assert_eq!([app("Opti Monor.exe"), app(PROGRAMME), app("Application\\a.ps1"), app("Application\\Sous\\b.ps1"), app("Config.psd1")], ["ancien", "ancien rust", "un", "absent", "ma liste"]);
        // La nouvelle version ne s'ouvre pas : l'ancienne reprend sa place. Sa fenêtre est encore là, elle n'est pas rouverte.
        let fois = std::cell::Cell::new(0);
        let r = faire(&source, &d, &d.0.join(PROGRAMME), "2.1", Duration::ZERO, &|| {
            fois.set(fois.get() + 1);
            Err("refusé.".into())
        });
        assert_eq!((&r["Ok"], mot(&r["Message"]), fois.get()), (&json!(false), "La nouvelle version n'a pas pu s'ouvrir : refusé.".into(), 1));
        comme_avant();
        // Un dossier a pris la place d'un fichier à écrire : arrêté au milieu.
        std::fs::create_dir_all(d.0.join("Application\\Sous\\b.ps1")).unwrap();
        let mut v = Echanges::default();
        assert!(echanger(&source, &d, &d.0.join(PROGRAMME), &mut v, Duration::ZERO).is_err());
        assert!(!v.faits.is_empty());
        std::fs::remove_dir_all(d.0.join("Application\\Sous\\b.ps1")).unwrap();
        v.annuler("x");
        comme_avant();
        // Sans la 1.11.x, retirée par un antivirus par exemple : rien ne l'empêche. Sans aucun des deux programmes : c'est dit.
        std::fs::remove_file(d.ancien()).unwrap();
        assert!(d.complet() && d.exe() == d.0.join(PROGRAMME));
        std::fs::rename(d.0.join(PROGRAMME), d.0.join("ailleurs.exe")).unwrap();
        assert_eq!(mot(&faire(&source, &d, &d.0.join(PROGRAMME), "2.1", Duration::ZERO, &|| Ok(()))["Message"]), "Le dossier d'Opti Monor n'a pas été trouvé.");
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Le PC s'éteint à chaque moment possible de l'échange : à l'ouverture d'après, tout est comme avant, ou tout est neuf.
    #[test]
    fn coupee_au_milieu() {
        crate::langue::forcer(None);
        let (b, d) = base("coupee");
        let exe = d.0.join(PROGRAMME);
        let source = preparer(&d, &recu(&d, &deballer::emballer(&PAQUET)), Duration::ZERO).unwrap();
        let app = |f: &str| lire(d.0.join(f));
        let noms = ["Opti Monor.exe", PROGRAMME, "Application\\a.ps1", "Application\\Sous\\b.ps1"];
        let restes = || { let mut v = vec![]; tous(&d.0, &mut v).unwrap(); v.iter().any(|f| court(f).ends_with(".neuf") || court(f) == EN_COURS) };
        let mut v = Echanges::default();
        echanger(&source, &d, &exe, &mut v, Duration::ZERO).unwrap();
        let faits = v.faits.clone();
        assert!(faits.len() > 4 && !restes() == !d.donnee(EN_COURS).is_file());
        // Tout échangé, mais coupé avant la fin du travail : la nouvelle reste.
        assert!(reparer_pour(&d, &exe) && !restes());
        assert_eq!(noms.map(app), ["neuf", "neuf rust", "deux", "plus"]);
        for n in 0..faits.len() * 2 {
            // Refait à la main : les n premiers gestes seulement.
            let _ = std::fs::remove_dir_all(&b);
            let (_, d) = base("coupee");
            let source = preparer(&d, &recu(&d, &deballer::emballer(&PAQUET)), Duration::ZERO).unwrap();
            let v = Echanges { garde: d.donnee("version-precedente"), journal: d.donnee(EN_COURS), ..Default::default() };
            std::fs::remove_dir_all(&v.garde).unwrap();
            for e in &faits {
                std::fs::create_dir_all(e.cible.parent().unwrap()).unwrap();
                let nom = if e.cible == exe { Path::new(PROGRAMME) } else { e.cible.strip_prefix(&d.0).unwrap() };
                preparer_neuf(&source.join(nom), &a_cote_de(&e.cible)).unwrap();
            }
            v.noter(&faits, false).unwrap();
            for geste in 0..n {
                let e = &faits[geste / 2];
                if geste % 2 == 1 {
                    std::fs::rename(a_cote_de(&e.cible), &e.cible).unwrap();
                } else if let Some(a) = &e.ancien {
                    std::fs::create_dir_all(a.parent().unwrap()).unwrap();
                    std::fs::rename(&e.cible, a).unwrap();
                }
            }
            assert!(reparer_pour(&d, &exe) && !restes(), "{n}");
            assert_eq!(noms.map(app), ["ancien", "ancien rust", "un", "absent"], "{n}");
            assert!(bilan(&d).is_some_and(|b| !b.ok && !b.incomplet && b.message == "La mise à jour s'est arrêtée au milieu."));
        }
        // Un fichier tenu ne revient pas : c'est dit, et refait à l'ouverture d'après.
        let source = preparer(&d, &recu(&d, &deballer::emballer(&PAQUET)), Duration::ZERO).unwrap();
        let mut v = Echanges::default();
        echanger(&source, &d, &exe, &mut v, Duration::ZERO).unwrap();
        use std::os::windows::fs::OpenOptionsExt;
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.0.join("Application\\a.ps1")).unwrap();
        assert!(v.annuler("x").contains("a.ps1") && v.incomplet && !reparer_pour(&d, &exe));
        assert!(bilan(&d).unwrap().incomplet);
        drop(tenu);
        assert!(reparer_pour(&d, &exe) && !restes());
        assert_eq!(noms.map(app), ["ancien", "ancien rust", "un", "absent"]);
        // Un journal écrit par un autre programme ne fait rien bouger ailleurs.
        let dehors = b.join("dehors.txt");
        ecrire(&dehors, "à moi");
        ecrire(&d.donnee(EN_COURS), &json!({ "Retour": true, "Faits": [{ "Cible": dehors, "Ancien": null }, { "Cible": d.0.join("..\\dehors.txt"), "Ancien": null }] }).to_string());
        assert!(reparer_pour(&d, &exe) && lire(dehors) == "à moi");
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Le programme qui dort de l'essai d'après, rien d'autre.
    #[test]
    #[ignore]
    fn dort() {
        if std::env::var_os("OPTI_ESSAI_DORT").is_some() {
            std::thread::sleep(Duration::from_secs(30));
        }
    }
    /// Coupée, puis défaite alors que la nouvelle barre est ouverte : elle a changé de place, et doit encore être reconnue pour être fermée et rouverte.
    #[test]
    fn la_barre_ouverte_pendant_le_retour() {
        let (b, d) = base("barre");
        let barre = d.0.join("Application\\Lanceur\\Barre.exe");
        let ancien = d.donnee("version-precedente").join("Application\\Lanceur\\Barre.exe");
        ecrire(&ancien, "ancienne barre");
        std::fs::create_dir_all(barre.parent().unwrap()).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), &barre).unwrap();
        let mut p = std::process::Command::new(&barre).args(["--exact", "remplacer::essais::dort", "--ignored"]).env("OPTI_ESSAI_DORT", "1").stdout(std::process::Stdio::null()).spawn().unwrap();
        // L'application, elle, n'avait pas encore sa nouvelle version.
        ecrire(&a_cote_de(&d.0.join(PROGRAMME)), "neuf rust");
        let gardee = d.donnee("version-precedente").join(PROGRAMME);
        let v = Echanges { garde: d.donnee("version-precedente"), journal: d.donnee(EN_COURS), ..Default::default() };
        v.noter(&[Echange { cible: barre.clone(), ancien: Some(ancien) }, Echange { cible: d.0.join(PROGRAMME), ancien: Some(gardee) }], false).unwrap();
        let fait = reparer_pour(&d, &d.0.join(PROGRAMME));
        let ou = systeme::Processus { numero: p.id(), nom: "Barre".into() }.chemin();
        let _ = p.kill();
        let _ = p.wait();
        assert!(fait && lire(barre) == "ancienne barre", "l'échange est défait");
        let ou = ou.unwrap();
        assert!(crate::compagnons::est_l_ancien(&ou, "Barre", &d), "{ou}");
        let _ = std::fs::remove_dir_all(&b);
    }
    #[test]
    fn celle_qui_s_arrete_aussitot() {
        crate::langue::forcer(None);
        assert!(ouvrir_la_nouvelle(Path::new(&pc::systeme32("where.exe")), Duration::from_secs(20)).unwrap_err().contains("aussitôt"));
        assert!(ouvrir_la_nouvelle(Path::new("C:\\rien\\absent.exe"), Duration::from_secs(20)).is_err());
    }
    #[test]
    fn paquets_refuses() {
        crate::langue::forcer(None);
        let (b, d) = base("refus");
        assert!(preparer(&d, &recu(&d, b"pas un zip"), Duration::ZERO).is_err());
        assert!(preparer(&d, &recu(&d, &deballer::emballer(&[("Opti Monor.exe", b"x")])), Duration::ZERO).is_err());
        // Un paquet sans la 1.11.x est entier.
        assert!(preparer(&d, &recu(&d, &deballer::emballer(&PAQUET[1..])), Duration::ZERO).is_ok());
        let mut m = recu(&d, &deballer::emballer(&PAQUET));
        m.empreinte = "0".repeat(64);
        assert!(!recue(&d, &m) && installer(&d, &m).is_err());
        m.empreinte = String::new();
        assert!(obstacle(&d, &m).unwrap().starts_with("GitHub ne donne pas l'empreinte"));
        // La version normale, pas la nôtre.
        assert!(preparer(&d, &recu(&d, &deballer::emballer(&[("Opti Monor.exe", b"x"), ("Application/a.ps1", b"x")])), Duration::ZERO).is_err());
        // Une adresse d'ailleurs n'est jamais demandée.
        m.fichier = "https://exemple.fr/x.zip".into();
        assert!(recevoir(&d, &m, &mut |_| {}).is_err());
        std::fs::remove_dir_all(&b).unwrap();
    }
    #[test]
    fn la_liste_livree() {
        let f = crate::journal::dossier_essai().0.join("Config.psd1");
        if f.is_file() {
            assert_eq!(empreinte(&f).unwrap(), LISTE, "Config.psd1 a changé : mettre LISTE à jour");
        }
    }
    #[test]
    fn notes() {
        crate::langue::forcer(None);
        let n = "Texte\n- hors partie\n## Nouveautés\n- **Un** : deux `x`, **y**\n  - Et **encore**.\n* **Trois :** voir [la page](https://a.b/c)\n- Simple **gras**\ntexte\n## What's new\n- **One**: two\n## Autre\n- rien";
        let v = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(nouveautes(n), [v("Un", "Deux x, y Et encore."), v("Trois", "Voir la page"), v("Simple gras", "")]);
        assert_eq!(partie(n, "what's new"), [v("One", "Two")]);
        assert_eq!(sans_liens("[a] b [c](d) [e"), "[a] b c [e");
    }
}
