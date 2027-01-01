//! Onglet Barre des tâches : les icônes à côté de l'horloge, ce que la barre montre, et sa taille. Même contenu que BarreTaches.ps1 et BarreElements.ps1.
//! Pour les tailles, c'est TrayCompact qui travaille : un programme à part, fourni dans Lanceur\TrayCompact. Il se met en place au premier réglage, dans les
//! programmes de l'utilisateur, car il doit continuer de tourner sans Opti Monor. L'Explorateur n'est ni prévenu ni relancé.
use super::*;
use crate::batteries::Choix as Logo;
use crate::donnees::effet;
use crate::pc::{self, a_blanc, Reg};
use crate::sans_recherche::{self, Vue as Cherche};
use crate::systeme;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const TEXTES: &[(&str, &str)] = &[
    ("Profil « %1 » : barre de %2 pixels, icônes de %3, écart de %4.", "Profile \"%1\": bar of %2 pixels, icons of %3, spacing of %4."),
    ("Barre des tâches, écran par écran", "Taskbar, screen by screen"),
    ("Barre des tâches sur %1", "Taskbar on %1"),
    ("Ton écran principal. Cachée, l'horloge et les icônes des programmes partent avec elle.", "Your main screen. Hidden, the clock and program icons go with it."),
    ("%1. Coupe cette ligne pour ne plus y voir la barre.", "%1. Turn this off to stop seeing the taskbar there."),
    ("Windows n'y met pas de barre. Pour en avoir une : « Sur tous les écrans », juste en dessous.", "Windows puts no taskbar there. To get one: \"On all screens\", just below."),
    ("Barre d'origine de Windows : barre de %1 pixels, icônes de %2, écart de %3.", "Original Windows bar: bar of %1 pixels, icons of %2, spacing of %3."),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];

const NOM: &str = "TrayCompact";
const DEMARRAGE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTORISE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
/// La première version qui se règle d'ici.
const REGLABLE: &str = "1.2.2";
/// Un curseur envoie une valeur par pixel : TrayCompact ne reçoit que la dernière.
const PAUSE: Duration = Duration::from_millis(180);

// ------------------------------------------------------- Ce que la barre montre ------

const AVANCE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
const RECHERCHE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Search";
/// Seule la valeur choisie est écrite, dans le registre de l'utilisateur. Windows la surveille.
struct Element {
    titre: &'static str,
    detail: &'static str,
    cle: &'static str,
    valeur: &'static str,
    /// La valeur de Windows quand rien n'est écrit.
    origine: i64,
    /// La première version de Windows qui connaît ce réglage.
    depuis: u32,
    /// Essayé sur une vraie barre : Windows n'en tient compte qu'à la prochaine ouverture de session. Les autres se voient tout de suite.
    session: bool,
    options: &'static [(&'static str, i64)],
}
const fn element(titre: &'static str, detail: &'static str, valeur: &'static str, origine: i64) -> Element {
    Element { titre, detail, cle: AVANCE, valeur, origine, depuis: 0, session: false, options: &[] }
}
const ELEMENTS: [Element; 12] = [
    Element { cle: RECHERCHE, options: &[("Masquée", 0), ("Icône seule", 1), ("Icône et texte", 3), ("Zone de recherche", 2)], ..element("Recherche", "Masquée, elle s'ouvre toujours avec la touche Windows : il suffit de taper.", "SearchboxTaskbarMode", 2) },
    element("Vue des tâches", "Le bouton des bureaux virtuels. Sans lui, Windows + Tab marche toujours.", "ShowTaskViewButton", 1),
    element("Widgets", "La météo et les actualités. Windows ne laisse aucun programme changer ce réglage.", WIDGETS, 1),
    Element { depuis: 22621, ..element("Heure et date", "", "ShowSystrayDateTimeValueName", 1) },
    Element { depuis: 22621, ..element("Secondes de l'heure", "Consomme un peu plus sur un portable.", "ShowSecondsInSystemClock", 0) },
    Element { depuis: 26100, ..element("Cloche des notifications", "Sans elle, les notifications s'ouvrent en cliquant sur l'heure, ou avec Windows + N.", CLOCHE, 1) },
    element("Afficher le Bureau dans le coin", "Un clic tout au bout de la barre cache les fenêtres.", "TaskbarSd", 1),
    Element { options: &[("Au centre", 1), ("À gauche", 0)], ..element("Place des icônes", "Avec le bouton Démarrer.", "TaskbarAl", 1) },
    Element { depuis: 22631, session: true, options: &[("Toujours", 0), ("Si la barre est pleine", 1), ("Jamais", 2)], ..element("Regrouper les fenêtres", "Jamais : chaque fenêtre a son bouton, avec son nom.", "TaskbarGlomLevel", 0) },
    Element { session: true, ..element("Sur tous les écrans", "Coupé, la barre reste seulement sur l'écran principal.", "MMTaskbarEnabled", 1) },
    element("Badges sur les icônes", "Le nombre de messages non lus, par exemple.", "TaskbarBadges", 1),
    element("Clignotement", "Une appli qui te demande quelque chose clignote en orange.", "TaskbarFlashing", 1),
];
const WIDGETS: &str = "TaskbarDa";
const CLOCHE: &str = "ShowNotificationIcon";

fn numero_windows() -> u32 {
    pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber").parse().unwrap_or(0)
}
/// Le centre de notifications coupé sur ce PC : la cloche n'existe plus, son interrupteur ne servirait à rien.
fn sans_notifications() -> bool {
    ["HKCU", "HKLM"].iter().any(|r| pc::lire_nombre(&format!("{r}:\\Software\\Policies\\Microsoft\\Windows\\Explorer"), "DisableNotificationCenter") == Some(1))
}

// ------------------------------------------------------------- Le réglage de la barre ------

