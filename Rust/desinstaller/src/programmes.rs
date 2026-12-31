//! Ce qui est installé, d'après les trois clés « Uninstall » de Windows. Lu en quelques millisecondes : ni taille mesurée, ni icône, ni fichier ouvert.
use crate::lieux::{propre, sous, Lieux};
use crate::noms::{simple, Noms};
use crate::registre::Cle;
use std::path::{Path, PathBuf};

pub const CLES: [&str; 3] = ["HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall", "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"];

/// Ce qu'il faut dire avant d'y toucher.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Nature {
    #[default]
    Normal,
    /// Visual C++, .NET, WebView2... : d'autres programmes s'en servent sans le dire.
    Partage,
    /// Un pilote, ou ce qui va avec.
    Pilote,
    /// Un morceau de Windows : jamais d'ici.
    Windows,
}
/// Comment il se désinstalle.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Moyen {
    /// Rien d'écrit dans le registre.
    #[default]
    Aucun,
    /// Son programme de désinstallation, et ce qu'il faut lui dire.
    Programme(PathBuf, String),
    /// Ce programme n'est plus là.
    Perdu(PathBuf),
    /// Par Windows Installer, avec son numéro.
    Msi(String),
    /// Par un lanceur de jeux (Steam, Epic Games) qui reste ouvert après.
    Lanceur(PathBuf, String),
    /// Une application du Store : c'est Windows qui la retire.
    Boutique(String),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Programme {
    /// Sa clé dans le registre. Pour le Store : « Store\ » et son nom complet.
    pub cle: String,
    pub nom: String,
    pub editeur: String,
    pub version: String,
    /// An, mois, jour.
    pub date: Option<[u16; 3]>,
    /// Ce qu'il annonce lui-même. Souvent à peu près.
    pub octets: Option<u64>,
    /// Le dossier qu'il a écrit dans le registre.
    pub dossier: Option<PathBuf>,
    pub icone: String,
    pub moyen: Moyen,
    pub nature: Nature,
    /// Windows interdit de le retirer.
    pub garde: bool,
}
impl Programme {
    pub fn boutique(&self) -> bool {
        matches!(self.moyen, Moyen::Boutique(_))
    }
    /// Son désinstallateur est là, d'après le registre.
    pub fn retirable(&self) -> bool {
        !self.garde && self.nature != Nature::Windows && !matches!(self.moyen, Moyen::Aucun | Moyen::Perdu(_))
    }
}

