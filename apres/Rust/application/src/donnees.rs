//! Les fichiers de la 1.11.3 : mêmes endroits, même format. Cette version-ci les lit, et n'y écrit que ce que la personne vient de choisir.
use crate::langue::{t, tf};
use crate::affichage::Ecran;
pub use serde_json::Value;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// Pendant les essais : rien n'est lancé, arrêté ni changé dans Windows. Ce qui aurait été fait est seulement noté.
pub static A_BLANC: AtomicBool = AtomicBool::new(false);
pub static NOTES: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Tout ce qui agit hors de nos fichiers passe par ici.
pub fn effet<T: Default, E: std::fmt::Display>(quoi: &str, f: impl FnOnce() -> Result<T, E>) -> Result<T, String> {
    if A_BLANC.load(Ordering::Relaxed) {
        NOTES.lock().unwrap_or_else(|e| e.into_inner()).push(quoi.into());
        return Ok(T::default());
    }
    f().map_err(|e| e.to_string())
}

/// Les fichiers prêts pour la 1.11.3, tant qu'ils n'y ont pas été copiés.
const PREPARES: &str = "Pour MODE JEU\\Application";

/// Le programme de la 1.11.x. Il n'est plus livré avec cette version-ci, qui se passe de lui.
pub const ANCIEN: &str = "Opti Monor.exe";
/// Cette version-ci, dans son dossier.
pub const PROGRAMME: &str = "OptiMonorRust.exe";

/// Le dossier d'Opti Monor : celui de cette version-ci, ou celui de la 1.11.x posé à côté d'elle.
#[derive(Clone, Debug)]
pub struct Dossier(pub PathBuf);

