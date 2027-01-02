//! « Spotify personnalisé » : Spicetify et sa boutique Marketplace. Lit ce qui est sur le PC, dit ce qu'il y a à faire, et le fait (`travailler`).
//! Le travail est celui de `SpicetifyAuto.ps1` : mêmes dossiers, mêmes fichiers, mêmes commandes. Il tourne à part, dans un deuxième Opti Monor sans fenêtre (`--spicetify`) : fermer l'application ne le coupe pas.
//! Il dit où il en est dans `spotify.json`, que la 1.11.3 sait lire. Ses phrases y sont en français : elles se traduisent en les relisant.
use crate::donnees::*;
use crate::langue::{t, tf};
use crate::maj::plus_recent;
use crate::pc::{self, Rendu, Reponse};
use crate::systeme;
use serde_json::json;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const SUIVI: &str = "spotify.json";
const JOURNAL: &str = "spotify.log";
/// Au-delà, il ne finira plus.
pub const LIMITE: Duration = Duration::from_secs(3600);

// ------------------------------------------------- Ce qui est sur le PC ------

pub struct Lieux {
    spotify: PathBuf,
    /// Où Spicetify se range quand il vient de GitHub.
    direct: PathBuf,
    /// Ses thèmes, ses extensions et sa configuration.
    donnees: PathBuf,
    /// Les dossiers où Windows cherche un programme.
    chemins: Vec<PathBuf>,
}
impl Lieux {
    pub fn ici() -> Lieux {
        let v = |n: &str| std::env::var(n).unwrap_or_default();
        Lieux {
            spotify: Path::new(&v("APPDATA")).join("Spotify"),
            direct: Path::new(&v("LOCALAPPDATA")).join("spicetify"),
            donnees: Some(v("SPICETIFY_CONFIG")).filter(|s| !s.is_empty()).map_or_else(|| Path::new(&v("APPDATA")).join("spicetify"), PathBuf::from),
            chemins: std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect(),
        }
    }
    fn exe(&self) -> PathBuf {
        self.spotify.join("Spotify.exe")
    }
    fn boutique(&self) -> PathBuf {
        self.donnees.join("CustomApps\\marketplace")
    }
    fn cli(&self) -> Option<PathBuf> {
        self.chemins.iter().chain([&self.direct]).map(|d| d.join("spicetify.exe")).find(|f| f.is_file())
    }
    fn version_spotify(&self) -> String {
        let prefs = std::fs::read(self.spotify.join("prefs")).unwrap_or_default();
        let prefs = String::from_utf8_lossy(&prefs);
        prefs.lines().find_map(|l| l.strip_prefix("app.last-launched-version=\"")?.rsplit_once('"').map(|x| x.0.to_string())).unwrap_or_default()
    }
    fn configure(&self, partie: &str, cle: &str) -> String {
        let texte = std::fs::read(self.donnees.join("config-xpui.ini")).unwrap_or_default();
        let mut ici = String::new();
        for l in String::from_utf8_lossy(&texte).trim_start_matches('\u{feff}').lines().map(str::trim) {
            if let Some(p) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                ici = p.into();
            } else if ici.eq_ignore_ascii_case(partie) {
                if let Some((_, v)) = l.split_once('=').filter(|(c, _)| c.trim().eq_ignore_ascii_case(cle)) {
                    return v.trim().into();
                }
            }
        }
        String::new()
    }
    /// Comme Spicetify : des « .spa » sont les fichiers d'origine, des dossiers sont les fichiers modifiés.
    fn applis(&self) -> &'static str {
        let (mut spa, mut dossiers) = (false, false);
        for f in std::fs::read_dir(self.spotify.join("Apps")).into_iter().flatten().flatten() {
            let dossier = f.file_type().is_ok_and(|t| t.is_dir());
            dossiers |= dossier;
            spa |= !dossier && f.file_name().to_string_lossy().to_lowercase().ends_with(".spa");
        }
        match (spa, dossiers) {
            (true, true) => "Mixte",
            (true, false) => "Origine",
            (false, true) => "Modifie",
            _ => "Vide",
        }
    }
    /// « 0.0.0 » : elle est là, sans dire son numéro.
    fn version_boutique(&self) -> Option<String> {
        let texte = std::fs::read(self.boutique().join("extension.js")).ok()?;
        let texte = String::from_utf8_lossy(&texte);
        let v = texte.split("window.Marketplace={").skip(1).find_map(|s| {
            let v = s.split('}').next()?.split("version:\"").nth(1)?.split('"').next()?;
            (v.split('.').count() == 3 && v.split('.').all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))).then(|| v.to_string())
        });
        Some(v.unwrap_or_else(|| "0.0.0".into()))
    }
}
fn version_cli(m: &dyn Monde, exe: &Path) -> Rendu<String> {
    let mut premiere = None;
    let _ = m.lancer(&exe.to_string_lossy(), &["--version"], &mut |l| {
        premiere.get_or_insert_with(|| l.to_string());
    });
    premiere.filter(|v| crate::maj::version(v).is_some()).ok_or_else(|| tf("Spicetify ne répond pas correctement (%1).", &[&exe.display()]))
}
/// La version du Microsoft Store, que Spicetify gère mal.
fn du_store() -> bool {
    !paquets("SpotifyAB.SpotifyMusic_zpdnekdrzrea0").is_empty()
}
/// Spicetify a déjà servi sur ce PC : ses versions valent la peine d'être cherchées.
pub fn utilise() -> bool {
    Lieux::ici().donnees.is_dir()
}
/// Les noms complets d'un paquet de ce compte : « Nom_1.2.3.4_x64__éditeur ».
pub fn paquets(famille: &str) -> Vec<String> {
    use windows::core::*;
    use windows::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily;
    unsafe {
        let f = HSTRING::from(famille);
        let (mut n, mut l) = (0, 0);
        let _ = GetPackagesByPackageFamily(&f, &mut n, None, &mut l, None);
        let (mut noms, mut texte) = (vec![PWSTR::null(); n as usize], vec![0u16; l as usize]);
        if n == 0 || GetPackagesByPackageFamily(&f, &mut n, Some(noms.as_mut_ptr()), &mut l, Some(PWSTR(texte.as_mut_ptr()))).is_err() {
            return vec![];
        }
        noms.iter().filter_map(|p| p.to_string().ok()).collect()
    }
}
/// Ce qui est sur le PC, sans Internet et sans rien modifier. `Null` : Spicetify ne répond pas.
pub fn lire(l: &Lieux) -> Value {
    lire_avec(l, &Vrai { debut: Instant::now() }).unwrap_or(Value::Null)
}
fn lire_avec(l: &Lieux, m: &dyn Monde) -> Rendu<Value> {
    let spotify = l.exe().is_file();
    let si = |s: String| if spotify { s } else { String::new() };
    let cli = l.cli().map(|x| version_cli(m, &x)).transpose()?.unwrap_or_default();
    Ok(json!({
        "Spotify": si(l.version_spotify()), "Exe": si(l.exe().display().to_string()), "Store": !spotify && m.du_store(), "Cli": cli,
        "Marketplace": l.version_boutique().unwrap_or_default(), "Apps": si(l.applis().into()), "BackupVersion": l.configure("Backup", "version"), "BackupWith": l.configure("Backup", "with"),
    }))
}

