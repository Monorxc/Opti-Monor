//! Les outils du catalogue (`Outils.psd1`) déjà sur le PC : installés, ou simplement rangés dans un dossier. Lit seulement. Même contenu que `outils.json` de la 1.11.3.
use crate::donnees::*;
use crate::motif::Motif;
use crate::pc::{self, Installe};
use crate::systeme::fiche_fichier;
use serde_json::{json, Map};
use std::collections::VecDeque;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Win32::UI::Shell::*;

const IGNORES: [&str; 6] = ["node_modules", ".git", "obj", "site-packages", ".venv", "__pycache__"];
const PROFONDEUR: usize = 4;
/// Rangé seulement en ligne (OneDrive) : lire sa version le téléchargerait.
const EN_LIGNE: u32 = 0x441000;
const LIEN: u32 = 0x400;

/// Tous les outils du catalogue, à la suite.
pub fn outils(catalogue: &Value) -> Vec<&Value> {
    liste(&catalogue["Categories"]).into_iter().flat_map(|c| liste(&c["Outils"])).collect()
}
pub fn catalogue(d: &Dossier) -> Value {
    lire_psd1(&d.catalogue("Outils.psd1"))
}

fn nom_de(f: &Path) -> String {
    f.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
/// Le « .exe » d'une ligne du registre : une icône ou une commande de désinstallation.
fn exe_de(s: &str) -> Option<PathBuf> {
    let s = s.trim_start().trim_start_matches('"');
    let o = s.as_bytes();
    if !(o.first().is_some_and(|c| c.is_ascii_alphabetic()) && s.get(1..3) == Some(":\\")) {
        return None;
    }
    let fin = s.to_ascii_lowercase().find(".exe")? + 4;
    (fin > 7 && !s[..fin].contains('"')).then(|| s[..fin].into())
}
/// Le programme à ouvrir : celui de l'icône, sinon on regarde dans les dossiers que l'installation a notés.
fn exe_installe(p: &Installe, motif: &Motif) -> Option<PathBuf> {
    let chemins: Vec<PathBuf> = [&p.icone, &p.retrait].into_iter().filter_map(|s| exe_de(s)).collect();
    if let Some(c) = chemins.first().filter(|c| motif.trouve(&nom_de(c)) && c.is_file()) {
        return Some(c.clone());
    }
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    let mut vus = vec![];
    for d in [PathBuf::from(&p.dossier)].into_iter().chain(chemins.iter().filter_map(|c| c.parent().map(Path::to_path_buf))) {
        let bas = d.to_string_lossy().to_lowercase();
        if bas.is_empty() || bas.starts_with(&windows) || vus.contains(&bas) {
            continue;
        }
        vus.push(bas);
        let mut v: Vec<PathBuf> = std::fs::read_dir(&d).into_iter().flatten().flatten().filter(|f| motif.trouve(&f.file_name().to_string_lossy()) && f.file_type().is_ok_and(|t| t.is_file())).map(|f| f.path()).collect();
        v.sort_by_key(|f| !nom_de(f).contains("64"));
        if let Some(f) = v.into_iter().next() {
            return Some(f);
        }
    }
    None
}

/// Un programme trouvé dans un dossier.
struct Portable {
    fichier: PathBuf,
    en_ligne: bool,
}
/// Du dossier le plus proche au plus profond, avec une limite de temps.
fn portables(motifs: &[Motif], racines: &[PathBuf], temps: Duration) -> Vec<Portable> {
    let fin = Instant::now() + temps;
    let mut file: VecDeque<(PathBuf, usize)> = VecDeque::new();
    for r in racines {
        if !r.as_os_str().is_empty() && !file.iter().any(|(x, _)| x == r) {
            file.push_back((r.clone(), 0));
        }
    }
    let mut v = vec![];
    while let Some((d, niveau)) = file.pop_front().filter(|_| Instant::now() < fin) {
        for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (nom, Ok(m)) = (f.file_name().to_string_lossy().into_owned(), f.metadata()) else { continue };
            let attributs = m.file_attributes();
            if attributs & 0x10 == 0 {
                if nom.to_ascii_lowercase().ends_with(".exe") && motifs.iter().any(|x| x.trouve(&nom)) {
                    v.push(Portable { fichier: f.path(), en_ligne: attributs & EN_LIGNE != 0 });
                }
            } else if niveau < PROFONDEUR && attributs & LIEN == 0 && !IGNORES.iter().any(|x| x.eq_ignore_ascii_case(&nom)) {
                file.push_back((f.path(), niveau + 1));
            }
        }
    }
    v
}