impl Dossier {
    pub fn trouver(depuis: &Path) -> Option<Dossier> {
        depuis.ancestors().flat_map(|a| [a.join("MODE JEU"), a.join("Opti Monor"), a.to_path_buf()]).map(Dossier).find(Dossier::complet)
    }
    pub fn complet(&self) -> bool {
        self.exe().is_file() && self.0.join("Application").is_dir()
    }
    pub fn donnee(&self, nom: &str) -> PathBuf {
        self.0.join("Application\\Donnees").join(nom)
    }
    /// Une liste d'Opti Monor (outils, recherche, textes traduits). Celle préparée à côté de cette version passe d'abord : la 1.11.3 garde les siennes.
    pub fn catalogue(&self, nom: &str) -> PathBuf {
        let a_cote = std::env::current_exe().ok().map(|x| x.with_file_name(PREPARES).join(nom));
        a_cote.filter(|f| f.is_file()).unwrap_or_else(|| self.0.join("Application").join(nom))
    }
    pub fn batteries_exe(&self) -> PathBuf {
        self.0.join("Application\\Lanceur\\Batteries.exe")
    }
    /// La 1.11.x, qui peut être restée dans le même dossier.
    pub fn ancien(&self) -> PathBuf {
        self.0.join(ANCIEN)
    }
    /// Le programme du dossier : cette version-ci si elle y est.
    pub fn exe(&self) -> PathBuf {
        let nous = self.0.join(PROGRAMME);
        if nous.is_file() || !self.ancien().is_file() { nous } else { self.ancien() }
    }
    pub fn lire(&self, nom: &str) -> Value {
        let f = self.donnee(nom);
        // Occupé un instant (antivirus, sauvegarde en ligne) : on attend. Toujours occupé : `ecrire` ne le remplacera pas, son contenu serait perdu.
        let lu = lire_garde(&f);
        noter_occupe(&f, matches!(lu, Lu::Occupe));
        // Abîmé par un arrêt brusque du PC : la copie d'avant.
        if let Lu::Voici(v) = lu { v } else { lire_json(&avec(&f, ".bak")).unwrap_or(Value::Null) }
    }
    /// Comme Write-Json de la 1.11.3 : un fichier à part, puis l'échange d'un coup. L'ancien reste en « .bak ».
    pub fn ecrire(&self, nom: &str, v: &Value) -> std::io::Result<()> {
        let f = self.donnee(nom);
        std::fs::create_dir_all(f.parent().unwrap_or(&f))?;
        if deja_occupe(&f) {
            return Err(std::io::Error::other(occupe(&f)));
        }
        match lire_garde(&f) {
            Lu::Voici(_) => _ = std::fs::copy(&f, avec(&f, ".bak")),
            // Mis de côté, comme la 1.11.3 : quelqu'un pourra encore y retrouver quelque chose.
            Lu::Abime => _ = std::fs::rename(&f, avec(&f, ".abime")),
            Lu::Occupe => return Err(std::io::Error::other(occupe(&f))),
            Lu::Absent => {}
        }
        ecrire_json(&f, v)
    }
    pub fn options(&self) -> Value {
        let v = self.lire("options.json");
        if v.is_object() { v } else { json!({ "RechercheAuto": true }) }
    }
}
/// Ce qu'il y a dans un fichier. « Occupé » n'est pas « absent » : le prendre pour un fichier vide ferait perdre l'état d'origine du PC.
#[derive(Debug, PartialEq)]
pub enum Lu {
    Absent,
    Occupe,
    Abime,
    Voici(Value),
}
pub fn lire_garde(f: &Path) -> Lu {
    // Déjà resté occupé la fois d'avant : la fenêtre ne se fige pas à chaque lecture.
    let fois = if deja_occupe(f) { 0 } else { 20 };
    for i in 0.. {
        match std::fs::read(f) {
            Ok(o) => return json_de(&o).map_or(Lu::Abime, Lu::Voici),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Lu::Absent,
            Err(_) if i >= fois => break,
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    Lu::Occupe
}
pub fn occupe(f: &Path) -> String {
    crate::langue::tf("Le fichier %1 est utilisé par un autre programme. Ferme-le, puis réessaie.", &[&f.file_name().unwrap_or_default().to_string_lossy()])
}
/// Les fichiers dont la dernière lecture a échoué, dans tout le programme (`None`) et fil par fil : ce qui a été lu ici s'écrit souvent un peu plus tard.
static OCCUPES: std::sync::Mutex<Vec<(PathBuf, Option<std::thread::ThreadId>)>> = std::sync::Mutex::new(vec![]);
fn noter_occupe(f: &Path, oui: bool) {
    let moi = Some(std::thread::current().id());
    let mut v = OCCUPES.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|x| x.0 != f || (x.1.is_some() && x.1 != moi));
    if oui {
        v.extend([(f.to_path_buf(), None), (f.to_path_buf(), moi)]);
    }
}
fn deja_occupe(f: &Path) -> bool {
    let moi = Some(std::thread::current().id());
    OCCUPES.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|x| x.0 == f && (x.1.is_none() || x.1 == moi))
}
fn avec(f: &Path, fin: &str) -> PathBuf {
    let mut o = f.as_os_str().to_owned();
    o.push(fin);
    o.into()
}
/// Poussé jusqu'au disque dans un fichier à part, qui prend ensuite la place de l'ancien : jamais de fichier à moitié écrit.
pub fn ecrire_json(f: &Path, v: &Value) -> std::io::Result<()> {
    use std::io::Write;
    let neuf = avec(f, ".tmp");
    {
        let mut x = std::fs::File::create(&neuf)?;
        x.write_all(format!("\u{feff}{}", serde_json::to_string_pretty(v)?.replace('\n', "\r\n")).as_bytes())?;
        x.sync_all()?;
    }
    let mut r = Ok(());
    for _ in 0..6 {
        r = std::fs::rename(&neuf, f);
        if r.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(80)); // lu à cet instant par un autre programme
    }
    r
}
pub fn lire_json(f: &Path) -> Option<Value> {
    json_de(&std::fs::read(f).ok()?)
}
fn json_de(o: &[u8]) -> Option<Value> {
    serde_json::from_str(String::from_utf8_lossy(o).trim_start_matches('\u{feff}')).ok()
}

