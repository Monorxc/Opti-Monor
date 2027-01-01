//! Ce que la recherche sait trouver : applications, pages de réglages de Windows, fichiers, calculs. Rien ne sort du PC, sauf si on choisit la ligne « sur le Web ».
use crate::langue::{anglais, t, tf};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const TEXTES: &[(&str, &str)] = &[
    ("Application", "App"),
    ("Paramètres de Windows", "Windows settings"),
    ("Entrée pour copier", "Enter to copy"),
    ("Chercher « %1 » sur le Web", "Search the web for \"%1\""),
    ("Chercher « %1 » dans tous les fichiers", "Search all files for \"%1\""),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    Application,
    Reglage,
    Dossier,
    Fichier,
    Calcul,
    Web,
    Explorateur,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trouve {
    pub sorte: Sorte,
    pub nom: String,
    /// Une ligne plus pâle : le dossier d'un fichier, le résultat d'un calcul.
    pub detail: String,
    /// Ce qu'on ouvre ; pour un calcul, ce qu'on copie.
    pub ouvrir: String,
}

/// Une chose qu'on peut trouver, avec son nom déjà simplifié.
#[derive(Clone, Debug)]
pub struct Chose {
    sorte: Sorte,
    pub nom: String,
    simple: String,
    mots: &'static str,
    pub ouvrir: String,
}
impl Chose {
    pub fn nouvelle(sorte: Sorte, nom: String, mots: &'static str, ouvrir: String) -> Chose {
        Chose { sorte, simple: simplifier(&nom), nom, mots, ouvrir }
    }
}

/// Minuscules, sans accents : « Écran » se trouve avec « ecran ».
pub fn simplifier(t: &str) -> String {
    t.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'û' | 'ù' | 'ü' | 'ú' => 'u',
            'ÿ' => 'y',
            'ñ' => 'n',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// Avec une faute de frappe : montré seulement si rien ne correspond mieux.
const A_PEU_PRES: i32 = 200;
/// Plus c'est haut, mieux ça correspond. Zéro : pas du tout.
fn note(nom: &str, mots: &str, q: &str) -> i32 {
    if q.is_empty() {
        return 0;
    }
    let court = 40 - (nom.chars().count() as i32).min(40);
    if nom == q {
        return 1000;
    }
    if nom.starts_with(q) {
        return 800 + court;
    }
    let debuts = || nom.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty());
    if debuts().any(|m| m.starts_with(q)) {
        return 600 + court;
    }
    // « vsc » pour Visual Studio Code.
    let initiales: String = debuts().filter_map(|m| m.chars().next()).collect();
    if q.chars().count() >= 2 && initiales.starts_with(q) {
        return 500 + court;
    }
    // Chaque mot écrit est quelque part.
    let morceaux: Vec<&str> = q.split_whitespace().collect();
    if morceaux.len() > 1 && morceaux.iter().all(|m| nom.contains(m) || mots.contains(m)) {
        return 450 + court;
    }
    if nom.contains(q) {
        return 400 + court;
    }
    if q.chars().count() >= 3 && mots.split(' ').any(|m| m.starts_with(q)) {
        return 350 + court;
    }
    // Une lettre oubliée ou en trop : seulement si le mot commence bien.
    if q.chars().count() >= 4 && debuts().any(|m| presque(m, q)) {
        return A_PEU_PRES + court;
    }
    0
}
/// À une faute de frappe près, sur le début du mot.
fn presque(mot: &str, q: &str) -> bool {
    let (m, q): (Vec<char>, Vec<char>) = (mot.chars().collect(), q.chars().collect());
    if m.first() != q.first() || m.len() + 1 < q.len() {
        return false;
    }
    let n = m.iter().zip(&q).take_while(|x| x.0 == x.1).count();
    let suite = |a: &[char], b: &[char]| a.len() >= b.len() && a[..b.len()] == *b;
    n == q.len() || suite(m.get(n + 1..).unwrap_or(&[]), &q[n + 1..]) || suite(m.get(n + 1..).unwrap_or(&[]), &q[n..]) || suite(m.get(n..).unwrap_or(&[]), &q[n + 1..]) || (n + 2 <= m.len() && n + 2 <= q.len() && m[n] == q[n + 1] && m[n + 1] == q[n] && suite(&m[n + 2..], &q[n + 2..]))
}

/// Les réponses, les meilleures d'abord. `usages` : combien de fois chaque chose a déjà été ouverte d'ici ; `habitudes` : de partout, d'après Windows.
pub fn chercher(choses: &[Chose], q: &str, usages: &HashMap<String, u32>, habitudes: &HashMap<String, u32>, max: usize) -> Vec<Trouve> {
    let simple = simplifier(q.trim());
    if simple.is_empty() {
        return vec![];
    }
    let notes: Vec<(i32, &Chose)> = choses.iter().map(|c| (note(&c.simple, c.mots, &simple), c)).filter(|x| x.0 > 0).collect();
    let mieux = notes.iter().any(|x| x.0 > A_PEU_PRES + 40);
    let mut v: Vec<(i32, &Chose)> = notes
        .into_iter()
        .filter(|x| !mieux || x.0 > A_PEU_PRES + 40)
        .map(|(n, c)| {
            let genre = match c.sorte {
                Sorte::Application => 90,
                Sorte::Reglage => 40,
                Sorte::Dossier => 10,
                _ => 0,
            };
            // Ouverte d'ici, elle compte beaucoup ; ouverte ailleurs, un peu.
            let vu = usages.get(&c.ouvrir).map_or(0, |u| 30 + (*u as i32).min(12) * 12) + habitudes.get(&c.ouvrir).map_or(0, |u| (*u as i32).min(30) * 2);
            (n + genre + vu, c)
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.nom.cmp(&b.1.nom)));
    // Un outil de Windows est souvent aussi dans le menu Démarrer : une seule fois suffit.
    let deja: Vec<&str> = v.iter().filter(|x| x.1.sorte == Sorte::Application).map(|x| x.1.simple.as_str()).collect();
    v.retain(|x| x.1.sorte != Sorte::Reglage || !deja.contains(&x.1.simple.as_str()));
    let mut r: Vec<Trouve> = vec![];
    if let Some(x) = calculer(q) {
        let ecrit = ecrire_nombre(x);
        r.push(Trouve { sorte: Sorte::Calcul, nom: ecrit.clone(), detail: t("Entrée pour copier"), ouvrir: ecrit });
    }
    r.extend(v.into_iter().take(max).map(|(_, c)| {
        let detail = match c.sorte {
            Sorte::Application => t("Application"),
            Sorte::Reglage => t("Paramètres de Windows"),
            _ => Path::new(&c.ouvrir).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        };
        Trouve { sorte: c.sorte, nom: c.nom.clone(), detail, ouvrir: c.ouvrir.clone() }
    }));
    r
}

pub const MOTEURS: [(&str, &str); 4] = [("Google", "https://www.google.com/search?q="), ("DuckDuckGo", "https://duckduckgo.com/?q="), ("Brave", "https://search.brave.com/search?q="), ("Bing", "https://www.bing.com/search?q=")];
/// Pour une adresse : tout ce qui n'est pas une lettre ou un chiffre simple est écrit en %XX.
pub fn pour_adresse(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// Les dernières lignes, toujours là : chercher ailleurs.
pub fn ailleurs(q: &str, moteur: usize) -> Vec<Trouve> {
    let q = q.trim();
    let m = MOTEURS[moteur.min(MOTEURS.len() - 1)];
    vec![
        Trouve { sorte: Sorte::Web, nom: tf("Chercher « %1 » sur le Web", &[&q]), detail: m.0.into(), ouvrir: format!("{}{}", m.1, pour_adresse(q)) },
        Trouve { sorte: Sorte::Explorateur, nom: tf("Chercher « %1 » dans tous les fichiers", &[&q]), detail: String::new(), ouvrir: format!("search-ms:query={}", pour_adresse(q)) },
    ]
}

// ---------------------------------------------------------------- Calcul ------

/// « 12,5 × (3 + 1) » : le résultat, ou rien si ce n'est pas un calcul.
pub fn calculer(t: &str) -> Option<f64> {
    let t: Vec<char> = t.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}').map(|c| if c == ',' { '.' } else { c }).collect();
    // Un nombre seul n'est pas une question.
    let t: Vec<char> = if t.last() == Some(&'=') { t[..t.len() - 1].to_vec() } else { t };
    if !t.iter().any(char::is_ascii_digit) || !t.iter().skip(1).any(|c| "+-*/×x÷^%".contains(*c)) {
        return None;
    }
    let mut l = Lecture { t: &t, n: 0, fond: 0 };
    let r = l.somme()?;
    (l.n == t.len() && r.is_finite()).then_some(r)
}
struct Lecture<'a> {
    t: &'a [char],
    n: usize,
    fond: u32,
}
impl Lecture<'_> {
    fn voir(&self) -> char {
        self.t.get(self.n).copied().unwrap_or('\0')
    }
    fn prend(&mut self, c: &str) -> Option<char> {
        let v = self.voir();
        (v != '\0' && c.contains(v)).then(|| {
            self.n += 1;
            v
        })
    }
    fn somme(&mut self) -> Option<f64> {
        let mut a = self.produit()?;
        while let Some(o) = self.prend("+-") {
            let b = self.produit()?;
            a = if o == '+' { a + b } else { a - b };
        }
        Some(a)
    }
    fn produit(&mut self) -> Option<f64> {
        let mut a = self.signe()?;
        while let Some(o) = self.prend("*/×x÷") {
            let b = self.signe()?;
            a = if "/÷".contains(o) { a / b } else { a * b };
        }
        Some(a)
    }
    fn signe(&mut self) -> Option<f64> {
        match self.prend("+-") {
            Some('-') => Some(-self.signe()?),
            Some(_) => self.signe(),
            None => self.puissance(),
        }
    }
    fn puissance(&mut self) -> Option<f64> {
        let mut a = self.atome()?;
        while self.prend("%").is_some() {
            a /= 100.0;
        }
        if self.prend("^").is_some() {
            return Some(a.powf(self.signe()?));
        }
        Some(a)
    }
    fn atome(&mut self) -> Option<f64> {
        self.fond += 1;
        if self.fond > 200 {
            return None;
        }
        if self.prend("(").is_some() {
            let r = self.somme()?;
            return self.prend(")").map(|_| r);
        }
        let d = self.n;
        while self.voir().is_ascii_digit() || self.voir() == '.' {
            self.n += 1;
        }
        self.t[d..self.n].iter().collect::<String>().parse().ok()
    }
}
/// Avec une virgule, sans zéros inutiles.
pub fn ecrire_nombre(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    if x.abs() >= 1e15 || (x != 0.0 && x.abs() < 1e-6) {
        return format!("{x:e}");
    }
    let t = format!("{x:.8}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if anglais() { t.into() } else { t.replace('.', ",") }
}

// ------------------------------------------------------------- Le contenu ------

/// Les pages de réglages de Windows les plus utiles : nom et autres mots, en français puis en anglais, et l'adresse.
type Page = (&'static str, &'static str, &'static str, &'static str, &'static str);
const REGLAGES: &[Page] = &[
    ("Affichage", "ecran resolution luminosite hz frequence hdr echelle", "Display", "screen resolution brightness hz refresh hdr scale monitor", "display"),
    ("Affichage avancé", "frequence hz ecran rafraichissement", "Advanced display", "refresh rate hz monitor", "display-advanced"),
    ("Graphismes", "gpu carte graphique jeu fenetre", "Graphics", "gpu card game windowed", "display-advancedgraphics"),
    ("Éclairage nocturne", "lumiere bleue nuit", "Night light", "blue", "nightlight"),
    ("Son", "audio volume haut-parleur casque micro sortie entree", "Sound", "audio volume speaker headset microphone output input", "sound"),
    ("Mélangeur de volume", "son audio application", "Volume mixer", "sound audio app", "apps-volume"),
    ("Notifications", "alertes ne pas deranger", "Notifications", "alerts do not disturb", "notifications"),
    ("Alimentation et batterie", "energie veille mode performance", "Power & battery", "energy sleep performance", "powersleep"),
    ("Stockage", "disque espace nettoyer", "Storage", "disk space clean", "storagesense"),
    ("Multitâche", "ancrage bureaux alt tab", "Multitasking", "snap desktops alt tab", "multitasking"),
    ("Informations système", "version windows pc processeur memoire nom", "About this PC", "version windows processor memory name system", "about"),
    ("Bluetooth et appareils", "manette casque souris connecter", "Bluetooth & devices", "controller headset mouse pair", "bluetooth"),
    ("Imprimantes et scanners", "imprimer", "Printers & scanners", "print", "printers"),
    ("Souris", "vitesse pointeur molette bouton", "Mouse", "speed pointer wheel button", "mousetouchpad"),
    ("Clavier et saisie", "correction texte frappe", "Typing", "keyboard text autocorrect", "typing"),
    ("Réseau et Internet", "ip connexion", "Network & internet", "ip connection", "network-status"),
    ("Wi-Fi", "reseau sans fil internet", "Wi-Fi", "network wireless internet", "network-wifi"),
    ("Ethernet", "reseau cable ip dns", "Ethernet", "network cable ip dns", "network-ethernet"),
    ("VPN", "reseau prive", "VPN", "private network", "network-vpn"),
    ("Proxy", "reseau", "Proxy", "network", "network-proxy"),
    ("Personnalisation", "theme apparence", "Personalization", "theme appearance", "personalization"),
    ("Arrière-plan", "fond ecran papier peint image", "Background", "wallpaper picture", "personalization-background"),
    ("Couleurs", "sombre clair accent transparence theme", "Colors", "dark light accent transparency theme", "colors"),
    ("Thèmes", "apparence curseur", "Themes", "appearance cursor", "themes"),
    ("Écran de verrouillage", "verrou image", "Lock screen", "picture", "lockscreen"),
    ("Menu Démarrer", "start", "Start menu", "pins", "personalization-start"),
    ("Barre des tâches", "taskbar icones", "Taskbar", "icons", "taskbar"),
    ("Polices", "texte ecriture", "Fonts", "text", "fonts"),
    ("Applications installées", "desinstaller supprimer programme", "Installed apps", "uninstall remove program", "appsfeatures"),
    ("Applications par défaut", "navigateur ouvrir avec", "Default apps", "browser open with", "defaultapps"),
    ("Applications au démarrage", "demarrage lancer ouverture", "Startup apps", "boot launch", "startupapps"),
    ("Fonctionnalités facultatives", "composants", "Optional features", "components", "optionalfeatures"),
    ("Comptes", "utilisateur mot de passe", "Accounts", "user password", "yourinfo"),
    ("Options de connexion", "mot de passe code pin", "Sign-in options", "password pin", "signinoptions"),
    ("Date et heure", "fuseau horloge", "Date & time", "zone clock", "dateandtime"),
    ("Langue et région", "clavier francais anglais", "Language & region", "keyboard french english", "regionlanguage"),
    ("Mode Jeu", "game mode performances", "Game Mode", "performance", "gaming-gamemode"),
    ("Game Bar", "xbox capture enregistrement", "Game Bar", "xbox capture recording", "gaming-gamebar"),
    ("Accessibilité", "taille texte loupe contraste", "Accessibility", "text size magnifier contrast", "easeofaccess"),
    ("Effets visuels", "animations transparence", "Visual effects", "animations transparency", "easeofaccess-visualeffects"),
    ("Confidentialité et sécurité", "vie privee", "Privacy & security", "permissions", "privacy"),
    ("Autorisation du micro", "microphone confidentialite", "Microphone permission", "privacy", "privacy-microphone"),
    ("Autorisation de la caméra", "webcam confidentialite", "Camera permission", "webcam privacy", "privacy-webcam"),
    ("Sécurité Windows", "antivirus defender pare-feu", "Windows Security", "antivirus defender firewall", "windowsdefender"),
    ("Windows Update", "mise a jour", "Windows Update", "updates", "windowsupdate"),
    ("Récupération", "reinitialiser reparer", "Recovery", "reset repair", "recovery"),
    ("Activation", "licence cle", "Activation", "license key", "activation"),
];
/// D'autres outils de Windows, ouverts par leur nom.
const OUTILS: &[Page] = &[
    ("Gestionnaire des tâches", "processus memoire processeur fermer programme", "Task Manager", "process memory cpu end program", "taskmgr.exe"),
    ("Gestionnaire de périphériques", "pilote materiel", "Device Manager", "driver hardware", "devmgmt.msc"),
    ("Gestion des disques", "partition ssd", "Disk Management", "partition ssd", "diskmgmt.msc"),
    ("Services", "windows", "Services", "windows", "services.msc"),
    ("Options d'alimentation", "energie plan veille", "Power Options", "energy plan sleep", "powercfg.cpl"),
    ("Panneau de configuration", "classique", "Control Panel", "classic", "control.exe"),
    ("Connexions réseau", "carte reseau ip dns", "Network Connections", "adapter ip dns", "ncpa.cpl"),
    ("Panneau de configuration Son", "audio lecture enregistrement", "Sound control panel", "audio playback recording", "mmsys.cpl"),
    ("Propriétés système avancées", "variables memoire virtuelle", "Advanced system properties", "environment variables virtual memory", "SystemPropertiesAdvanced.exe"),
    ("Éditeur du Registre", "regedit", "Registry Editor", "regedit", "regedit.exe"),
];
pub fn reglages() -> Vec<Chose> {
    let en = anglais();
    let une = |r: &Page, ouvrir: String| Chose::nouvelle(Sorte::Reglage, if en { r.2 } else { r.0 }.into(), if en { r.3 } else { r.1 }, ouvrir);
    REGLAGES.iter().map(|r| une(r, format!("ms-settings:{}", r.4))).chain(OUTILS.iter().map(|r| une(r, r.4.into()))).collect()
}

/// Un texte donné par Windows, qu'il faut lui rendre.
fn prendre(t: PWSTR) -> Option<String> {
    unsafe {
        let r = t.to_string().ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        CoTaskMemFree(Some(t.0 as _));
        r
    }
}
pub const APPLICATIONS: &str = "shell:AppsFolder\\";
/// Le menu Démarrer contient aussi des notices et des pages Web.
fn est_application(id: &str) -> bool {
    let bas = id.to_lowercase();
    ![".chm", ".txt", ".html", ".htm", ".url", ".pdf", ".rtf"].iter().any(|x| bas.ends_with(x)) && !bas.starts_with("http")
}
/// Toutes les applications du menu Démarrer.
pub fn applications() -> Vec<Chose> {
    let mut v = vec![];
    unsafe {
        let Ok(d) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return v };
        let Ok(l) = d.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return v };
        loop {
            let mut un = [None];
            let mut lus = 0;
            if l.Next(&mut un, Some(&mut lus)).is_err() || lus == 0 {
                return v;
            }
            let Some(i) = un[0].take() else { return v };
            let nom = i.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(prendre);
            let id = i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().and_then(prendre);
            if let (Some(nom), Some(id)) = (nom, id.filter(|i| est_application(i))) {
                v.push(Chose::nouvelle(Sorte::Application, nom, "", format!("{APPLICATIONS}{id}")));
            }
        }
    }
}