/// En pixels, comme dans TrayCompact.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tailles {
    ecart: i64,
    barre: i64,
    icones: i64,
    egales: i64,
    meme: bool,
}
const ORIGINE: Tailles = Tailles { ecart: 32, barre: 48, icones: 16, egales: 20, meme: false };
impl Tailles {
    fn ici(&self) -> i64 {
        if self.meme { self.egales } else { self.icones }
    }
    fn est_origine(&self) -> bool {
        self.ecart == 32 && self.barre == 48 && self.icones == 16 && !self.meme
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Barre {
    t: Tailles,
    profils: Vec<(String, Tailles)>,
    /// 0 : aucun.
    profil: usize,
    /// Vide tant que TrayCompact n'est pas en place.
    version: String,
    ouvert: bool,
    demarrage: bool,
}
impl Default for Barre {
    fn default() -> Barre {
        Barre { t: ORIGINE, profils: vec![], profil: 0, version: String::new(), ouvert: false, demarrage: false }
    }
}
impl Barre {
    /// Ce qui est réglé se garde dans le profil choisi. TrayCompact fait pareil de son côté.
    fn garder(&mut self) {
        if let Some(p) = self.profil.checked_sub(1).and_then(|n| self.profils.get_mut(n)) {
            p.1 = self.t;
        }
    }
}
/// Le fichier de TrayCompact : le réglage en cours, puis ses profils.
fn comprendre(texte: &str) -> Barre {
    let mut parties: Vec<(String, Vec<(String, String)>)> = vec![];
    for l in texte.lines() {
        let l = l.trim_end();
        if let Some(nom) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            parties.push((nom.into(), vec![]));
        } else if let (Some((k, v)), Some(p)) = (l.split_once('=').filter(|x| !x.0.is_empty() && x.0.chars().all(|c| c.is_alphanumeric() || c == '_')), parties.last_mut()) {
            p.1.push((k.into(), v.trim().trim_matches('"').into()));
        }
    }
    let trouver = |nom: &str| parties.iter().rfind(|p| p.0 == nom).map(|p| &p.1);
    let texte = |p: &Vec<(String, String)>, k: &str| p.iter().rfind(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
    let nombre = |p: &Vec<(String, String)>, k: &str, sinon: i64| texte(p, k).trim().parse::<i64>().unwrap_or(sinon);
    // 24 : ce que TrayCompact prend sans rien de noté.
    let lire = |p: &Vec<(String, String)>| Tailles { ecart: nombre(p, "Ecart", 24), barre: nombre(p, "Barre", 48), icones: nombre(p, "Icones", 16), egales: nombre(p, "IconesEgales", 20), meme: nombre(p, "MemeTaille", 0) != 0 };
    let rien = vec![];
    let general = trouver(NOM).unwrap_or(&rien);
    let profils: Vec<_> = (1..=nombre(general, "Profils", 0)).map_while(|i| trouver(&format!("Profil {i}"))).map(|p| (texte(p, "Nom"), lire(p))).collect();
    Barre { t: lire(general), profil: nombre(general, "Profil", 0).clamp(0, profils.len() as i64) as usize, profils, ..Default::default() }
}

fn dossier_barre() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Programs").join(NOM)
}
fn fournisseur(d: &Dossier) -> PathBuf {
    d.0.join("Application\\Lanceur").join(NOM)
}
fn exe(dossier: &Path) -> PathBuf {
    dossier.join("TrayCompact.exe")
}
/// Vide si le programme manque.
fn version(f: &Path) -> String {
    systeme::fiche_fichier(f, "ProductVersion").and_then(|v| v.split([' ', '+', '-']).next().map(String::from)).unwrap_or_default()
}
fn plus_vieux(a: &str, que: &str) -> bool {
    !que.is_empty() && (a.is_empty() || pc::plus_recent(que, a) == Some(true))
}
/// Pendant un essai, TrayCompact n'est ni lancé ni changé : ce qu'il dirait.
static FAUX: Mutex<Option<Barre>> = Mutex::new(None);
fn semblant() -> std::sync::MutexGuard<'static, Option<Barre>> {
    FAUX.lock().unwrap_or_else(|e| e.into_inner())
}
fn lire_barre() -> Barre {
    if let Some(b) = semblant().clone().filter(|_| a_blanc()) {
        return b;
    }
    if a_blanc() && std::env::var_os("OPTI_ESSAI_SANS_BARRE").is_some() {
        return Barre::default();
    }
    let d = dossier_barre();
    if !exe(&d).is_file() {
        return Barre::default();
    }
    let coupe = matches!(pc::lire(AUTORISE, NOM), Some(Reg::Octets(o)) if o.first().is_some_and(|x| x % 2 == 1)); // coupé dans le Gestionnaire des tâches
    Barre {
        version: Some(version(&exe(&d))).filter(|v| !v.is_empty()).unwrap_or("0".into()),
        ouvert: !systeme::processus(&[NOM]).is_empty(),
        demarrage: !pc::lire_texte(DEMARRAGE, NOM).is_empty() && !coupe,
        ..comprendre(&std::fs::read(d.join("TrayCompact.ini")).map(|o| ini(&o)).unwrap_or_default())
    }
}
fn ini(o: &[u8]) -> String {
    match o {
        [0xff, 0xfe, reste @ ..] => String::from_utf16_lossy(&reste.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        o => String::from_utf8_lossy(o).trim_start_matches('\u{feff}').into(),
    }
}

// ------------------------------------------------------------------- TrayCompact ------

/// Un fichier venu d'Internet garde une marque, même copié : Windows demanderait « Voulez-vous vraiment exécuter ce logiciel ? » à chaque réglage et à chaque démarrage.
fn demarquer(f: &Path) {
    let mut marque = f.as_os_str().to_owned();
    marque.push(":Zone.Identifier");
    if std::fs::metadata(&marque).is_ok() {
        let _ = effet(&format!("marque d'Internet enlevée : {}", f.display()), || std::fs::remove_file(&marque));
    }
}
fn fichiers(dossier: &Path, garder: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    std::fs::read_dir(dossier).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.is_file() && f.file_name().is_some_and(|n| garder(&n.to_string_lossy()))).collect()
}
fn a_lui(nom: &str) -> bool {
    nom.to_lowercase().starts_with("traycompact")
}
/// À chaque ouverture : les programmes d'Opti Monor, et le TrayCompact qui part avec Windows, même s'il a été mis en place ailleurs par une ancienne version.
pub fn demarquer_programmes(d: &Dossier) {
    let programme = |n: &str| [".exe", ".dll"].iter().any(|x| n.to_lowercase().ends_with(x));
    let commande = pc::lire_texte(DEMARRAGE, NOM);
    let ailleurs = pc::chemin_seul(&commande);
    let mut v: Vec<PathBuf> = [d.0.join("Application\\Lanceur"), fournisseur(d)].iter().flat_map(|x| fichiers(x, programme)).collect();
    v.extend(fichiers(&dossier_barre(), a_lui));
    if let Some(x) = Path::new(&ailleurs).parent().filter(|_| ailleurs.to_lowercase().ends_with("\\traycompact.exe")) {
        v.extend(fichiers(x, a_lui));
    }
    v.extend([d.exe(), d.ancien()].into_iter().filter(|f| f.is_file()));
    v.iter().for_each(|f| demarquer(f));
}