/// Tous, dans l'ordre des noms.
pub fn lire(l: &Lieux) -> Result<Vec<Programme>, String> {
    de(l, false)
}
/// Avec ceux que Windows cache, et ceux écrits deux fois : pour savoir à qui ne pas toucher. Une seule ligne illisible, et c'est une erreur : ce programme-là a peut-être un dossier à protéger.
pub fn lire_tous(l: &Lieux) -> Result<Vec<Programme>, String> {
    de(l, true)
}
fn de(l: &Lieux, tout: bool) -> Result<Vec<Programme>, String> {
    let mut v: Vec<Programme> = vec![];
    for r in CLES {
        let Some(k) = l.registre.essayer(r)? else { continue };
        for c in k.cles()? {
            let chemin = format!("{r}\\{c}");
            let k = match k.dedans(&c) {
                Ok(Some(k)) => k,
                Ok(None) => continue,
                Err(e) if tout => return Err(e),
                Err(_) => continue,
            };
            let Some(p) = un(l, &k, &chemin, &c, tout) else { continue };
            // Écrit deux fois, dans la partie 64 bits et dans l'autre.
            if tout || !v.iter().any(|x| x.nom == p.nom && x.version == p.version && x.moyen == p.moyen && x.moyen != Moyen::Aucun) {
                v.push(p);
            }
        }
    }
    ranger(&mut v);
    Ok(v)
}
pub fn ranger(v: &mut [Programme]) {
    v.sort_by_cached_key(|p| (simple(&p.nom), p.version.clone()));
}
/// Une seule entrée. `None` : ce n'est pas un programme à montrer, comme dans les Paramètres de Windows.
fn un(l: &Lieux, k: &Cle, chemin: &str, cle: &str, tout: bool) -> Option<Programme> {
    let nom = k.texte("DisplayName");
    let correctif = ["security update", "update rollup", "hotfix", "update"].contains(&k.texte("ReleaseType").to_lowercase().as_str()) || !k.texte("ParentKeyName").is_empty();
    if nom.is_empty() || (!tout && (k.nombre("SystemComponent") == Some(1) || correctif)) {
        return None;
    }
    let (editeur, retrait) = (k.texte("Publisher"), k.texte("UninstallString"));
    let msi = k.nombre("WindowsInstaller") == Some(1);
    let moyen = moyen(l, &retrait, msi.then_some(cle));
    // « C:/Jeux/Truc/ » : certains l'écrivent à l'envers.
    let dossier = k.texte("InstallLocation").replace('/', "\\");
    let dossier = dossier.trim_matches(['"', ' ', '\\']);
    Some(Programme {
        nature: nature(&nom, &editeur),
        version: k.texte("DisplayVersion"),
        date: jour(&k.texte("InstallDate")).or_else(|| k.changee().map(jour_de)),
        octets: k.nombre("EstimatedSize").filter(|n| *n > 0).map(|n| n as u64 * 1024),
        // « D: » tout court est le dossier en cours de D:, pas sa racine.
        dossier: (dossier.len() > 3 && dossier.as_bytes().get(1) == Some(&b':') && !dossier.to_lowercase().ends_with(".exe")).then(|| propre(Path::new(dossier))),
        icone: image(&k.texte("DisplayIcon")),
        garde: k.nombre("NoRemove") == Some(1),
        cle: chemin.into(),
        nom, editeur, moyen,
    })
}
/// « "C:\A b\x.exe",0 » → « C:\A b\x.exe ».
fn image(s: &str) -> String {
    let s = s.trim();
    let s = s.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(s, |x| x.0);
    s.trim_matches(['"', ' ']).replace('/', "\\")
}
fn numero(s: &str) -> Option<String> {
    let i = s.find('{')?;
    let g = s.get(i..i + 38)?;
    (g.ends_with('}') && g[1..37].split('-').map(str::len).eq([8, 4, 4, 4, 12]) && g[1..37].chars().all(|c| c == '-' || c.is_ascii_hexdigit())).then(|| g.to_uppercase())
}
/// Le programme et ses mots, d'une ligne de commande. Sans guillemets, un chemin peut avoir des espaces : c'est le premier « .exe » qui existe.
pub fn couper(ligne: &str) -> (String, String) {
    let s = ligne.trim();
    if let Some(r) = s.strip_prefix('"') {
        let (a, b) = r.split_once('"').unwrap_or((r, ""));
        return (a.trim().into(), b.trim().into());
    }
    let bas = s.to_ascii_lowercase();
    let mut premier = None;
    for genre in [".exe", ".bat", ".cmd", ".com"] {
        for (i, _) in bas.match_indices(genre) {
            let fin = i + genre.len();
            if bas.len() == fin || bas.as_bytes()[fin].is_ascii_whitespace() {
                let r = (s[..fin].to_string(), s[fin..].trim().to_string());
                if Path::new(&r.0).is_file() {
                    return r;
                }
                premier.get_or_insert(r);
            }
        }
    }
    premier.unwrap_or_else(|| s.split_once(char::is_whitespace).map_or((s.into(), String::new()), |(a, b)| (a.into(), b.trim().into())))
}
/// Ce programme est là. Les raccourcis du Store (winget) ne s'ouvrent pas comme des fichiers : on demande seulement s'ils existent.
pub(crate) fn la(f: &Path) -> bool {
    f.symlink_metadata().is_ok_and(|m| !m.is_dir())
}
fn moyen(l: &Lieux, ligne: &str, msi: Option<&str>) -> Moyen {
    if ligne.is_empty() {
        return msi.and_then(numero).map_or(Moyen::Aucun, Moyen::Msi);
    }
    let (exe, args) = couper(ligne);
    let exe = exe.replace('/', "\\");
    let nom = Path::new(&exe).file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    if ["msiexec.exe", "msiexec"].contains(&nom.as_str()) {
        // « MsiExec.exe /I{…} » ouvre « Modifier ou réparer » : c'est /X qui est demandé à la place. Seulement quand il n'y a rien d'autre.
        let seul = args.strip_prefix(['/', '-']).and_then(|a| a.strip_prefix(['i', 'I', 'x', 'X'])).map(|a| a.trim().trim_matches('"')).filter(|a| a.len() == 38);
        if let Some(n) = seul.and_then(numero) {
            return Moyen::Msi(n);
        }
        // Un autre ordre (« /package {programme} /uninstall {correctif} », « MSIPATCHREMOVE= », « REMOVE= ») ne retire pas tout le programme : il se lance tel qu'il est écrit.
        if args.contains('{') {
            return Moyen::Programme(l.windows.join("System32\\msiexec.exe"), args);
        }
        return msi.and_then(numero).map_or(Moyen::Aucun, Moyen::Msi);
    }
    let mut f = PathBuf::from(&exe);
    if !exe.contains(['\\', '/']) {
        // Sans dossier : seulement un outil de Windows, jamais le dossier en cours.
        let nom = if nom.contains('.') { nom.clone() } else { format!("{nom}.exe") };
        f = l.windows.join("System32").join(&nom);
        // « winget uninstall ... » : Windows le range dans le compte.
        if nom == "winget.exe" && !la(&f) {
            f = l.donnees.get(2).map_or(f, |d| d.join("Microsoft\\WindowsApps").join(&nom));
        }
    }
    if !f.is_absolute() || !la(&f) {
        return Moyen::Perdu(f);
    }
    // « steam://uninstall/730 » : le programme qui reçoit l'adresse n'est pas celui qui s'en va.
    let adresse = args.trim_matches('"').split_once("://").is_some_and(|(a, _)| a.len() > 2 && a.chars().all(|c| c.is_ascii_alphanumeric() || ".+-".contains(c)));
    if adresse { Moyen::Lanceur(f, args) } else { Moyen::Programme(f, args) }
}