// ---------------------------------------------------------- Où il en est ------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cas {
    /// Le PC est en train d'être lu.
    #[default]
    Inconnu,
    Absent,
    Store,
    /// Enlevé exprès.
    Normal,
    /// Spotify s'est mis à jour tout seul, et l'a effacé.
    Parti,
    Incomplet,
    Pret,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EtatSpotify {
    pub cas: Cas,
    pub spotify: String,
    pub exe: String,
    pub modifie: bool,
    pub cli: String,
    pub boutique: String,
    /// Nom, version d'ici, dernière version.
    pub neuves: Vec<(&'static str, String, String)>,
    pub nouveau: bool,
    pub derniere: String,
    pub erreur: String,
    /// « Spotify 1.3.14, Spicetify 2.46.7, Marketplace 1.0.12 »
    pub ici: String,
}
/// Sans la fin que Spotify ajoute : « 1.3.14.3042.gfdd7fef95d9f ».
fn courte(v: &str) -> &str {
    v.rsplit_once(".g").filter(|(_, x)| !x.is_empty() && x.bytes().all(|c| c.is_ascii_hexdigit())).map_or(v, |x| x.0)
}
/// D'après la dernière lecture du PC et la dernière recherche.
pub fn etat(s: &Value, lu: &Value, en_lecture: bool) -> EtatSpotify {
    let m = |k: &str| mot(&s[k]);
    let cas = if !s.is_object() && en_lecture {
        Cas::Inconnu
    } else if !vrai(&s["Cli"]) && !vrai(&s["Store"]) {
        Cas::Absent
    } else if !vrai(&s["Spotify"]) {
        if vrai(&s["Store"]) { Cas::Store } else { Cas::Absent }
    } else if s["Apps"] == "Modifie" {
        if vrai(&s["Marketplace"]) { Cas::Pret } else { Cas::Incomplet }
    } else if s["Apps"] == "Origine" && vrai(&s["BackupVersion"]) {
        if s["BackupVersion"] != s["Spotify"] { Cas::Parti } else { Cas::Normal }
    } else {
        Cas::Incomplet
    };
    let versions: Vec<_> = [("Spicetify", m("Cli"), mot(&lu["Version"])), ("Marketplace", m("Marketplace"), mot(&lu["Marketplace"]))].into_iter().filter(|v| !v.1.is_empty()).collect();
    let ici = Some(format!("Spotify {}", courte(&m("Spotify")))).filter(|_| vrai(&s["Spotify"])).into_iter().chain(versions.iter().map(|v| format!("{} {}", v.0, v.1))).collect::<Vec<_>>().join(", ");
    let neuves: Vec<_> = versions.into_iter().filter(|v| plus_recent(&v.2, &v.1) == Some(true)).collect();
    let erreur = crate::langue::lire(&mot(&lu["Erreur"]));
    EtatSpotify {
        cas,
        spotify: m("Spotify"),
        exe: m("Exe"),
        modifie: s["Apps"] == "Modifie",
        cli: m("Cli"),
        boutique: m("Marketplace"),
        nouveau: cas == Cas::Parti || (cas == Cas::Pret && !neuves.is_empty()),
        derniere: if erreur.is_empty() || !neuves.is_empty() { mot(&lu["Version"]) } else { String::new() },
        neuves,
        erreur,
        ici,
    }
}
impl EtatSpotify {
    pub fn phrase(&self) -> String {
        let v = courte(&self.spotify);
        match self.cas {
            Cas::Inconnu => String::new(),
            Cas::Absent if self.spotify.is_empty() => String::new(),
            Cas::Absent => tf("Spotify %1 est là, sans personnalisation.", &[&v]),
            Cas::Store => t("Tu as le Spotify du Microsoft Store : Spicetify marche mal avec. Désinstalle-le d'abord, la version classique sera installée à la place."),
            Cas::Parti => tf("Spotify s'est mis à jour en %1 et a perdu sa personnalisation. Tes thèmes et extensions sont gardés.", &[&v]),
            Cas::Normal => tf("%1. Spotify est dans sa version normale, tes thèmes et extensions sont gardés.", &[&self.ici]),
            Cas::Incomplet => tf("%1. L'installation n'est pas finie.", &[&self.ici]),
            Cas::Pret if self.neuves.is_empty() => format!("{}.", self.ici),
            Cas::Pret => {
                let v = self.neuves.iter().map(|n| format!("{} {}", n.0, n.2)).collect::<Vec<_>>().join(&t(" et "));
                format!("{}{}", self.ici, tf(". %1 disponible%2.", &[&v, &if self.neuves.len() > 1 { "s" } else { "" }]))
            }
        }
    }
}

/// Le Spotify de cette session : celui d'un autre compte ouvert sur ce PC ne nous regarde pas.
fn ouverts() -> Vec<systeme::Processus> {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let session = |n: u32| {
        let mut s = 0;
        unsafe { ProcessIdToSessionId(n, &mut s) }.is_ok().then_some(s)
    };
    let ici = session(std::process::id());
    systeme::processus(&["Spotify"]).into_iter().filter(|p| session(p.numero) == ici).collect()
}
pub fn ouvert() -> bool {
    !ouverts().is_empty()
}

// ------------------------------------------------------------ Le travail ------

/// Ce que le travail demande au reste du PC. Les essais en donnent un faux.
trait Monde {
    fn page(&self, adresse: &str) -> Rendu<Reponse>;
    fn telecharger(&self, adresse: &str, vers: &Path) -> Rendu<()>;
    /// Reçoit chaque ligne écrite ; rend le code de sortie.
    fn lancer(&self, exe: &str, args: &[&str], ligne: &mut dyn FnMut(&str)) -> Rendu<i32>;
    fn du_store(&self) -> bool;
    fn ouvert(&self) -> bool;
    fn fermer(&self);
    fn ouvrir(&self, exe: &Path);
    /// Le programme d'installation est signé par Spotify.
    fn signe(&self, f: &Path) -> bool;
    fn ajouter_chemin(&self, dossier: &Path);
    fn chocolatey(&self) -> Rendu<()>;
}
struct Vrai {
    debut: Instant,
}
impl Monde for Vrai {
    fn page(&self, adresse: &str) -> Rendu<Reponse> {
        pc::web(adresse, "", 15)
    }
    fn telecharger(&self, adresse: &str, vers: &Path) -> Rendu<()> {
        pc::telecharger(adresse, vers, &mut |_, _| true)
    }
    fn lancer(&self, exe: &str, args: &[&str], ligne: &mut dyn FnMut(&str)) -> Rendu<i32> {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        let mut p = Command::new(exe).args(args).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let (tx, rx) = std::sync::mpsc::channel();
        for s in [p.stdout.take().map(|x| Box::new(x) as Box<dyn Read + Send>), p.stderr.take().map(|x| Box::new(x) as _)].into_iter().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || lignes(s, &mut |l| tx.send(l).is_ok()));
        }
        drop(tx);
        loop {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(l) => ligne(&l),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) if self.debut.elapsed() < LIMITE => {}
                Err(_) => {
                    let _ = p.kill();
                    return Err(t("Windows n'a pas répondu."));
                }
            }
        }
        p.wait().map(|s| s.code().unwrap_or(-1)).map_err(|e| e.to_string())
    }
    fn du_store(&self) -> bool {
        du_store()
    }
    fn ouvert(&self) -> bool {
        ouvert()
    }
    fn fermer(&self) {
        let _ = effet("fermer Spotify", || Ok::<(), String>(ouverts().iter().for_each(|p| drop(p.arreter()))));
    }
    fn ouvrir(&self, exe: &Path) {
        let _ = effet("ouvrir Spotify", || systeme::ouvrir(&exe.to_string_lossy(), ""));
    }
    fn signe(&self, f: &Path) -> bool {
        pc::organisation(f).as_deref() == Some("Spotify AB")
    }
    fn ajouter_chemin(&self, dossier: &Path) {
        let (cle, d) = ("HKCU:\\Environment", dossier.display().to_string());
        let avant = pc::lire(cle, "Path");
        let texte = avant.as_ref().map(|r| r.texte()).unwrap_or_default();
        if texte.split(';').any(|x| pc::etendre(x).eq_ignore_ascii_case(&d)) {
            return;
        }
        let neuf = [texte.trim_end_matches(';'), &d].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";");
        // Le genre reste le même : « %USERPROFILE% » doit rester une variable.
        let neuf = if matches!(avant, Some(pc::Reg::Texte(_))) { pc::Reg::Texte(neuf) } else { pc::Reg::Etendu(neuf) };
        if pc::ecrire(cle, "Path", &neuf).is_ok() {
            let _ = effet("prévenir Windows du nouveau chemin", || unsafe {
                use windows::Win32::Foundation::{LPARAM, WPARAM};
                use windows::Win32::UI::WindowsAndMessaging::*;
                SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(windows::core::w!("Environment").as_ptr() as isize), SMTO_ABORTIFHUNG, 2000, None);
                Ok::<(), String>(())
            });
        }
    }
    fn chocolatey(&self) -> Rendu<()> {
        let d = dossier_du_travail().ok_or_else(String::new)?;
        crate::admin::demander("chocolatey-spicetify", Value::Null, &d, &mut |_| {}).map(|_| ())
    }
}
/// Les lignes d'un programme : un retour en début de ligne en termine une aussi. Les couleurs de la console sont enlevées.
fn lignes(mut s: Box<dyn Read + Send>, suite: &mut dyn FnMut(String) -> bool) {
    let (mut o, mut reste) = (vec![0u8; 8192], vec![]);
    let mut finir = |v: &mut Vec<u8>| {
        let l = sans_couleurs(&pc::decoder(v));
        v.clear();
        l.is_empty() || suite(l)
    };
    while let Ok(n) = s.read(&mut o) {
        if n == 0 {
            break;
        }
        for c in &o[..n] {
            if !matches!(c, b'\n' | b'\r') {
                reste.push(*c);
            } else if !finir(&mut reste) {
                return;
            }
        }
    }
    finir(&mut reste);
}
fn sans_couleurs(s: &str) -> String {
    let mut r = String::new();
    let mut c = s.chars();
    while let Some(x) = c.next() {
        if x != '\u{1b}' {
            r.push(x);
        } else if c.next() == Some('[') {
            let _ = c.by_ref().find(|x| x.is_ascii_alphabetic());
        }
    }
    r.trim().to_string()
}

