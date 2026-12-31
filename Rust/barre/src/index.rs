//! Ce que la recherche sait trouver : applications, pages de réglages de Windows, fichiers, calculs. Rien ne sort du PC,
//! sauf si on choisit la ligne « sur le Web ».
use crate::fenetres::prendre;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use crate::aide::{Aide, Demande};
use crate::langue::{t, tf, virgule};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    Application,
    Reglage,
    Dossier,
    Fichier,
    Calcul,
    Web,
    Explorateur,
    Windows,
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
    fn nouvelle(sorte: Sorte, nom: String, mots: &'static str, ouvrir: String) -> Chose {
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
        return 200 + court;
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

/// Les réponses, les meilleures d'abord. `usages` : combien de fois chaque chose a déjà été ouverte d'ici.
pub fn chercher<'a>(choses: impl IntoIterator<Item = &'a Chose>, q: &str, usages: &HashMap<String, u32>, max: usize) -> Vec<Trouve> {
    let simple = simplifier(q.trim());
    if simple.is_empty() {
        return vec![];
    }
    let mut v: Vec<(i32, &Chose)> = choses
        .into_iter()
        .filter_map(|c| {
            let n = note(&c.simple, c.mots, &simple);
            let genre = match c.sorte {
                Sorte::Application => 90,
                Sorte::Reglage => 40,
                Sorte::Dossier => 10,
                _ => 0,
            };
            let vu = usages.get(&c.ouvrir).map_or(0, |u| 30 + (*u as i32).min(12) * 12);
            (n > 0).then_some((n + genre + vu, c))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.nom.cmp(&b.1.nom)));
    let mut r: Vec<Trouve> = vec![];
    if let Some(x) = calculer(q) {
        let n = ecrire_nombre(x);
        r.push(Trouve { sorte: Sorte::Calcul, nom: n.clone(), detail: t("Entrée pour copier").into(), ouvrir: n });
    }
    r.extend(v.into_iter().take(max).map(|(_, c)| {
        let detail = match c.sorte {
            Sorte::Application => t("Application").into(),
            Sorte::Reglage => t("Paramètres de Windows").into(),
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
        Trouve { sorte: Sorte::Web, nom: tf("Chercher « %1 » sur le Web", &[q]), detail: m.0.into(), ouvrir: format!("{}{}", m.1, pour_adresse(q)) },
        Trouve { sorte: Sorte::Explorateur, nom: tf("Chercher « %1 » dans tous les fichiers", &[q]), detail: t("Explorateur").into(), ouvrir: format!("search-ms:query={}", pour_adresse(q)) },
        Trouve { sorte: Sorte::Windows, nom: t("Ouvrir la recherche de Windows").into(), detail: String::new(), ouvrir: String::new() },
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
        return virgule(format!("{x:e}"));
    }
    let t = format!("{x:.8}");
    virgule(t.trim_end_matches('0').trim_end_matches('.').to_string())
}

// ------------------------------------------------------------- Le contenu ------

/// Les pages de réglages de Windows les plus utiles : nom, autres mots, adresse.
pub const REGLAGES: &[(&str, &str, &str)] = &[
    ("Affichage", "ecran resolution luminosite hz frequence hdr echelle", "display"),
    ("Affichage avancé", "frequence hz ecran rafraichissement", "display-advanced"),
    ("Graphismes", "gpu carte graphique jeu fenetre", "display-advancedgraphics"),
    ("Éclairage nocturne", "lumiere bleue nuit", "nightlight"),
    ("Son", "audio volume haut-parleur casque micro sortie entree", "sound"),
    ("Mélangeur de volume", "son audio application", "apps-volume"),
    ("Notifications", "alertes ne pas deranger", "notifications"),
    ("Ne pas déranger et concentration", "focus assistant", "quiethours"),
    ("Alimentation et batterie", "energie veille mode performance", "powersleep"),
    ("Stockage", "disque espace nettoyer", "storagesense"),
    ("Multitâche", "ancrage bureaux alt tab", "multitasking"),
    ("Informations système", "version windows pc processeur memoire nom", "about"),
    ("Bluetooth et appareils", "manette casque souris connecter", "bluetooth"),
    ("Appareils connectés", "peripheriques", "connecteddevices"),
    ("Imprimantes et scanners", "imprimer", "printers"),
    ("Souris", "vitesse pointeur molette bouton", "mousetouchpad"),
    ("Clavier et saisie", "correction texte frappe", "typing"),
    ("Réseau et Internet", "ip connexion", "network-status"),
    ("Wi-Fi", "reseau sans fil internet", "network-wifi"),
    ("Ethernet", "reseau cable ip dns", "network-ethernet"),
    ("VPN", "reseau prive", "network-vpn"),
    ("Proxy", "reseau", "network-proxy"),
    ("Personnalisation", "theme apparence", "personalization"),
    ("Arrière-plan", "fond ecran papier peint image", "personalization-background"),
    ("Couleurs", "sombre clair accent transparence theme", "colors"),
    ("Thèmes", "apparence curseur", "themes"),
    ("Écran de verrouillage", "verrou image", "lockscreen"),
    ("Menu Démarrer", "start", "personalization-start"),
    ("Barre des tâches", "taskbar icones", "taskbar"),
    ("Polices", "texte ecriture", "fonts"),
    ("Applications installées", "desinstaller supprimer programme", "appsfeatures"),
    ("Applications par défaut", "navigateur ouvrir avec", "defaultapps"),
    ("Applications au démarrage", "demarrage lancer ouverture", "startupapps"),
    ("Fonctionnalités facultatives", "composants", "optionalfeatures"),
    ("Comptes", "utilisateur mot de passe", "yourinfo"),
    ("Options de connexion", "mot de passe code pin", "signinoptions"),
    ("Date et heure", "fuseau horloge", "dateandtime"),
    ("Langue et région", "clavier francais anglais", "regionlanguage"),
    ("Mode Jeu", "game mode performances", "gaming-gamemode"),
    ("Game Bar", "xbox capture enregistrement", "gaming-gamebar"),
    ("Accessibilité", "taille texte loupe contraste", "easeofaccess"),
    ("Effets visuels", "animations transparence", "easeofaccess-visualeffects"),
    ("Confidentialité et sécurité", "vie privee", "privacy"),
    ("Autorisation du micro", "microphone confidentialite", "privacy-microphone"),
    ("Autorisation de la caméra", "webcam confidentialite", "privacy-webcam"),
    ("Sécurité Windows", "antivirus defender pare-feu", "windowsdefender"),
    ("Windows Update", "mise a jour", "windowsupdate"),
    ("Récupération", "reinitialiser reparer", "recovery"),
    ("Activation", "licence cle", "activation"),
];
/// D'autres outils de Windows, ouverts par leur nom.
pub const OUTILS: &[(&str, &str, &str)] = &[
    ("Gestionnaire de périphériques", "pilote materiel", "devmgmt.msc"),
    ("Gestion des disques", "partition ssd", "diskmgmt.msc"),
    ("Services", "windows", "services.msc"),
    ("Options d'alimentation", "energie plan veille", "powercfg.cpl"),
    ("Panneau de configuration", "classique", "control.exe"),
    ("Connexions réseau", "carte reseau ip dns", "ncpa.cpl"),
    ("Panneau de configuration Son", "audio lecture enregistrement", "mmsys.cpl"),
    ("Propriétés système avancées", "variables memoire virtuelle", "SystemPropertiesAdvanced.exe"),
];

/// Ce que contient le menu Démarrer : le nom, puis ce qui l'ouvre. Lu par l'aide.
pub fn applications() -> Vec<(String, String)> {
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
            if let (Some(nom), Some(id)) = (nom, id) {
                // Le menu Démarrer contient aussi des notices et des pages Web.
                let bas = id.to_lowercase();
                if ![".chm", ".txt", ".html", ".htm", ".url", ".pdf", ".rtf"].iter().any(|x| bas.ends_with(x)) && !bas.starts_with("http") {
                    v.push((nom, format!("shell:AppsFolder\\{id}")));
                }
            }
        }
    }
}
fn reglages() -> Vec<Chose> {
    let r = REGLAGES.iter().map(|r| Chose::nouvelle(Sorte::Reglage, t(r.0).into(), r.1, format!("ms-settings:{}", r.2)));
    r.chain(OUTILS.iter().map(|r| Chose::nouvelle(Sorte::Reglage, t(r.0).into(), r.1, r.2.into()))).collect()
}

const MAX_FICHIERS: usize = 20_000;
/// Bureau, Documents, Téléchargements, Images, Vidéos, Musique : quatre dossiers de profondeur, sans ce qui est caché.
fn fichiers() -> Vec<Chose> {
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

/// Tout ce qui se trouve. Les applications viennent de l'aide et restent ; les fichiers sont lus à l'ouverture de la recherche,
/// puis oubliés quand elle ne sert plus.
#[derive(Default)]
pub struct Index {
    applications: Vec<Chose>,
    reglages: Vec<Chose>,
    fichiers: Arc<Mutex<Arc<Vec<Chose>>>>,
    lu: Option<Instant>,
}
impl Index {
    pub fn applications_lues(&mut self, v: Vec<(String, String)>) {
        self.applications = v.into_iter().map(|(n, o)| Chose::nouvelle(Sorte::Application, n, "", o)).collect();
        if self.reglages.is_empty() {
            self.reglages = reglages();
        }
    }
    /// Les applications et les réglages.
    pub fn fixes(&self) -> impl Iterator<Item = &Chose> {
        self.applications.iter().chain(&self.reglages)
    }
    pub fn fichiers(&self) -> Arc<Vec<Chose>> {
        self.fichiers.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    /// Relit si la dernière lecture a plus de deux minutes. Les applications arrivent d'abord, les fichiers ensuite.
    pub fn rafraichir(&mut self, aide: &Aide, prevenir: (HWND, u32)) {
        if self.reglages.is_empty() {
            self.reglages = reglages();
        }
        if self.lu.is_some_and(|l| l.elapsed() < Duration::from_secs(120)) {
            return;
        }
        self.lu = Some(Instant::now());
        aide.demander(Demande::Applications);
        // Une seule fois : dans le menu de Windows, ils ne changent plus tant que le nôtre le remplace.
        static MENU: std::sync::Once = std::sync::Once::new();
        MENU.call_once(|| aide.demander(Demande::EpinglesMenu));
        let (fichiers_, f, m) = (self.fichiers.clone(), prevenir.0 .0 as isize, prevenir.1);
        let _ = std::thread::Builder::new().stack_size(512 << 10).spawn(move || {
            // Le disque sans gêner personne.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
            let mut v = fichiers();
            v.shrink_to_fit();
            *fichiers_.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(v);
            let _ = unsafe { PostMessageW(Some(HWND(f as _)), m, WPARAM(0), LPARAM(0)) };
        });
    }
    /// La recherche ne sert plus : la liste des fichiers s'en va, elle se relit en un instant.
    pub fn alleger(&mut self) {
        *self.fichiers.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
        self.lu = None;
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
    use windows::Win32::System::Com::*;
    fn app(n: &str) -> Chose {
        Chose::nouvelle(Sorte::Application, n.into(), "", n.into())
    }
    fn noms(c: &[Chose], q: &str) -> Vec<String> {
        chercher(c, q, &HashMap::new(), 8).into_iter().map(|t| t.nom).collect()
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
        assert_eq!(chercher(&c, "pa", &u, 8)[0].nom, "Parsec");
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
        assert_eq!(a.last().unwrap().sorte, Sorte::Windows);
    }
    #[test]
    fn vraies_applications() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let t = Instant::now();
        let v: Vec<Chose> = applications().into_iter().map(|(n, o)| Chose::nouvelle(Sorte::Application, n, "", o)).collect();
        println!("{} applications en {:?}", v.len(), t.elapsed());
        assert!(v.len() > 20 && v.iter().all(|c| !c.nom.is_empty()));
        let t = Instant::now();
        let f = fichiers();
        println!("{} fichiers en {:?}", f.len(), t.elapsed());
        assert!(f.len() <= MAX_FICHIERS);
        let t = Instant::now();
        let _ = chercher(&[v, f].concat(), "test", &HashMap::new(), 8);
        println!("cherché en {:?}", t.elapsed());
    }
    #[test]
    fn usages_gardes() {
        let f = std::env::temp_dir().join("barre-opti-usages-essai.tsv");
        let u = HashMap::from([("shell:AppsFolder\\Brave".to_string(), 3), ("ms-settings:sound".to_string(), 1)]);
        garder_usages(&f, &u).unwrap();
        assert_eq!(lire_usages(&f), u);
        let _ = std::fs::remove_file(f);
    }
}
