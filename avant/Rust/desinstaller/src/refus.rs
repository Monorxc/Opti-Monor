//! Tout ce qui ne se supprime jamais. Vérifié en cherchant, puis une deuxième fois juste avant de supprimer.
//! Un refus de trop laisse un dossier inutile ; un refus oublié efface ce qu'il ne faut pas. En cas de doute, on laisse.
use crate::dossiers::{sans_lien, DOSSIER, LIEN};
use crate::lieux::{minuscules, net, sous, Lieux};
use crate::msi;
use crate::noms::{simple, Noms};
use crate::programmes::{self, Nature, Programme, CLES};
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};

#[derive(Clone, Debug, PartialEq)]
pub enum Refus {
    /// Déjà parti.
    Absent,
    /// Pas un chemin complet d'un disque de ce PC.
    Chemin,
    /// Un disque, Program Files, AppData, le profil, Documents... ou ce qui les contient.
    Racine,
    /// Dans Windows, ou un morceau de Windows.
    Windows,
    /// Son éditeur a demandé à Windows d'interdire son retrait.
    Garde,
    /// Common Files, Microsoft... : à plusieurs programmes.
    Partage,
    /// Un lien ou une jonction : il mène ailleurs.
    Lien,
    /// Le programme qui se sert de ce moteur.
    ANous,
    /// Un autre programme encore installé s'en sert.
    Utilise(String),
    /// Une bibliothèque de jeux.
    Bibliotheque,
    /// Un programme ouvert s'y trouve.
    Ouvert(String),
    /// Un pilote : Windows doit le retirer lui-même.
    Pilote,
    /// Un genre de chose que ce moteur ne supprime pas.
    Inconnu,
    /// Il est encore installé : ce ne sont pas des restes.
    Installe,
    /// La Corbeille ne peut pas le recevoir : il serait effacé pour de bon.
    Corbeille,
    /// La Corbeille de ce disque n'a plus assez de place : Windows effacerait ce qu'elle a de plus vieux.
    Place(String),
    /// La liste des programmes, ou celle des programmes ouverts, ne se lit pas : on ne sait pas à qui ne pas toucher.
    Illisible,
    /// Depuis le « oui » de la personne, une raison de douter est apparue.
    Change,
    /// Sa ligne dans la liste de Windows, alors que son dossier est encore là : on ne pourrait plus le désinstaller.
    DossierReste,
}

/// Sous Program Files, ProgramData et AppData : à Windows, ou à tout le monde.
const PARTAGES: &[&str] = &[
    "common files", "fichiers communs", "microsoft", "microsoft corporation", "microsoft shared", "windows", "windowsapps", "modifiablewindowsapps", "windows defender", "windows defender advanced threat protection", "windows mail", "windows media player", "windows nt", "windows photo viewer", "windows portable devices", "windows security", "windows sidebar", "windowspowershell", "windows kits",
    "internet explorer", "reference assemblies", "msbuild", "msecache", "dotnet", "package cache", "packages", "programs", "temp", "tmp", "installer", "installshield installation information", "installshield", "uninstall information", "downloaded installations", "regid.1991-06.com.microsoft", "softwaredistribution", "ssh", "usoprivate", "usoshared", "application data", "desktop", "documents",
    "start menu", "templates", "local settings", "history", "temporary internet files", "cache", "crashdumps", "comms", "connecteddevicesplatform", "d3dscache", "elevateddiagnostics", "iconcache", "publishers", "virtualstore", "placeholdertilelogofolder", "peerdistrepub", "identities", "google", "nvidia", "nvidia corporation", "intel", "amd", "java", "oracle", "adobe", "mozilla", "apple", "common", "vulkan", "npm", "npm-cache", "pip", "nuget", "electron", "squirreltemp",
];
/// À la racine d'un disque.
const DISQUE: &[&str] = &["windows", "windows.old", "users", "utilisateurs", "programdata", "program files", "program files (x86)", "$recycle.bin", "recycler", "system volume information", "recovery", "perflogs", "boot", "efi", "msocache", "config.msi", "documents and settings", "$winreagent", "$windows.~bt", "$windows.~ws", "onedrivetemp", "xboxgames", "windowsapps", "wpsystem", "wudownloadcache", "deliveryoptimization", "inetpub", "drivers"];

