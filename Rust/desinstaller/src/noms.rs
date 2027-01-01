//! Rapprocher un nom de dossier ou de clé d'un programme. C'est là que se trompent les désinstallateurs : un nom trop court ou trop commun ne prouve rien.
use crate::programmes::Programme;

/// Lettres et chiffres seulement, sans accents ni majuscules : « OBS-Studio » et « obs studio » sont le même nom.
pub fn simple(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter_map(|c| Some(match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        c if c.is_alphanumeric() => c,
        '+' => '+',
        _ => return None,
    })).collect()
}
/// Des noms que portent les dossiers de n'importe qui.
const COMMUNS: &[&str] = &[
    "admin", "agent", "android", "apache", "apps", "application", "applications", "assistant", "audio", "backup", "base", "beta", "browser", "bureau", "cache", "camera", "cloud", "client", "clients", "code", "common", "commun", "components", "config", "configuration", "connect", "control", "controlpanel", "core", "crash", "crashdumps", "crashes", "crashpad",
    "data", "database", "demo", "desktop", "developer", "device", "documents", "download", "downloader", "downloads", "driver", "drivers", "editor", "electron", "engine", "explorer", "files", "folder", "font", "fonts", "framework", "free", "game", "games", "gaming", "google", "graphics", "help", "helper", "home", "host", "icons", "images", "install", "installer", "intel", "java", "javasoft",
    "jeux", "keyboard", "language", "lang", "launcher", "library", "live", "local", "logs", "main", "manager", "media", "microsoft", "mobile", "modules", "monitor", "mouse", "music", "musique", "network", "node", "nodejs", "notes", "nvidia", "office", "online", "oracle", "package", "packagecache", "packages", "panel", "phone", "photo", "photos", "player", "plugin", "plugins", "portable", "print", "printer", "profile",
    "profiles", "program", "programme", "programs", "project", "projects", "python", "realtek", "remote", "roaming", "ruby", "runtime", "saved", "saves", "scan", "scanner", "screen", "script", "scripts", "sdk", "search", "security", "server", "service", "services", "settings", "setup", "share", "shared", "shell", "software", "sound", "speech", "start", "startup", "steam apps", "steamapps", "store", "studio", "support", "suite", "sync", "system",
    "temp", "terminal", "test", "themes", "tool", "toolbox", "tools", "tray", "uninstall", "uninstaller", "update", "updater", "updates", "user", "userdata", "users", "utilities", "utility", "video", "videos", "view", "viewer", "virtual", "web", "webview", "widgets", "win32", "win64", "windows", "worker", "workspace", "xbox",
];
/// Assez long et assez à lui pour désigner un seul programme.
pub fn distinct(simple: &str) -> bool {
    simple.chars().count() >= 4 && simple.chars().any(|c| c.is_alphabetic()) && !COMMUNS.contains(&simple)
}
/// Sans la version, la langue, le nombre de bits, ni ce qui est entre parenthèses : « Mozilla Firefox (x64 fr) » → « Mozilla Firefox ».
pub fn sans_version(nom: &str) -> String {
    let mut s = String::new();
    let mut dedans = 0usize;
    for c in nom.chars() {
        match c {
            '(' | '[' => dedans += 1,
            ')' | ']' => dedans = dedans.saturating_sub(1),
            c if dedans == 0 => s.push(c),
            _ => {}
        }
    }
    let version = |m: &str| {
        let m = m.trim_start_matches(['v', 'V']);
        m.contains('.') && m.starts_with(|c: char| c.is_ascii_digit()) && m.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
    };
    let inutile = |m: &str| ["version", "x64", "x86", "64-bit", "32-bit", "64bit", "32bit", "win64", "win32", "amd64", "arm64", "-", "–", "edition", "™", "®"].contains(&m.to_lowercase().as_str());
    let mots: Vec<&str> = s.split_whitespace().filter(|m| !version(m) && !inutile(m)).collect();
    let r = mots.join(" ").trim_matches([' ', '-', ',', '™', '®']).to_string();
    if r.is_empty() { nom.trim().into() } else { r }
}
/// « Discord Inc. » → « Discord ».
pub fn sans_statut(editeur: &str) -> String {
    let statut = |m: &str| ["inc", "llc", "ltd", "limited", "gmbh", "corp", "corporation", "co", "company", "sa", "sas", "sarl", "ab", "bv", "ag", "oy", "srl", "sro", "pty", "plc", "ltda", "kg", "group", "ood", "as"].contains(&simple(m).as_str());
    let mut mots: Vec<&str> = editeur.split([' ', ',']).filter(|m| !m.is_empty()).collect();
    while mots.len() > 1 && mots.last().is_some_and(|m| statut(m)) {
        mots.pop();
    }
    if mots.len() > 1 && mots[0].eq_ignore_ascii_case("the") {
        mots.remove(0);
    }
    mots.join(" ")
}