/// La liste d'hier, pour que la fenêtre ne s'ouvre jamais vide : la vraie arrive juste après. Elle reste dans le dossier d'Opti Monor.
pub fn lire_liste(f: &Path) -> Vec<Chose> {
    let t = std::fs::read_to_string(f).unwrap_or_default();
    t.lines().filter_map(|l| l.split_once('\t')).map(|(nom, id)| Chose::nouvelle(Sorte::Application, nom.into(), "", format!("{APPLICATIONS}{id}"))).collect()
}
pub fn garder_liste(f: &Path, v: &[Chose]) {
    let t: String = v.iter().filter_map(|c| Some(format!("{}\t{}\n", c.nom.replace('\t', " "), c.ouvrir.strip_prefix(APPLICATIONS)?))).collect();
    if std::fs::read_to_string(f).unwrap_or_default() != t {
        let _ = std::fs::write(f, t);
    }
}

const MAX_FICHIERS: usize = 20_000;
/// Bureau, Documents, Téléchargements, Images, Vidéos, Musique : quatre dossiers de profondeur, sans ce qui est caché.
pub fn fichiers() -> Vec<Chose> {
    let de = |id: &GUID| unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().and_then(prendre).map(PathBuf::from) };
    let racines: Vec<PathBuf> = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music].iter().filter_map(de).collect();
    parcourir(&racines, 4, MAX_FICHIERS)
}
fn parcourir(racines: &[PathBuf], fond: usize, max: usize) -> Vec<Chose> {
    use std::os::windows::fs::MetadataExt;
    let mut v = vec![];
    // Un étage après l'autre : si la limite est atteinte, ce sont les plus enfouis qui manquent.
    let mut etage: Vec<PathBuf> = racines.to_vec();
    for _ in 0..fond {
        let mut suite = vec![];
        for d in &etage {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                if v.len() >= max {
                    return v;
                }
                let nom = e.file_name().to_string_lossy().into_owned();
                let Ok(m) = e.metadata() else { continue };
                // Caché, système, ou seulement en ligne (OneDrive) : le lire le ferait télécharger.
                let a = m.file_attributes();
                if a & 0x6 != 0 || a & 0x400 != 0 || nom.starts_with('.') || nom.starts_with('$') {
                    continue;
                }
                let chemin = e.path();
                if m.is_dir() {
                    if !["node_modules", "target", "__pycache__", "bin", "obj"].contains(&nom.as_str()) {
                        suite.push(chemin.clone());
                    }
                    v.push(Chose::nouvelle(Sorte::Dossier, nom, "", chemin.to_string_lossy().into_owned()));
                } else {
                    v.push(Chose::nouvelle(Sorte::Fichier, nom, "", chemin.to_string_lossy().into_owned()));
                }
            }
        }
        etage = suite;
    }
    v
}