/// Les programmes encore installés, y compris ceux que Windows cache, et leurs dossiers.
#[derive(Default)]
pub struct Autres {
    tous: Vec<(Programme, Noms, Vec<PathBuf>)>,
    /// Le nom de chaque autre programme de Windows Installer, et les dossiers où il a des fichiers.
    msi: Vec<(String, Vec<PathBuf>)>,
}
impl Autres {
    /// Tous sauf celui-ci. À relire à chaque fois : un programme a pu s'installer entre-temps. Illisible : rien ne peut partir.
    pub fn sauf(p: &Programme, l: &Lieux) -> Result<Autres, Refus> {
        let tous = programmes::lire_tous(l).map_err(|_| Refus::Illisible)?;
        let installes = msi::lire(l).map_err(|_| Refus::Illisible)?;
        let lui = programmes::numeros(p);
        Ok(Autres {
            msi: installes.sauf(&lui.iter().map(String::as_str).collect::<Vec<_>>()).map(|(n, v)| (n.into(), v.into())).collect(),
            tous: tous.into_iter().filter(|x| !x.cle.eq_ignore_ascii_case(&p.cle)).map(|p| (Noms::de(&p), programmes::dossiers(&p, l).iter().flat_map(|d| net(&d.0)).collect(), p)).map(|(n, d, p)| (p, n, d)).collect(),
        })
    }
    /// Celui qui est dans ce dossier, ou autour.
    fn dans(&self, d: &Path, l: &Lieux) -> Option<&str> {
        // Un programme qui dit être installé dans « Program Files » tout court ne protège pas tout Program Files.
        let trop_large = |x: &Path| l.racines.iter().any(|r| sous(r, x));
        let dit = self.tous.iter().find(|(_, _, v)| v.iter().any(|x| sous(x, d) || (sous(d, x) && !trop_large(x)))).map(|x| x.0.nom.as_str());
        // De Windows Installer, on connaît les fichiers eux-mêmes.
        dit.or_else(|| self.msi.iter().find(|(_, v)| v.iter().any(|x| sous(x, d))).map(|x| x.0.as_str()))
    }
    /// Un autre programme porte presque le même nom.
    pub fn homonyme(&self, noms: &Noms) -> Option<&str> {
        self.tous.iter().find(|x| x.1.se_dispute(noms)).map(|x| x.0.nom.as_str())
    }
    /// Un autre programme du même éditeur est encore là.
    pub fn editeur(&self, noms: &Noms) -> Option<&str> {
        self.tous.iter().find(|x| x.1.meme_editeur(noms)).map(|x| x.0.nom.as_str())
    }
}

/// Peut-on le désinstaller d'ici ?
pub fn programme(p: &Programme, l: &Lieux) -> Option<Refus> {
    let nous = l.nos_noms.iter().any(|n| simple(&p.nom).starts_with(&simple(n))) || p.dossier.as_ref().is_some_and(|d| l.a_nous.iter().any(|n| sous(d, n)));
    if nous {
        Some(Refus::ANous)
    } else if p.nature == Nature::Windows {
        Some(Refus::Windows)
    } else if p.garde {
        Some(Refus::Garde)
    } else {
        None
    }
}

