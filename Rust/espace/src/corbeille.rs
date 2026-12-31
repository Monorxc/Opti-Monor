//! Le seul effacement permis : la Corbeille de Windows, d'où tout peut revenir. Jamais d'effacement définitif.
//!
//! Trois barrières, l'une après l'autre :
//! 1. `Garde::refuse` : ce qu'on ne jette pas (Windows, les programmes et les jeux installés, les racines, les profils), d'après le vrai chemin, jonctions et noms courts compris.
//! 2. `Garde::examiner` : ce qu'il contient à l'instant, et ce que la Corbeille du disque peut encore prendre. Absente, coupée, trop petite, trop pleine ou inconnue, c'est non : Windows, lui, effacerait pour de bon.
//! 3. Pendant l'opération : Windows annonce ce qu'il va faire de l'objet. S'il ne dit pas « Corbeille », tout est arrêté avant d'y toucher.
//!
//! `jeter` refait les trois, sans rien croire de ce qui a été vu avant la question.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refus {
    /// « C:\ »
    Racine,
    /// Windows, et ce qui lui sert.
    Systeme,
    /// Un programme installé : il se désinstalle, il ne se jette pas.
    Programmes,
    /// Le dossier d'une personne, ou un de ceux que Windows y range.
    Profil,
    /// Ce que celui qui s'en sert a demandé de garder.
    Protege,
    /// Une jonction ou un lien.
    Lien,
    /// Son contenu est sur Internet.
    EnLigne,
    /// Un dossier, dont une partie n'est que sur Internet : Windows irait la chercher, ou l'effacerait pour de bon.
    ContientEnLigne,
    /// Un dossier partagé avec Internet (OneDrive...), ou un qui en contient un. Ce qui est dedans peut se jeter : `Contenu::partage` dit d'avertir avant.
    Synchronise,
    /// Windows ne laisse pas voir tout ce qu'il contient : sa taille n'est pas sûre.
    Cache,
    /// Il n'est plus là, ou Windows ne laisse pas le voir.
    Introuvable,
    /// Clé USB, disque réseau, ou Corbeille coupée : Windows l'effacerait pour de bon.
    SansCorbeille,
    /// Plus gros que la Corbeille : Windows l'effacerait pour de bon.
    TropGros,
    /// Avec ce qu'elle contient déjà, la Corbeille déborderait : Windows en effacerait une partie pour de bon.
    Pleine,
    /// Windows ne dit pas combien cette Corbeille peut contenir.
    LimiteInconnue,
    /// Le chemin est trop long pour la Corbeille.
    TropLong,
    /// Il n'est plus à sa place, et Windows ne l'a pas dit dans la Corbeille.
    Parti,
    /// Arrêté avant la fin par celui qui l'a demandé. Rien n'a été touché.
    Arrete,
    /// Windows a dit non : ouvert dans un programme, ou réservé à l'administrateur.
    Windows(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Portee {
    /// Lui et tout ce qu'il contient.
    Tout,
    /// Lui seulement.
    Lui,
}
/// Ce qui ne se jette pas sur ce PC.
#[derive(Clone, Debug, Default)]
pub struct Garde {
    v: Vec<(String, Portee, Refus)>,
    /// Les dossiers des personnes de ce PC.
    profils: Vec<String>,
    /// Ceux qui sont gardés pareils sur Internet.
    partages: Vec<String>,
}
/// Dans un profil : ces dossiers eux-mêmes, pas ce qu'ils contiennent.
const DU_PROFIL: [&str; 18] = ["AppData", "AppData\\Local", "AppData\\LocalLow", "AppData\\Roaming", "AppData\\Local\\Temp", "Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos", "Favorites", "Contacts", "Links", "Searches", "Saved Games", "3D Objects", "OneDrive"];
/// Dans un profil : ce qui sert à Windows, avec tout ce qu'il contient.
const DU_SYSTEME: [&str; 4] = ["AppData\\Local\\Microsoft", "AppData\\Local\\Packages", "AppData\\Local\\Package Cache", "AppData\\Roaming\\Microsoft"];
/// À la racine de n'importe quel disque : un autre Windows peut y être installé.
const A_LA_RACINE: [&str; 18] = ["windows", "windows.old", "programdata", "system volume information", "recovery", "boot", "efi", "perflogs", "msocache", "config.msi", "documents and settings", "windowsapps", "wpsystem", "wudownloadcache", "deliveryoptimization", "bootmgr", "bootnxt", "inetpub"];

fn connu(id: &GUID) -> Option<String> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}
fn registre(racine: HKEY, chemin: &str, nom: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(racine, &HSTRING::from(chemin), &HSTRING::from(nom), RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut n)).is_ok().then_some(v) }
}
/// Un texte du registre. Windows y remplace lui-même « %ProgramFiles% ».
fn texte(racine: HKEY, chemin: &str, nom: &str) -> Option<String> {
    let (mut o, mut n) = (vec![0u16; 4096], 8192u32);
    unsafe { RegGetValueW(racine, &HSTRING::from(chemin), &HSTRING::from(nom), RRF_RT_REG_SZ, None, Some(o.as_mut_ptr().cast()), Some(&mut n)).is_ok().then(|| lu(&o)).filter(|s| !s.is_empty()) }
}
fn lu(o: &[u16]) -> String {
    String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(o.len())])
}
/// Une clé du registre, refermée toute seule.
struct Cle(HKEY);
impl Cle {
    fn ouvrir(racine: HKEY, chemin: &str) -> Option<Cle> {
        let mut k = HKEY::default();
        unsafe { RegOpenKeyExW(racine, &HSTRING::from(chemin), None, KEY_READ, &mut k).is_ok().then_some(Cle(k)) }
    }
}
impl Drop for Cle {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
/// Le chemin de chaque clé sous celle-ci.
fn sous_cles(racine: HKEY, chemin: &str) -> Vec<String> {
    let Some(k) = Cle::ouvrir(racine, chemin) else { return vec![] };
    (0..).map_while(|i| {
        let (mut nom, mut n) = ([0u16; 256], 256u32);
        unsafe { RegEnumKeyExW(k.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None).is_ok().then(|| format!("{chemin}\\{}", lu(&nom))) }
    }).collect()
}
/// Le nom de chaque valeur de cette clé.
fn noms(racine: HKEY, chemin: &str) -> Vec<String> {
    let Some(k) = Cle::ouvrir(racine, chemin) else { return vec![] };
    (0..).map_while(|i| {
        let (mut nom, mut n) = (vec![0u16; 1024], 1024u32);
        unsafe { RegEnumValueW(k.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None).is_ok().then(|| lu(&nom)) }
    }).collect()
}
const PROFILS: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ProfileList";
/// Le dossier de chaque personne de ce PC : ils ne sont pas toujours dans « C:\Users ».
fn profils() -> Vec<String> {
    sous_cles(HKEY_LOCAL_MACHINE, PROFILS).iter().filter_map(|k| texte(HKEY_LOCAL_MACHINE, k, "ProfileImagePath")).collect()
}
/// Les dossiers que Windows ou un programme garde pareils sur Internet : OneDrive, personnel ou de travail, où qu'il ait été mis, et les autres (iCloud, Dropbox...).
fn synchronises() -> Vec<String> {
    let mut v: Vec<String> = sous_cles(HKEY_CURRENT_USER, "Software\\Microsoft\\OneDrive\\Accounts").iter().filter_map(|k| texte(HKEY_CURRENT_USER, k, "UserFolder")).collect();
    v.extend(sous_cles(HKEY_CURRENT_USER, "Software\\SyncEngines\\Providers\\OneDrive").iter().filter_map(|k| texte(HKEY_CURRENT_USER, k, "MountPoint")));
    for k in sous_cles(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\SyncRootManager") {
        let k = format!("{k}\\UserSyncRoots");
        v.extend(noms(HKEY_LOCAL_MACHINE, &k).iter().filter_map(|n| texte(HKEY_LOCAL_MACHINE, &k, n)));
    }
    v.extend(["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(|n| std::env::var(n).ok()));
    v.extend(connu(&FOLDERID_SkyDrive));
    v
}
/// Un petit fichier de réglages d'un autre programme.
fn petit(chemin: &str) -> Option<Vec<u8>> {
    std::fs::metadata(chemin).ok().filter(|m| m.len() <= 4 << 20)?;
    std::fs::read(chemin).ok()
}
/// Chaque texte rangé sous ce nom : `"path"  "D:\\Jeux"` (Steam) ou `"InstallLocation": "D:\\Jeux"` (Epic). Les deux doublent les barres.
fn rangees(o: &[u8], nom: &str) -> Vec<String> {
    let s = String::from_utf8_lossy(o);
    let nom = format!("\"{nom}\"");
    s.match_indices(&nom).filter_map(|(i, _)| {
        let suite = s[i + nom.len()..].trim_start().trim_start_matches(':').trim_start().strip_prefix('"')?;
        let (mut v, mut c) = (String::new(), suite.chars());
        loop {
            match c.next()? {
                '"' => return Some(v),
                '\\' => match c.next()? {
                    'u' => v.push(char::from_u32(u32::from_str_radix(&c.by_ref().take(4).collect::<String>(), 16).ok()?)?),
                    x => v.push(x),
                },
                x => v.push(x),
            }
        }
    }).collect()
}
/// Les jeux Xbox d'un disque : un petit fichier à sa racine dit où ils sont. « RGBX », combien, puis des chemins.
fn xbox(o: &[u8]) -> Vec<String> {
    if o.get(..4) != Some(b"RGBX") {
        return vec![];
    }
    let u: Vec<u16> = o.get(8..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    u.split(|c| *c == 0).filter(|m| !m.is_empty()).map(String::from_utf16_lossy).collect()
}
/// Où sont les bibliothèques de jeux et les programmes de ce PC, d'après ceux qui les ont installés.
struct Installes {
    /// Gardés même s'ils contiennent un dossier de la personne : Steam et Xbox savent ce qu'ils disent.
    surs: Vec<String>,
    /// Dits par chaque programme, qui se trompe parfois.
    dits: Vec<Dit>,
}
#[derive(Clone, Debug, Default)]
struct Dit {
    dossier: String,
    /// Comment il s'appelle.
    nom: Option<String>,
    /// Un de ses fichiers : son icône, ou ce qui le désinstalle.
    fichier: Option<String>,
    /// Dit par la boutique qui l'a installé : c'est le sien, même s'il s'appelle « Jeux ».
    exact: bool,
}
impl Dit {
    fn seul(dossier: String) -> Dit {
        Dit { dossier, exact: true, ..Default::default() }
    }
}
/// Des dossiers où l'on range plusieurs programmes. En minuscules.
const GENERAUX: [&str; 32] = ["jeu", "jeux", "mes jeux", "game", "games", "my games", "pc games", "jeux pc", "programme", "programmes", "mes programmes", "program", "programs", "logiciel", "logiciels", "mes logiciels", "software", "softwares", "app", "apps", "applis", "applications", "outils", "tools", "portable", "portables", "portableapps", "emulateurs", "emulators", "epic games", "gog games", "ea games"];
/// « "D:\\Jeux\\" » ou « D:/Jeux » : « D:\\Jeux ». Ni un disque entier, ni un chemin qui n'en est pas un.
fn net(chemin: &str) -> Option<String> {
    let c = chemin.trim().trim_matches('"').replace('/', "\\");
    let c = c.trim_end_matches('\\');
    matches!(c.as_bytes(), [l, b':', b'\\', _, ..] if l.is_ascii_alphabetic()).then(|| c.to_string())
}
/// Où est vraiment ce programme, et le dossier général où il a été rangé. `autres` : les dossiers de tous les programmes, en minuscules.
fn vrai_dossier(d: &Dit, autres: &[String]) -> Option<(Option<String>, Option<String>)> {
    let c = net(&d.dossier)?;
    if d.exact {
        return Some((Some(c), None));
    }
    let bas = c.to_lowercase();
    let simple = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let dernier = c.rsplit('\\').next().unwrap_or_default();
    let porte_son_nom = d.nom.as_ref().is_some_and(|n| simple(dernier).len() > 2 && (simple(n).contains(&simple(dernier)) || simple(dernier).contains(&simple(n)) && simple(n).len() > 2));
    // Ce qui, dans ce dossier, mène à son fichier : « D:\\Jeux\\Un\\bin\\un.exe » donne « D:\\Jeux\\Un ».
    let dessous = d.fichier.as_ref().and_then(|f| net(f)).filter(|f| sous(&f.to_lowercase(), &bas)).and_then(|f| {
        let suite = f.get(c.len() + 1..)?;
        let premier = suite.split('\\').next()?;
        Some((format!("{c}\\{premier}"), suite.contains('\\')))
    });
    if GENERAUX.contains(&dernier.to_lowercase().as_str()) {
        return Some((dessous.map(|x| x.0), Some(c)));
    }
    // Un nom ordinaire, mais d'autres programmes y sont aussi, et le sien est dans un sous-dossier.
    match dessous {
        Some((x, true)) if !porte_son_nom && autres.iter().any(|a| sous(a, &bas) && !sous(a, &x.to_lowercase()) && *a != x.to_lowercase()) => Some((Some(x), Some(c))),
        _ => Some((Some(c), None)),
    }
}
fn installes() -> Installes {
    let (mut surs, mut dits) = (vec![], vec![]);
    let (moi, pc) = (HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE);
    // Steam : lui-même, puis chaque dossier de jeux.
    for s in [texte(moi, "Software\\Valve\\Steam", "SteamPath"), texte(pc, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath")].into_iter().flatten() {
        let liste = ["steamapps", "config"].iter().filter_map(|d| petit(&format!("{s}\\{d}\\libraryfolders.vdf"))).flat_map(|o| rangees(&o, "path"));
        surs.extend(liste.chain([s.clone()]).map(|d| format!("{}\\steamapps", d.trim_end_matches(['\\', '/']))));
        dits.push(Dit::seul(s));
    }
    // Epic.
    if let Some(d) = connu(&FOLDERID_ProgramData) {
        let jeux = std::fs::read_dir(format!("{d}\\Epic\\EpicGamesLauncher\\Data\\Manifests")).into_iter().flatten().flatten().map(|f| f.path().display().to_string()).filter(|f| f.to_lowercase().ends_with(".item"));
        for f in jeux.chain([format!("{d}\\Epic\\UnrealEngineLauncher\\LauncherInstalled.dat")]) {
            dits.extend(petit(&f).iter().flat_map(|o| rangees(o, "InstallLocation")).map(Dit::seul));
        }
    }
    // Xbox : un petit fichier à la racine de chaque disque.
    for l in b'A'..=b'Z' {
        let r = format!("{}:\\", l as char);
        if unsafe { GetDriveTypeW(&HSTRING::from(r.as_str())) } == FIXE {
            surs.extend(petit(&format!("{r}.GamingRoot")).iter().flat_map(|o| xbox(o)).map(|d| if d.get(1..2) == Some(":") { d } else { format!("{r}{}", d.trim_start_matches('\\')) }));
        }
    }
    // GOG, Ubisoft et EA, un par un.
    for (cle, nom) in [("GOG.com\\Games", "path"), ("Ubisoft\\Launcher\\Installs", "InstallDir"), ("EA Games", "Install Dir"), ("Electronic Arts", "Install Dir")] {
        for v in ["SOFTWARE\\WOW6432Node", "SOFTWARE"] {
            dits.extend(sous_cles(pc, &format!("{v}\\{cle}")).iter().filter_map(|k| texte(pc, k, nom)).map(Dit::seul));
        }
    }
    // Tout ce que « Applications installées » connaît.
    for (r, v) in [(pc, "SOFTWARE"), (pc, "SOFTWARE\\WOW6432Node"), (moi, "Software")] {
        for k in sous_cles(r, &format!("{v}\\Microsoft\\Windows\\CurrentVersion\\Uninstall")) {
            let fichier = texte(r, &k, "DisplayIcon").and_then(|i| fichier_dit(&i)).or_else(|| texte(r, &k, "UninstallString").and_then(|i| fichier_dit(&i)));
            // Sans endroit écrit, son icône est presque toujours dans son dossier.
            let dossier = texte(r, &k, "InstallLocation").or_else(|| Some(texte(r, &k, "DisplayIcon").and_then(|i| fichier_dit(&i))?.rsplit_once('\\')?.0.to_string()));
            dits.extend(dossier.map(|dossier| Dit { dossier, nom: texte(r, &k, "DisplayName"), fichier, exact: false }));
        }
    }
    Installes { surs, dits }
}
/// « "C:\Jeu\jeu.exe",0 » ou « C:\Jeu\unins.exe /S » : le fichier seul.
fn fichier_dit(i: &str) -> Option<String> {
    let i = i.trim();
    let f = match i.strip_prefix('"') {
        Some(x) => x.split('"').next().unwrap_or_default(),
        None => match i.to_ascii_lowercase().find(".exe ") {
            Some(n) => &i[..n + 4],
            None => i.rsplit_once(',').filter(|x| x.1.trim().parse::<i32>().is_ok()).map_or(i, |x| x.0),
        },
    };
    net(f)
}
/// `a` est-il dans `b` ? Les deux en minuscules, sans barre à la fin.
fn sous(a: &str, b: &str) -> bool {
    a.len() > b.len() && a.starts_with(b) && a.as_bytes()[b.len()] == b'\\'
}
impl Garde {
    /// Ce que Windows dit de ce PC.
    pub fn new() -> Garde {
        let mut g = Garde::default();
        for (id, refus) in [(&FOLDERID_Windows, Refus::Systeme), (&FOLDERID_ProgramData, Refus::Systeme), (&FOLDERID_ProgramFiles, Refus::Programmes), (&FOLDERID_ProgramFilesX86, Refus::Programmes)] {
            if let Some(c) = connu(id) {
                g.mettre(&c, Portee::Tout, refus);
            }
        }
        let moi = connu(&FOLDERID_Profile);
        let tous = connu(&FOLDERID_Public);
        for p in profils() {
            g.profils.push(p.trim_end_matches('\\').to_lowercase());
            let a_moi = moi.as_ref().is_some_and(|m| m.eq_ignore_ascii_case(&p));
            // Le dossier d'une autre personne : rien n'y est jeté d'ici.
            g.mettre(&p, if a_moi { Portee::Lui } else { Portee::Tout }, Refus::Profil);
        }
        for p in [moi, tous].into_iter().flatten() {
            g.profil(&p);
        }
        // Où qu'ils aient été déplacés.
        for id in A_LA_PERSONNE {
            if let Some(c) = connu(id) {
                g.mettre(&c, Portee::Lui, Refus::Profil);
            }
        }
        for c in synchronises() {
            g.synchronise(&c);
        }
        let x = installes();
        for c in x.surs {
            g.mettre(&c.replace('/', "\\"), Portee::Tout, Refus::Programmes);
        }
        g.programmes(&x.dits);
        g
    }
    /// Les dossiers des programmes, tels qu'ils les disent. Rangé dans un dossier général (« D:\Jeux »), un programme ne garde que le sien.
    fn programmes(&mut self, v: &[Dit]) {
        let autres: Vec<String> = v.iter().filter_map(|d| net(&d.dossier)).map(|c| c.to_lowercase()).collect();
        for (tout, lui) in v.iter().filter_map(|d| vrai_dossier(d, &autres)) {
            for (c, portee) in [(tout, Portee::Tout), (lui, Portee::Lui)] {
                if let Some(c) = c {
                    self.programme(&c, portee);
                }
            }
        }
    }
    /// Un programme qui se dit installé dans tout « Téléchargements », ou plus haut encore, se trompe : il ne garde rien.
    fn programme(&mut self, c: &str, portee: Portee) {
        let bas = c.to_lowercase();
        let sien = |x: &(String, Portee, Refus)| x.1 == Portee::Lui && x.2 == Refus::Profil && (x.0 == bas || sous(&x.0, &bas));
        if !self.v.iter().any(sien) {
            self.mettre(c, portee, Refus::Programmes);
        }
    }
    /// Un dossier partagé avec Internet : lui-même ne se jette pas, et ce qu'il contient avec un avertissement. Un disque entier, ou un dossier qui contiendrait celui d'une personne, est une erreur de celui qui l'a dit.
    /// « Documents » peut y être : Windows sait l'y mettre lui-même.
    fn synchronise(&mut self, chemin: &str) {
        let Some(c) = net(chemin) else { return };
        let bas = c.to_lowercase();
        if self.profils.iter().any(|p| *p == bas || sous(p, &bas)) {
            return;
        }
        self.mettre(&c, Portee::Lui, Refus::Synchronise);
        let vrai = vrai_chemin(&c).map(|x| x.0.to_lowercase());
        for c in [Some(bas), vrai].into_iter().flatten().filter(|c| c.len() > 3) {
            if !self.partages.contains(&c) {
                self.partages.push(c);
            }
        }
    }
    /// Est-ce gardé pareil sur Internet ? Le retirer d'ici le retire aussi du compte et des autres appareils.
    pub fn partage(&self, chemin: &str) -> bool {
        let c = chemin.trim_end_matches('\\').to_lowercase();
        let v: Vec<&str> = c.split('\\').collect();
        v.len() > 4 && v[1] == "users" && v[3].starts_with("onedrive") || self.partages.iter().any(|p| sous(&c, p))
    }
    fn profil(&mut self, p: &str) {
        self.mettre(p, Portee::Lui, Refus::Profil);
        for d in DU_PROFIL {
            self.mettre(&format!("{p}\\{d}"), Portee::Lui, Refus::Profil);
        }
        for d in DU_SYSTEME {
            self.mettre(&format!("{p}\\{d}"), Portee::Tout, Refus::Systeme);
        }
        self.mettre(&format!("{p}\\AppData\\Local\\Programs"), Portee::Tout, Refus::Programmes);
    }
    fn mettre(&mut self, chemin: &str, portee: Portee, refus: Refus) {
        // Un dossier déplacé par une jonction est gardé sous ses deux noms.
        let vrai = vrai_chemin(chemin).map(|x| x.0).filter(|v| !v.eq_ignore_ascii_case(chemin));
        for c in [Some(chemin.to_string()), vrai].into_iter().flatten() {
            let c = c.trim_end_matches('\\').to_lowercase();
            if !c.is_empty() && !self.v.iter().any(|x| x.0 == c && (x.1 == portee || x.1 == Portee::Tout)) {
                self.v.push((c, portee, refus.clone()));
            }
        }
    }
    /// Garde aussi ce dossier, et tout ce qu'il contient : par exemple celui du programme lui-même.
    pub fn aussi(mut self, chemin: &str) -> Garde {
        self.mettre(chemin, Portee::Tout, Refus::Protege);
        self
    }
    /// La règle seule, sur un vrai chemin : le disque n'est pas regardé.
    fn regle(&self, chemin: &str) -> Option<Refus> {
        let c = chemin.trim_end_matches('\\').to_lowercase();
        let v: Vec<&str> = c.split('\\').collect();
        if v[0].len() != 2 || !v[0].ends_with(':') {
            return Some(Refus::SansCorbeille);
        }
        let Some(premier) = v.get(1) else { return Some(Refus::Racine) };
        // Un nom que Windows lirait autrement qu'il n'est écrit.
        if v.iter().skip(1).any(|m| m.is_empty() || m.ends_with(['.', ' ']) || m.contains([':', '/', '*', '?', '"', '<', '>', '|'])) {
            return Some(Refus::Introuvable);
        }
        // Les jeux de Steam et de Xbox, même si leur programme n'est plus là pour le dire.
        if premier.starts_with("program files") || *premier == "xboxgames" || v.contains(&"steamapps") {
            return Some(Refus::Programmes);
        }
        if A_LA_RACINE.contains(premier) || premier.starts_with('$') || (v.len() == 2 && (premier.ends_with(".sys") || *premier == "users")) {
            return Some(Refus::Systeme);
        }
        if *premier == "users" && v.len() == 4 && (v[3].starts_with("ntuser.") || v[3].starts_with("onedrive")) {
            return Some(if v[3].starts_with("onedrive") { Refus::Synchronise } else { Refus::Profil });
        }
        for (p, portee, refus) in &self.v {
            // Lui, ce qu'il contient, ou un dossier qui le contient.
            if c == *p || (*portee == Portee::Tout && sous(&c, p)) || sous(p, &c) {
                return Some(refus.clone());
            }
        }
        None
    }
    /// Est-ce une chose qu'on ne jette pas ? `None` : non, mais ce qu'il contient n'a pas été regardé.
    pub fn refuse(&self, chemin: &str) -> Option<Refus> {
        self.objet(chemin).err()
    }
    /// Son vrai chemin, et si c'est un dossier.
    fn objet(&self, chemin: &str) -> std::result::Result<(String, bool), Refus> {
        let non = |r: Option<Refus>| r.map_or(Ok(()), Err);
        // D'abord tel qu'il est écrit, même s'il n'existe pas.
        non(self.regle(chemin))?;
        let (vrai, attributs, marque) = vrai_chemin(chemin).ok_or(Refus::Introuvable)?;
        non(self.regle(&vrai))?;
        if attributs & FILE_ATTRIBUTE_SYSTEM.0 != 0 {
            return Err(Refus::Systeme);
        }
        match crate::lire::genre(attributs, marque).1 {
            crate::arbre::LIEN => return Err(Refus::Lien),
            crate::arbre::EN_LIGNE => return Err(Refus::EnLigne),
            _ => {}
        }
        if vrai.encode_utf16().count() >= 259 {
            return Err(Refus::TropLong);
        }
        Ok((vrai, attributs & FILE_ATTRIBUTE_DIRECTORY.0 != 0))
    }
    /// Peut-il aller à la Corbeille, et combien pèse-t-il à l'instant ? Tout est relu sur le disque : rien de ce qui a été vu avant n'est cru. Rien n'est touché.
    pub fn examiner(&self, chemin: &str, arret: &Arc<AtomicBool>) -> std::result::Result<Contenu, Refus> {
        self.examiner_avec(chemin, arret, &poubelle)
    }
    fn examiner_avec(&self, chemin: &str, arret: &Arc<AtomicBool>, poubelle: &dyn Fn(&str) -> std::result::Result<Poubelle, Refus>) -> std::result::Result<Contenu, Refus> {
        let (vrai, dossier) = self.objet(chemin)?;
        // Avant de tout compter : sans Corbeille, c'est déjà non.
        let p = poubelle(&vrai)?;
        let (c, pese) = if dossier {
            let l = crate::Lecture::avec(&vrai, arret.clone());
            let a = l.faire().ok_or(Refus::Arrete)?;
            if a.en_ligne() > 0 {
                return Err(Refus::ContientEnLigne);
            }
            if a.fermes() > 0 {
                return Err(Refus::Cache);
            }
            let (taille, fichiers) = a.compte();
            (Contenu { taille, fichiers, partage: false }, l.contenu())
        } else {
            let (taille, pese) = crate::lire::un_fichier(&vrai).ok_or(Refus::Introuvable)?;
            (Contenu { taille, fichiers: 1, partage: false }, pese)
        };
        let c = Contenu { partage: self.partage(chemin) || self.partage(&vrai), ..c };
        p.refuse(pese.max(c.taille)).map_or(Ok(c), Err)
    }
}
/// Ce qui partirait à la Corbeille.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contenu {
    /// La place prise sur le disque.
    pub taille: u64,
    pub fichiers: u32,
    /// Gardé pareil sur Internet : il partira aussi du compte et des autres appareils.
    pub partage: bool,
}
/// Les dossiers que Windows range pour la personne, et que ses propriétés permettent de déplacer sur un autre disque.
const A_LA_PERSONNE: [&GUID; 24] = [
    &FOLDERID_UserProfiles, &FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_Downloads, &FOLDERID_Pictures, &FOLDERID_Music, &FOLDERID_Videos, &FOLDERID_LocalAppData, &FOLDERID_LocalAppDataLow, &FOLDERID_RoamingAppData,
    &FOLDERID_SavedGames, &FOLDERID_Contacts, &FOLDERID_Links, &FOLDERID_SavedSearches, &FOLDERID_Favorites, &FOLDERID_CameraRoll, &FOLDERID_SavedPictures, &FOLDERID_Screenshots, &FOLDERID_Playlists, &FOLDERID_PublicDocuments, &FOLDERID_PublicDownloads, &FOLDERID_PublicPictures, &FOLDERID_PublicMusic, &FOLDERID_PublicVideos,
];
/// Le chemin que Windows suit vraiment, avec les attributs et la marque de l'objet lui-même. Une jonction en chemin est suivie ; au bout, non.
fn vrai_chemin(chemin: &str) -> Option<(String, u32, u32)> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(format!("\\\\?\\{chemin}")), FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None).ok()?;
        let h = Owned::new(h);
        let mut i = FILE_ATTRIBUTE_TAG_INFO::default();
        if let Err(e) = GetFileInformationByHandleEx(*h, FileAttributeTagInfo, (&raw mut i).cast(), size_of_val(&i) as u32) {
            // Une clé en FAT ou exFAT ne connaît pas les marques, et refuse la question : ses attributs suffisent.
            if ![ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, ERROR_INVALID_FUNCTION].iter().any(|x| x.to_hresult() == e.code()) {
                return None;
            }
            let mut b = BY_HANDLE_FILE_INFORMATION::default();
            GetFileInformationByHandle(*h, &mut b).ok()?;
            i.FileAttributes = b.dwFileAttributes;
        }
        let mut o = vec![0u16; 32768];
        let n = GetFinalPathNameByHandleW(*h, &mut o, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) as usize;
        let s = String::from_utf16(o.get(..n).filter(|_| n > 0)?).ok()?;
        Some((s.strip_prefix("\\\\?\\")?.to_string(), i.FileAttributes, i.ReparseTag))
    }
}
const CORBEILLE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\";
const REGLES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";
/// DRIVE_FIXED : un disque qui reste branché. Un disque USB en fait partie, pas une clé.
const FIXE: u32 = 3;
/// La Corbeille d'un disque : ce qu'elle peut contenir, et ce qu'elle contient. En octets ; `None` : Windows ne le dit pas.
#[derive(Clone, Copy, Debug, Default)]
struct Poubelle {
    limite: Option<u64>,
    dedans: Option<u64>,
}
impl Poubelle {
    /// Trop pleine, Windows fait de la place en effaçant pour de bon ce qui y est depuis le plus longtemps.
    fn refuse(&self, pese: u64) -> Option<Refus> {
        match (self.limite, self.dedans) {
            (Some(l), _) if pese > l => Some(Refus::TropGros),
            (Some(l), Some(d)) => (pese.saturating_add(d) > l).then_some(Refus::Pleine),
            _ => Some(Refus::LimiteInconnue),
        }
    }
}
/// Celle du disque où est ce chemin. Elle est seulement regardée.
fn poubelle(vrai: &str) -> std::result::Result<Poubelle, Refus> {
    let non = Err(Refus::SansCorbeille);
    let mut o = [0u16; 512];
    let volume = unsafe {
        if GetVolumePathNameW(&HSTRING::from(vrai), &mut o).is_err() || GetDriveTypeW(PCWSTR(o.as_ptr())) != FIXE {
            return non;
        }
        let mut v = [0u16; 64];
        if GetVolumeNameForVolumeMountPointW(PCWSTR(o.as_ptr()), &mut v).is_err() {
            return non;
        }
        lu(&v)
    };
    let numero = volume.trim_start_matches("\\\\?\\Volume").trim_end_matches('\\').to_string();
    let cle = format!("{CORBEILLE}{numero}");
    let coupee = |r, c: &str, n: &str| registre(r, c, n).is_some_and(|v| v != 0);
    if coupee(HKEY_CURRENT_USER, REGLES, "NoRecycleFiles") || coupee(HKEY_LOCAL_MACHINE, REGLES, "NoRecycleFiles") || coupee(HKEY_CURRENT_USER, &cle, "NukeOnDelete") {
        return non;
    }
    // En mégaoctets. Absent : Windows choisit lui-même sans le dire, et rien ne prouve que ceci y tiendrait.
    let mut limite = registre(HKEY_CURRENT_USER, &cle, "MaxCapacity").map(|m| (m as u64) << 20);
    // Une entreprise peut imposer une part du disque.
    if let Some(p) = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().filter_map(|r| registre(*r, REGLES, "RecycleBinSize")).min() {
        let total = crate::lire::place(&lu(&o)).map_or(0, |x| x.2);
        limite = limite.map(|l| l.min(total / 100 * p.min(100) as u64));
    }
    let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    let dedans = unsafe { SHQueryRecycleBinW(PCWSTR(o.as_ptr()), &mut i).is_ok() }.then_some(i.i64Size).and_then(|n| u64::try_from(n).ok());
    Ok(Poubelle { limite, dedans })
}

/// La Corbeille qui recevrait ce chemin, pour en peser plusieurs à la fois : ensemble, ils peuvent la faire déborder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reste {
    /// Le disque : les éléments d'un même disque vont dans la même.
    pub disque: String,
    pub limite: Option<u64>,
    pub dedans: Option<u64>,
}
pub fn reste(chemin: &str) -> std::result::Result<Reste, Refus> {
    let vrai = vrai_chemin(chemin).ok_or(Refus::Introuvable)?.0;
    let p = poubelle(&vrai)?;
    let mut o = [0u16; 512];
    unsafe { GetVolumePathNameW(&HSTRING::from(&vrai), &mut o) }.map_err(|_| Refus::SansCorbeille)?;
    Ok(Reste { disque: lu(&o).to_lowercase(), limite: p.limite, dedans: p.dedans })
}