fn copie(fichier: Option<&Path>, version: &str, installe: bool) -> Value {
    let (mut version, mut date) = (version.to_string(), String::new());
    if let Some((f, m)) = fichier.and_then(|f| Some((f, std::fs::metadata(f).ok()?))) {
        date = date_fichier(&m);
        if version.is_empty() && m.file_attributes() & EN_LIGNE == 0 {
            let lire = |n: &str| fiche_fichier(f, n).filter(|s| !s.is_empty());
            version = lire("ProductVersion").or_else(|| lire("FileVersion")).unwrap_or_default().split(',').map(str::trim).collect::<Vec<_>>().join(".");
        }
    }
    json!({ "Fichier": fichier.map(|f| f.to_string_lossy()).unwrap_or_default(), "Version": version, "Date": date, "Installe": installe })
}
/// « 2026-12-27T14:03:05 », à l'heure d'ici.
fn date_fichier(m: &std::fs::Metadata) -> String {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let n = m.last_write_time();
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 }, &mut u);
        let _ = SystemTimeToTzSpecificLocalTime(None, &u, &mut l);
    }
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute, l.wSecond)
}

/// Clé → copies trouvées : l'installation d'abord, puis la plus récente. Les numéros de version ne suffisent pas pour trier : Autoruns 14.3 est sorti après la 14.11.
pub fn trouver(catalogue: &Value, programmes: &[Installe], racines: &[PathBuf], temps: Duration) -> Map<String, Value> {
    let outils: Vec<&Value> = outils(catalogue).into_iter().filter(|o| vrai(&o["Fichier"])).collect();
    let motifs: Vec<Motif> = outils.iter().map(|o| Motif::nouveau(&mot(&o["Fichier"]))).collect();
    let ranges = portables(&motifs, racines, temps);
    let mut r = Map::new();
    for (o, fichier) in outils.iter().zip(&motifs) {
        let mut copies = vec![];
        if vrai(&o["Motif"]) {
            let motif = Motif::nouveau(&mot(&o["Motif"]));
            for p in programmes.iter().filter(|p| motif.trouve(&p.nom)) {
                let exe = exe_installe(p, fichier);
                // Rangé là par winget : un simple fichier, pas une installation.
                let installe = !exe.as_ref().is_some_and(|f| dans_winget(&f.to_string_lossy()));
                copies.push(copie(exe.as_deref(), &p.version, installe));
            }
        }
        // Un outil livré en 32 et en 64 bits dans le même dossier ne compte qu'une fois.
        let mut groupes: Vec<(String, Vec<&Path>)> = vec![];
        for p in ranges.iter().filter(|p| fichier.trouve(&nom_de(&p.fichier))) {
            let version = if p.en_ligne { String::new() } else { fiche_fichier(&p.fichier, "FileVersion").unwrap_or_default() };
            let cle = format!("{}|{version}", p.fichier.parent().unwrap_or(&p.fichier).display()).to_lowercase();
            match groupes.iter_mut().find(|g| g.0 == cle) {
                Some(g) => g.1.push(&p.fichier),
                None => groupes.push((cle, vec![&p.fichier])),
            }
        }
        for (_, mut v) in groupes {
            v.sort_by_key(|f| !nom_de(f).contains("64"));
            copies.push(copie(Some(v[0]), "", false));
        }
        copies.sort_by_key(|c| std::cmp::Reverse((vrai(&c["Installe"]), mot(&c["Date"]))));
        let mut vus = vec![];
        copies.retain(|c| {
            let f = mot(&c["Fichier"]);
            let cle = if f.is_empty() { "installe".into() } else { format!("{}|{}", Path::new(&f).parent().unwrap_or(Path::new("")).display(), mot(&c["Date"])).to_lowercase() };
            let neuf = !vus.contains(&cle);
            vus.push(cle);
            neuf
        });
        r.insert(mot(&o["Cle"]), Value::Array(copies));
    }
    r
}
pub fn dans_winget(f: &str) -> bool {
    f.to_lowercase().contains("\\winget\\packages\\")
}