/// « C:\... », sans « .. », ni partage réseau, ni nom que Windows lirait autrement.
fn propre(p: &Path) -> bool {
    let mut c = p.components();
    let disque = matches!(c.next(), Some(Component::Prefix(x)) if matches!(x.kind(), Prefix::Disk(_)));
    disque && c.next() == Some(Component::RootDir) && c.all(|x| matches!(x, Component::Normal(n) if { let n = n.to_string_lossy(); !n.contains([':', '*', '?', '"', '<', '>', '|', '/']) && !n.ends_with(['.', ' ']) }))
}
/// Rien que le chemin, sans regarder le disque.
fn endroit(p: &Path, l: &Lieux) -> Result<(), Refus> {
    if !propre(p) || p.to_string_lossy().contains("..\\") {
        return Err(Refus::Chemin);
    }
    // Un faux PC a son faux disque.
    let avant = l.faux.as_ref().map(|f| f.join("C")).filter(|f| sous(p, f)).map_or(2, |f| f.components().count());
    let morceaux: Vec<String> = p.components().skip(avant).map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    if morceaux.is_empty() || l.racines.iter().any(|r| sous(r, p)) {
        return Err(Refus::Racine);
    }
    if sous(p, &l.windows) {
        return Err(Refus::Windows);
    }
    if DISQUE.contains(&morceaux[0].as_str()) && !l.programmes.iter().chain(&l.donnees).chain([&l.profil]).any(|r| sous(p, r)) {
        return Err(Refus::Racine);
    }
    let nous = |n: &str| l.nos_noms.iter().any(|x| simple(n).starts_with(&simple(x)));
    if l.a_nous.iter().any(|n| sous(n, p) || sous(p, n)) || p.components().any(|c| nous(&c.as_os_str().to_string_lossy())) {
        return Err(Refus::ANous);
    }
    Ok(())
}
/// Un dossier dont on peut se servir comme preuve : « ce service est à ce programme, il pointe dedans ». Il peut avoir déjà disparu.
pub fn preuve(d: &Path, l: &Lieux, autres: &Autres) -> Result<(), Refus> {
    endroit(d, l)?;
    // Sous une racine : jamais un nom partagé, ni ce qu'il y a dedans quand il est à Windows.
    if let Some(r) = l.programmes.iter().chain(&l.donnees).filter(|r| sous(d, r)).max_by_key(|r| r.as_os_str().len()) {
        let reste: Vec<String> = d.components().skip(r.components().count()).map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
        let premier = reste.first().ok_or(Refus::Racine)?;
        // « Google » est à plusieurs ; « Google\Chrome » n'est qu'à un.
        let editeur = ["google", "nvidia", "nvidia corporation", "intel", "amd", "java", "oracle", "adobe", "mozilla", "apple"].contains(&premier.as_str());
        if PARTAGES.contains(&premier.as_str()) && !(editeur && reste.len() > 1) {
            return Err(Refus::Partage);
        }
    }
    match autres.dans(d, l) {
        Some(n) => Err(Refus::Utilise(n.into())),
        None => Ok(()),
    }
}
/// Un dossier posé directement dans les fichiers temporaires de ce compte. Il peut partir, mais ne prouve rien : n'importe quel programme écrit là.
pub fn temporaire(d: &Path, l: &Lieux) -> bool {
    let nom = d.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    !PARTAGES.contains(&nom.as_str()) && d.parent().is_some_and(|p| l.temporaires.iter().any(|t| sous(t, &l.profil) && minuscules(t) == minuscules(p)))
}
/// Ce dossier peut-il aller à la Corbeille ? Tout, sauf les programmes ouverts et la place dans la Corbeille.
pub fn dossier(d: &Path, l: &Lieux, autres: &Autres) -> Result<(), Refus> {
    let preuve = |d: &Path, l: &Lieux, autres: &Autres| match preuve(d, l, autres) {
        Err(Refus::Partage) if temporaire(d, l) => autres.dans(d, l).map_or(Ok(()), |n| Err(Refus::Utilise(n.into()))),
        r => r,
    };
    preuve(d, l, autres)?;
    let m = d.symlink_metadata().map_err(|_| Refus::Absent)?;
    if m.file_attributes() & LIEN != 0 || !sans_lien(d) {
        return Err(Refus::Lien);
    }
    if m.file_attributes() & DOSSIER == 0 {
        return Err(Refus::Inconnu);
    }
    // Un nom court (« PROGRA~1 ») cache le vrai : on refait tout avec le vrai.
    let vrai = d.canonicalize().map_err(|_| Refus::Chemin)?;
    let vrai = PathBuf::from(vrai.to_string_lossy().trim_start_matches("\\\\?\\"));
    if minuscules(&vrai) != minuscules(d) {
        preuve(&vrai, l, autres)?;
        // Même après : le chemin montré doit être celui qui part.
        return Err(Refus::Chemin);
    }
    if bibliotheque(d) { Err(Refus::Bibliotheque) } else { Ok(()) }
}
/// Les dossiers où les lanceurs rangent les jeux de la personne.
const JEUX: &[&str] = &["steamapps", "steamlibrary", "epic games", "gog games", "ea games", "origin games", "riot games", "amazon games", "rockstar games", "ubisoft games", "battle.net games", "bethesda.net games", "xboxgames", "xbox games", "itch games", "games", "jeux", "mes jeux", "my games"];
/// Une bibliothèque de jeux : ce dossier, un dossier dedans, ou un dossier dans celui-là (« Ubisoft\Ubisoft Game Launcher\games »). Ses jeux ne sont pas des restes, même quand leur lanceur s'en va.
fn bibliotheque(d: &Path) -> bool {
    // Un dossier vide n'est la bibliothèque de personne ; un dossier illisible, peut-être.
    let pleine = |d: &Path| std::fs::read_dir(d).map_or(true, |mut x| x.next().is_some());
    fn un(d: &Path, fond: usize, pleine: &dyn Fn(&Path) -> bool) -> bool {
        if d.file_name().is_some_and(|n| JEUX.contains(&n.to_string_lossy().to_lowercase().as_str())) && pleine(d) {
            return true;
        }
        fond > 0 && std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.metadata().is_ok_and(|m| m.file_attributes() & (DOSSIER | LIEN) == DOSSIER)).any(|e| un(&e.path(), fond - 1, pleine))
    }
    un(d, 2, &pleine)
}
/// Un programme ouvert depuis ce dossier.
pub fn ouvert(d: &Path, ouverts: &[PathBuf]) -> Result<(), Refus> {
    match ouverts.iter().find(|x| sous(x, d)) {
        Some(x) => Err(Refus::Ouvert(x.file_name().unwrap_or_default().to_string_lossy().into())),
        None => Ok(()),
    }
}
/// Un raccourci du menu Démarrer ou du bureau, et rien d'autre. Ou un groupe du menu Démarrer où il n'y a que des raccourcis.
pub fn raccourci(f: &Path, l: &Lieux) -> Result<(), Refus> {
    if f.is_dir() {
        let dedans = l.menus.iter().any(|m| sous(f, m)) && !l.racines.iter().any(|r| sous(r, f));
        if !propre(f) || !dedans || groupe(f).is_none() {
            return Err(Refus::Inconnu);
        }
        if f.components().any(|c| l.nos_noms.iter().any(|n| simple(&c.as_os_str().to_string_lossy()).starts_with(&simple(n)))) {
            return Err(Refus::ANous);
        }
        return if sans_lien(f) { Ok(()) } else { Err(Refus::Lien) };
    }
    if !propre(f) || !l.menus.iter().chain(&l.bureaux).any(|m| sous(f, m)) || !f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
        return Err(Refus::Inconnu);
    }
    if l.nos_noms.iter().any(|n| simple(&f.file_stem().unwrap_or_default().to_string_lossy()).starts_with(&simple(n))) {
        return Err(Refus::ANous);
    }
    let m = f.symlink_metadata().map_err(|_| Refus::Absent)?;
    if m.file_attributes() & (LIEN | DOSSIER) != 0 || !f.parent().is_some_and(sans_lien) {
        return Err(Refus::Lien);
    }
    Ok(())
}