// Un tableau d'un seul élément devient parfois l'élément lui-même chez PowerShell.
pub fn liste(v: &Value) -> Vec<&Value> {
    match v {
        Value::Null => vec![],
        Value::Array(a) => a.iter().filter(|x| !x.is_null()).collect(),
        x => vec![x],
    }
}
pub fn mot(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        x => x.to_string(),
    }
}
pub fn vrai(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(_) => true,
        Value::Null => false,
    }
}
fn nombre_de(v: &Value) -> usize {
    match v {
        Value::Object(o) => o.len(),
        x => liste(x).len(),
    }
}

// --------------------------------------------------------------- Profils ------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Bureau,
    Jeu,
}
impl Mode {
    pub fn cle(self) -> &'static str {
        if self == Mode::Bureau { "Bureau" } else { "Jeu" }
    }
    /// Son nom dans une phrase.
    pub fn nom(self) -> String {
        t(if self == Mode::Bureau { "Bureautique" } else { "Jeu" })
    }
}

#[derive(Clone, Default)]
pub struct Profils(pub Value);
impl Profils {
    pub fn du_mode(&self, m: Mode) -> Vec<(String, String)> {
        liste(&self.0["Liste"]).into_iter().filter(|p| p["Mode"] == m.cle()).map(|p| (mot(&p["Id"]), mot(&p["Nom"]))).collect()
    }
    pub fn choisi(&self, m: Mode) -> &Value {
        let id = &self.0["Choix"][m.cle()];
        let du_mode = || liste(&self.0["Liste"]).into_iter().filter(|p| p["Mode"] == m.cle());
        du_mode().find(|p| p["Id"] == *id).or_else(|| du_mode().next()).unwrap_or(&Value::Null)
    }
    pub fn choisir(&mut self, m: Mode, id: &str) {
        if self.0["Choix"].is_object() {
            self.0["Choix"][m.cle()] = json!(id);
        }
    }
    pub fn trouver(&mut self, id: &str) -> Option<&mut Value> {
        let l = &mut self.0["Liste"];
        if l.is_object() {
            *l = json!([l.take()]); // un seul profil
        }
        l.as_array_mut()?.iter_mut().find(|p| mot(&p["Id"]) == id)
    }
    /// Tous, pour les changer.
    pub fn tous(&mut self) -> impl Iterator<Item = &mut Value> {
        let l = &mut self.0["Liste"];
        if l.is_object() {
            *l = json!([l.take()]);
        }
        l.as_array_mut().into_iter().flatten()
    }
    pub fn ajouter(&mut self, p: Value) {
        if !self.0.is_object() {
            self.0 = json!({ "Choix": {}, "Avant": {}, "Modeles": [] });
        }
        let _ = self.tous().count();
        match self.0["Liste"].as_array_mut() {
            Some(l) => l.push(p),
            None => self.0["Liste"] = json!([p]),
        }
    }
    /// Des réglages du profil Jeu sont encore en place, et peuvent être remis tout de suite.
    pub fn a_remettre(&self, ecrans: &[Ecran], souris: bool) -> bool {
        let a = &self.0["Avant"];
        let branche = ["Resolutions", "Ecrans", "Hdr"].iter().filter_map(|k| a[k].as_object()).flat_map(|o| o.keys()).any(|id| ecrans.iter().any(|e| e.id == *id));
        ((vrai(&a["Souris"]) || vrai(&a["Dpi"])) && souris) || branche || nombre_de(&a["Alimentation"]) > 0 || nombre_de(&a["Reglages"]) > 0
    }
}