/// Ce que Windows a déjà compté : combien de fois chaque programme a été ouvert, d'où qu'il le soit. Lu ici seulement, jamais recopié ailleurs.
pub fn habitudes() -> HashMap<String, u32> {
    use windows::Win32::System::Registry::*;
    let mut r = HashMap::new();
    unsafe {
        let mut k = HKEY::default();
        // Les programmes, puis les raccourcis : seuls les premiers portent le nom que le menu Démarrer connaît.
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist\\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\\Count"), None, KEY_READ, &mut k) != ERROR_SUCCESS {
            return r;
        }
        for n in 0.. {
            let (mut nom, mut l) = ([0u16; 1024], 1024);
            let (mut v, mut t) = ([0u8; 256], 256);
            match RegEnumValueW(k, n, Some(PWSTR(nom.as_mut_ptr())), &mut l, None, None, Some(v.as_mut_ptr()), Some(&mut t)) {
                ERROR_SUCCESS if t >= 8 => {
                    let fois = u32::from_le_bytes([v[4], v[5], v[6], v[7]]);
                    if fois > 0 {
                        r.insert(format!("{APPLICATIONS}{}", treize(&String::from_utf16_lossy(&nom[..l as usize]))), fois);
                    }
                }
                ERROR_SUCCESS | ERROR_MORE_DATA => {}
                _ => break,
            }
        }
        let _ = RegCloseKey(k);
    }
    r
}
/// Windows décale ces noms de treize lettres.
fn treize(t: &str) -> String {
    let d = |c: char, a: u8| ((c as u8 - a + 13) % 26 + a) as char;
    t.chars().map(|c| if c.is_ascii_uppercase() { d(c, b'A') } else if c.is_ascii_lowercase() { d(c, b'a') } else { c }).collect()
}