/// Là où on range d'habitude les outils sans installation.
fn racines() -> Vec<PathBuf> {
    let connu = |id: &GUID| unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    };
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    [connu(&FOLDERID_Desktop), Some(pc::telechargements()), connu(&FOLDERID_Documents), Some(Path::new(&local).join("Microsoft\\WinGet\\Packages"))].into_iter().flatten().collect()
}
/// Regarde le PC, et garde ce qui a été trouvé pour la prochaine fois.
pub fn chercher(d: &Dossier) -> Value {
    // Un PC inventé, pour les photos : il reste comme il est.
    #[cfg(feature = "scenario")]
    if vrai(&d.lire("outils.json")["Essai"]) {
        std::thread::sleep(Duration::from_millis(400));
        return d.lire("outils.json");
    }
    let (mut v, spotify) = std::thread::scope(|s| {
        let spotify = s.spawn(|| crate::spotify::lire(&crate::spotify::Lieux::ici()));
        (trouver(&catalogue(d), &pc::installes(), &racines(), Duration::from_secs(8)), spotify.join().unwrap_or_default())
    });
    if !spotify.is_null() {
        v.insert("Spicetify".into(), spotify);
    }
    let v = Value::Object(v);
    let _ = d.ecrire("outils.json", &v);
    v
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::donnees::psd1;
    /// Le vrai catalogue de la 1.11.3, posé à côté des sources. `Null` : il n'y est pas, les essais qui s'en servent ne disent rien.
    pub fn vrai_catalogue() -> Value {
        ["../donnees/fr", "../MODE JEU", "../.."].iter().map(|d| Path::new(env!("CARGO_MANIFEST_DIR")).join(d).join("Application/Outils.psd1")).find(|f| f.is_file()).map_or(Value::Null, |f| lire_psd1(&f))
    }
    #[test]
    fn exe_du_registre() {
        let e = |s: &str| exe_de(s).map(|p| p.display().to_string()).unwrap_or_default();
        assert_eq!(e("\"C:\\A b\\Unins.exe\" /S"), "C:\\A b\\Unins.exe");
        assert_eq!(e("C:\\A b\\x.EXE,0"), "C:\\A b\\x.EXE");
        assert_eq!((e("MsiExec.exe /X{1}"), e("C:\\x\\y.ico"), e("\"C:\\a\" \"C:\\b.exe\"")), (String::new(), String::new(), String::new()));
    }
    #[test]
    fn copies_rangees() {
        let t = std::env::temp_dir().join(format!("opti-outils-{}", std::process::id()));
        let poser = |f: &str, jours: u64| {
            let f = t.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, "x").unwrap();
            std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(jours * 86400)).unwrap();
            f
        };
        let neuf = poser("bureau\\Neuf\\Autoruns64.exe", 1);
        poser("bureau\\Neuf\\Autoruns.exe", 1);
        poser("bureau\\Neuf\\autorunsc64.exe", 1);
        let vieux = poser("bureau\\Vieux\\Autoruns.exe", 900);
        let geek = poser("bureau\\geek (1).exe", 3);
        poser("bureau\\a\\b\\c\\d\\e\\geek.exe", 3);
        poser("bureau\\node_modules\\geek.exe", 3);
        let installe = poser("programmes\\HWiNFO64.exe", 5);
        let winget = poser("WinGet\\Packages\\OCBase\\OCCT.exe", 5);
        let c = psd1("@{ Categories = @( @{ Nom = 'x'; Outils = @( @{ Cle = 'HWiNFO'; Motif = '^HWiNFO'; Fichier = '^HWiNFO.*\\.exe$' }; @{ Cle = 'Occt'; Motif = '^OCCT'; Fichier = '^OCCT.*\\.exe$' }; @{ Cle = 'Geek'; Fichier = '^geek(64)?( \\(\\d+\\))?\\.exe$' }; @{ Cle = 'Autoruns'; Fichier = '^autoruns(?!c(64)?a?\\.exe$|64a\\.exe$).*\\.exe$' }; @{ Cle = 'Revo'; Nom = 'sans programme' } ) } ) }");
        let p = [Installe { nom: "HWiNFO® 64".into(), version: "8.48".into(), icone: format!("{},0", installe.display()), ..Default::default() }, Installe { nom: "OCCT".into(), version: "14".into(), dossier: winget.parent().unwrap().display().to_string(), ..Default::default() }, Installe { nom: "HWiNFO perdu".into(), version: "1".into(), ..Default::default() }];
        let r = trouver(&c, &p, &[t.join("bureau"), t.join("bureau")], Duration::from_secs(8));
        std::fs::remove_dir_all(&t).unwrap();
        let f = |k: &str| liste(&r[k]).into_iter().map(|c| mot(&c["Fichier"])).collect::<Vec<_>>();
        assert_eq!(f("HWiNFO"), [installe.display().to_string(), String::new()], "l'autre est installé, sans programme connu");
        assert_eq!((mot(&r["HWiNFO"][0]["Version"]), vrai(&r["HWiNFO"][0]["Installe"])), ("8.48".into(), true));
        assert_eq!((f("Occt").len(), vrai(&r["Occt"][0]["Installe"])), (1, false), "rangé par winget");
        assert_eq!(f("Geek"), [geek.display().to_string()], "trop profond, ou dans un dossier de code : ignoré");
        assert_eq!(f("Autoruns"), [neuf.display().to_string(), vieux.display().to_string()], "un par dossier, le 64 bits, le plus récent d'abord");
        assert!(r.get("Revo").is_none());
    }
}