/// Avec l'autorisation de Windows : le Chocolatey de ce PC met à jour Spicetify, et rien d'autre.
pub fn chocolatey(_: &Value, _: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    // Le dossier noté pour tout le PC : celui d'un compte ordinaire pourrait mener ailleurs.
    let note = pc::lire_texte("HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment", "ChocolateyInstall");
    let dossier = if note.is_empty() { format!("{}\\chocolatey", pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders", "Common AppData")) } else { pc::etendre(&note) };
    let exe = Path::new(&dossier).join("bin\\choco.exe");
    if !exe.is_file() {
        return Err("choco.exe est introuvable".into());
    }
    pc::faire_commande(&exe.to_string_lossy(), &["upgrade", "spicetify-cli", "-y"], LIMITE.as_secs()).map(|s| json!(s.code))
}

/// Une version publiée sur GitHub.
struct Publiee {
    version: String,
    /// Nom, adresse, empreinte.
    fichiers: Vec<(String, String, String)>,
    /// Sans la liste : là où ils sont.
    dossier: String,
}
struct Travail<'a> {
    m: &'a dyn Monde,
    l: Lieux,
    /// Écrit où il en est : `work`, `done`, `login`, `kept` ou `error`, et sa phrase.
    suivre: &'a dyn Fn(&str, &str),
    noter: &'a dyn Fn(&str),
    applique: bool,
    hors_ligne: bool,
    /// Ce qui aurait dû être mis à jour, et pourquoi ça ne l'a pas été.
    gardes: Vec<String>,
}
fn provisoire() -> Rendu<Provisoire> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("spicetify-auto-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(Provisoire(d))
}
/// Un dossier effacé dès qu'il ne sert plus.
struct Provisoire(PathBuf);
impl Drop for Provisoire {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// Le « tar » de Windows ouvre aussi les ZIP, et refuse d'écrire en dehors du dossier.
fn deballer(zip: &Path, vers: &Path) -> Rendu<()> {
    std::fs::create_dir_all(vers).map_err(|e| e.to_string())?;
    let r = pc::commande(&pc::systeme32("tar.exe"), &["-xf", &zip.to_string_lossy(), "-C", &vers.to_string_lossy()], 180)?;
    if r.code == 0 { Ok(()) } else { Err(r.erreur.lines().next().unwrap_or("l'archive est illisible").into()) }
}
pub fn empreinte(f: &Path) -> Option<String> {
    use windows::Win32::Security::Cryptography::*;
    let o = std::fs::read(f).ok()?;
    let mut h = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &o, &mut h) }.ok().ok()?;
    Some(h.iter().map(|x| format!("{x:02x}")).collect())
}
fn pas_avant(a: &str, b: &str) -> bool {
    plus_recent(b, a) == Some(false)
}
/// Les commandes de Spicetify, selon la situation. Aucune : c'est déjà en place.
fn plan(applis: &str, spotify: &str, sauvegarde: &str, avec: &str, cli: &str, refaire: bool) -> Rendu<Vec<&'static str>> {
    if applis == "Vide" {
        return Err(t("Les fichiers de Spotify sont incomplets. Réinstalle Spotify puis relance."));
    }
    // Spotify neuf, ou qui vient de se mettre à jour.
    if applis != "Modifie" {
        return Ok(vec!["backup", "apply"]);
    }
    // Spicetify a changé de version : « apply » seul serait refusé.
    let v = if avec != cli { vec!["restore", "backup", "apply"] } else if refaire { vec!["apply"] } else { vec![] };
    if !v.is_empty() && sauvegarde != spotify {
        return Err(t("La sauvegarde Spicetify ne correspond plus à Spotify. Réinstalle Spotify puis relance."));
    }
    Ok(v)
}