type Images0 = HashMap<String, Option<(u32, u32, Vec<u8>)>>;
/// Les images des résultats, lues à part : certaines demandent plusieurs centièmes de seconde.
pub struct Images {
    demandes: Sender<String>,
    pub pretes: Arc<Mutex<Images0>>,
}
impl Images {
    pub fn suivre(prevenir: isize, message: u32) -> Images {
        let (demandes, recues) = channel::<String>();
        let pretes: Arc<Mutex<Images0>> = Default::default();
        let p = pretes.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            for quoi in recues {
                let i = image(&quoi, 64);
                p.lock().unwrap_or_else(|e| e.into_inner()).insert(quoi, i);
                if unsafe { PostMessageW(Some(HWND(prevenir as _)), message, WPARAM(0), LPARAM(0)) }.is_err() {
                    return;
                }
            }
        });
        Images { demandes, pretes }
    }
    pub fn demander(&self, quoi: &str) {
        let _ = self.demandes.send(quoi.to_string());
    }
}
fn image(quoi: &str, cote: i32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let i: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(quoi), None).ok()?;
        let b = i.GetImage(SIZE { cx: cote, cy: cote }, SIIGBF_ICONONLY).ok()?;
        let r = pixels(b);
        let _ = DeleteObject(b.into());
        r
    }
}
fn pixels(b: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut i = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut i as *mut _ as _)) == 0 || i.bmWidth <= 0 || i.bmHeight <= 0 {
            return None;
        }
        let (l, h) = (i.bmWidth, i.bmHeight);
        let mut px = vec![0u8; (l * h * 4) as usize];
        let mut e = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr() as _), &mut e, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 {
            return None;
        }
        // Une icône sans transparence n'a que des zéros à cet endroit : elle est pleine.
        if px.iter().skip(3).step_by(4).all(|a| *a == 0) {
            px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        }
        Some((l as u32, h as u32, px))
    }
}