/// Écoute ce que Windows s'apprête à faire, et l'arrête s'il n'a pas l'intention de passer par la Corbeille.
#[implement(IFileOperationProgressSink)]
struct Veille {
    /// Windows voulait effacer pour de bon.
    definitif: Arc<AtomicBool>,
    /// Il est dans la Corbeille.
    range: Arc<AtomicBool>,
}
impl IFileOperationProgressSink_Impl for Veille_Impl {
    fn PreDeleteItem(&self, dwflags: u32, _: Ref<IShellItem>) -> Result<()> {
        if dwflags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.definitif.store(true, Ordering::Relaxed);
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, hr: HRESULT, neuf: Ref<IShellItem>) -> Result<()> {
        if hr.is_ok() && neuf.is_some() {
            self.range.store(true, Ordering::Relaxed);
        }
        Ok(())
    }
    // Rien d'autre n'est permis : cette opération ne sait que jeter.
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}
/// Ce que l'opération de Windows a donné.
#[derive(Clone, Debug)]
pub struct Issue {
    /// Windows voulait effacer pour de bon : arrêté.
    pub definitif: bool,
    /// Windows a dit l'avoir rangé dans la Corbeille.
    pub range: bool,
    /// Ce que l'opération a rendu : une erreur, ou si quelque chose l'a arrêtée.
    pub dit: std::result::Result<bool, Refus>,
}
/// Ce qui est vrai, une fois l'opération finie. C'est la Corbeille et le disque qui font foi, pas le « oui » de Windows.
fn verdict(x: Issue, encore_la: bool) -> std::result::Result<(), Refus> {
    match x {
        Issue { range: true, dit: Ok(false), .. } => Ok(()),
        Issue { range: true, .. } if !encore_la => Ok(()),
        _ if !encore_la => Err(Refus::Parti),
        Issue { definitif: true, .. } => Err(Refus::SansCorbeille),
        Issue { dit: Err(r), .. } => Err(r),
        _ => Err(Refus::Windows(String::new())),
    }
}
/// Met un fichier ou un dossier à la Corbeille, après avoir tout revérifié. `arret` : possible tant que le compte n'est pas fini ; ensuite, Windows va au bout. Aucune fenêtre de Windows ne s'ouvre : c'est à celui qui l'appelle d'avoir demandé avant.
pub fn jeter(garde: &Garde, chemin: &str, arret: &Arc<AtomicBool>) -> std::result::Result<(), Refus> {
    jeter_avec(garde, chemin, arret, &operation)
}
/// Pareil, avec une autre opération que celle de Windows : un essai peut ainsi vérifier tout le reste sans rien pouvoir effacer.
pub fn jeter_avec(garde: &Garde, chemin: &str, arret: &Arc<AtomicBool>, operation: &dyn Fn(&str) -> Issue) -> std::result::Result<(), Refus> {
    jeter_dans(garde, chemin, arret, &poubelle, operation)
}
fn jeter_dans(garde: &Garde, chemin: &str, arret: &Arc<AtomicBool>, poubelle: &dyn Fn(&str) -> std::result::Result<Poubelle, Refus>, operation: &dyn Fn(&str) -> Issue) -> std::result::Result<(), Refus> {
    garde.examiner_avec(chemin, arret, poubelle)?;
    if arret.load(Ordering::Relaxed) {
        return Err(Refus::Arrete);
    }
    let x = operation(chemin);
    verdict(x, !crate::lire::disparu(chemin))
}
/// L'opération de Windows elle-même, sans aucune question : seulement après `Garde::examiner`.
fn operation(chemin: &str) -> Issue {
    let chemin = chemin.to_string();
    // Un fil à part : cette partie de Windows veut le sien.
    std::thread::spawn(move || unsafe {
        let ouvert = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let r = passer(&chemin);
        if ouvert {
            CoUninitialize();
        }
        r
    }).join().unwrap_or(Issue { definitif: false, range: false, dit: Err(Refus::Windows(String::new())) })
}
fn dire(e: Error) -> Refus {
    match e.code() {
        COPYENGINE_E_RECYCLE_SIZE_TOO_BIG => Refus::TropGros,
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG => Refus::TropLong,
        COPYENGINE_E_RECYCLE_FORCE_NUKE | COPYENGINE_E_RECYCLE_BIN_NOT_FOUND | COPYENGINE_E_RECYCLE_UNKNOWN_ERROR => Refus::SansCorbeille,
        c => Refus::Windows(if e.message().trim().is_empty() { format!("0x{:08X}", c.0) } else { e.message().trim().trim_end_matches('.').to_string() }),
    }
}
unsafe fn passer(chemin: &str) -> Issue {
    let (definitif, range) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let r = (|| -> Result<bool> {
        let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // `RECYCLEONDELETE` : la Corbeille, demandée exprès. `EARLYFAILURE` : au premier refus, rien de plus.
        o.SetOperationFlags(FOF_NO_UI | FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
        let veille: IFileOperationProgressSink = Veille { definitif: definitif.clone(), range: range.clone() }.into();
        let objet: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(chemin), None)?;
        o.DeleteItem(&objet, &veille)?;
        o.PerformOperations()?;
        Ok(o.GetAnyOperationsAborted()?.as_bool())
    })();
    Issue { definitif: definitif.load(Ordering::Relaxed), range: range.load(Ordering::Relaxed), dit: r.map_err(dire) }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::lire::Bac;
    fn garde() -> Garde {
        let mut g = Garde::default();
        g.mettre("Q:\\Users\\Alice", Portee::Lui, Refus::Profil);
        g.mettre("Q:\\Users\\Bob", Portee::Tout, Refus::Profil);
        g.profil("Q:\\Users\\Alice");
        g.mettre("R:\\Mes documents", Portee::Lui, Refus::Profil);
        g.mettre("R:\\Programmes à moi", Portee::Tout, Refus::Programmes);
        g.profils = vec!["q:\\users\\alice".into()];
        g.mettre("S:\\OneDrive - Société\\Documents", Portee::Lui, Refus::Profil);
        for c in ["S:\\OneDrive - Société", "T:\\", "T:", "Q:\\Users", "Q:\\Users\\Alice"] {
            g.synchronise(c);
        }
        g.mettre("S:\\SteamLibrary\\steamapps", Portee::Tout, Refus::Programmes);
        g.mettre("S:\\Parties enregistrées", Portee::Lui, Refus::Profil);
        for c in ["S:/Epic Games/Jeu/", "\"Q:\\Users\\Alice\\AppData\\Local\\Messagerie\"", "Q:\\Users\\Alice\\Downloads", "Q:\\Users", "Q:\\", "Q:", "", "\\\\serveur\\jeu"] {
            g.programmes(&[Dit::seul(c.into())]);
        }
        let dit = |dossier: &str, nom: &str, fichier: &str| Dit { dossier: dossier.into(), nom: Some(nom.into()), fichier: fichier_dit(fichier), exact: false };
        g.programmes(&[
            dit("U:\\Jeux", "Course", "\"U:\\Jeux\\Course\\bin\\course.exe\",0"),
            dit("U:\\Jeux\\", "Portatif", "U:\\Jeux\\portatif.exe"),
            dit("U:\\Logiciels", "Sans indice", "MsiExec.exe /X{1}"),
            dit("U:\\Divers", "Dessin", "U:\\Divers\\Dessin 3\\unins.exe /S"),
            dit("U:\\Divers\\Son", "Son", ""),
            dit("U:\\Atelier", "Atelier 2", "U:\\Atelier\\bin\\atelier.exe"),
            dit("U:\\Atelier\\ajouts\\Bois", "Bois", ""),
            dit("U:\\Seul", "Autre nom", "U:\\Seul\\bin\\x.exe"),
        ]);
        g.aussi("Q:\\Outils\\Opti")
    }
    const G: u64 = 1 << 30;
    fn large(_: &str) -> std::result::Result<Poubelle, Refus> {
        Ok(Poubelle { limite: Some(100 * G), dedans: Some(G) })
    }
    #[test]
    fn ce_qui_ne_se_jette_pas() {
        let g = garde();
        for (c, r) in [
            ("Q:\\", Refus::Racine),
            ("Q:", Refus::Racine),
            ("Q:\\Windows", Refus::Systeme),
            ("q:\\WINDOWS\\System32\\x.dll", Refus::Systeme),
            ("R:\\Windows\\Temp", Refus::Systeme),
            ("Q:\\Program Files\\Jeu", Refus::Programmes),
            ("Q:\\Program Files (x86)", Refus::Programmes),
            ("Q:\\ProgramData\\x", Refus::Systeme),
            ("Q:\\$Recycle.Bin\\S-1\\x", Refus::Systeme),
            ("Q:\\System Volume Information", Refus::Systeme),
            ("Q:\\pagefile.sys", Refus::Systeme),
            ("Q:\\hiberfil.sys", Refus::Systeme),
            ("Q:\\Users", Refus::Systeme),
            ("Q:\\Users\\Alice", Refus::Profil),
            ("Q:\\Users\\alice\\", Refus::Profil),
            ("Q:\\Users\\Alice\\Documents", Refus::Profil),
            ("Q:\\Users\\Alice\\AppData\\Local", Refus::Profil),
            ("Q:\\Users\\Alice\\AppData\\Local\\Microsoft\\Windows\\x", Refus::Systeme),
            ("Q:\\Users\\Alice\\NTUSER.DAT", Refus::Profil),
            ("Q:\\Users\\Alice\\OneDrive - Travail", Refus::Synchronise),
            ("Q:\\Users\\Bob\\OneDrive\\photo.jpg", Refus::Profil),
            ("S:\\OneDrive - Société", Refus::Profil),
            ("S:\\OneDrive - Société\\Documents", Refus::Profil),
            ("U:\\Jeux", Refus::Programmes),
            ("U:\\Jeux\\Course\\gros.pak", Refus::Programmes),
            ("U:\\Jeux\\portatif.exe", Refus::Programmes),
            ("U:\\Logiciels", Refus::Programmes),
            ("U:\\Divers\\Dessin 3", Refus::Programmes),
            ("U:\\Divers\\Son\\x", Refus::Programmes),
            ("U:\\Divers", Refus::Programmes),
            ("U:\\Atelier\\donnees", Refus::Programmes),
            ("U:\\Seul\\donnees", Refus::Programmes),
            ("Q:\\inetpub", Refus::Systeme),
            ("S:\\SteamLibrary", Refus::Programmes),
            ("S:\\SteamLibrary\\steamapps\\common\\Jeu", Refus::Programmes),
            ("T:\\Ancien\\steamapps\\common\\Jeu", Refus::Programmes),
            ("S:\\Epic Games\\Jeu\\gros.pak", Refus::Programmes),
            ("S:\\Epic Games", Refus::Programmes),
            ("Q:\\XboxGames\\Jeu", Refus::Programmes),
            ("Q:\\Users\\Alice\\AppData\\Local\\Programs\\Editeur", Refus::Programmes),
            ("Q:\\Users\\Alice\\AppData\\Local\\Messagerie\\app-1.0", Refus::Programmes),
            ("S:\\Parties enregistrées", Refus::Profil),
            ("Q:\\Users\\Bob\\Desktop\\x.txt", Refus::Profil),
            ("R:\\Mes documents", Refus::Profil),
            ("R:\\Programmes à moi\\x", Refus::Programmes),
            ("Q:\\Outils", Refus::Protege),
            ("Q:\\Outils\\Opti\\x", Refus::Protege),
            ("\\\\serveur\\partage\\x", Refus::SansCorbeille),
            ("Q:\\a\\..\\Windows", Refus::Introuvable),
            ("Q:\\Jeux ", Refus::Introuvable),
            ("Q:\\a\\b.txt:flux", Refus::Introuvable),
        ] {
            assert_eq!(g.regle(c), Some(r), "{c}");
        }
        for c in ["Q:\\Jeux", "Q:\\Users\\Alice\\Documents\\vieux.zip", "Q:\\Users\\Alice\\AppData\\Local\\Jeu", "R:\\Mes documents\\x", "Q:\\Outils\\Optimum", "Q:\\WindowsPhotos", "Q:\\film.mkv", "Q:\\Users\\Alice\\Downloads\\vieux.exe", "S:\\SteamLibrary\\notes.txt", "S:\\Parties enregistrées\\vieille.sav", "T:\\film.mkv", "U:\\Jeux\\Vieilles sauvegardes", "U:\\Logiciels\\vieux.zip", "U:\\Divers\\photos"] {
            assert_eq!((g.regle(c), g.partage(c)), (None, false), "{c}");
        }
        // Partagé avec Internet : permis, mais dit avant.
        for c in ["Q:\\Users\\Alice\\OneDrive\\photo.jpg", "S:\\OneDrive - Société\\bilan.xlsx", "s:\\onedrive - société\\Documents\\x\\"] {
            assert_eq!((g.regle(c), g.partage(c)), (None, true), "{c}");
        }
        // Un disque entier, ou le dossier d'une personne : celui qui l'a dit s'est trompé.
        assert_eq!(g.partages, ["s:\\onedrive - société"]);
        let mut seul = Garde::default();
        seul.synchronise("V:/Partage/");
        assert_eq!((seul.regle("V:\\Partage"), seul.regle("V:\\Partage\\x"), seul.partage("V:\\Partage\\x"), seul.partage("V:\\Partage 2\\x")), (Some(Refus::Synchronise), None, true, false));
    }
    /// Sur ce PC : les vrais dossiers de Windows, sans rien toucher.
    #[test]
    fn ici() {
        let g = Garde::new();
        for id in [&FOLDERID_Windows, &FOLDERID_ProgramFiles, &FOLDERID_ProgramData, &FOLDERID_UserProfiles, &FOLDERID_Profile, &FOLDERID_Documents, &FOLDERID_Desktop, &FOLDERID_LocalAppData, &FOLDERID_Public] {
            let c = connu(id).unwrap();
            assert!(g.refuse(&c).is_some());
        }
        let w = connu(&FOLDERID_Windows).unwrap();
        assert_eq!(g.refuse(&w[..3]), Some(Refus::Racine));
        assert_eq!(g.refuse(&format!("{w}\\System32\\kernel32.dll")), Some(Refus::Systeme));
        assert_eq!(g.refuse(&format!("{w}\\..\\Windows")), Some(Refus::Introuvable));
        // Le nom court et la jonction mènent au même endroit, et sont refusés pareil.
        assert!(g.refuse(&format!("{}PROGRA~1", &w[..3])).is_some() && g.refuse(&format!("{}Documents and Settings", &w[..3])).is_some());
    }
    /// Une jonction posée dans un dossier permis, qui mène à un dossier gardé.
    #[test]
    fn par_un_detour() {
        let b = Bac::new("detour");
        b.ecrire("garde\\a.txt", 10);
        b.ecrire("ouvert\\b.txt", 10);
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(b.0.join("ouvert\\passage")).arg(b.0.join("garde")).output().unwrap().status.success());
        let r = b.racine();
        let g = Garde::default().aussi(&format!("{r}\\garde"));
        let vu = (g.refuse(&format!("{r}\\ouvert\\passage\\a.txt")), g.refuse(&format!("{r}\\ouvert\\passage")), g.refuse(&format!("{r}\\rien")), jeter_avec(&g, &format!("{r}\\garde\\a.txt"), &Arc::default(), &jamais));
        std::fs::remove_dir(b.0.join("ouvert\\passage")).unwrap();
        assert_eq!(vu, (Some(Refus::Protege), Some(Refus::Lien), Some(Refus::Introuvable), Err(Refus::Protege)));
        assert!(b.0.join("garde\\a.txt").exists());
    }
    fn jamais(c: &str) -> Issue {
        panic!("rien ne devait être jeté : {c}")
    }
    /// Ce que les autres programmes écrivent, tel qu'ils l'écrivent.
    #[test]
    fn ce_que_disent_les_autres() {
        let vdf = b"\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"apps\" { \"70\" \"1\" }\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
        assert_eq!(rangees(vdf, "path"), ["C:\\Program Files (x86)\\Steam", "D:\\SteamLibrary"]);
        let item = "{\n\t\"FormatVersion\": 0,\n\t\"InstallLocation\": \"D:\\\\Epic Games\\\\\\u00c9té\",\n\t\"InstallSize\": 12\n}";
        assert_eq!(rangees(item.as_bytes(), "InstallLocation"), ["D:\\Epic Games\\Été"]);
        assert!(rangees(b"\"path\" \"coup", "path").is_empty() && rangees(b"\"path\"", "path").is_empty());
        let mut o = b"RGBX\x01\0\0\0".to_vec();
        o.extend("XboxGames\0".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(xbox(&o), ["XboxGames"]);
        assert!(xbox(b"RGB").is_empty() && xbox(b"PNG!0000abcd").is_empty());
        assert_eq!(["\"C:\\Jeu\\jeu.exe\",0", "C:\\Jeu\\jeu.ico", "C:\\Jeu\\a,b\\jeu.exe,-1", "C:\\Un jeu\\unins.EXE /S /x", "\"C:\\Jeu\\u.exe\" /S"].map(|i| fichier_dit(i).unwrap()), ["C:\\Jeu\\jeu.exe", "C:\\Jeu\\jeu.ico", "C:\\Jeu\\a,b\\jeu.exe", "C:\\Un jeu\\unins.EXE", "C:\\Jeu\\u.exe"]);
        assert!(["MsiExec.exe /I{1}", "", "\"", "C:\\"].iter().all(|i| fichier_dit(i).is_none()));
    }
    /// Ce qu'il y a déjà dans la Corbeille compte ; et ce que Windows ne dit pas est un non.
    #[test]
    fn la_place_dans_la_corbeille() {
        let p = |limite, dedans| Poubelle { limite, dedans };
        assert_eq!(p(Some(50 * G), Some(0)).refuse(50 * G), None);
        assert_eq!(p(Some(50 * G), Some(0)).refuse(50 * G + 1), Some(Refus::TropGros));
        assert_eq!(p(Some(50 * G), Some(45 * G)).refuse(6 * G), Some(Refus::Pleine));
        assert_eq!(p(Some(50 * G), Some(45 * G)).refuse(5 * G), None);
        assert_eq!(p(Some(50 * G), None).refuse(1), Some(Refus::LimiteInconnue));
        assert_eq!(p(None, Some(0)).refuse(1), Some(Refus::LimiteInconnue));
        assert_eq!(p(Some(50 * G), Some(u64::MAX)).refuse(1), Some(Refus::Pleine));
    }
    /// Ce qui est vrai à la fin. Le pire : il n'est plus là, et la Corbeille ne l'a pas.
    #[test]
    fn a_la_fin() {
        let x = |definitif, range, dit| Issue { definitif, range, dit };
        let erreur = || Err(Refus::Windows("pris".into()));
        assert_eq!(verdict(x(false, true, Ok(false)), false), Ok(()));
        assert_eq!(verdict(x(false, true, Ok(true)), false), Ok(()));
        for dit in [Ok(false), Ok(true), erreur()] {
            assert_eq!(verdict(x(false, false, dit.clone()), false), Err(Refus::Parti));
            assert_eq!(verdict(x(true, false, dit), false), Err(Refus::Parti));
        }
        assert_eq!(verdict(x(true, false, erreur()), true), Err(Refus::SansCorbeille));
        assert_eq!(verdict(x(false, false, erreur()), true), Err(Refus::Windows("pris".into())));
        assert_eq!(verdict(x(false, false, Ok(false)), true), Err(Refus::Windows(String::new())), "Windows dit oui, mais rien n'a bougé");
        assert!(verdict(x(false, true, Ok(true)), true).is_err(), "à moitié rangé");
    }
    /// Tout le chemin d'une mise à la Corbeille, avec une fausse opération : la vraie Corbeille n'est jamais touchée.
    #[test]
    fn jusqu_au_bout() {
        let b = Bac::new("jusquaubout");
        b.ecrire("dossier\\a.bin", 50_000);
        b.ecrire("dossier\\b\\c.bin", 9000);
        b.ecrire("seul.bin", 20);
        let (g, r) = (Garde::default(), b.racine());
        let (dossier, seul) = (format!("{r}\\dossier"), format!("{r}\\seul.bin"));
        let vu = g.examiner_avec(&dossier, &Arc::default(), &large).unwrap();
        assert!(vu.fichiers == 2 && (59_000..200_000).contains(&vu.taille), "{vu:?}");
        assert_eq!(g.examiner_avec(&seul, &Arc::default(), &large).unwrap().fichiers, 1);
        assert_eq!(g.examiner_avec(&dossier, &Arc::new(AtomicBool::new(true)), &large), Err(Refus::Arrete));
        // Il a grossi depuis la question : c'est ce qu'il pèse maintenant qui compte.
        let petite = |_: &str| Ok(Poubelle { limite: Some(100_000), dedans: Some(0) });
        assert!(g.examiner_avec(&dossier, &Arc::default(), &petite).is_ok());
        b.ecrire("dossier\\neuf.bin", 60_000);
        assert_eq!(jeter_dans(&g, &dossier, &Arc::default(), &petite, &jamais), Err(Refus::TropGros));
        b.ecrire("seul.bin", 200_000);
        assert_eq!(jeter_dans(&g, &seul, &Arc::default(), &petite, &jamais), Err(Refus::TropGros));
        assert_eq!(jeter_dans(&g, &seul, &Arc::default(), &|_| Err(Refus::SansCorbeille), &jamais), Err(Refus::SansCorbeille));
        // Arrêté pendant le compte, après que la personne a dit oui : rien ne part.
        assert_eq!(jeter_dans(&g, &dossier, &Arc::new(AtomicBool::new(true)), &large, &jamais), Err(Refus::Arrete));
        let arret = Arc::new(AtomicBool::new(false));
        let pendant = |c: &str| {
            arret.store(true, Ordering::Relaxed);
            large(c)
        };
        assert_eq!(jeter_dans(&g, &seul, &arret, &pendant, &jamais), Err(Refus::Arrete));
        // La fausse Corbeille : un autre dossier du même bac.
        let ailleurs = b.0.join("fausse corbeille");
        std::fs::create_dir(&ailleurs).unwrap();
        let ranger = |c: &str| {
            std::fs::rename(c, ailleurs.join(c.rsplit('\\').next().unwrap())).unwrap();
            Issue { definitif: false, range: true, dit: Ok(false) }
        };
        assert_eq!(jeter_dans(&g, &dossier, &Arc::default(), &large, &ranger), Ok(()));
        let perdre = |c: &str| Issue { range: false, ..ranger(c) };
        assert_eq!(jeter_dans(&g, &seul, &Arc::default(), &large, &perdre), Err(Refus::Parti));
    }
    /// Un dossier qui contient un fichier dont le contenu est ailleurs : la marque « hors ligne » suffit à Windows, sans OneDrive.
    #[test]
    fn en_partie_en_ligne() {
        let b = Bac::new("enligne");
        b.ecrire("album\\ici.jpg", 5000);
        b.ecrire("album\\2019\\ailleurs.jpg", 5000);
        let f = b.0.join("album\\2019\\ailleurs.jpg");
        unsafe { SetFileAttributesW(&HSTRING::from(f.as_path()), FILE_ATTRIBUTE_OFFLINE).unwrap() };
        let (g, r) = (Garde::default(), b.racine());
        assert_eq!(g.examiner_avec(&format!("{r}\\album"), &Arc::default(), &large), Err(Refus::ContientEnLigne));
        assert_eq!(jeter_dans(&g, &format!("{r}\\album"), &Arc::default(), &large, &jamais), Err(Refus::ContientEnLigne));
        assert_eq!(jeter_dans(&g, &format!("{r}\\album\\2019\\ailleurs.jpg"), &Arc::default(), &large, &jamais), Err(Refus::EnLigne));
        assert!(g.examiner_avec(&format!("{r}\\album\\ici.jpg"), &Arc::default(), &large).is_ok());
    }
    /// Un fichier à trous : la Corbeille compte sa longueur, pas la place qu'il prend.
    #[test]
    fn plus_long_que_sa_place() {
        let b = Bac::new("trous");
        b.ecrire("d\\t.bin", 10);
        let f = b.0.join("d\\t.bin");
        if !std::process::Command::new("fsutil").args(["sparse", "setflag"]).arg(&f).output().unwrap().status.success() {
            return;
        }
        std::fs::File::options().write(true).open(&f).unwrap().set_len(80 << 20).unwrap();
        let (g, d) = (Garde::default(), format!("{}\\d", b.racine()));
        let petite = |_: &str| Ok(Poubelle { limite: Some(50 << 20), dedans: Some(0) });
        for c in [d.clone(), format!("{d}\\t.bin")] {
            assert!(g.examiner_avec(&c, &Arc::default(), &large).unwrap().taille < 1 << 20);
            assert_eq!(g.examiner_avec(&c, &Arc::default(), &petite), Err(Refus::TropGros));
        }
    }
    /// Les vrais dossiers de ce PC, sans dire leurs noms : ce que disent Steam et les autres est gardé, et presque tout le reste ne l'est pas.
    #[test]
    fn les_installes_d_ici() {
        let g = Garde::new();
        let x = installes();
        for c in x.surs.iter().filter(|c| c.as_bytes().get(1) == Some(&b':')) {
            assert!(g.regle(&c.replace('/', "\\")).is_some());
        }
        for id in [&FOLDERID_Downloads, &FOLDERID_Documents, &FOLDERID_Videos] {
            let c = format!("{}\\un fichier qui n'existe pas.bin", connu(id).unwrap());
            assert!(g.regle(&c).is_none(), "un programme mal rangé ne garde pas tout un dossier de la personne");
        }
        println!("{} dossiers gardés, {} jeux et programmes dits", g.v.len(), x.surs.len() + x.dits.len());
    }
}