fn nature(nom: &str, editeur: &str) -> Nature {
    let (n, e) = (nom.to_lowercase(), editeur.to_lowercase());
    let a = |v: &[&str]| v.iter().any(|m| n.contains(m));
    let microsoft = e.contains("microsoft");
    if microsoft && a(&["windows subsystem for", "update for windows", "windows pc health", "microsoft update health", "windows 11", "windows 10 update"]) || (microsoft && n == "microsoft edge") {
        return Nature::Windows;
    }
    if microsoft && a(&["microsoft .net", "compatibility fix database", "gameinput", "xbox service"]) || a(&["visual c++", "webview2", "directx", ".net runtime", ".net framework", ".net core", ".net host", ".net sdk", ".net desktop", "asp.net", "windows desktop runtime", "windows app runtime", "vulkan run time", "vulkan runtime", "openal", "physx", "java 8", "java(tm)", "xna framework", "redistributable", "windows software development kit", "windows sdk"]) {
        return Nature::Partage;
    }
    if a(&["driver", "pilote", "chipset", "firmware"]) || ["nvidia", "advanced micro devices", "intel corporation", "intel(r)", "realtek", "qualcomm", "mediatek", "synaptics"].iter().any(|m| e.contains(m)) || e == "intel" || e == "amd" {
        return Nature::Pilote;
    }
    Nature::Normal
}

// ---------------------------------------------------------------- Les dates ------

fn jour(s: &str) -> Option<[u16; 3]> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<u16>().ok();
    let d = (s.len() == 8).then(|| Some([n(0..4)?, n(4..6)?, n(6..8)?]))??;
    ((1990..2200).contains(&d[0]) && (1..=12).contains(&d[1]) && (1..=31).contains(&d[2])).then_some(d)
}
/// Le jour de ces secondes depuis 1970, à la façon de Howard Hinnant.
pub(crate) fn jour_de(secondes: i64) -> [u16; 3] {
    let z = secondes.div_euclid(86400) + 719_468;
    let ere = z.div_euclid(146_097);
    let j = z.rem_euclid(146_097);
    let a = (j - j / 1460 + j / 36524 - j / 146_096) / 365;
    let d = j - (365 * a + a / 4 - a / 100);
    let m = (5 * d + 2) / 153;
    let mois = if m < 10 { m + 3 } else { m - 9 };
    [(a + ere * 400 + (mois <= 2) as i64) as u16, mois as u16, (d - (153 * m + 2) / 5 + 1) as u16]
}

// ------------------------------------------------------- Où il est installé ------