/// Ce que le profil règle, en une phrase, pour la page d'accueil.
pub fn resume(p: &Value, ecrans: &[Ecran], config: &Value) -> String {
    let mut v = vec![];
    if vrai(&p["Souris"]["Frequence"]) {
        v.push(tf("souris %1 Hz", &[&mot(&p["Souris"]["Frequence"])]));
    }
    if vrai(&p["Souris"]["Dpi"]) {
        v.push(format!("{} DPI", mot(&p["Souris"]["Dpi"])));
    }
    for e in liste(&p["Ecrans"]["Liste"]) {
        let ici = ecrans.iter().find(|x| x.id == mot(&e["Id"]));
        if (!vrai(&e["Resolution"]) && !vrai(&e["Frequence"]) && e["Hdr"].is_null()) || (!ecrans.is_empty() && ici.is_none()) {
            continue; // rien, ou écran débranché
        }
        let mut s = ici.map_or_else(|| mot(&e["Titre"]), |x| x.titre.clone());
        if vrai(&e["Resolution"]) {
            s += &format!(" {}", mot(&e["Resolution"]).replace('x', " × "));
        }
        if vrai(&e["Frequence"]) {
            s += &format!(" {} Hz", mot(&e["Frequence"]));
        }
        if !e["Hdr"].is_null() {
            s += &t(if vrai(&e["Hdr"]) { " avec HDR" } else { " sans HDR" });
        }
        v.push(s);
    }
    if nombre_de(&p["Alimentation"]) > 0 {
        v.push(t("alimentation"));
    }
    let n = nombre_de(&p["Reglages"]["Etats"]);
    if vrai(&p["Reglages"]["Inclus"]) && n > 0 {
        v.push(tf("%1 réglages Windows", &[&n]));
    }
    if vrai(&p["Lanceur"]) {
        let nom = liste(&config["Lanceurs"]).into_iter().find(|l| l["Id"] == p["Lanceur"]).map(|l| mot(&l["Nom"])).unwrap_or_default();
        v.push(tf("services de %1 seulement", &[&nom]));
    }
    if v.is_empty() { t("Ne règle rien pour l'instant.") } else { tf("Règle : %1.", &[&v.join(", ")]) }
}

// ------------------------------------------------------------ Mode en cours ------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Situation {
    pub en_jeu: bool,
    pub services: usize,
    pub applis: usize,
    /// Le PC a redémarré pendant le mode Jeu.
    pub a_rouvrir: bool,
    /// Un jeu a changé le profil tout seul : son nom, le profil, et si le retour a déjà raté.
    pub partie: Option<(String, String, bool)>,
    /// « 14:03 » : depuis quand.
    pub depuis: String,
}