/// Ce qui a déjà été ouvert d'ici, et combien de fois. Gardé à côté de la barre, jamais envoyé.
pub fn lire_usages(f: &Path) -> HashMap<String, u32> {
    std::fs::read_to_string(f).unwrap_or_default().lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, q)| Some((q.to_string(), n.parse().ok()?))).collect()
}
pub fn garder_usages(f: &Path, u: &HashMap<String, u32>) -> std::io::Result<()> {
    let mut v: Vec<_> = u.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    std::fs::write(f, v.iter().take(200).map(|(q, n)| format!("{n}\t{q}\n")).collect::<String>())
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::time::Instant;
    fn app(n: &str) -> Chose {
        Chose::nouvelle(Sorte::Application, n.into(), "", n.into())
    }
    fn noms(c: &[Chose], q: &str) -> Vec<String> {
        chercher(c, q, &HashMap::new(), &HashMap::new(), 8).into_iter().map(|t| t.nom).collect()
    }
    #[test]
    fn trouver() {
        let mut c: Vec<Chose> = ["Visual Studio Code", "Brave", "Discord", "Spotify", "Éditeur de vidéos", "Paint", "Bloc-notes"].map(app).into();
        c.extend(reglages());
        c.push(Chose::nouvelle(Sorte::Fichier, "brave essai.txt".into(), "", r"C:\x\brave essai.txt".into()));
        assert_eq!(noms(&c, "vsc")[0], "Visual Studio Code");
        assert_eq!(noms(&c, "bra"), ["Brave", "brave essai.txt"]);
        assert_eq!(noms(&c, "editeur")[0], "Éditeur de vidéos");
        assert_eq!(noms(&c, "code")[0], "Visual Studio Code");
        assert_eq!(noms(&c, "spotfy"), ["Spotify"], "une lettre oubliée");
        assert_eq!(noms(&c, "dicsord"), ["Discord"], "deux lettres inversées");
        assert_eq!(noms(&c, "luminosite"), ["Affichage"], "par un autre mot");
        assert!(noms(&c, "mise a jour").contains(&"Windows Update".to_string()));
        assert!(noms(&c, "zzzz").is_empty() && noms(&c, "  ").is_empty());
    }
    #[test]
    fn les_habitudes_comptent() {
        let c: Vec<Chose> = ["Paint", "Panneau", "Parsec"].map(app).into();
        let u = HashMap::from([("Parsec".to_string(), 5)]);
        assert_eq!(chercher(&c, "pa", &u, &HashMap::new(), 8)[0].nom, "Parsec");
        assert_eq!(chercher(&c, "pa", &HashMap::new(), &HashMap::from([("Panneau".to_string(), 200)]), 8)[0].nom, "Panneau");
        assert_eq!(chercher(&c, "pa", &u, &HashMap::from([("Panneau".to_string(), 200)]), 8)[0].nom, "Parsec", "ce qu'on ouvre d'ici passe avant");
    }
    #[test]
    fn calculs() {
        let c = |t: &str| calculer(t).map(ecrire_nombre);
        assert_eq!(c("12,5 × (3 + 1)").as_deref(), Some("50"));
        assert_eq!(c("2+3*4^2=").as_deref(), Some("50"));
        assert_eq!(c("-3 - -5").as_deref(), Some("2"));
        assert_eq!(c("200*15%").as_deref(), Some("30"));
        assert_eq!(c("1/3").as_deref(), Some("0,33333333"));
        assert_eq!(c("0,1+0,2").as_deref(), Some("0,3"));
        for non in ["2026", "brave", "1/0", "3+", "(1+2", "1+2)", "7-zip", "", "-5", "--", &"(".repeat(5000)] {
            assert_eq!(c(non), None, "{non}");
        }
    }
    #[test]
    fn adresses() {
        assert_eq!(pour_adresse("été & co"), "%C3%A9t%C3%A9%20%26%20co");
        let a = ailleurs("a b", 1);
        assert_eq!(a[0].ouvrir, "https://duckduckgo.com/?q=a%20b");
        assert_eq!(a[1].ouvrir, "search-ms:query=a%20b");
    }
    #[test]
    fn a_peu_pres_en_dernier_recours() {
        let c = [app("Paint"), app("Printemps"), app("Discord")];
        let noms = |q: &str| chercher(&c, q, &HashMap::new(), &HashMap::new(), 8).into_iter().map(|t| t.nom).collect::<Vec<_>>();
        assert_eq!(noms("paint"), ["Paint"]);
        assert_eq!(noms("discrd"), ["Discord"]);
        let deux = [app("Services"), Chose::nouvelle(Sorte::Reglage, "Services".into(), "windows", "services.msc".into())];
        let r = chercher(&deux, "serv", &HashMap::new(), &HashMap::new(), 8);
        assert_eq!((r.len(), r[0].sorte), (1, Sorte::Application), "une seule fois");
    }
    #[test]
    fn noms_de_windows() {
        assert_eq!(treize("Puebzr {6Q809377}"), "Chrome {6D809377}");
        assert!(est_application("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App") && !est_application("C:\\x\\Lisez-moi.TXT") && !est_application("https://x"));
    }
    #[test]
    fn liste_gardee() {
        let f = std::env::temp_dir().join(format!("opti-recherche-liste-{}.tsv", std::process::id()));
        let v = vec![app("Paint"), Chose::nouvelle(Sorte::Application, "Bloc\tnotes".into(), "", format!("{APPLICATIONS}a!b"))];
        garder_liste(&f, &v);
        let l = lire_liste(&f);
        let _ = std::fs::remove_file(&f);
        assert_eq!((l.len(), l[0].nom.as_str(), l[0].ouvrir.as_str()), (1, "Bloc notes", "shell:AppsFolder\\a!b"));
        assert!(lire_liste(&f).is_empty());
    }
    #[test]
    fn reglages_dans_les_deux_langues() {
        let mut v: Vec<&str> = REGLAGES.iter().chain(OUTILS).flat_map(|r| [r.0, r.2, r.4]).collect();
        assert!(v.iter().all(|x| !x.is_empty()));
        // Les autres mots sont comparés sans accents ni majuscules.
        assert!(REGLAGES.iter().chain(OUTILS).all(|r| simplifier(r.1) == r.1 && simplifier(r.3) == r.3));
        v = REGLAGES.iter().chain(OUTILS).map(|r| r.4).collect();
        v.sort();
        let n = v.len();
        v.dedup();
        assert_eq!(v.len(), n);
    }
    #[test]
    fn vraies_applications() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let t = Instant::now();
        let v = applications();
        println!("{} applications en {:?}", v.len(), t.elapsed());
        let t = Instant::now();
        let h = habitudes();
        println!("{} habitudes en {:?}, dont {} connues", h.len(), t.elapsed(), v.iter().filter(|c| h.contains_key(&c.ouvrir)).count());
        let t = Instant::now();
        v.iter().take(18).for_each(|c| assert!(image(&c.ouvrir, 64).is_none_or(|i| i.2.len() == (i.0 * i.1 * 4) as usize)));
        println!("18 images en {:?}", t.elapsed());
        assert!(v.len() > 20 && v.iter().all(|c| !c.nom.is_empty()));
        let t = Instant::now();
        let f = fichiers();
        println!("{} fichiers en {:?}", f.len(), t.elapsed());
        assert!(f.len() <= MAX_FICHIERS);
        let t = Instant::now();
        let _ = chercher(&[v, f].concat(), "test", &HashMap::new(), &HashMap::new(), 8);
        println!("cherché en {:?}", t.elapsed());
    }
    #[test]
    fn usages_gardes() {
        let f = std::env::temp_dir().join("opti-recherche-usages-essai.tsv");
        let u = HashMap::from([("shell:AppsFolder\\Brave".to_string(), 3), ("ms-settings:sound".to_string(), 1)]);
        garder_usages(&f, &u).unwrap();
        assert_eq!(lire_usages(&f), u);
        let _ = std::fs::remove_file(f);
    }
}