/// Les raccourcis d'un groupe du menu Démarrer. `None` : il contient aussi autre chose.
pub(crate) fn groupe(d: &Path) -> Option<Vec<PathBuf>> {
    let mut v = vec![];
    for e in std::fs::read_dir(d).ok()? {
        let e = e.ok()?;
        let nom = e.file_name().to_string_lossy().to_lowercase();
        if e.metadata().ok()?.file_attributes() & (DOSSIER | LIEN) != 0 {
            return None;
        } else if nom.ends_with(".lnk") {
            v.push(e.path());
        } else if !nom.ends_with(".url") && nom != "desktop.ini" {
            return None;
        }
    }
    (!v.is_empty()).then_some(v)
}

// ----------------------------------------------------------- Le registre ------

/// Directement sous SOFTWARE : à Windows, à plusieurs programmes, ou trop communs pour dire quoi que ce soit.
const CLES_PARTAGEES: &[&str] = &[
    "microsoft", "classes", "clients", "policies", "wow6432node", "registeredapplications", "odbc", "khronos", "openssh", "windows", "appdatalow", "partner", "setup", "volatile", "software", "google", "nvidia corporation", "nvidia", "intel", "amd", "ati technologies", "realtek", "javasoft", "oracle", "adobe", "mozilla", "mozilla.org", "mozillaplugins", "apple inc.", "apple computer, inc.", "netscape", "python", "node.js", "chromium", "dts", "dolby", "waves audio", "khronos group", "local appwizard-generated applications", "sysinternals", "installshield", "macromedia", "vb and vba program settings", "caphyon", "trolltech", "qtproject", "gnu", "cygwin", "defaultusericon",
];
pub(crate) const RUN: [&str; 3] = ["HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"];
pub(crate) const APP_PATHS: [&str; 3] = ["HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths", "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\App Paths", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\App Paths"];
pub(crate) const LOGICIELS: [&str; 3] = ["HKLM\\SOFTWARE", "HKLM\\SOFTWARE\\WOW6432Node", "HKCU\\Software"];
pub const SERVICES: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Services";

/// Ce qui vient après `racine`, en un ou plusieurs noms.
fn apres<'a>(chemin: &'a str, racine: &str) -> Option<Vec<&'a str>> {
    let r = chemin.get(..racine.len()).filter(|d| d.eq_ignore_ascii_case(racine)).and_then(|_| chemin[racine.len()..].strip_prefix('\\'))?;
    let v: Vec<&str> = r.split('\\').collect();
    v.iter().all(|s| !s.trim().is_empty()).then_some(v)
}
/// Une clé entière : celle d'un seul programme, à un endroit connu. Tout le reste est refusé.
pub fn cle(chemin: &str, l: &Lieux) -> Result<(), Refus> {
    let nous = chemin.split('\\').any(|m| l.nos_noms.iter().any(|n| simple(m).starts_with(&simple(n))));
    if nous {
        return Err(Refus::ANous);
    }
    if let Some(v) = CLES.iter().find_map(|r| apres(chemin, r)) {
        return if v.len() == 1 { Ok(()) } else { Err(Refus::Inconnu) };
    }
    if let Some(v) = APP_PATHS.iter().find_map(|r| apres(chemin, r)) {
        return if v.len() == 1 && v[0].to_lowercase().ends_with(".exe") { Ok(()) } else { Err(Refus::Inconnu) };
    }
    // La partie 32 bits d'abord : elle est aussi sous SOFTWARE.
    let v = apres(chemin, LOGICIELS[1]).or_else(|| apres(chemin, LOGICIELS[0])).or_else(|| apres(chemin, LOGICIELS[2])).ok_or(Refus::Inconnu)?;
    let premier = v[0].to_lowercase();
    let windows = ["microsoft", "classes", "clients", "policies", "wow6432node", "registeredapplications", "windows", "software", "appdatalow", "odbc"].contains(&premier.as_str());
    if windows || (v.len() == 1 && CLES_PARTAGEES.contains(&premier.as_str())) {
        return Err(Refus::Partage);
    }
    if v.len() > 2 { Err(Refus::Inconnu) } else { Ok(()) }
}
/// Une valeur seule : seulement dans le démarrage automatique.
pub fn valeur(chemin: &str, nom: &str, l: &Lieux) -> Result<(), Refus> {
    if nom.is_empty() || !RUN.iter().any(|r| r.eq_ignore_ascii_case(chemin)) {
        return Err(Refus::Inconnu);
    }
    if l.nos_noms.iter().any(|n| simple(nom).starts_with(&simple(n))) { Err(Refus::ANous) } else { Ok(()) }
}
/// `genre` : le « Type » du service. Un pilote ne se retire pas d'ici.
pub fn service(nom: &str, genre: u32, fichier: &Path, l: &Lieux) -> Result<(), Refus> {
    if nom.is_empty() || nom.contains(['\\', '/']) {
        return Err(Refus::Inconnu);
    }
    if genre & 0x30 == 0 {
        return Err(Refus::Pilote);
    }
    if sous(fichier, &l.windows) {
        return Err(Refus::Windows);
    }
    if l.nos_noms.iter().any(|n| simple(nom).starts_with(&simple(n))) { Err(Refus::ANous) } else { Ok(()) }
}
pub fn tache(chemin: &str, l: &Lieux) -> Result<(), Refus> {
    let bas = chemin.to_lowercase();
    if !chemin.starts_with('\\') || chemin.len() < 2 || bas.contains("\\..") || bas.ends_with('\\') {
        return Err(Refus::Inconnu);
    }
    if bas.starts_with("\\microsoft\\") {
        return Err(Refus::Windows);
    }
    if l.nos_noms.iter().any(|n| simple(chemin).starts_with(&simple(n))) { Err(Refus::ANous) } else { Ok(()) }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::programmes::Moyen;
    fn aucun() -> Autres {
        Autres::default()
    }
    fn avec(nom: &str, dossier: &Path, l: &Lieux) -> Autres {
        let p = Programme { nom: nom.into(), dossier: Some(dossier.into()), moyen: Moyen::Aucun, ..Default::default() };
        Autres { tous: vec![(p.clone(), Noms::de(&p), programmes::dossiers(&p, l).iter().flat_map(|d| net(&d.0)).collect())], msi: vec![] }
    }
    #[test]
    fn dossiers_de_windows_et_racines() {
        let l = Lieux::du_pc();
        let a = aucun();
        // Toutes les racines, et tout ce qui est au-dessus d'elles.
        for r in l.racines.iter().flat_map(|r| r.ancestors()) {
            assert!(preuve(r, &l, &a).is_err() && dossier(r, &l, &a).is_err(), "{r:?}");
        }
        for d in ["System32", "System32\\drivers", "Installer", "WinSxS\\x", "assembly", "Temp\\x"] {
            assert_eq!(preuve(&l.windows.join(d), &l, &a), Err(Refus::Windows), "{d}");
        }
        for d in ["C:\\", "D:\\", "C:\\Users", "C:\\PerfLogs", "C:\\$Recycle.Bin\\x", "D:\\System Volume Information", "D:\\WindowsApps\\x", "C:\\Recovery\\x", "C:\\Users\\Quelqu'un\\AppData\\Roaming\\Truc"] {
            assert_eq!(preuve(Path::new(d), &l, &a), Err(Refus::Racine), "{d}");
        }
    }
    #[test]
    fn chemins_bizarres() {
        let l = Lieux::du_pc();
        for d in ["", "Truc", "C:Truc", "\\Truc", "\\\\serveur\\partage\\Truc", "\\\\?\\C:\\Program Files\\Truc", "\\\\.\\C:\\Truc", "C:\\Program Files\\Truc\\..\\..\\Windows", "C:\\Truc.", "C:\\Truc ", "C:\\Truc:flux", "C:\\Tr*c", "C:\\Program Files\\Truc\\.. \\x"] {
            assert_eq!(preuve(Path::new(d), &l, &aucun()), Err(Refus::Chemin), "{d}");
        }
    }
    #[test]
    fn dossiers_partages() {
        let l = Lieux::du_pc();
        for r in l.programmes.iter().chain(&l.donnees) {
            for d in ["Microsoft", "Microsoft\\Truc", "Common Files\\Truc", "WindowsApps\\Truc", "Package Cache\\{X}", "Packages\\Truc", "Google", "NVIDIA Corporation", "Adobe", "Temp\\x"] {
                assert!(matches!(preuve(&r.join(d), &l, &aucun()), Err(Refus::Partage | Refus::Racine)), "{r:?} {d}");
            }
            assert_eq!(preuve(&r.join("Google\\Truc"), &l, &aucun()), Ok(()));
            assert_eq!(preuve(&r.join("Truc du matin"), &l, &aucun()), Ok(()));
        }
    }
    #[test]
    fn opti_monor() {
        let l = Lieux::du_pc();
        let ici = l.a_nous[0].clone();
        for d in [ici.clone(), ici.join("x"), ici.parent().unwrap().into(), l.programmes[0].join("Opti Monor"), l.donnees[1].join("OptiMonor\\x")] {
            assert!(matches!(preuve(&d, &l, &aucun()), Err(Refus::ANous | Refus::Racine)), "{d:?}");
        }
        assert_eq!(cle("HKCU\\Software\\Opti Monor", &l), Err(Refus::ANous));
        assert_eq!((valeur(RUN[2], "OptiMonorBarre", &l), tache("\\Opti Monor - logos", &l)), (Err(Refus::ANous), Err(Refus::ANous)));
        assert_eq!(programme(&Programme { nom: "Opti Monor 1.11.6".into(), ..Default::default() }, &l), Some(Refus::ANous));
        assert_eq!(programme(&Programme { nom: "Autre".into(), dossier: Some(ici), ..Default::default() }, &l), Some(Refus::ANous));
        assert_eq!(programme(&Programme { nom: "Autre".into(), garde: true, ..Default::default() }, &l), Some(Refus::Garde));
        assert_eq!(programme(&Programme { nom: "Autre".into(), ..Default::default() }, &l), None);
    }
    #[test]
    fn utilise_par_un_autre() {
        let l = Lieux::du_pc();
        let pf = &l.programmes[0];
        let u = Err(Refus::Utilise("Autre".into()));
        // L'autre est dedans, autour, ou au même endroit.
        assert_eq!(preuve(&pf.join("Truc"), &l, &avec("Autre", &pf.join("Truc\\Jeux\\Autre"), &l)), u);
        assert_eq!(preuve(&pf.join("Truc\\bin"), &l, &avec("Autre", &pf.join("truc"), &l)), u);
        assert_eq!(preuve(&pf.join("Truc"), &l, &avec("Autre", &pf.join("TRUC"), &l)), u);
        assert_eq!(preuve(&pf.join("Truc"), &l, &avec("Autre", &pf.join("Truc 2"), &l)), Ok(()));
        // Le même dossier, écrit de travers.
        for f in ["C:\\Program Files\\\\Truc\\Autre", "C:\\Program Files\\.\\Truc\\Autre", "C:\\PROGRA~1\\Truc\\Autre", "C:/Program Files/Truc/Autre/"] {
            // Certains disques n'ont pas de noms courts.
            if !f.contains('~') || Path::new("C:\\PROGRA~1").is_dir() {
                assert_eq!(preuve(Path::new("C:\\Program Files\\Truc"), &l, &avec("Autre", Path::new(f), &l)), u, "{f}");
            }
        }
        // Celui-là dit être installé dans Program Files tout court : il ne protège que ça.
        assert_eq!(preuve(&pf.join("Truc"), &l, &avec("Autre", pf, &l)), Ok(()));
    }
    #[test]
    fn cles_du_registre() {
        let l = Lieux::du_pc();
        for c in [
            "", "HKLM", "HKCU", "HKLM\\SOFTWARE", "HKCU\\Software", "HKLM\\SOFTWARE\\", "HKLM\\SOFTWARE\\ \\x", "HKLM\\SOFTWARE\\Microsoft", "HKLM\\SOFTWARE\\Microsoft\\Truc", "HKLM\\SOFTWARE\\WOW6432Node", "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\x", "HKCU\\Software\\Classes", "HKCU\\Software\\Classes\\Truc", "HKLM\\SOFTWARE\\Policies\\Truc", "HKCU\\Software\\Google", "HKCU\\SOFTWARE\\ADOBE",
            "HKLM\\SYSTEM\\CurrentControlSet\\Services\\Truc", "HKLM\\SYSTEM\\Truc", "HKLM\\SAM", "HKCU\\Environment", "HKCU\\Control Panel\\Desktop", "HKU\\x\\Software\\Truc", "HKCR\\Truc", "HKCU\\Software\\Editeur\\Truc\\Reglages", CLES[0], CLES[1], CLES[2], APP_PATHS[0], RUN[0], RUN[2],
        ] {
            assert!(cle(c, &l).is_err(), "{c}");
        }
        assert!(cle(&format!("{}\\Truc\\x", CLES[0]), &l).is_err() && cle(&format!("{}\\truc.txt", APP_PATHS[0]), &l).is_err());
        for c in ["HKLM\\SOFTWARE\\Truc", "HKCU\\Software\\Google\\Truc", "HKLM\\SOFTWARE\\WOW6432Node\\Editeur\\Truc"] {
            assert_eq!(cle(c, &l), Ok(()), "{c}");
        }
        assert!(cle(&format!("{}\\Truc", CLES[1]), &l).is_ok() && cle(&format!("{}\\truc.exe", APP_PATHS[2]), &l).is_ok());
        assert!(valeur(RUN[0], "Truc", &l).is_ok() && valeur(RUN[0], "", &l).is_err() && valeur("HKLM\\SOFTWARE\\Truc", "x", &l).is_err());
    }
    #[test]
    fn services_et_taches() {
        let l = Lieux::du_pc();
        let f = l.programmes[0].join("Truc\\s.exe");
        assert_eq!((service("Truc", 0x10, &f, &l), service("Truc", 0x110, &f, &l), service("Truc", 0x20, &f, &l)), (Ok(()), Ok(()), Ok(())));
        assert_eq!((service("Truc", 1, &f, &l), service("Truc", 2, &f, &l), service("Truc", 0, &f, &l)), (Err(Refus::Pilote), Err(Refus::Pilote), Err(Refus::Pilote)));
        assert_eq!((service("Truc", 0x20, &l.windows.join("System32\\svchost.exe"), &l), service("a\\b", 0x10, &f, &l)), (Err(Refus::Windows), Err(Refus::Inconnu)));
        assert_eq!((tache("\\Truc\\Mise à jour", &l), tache("\\Microsoft\\Windows\\x", &l), tache("\\", &l), tache("Truc", &l)), (Ok(()), Err(Refus::Windows), Err(Refus::Inconnu), Err(Refus::Inconnu)));
    }
    #[test]
    fn raccourcis() {
        let l = Lieux::du_pc();
        for f in [l.menus[0].join("absent-de-verdad.txt"), l.programmes[0].join("x.lnk"), l.menus[0].join("..\\x.lnk")] {
            assert_eq!(raccourci(&f, &l), Err(Refus::Inconnu), "{f:?}");
        }
        assert_eq!((raccourci(&l.menus[0].join("absent pour de vrai.lnk"), &l), raccourci(&l.menus[0].join("Opti Monor.lnk"), &l)), (Err(Refus::Absent), Err(Refus::ANous)));
    }
    #[test]
    fn programmes_ouverts() {
        let v = [PathBuf::from("C:\\Truc\\bin\\truc.exe")];
        assert_eq!(ouvert(Path::new("C:\\truc"), &v), Err(Refus::Ouvert("truc.exe".into())));
        assert_eq!(ouvert(Path::new("C:\\Tru"), &v), Ok(()));
    }
}