pub fn situation(d: &Dossier) -> Situation {
    let etat = lire_json(&d.0.join("etat.json"));
    let mut s = Situation::default();
    if let Some(e) = &etat {
        s.applis = liste(&e["Applis"]).into_iter().filter(|x| vrai(x)).count();
        s.services = liste(&e["Services"]).into_iter().filter(|x| vrai(x)).count();
        let meme = secondes(&mot(&e["Demarrage"])).is_some_and(|x| (x - demarrage()).abs() < 300);
        s.en_jeu = meme;
        s.a_rouvrir = !meme && s.applis > 0;
    }
    let f = d.donnee("partie.json");
    if f.is_file() {
        let p = lire_json(&f).unwrap_or(Value::Null);
        s.depuis = mot(&p["Date"]).get(11..16).unwrap_or_default().into();
        s.partie = Some(if vrai(&p["Nom"]) { (mot(&p["Nom"]), mot(&p["Profil"]), vrai(&p["Essais"])) } else { (t("Le jeu"), t("Jeu"), true) });
    }
    s
}
/// Quand le PC a démarré, en secondes depuis 1970.
pub fn demarrage() -> i64 {
    maintenant() - (unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000) as i64
}
/// « 2026-12-27T14:03:05 », à l'heure d'ici : la date d'un profil.
pub fn date_ici() -> String {
    let d = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", d.wYear, d.wMonth, d.wDay, d.wHour, d.wMinute, d.wSecond)
}
/// An, mois, jour, heure, minute et seconde, à l'heure d'ici.
pub fn heure_ici(s: i64) -> [u16; 6] {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let n = (s + 11_644_473_600) * 10_000_000;
    let f = FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&f, &mut u);
        let _ = SystemTimeToTzSpecificLocalTime(None, &u, &mut l);
    }
    [l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute, l.wSecond]
}
pub fn maintenant() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// « 2026-12-27T09:12:03.1234567Z », avec ou sans fuseau, en secondes depuis 1970.
pub fn secondes(s: &str) -> Option<i64> {
    let (date, reste) = s.trim().split_once('T')?;
    let mut d = date.splitn(3, '-').map(|x| x.parse::<i64>());
    let (a, m, j) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
    let fuseau = reste.find(['Z', '+', '-']);
    let mut h = reste[..fuseau.unwrap_or(reste.len())].split(':').map(|x| x.split('.').next().unwrap_or("").parse::<i64>());
    let (hh, mm, ss) = (h.next()?.ok()?, h.next()?.ok()?, h.next().and_then(|x| x.ok()).unwrap_or(0));
    // Jours depuis 1970, à la façon de Howard Hinnant.
    let y = if m <= 2 { a - 1 } else { a };
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + j - 1;
    let yoe = y - y.div_euclid(400) * 400;
    let jours = y.div_euclid(400) * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    let ici = jours * 86400 + hh * 3600 + mm * 60 + ss;
    Some(match fuseau.map(|i| &reste[i..]) {
        Some("Z") => ici,
        Some(f) => {
            let mut x = f[1..].split(':').map(|x| x.parse::<i64>().unwrap_or(0));
            let ecart = x.next().unwrap_or(0) * 3600 + x.next().unwrap_or(0) * 60;
            if f.starts_with('+') { ici - ecart } else { ici + ecart }
        }
        None => ici - decalage(),
    })
}
/// L'heure d'ici moins l'heure universelle, en secondes.
fn decalage() -> i64 {
    unsafe {
        use windows::Win32::System::SystemInformation::*;
        let (a, b) = (GetLocalTime(), GetSystemTime());
        let n = |x: windows::Win32::Foundation::SYSTEMTIME| x.wDay as i64 * 1440 + x.wHour as i64 * 60 + x.wMinute as i64;
        let d = n(a) - n(b);
        // Autour de minuit en fin de mois, les jours ne se suivent pas.
        60 * if d > 1440 { d - (d / 1440 + 1) * 1440 } else if d < -1440 { d + (-d / 1440 + 1) * 1440 } else { d }
    }
}

// ------------------------------------------------- Fichiers .psd1 de PowerShell ------