/// Comment un nom ressemble à celui du programme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lien {
    Rien,
    /// Un bout du nom seulement.
    Proche,
    /// Le même nom, une fois l'éditeur enlevé : ne compte que dans le dossier de l'éditeur.
    Court,
    Exact,
}
/// Les noms d'un programme, prêts à comparer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Noms {
    entiers: Vec<String>,
    courts: Vec<String>,
    editeurs: Vec<String>,
    /// Ses noms, même trop courts ou trop communs pour chercher avec.
    bruts: Vec<String>,
}
impl Noms {
    pub fn de(p: &Programme) -> Noms {
        let nom = sans_version(&p.nom);
        let editeur = sans_statut(&p.editeur);
        let mut editeurs: Vec<String> = [p.editeur.as_str(), &editeur].iter().map(|s| simple(s)).collect();
        // « Mozilla Foundation » range tout dans « Mozilla ».
        editeurs.extend(editeur.split_whitespace().next().map(simple).filter(|m| m.len() >= 4 && editeur.contains(' ')));
        let mut entiers = vec![simple(&nom)];
        // Le nom de sa clé, quand ce n'est ni un numéro, ni celui d'un lanceur (« Steam App 730 »).
        let cle = p.cle.rsplit('\\').next().unwrap_or("");
        if !p.boutique() && !cle.starts_with('{') && !cle.to_lowercase().starts_with("steam app ") {
            entiers.push(simple(&sans_version(cle.trim_end_matches("_is1"))));
        }
        let mots: Vec<&str> = nom.split_whitespace().collect();
        let mut courts = vec![];
        for n in 1..mots.len() {
            if editeurs.contains(&simple(&mots[..n].join(" "))) {
                courts.push(simple(&mots[n..].join(" ")));
            }
        }
        let propre = |mut v: Vec<String>, long: usize| {
            v.retain(|s| s.chars().count() >= long);
            v.sort();
            v.dedup();
            v
        };
        let mut entiers = propre(entiers, 1);
        let bruts = propre([entiers.clone(), courts.clone()].concat(), 2);
        entiers.retain(|e| distinct(e));
        let mut courts = propre(courts, 2);
        courts.retain(|c| !entiers.contains(c));
        Noms { entiers, courts, editeurs: propre(editeurs, 2), bruts }
    }
    /// Ce nom est celui de l'éditeur, et pas du programme : ses autres programmes peuvent y être.
    pub fn editeur(&self, nom: &str) -> bool {
        let s = simple(nom);
        self.editeurs.contains(&s) && !self.entiers.contains(&s)
    }
    /// Ce nom est celui de l'éditeur, même si c'est aussi celui du programme (« Truc », de « Truc Inc. »).
    pub fn nom_d_editeur(&self, nom: &str) -> bool {
        self.editeurs.contains(&simple(nom))
    }
    /// Le même éditeur, écrit pareil ou presque : « Truc Inc. » et « Truc GmbH », « Mozilla » et « Mozilla Foundation ».
    pub fn meme_editeur(&self, autre: &Noms) -> bool {
        self.editeurs.iter().any(|e| distinct(e) && autre.editeurs.contains(e)) || (!self.editeurs.is_empty() && self.editeurs == autre.editeurs)
    }
    /// Son nom exactement, même court ou commun (« Git ») : ne compte que pour un dossier que le programme a lui-même écrit dans le registre.
    pub fn son_nom(&self, nom: &str) -> bool {
        let (s, brut) = (simple(&sans_version(nom)), simple(nom));
        !s.is_empty() && self.bruts.iter().any(|b| *b == s || *b == brut)
    }
    /// Le dossier qui le contient, s'il y a un sens à le regarder, est-il celui de l'éditeur ?
    pub fn chez_lui(&self, parent: &str) -> bool {
        self.editeurs.contains(&simple(parent))
    }
    pub fn lien(&self, nom: &str) -> Lien {
        let s = simple(&sans_version(nom));
        let brut = simple(nom);
        if s.is_empty() || self.editeur(nom) {
            return Lien::Rien;
        }
        if self.entiers.contains(&s) || self.entiers.contains(&brut) {
            return Lien::Exact;
        }
        if self.courts.contains(&s) {
            return Lien::Court;
        }
        // « Truc Updater » pour « Truc », « Truc » pour « Truc Studio » : à regarder, jamais sûr.
        let proche = |a: &str, b: &str| distinct(b) && b.chars().count() >= 5 && a.starts_with(b);
        if self.entiers.iter().any(|e| proche(&s, e) || proche(e, &s)) { Lien::Proche } else { Lien::Rien }
    }
    /// Un autre programme porte ce nom, ou un nom qui le contient.
    pub fn se_dispute(&self, autre: &Noms) -> bool {
        self.entiers.iter().chain(&self.courts).any(|a| autre.entiers.iter().chain(&autre.courts).any(|b| a == b || (a.len() >= 4 && b.starts_with(a.as_str())) || (b.len() >= 4 && a.starts_with(b.as_str()))))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn p(nom: &str, editeur: &str, cle: &str) -> Noms {
        Noms::de(&Programme { nom: nom.into(), editeur: editeur.into(), cle: format!("HKLM\\U\\{cle}"), ..Default::default() })
    }
    #[test]
    fn versions_et_statuts() {
        assert_eq!(["Mozilla Firefox (x64 fr)", "7-Zip 24.08 (x64)", "Python 3.12.1", "Foo version 2.0.1", "Foo 2019", "3.14", "OBS Studio"].map(sans_version), ["Mozilla Firefox", "7-Zip", "Python", "Foo", "Foo 2019", "3.14", "OBS Studio"]);
        assert_eq!(["Discord Inc.", "Valve Corporation", "The GIMP Team", "Spotify AB", "Inc", "VS REVO GROUP OOD"].map(sans_statut), ["Discord", "Valve", "GIMP Team", "Spotify", "Inc", "VS REVO"]);
        assert_eq!((simple("Éditeur d'Été"), simple("OBS-Studio")), ("editeurdete".into(), "obsstudio".into()));
    }
    #[test]
    fn trop_courts_ou_trop_communs() {
        for n in ["go", "vlc", "app", "2024", "update", "launcher", "microsoft", "python", "games"] {
            assert!(!distinct(n), "{n}");
        }
        assert!(distinct("discord") && distinct("7zip") && distinct("gimp"));
        assert_eq!(p("VLC", "VideoLAN", "VLC").lien("VLC"), Lien::Rien, "trois lettres ne prouvent rien");
        assert_eq!(p("Launcher", "Truc", "Launcher").lien("Launcher"), Lien::Rien);
        assert_eq!(p("Python 3.12.1", "Python Software Foundation", "{X}").lien("Python"), Lien::Rien);
    }
    #[test]
    fn rapprochements() {
        let f = p("Mozilla Firefox (x64 fr)", "Mozilla", "Mozilla Firefox 146.0 (x64 fr)");
        assert_eq!((f.lien("Mozilla Firefox"), f.lien("Firefox"), f.lien("Mozilla")), (Lien::Exact, Lien::Court, Lien::Rien));
        assert!(f.editeur("Mozilla") && f.chez_lui("mozilla"));
        let d = p("Discord", "Discord Inc.", "Discord");
        assert_eq!((d.lien("discord"), d.lien("DiscordPTB"), d.lien("disco"), d.editeur("Discord")), (Lien::Exact, Lien::Proche, Lien::Proche, false));
        let a = p("Adobe Acrobat Reader", "Adobe Inc.", "{A}");
        assert_eq!((a.lien("Adobe"), a.lien("Acrobat Reader"), a.lien("Acrobat")), (Lien::Rien, Lien::Court, Lien::Rien));
        assert_eq!(p("Counter-Strike 2", "Valve", "Steam App 730").lien("Steam App 730"), Lien::Rien);
        assert!(p("Google Chrome", "Google LLC", "{C}").se_dispute(&p("Chrome Updater", "Google LLC", "{D}")));
        assert!(!d.se_dispute(&f));
        let e = |a: &str, b: &str| p("Un", a, "Un").meme_editeur(&p("Deux", b, "Deux"));
        assert!(e("Truc Inc.", "Truc GmbH") && e("Mozilla", "Mozilla Foundation") && e("ACE", "ACE") && !e("Truc", "Machin") && !e("", "") && !e("Truc", ""));
        assert!(p("Git", "Le projet Git", "Git_is1").son_nom("Git") && !p("Git", "Le projet Git", "Git_is1").son_nom("Gitan") && d.nom_d_editeur("Discord"));
    }
}