/// D'où vient l'idée que ce dossier est le sien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origine {
    /// Écrit dans le registre par son installation.
    Declare,
    /// Celui de son icône ou de son désinstallateur.
    Deduit,
}
/// Ses dossiers, sans regarder s'ils peuvent partir. Pour un autre programme encore installé : ceux auxquels ne pas toucher.
pub fn dossiers(p: &Programme, l: &Lieux) -> Vec<(PathBuf, Origine)> {
    let mut v: Vec<(PathBuf, Origine)> = vec![];
    let mut mettre = |d: PathBuf, o| {
        let d = propre(&d);
        if !v.iter().any(|x| x.0.as_os_str().eq_ignore_ascii_case(&d)) {
            v.push((d, o));
        }
    };
    if let Some(d) = &p.dossier {
        mettre(d.clone(), Origine::Declare);
    }
    // L'icône et le désinstallateur d'un jeu sont ceux de son lanceur : ils ne disent pas où il est.
    if matches!(p.moyen, Moyen::Lanceur(..)) {
        return v;
    }
    let noms = Noms::de(p);
    let retrait = match &p.moyen {
        Moyen::Programme(f, _) | Moyen::Perdu(f) => Some(f.clone()),
        _ => None,
    };
    for f in [Some(PathBuf::from(&p.icone)), retrait].into_iter().flatten().filter(|f| f.is_absolute()) {
        let ailleurs = ["package cache", "installshield installation information", "installer", "downloaded installations", "common files"];
        let mele = f.components().any(|c| ailleurs.contains(&c.as_os_str().to_string_lossy().to_lowercase().as_str()));
        let f = propre(&f);
        if mele || sous(&f, &l.windows) || l.temporaires.iter().any(|t| sous(&f, t)) {
            continue;
        }
        if let Some(d) = f.parent().and_then(|d| remonter(d, &noms, l)) {
            mettre(d, Origine::Deduit);
        }
    }
    v
}
/// Son numéro chez Windows Installer, s'il en a un : le nom de sa clé, ou celui de son désinstallateur.
pub(crate) fn numeros(p: &Programme) -> Vec<String> {
    let cle = p.cle.rsplit('\\').next().and_then(numero);
    let moyen = if let Moyen::Msi(n) = &p.moyen { Some(n.clone()) } else { None };
    cle.into_iter().chain(moyen).collect()
}
/// « C:\Program Files\Éditeur\Truc\bin » → « C:\Program Files\Éditeur\Truc ». Ailleurs : le dossier lui-même.
pub(crate) fn remonter(d: &Path, noms: &Noms, l: &Lieux) -> Option<PathBuf> {
    let Some(r) = l.programmes.iter().chain(&l.donnees).filter(|r| sous(d, r)).max_by_key(|r| r.as_os_str().len()) else { return Some(d.into()) };
    let reste: Vec<_> = d.components().skip(r.components().count()).collect();
    let premier = reste.first()?;
    let chez_lui = noms.editeur(&premier.as_os_str().to_string_lossy());
    Some(match reste.get(1).filter(|_| chez_lui) {
        Some(second) => r.join(premier).join(second),
        None => r.join(premier),
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn lignes_de_commande() {
        assert_eq!(couper("\"C:\\A b\\un.exe\" /x \"y\""), ("C:\\A b\\un.exe".into(), "/x \"y\"".into()));
        assert_eq!(couper("C:\\Pas la\\un.exe /S"), ("C:\\Pas la\\un.exe".into(), "/S".into()));
        assert_eq!(couper("C:\\Pas.exe la\\un.exe /S").0, "C:\\Pas.exe la\\un.exe".split(" la").next().unwrap(), "aucun n'existe : le premier");
        let n = std::env::var("SystemRoot").unwrap() + "\\System32\\notepad.exe";
        assert_eq!(couper(&format!("{n} a.exe b")), (n, "a.exe b".into()));
        assert_eq!(couper("MsiExec.exe /I{X}").1, "/I{X}");
        assert_eq!(["\"C:\\a.exe\",0", "C:\\a,b.ico", "C:\\a.exe,-101"].map(image), ["C:\\a.exe", "C:\\a,b.ico", "C:\\a.exe"]);
    }
    #[test]
    fn moyens() {
        let l = Lieux::du_pc();
        let g = "{0F0F0F0F-1111-2222-3333-444455556666}";
        assert_eq!(moyen(&l, &format!("MsiExec.exe /I{g}"), None), Moyen::Msi(g.into()), "/I devient /X");
        assert_eq!(moyen(&l, "", Some(g)), Moyen::Msi(g.into()));
        assert_eq!((moyen(&l, &format!("msiexec -x \"{g}\""), None), moyen(&l, "msiexec /x rien", None)), (Moyen::Msi(g.into()), Moyen::Aucun));
        // Retirer un correctif ou un morceau ne doit jamais devenir « retirer le programme ».
        let c = "{0E0E0E0E-1111-2222-3333-444455556666}";
        for mots in [format!("/package {g} /uninstall {c}"), format!("/i {g} MSIPATCHREMOVE={c}"), format!("/i {g} REMOVE=Option"), format!("/I{g} /qn"), format!("/uninstall {c} /package {g}")] {
            assert_eq!(moyen(&l, &format!("MsiExec.exe {mots}"), Some(g)), Moyen::Programme(l.windows.join("System32\\msiexec.exe"), mots.clone()), "{mots}");
        }
        assert!(matches!(moyen(&l, "C:\\rien du tout\\un.exe /S", None), Moyen::Perdu(_)) && matches!(moyen(&l, "un.exe", None), Moyen::Perdu(f) if sous(&f, &l.windows)));
        let n = l.windows.join("explorer.exe");
        assert_eq!(moyen(&l, &format!("\"{}\" steam://uninstall/730", n.display()), None), Moyen::Lanceur(n.clone(), "steam://uninstall/730".into()));
        assert_eq!(moyen(&l, "rundll32 C:\\x.dll,Retirer", None), Moyen::Programme(l.windows.join("System32\\rundll32.exe"), "C:\\x.dll,Retirer".into()));
        assert!(matches!(moyen(&l, "winget uninstall --id X", None), Moyen::Programme(f, _) | Moyen::Perdu(f) if f.ends_with("winget.exe")));
        assert!(matches!(moyen(&l, "C:/Pas la/un.exe", None), Moyen::Perdu(f) if f.as_os_str() == "C:\\Pas la\\un.exe"));
        assert_eq!(numero("{0F0F0F0F-1111-2222-3333-44445555666Z}"), None);
    }
    #[test]
    fn natures() {
        let n = |a, b| nature(a, b);
        assert_eq!(n("Microsoft Visual C++ 2015-2022 Redistributable (x64)", "Microsoft Corporation"), Nature::Partage);
        assert_eq!(n("Microsoft .NET 8.0.12 - Windows Server Hosting", "Microsoft Corporation"), Nature::Partage);
        assert_eq!(n("Microsoft Edge WebView2 Runtime", "Microsoft Corporation"), Nature::Partage);
        assert_eq!((n("NVIDIA Graphics Driver 600.1", "NVIDIA Corporation"), n("AMD Software", "Advanced Micro Devices, Inc.")), (Nature::Pilote, Nature::Pilote));
        assert_eq!((n("Microsoft Edge", "Microsoft Corporation"), n("Discord", "Discord Inc."), n("Microsoft Visual Studio Code", "Microsoft Corporation")), (Nature::Windows, Nature::Normal, Nature::Normal));
    }
    #[test]
    fn dates() {
        assert_eq!((jour("20261229"), jour("2026"), jour("99999999"), jour("12/29/26")), (Some([2026, 12, 29]), None, None, None));
        assert_eq!((jour_de(0), jour_de(1_709_208_000), jour_de(1_798_502_400)), ([1970, 1, 1], [2024, 2, 29], [2026, 12, 29]));
    }
    #[test]
    fn dossier_du_programme() {
        let l = Lieux::du_pc();
        let pf = &l.programmes[0];
        let p = Programme { nom: "Éditeur Truc".into(), editeur: "Éditeur SA".into(), icone: pf.join("Éditeur\\Truc\\bin\\truc.exe").display().to_string(), ..Default::default() };
        assert_eq!(dossiers(&p, &l), [(pf.join("Éditeur\\Truc"), Origine::Deduit)]);
        let p = Programme { nom: "Truc".into(), editeur: "Autre".into(), icone: "C:\\Outils\\Truc\\truc.exe".into(), moyen: Moyen::Perdu(pf.join("Truc\\un\\unins000.exe")), ..Default::default() };
        assert_eq!(dossiers(&p, &l), [(PathBuf::from("C:\\Outils\\Truc"), Origine::Deduit), (pf.join("Truc"), Origine::Deduit)]);
        let p = Programme { nom: "Jeu".into(), icone: "C:\\Steam\\steam\\games\\x.ico".into(), moyen: Moyen::Lanceur("C:\\Steam\\steam.exe".into(), "steam://uninstall/1".into()), ..Default::default() };
        assert!(dossiers(&p, &l).is_empty(), "ni Windows, ni le dossier de Steam");
    }
    #[test]
    fn ceux_de_ce_pc() {
        let l = Lieux::du_pc();
        let v = lire(&l).unwrap();
        assert!(!v.is_empty() && lire_tous(&l).unwrap().len() >= v.len() && v.iter().all(|p| !p.nom.is_empty() && p.cle.contains("\\Uninstall\\")));
    }
}