/// Lit les données d'un fichier `.psd1` (tables, listes, textes, nombres). Rien n'y est exécuté.
pub fn psd1(texte: &str) -> Value {
    let c: Vec<char> = texte.trim_start_matches('\u{feff}').chars().collect();
    let mut l = Lecteur { c, i: 0 };
    l.valeur().unwrap_or(Value::Null)
}
struct Lecteur {
    c: Vec<char>,
    i: usize,
}
impl Lecteur {
    fn la(&self, n: usize) -> char {
        self.c.get(self.i + n).copied().unwrap_or('\0')
    }
    /// Passe les blancs et les commentaires.
    fn blancs(&mut self, lignes: bool) {
        loop {
            match self.la(0) {
                '#' => {
                    while !matches!(self.la(0), '\n' | '\0') {
                        self.i += 1;
                    }
                }
                '<' if self.la(1) == '#' => {
                    while !(self.la(0) == '#' && self.la(1) == '>') && self.la(0) != '\0' {
                        self.i += 1;
                    }
                    self.i += 2;
                }
                '\n' | ';' if lignes => self.i += 1,
                '\n' | '\0' => return,
                x if x.is_whitespace() => self.i += 1,
                _ => return,
            }
        }
    }
    fn valeur(&mut self) -> Option<Value> {
        self.blancs(true);
        let un = self.simple()?;
        self.blancs(false);
        if self.la(0) != ',' {
            return Some(un);
        }
        let mut v = vec![un];
        while self.la(0) == ',' {
            self.i += 1;
            self.blancs(true);
            v.push(self.simple()?);
            self.blancs(false);
        }
        Some(Value::Array(v))
    }
    fn simple(&mut self) -> Option<Value> {
        match (self.la(0), self.la(1)) {
            ('@', '{') => {
                self.i += 2;
                let mut o = serde_json::Map::new();
                loop {
                    self.blancs(true);
                    if matches!(self.la(0), '}' | '\0') {
                        self.i += 1;
                        return Some(Value::Object(o));
                    }
                    let cle = if matches!(self.la(0), '\'' | '"') { mot(&self.simple()?) } else { self.nu() };
                    self.blancs(false);
                    if self.la(0) != '=' {
                        return None;
                    }
                    self.i += 1;
                    o.insert(cle, self.valeur()?);
                }
            }
            ('@', '(') => {
                self.i += 2;
                let mut v = vec![];
                loop {
                    self.blancs(true);
                    match self.la(0) {
                        ')' | '\0' => {
                            self.i += 1;
                            return Some(Value::Array(v));
                        }
                        ',' => self.i += 1,
                        _ => v.push(self.simple()?),
                    }
                }
            }
            (q @ ('\'' | '"'), _) => {
                self.i += 1;
                let mut s = String::new();
                loop {
                    match (self.la(0), self.la(1)) {
                        ('\0', _) => return None,
                        (a, b) if a == q && b == q => {
                            s.push(q);
                            self.i += 2;
                        }
                        (a, _) if a == q => {
                            self.i += 1;
                            return Some(Value::String(s));
                        }
                        (a, _) => {
                            s.push(a);
                            self.i += 1;
                        }
                    }
                }
            }
            _ => {
                let m = self.nu();
                Some(match m.to_lowercase().as_str() {
                    "" => return None,
                    "$true" => json!(true),
                    "$false" => json!(false),
                    "$null" => Value::Null,
                    n => n.parse::<i64>().map(|n| json!(n)).or_else(|_| n.parse::<f64>().map(|n| json!(n))).unwrap_or_else(|_| json!(m)),
                })
            }
        }
    }
    fn nu(&mut self) -> String {
        let debut = self.i;
        while !self.la(0).is_whitespace() && !matches!(self.la(0), '=' | ';' | ',' | ')' | '}' | '\0') {
            self.i += 1;
        }
        self.c[debut..self.i].iter().collect()
    }
}
pub fn lire_psd1(f: &Path) -> Value {
    std::fs::read_to_string(f).map(|t| psd1(&t)).unwrap_or(Value::Null)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn fichiers_powershell() {
        let v = psd1("\u{feff}@{\r\n # rien\r\n A = 'l''eau'; 'B C' = @('x', 'y')\r\n D = @(\r\n @{ N = 1.5; V = $true }\r\n @{ N = -2 }\r\n )\r\n E = 'a', 'b' # fin\r\n <# bloc\r\n #> F = $null }");
        assert_eq!(v, json!({ "A": "l'eau", "B C": ["x", "y"], "D": [{ "N": 1.5, "V": true }, { "N": -2 }], "E": ["a", "b"], "F": null }));
    }
    #[test]
    fn dates() {
        assert_eq!(secondes("1970-01-02T00:00:10Z"), Some(86410));
        assert_eq!(secondes("2026-12-27T10:00:00.1234567+01:00"), Some(1798362000));
        assert_eq!(secondes("2024-02-29T12:00:00Z"), Some(1709208000));
        assert_eq!(secondes("n'importe quoi"), None);
        assert!((secondes("2026-12-27T10:00:00").unwrap() - 1798365600).abs() <= 14 * 3600);
    }
    #[test]
    fn resume_du_profil() {
        crate::langue::forcer(None);
        let p = json!({ "Souris": { "Frequence": 1000, "Dpi": null }, "Ecrans": { "Liste": [{ "Id": "a", "Titre": "First screen", "Resolution": "2560x1440", "Frequence": 240, "Hdr": true }, { "Id": "parti", "Titre": "x", "Frequence": 60 }, { "Id": "a", "Hdr": null }] }, "Alimentation": { "Mode": "x" }, "Reglages": { "Inclus": true, "Etats": { "a": 1, "b": 2 } }, "Lanceur": "steam" });
        let e = [Ecran { id: "a".into(), titre: "First screen".into(), ..Default::default() }];
        assert_eq!(resume(&p, &e, &json!({ "Lanceurs": [{ "Id": "steam", "Nom": "Steam" }] })), "Règle : souris 1000 Hz, First screen 2560 × 1440 240 Hz avec HDR, alimentation, 2 réglages Windows, services de Steam seulement.");
        assert_eq!(resume(&json!({}), &e, &Value::Null), "Ne règle rien pour l'instant.");
    }
    /// Ouvert par un autre programme qui ne le partage pas.
    pub fn tenir(f: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().read(true).share_mode(0).open(f).unwrap()
    }
    #[test]
    fn un_fichier_occupe_n_est_pas_un_fichier_vide() {
        crate::langue::forcer(None);
        let d = Dossier(std::env::temp_dir().join(format!("opti-occupe-{}", std::process::id())));
        d.ecrire("suivi.json", &json!({ "Origine": { "a": 1 } })).unwrap();
        // Un instant : on attend.
        let tenu = tenir(&d.donnee("suivi.json"));
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(tenu);
        });
        assert_eq!(d.lire("suivi.json"), json!({ "Origine": { "a": 1 } }));
        t.join().unwrap();
        // Tout le temps : rien n'est écrit par-dessus, même si le fichier se libère entre-temps.
        let tenu = tenir(&d.donnee("suivi.json"));
        assert_eq!(d.lire("suivi.json"), Value::Null);
        assert!(d.ecrire("suivi.json", &json!({ "Origine": {} })).unwrap_err().to_string().starts_with("Le fichier suivi.json est utilisé"));
        drop(tenu);
        assert!(d.ecrire("suivi.json", &json!({ "Origine": {} })).is_err(), "ce qui a été lu était vide");
        assert_eq!(d.lire("suivi.json"), json!({ "Origine": { "a": 1 } }));
        d.ecrire("suivi.json", &json!({ "Origine": { "a": 1, "b": 2 } })).unwrap();
        assert_eq!(d.lire("suivi.json")["Origine"]["b"], 2);
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn ecriture_comme_la_1_11_3() {
        let d = Dossier(std::env::temp_dir().join(format!("opti-rust-{}", std::process::id())));
        d.ecrire("x.json", &json!({ "B": 1, "A": "é" })).unwrap();
        d.ecrire("x.json", &json!({ "B": 2 })).unwrap();
        let o = std::fs::read(d.donnee("x.json")).unwrap();
        assert!(o.starts_with(&[0xef, 0xbb, 0xbf]) && !d.donnee("x.json.tmp").exists());
        assert_eq!(lire_json(&d.donnee("x.json.bak")).unwrap(), json!({ "B": 1, "A": "é" }));
        std::fs::write(d.donnee("x.json"), "{ abîmé").unwrap();
        assert_eq!(d.lire("x.json"), json!({ "B": 1, "A": "é" }), "la copie prend le relais");
        d.ecrire("x.json", &json!({ "B": 3 })).unwrap();
        assert_eq!((std::fs::read_to_string(d.donnee("x.json.abime")).unwrap(), d.lire("x.json")), ("{ abîmé".into(), json!({ "B": 3 })));
        assert_eq!(lire_json(&d.donnee("x.json.bak")).unwrap(), json!({ "B": 1, "A": "é" }), "la bonne copie n'est pas remplacée par l'abîmée");
        std::fs::remove_dir_all(&d.0).unwrap();
    }
}