fn lancer(dossier: &Path, args: &[String]) -> std::io::Result<std::process::Child> {
    use std::process::{Command, Stdio};
    Command::new(exe(dossier)).args(args).current_dir(dossier).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}
/// Donne un réglage à TrayCompact, directement : par l'Explorateur, Windows poserait sa question.
fn envoyer(args: &[String]) -> Rendu<()> {
    let d = dossier_barre();
    fichiers(&d, a_lui).iter().for_each(|f| demarquer(f));
    effet(&format!("TrayCompact {}", args.join(" ")), || lancer(&d, args).map(|_| ()))
}
fn regler_demarrage(actif: bool) -> Rendu<()> {
    if actif {
        pc::ecrire(DEMARRAGE, NOM, &Reg::Texte(format!("\"{}\" --background", exe(&dossier_barre()).display())))?;
    } else {
        pc::enlever(DEMARRAGE, NOM)?;
    }
    pc::enlever(AUTORISE, NOM)
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Travail {
    Installer,
    MettreAJour,
    Enlever,
}
fn attendre(mut condition: impl FnMut() -> bool) -> bool {
    (0..30).any(|_| {
        let oui = condition();
        if !oui {
            std::thread::sleep(Duration::from_millis(100));
        }
        oui
    })
}
/// Installe, met à jour ou enlève. À lancer à part.
fn travailler(quoi: Travail, source: &Path) -> Rendu<()> {
    let dossier = dossier_barre();
    if a_blanc() {
        let _ = effet(&format!("TrayCompact : {quoi:?}"), || Ok::<(), String>(()));
        std::thread::sleep(Duration::from_millis(700));
        let avant = lire_barre();
        *semblant() = Some(if quoi == Travail::Enlever { Barre::default() } else { Barre { version: version(&exe(source)), ouvert: true, demarrage: true, ..avant } });
        return Ok(());
    }
    let dit = |e: std::io::Error| e.to_string();
    let programme = exe(&dossier);
    let raccourci = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Start Menu\\Programs\\TrayCompact.lnk");
    fichiers(&dossier, a_lui).iter().for_each(|f| demarquer(f));
    if programme.is_file() {
        // --leave : il s'arrête sans rien changer à la barre. --quit : il remet d'abord celle de Windows.
        let ici = programme.display().to_string();
        let ouvert = || systeme::processus(&[NOM]).iter().any(|p| p.chemin().is_some_and(|c| c.eq_ignore_ascii_case(&ici)));
        let fin = Instant::now() + Duration::from_secs(8);
        let ferme = match lancer(&dossier, &[if quoi == Travail::Enlever { "--quit" } else { "--leave" }.into()]) {
            Ok(mut p) => loop {
                match p.try_wait() {
                    Ok(Some(s)) => break s.success(),
                    Ok(None) if Instant::now() < fin => std::thread::sleep(Duration::from_millis(30)),
                    _ => break false,
                }
            },
            // Abîmé, ou bloqué par un antivirus : s'il n'est pas ouvert, il se remplace ou s'enlève quand même.
            Err(_) => !ouvert(),
        };
        if !ferme {
            return Err(t("TrayCompact ne s'est pas fermé. Ferme sa fenêtre puis réessaie."));
        }
        attendre(|| !ouvert());
    }
    let module = |n: &str| a_lui(n) && n.to_lowercase().starts_with("traycompact-") && n.to_lowercase().ends_with(".dll");
    // Un module encore tenu par l'Explorateur ne s'efface pas : il partira la fois suivante, après un redémarrage de Windows.
    for f in fichiers(&dossier, module) {
        let _ = std::fs::remove_file(f);
    }
    if quoi == Travail::Enlever {
        for f in [&programme, &raccourci].into_iter().filter(|f| f.is_file()) {
            std::fs::remove_file(f).map_err(dit)?;
        }
        return Ok(());
    }
    std::fs::create_dir_all(&dossier).map_err(dit)?;
    crate::remplacer::copier_sur(&exe(source), &programme).map_err(dit)?;
    for f in fichiers(source, module) {
        let vers = dossier.join(f.file_name().unwrap_or_default());
        if !vers.exists() {
            crate::remplacer::copier_sur(&f, &vers).map_err(dit)?;
        }
    }
    fichiers(&dossier, a_lui).iter().for_each(|f| demarquer(f)); // la copie garde la marque
    systeme::raccourci(&raccourci, &programme, &dossier, "Taille de la barre des tâches et de ses icônes")?;
    // La première fois, la barre garde l'allure de Windows : rien ne change tant que rien n'est réglé.
    let args: &[&str] = if quoi == Travail::Installer { &["--profil", "0"] } else { &["--background"] };
    lancer(&dossier, &args.iter().map(|a| a.to_string()).collect::<Vec<_>>()).map_err(dit)?;
    attendre(|| dossier.join("TrayCompact.ini").is_file());
    std::thread::sleep(Duration::from_millis(600)); // il note son réglage une demi-seconde après l'avoir changé
    Ok(())
}

/// Pour « Retirer Opti Monor » : ce que fait « Enlever », à lancer à part.
pub fn enlever(d: &Dossier) -> Rendu<()> {
    let r = travailler(Travail::Enlever, &fournisseur(d));
    r.and(regler_demarrage(false))
}
pub fn en_place() -> bool {
    // Effacé par un antivirus, Windows le lance peut-être encore.
    !lire_barre().version.is_empty() || !a_blanc() && Path::new(&pc::chemin_seul(&pc::lire_texte(DEMARRAGE, NOM))) == exe(&dossier_barre())
}
// -------------------------------------------------------------------- Onglet ------

pub struct Ici {
    windows: u32,
    sans_cloche: bool,
    /// Ce que chaque élément vaut dans Windows.
    elements: Vec<i64>,
    /// La recherche de Windows et la nôtre, une fois lues.
    cherche: Option<Cherche>,
    b: Barre,
    /// La version fournie avec Opti Monor, vide si elle manque.
    fournie: String,
    travail: Option<Travail>,
    /// Le réglage qui attend que TrayCompact soit en place, et ce qui sera dit.
    suite: Option<(Vec<String>, String)>,
    /// Un curseur bouge encore : seule la dernière valeur compte.
    tour: u32,
}
impl Default for Ici {
    fn default() -> Ici {
        Ici { windows: Default::default(), sans_cloche: Default::default(), elements: Default::default(), cherche: Default::default(), b: Default::default(), fournie: Default::default(), travail: Default::default(), suite: Default::default(), tour: Default::default() }
    }
}
fn a_faire(quoi: &str, v: Value) -> Action {
    Action::faire(Page::BarreTaches, quoi, v)
}
impl Ici {
    fn relire(&mut self, c: &Ctx) {
        if self.windows == 0 {
            self.windows = numero_windows();
            self.fournie = c.dossier().map(|d| version(&exe(&fournisseur(&d)))).unwrap_or_default();
        }
        self.sans_cloche = sans_notifications();
        self.elements = ELEMENTS.iter().map(|e| pc::lire_nombre(e.cle, e.valeur).unwrap_or(e.origine)).collect();
        if self.travail.is_none() {
            self.b = lire_barre();
        }
    }
    fn onze(&self) -> bool {
        self.windows >= 22000
    }
    /// Windows ne sait cacher que toutes les barres des autres écrans à la fois : ici, c'est le programme des logos qui s'en charge.
    fn ecrans(&self, e: &Etat) -> Vec<Ligne> {
        e.ecrans.iter().map(|x| {
            if !e.partout && !x.principal {
                return Ligne::nouvelle(x.titre.clone(), t("Windows n'y met pas de barre. Pour en avoir une : « Sur tous les écrans », juste en dessous."));
            }
            let vue = !e.logos.sans_barre(&x.id);
            let detail = if x.principal { t("Ton écran principal. Cachée, l'horloge et les icônes des programmes partent avec elle.") } else { tf("%1. Coupe cette ligne pour ne plus y voir la barre.", &[&x.nom]) };
            Ligne::nouvelle(x.titre.clone(), detail).droite(Droite::Bascule(Some(vue), tf("Barre des tâches sur %1", &[&x.titre]), Action::Logos(Logo::Barre(x.id.clone(), x.titre.clone(), !vue))))
        }).collect()
    }
    fn elements(&self) -> Vec<Ligne> {
        if !self.onze() {
            return vec![Ligne::nouvelle(t("Éléments de la barre"), t("Seulement sur Windows 11."))];
        }
        let v = ELEMENTS.iter().zip(&self.elements).enumerate().filter(|(_, (e, _))| e.depuis <= self.windows && !(e.valeur == CLOCHE && self.sans_cloche));
        v.map(|(n, (e, lu))| {
            let titre = t(e.titre);
            if e.cle == RECHERCHE && self.cherche.as_ref().is_some_and(|c| c.coupee) {
                return Ligne::nouvelle(titre, t("Cachée : celle d'Opti Monor la remplace."));
            }
            let mut detail = if e.detail.is_empty() { String::new() } else { t(e.detail) };
            if e.session {
                detail += &t(" Se voit à la prochaine ouverture de session.");
            }
            let l = Ligne::nouvelle(titre.clone(), detail);
            if e.valeur == WIDGETS {
                return l.bouton(B::simple(tf("%1 dans Windows", &[&t(if *lu != 0 { "Masquer" } else { "Afficher" })]), a_faire("windows", Value::Null)));
            }
            if e.options.is_empty() {
                return l.droite(Droite::Bascule(Some(*lu != 0), titre, a_faire("element", json!([n, i64::from(*lu == 0)]))));
            }
            let choix = e.options.iter().map(|(s, x)| Choix::nouveau(t(s), x == lu, a_faire("element", json!([n, x])))).collect();
            l.droite(Droite::Menu(titre, choix, 210.0, true))
        }).collect()
    }
    /// Vide tant que Windows n'a pas été lu, ou quand il ne sait pas couper sa recherche.
    fn recherche(&self, e: &Etat) -> Vec<Ligne> {
        let Some(c) = self.cherche.as_ref().filter(|c| e.sait_recherche && (c.possible || c.coupee || e.logos.oui("Recherche"))) else { return vec![] };
        let oui = e.logos.oui("Recherche");
        let mut detail = match (oui, c.memoire / 1_048_576) {
            (false, 0) => t("Tape dans le menu Démarrer : c'est la recherche d'Opti Monor qui s'ouvre. Fermée, elle ne prend aucune mémoire."),
            (false, _) => tf("Tape dans le menu Démarrer : c'est la recherche d'Opti Monor qui s'ouvre. Fermée, elle ne prend aucune mémoire. Celle de Windows en garde %1 en ce moment.", &[&pc::taille(c.memoire)]),
            _ if c.touche.is_empty() => t("Tape dans le menu Démarrer. Coupe cette ligne pour retrouver celle de Windows."),
            _ => tf("Tape dans le menu Démarrer, ou fais %1. Coupe cette ligne pour retrouver celle de Windows.", &[&c.touche]),
        };
        if oui && (c.redemarrer || !c.coupee) {
            detail = t(if c.coupee { "Redémarre le PC pour finir : d'ici là, Windows peut encore ouvrir la sienne." } else { "Windows a remis sa recherche. Coupe cette ligne, puis remets-la." });
        }
        let place = if c.deplacee {
            Ligne::nouvelle(t("Place de la fenêtre"), t("Là où tu l'as laissée. Tu peux encore la faire glisser ailleurs avec la souris.")).bouton(B::simple(t("Remettre à sa place"), a_faire("recherche replacer", Value::Null)))
        } else {
            Ligne::nouvelle(t("Place de la fenêtre"), t("À la place du menu Démarrer. Pour la mettre ailleurs, fais-la glisser avec la souris : elle s'y rouvrira."))
        };
        let sites = crate::chercheur::index::MOTEURS.iter().enumerate().map(|(n, m)| Choix::nouveau(m.0.into(), n == c.moteur, a_faire("recherche moteur", json!(n)))).collect();
        vec![
            Ligne::nouvelle(t("Remplacer la recherche de Windows"), detail).bascule(oui, a_faire(if oui { "recherche reprendre" } else { "recherche demander" }, Value::Null)),
            Ligne::nouvelle(t("La recherche d'Opti Monor"), t("Pour voir à quoi elle ressemble. Échap la ferme.")).bouton(B::simple(t("Essayer"), a_faire("recherche essayer", Value::Null))),
            place,
            Ligne::nouvelle(t("Chercher sur le Web avec"), t("Rien ne part sur Internet tant que tu ne choisis pas la ligne « sur le Web ».")).droite(Droite::Menu(t("Chercher sur le Web avec"), sites, 210.0, true)),
        ]
    }
    fn relire_recherche(c: &mut Ctx) {
        if let Some(d) = c.dossier() {
            c.faire("recherche lue", move || sans_recherche::lire(&d));
        }
    }
    fn tailles(&self) -> Vec<Ligne> {
        let titre = t("Taille de la barre et des icônes");
        if !self.onze() {
            return vec![Ligne::nouvelle(titre, t("Seulement sur Windows 11."))];
        }
        let b = &self.b;
        if plus_vieux(&b.version, REGLABLE) && (self.fournie.is_empty() || plus_vieux(&self.fournie, REGLABLE)) {
            return vec![Ligne::nouvelle(titre, t("Il manque le dossier Application\\Lanceur\\TrayCompact. Un antivirus l'a peut-être retiré."))];
        }
        let absente = b.version.is_empty();
        let mut v = vec![];
        if absente {
            v.push(Ligne::nouvelle(t("Bouge un curseur, la barre suit"), t("La première fois, ça prend une seconde ou deux. Tant que tu n'as rien réglé, la barre reste celle de Windows.")).bouton(B::simple(t("Comment ça marche"), a_faire("voir comment", Value::Null))));
        } else {
            let origine = b.profil == 0 && b.t.est_origine();
            let mut choix = vec![Choix::nouveau(t("Windows d'origine"), origine, a_faire("profil", json!(0)))];
            choix.extend(b.profils.iter().enumerate().map(|(n, p)| Choix::nouveau(p.0.clone(), b.profil == n + 1, a_faire("profil", json!(n + 1)))));
            if b.profil == 0 && !origine {
                choix.push(Choix::nouveau(t("Sans profil"), true, a_faire("voir rien", Value::Null)));
            }
            v.push(Ligne::nouvelle(t("Profil de la barre"), t("Ce que tu règles ci-dessous se garde dans le profil choisi.")).droite(Droite::Menu(t("Profil de la barre"), choix, 210.0, self.travail.is_none())));
        }
        let curseur = |titre: &str, detail: &str, nom: &str, cle: &str, valeur: i64, (mini, maxi): (i64, i64)| {
            let g = Glissiere { page: Page::BarreTaches, cle: cle.into(), valeur, mini, maxi, pas: 1 };
            Ligne::nouvelle(t(titre), t(detail)).droite(Droite::Curseur(t(nom), g, format!("{valeur} px")))
        };
        v.push(curseur("Taille de la barre", "48 pixels dans Windows.", "Taille de la barre", "barre", b.t.barre, (32, 64)));
        // Au moins 12 de moins que la barre : TrayCompact s'en occupe.
        v.push(curseur("Taille des icônes à côté de l'horloge", "16 pixels dans Windows. Elles gardent toujours un peu de place dans la barre.", "Taille des icônes", "icones", b.t.ici(), (14, 32)));
        v.push(curseur("Écart entre ces icônes", "La place donnée à chacune : 32 pixels dans Windows, 24 à sa sortie.", "Écart entre les icônes", "ecart", b.t.ecart, (18, 32)));
        v.push(Ligne::nouvelle(t("Tout à la même taille"), t("Les icônes de tes programmes prennent la taille de celles de l'horloge.")).bascule(b.t.meme, a_faire("meme", json!(!b.t.meme))));
        if !absente {
            v.push(Ligne::nouvelle(t("Garder ces tailles au démarrage de Windows"), t("Sinon, la barre reprend sa taille d'origine au prochain démarrage.")).bascule(b.demarrage, a_faire("demarrage", json!(!b.demarrage))));
            let detail = if b.ouvert {
                tf("C'est lui, fourni avec Opti Monor, qui tient la barre à cette taille, même quand Opti Monor est fermé. Ouvre-le pour créer ou renommer tes profils de barre. Version %1.", &[&b.version])
            } else {
                t("Il est fermé : la barre a sa taille d'origine. Change un réglage, ou ouvre-le, pour qu'il reprenne.")
            };
            v.push(Ligne::nouvelle(NOM, detail).bouton(B::simple(t("Ouvrir"), a_faire("ouvrir", Value::Null))).bouton(B::simple(t("Enlever"), a_faire("voir enlever", Value::Null))));
        }
        // Un curseur est peut-être encore sous la souris : seul l'enlèvement les arrête.
        let attend = self.travail == Some(Travail::Enlever);
        v.into_iter().map(|l| l.si(!attend)).collect()
    }
    /// Le réglage part après une courte pause, avec les dernières valeurs.
    fn bientot(&mut self, c: &mut Ctx) {
        self.tour += 1;
        let tour = self.tour;
        c.faire("pause", move || {
            std::thread::sleep(PAUSE);
            tour
        });
    }
    fn dire_tailles(&self) -> [String; 3] {
        [self.b.t.barre, self.b.t.ici(), self.b.t.ecart].map(|n| n.to_string())
    }
    fn donner(&mut self, c: &mut Ctx) {
        self.b.garder();
        let [barre, icones, ecart] = self.dire_tailles();
        let mut texte = tf("Barre de %1 pixels, icônes de %2, écart de %3.", &[&barre, &icones, &ecart]);
        if let Some(p) = self.b.profil.checked_sub(1).and_then(|n| self.b.profils.get(n)) {
            texte += &tf(" Gardé dans « %1 ».", &[&p.0]);
        }
        let meme = if self.b.t.meme { "1" } else { "0" };
        self.preparer(vec!["--regler".into(), ecart, barre, icones, meme.into()], texte, c);
    }
    /// Au premier réglage, TrayCompact est mis en place ; s'il est plus vieux que celui d'Opti Monor, il est remplacé. Le réglage part juste après.
    fn preparer(&mut self, args: Vec<String>, texte: String, c: &mut Ctx) {
        self.suite = Some((args, texte));
        if self.travail.is_some() {
            return;
        }
        if self.b.version.is_empty() {
            return self.commencer(Travail::Installer, c);
        }
        if plus_vieux(&self.b.version, &self.fournie) {
            return self.commencer(Travail::MettreAJour, c);
        }
        self.partir(c);
    }
    fn partir(&mut self, c: &mut Ctx) {
        let Some((args, texte)) = self.suite.take() else { return };
        match envoyer(&args) {
            Ok(()) => {
                self.b.ouvert = true;
                if a_blanc() {
                    *semblant() = Some(self.b.clone());
                }
                c.dire(texte);
            }
            Err(e) => c.dire(tf("La barre n'a pas pu être changée : %1", &[&e])),
        }
    }
    fn commencer(&mut self, quoi: Travail, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        self.travail = Some(quoi);
        c.dire(t(match quoi {
            Travail::Installer => "La barre se prépare, ça prend une seconde ou deux...",
            Travail::MettreAJour => "TrayCompact se met à jour, ça prend une seconde ou deux...",
            Travail::Enlever => "TrayCompact s'en va...",
        }));
        c.faire("travail", move || {
            travailler(quoi, &fournisseur(&d))?;
            if quoi != Travail::MettreAJour {
                let _ = regler_demarrage(quoi == Travail::Installer);
            }
            Ok::<(), String>(())
        });
    }
}

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.relire(c);
        Self::relire_recherche(c);
    }
    fn page(&self, e: &Etat) -> Contenu {
        let logos = &e.logos;
        let icones = vec![
            Ligne::nouvelle(t("Icône d'Opti Monor"), t("À côté de l'horloge. Un clic ouvre Opti Monor. Un clic droit : passer en mode Jeu ou Bureautique, changer les Hz et les DPI de la souris, rechercher les mises à jour, quitter."))
                .bascule(logos.raccourcis(), Action::Logos(Logo::Raccourcis(!logos.raccourcis()))),
            Ligne::nouvelle(
                t("Toujours visibles"),
                tf("Plus besoin de la flèche : toutes les icônes restent affichées, même celles des prochains programmes. Si tu en caches une ensuite, elle reste cachée.%1", &[&if self.onze() || self.windows == 0 { String::new() } else { t(" Sur Windows 10, ça se voit à la prochaine ouverture de session.") }]),
            )
            .droite(Droite::Bascule(Some(logos.oui("Icones")), t("Icônes toujours visibles"), Action::Logos(Logo::Icones(!logos.oui("Icones"))))),
            Ligne::nouvelle(t("Choisir une par une"), t("Dans les réglages de Windows, à « Autres icônes de la barre d'état système ».")).bouton(B::simple(t("Ouvrir ce réglage Windows"), a_faire("windows", Value::Null))),
            Ligne::nouvelle(t("Logos des batteries"), t("Leur taille, leur place et leurs écrans se règlent dans l'onglet Batteries.")).bouton(B::simple(t("Ouvrir Batteries"), Action::Aller(Page::Batteries))),
        ];
        let mut parties = vec![Partie::lignes(t("Icônes à côté de l'horloge"), icones)];
        if e.sait_couper && !e.ecrans.is_empty() {
            parties.push(Partie::lignes(t("Barre des tâches, écran par écran"), self.ecrans(e)));
        }
        if self.windows > 0 {
            parties.push(Partie::lignes(t("Éléments de la barre"), self.elements()));
            let recherche = self.recherche(e);
            if !recherche.is_empty() {
                parties.push(Partie::lignes(t("Recherche du menu Démarrer"), recherche));
            }
            parties.push(Partie::lignes(t("Tailles"), self.tailles()));
        }
        parties.push(Partie::lignes(t("Barre d'Opti Monor (essai)"), vec![Ligne::nouvelle(t("Une autre barre, à côté ou à la place"), t("Elle est avec nos autres programmes.")).mots("taskbar barre remplacer").bouton(B::simple(t("Ouvrir Nos programmes"), Action::Aller(Page::NosProgrammes)))]));
        Contenu { intro: t("Les icônes à côté de l'horloge, ce que la barre montre, et sa taille."), parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "windows" => c.ouvrir("Windows", "ms-settings:taskbar", "", ""),
            "element" => {
                let (Some(n), Some(x)) = (v[0].as_u64().map(|n| n as usize), v[1].as_i64()) else { return };
                let Some(e) = ELEMENTS.get(n) else { return };
                match pc::ecrire(e.cle, e.valeur, &Reg::Mot(x as u32)) {
                    Ok(()) => {
                        let fin = if e.session { t(" Ça se verra à ta prochaine ouverture de session.") } else { String::new() };
                        c.dire(tf("%1 : enregistré.%2", &[&t(e.titre), &fin]));
                    }
                    Err(x) => c.dire(tf("Windows a refusé ce réglage : %1", &[&x])),
                }
                self.relire(c);
                // Les logos des batteries changent de place avec la barre.
                (c.e.centree, c.e.partout) = (systeme::barre_centree(), systeme::barre_partout());
            }
            "barre" | "icones" | "ecart" => {
                let n = v["valeur"].as_i64().unwrap_or(0);
                let t = &mut self.b.t;
                let ici = match quoi {
                    "barre" => &mut t.barre,
                    "ecart" => &mut t.ecart,
                    _ if t.meme => &mut t.egales,
                    _ => &mut t.icones,
                };
                if *ici != n {
                    *ici = n;
                    self.bientot(c);
                }
            }
            "meme" => {
                self.b.t.meme = v == true;
                self.bientot(c);
            }
            "profil" => {
                let n = (v.as_u64().unwrap_or(0) as usize).min(self.b.profils.len());
                let choisi = n.checked_sub(1).and_then(|n| self.b.profils.get(n)).cloned();
                self.b.t = choisi.as_ref().map_or(ORIGINE, |p| p.1);
                self.b.profil = n;
                self.tour += 1; // un curseur qui attendait n'a plus rien à dire
                let [barre, icones, ecart] = self.dire_tailles();
                let texte = match &choisi {
                    Some(p) => tf("Profil « %1 » : barre de %2 pixels, icônes de %3, écart de %4.", &[&p.0, &barre, &icones, &ecart]),
                    None => tf("Barre d'origine de Windows : barre de %1 pixels, icônes de %2, écart de %3.", &[&barre, &icones, &ecart]),
                };
                self.preparer(vec!["--profil".into(), n.to_string()], texte, c);
            }
            "demarrage" => {
                let actif = v == true;
                match regler_demarrage(actif) {
                    Ok(()) => {
                        self.b.demarrage = actif;
                        c.dire(t(if actif { "La barre gardera ces tailles à chaque démarrage." } else { "La barre reprendra sa taille d'origine au prochain démarrage." }));
                    }
                    Err(e) => {
                        c.dire(tf("Ce choix n'a pas pu être enregistré : %1", &[&e]));
                        self.relire(c);
                    }
                }
            }
            "ouvrir" => {
                if envoyer(&[]).is_err() {
                    c.dire(t("TrayCompact n'a pas été ouvert."));
                }
            }
            "recherche demander" => c.fiche(sans_recherche::question()),
            "recherche remplacer" | "recherche reprendre" => {
                let Some(d) = c.dossier() else { return };
                let remplacer = quoi == "recherche remplacer";
                if remplacer {
                    c.fermer_fiche();
                }
                c.occuper(&t(if remplacer { "La recherche d'Opti Monor se met en place..." } else { "La recherche de Windows revient..." }));
                c.faire("recherche faite", move || if remplacer { sans_recherche::remplacer(&d) } else { sans_recherche::reprendre(&d) });
            }
            "recherche essayer" => {
                match (sans_recherche::essayer(), c.dossier()) {
                    (Ok(Some(mut p)), Some(d)) => c.faire("recherche lue", move || {
                        let _ = p.wait();
                        sans_recherche::lire(&d)
                    }),
                    (Err(e), _) => c.dire(e),
                    _ => {}
                }
            }
            "recherche replacer" => {
                let Some(d) = c.dossier() else { return };
                match crate::chercheur::place::garder(&d, None) {
                    Ok(()) => c.dire(t("Elle s'ouvrira de nouveau à la place du menu Démarrer.")),
                    Err(e) => c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e])),
                }
                Self::relire_recherche(c);
            }
            "recherche moteur" => {
                let (Some(d), Some(n)) = (c.dossier(), v.as_u64()) else { return };
                match sans_recherche::choisir_moteur(&d, n as usize) {
                    Ok(dit) => c.dire(dit),
                    Err(e) => c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e])),
                }
                if let Some(x) = &mut self.cherche {
                    x.moteur = n as usize;
                }
            }
            "voir enlever" => c.fiche(Fiche {
                titre: t("Enlever TrayCompact ?"),
                texte: t("La barre des tâches reprend tout de suite sa taille d'origine. Tes profils de barre restent, si tu la règles à nouveau un jour."),
                boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Enlever"), true, a_faire("enlever", Value::Null))],
                ..Default::default()
            }),
            "enlever" => {
                c.fermer_fiche();
                if self.travail.is_none() {
                    self.suite = None;
                    self.commencer(Travail::Enlever, c);
                }
            }
            "voir comment" => {
                let l = |a: &str, b: &str| Ligne::nouvelle(t(a), t(b));
                c.fiche(Fiche {
                    titre: t("Comment la barre change de taille"),
                    texte: t("TrayCompact, un petit programme fourni avec Opti Monor, s'en charge. Il se met en place au premier réglage, s'ouvre avec Windows et tourne même quand Opti Monor est fermé."),
                    blocs: vec![Bloc::Lignes(vec![
                        l("Il charge un module dans l'Explorateur Windows", "C'est lui qui dessine la barre. Aucun fichier de Windows n'est modifié."),
                        l("Une grande mise à jour de Windows peut lui faire perdre son effet", "La barre reprend alors sa taille d'origine, le temps d'une nouvelle version."),
                        l("En cas de problème, il se coupe tout seul", "Si l'Explorateur s'arrête deux fois de suite, il laisse la barre de Windows et te prévient."),
                        l("Un antivirus peut s'en méfier", "Il n'a pas de signature payante. Il ne touche à aucun jeu, mais on ne peut rien promettre pour chaque anti-triche."),
                    ])],
                    boutons: vec![(t("Fermer"), false, Action::FermerVolet)],
                    ..Default::default()
                });
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "pause" => {
                if prendre::<u32>(r) == Some(self.tour) {
                    self.donner(c);
                }
            }
            "recherche lue" => {
                if let Some(vue) = prendre::<Cherche>(r) {
                    self.cherche = Some(vue);
                }
            }
            "recherche faite" => {
                c.liberer();
                match prendre::<Rendu<String>>(r) {
                    Some(Ok(dit)) => c.dire(dit),
                    Some(Err(e)) => c.dire(sans_recherche::rate(&e)),
                    None => c.dire(t("Ce travail s'est arrêté avant la fin.")),
                }
                if let Some(d) = c.dossier() {
                    c.e.logos = crate::batteries::Logos::lire(&d);
                }
                Self::relire_recherche(c);
            }
            "travail" => {
                let fait = prendre::<Rendu<()>>(r).unwrap_or_else(|| Err(t("Ce travail s'est arrêté avant la fin.")));
                let quoi = self.travail.take();
                let voulu = std::mem::replace(&mut self.b, lire_barre());
                if fait.is_err() || quoi == Some(Travail::Enlever) {
                    self.suite = None;
                    c.dire(match fait {
                        Err(e) => tf("TrayCompact : %1", &[&e]),
                        Ok(()) => t("TrayCompact est enlevé. La barre a repris sa taille d'origine."),
                    });
                } else if self.suite.is_some() {
                    // Ce qui a été demandé entre-temps.
                    (self.b.t, self.b.profil) = (voulu.t, voulu.profil.min(self.b.profils.len()));
                    self.b.garder();
                    self.partir(c);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn reglage_de_traycompact() {
        let dire = |s: &str| {
            let b = comprendre(s);
            let d = |t: &Tailles| format!("{}/{}/{}", t.ecart, t.barre, t.icones);
            format!("{}/{}/{} profil {} [{}]", d(&b.t), b.t.egales, b.t.meme, b.profil, b.profils.iter().map(|p| format!("{} {}", p.0, d(&p.1))).collect::<Vec<_>>().join(", "))
        };
        let normal = "[TrayCompact]\r\nEcart=22\r\nBarre=40\r\nIcones=18\r\nIconesEgales=26\r\nMemeTaille=1\r\nProfils=2\r\nProfil=2\r\n[Profil 1]\r\nNom=\"A = B\"\r\nBarre=56\r\n[Profil 2]\r\nNom=\"Été\"\r\nEcart=20\r\n";
        assert_eq!(dire(normal), "22/40/18/26/true profil 2 [A = B 24/56/16, Été 20/48/16]");
        assert_eq!(dire(""), "24/48/16/20/false profil 0 []");
        assert_eq!(dire("Barre=9\n[TrayCompact]\nBarre=abc\nEcart=\nProfils=6\nProfil=-3\n[Profil 1]\nNom=\"x\""), "24/48/16/20/false profil 0 [x 24/48/16]");
        let u: Vec<u8> = [0xff, 0xfe].into_iter().chain(normal.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert!(ini(&u) == normal && ini(normal.as_bytes()) == normal);
    }
    #[test]
    fn versions_et_profils() {
        assert!(plus_vieux("1.2.1", "1.2.2") && !plus_vieux("1.2.2", "1.2.2") && !plus_vieux("1.2.10", "1.2.2") && plus_vieux("", "1.2.2") && !plus_vieux("1.0", ""));
        let mut b = Barre { profils: vec![("A".into(), ORIGINE), ("B".into(), ORIGINE)], profil: 2, ..Default::default() };
        b.t.barre = 36;
        b.garder();
        assert!(b.profils[0].1 == ORIGINE && b.profils[1].1.barre == 36);
        b.profil = 0;
        b.garder();
        assert_eq!(b.t.ici(), 16);
        b.t.meme = true;
        assert!(b.t.ici() == 20 && !b.t.est_origine() && ORIGINE.est_origine());
    }
    #[test]
    fn marque_d_internet() {
        let d = std::env::temp_dir().join(format!("opti-marque-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("TrayCompact.exe");
        std::fs::write(&f, "x").unwrap();
        let marque = format!("{}:Zone.Identifier", f.display());
        std::fs::write(&marque, "[ZoneTransfer]\r\nZoneId=3").unwrap();
        fichiers(&d, a_lui).iter().for_each(|f| demarquer(f));
        assert!(std::fs::metadata(&marque).is_err() && std::fs::read(&f).unwrap() == b"x");
        let l = d.join("Essai.lnk");
        systeme::raccourci(&l, &f, &d, "Un essai").unwrap();
        assert!(std::fs::metadata(&l).unwrap().len() > 100);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