impl Travail<'_> {
    fn etape(&self, s: String) {
        (self.noter)(&s);
        (self.suivre)("work", &s);
    }
    /// Rend le code de sortie et les lignes utiles. Un compteur « [12/306] » devient un pourcentage.
    fn outil(&self, exe: &str, args: &[&str]) -> Rendu<(i32, Vec<String>)> {
        (self.noter)(&format!("> {} {}", Path::new(exe).file_name().unwrap_or_default().to_string_lossy(), args.join(" ")));
        let (mut v, mut part) = (vec![], -1);
        let code = self.m.lancer(exe, args, &mut |l| {
            if let Some((a, b)) = l.split('[').skip(1).find_map(|x| x.split(']').next()?.split_once('/').and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)))) {
                let n = 100 * a / b.max(1);
                if n != part {
                    part = n;
                    (self.suivre)("work", &tf("Modification des fichiers de Spotify : %1 %", &[&n]));
                }
            } else if !["- ", "\\ ", "| ", "/ "].iter().any(|d| l.starts_with(d)) {
                (self.noter)(&format!("    {l}"));
                v.push(l.to_string());
            }
        })?;
        (self.noter)(&format!("  code retour {code}"));
        Ok((code, v))
    }
    /// L'API de GitHub répond à 60 demandes par heure et par connexion. La page « latest » n'a pas cette limite : elle mène à la dernière version.
    fn derniere(&self, depot: &str) -> Option<Publiee> {
        let par_api = || -> Rendu<Publiee> {
            let r = self.m.page(&format!("https://api.github.com/repos/{depot}/releases/latest"))?;
            let v: Value = serde_json::from_str(&r.texte()).map_err(|e| e.to_string())?;
            let version = mot(&v["tag_name"]).trim_start_matches('v').to_string();
            crate::maj::version(&version).ok_or("réponse inattendue")?;
            Ok(Publiee { version, fichiers: liste(&v["assets"]).into_iter().map(|a| (mot(&a["name"]), mot(&a["browser_download_url"]), mot(&a["digest"]))).collect(), dossier: String::new() })
        };
        par_api()
            .or_else(|e| {
                (self.noter)(&format!("GitHub ({depot}) : {e}"));
                let r = self.m.page(&format!("https://github.com/{depot}/releases/latest"))?;
                let version = crate::sites::version_du_lien(&r.adresse).ok_or_else(|| format!("réponse inattendue ({})", r.adresse))?;
                Ok::<_, String>(Publiee { dossier: format!("https://github.com/{depot}/releases/download/v{version}"), version, fichiers: vec![] })
            })
            .map_err(|e| (self.noter)(&format!("GitHub ({depot}), sans l'API : {e}")))
            .ok()
    }
    fn recevoir(&self, p: &Publiee, nom: &str, dossier: &Path) -> Rendu<PathBuf> {
        let trouve = p.fichiers.iter().find(|f| f.0 == nom).map(|f| (f.1.clone(), f.2.clone()));
        let trouve = trouve.or_else(|| (!p.dossier.is_empty()).then(|| (format!("{}/{nom}", p.dossier), String::new())));
        let (adresse, voulue) = trouve.filter(|x| x.0.starts_with("https://github.com/")).ok_or_else(|| tf("Fichier %1 introuvable sur GitHub.", &[&nom]))?;
        let f = dossier.join(nom);
        self.m.telecharger(&adresse, &f)?;
        if let Some(v) = voulue.strip_prefix("sha256:").filter(|v| v.len() == 64) {
            if !empreinte(&f).is_some_and(|e| e.eq_ignore_ascii_case(v)) {
                return Err(tf("Téléchargement de %1 corrompu (empreinte SHA-256 incorrecte).", &[&nom]));
            }
        }
        Ok(f)
    }

    fn fermer_spotify(&self) -> Rendu<()> {
        if !self.m.ouvert() {
            return Ok(());
        }
        self.etape(t("Fermeture de Spotify"));
        self.m.fermer();
        for _ in 0..40 {
            if !self.m.ouvert() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Err(t("Impossible de fermer Spotify. Ferme-le à la main puis relance."))
    }
    fn installer_spotify(&self) -> Rendu<()> {
        if crate::maj::winget_present() {
            self.etape(t("Installation de Spotify avec WinGet (1 à 2 minutes)"));
            let r = self.outil("winget.exe", &["install", "--id", "Spotify.Spotify", "--exact", "--source", "winget", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]);
            if r.is_ok() && self.l.exe().is_file() {
                return Ok(());
            }
            self.etape(t("WinGet a échoué, passage au site officiel"));
        }
        self.etape(t("Installation de Spotify avec l'installateur officiel (1 à 2 minutes)"));
        let temp = provisoire()?;
        let f = temp.0.join("SpotifySetup.exe");
        self.m.telecharger("https://download.scdn.co/SpotifySetup.exe", &f)?;
        if !self.m.signe(&f) {
            return Err(t("L'installateur téléchargé n'est pas signé par Spotify, installation annulée."));
        }
        self.outil(&f.to_string_lossy(), &["/silent"])?;
        if self.l.exe().is_file() { Ok(()) } else { Err(t("Spotify n'a pas pu être installé.")) }
    }
    fn installer_cli(&self, p: &Publiee, dossier: &Path) -> Rendu<()> {
        let genre = match std::env::var("PROCESSOR_ARCHITECTURE").as_deref() {
            Ok("ARM64") => "arm64",
            Ok("AMD64") => "x64",
            _ => "x32",
        };
        let temp = provisoire()?;
        deballer(&self.recevoir(p, &format!("spicetify-{}-windows-{genre}.zip", p.version), &temp.0)?, dossier)?;
        self.m.ajouter_chemin(dossier);
        Ok(())
    }
    /// Une copie est mise à jour par l'outil qui l'a installée. Rend le programme et sa version.
    fn cli(&mut self, derniere: Option<&Publiee>) -> Rendu<(PathBuf, String)> {
        let Some(exe) = self.l.cli() else {
            let p = derniere.ok_or_else(|| t("Spicetify n'est pas installé et GitHub est injoignable. Vérifie ta connexion Internet."))?;
            self.etape(tf("Installation de Spicetify %1", &[&p.version]));
            self.installer_cli(p, &self.l.direct)?;
            let exe = self.l.direct.join("spicetify.exe");
            let v = version_cli(self.m, &exe)?;
            return Ok((exe, v));
        };
        let avant = version_cli(self.m, &exe)?;
        let Some(p) = derniere else {
            self.hors_ligne = true;
            return Ok((exe, avant));
        };
        if pas_avant(&avant, &p.version) {
            return Ok((exe, avant));
        }
        let bas = exe.to_string_lossy().to_lowercase();
        let par = if bas.contains("\\chocolatey\\") { "Chocolatey" } else if bas.contains("\\scoop\\") { "Scoop" } else if bas.contains("\\winget\\") { "WinGet" } else { "GitHub" };
        self.etape(tf("Mise à jour de Spicetify %1 -> %2 via %3", &[&avant, &p.version, &par]));
        let mut raison = if par == "GitHub" { t("le téléchargement n'a pas marché. Réessaie plus tard") } else { tf("%1, qui a installé le tien, ne l'a pas encore ou n'a pas pu l'installer. Réessaie dans quelques jours", &[&par]) };
        let fait = match par {
            "Chocolatey" => self.par_chocolatey(&exe, &avant, &mut raison),
            "Scoop" => self.outil("scoop.cmd", &["update"]).and_then(|_| self.outil("scoop.cmd", &["update", "spicetify-cli"])).map(|_| ()),
            "WinGet" => self.outil("winget.exe", &["upgrade", "--id", "Spicetify.Spicetify", "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]).map(|_| ()),
            _ => self.installer_cli(p, exe.parent().unwrap_or(&self.l.direct)),
        };
        if let Err(e) = fait {
            (self.noter)(&format!("Mise à jour CLI : {e}"));
        }
        let v = version_cli(self.m, &exe)?;
        if plus_recent(&v, &avant) != Some(true) {
            self.gardes.push(tf("Spicetify %1 n'est pas installé : %2", &[&p.version, &raison]));
        }
        Ok((exe, v))
    }
    fn par_chocolatey(&self, exe: &Path, ici: &str, raison: &mut String) -> Rendu<()> {
        let choco = exe.with_file_name("choco.exe");
        let (_, v) = self.outil(&choco.to_string_lossy(), &["search", "spicetify-cli", "--exact", "-r"])?;
        let la = v.iter().find_map(|l| l.strip_prefix("spicetify-cli|")).and_then(|l| l.split('|').next()).unwrap_or("").to_string();
        if plus_recent(&la, ici) != Some(true) {
            self.etape(t("Nouvelle version pas encore disponible sur Chocolatey"));
            *raison = t("Chocolatey, qui a installé le tien, ne l'a pas encore. Réessaie dans quelques jours");
            return Ok(());
        }
        self.etape(t("Accepte la demande administrateur de Windows (Chocolatey)"));
        self.m.chocolatey().map_err(|e| {
            if crate::admin::refuse(&e) {
                self.etape(t("Demande administrateur refusée"));
                *raison = t("l'autorisation de Windows a été refusée");
            }
            e
        })
    }

    /// La copie en place n'est remplacée qu'une fois la nouvelle téléchargée et vérifiée.
    fn installer_boutique(&self, p: &Publiee) -> Rendu<()> {
        let dire = |e: std::io::Error| e.to_string();
        let ici = self.l.boutique();
        let (neuf, vieux) = (ici.with_file_name("marketplace.new"), ici.with_file_name("marketplace.old"));
        let temp = provisoire()?;
        deballer(&self.recevoir(p, "marketplace.zip", &temp.0)?, &temp.0)?;
        let source = temp.0.join("marketplace-dist");
        for n in ["index.js", "extension.js", "manifest.json"] {
            if !source.join(n).is_file() {
                return Err(tf("Archive Marketplace incomplète (%1 manquant).", &[&n]));
            }
        }
        for d in [&neuf, &vieux] {
            if d.exists() {
                std::fs::remove_dir_all(d).map_err(dire)?;
            }
        }
        copier(&source, &neuf).map_err(dire)?;
        if ici.exists() {
            std::fs::rename(&ici, &vieux).map_err(dire)?;
        }
        if let Err(e) = std::fs::rename(&neuf, &ici) {
            let _ = std::fs::rename(&vieux, &ici);
            return Err(e.to_string());
        }
        let _ = std::fs::remove_dir_all(&vieux);
        Ok(())
    }
    /// L'active dans Spicetify, sans jamais remplacer un thème déjà en place. Vrai : il faut réappliquer.
    fn activer_boutique(&self, exe: &Path) -> Rendu<bool> {
        if self.l.configure("AdditionalOptions", "custom_apps").split('|').any(|a| a.eq_ignore_ascii_case("marketplace")) {
            return Ok(false);
        }
        let exe = exe.to_string_lossy();
        self.outil(&exe, &["config", "custom_apps", "marketplace", "inject_css", "1", "replace_colors", "1"])?;
        if self.outil(&exe, &["path", "-s"])?.0 != 0 {
            let theme = self.l.donnees.join("Themes\\marketplace");
            std::fs::create_dir_all(&theme).map_err(|e| e.to_string())?;
            self.m.telecharger("https://raw.githubusercontent.com/spicetify/marketplace/main/resources/color.ini", &theme.join("color.ini"))?;
            self.outil(&exe, &["config", "current_theme", "marketplace"])?;
        }
        Ok(true)
    }
    fn boutique(&mut self, exe: &Path, derniere: Option<&Publiee>) -> Rendu<bool> {
        let ici = self.l.version_boutique();
        let mut change = false;
        match (derniere, &ici) {
            (None, None) => return Ok(false),
            (None, _) => {}
            (Some(p), Some(v)) if pas_avant(v, &p.version) => {}
            (Some(p), _) => {
                self.etape(tf("Téléchargement de Marketplace %1", &[&p.version]));
                match self.installer_boutique(p) {
                    Ok(()) => change = true,
                    Err(e) => {
                        (self.noter)(&format!("Marketplace : {e}"));
                        if self.l.version_boutique().is_none() {
                            return Err(tf("Marketplace n'a pas pu être installé : %1", &[&e]));
                        }
                        self.gardes.push(tf("Marketplace %1 n'a pas pu être installé, l'ancienne version est gardée. Réessaie plus tard", &[&p.version]));
                    }
                }
            }
        }
        Ok(self.activer_boutique(exe)? || change)
    }

    fn plan(&self, cli: &str, refaire: bool) -> Rendu<Vec<&'static str>> {
        plan(self.l.applis(), &self.l.version_spotify(), &self.l.configure("Backup", "version"), &self.l.configure("Backup", "with"), cli, refaire)
    }
    fn appliquer(&mut self, exe: &Path, cli: &str, refaire: bool) -> Rendu<()> {
        let plan = self.plan(cli, refaire)?;
        if plan.is_empty() {
            return Ok(());
        }
        self.fermer_spotify()?;
        self.etape(tf("Application dans Spotify (spicetify %1)", &[&plan.join(" ")]));
        let args: Vec<&str> = ["-n"].into_iter().chain(plan).collect();
        let (code, v) = self.outil(&exe.to_string_lossy(), &args)?;
        // Le résultat réel compte, pas seulement le code de sortie.
        if code != 0 || !self.plan(cli, false).is_ok_and(|p| p.is_empty()) {
            return Err(tf("Spicetify n'a pas pu modifier Spotify. %1", &[v.last().unwrap_or(&String::new())]));
        }
        self.applique = true;
        Ok(())
    }
    /// Les fichiers d'origine de Spotify reviennent. Le thème et les extensions restent rangés, pour pouvoir les remettre.
    fn revenir(&self) -> Rendu<()> {
        let exe = self.l.cli().ok_or_else(|| t("Spicetify n'est pas installé."))?;
        if self.l.applis() == "Origine" {
            return Ok(());
        }
        if self.l.configure("Backup", "version") != self.l.version_spotify() {
            return Err(t("La sauvegarde Spicetify ne correspond plus à Spotify. Réinstalle Spotify : il redeviendra normal."));
        }
        self.fermer_spotify()?;
        self.etape(t("Remise en place du Spotify normal"));
        let (code, v) = self.outil(&exe.to_string_lossy(), &["-n", "restore"])?;
        if code != 0 || self.l.applis() != "Origine" {
            return Err(tf("Spicetify n'a pas pu remettre Spotify. %1", &[v.last().unwrap_or(&String::new())]));
        }
        Ok(())
    }

    fn tout(&mut self, retour: bool, ouvrir: bool) -> Rendu<(&'static str, String)> {
        let rouvrir = |s: &Self| {
            if ouvrir && !s.m.ouvert() {
                s.m.ouvrir(&s.l.exe());
            }
        };
        if retour {
            let etait = self.m.ouvert();
            self.revenir()?;
            if etait {
                rouvrir(self);
            }
            return Ok(("done", t("Spotify est revenu à sa version normale")));
        }
        if !self.l.exe().is_file() {
            if self.m.du_store() {
                return Err(t("Spotify vient du Microsoft Store, une version que Spicetify gère mal. Désinstalle-la puis relance : la version classique sera installée."));
            }
            self.installer_spotify()?;
        }
        // Spicetify a besoin que Spotify ait été ouvert et connecté au moins une fois.
        if self.l.version_spotify().is_empty() {
            self.m.ouvrir(&self.l.exe());
            return Ok(("login", t("Connecte-toi à Spotify")));
        }
        let derniere = self.derniere("spicetify/cli");
        let (exe, version) = self.cli(derniere.as_ref())?;
        let derniere = self.derniere("spicetify/marketplace");
        let change = self.boutique(&exe, derniere.as_ref())?;
        self.appliquer(&exe, &version, change)?;
        rouvrir(self);
        Ok(if self.l.version_boutique().is_none() {
            ("error", t("Spicetify est en place, mais sa boutique Marketplace n'a pas pu être téléchargée. Réessaie plus tard"))
        } else if !self.gardes.is_empty() {
            ("kept", self.gardes.join(". "))
        } else if self.hors_ligne && !self.applique {
            ("kept", t("GitHub est injoignable, rien n'a changé. Vérifie ta connexion Internet"))
        } else {
            ("done", t("Terminé"))
        })
    }
    fn faire(&mut self, retour: bool, ouvrir: bool) -> (&'static str, String) {
        let etait = self.m.ouvert();
        self.tout(retour, ouvrir).unwrap_or_else(|e| {
            (self.noter)(&format!("Arrêt [ERREUR] {e}"));
            if etait && ouvrir && !self.m.ouvert() && self.l.exe().is_file() {
                self.m.ouvrir(&self.l.exe());
            }
            ("error", e)
        })
    }
}
fn copier(de: &Path, vers: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(vers)?;
    for f in std::fs::read_dir(de)? {
        let f = f?;
        let la = vers.join(f.file_name());
        if f.file_type()?.is_dir() { copier(&f.path(), &la)? } else { std::fs::copy(f.path(), la).map(|_| ())? }
    }
    Ok(())
}

// ------------------------------------------------ Le deuxième Opti Monor ------

fn apres(args: &[String], nom: &str) -> Option<String> {
    args.iter().position(|a| a == nom).and_then(|i| args.get(i + 1)).cloned()
}
fn dossier_du_travail() -> Option<Dossier> {
    apres(&std::env::args().collect::<Vec<_>>(), "--dossier").map(|d| Dossier(d.into()))
}
fn ecrire_suivi(d: &Dossier, etat: &str, texte: &str) {
    let _ = std::fs::write(d.donnee(SUIVI), json!({ "State": etat, "Text": texte, "Pid": std::process::id() }).to_string());
}
/// Lancé avec « --spicetify » : fait le travail et rend vrai. Sinon, ce lancement est ordinaire. La langue n'est pas chargée : ce qui s'écrit reste en français.
pub fn executer(args: &[String]) -> bool {
    let (Some(quoi), Some(d)) = (apres(args, "--spicetify"), apres(args, "--dossier").map(|d| Dossier(d.into()))) else { return false };
    if !d.donnee("x").parent().is_some_and(|p| p.is_dir()) {
        return true;
    }
    // À blanc, ce travail se joue sans rien lancer.
    if args.iter().any(|a| a == "--a-blanc") {
        jouer(&d);
        return true;
    }
    let _ = std::fs::write(d.donnee(JOURNAL), format!("\u{feff}SPICETIFY AUTO - {}\r\n", date_ici().replace('T', " ")));
    let noter = |s: &str| {
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(d.donnee(JOURNAL)) {
            let _ = f.write_all(format!("{}  {s}\r\n", &date_ici()[11..]).as_bytes());
        }
    };
    let suivre = |etat: &str, texte: &str| ecrire_suivi(&d, etat, texte);
    let mut w = Travail { m: &Vrai { debut: Instant::now() }, l: Lieux::ici(), suivre: &suivre, noter: &noter, applique: false, hors_ligne: false, gardes: vec![] };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.faire(quoi == "retour", !args.iter().any(|a| a == "--sans-ouvrir"))));
    let (etat, texte) = r.unwrap_or(("error", t("Ce travail s'est arrêté avant la fin.")));
    noter(&format!("{etat} : {texte}"));
    suivre(etat, &texte);
    true
}
/// Lance ce travail à part. Rend son numéro de processus.
pub fn lancer(d: &Dossier, retour: bool, ouvrir: bool) -> Rendu<u32> {
    let _ = std::fs::remove_file(d.donnee(SUIVI));
    if pc::a_blanc() {
        let _ = effet(&format!("spicetify {} {}", if retour { "retour" } else { "poser" }, if ouvrir { "puis ouvrir Spotify" } else { "sans ouvrir Spotify" }), || Ok::<(), String>(()));
        let d = d.clone();
        std::thread::spawn(move || jouer(&d));
        return Ok(std::process::id());
    }
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.args(["--spicetify", if retour { "retour" } else { "poser" }, "--dossier"]).arg(&d.0).creation_flags(0x0800_0000);
    if !ouvrir {
        c.arg("--sans-ouvrir");
    }
    effet("spicetify", || c.spawn().map(|p| p.id()))
}
/// Pendant un essai : les mêmes étapes, sans rien faire.
fn jouer(d: &Dossier) {
    for s in ["Installation de Spicetify 2.46.7", "Application dans Spotify (spicetify backup apply)", "Modification des fichiers de Spotify : 42 %"] {
        ecrire_suivi(d, "work", s);
        std::thread::sleep(Duration::from_millis(900));
    }
    ecrire_suivi(d, "done", "Terminé");
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suivi {
    /// work, done, login, kept, error ; vide : rien d'écrit.
    pub etat: String,
    /// En français, tel qu'il est écrit.
    pub texte: String,
    pub pid: u32,
}
pub fn suivi(d: &Dossier) -> Suivi {
    let v = std::fs::read(d.donnee(SUIVI)).ok().and_then(|o| serde_json::from_slice::<Value>(o.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&o)).ok()).unwrap_or_default();
    Suivi { etat: mot(&v["State"]), texte: mot(&v["Text"]), pid: v["Pid"].as_u64().unwrap_or(0) as u32 }
}
/// Ce numéro est encore celui d'un travail à nous : le deuxième Opti Monor, ou le PowerShell de la 1.11.3.
pub fn en_marche(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let nous = std::env::current_exe().ok().and_then(|e| Some(e.file_stem()?.to_string_lossy().into_owned())).unwrap_or_default();
    systeme::processus(&["powershell", &nous]).iter().any(|p| p.numero == pid)
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// Un faux Spotify et un faux Spicetify, dans un dossier d'essai : le vrai n'est ni lu, ni fermé, ni modifié, et rien n'est téléchargé.
    struct Faux {
        base: PathBuf,
        actes: RefCell<Vec<String>>,
        ouvert: Cell<bool>,
        store: Cell<bool>,
        /// Spicetify n'y arrive pas.
        refus: Cell<bool>,
        /// Pas d'Internet.
        coupe: Cell<bool>,
        /// L'API de GitHub est saturée : il reste sa page.
        sature: Cell<bool>,
        abime: Cell<bool>,
        boutique_en_panne: Cell<bool>,
        choco: RefCell<String>,
        avec_boutique: Cell<bool>,
        sauvegarde: RefCell<(String, String)>,
    }
    impl Faux {
        fn neuf(nom: &str) -> Faux {
            let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("essai-spotify-{nom}"));
            let _ = std::fs::remove_dir_all(&base);
            std::fs::create_dir_all(&base).unwrap();
            Faux { base, actes: vec![].into(), ouvert: false.into(), store: false.into(), refus: false.into(), coupe: false.into(), sature: false.into(), abime: false.into(), boutique_en_panne: false.into(), choco: String::new().into(), avec_boutique: true.into(), sauvegarde: Default::default() }
        }
        fn lieux(&self, chemins: Vec<PathBuf>) -> Lieux {
            Lieux { spotify: self.base.join("Roaming\\Spotify"), direct: self.base.join("Local\\spicetify"), donnees: self.base.join("Roaming\\spicetify"), chemins }
        }
        fn acte(&self, s: impl Into<String>) {
            self.actes.borrow_mut().push(s.into());
        }
        fn mettre(&self, f: &str, texte: &str) {
            let f = self.base.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, texte).unwrap();
        }
        /// Les fichiers d'origine : des « .spa ».
        fn spotify(&self) {
            let _ = std::fs::remove_dir_all(self.base.join("Roaming\\Spotify\\Apps"));
            self.mettre("Roaming\\Spotify\\Spotify.exe", "");
            self.mettre("Roaming\\Spotify\\Apps\\xpui.spa", "");
        }
        fn version(&self, v: &str) {
            self.mettre("Roaming\\Spotify\\prefs", &format!("autre=1\napp.last-launched-version=\"{v}\"\n"));
        }
        fn sauver(&self, version: &str, avec: &str) {
            *self.sauvegarde.borrow_mut() = (version.into(), avec.into());
            self.configurer();
        }
        fn configurer(&self) {
            let (v, a) = self.sauvegarde.borrow().clone();
            self.mettre("Roaming\\spicetify\\config-xpui.ini", &format!("\u{feff}[AdditionalOptions]\r\ncustom_apps = {}\r\n\r\n[Backup]\r\nversion = {v}\r\nwith    = {a}\r\n", if self.avec_boutique.get() { "autre|marketplace" } else { "" }));
        }
        fn boutique(&self, v: &str) {
            self.mettre("Roaming\\spicetify\\CustomApps\\marketplace\\extension.js", &format!("window.Marketplace={{a:1,version:\"{v}\"}}"));
        }
        fn archive(&self, nom: &str) -> PathBuf {
            let source = self.base.join(format!("source-{nom}"));
            if nom.starts_with("spicetify") {
                std::fs::create_dir_all(&source).unwrap();
                std::fs::write(source.join("spicetify.exe"), "2.47.0").unwrap();
            } else {
                let d = source.join("marketplace-dist");
                std::fs::create_dir_all(&d).unwrap();
                for (n, t) in [("index.js", ""), ("manifest.json", "{}"), ("extension.js", "window.Marketplace={a:1,version:\"1.0.13\"}")] {
                    std::fs::write(d.join(n), t).unwrap();
                }
            }
            let zip = self.base.join(nom);
            let r = pc::commande(&pc::systeme32("tar.exe"), &["-a", "-cf", &zip.to_string_lossy(), "-C", &source.to_string_lossy(), "."], 60).unwrap();
            assert_eq!(r.code, 0, "{}", r.erreur);
            zip
        }
        fn travail(&self, l: Lieux, retour: bool, ouvrir: bool) -> String {
            self.actes.borrow_mut().clear();
            let mut w = Travail { m: self, l, suivre: &|_, _| {}, noter: &|_| {}, applique: false, hors_ligne: false, gardes: vec![] };
            let (etat, texte) = w.faire(retour, ouvrir);
            format!("{etat} [{}]{}", self.actes.borrow().join(", "), if matches!(etat, "error" | "kept") { format!(" {texte}") } else { String::new() })
        }
        fn poser(&self) -> String {
            self.travail(self.lieux(vec![]), false, false)
        }
        fn revenir(&self) -> String {
            self.travail(self.lieux(vec![]), true, true)
        }
        fn lu(&self) -> String {
            let v = lire_avec(&self.lieux(vec![]), self).unwrap();
            ["Spotify", "Exe", "Store", "Cli", "Marketplace", "Apps", "BackupVersion", "BackupWith"].map(|k| if k == "Exe" { vrai(&v[k]).to_string() } else { mot(&v[k]) }).join("|")
        }
    }
    const COMPLET: &str = "https://github.com/spicetify";
    impl Monde for Faux {
        fn page(&self, adresse: &str) -> Rendu<Reponse> {
            if self.coupe.get() {
                return Err("coupé".into());
            }
            let cli = adresse.contains("/cli/");
            let (v, depot) = if cli { ("2.47.0", "cli") } else { ("1.0.13", "marketplace") };
            if adresse.starts_with("https://api.github.com/") {
                if self.sature.get() {
                    return Err("403".into());
                }
                let nom = if cli { format!("spicetify-{v}-windows-x64.zip") } else { "marketplace.zip".into() };
                let sha = if self.abime.get() { "0".repeat(64) } else { empreinte(&self.archive(&nom)).unwrap() };
                let r = json!({ "tag_name": format!("v{v}"), "assets": [{ "name": nom, "browser_download_url": format!("{COMPLET}/{depot}/releases/download/v{v}/{nom}"), "digest": format!("sha256:{sha}") }] });
                return Ok(Reponse { octets: r.to_string().into_bytes(), adresse: adresse.into(), ..Default::default() });
            }
            Ok(Reponse { adresse: format!("{COMPLET}/{depot}/releases/tag/v{v}"), ..Default::default() })
        }
        fn telecharger(&self, adresse: &str, vers: &Path) -> Rendu<()> {
            let nom = adresse.rsplit('/').next().unwrap();
            if self.boutique_en_panne.get() && nom == "marketplace.zip" {
                return Err("coupé".into());
            }
            self.acte(format!("recevoir {nom}"));
            if !nom.ends_with(".zip") {
                return std::fs::write(vers, "x").map_err(|e| e.to_string());
            }
            let f = self.base.join(nom);
            let f = if f.is_file() { f } else { self.archive(nom) };
            std::fs::copy(f, vers).map(|_| ()).map_err(|e| e.to_string())
        }
        fn lancer(&self, exe: &str, args: &[&str], ligne: &mut dyn FnMut(&str)) -> Rendu<i32> {
            let nom = exe.rsplit('\\').next().unwrap();
            if args == ["--version"] {
                ligne(&std::fs::read_to_string(exe).map_err(|e| e.to_string())?);
                return Ok(0);
            }
            if args.contains(&"Spotify.Spotify") || nom == "SpotifySetup.exe" {
                self.acte("installer Spotify");
                self.spotify();
                return Ok(0);
            }
            if nom != "spicetify.exe" {
                self.acte(format!("{nom} {}", args[0]));
                ligne(&format!("spicetify-cli|{}", self.choco.borrow()));
                return Ok(0);
            }
            self.acte(args.join(" "));
            match args {
                ["config", "custom_apps", ..] => {
                    self.avec_boutique.set(true);
                    self.configurer();
                }
                // Aucun thème en place.
                ["path", ..] => return Ok(1),
                ["-n", .., fin] => {
                    let apps = self.base.join("Roaming\\Spotify\\Apps");
                    let _ = std::fs::remove_dir_all(&apps);
                    if self.refus.get() || *fin != "apply" {
                        self.mettre("Roaming\\Spotify\\Apps\\xpui.spa", "");
                    } else {
                        std::fs::create_dir_all(apps.join("xpui")).unwrap();
                        ligne("- Extraction");
                        ligne("[12/306] fichier");
                        self.sauver(&self.lieux(vec![]).version_spotify(), &std::fs::read_to_string(exe).unwrap());
                    }
                    if self.refus.get() {
                        ligne("fatal  Spotify inconnu");
                        return Ok(1);
                    }
                }
                _ => {}
            }
            Ok(0)
        }
        fn du_store(&self) -> bool {
            self.store.get()
        }
        fn ouvert(&self) -> bool {
            self.ouvert.get()
        }
        fn fermer(&self) {
            self.acte("fermer");
            self.ouvert.set(false);
        }
        fn ouvrir(&self, exe: &Path) {
            self.acte(format!("ouvrir {}", exe.file_name().unwrap().to_string_lossy()));
            self.ouvert.set(true);
        }
        fn signe(&self, _: &Path) -> bool {
            true
        }
        fn ajouter_chemin(&self, d: &Path) {
            self.acte(format!("chemin {}", d.strip_prefix(&self.base).unwrap().display()));
        }
        fn chocolatey(&self) -> Rendu<()> {
            self.acte("autorisation");
            Err("Autorisation administrateur refusée : rien n'a été changé.".into())
        }
    }

    #[test]
    fn du_pc_vide_au_retour() {
        let f = Faux::neuf("suite");
        assert_eq!(f.lu(), "|false|False|||||".replace("False", &mot(&json!(false))));
        f.store.set(true);
        assert_eq!(f.poser(), "error [] Spotify vient du Microsoft Store, une version que Spicetify gère mal. Désinstalle-la puis relance : la version classique sera installée.");
        f.store.set(false);
        let r = f.poser();
        assert!(r.starts_with("login [") && r.ends_with("installer Spotify, ouvrir Spotify.exe]"), "{r}");
        // Connecté : tout est ajouté, et la boutique est activée sans thème en place.
        f.version("1.3.14.3042.gabc");
        f.avec_boutique.set(false);
        f.configurer();
        assert_eq!(f.travail(f.lieux(vec![]), false, true), "done [recevoir spicetify-2.47.0-windows-x64.zip, chemin Local\\spicetify, recevoir marketplace.zip, config custom_apps marketplace inject_css 1 replace_colors 1, path -s, recevoir color.ini, config current_theme marketplace, fermer, -n backup apply, ouvrir Spotify.exe]");
        assert_eq!(f.lu(), format!("1.3.14.3042.gabc|true|{}|2.47.0|1.0.13|Modifie|1.3.14.3042.gabc|2.47.0", mot(&json!(false))));
        assert_eq!(f.poser(), "done []");
        // Une version de Spicetify plus ancienne : remplacée sur place, puis réappliquée.
        f.ouvert.set(false);
        f.mettre("Local\\spicetify\\spicetify.exe", "2.46.0");
        f.sauver("1.3.14.3042.gabc", "2.46.0");
        assert_eq!(f.poser(), "done [recevoir spicetify-2.47.0-windows-x64.zip, chemin Local\\spicetify, -n restore backup apply]");
        // Spotify s'est mis à jour tout seul.
        f.spotify();
        f.version("1.3.15.1.gdef");
        assert_eq!(f.poser(), "done [-n backup apply]");
        f.ouvert.set(true);
        assert_eq!(f.revenir(), "done [fermer, -n restore, ouvrir Spotify.exe]");
        assert!(f.lu().contains("|Origine|1.3.15.1.gdef|"));
        f.ouvert.set(false);
        assert_eq!(f.revenir(), "done []");
        assert_eq!(f.poser(), "done [-n backup apply]");
        assert_eq!(f.revenir(), "done [-n restore]");
        f.poser();
        f.version("1.3.16.1.gfff");
        assert_eq!(f.revenir(), "error [] La sauvegarde Spicetify ne correspond plus à Spotify. Réinstalle Spotify : il redeviendra normal.");
        f.spotify();
        f.refus.set(true);
        assert_eq!(f.poser(), "error [-n backup apply] Spicetify n'a pas pu modifier Spotify. fatal  Spotify inconnu");
        f.refus.set(false);
        f.coupe.set(true);
        assert_eq!(f.poser(), "done [-n backup apply]");
        assert_eq!(f.poser(), "kept [] GitHub est injoignable, rien n'a changé. Vérifie ta connexion Internet");
        std::fs::remove_dir_all(f.base.join("Roaming\\spicetify\\CustomApps")).unwrap();
        assert_eq!(f.poser(), "error [] Spicetify est en place, mais sa boutique Marketplace n'a pas pu être téléchargée. Réessaie plus tard");
        std::fs::remove_dir_all(f.base.join("Local")).unwrap();
        assert_eq!(f.poser(), "error [] Spicetify n'est pas installé et GitHub est injoignable. Vérifie ta connexion Internet.");
        let _ = std::fs::remove_dir_all(&f.base);
    }

    #[test]
    fn github_et_les_autres_sources() {
        let f = Faux::neuf("sources");
        f.spotify();
        f.version("1.3.14.3042.gabc");
        std::fs::remove_dir_all(f.base.join("Roaming\\Spotify\\Apps")).unwrap();
        std::fs::create_dir_all(f.base.join("Roaming\\Spotify\\Apps\\xpui")).unwrap();
        f.boutique("1.0.13");
        // L'API saturée : la page suffit, et le fichier garde sa vraie adresse.
        f.sature.set(true);
        f.mettre("ailleurs\\spicetify.exe", "2.40.0");
        f.sauver("1.3.14.3042.gabc", "2.47.0");
        let ailleurs = || f.lieux(vec![f.base.join("ailleurs")]);
        assert_eq!(f.travail(ailleurs(), false, false), "done [recevoir spicetify-2.47.0-windows-x64.zip, chemin ailleurs]");
        assert!(!f.base.join("Local").exists());
        // Un fichier abîmé n'est jamais mis en place.
        f.sature.set(false);
        f.abime.set(true);
        f.mettre("ailleurs\\spicetify.exe", "2.40.0");
        f.sauver("1.3.14.3042.gabc", "2.40.0");
        assert_eq!(f.travail(ailleurs(), false, false), "kept [recevoir spicetify-2.47.0-windows-x64.zip] Spicetify 2.47.0 n'est pas installé : le téléchargement n'a pas marché. Réessaie plus tard");
        assert_eq!(std::fs::read_to_string(f.base.join("ailleurs\\spicetify.exe")).unwrap(), "2.40.0");
        f.abime.set(false);
        // L'outil qui a installé Spicetify est en retard : l'ancienne version reste, et c'est dit.
        f.sauver("1.3.14.3042.gabc", "2.46.0");
        *f.choco.borrow_mut() = "2.46.0".into();
        let par = |d: &str| {
            f.mettre(&format!("{d}\\bin\\spicetify.exe"), "2.46.0");
            f.travail(f.lieux(vec![f.base.join(d).join("bin")]), false, false)
        };
        assert_eq!(par("chocolatey"), "kept [choco.exe search] Spicetify 2.47.0 n'est pas installé : Chocolatey, qui a installé le tien, ne l'a pas encore. Réessaie dans quelques jours");
        assert_eq!(par("WinGet"), "kept [winget.exe upgrade] Spicetify 2.47.0 n'est pas installé : WinGet, qui a installé le tien, ne l'a pas encore ou n'a pas pu l'installer. Réessaie dans quelques jours");
        assert_eq!(par("scoop"), "kept [scoop.cmd update, scoop.cmd update] Spicetify 2.47.0 n'est pas installé : Scoop, qui a installé le tien, ne l'a pas encore ou n'a pas pu l'installer. Réessaie dans quelques jours");
        *f.choco.borrow_mut() = "2.47.0".into();
        assert_eq!(par("chocolatey"), "kept [choco.exe search, autorisation] Spicetify 2.47.0 n'est pas installé : l'autorisation de Windows a été refusée");
        // La boutique n'arrive pas : l'ancienne est gardée.
        f.boutique("1.0.12");
        f.boutique_en_panne.set(true);
        f.mettre("ailleurs\\spicetify.exe", "2.47.0");
        f.sauver("1.3.14.3042.gabc", "2.47.0");
        assert_eq!(f.travail(ailleurs(), false, false), "kept [] Marketplace 1.0.13 n'a pas pu être installé, l'ancienne version est gardée. Réessaie plus tard");
        let _ = std::fs::remove_dir_all(&f.base);
    }

    #[test]
    fn phrases() {
        let pc = json!({ "Spotify": "1.3.14.3042.gfdd7", "Exe": "x", "Store": false, "Cli": "2.46.7", "Marketplace": "1.0.12", "Apps": "Modifie", "BackupVersion": "1.3.14.3042.gfdd7", "BackupWith": "2.46.7" });
        let lu = |v: &str, m: &str| json!({ "Version": v, "Marketplace": m });
        let avec = |c: &[(&str, Value)]| c.iter().fold(pc.clone(), |mut v, (k, x)| {
            v[*k] = x.clone();
            v
        });
        let dire = |s: &Value, l: Value| {
            let e = etat(s, &l, false);
            (e.cas, e.nouveau, e.phrase())
        };
        let bon = lu("2.46.7", "1.0.12");
        assert_eq!(dire(&pc, bon.clone()), (Cas::Pret, false, "Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12.".into()));
        assert_eq!(dire(&pc, lu("2.47.0", "1.0.12")), (Cas::Pret, true, "Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12. Spicetify 2.47.0 disponible.".into()));
        assert_eq!(dire(&pc, lu("2.47.0", "1.0.13")).2, "Spotify 1.3.14.3042, Spicetify 2.46.7, Marketplace 1.0.12. Spicetify 2.47.0 et Marketplace 1.0.13 disponibles.");
        assert_eq!(dire(&avec(&[("Apps", json!("Origine")), ("BackupVersion", json!("1.3.13.1.gabc"))]), bon.clone()), (Cas::Parti, true, "Spotify s'est mis à jour en 1.3.14.3042 et a perdu sa personnalisation. Tes thèmes et extensions sont gardés.".into()));
        assert_eq!(dire(&avec(&[("Apps", json!("Origine"))]), bon.clone()).0, Cas::Normal);
        assert_eq!(dire(&avec(&[("Marketplace", json!(""))]), bon.clone()).0, Cas::Incomplet);
        assert_eq!(dire(&avec(&[("Spotify", json!("")), ("Store", json!(true)), ("Cli", json!(""))]), bon.clone()).0, Cas::Store);
        assert_eq!(dire(&avec(&[("Cli", json!(""))]), bon), (Cas::Absent, false, "Spotify 1.3.14.3042 est là, sans personnalisation.".into()));
        assert_eq!(etat(&Value::Null, &Value::Null, true).cas, Cas::Inconnu);
    }

    #[test]
    fn sortie_des_programmes() {
        assert_eq!(sans_couleurs("\u{1b}[32msuccess\u{1b}[0m  fini "), "success  fini");
        let mut v = vec![];
        lignes(Box::new(&b"un\r[1/2] a\r\n\r\ndeux"[..]), &mut |l| {
            v.push(l);
            true
        });
        assert_eq!(v, ["un", "[1/2] a", "deux"]);
        assert!(plan("Vide", "1", "1", "2", "2", false).is_err());
        assert_eq!(plan("Mixte", "1", "", "", "2", false).unwrap(), ["backup", "apply"]);
        assert_eq!(plan("Modifie", "1", "1", "2", "2", true).unwrap(), ["apply"]);
        assert!(plan("Modifie", "2", "1", "2", "2", true).is_err());
    }
}
