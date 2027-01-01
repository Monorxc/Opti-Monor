//! Où en est chaque logiciel : ce qui est sur le PC (`outils.json`), face à la dernière recherche (`mises-a-jour.json`). Mêmes règles que la 1.11.3.
//! Rien ici ne va sur Internet (`sites.rs`) ni n'installe (`winget.rs`, `revo.rs`, `spotify.rs`).
use crate::donnees::*;
use crate::langue::{self, t, tf};
use crate::pc;
use crate::spotify::{self, Cas, EtatSpotify};
use crate::systeme::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::Win32::System::Registry::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Maj {
    /// Une recherche a déjà été faite.
    pub cherche: bool,
    pub date: String,
    /// Ceux qui ont une version plus récente, dans l'ordre de l'onglet.
    pub disponibles: Vec<String>,
    /// Pas de réponse du site.
    pub rates: Vec<String>,
}

/// Opti Monor en Rust, dans `mises-a-jour.json`. La version normale écrit « OptiMonor » dans le même fichier : chacune suit ses propres versions.
pub const OPTI: &str = "OptiMonorRust";

/// Les deux à quatre nombres d'une version.
pub fn version(s: &str) -> Option<[i64; 4]> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let (mut v, mut j) = (vec![], i);
        while v.len() < 4 {
            let d = j;
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            if j == d {
                break;
            }
            v.push(c[d..j].iter().collect::<String>().parse::<i32>().ok()? as i64);
            if v.len() < 4 && c.get(j) == Some(&'.') && c.get(j + 1).is_some_and(|x| x.is_ascii_digit()) {
                j += 1;
            } else {
                break;
            }
        }
        if v.len() >= 2 {
            v.resize(4, 0);
            return v.try_into().ok();
        }
        i = j;
    }
    None
}
/// Rien si l'une des deux versions est inconnue. 2.7.2.0 et 2.7.2 comptent comme identiques.
pub fn plus_recent(derniere: &str, ici: &str) -> Option<bool> {
    Some(version(derniere)? > version(ici)?)
}

/// Une copie sans installation, face à la dernière version connue. AnyDesk écrit « 9.8 » pour toutes les 9.8.x, et la 14.3 d'Autoruns est sortie après la 14.11.
fn neuve(connue: &str, ici: &str) -> bool {
    let court = |s: &str| (s.split('.').count() == 2).then(|| s.parse::<f64>().ok()).flatten();
    let douteux = connue.to_lowercase().starts_with(&format!("{}.", ici.to_lowercase())) || matches!((court(connue), court(ici)), (Some(a), Some(b)) if a < b);
    plus_recent(connue, ici) == Some(true) && !douteux
}

// ------------------------------------------------------- La carte graphique ------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carte {
    /// AMD, NVIDIA ou Autre.
    pub marque: &'static str,
    pub nom: String,
    /// Le numéro que montre le fabricant.
    pub version: String,
    /// Une puce Vega intégrée : elle a un pilote à part.
    pub vega: bool,
}
impl Carte {
    /// Le site de son fabricant dit quelle est la dernière version.
    pub fn connue(&self) -> bool {
        self.marque == "AMD" || self.marque == "NVIDIA"
    }
    /// Le programme du fabricant, qui sait installer un pilote : son nom, son fichier.
    pub fn logiciel(&self) -> Option<(&'static str, PathBuf)> {
        let programmes = std::env::var("ProgramFiles").unwrap_or_default();
        let v = match self.marque {
            "AMD" => vec![("AMD Software", format!("{programmes}\\AMD\\CNext\\CNext\\RadeonSoftware.exe"))],
            "NVIDIA" => vec![("NVIDIA App", format!("{programmes}\\NVIDIA Corporation\\NVIDIA App\\CEF\\NVIDIA App.exe")), ("Panneau NVIDIA", pc::systeme32("nvcplui.exe"))],
            _ => vec![],
        };
        v.into_iter().map(|(n, f)| (n, PathBuf::from(f))).find(|x| x.1.is_file())
    }
}
/// « Arc A770 », « Arc B580 » : une vraie carte. « Arc 140V » est intégré au processeur.
fn arc_dediee(nom: &str) -> bool {
    let Some(suite) = nom.to_lowercase().find("arc").map(|i| nom[i + 3..].to_uppercase()) else { return false };
    let m: Vec<char> = suite.chars().collect();
    m.windows(5).any(|m| m[0] == ' ' && matches!(m[1], 'A' | 'B') && m[2..].iter().all(|c| c.is_ascii_digit()))
}
fn version_pilote(marque: &str, amd: String, windows: String) -> String {
    match marque {
        "AMD" => amd,
        // Les cinq derniers chiffres de la version de Windows : 32.0.15.6094 est la 560.94.
        "NVIDIA" => version(&windows).map_or(windows, |v| {
            let n = v[2] % 10 * 10000 + v[3];
            format!("{}.{:02}", n / 100, n % 100)
        }),
        _ => windows,
    }
}
/// La carte de jeu : une vraie carte passe avant la puce du processeur. Windows garde la fiche d'une carte retirée : elle doit être branchée.
pub fn carte() -> Option<Carte> {
    const CLASSE: &str = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut v: Vec<((bool, u64), String, String, Carte)> = reg_cles(HKEY_LOCAL_MACHINE, CLASSE)
        .into_iter()
        .filter(|k| k.starts_with('0'))
        .filter_map(|k| {
            let cle = format!("{CLASSE}\\{k}");
            let lire = |n: &str| reg_texte(HKEY_LOCAL_MACHINE, &cle, n).unwrap_or_default();
            let (nom, id) = (lire("DriverDesc"), lire("MatchingDeviceId").to_uppercase());
            if nom.is_empty() || !id.starts_with("PCI\\") {
                return None;
            }
            let marque = if id.contains("VEN_10DE") { "NVIDIA" } else if id.contains("VEN_1002") { "AMD" } else { "Autre" };
            let memoire = reg_octets(HKEY_LOCAL_MACHINE, &cle, "HardwareInformation.qwMemorySize").map_or(0, |o| o.iter().take(8).rev().fold(0, |a, b| a << 8 | *b as u64));
            let version = version_pilote(marque, lire("RadeonSoftwareVersion"), lire("DriverVersion"));
            let vega = ["15D8", "15DD", "15E7", "1636", "1638", "164C"].iter().any(|x| id.contains(&format!("DEV_{x}")));
            Some(((marque != "Autre" || arc_dediee(&nom), memoire), k, id, Carte { marque, nom, version, vega }))
        })
        .collect();
    v.sort_by_key(|c| std::cmp::Reverse(c.0));
    let n = if v.len() > 1 {
        let affichees = affichees();
        let mut branchees = None;
        v.iter().position(|c| affichees.contains(&c.2) || branchees.get_or_insert_with(branchees_ici).contains(&c.1)).unwrap_or(0)
    } else {
        0
    };
    v.into_iter().nth(n).map(|c| c.3)
}
/// Celles qui affichent en ce moment : une liste que Windows refait à chaque démarrage.
fn affichees() -> Vec<String> {
    const LISTE: &str = "HKLM:\\HARDWARE\\DEVICEMAP\\VIDEO";
    const DEBUT: &str = "\\Registry\\Machine\\";
    let ou = pc::noms(LISTE).into_iter().map(|n| pc::lire_texte(LISTE, &n)).filter(|ou| ou.ends_with("\\0000") && ou.to_lowercase().starts_with(&DEBUT.to_lowercase()));
    ou.map(|ou| pc::lire_texte(&format!("HKLM:\\{}", &ou[DEBUT.len()..]), "MatchingDeviceId").to_uppercase()).filter(|s| !s.is_empty()).collect()
}
/// Celles que Windows voit branchées, par le nom de leur fiche : la carte d'un portable calcule sans être reliée à un écran.
fn branchees_ici() -> Vec<String> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    let mut v = vec![];
    unsafe {
        let Ok(l) = SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_DISPLAY), None, None, DIGCF_PRESENT) else { return v };
        let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        for i in 0.. {
            if SetupDiEnumDeviceInfo(l, i, &mut d).is_err() {
                break;
            }
            let mut o = [0u8; 512];
            if SetupDiGetDeviceRegistryPropertyW(l, &d, SPDRP_DRIVER, None, Some(&mut o), None).is_ok() {
                let u: Vec<u16> = o.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
                v.push(pc::u16z(&u).rsplit('\\').next().unwrap_or("").to_string());
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(l);
    }
    v
}

// ------------------------------------------------------------- Ce qui est lu ------

/// La version normale, celle du dossier.
pub fn version_opti(d: &Dossier) -> String {
    version_fichier(&d.exe()).map_or(String::new(), |v| if v[2] > 0 { format!("{}.{}.{}", v[0], v[1], v[2]) } else { format!("{}.{}", v[0], v[1]) })
}
/// Cette version-ci, celle qui tourne.
pub fn version_ici() -> String {
    env!("CARGO_PKG_VERSION").into()
}
pub fn winget_present() -> bool {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|p| p.join("winget.exe").symlink_metadata().is_ok())
}

/// Tout ce qu'il faut pour dire où en est chaque logiciel.
#[derive(Clone, Debug, Default)]
pub struct Lu {
    pub maj: Value,
    pub outils: Value,
    pub catalogue: Arc<Value>,
    /// Laissés de côté.
    pub ignorees: Vec<String>,
    /// Chercher une fois par jour, à l'ouverture.
    pub auto: bool,
    pub carte: Carte,
    /// Le programme de son fabricant, s'il est là.
    pub logiciel: Option<(&'static str, PathBuf)>,
    pub version_opti: String,
    /// Revo Uninstaller : son programme et sa version.
    pub revo: Option<(String, String)>,
    pub winget: bool,
    /// Les logos de batterie d'Opti Monor sont affichés.
    pub logos: bool,
    /// Le PC est en train d'être relu.
    pub lecture: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copie {
    pub fichier: String,
    pub version: String,
    pub date: String,
    pub installe: bool,
}
impl Copie {
    fn de(v: &Value) -> Copie {
        Copie { fichier: mot(&v["Fichier"]), version: mot(&v["Version"]), date: mot(&v["Date"]), installe: vrai(&v["Installe"]) }
    }
}
/// Ce qu'il y a à dire d'un outil du catalogue.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EtatOutil {
    pub copies: Vec<Copie>,
    pub copie: Option<Copie>,
    /// Une version plus récente que winget peut installer.
    pub nouvelle: String,
    /// Une version plus récente à prendre sur son site : la copie est un simple fichier.
    pub au_site: String,
    pub a_jour: bool,
    /// winget s'en occupe.
    pub suivi: bool,
    pub id: String,
    pub doublon: String,
    pub spotify: Option<EtatSpotify>,
}
/// Où en est un logiciel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EtatMaj {
    /// La version de ce PC. Vide : pas installé.
    pub ici: String,
    /// Vide : on ne sait pas.
    pub derniere: String,
    pub nouveau: bool,
    pub erreur: String,
    pub page: String,
    /// À prendre sur son site.
    pub site: bool,
    pub installe: bool,
}
impl EtatMaj {
    pub fn phrase(&self, en_cours: bool) -> String {
        if en_cours {
            return tf("Installé : %1. Recherche en cours...", &[&if self.ici.is_empty() { t("non") } else { self.ici.clone() }]);
        }
        if self.ici.is_empty() {
            return tf("Pas installé.%1", &[&if self.derniere.is_empty() { String::new() } else { tf(" Dernière version : %1.", &[&self.derniere]) }]);
        }
        let v = format!("Version {}{}", self.ici, if self.site && !self.installe { t(", sans installation") } else { String::new() });
        if self.nouveau {
            tf("%1. La version %2 est disponible.", &[&v, &self.derniere])
        } else if !self.derniere.is_empty() {
            tf("%1, à jour.", &[&v])
        } else if self.site {
            tf("%1. Compare le numéro sur le site.", &[&v])
        } else if !self.erreur.is_empty() {
            tf("%1. Recherche impossible : %2.", &[&v, &self.erreur])
        } else if !self.page.is_empty() {
            tf("%1. Cette carte a un pilote à part : compare le numéro sur la page officielle.", &[&v])
        } else {
            tf("%1. Pas encore vérifié.", &[&v])
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    OptiMonor,
    Pilote,
    Revo,
    Bios,
    Windows,
    Spicetify,
    /// Un outil du catalogue, suivi par winget.
    Outil,
    /// Un outil du catalogue, à prendre sur son site.
    Site,
    /// Un autre logiciel du PC, connu de winget.
    Autre,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Dispo,
    AJour,
    Inconnu,
    /// À vérifier soi-même.
    Main,
    Ignore,
}
impl Section {
    pub const TOUTES: [(Section, &str); 5] = [(Section::Dispo, "À mettre à jour"), (Section::AJour, "À jour"), (Section::Inconnu, "Pas vérifié"), (Section::Main, "À vérifier toi-même"), (Section::Ignore, "Laissés de côté")];
}
/// Une ligne de l'onglet.
#[derive(Clone, Debug, PartialEq)]
pub struct Suivi {
    pub cle: String,
    pub nom: String,
    pub genre: Genre,
    pub section: Section,
    pub etat: EtatMaj,
    /// La page de l'outil.
    pub site: String,
    /// winget connaît sa dernière version.
    pub cherche: bool,
    /// Son nom chez winget.
    pub id: String,
    pub spotify: Option<EtatSpotify>,
}

pub fn exe_revo() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|v| std::env::var(v).ok()).map(|p| Path::new(&p).join("VS Revo Group\\Revo Uninstaller\\RevoUnin.exe")).find(|f| f.is_file())
}
fn lire_revo() -> Option<(String, String)> {
    let f = exe_revo()?;
    let v = fiche_fichier(&f, "ProductVersion").unwrap_or_default();
    Some((f.display().to_string(), v.trim().split([' ', '+', '-']).next().unwrap_or("").to_string()))
}

impl Lu {
    pub fn lire(d: &Dossier) -> Lu {
        let mut l = Lu { catalogue: Arc::new(crate::inventaire::catalogue(d)), carte: carte().unwrap_or(Carte { marque: "Autre", ..Default::default() }), version_opti: version_ici(), winget: winget_present(), ..Default::default() };
        l.logiciel = l.carte.logiciel();
        l.relire(d);
        l
    }
    /// Seulement ce qui change souvent : quelques petits fichiers.
    pub fn relire(&mut self, d: &Dossier) {
        let o = d.options();
        self.maj = d.lire("mises-a-jour.json");
        self.outils = d.lire("outils.json");
        self.ignorees = liste(&o["MajIgnorees"]).into_iter().map(mot).filter(|s| !s.is_empty()).collect();
        self.auto = o["RechercheAuto"].is_null() || vrai(&o["RechercheAuto"]);
        self.revo = lire_revo();
        self.logos = vrai(&d.lire("batteries.json")["Actif"]);
    }
    /// L'erreur de cette source, dans la langue choisie.
    pub fn erreur(&self, source: &str) -> String {
        langue::lire(&mot(&self.maj[source]["Erreur"]))
    }
    pub fn outil(&self, cle: &str) -> Option<&Value> {
        crate::inventaire::outils(&self.catalogue).into_iter().find(|o| o["Cle"] == cle)
    }
    pub fn etat_spotify(&self) -> EtatSpotify {
        spotify::etat(&self.outils["Spicetify"], &self.maj["Spicetify"], self.lecture)
    }
    /// Opti Monor, le pilote ou Revo.
    pub fn etat(&self, source: &str) -> EtatMaj {
        let ici = match source {
            OPTI => self.version_opti.clone(),
            "Pilote" => self.carte.version.clone(),
            _ => self.revo.clone().map_or(String::new(), |r| r.1),
        };
        let (derniere, erreur) = (mot(&self.maj[source]["Version"]), self.erreur(source));
        let nouveau = !ici.is_empty() && plus_recent(&derniere, &ici) == Some(true);
        // Le site n'a pas répondu : une version plus récente déjà vue reste vraie, « à jour » ne l'est peut-être plus.
        let derniere = if !erreur.is_empty() && !ici.is_empty() && !nouveau { String::new() } else { derniere };
        EtatMaj { ici, derniere, nouveau, erreur, page: mot(&self.maj[source]["Page"]), ..Default::default() }
    }
    pub fn etat_outil(&self, o: &Value) -> EtatOutil {
        let cle = mot(&o["Cle"]);
        if cle == "Revo" {
            let e = self.etat("Revo");
            let copie = self.revo.clone().map(|(fichier, version)| Copie { fichier, version, installe: true, ..Default::default() });
            return EtatOutil { copie, nouvelle: if e.nouveau { e.derniere } else { String::new() }, ..Default::default() };
        }
        if cle == "Spicetify" {
            let e = self.etat_spotify();
            let copie = (!matches!(e.cas, Cas::Inconnu | Cas::Absent | Cas::Store)).then(|| Copie { fichier: e.exe.clone(), version: e.cli.clone(), installe: true, ..Default::default() });
            return EtatOutil { copie, spotify: Some(e), ..Default::default() };
        }
        let copies: Vec<Copie> = liste(&self.outils[&cle]).into_iter().map(Copie::de).collect();
        let copie = copies.first().cloned();
        let noms: Vec<String> = liste(&o["Winget"]).into_iter().map(mot).collect();
        let vue = liste(&self.maj["Winget"]["Liste"]).into_iter().find(|x| noms.iter().any(|n| n.eq_ignore_ascii_case(&mot(&x["Id"]))));
        let ici = copie.as_ref().map(|c| c.version.clone()).unwrap_or_default();
        // winget connaît les logiciels installés, pas ceux rangés dans un dossier.
        let suivi = !noms.is_empty() && copie.as_ref().is_some_and(|c| c.installe || crate::inventaire::dans_winget(&c.fichier));
        let connue = if !suivi && !ici.is_empty() && self.winget { noms.first().map(|n| mot(&self.maj["Winget"]["Connues"][n])).unwrap_or_default() } else { String::new() };
        let derniere = vue.map(|x| mot(&x["Derniere"])).filter(|v| suivi && plus_recent(v, &ici) == Some(true)).unwrap_or_default();
        let avec = mot(&o["Doublon"]["Avec"]);
        let double = copie.is_some() && !avec.is_empty() && if avec == "Logos" { self.logos } else { self.outil(&avec).is_some_and(|x| self.etat_outil(x).copie.is_some()) };
        EtatOutil {
            a_jour: plus_recent(&connue, &ici) == Some(false) && plus_recent(&ici, &connue) == Some(false),
            au_site: if neuve(&connue, &ici) { connue } else { String::new() },
            nouvelle: derniere,
            id: vue.map(|x| mot(&x["Id"])).or(noms.first().cloned()).unwrap_or_default(),
            doublon: if double { t(&mot(&o["Doublon"]["Texte"])) } else { String::new() },
            suivi,
            copie,
            copies,
            spotify: None,
        }
    }
    /// Un outil suivi par winget, ou à prendre sur son site.
    pub fn etat_de(&self, e: &EtatOutil) -> EtatMaj {
        let c = e.copie.clone().unwrap_or_default();
        let ici = if c.version.is_empty() { t("inconnue") } else { c.version };
        let erreur = self.erreur("Winget");
        let sur = erreur.is_empty();
        if e.suivi && self.winget {
            let derniere = if !e.nouvelle.is_empty() { e.nouvelle.clone() } else if sur && self.maj["Winget"].is_object() { ici.clone() } else { String::new() };
            return EtatMaj { ici, derniere, nouveau: !e.nouvelle.is_empty(), erreur, installe: true, ..Default::default() };
        }
        let derniere = if !e.au_site.is_empty() { e.au_site.clone() } else if e.a_jour && sur { ici.clone() } else { String::new() };
        EtatMaj { ici, derniere, nouveau: !e.au_site.is_empty(), erreur, installe: c.installe, site: true, ..Default::default() }
    }
    /// Les notes de cette version, sur GitHub, ont une partie « Nouveautés » qui dit quelque chose.
    pub fn a_des_nouveautes(&self) -> bool {
        let mut dedans = false;
        mot(&self.maj[OPTI]["Notes"]).lines().any(|l| {
            if l.starts_with('#') {
                let titre = l.trim_start_matches('#').trim().to_lowercase();
                dedans = titre.starts_with("nouveau") || (langue::anglais() && titre.starts_with("what's new"));
                return false;
            }
            dedans && l.trim_start().strip_prefix(['-', '*']).is_some_and(|x| x.starts_with(' ') && !x.trim().is_empty())
        })
    }
    pub fn nom_pilote(&self) -> String {
        if self.carte.connue() { tf("Pilote %1", &[&self.carte.marque]) } else { t("Pilote graphique") }
    }

    /// Tout ce que montre l'onglet, dans l'ordre.
    pub fn suivis(&self) -> Vec<Suivi> {
        let ranger = |cle: &str, e: &EtatMaj| {
            if e.nouveau {
                if self.ignorees.iter().any(|i| i.eq_ignore_ascii_case(cle)) { Section::Ignore } else { Section::Dispo }
            } else if e.derniere.is_empty() {
                Section::Inconnu
            } else {
                Section::AJour
            }
        };
        let ligne = |cle: &str, nom: String, genre: Genre, section: Option<Section>, etat: EtatMaj| Suivi { section: section.unwrap_or_else(|| ranger(cle, &etat)), cle: cle.into(), nom, genre, etat, site: String::new(), cherche: false, id: String::new(), spotify: None };
        let mut v = vec![ligne(OPTI, "Opti Monor".into(), Genre::OptiMonor, None, self.etat(OPTI))];
        let e = self.etat("Pilote");
        let main = !self.carte.connue() || (!e.page.is_empty() && e.derniere.is_empty() && e.erreur.is_empty());
        v.push(ligne("Pilote", self.nom_pilote(), Genre::Pilote, main.then_some(Section::Main), e));
        if self.revo.as_ref().is_some_and(|r| !r.1.is_empty()) {
            v.push(ligne("Revo", "Revo Uninstaller".into(), Genre::Revo, None, self.etat("Revo")));
        }
        v.push(ligne("Bios", t("BIOS de la carte mère"), Genre::Bios, Some(Section::Main), EtatMaj::default()));
        v.push(ligne("Windows", "Windows".into(), Genre::Windows, Some(Section::Main), EtatMaj::default()));
        let s = self.etat_spotify();
        if matches!(s.cas, Cas::Pret | Cas::Parti) {
            let e = EtatMaj { ici: s.cli.clone(), derniere: s.derniere.clone(), nouveau: s.nouveau, erreur: s.erreur.clone(), installe: true, ..Default::default() };
            v.push(Suivi { spotify: Some(s), ..ligne("Spicetify", t("Spotify personnalisé"), Genre::Spicetify, None, e) });
        }
        let outils = crate::inventaire::outils(&self.catalogue);
        for o in &outils {
            let cle = mot(&o["Cle"]);
            if cle == "Revo" || cle == "Spicetify" || vrai(&o["MajSeul"]) || (vrai(&o["Carte"]) && o["Carte"] != self.carte.marque) {
                continue;
            }
            let x = self.etat_outil(o);
            if x.copie.is_none() {
                continue;
            }
            let (e, nom, site) = (self.etat_de(&x), langue::lire(&mot(&o["Nom"])), mot(&o["Site"]));
            let cherche = vrai(&o["Winget"]);
            if !e.site {
                v.push(Suivi { site, cherche, id: x.id, ..ligne(&cle, nom, Genre::Outil, None, e) });
            } else if !site.is_empty() {
                v.push(Suivi { site, cherche, ..ligne(&cle, nom, Genre::Site, e.derniere.is_empty().then_some(Section::Main), e) });
            }
        }
        if self.winget {
            // Les autres logiciels du PC : winget ne donne que ceux qui ont une version plus récente.
            let connus: Vec<String> = outils.iter().flat_map(|o| liste(&o["Winget"])).map(|x| mot(x).to_lowercase()).collect();
            let mut autres: Vec<Suivi> = liste(&self.maj["Winget"]["Liste"])
                .into_iter()
                .filter(|x| {
                    let id = mot(&x["Id"]).to_lowercase();
                    // Revo a sa ligne ; Opti Monor affiche déjà les batteries ; winget lui-même passe par le Microsoft Store.
                    !id.is_empty() && !connus.contains(&id) && !id.starts_with("revouninstaller.") && !id.contains("batteryhub") && id != "microsoft.appinstaller"
                })
                .map(|x| {
                    let (id, nom, ici) = (mot(&x["Id"]), mot(&x["Nom"]), mot(&x["Version"]));
                    // Certains s'inscrivent dans Windows sous le nom de leur désinstallation.
                    let nom = nom.strip_prefix("Uninstall ").unwrap_or(&nom).to_string();
                    let ici = ici.strip_prefix("avant ").map_or(ici.clone(), |v| format!("{}{v}", t("avant ")));
                    let e = EtatMaj { ici, derniere: mot(&x["Derniere"]), nouveau: true, installe: true, ..Default::default() };
                    Suivi { id: id.clone(), ..ligne(&format!("winget:{id}"), nom, Genre::Autre, None, e) }
                })
                .collect();
            autres.sort_by_key(|a| a.nom.to_lowercase());
            v.extend(autres);
        }
        v
    }
    /// Pour l'accueil et le menu.
    pub fn resume(&self, suivis: &[Suivi]) -> Maj {
        let rate = |cle: &str| !self.etat(cle).ici.is_empty() && vrai(&self.maj[cle]["Erreur"]);
        Maj {
            cherche: self.maj.is_object(),
            date: mot(&self.maj["Date"]),
            disponibles: suivis.iter().filter(|s| s.section == Section::Dispo).map(|s| s.nom.clone()).collect(),
            rates: [(OPTI, "Opti Monor".to_string()), ("Pilote", self.nom_pilote()), ("Revo", "Revo Uninstaller".into())].into_iter().filter(|x| rate(x.0)).map(|x| x.1).collect(),
        }
    }
    /// Aucun site n'a répondu : le PC n'est sans doute pas connecté.
    pub fn muets(&self) -> bool {
        muets(&self.maj)
    }
}
pub fn muets(maj: &Value) -> bool {
    let rate = |cle: &str| vrai(&maj[cle]["Erreur"]);
    rate(OPTI) && rate("Revo") && (maj["Pilote"].is_null() || rate("Pilote"))
}
pub fn lire(d: &Dossier) -> Maj {
    let l = Lu::lire(d);
    l.resume(&l.suivis())
}

/// Une date écrite « 2026-12-27T16:10:13 », dans un modèle de la 1.11.3 : « le {0:dd/MM/yyyy à HH:mm} ».
pub fn dater(modele: &str, date: &str) -> String {
    let n = |a: usize, b: usize| date.get(a..b).unwrap_or("");
    // En anglais, le jour et l'heure sont à deux endroits.
    let mut morceaux = t(modele).split("{0:").map(str::to_string).collect::<Vec<_>>().into_iter();
    let mut r = morceaux.next().unwrap_or_default();
    for m in morceaux {
        let (forme, suite) = m.split_once('}').unwrap_or((&m, ""));
        r += &forme.replace("yyyy", n(0, 4)).replace("MM", n(5, 7)).replace("dd", n(8, 10)).replace("HH", n(11, 13)).replace("mm", n(14, 16));
        r += suite;
    }
    r
}
/// Le nombre de jours passés depuis cette date.
pub fn jours(date: &str) -> Option<i64> {
    let date = if date.len() == 10 { format!("{date}T00:00:00") } else { date.into() };
    Some((maintenant() - secondes(&date)?) / 86400)
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use serde_json::json;
    /// Un PC inventé.
    pub fn faux(maj: Value, outils: Value, catalogue: Value) -> Lu {
        Lu { maj, outils, catalogue: Arc::new(catalogue), version_opti: "1.11.3".into(), carte: Carte { marque: "AMD", nom: "Carte AMD".into(), version: "26.12.1".into(), vega: false }, winget: true, auto: true, ..Default::default() }
    }
    #[test]
    fn versions() {
        assert_eq!(plus_recent("2.7.5", "2.7.5.0"), Some(false));
        assert_eq!(plus_recent("8.70", "8.48"), Some(true));
        assert_eq!(plus_recent("v1.12", "avant 1.11.3"), Some(true));
        assert_eq!(plus_recent("inconnue", "1.0"), None);
        assert_eq!((neuve("9.8.6", "9.8"), neuve("9.8.6", "9.6"), neuve("14.11", "14.3"), neuve("14.31", "14.3"), neuve("14.31", "14.4")), (false, true, false, true, false));
    }
    #[test]
    fn cartes() {
        assert_eq!((arc_dediee("Intel(R) Arc(TM) A770 Graphics"), arc_dediee("Intel(R) Arc(TM) B580"), arc_dediee("Intel(R) Arc(TM) 140V GPU (16GB)"), arc_dediee("Intel(R) UHD Graphics 770")), (true, true, false, false));
        let nv = |v: &str| version_pilote("NVIDIA", String::new(), v.into());
        assert_eq!((nv("32.0.15.6094"), nv("32.0.16.142"), version_pilote("AMD", "26.12.1".into(), "32.0.1.2".into())), ("560.94".into(), "601.42".into(), "26.12.1".into()));
        // La vraie carte de ce PC, quelle qu'elle soit.
        if let Some(c) = carte() {
            assert!(!c.nom.is_empty() && !affichees().is_empty() && !branchees_ici().is_empty());
        }
    }
    #[test]
    fn dates() {
        langue::forcer(None);
        assert_eq!(dater("Dernière recherche le {0:dd/MM/yyyy à HH:mm}.", "2026-12-27T16:10:13"), "Dernière recherche le 27/12/2026 à 16:10.");
        assert_eq!(dater("le {0:yyyy-MM-dd} at {0:HH:mm}.", "2026-12-27T16:10:13"), "le 2026-12-27 at 16:10.");
        assert_eq!((jours("2000-01-01").is_some_and(|n| n > 9000), jours("x")), (true, None));
    }
    #[test]
    fn compte() {
        langue::forcer(None);
        let maj = json!({ "Date": "x", "OptiMonorRust": { "Version": "1.12" }, "Pilote": { "Version": "26.12.1", "Erreur": "injoignable" }, "Winget": { "Liste": [{ "Id": "A.B", "Nom": "Zed", "Derniere": "2.0" }, { "Id": "c.d", "Nom": "Uninstall Abc", "Derniere": "3" }, { "Id": "Out.Il", "Nom": "o", "Derniere": "5.1" }], "Connues": { "Pro.Che": "2.5" } } });
        let outils = json!({ "Outil": { "Fichier": "x", "Version": "5.0", "Installe": true }, "Proche": [{ "Fichier": "y", "Version": "2.1", "Installe": false }] });
        let cat = json!({ "Categories": [{ "Outils": [{ "Cle": "Outil", "Nom": "Mon outil", "Winget": ["Out.Il"], "Site": "s" }, { "Cle": "Proche", "Nom": "Portable", "Winget": ["Pro.Che"], "Site": "s" }, { "Cle": "Absent", "Nom": "Non", "Winget": ["No.N"] }] }] });
        let mut l = Lu { ignorees: vec!["winget:c.d".into()], ..faux(maj, outils.clone(), cat.clone()) };
        let r = l.resume(&l.suivis());
        assert_eq!(r.disponibles, ["Opti Monor", "Mon outil", "Portable", "Zed"]);
        assert_eq!(r.rates, ["Pilote AMD"]);
        l = Lu { winget: false, carte: Carte { marque: "Autre", ..Default::default() }, ..faux(Value::Null, outils, cat) };
        assert_eq!(l.resume(&l.suivis()), Maj::default());
    }
    #[test]
    fn phrases_et_rangement() {
        langue::forcer(None);
        let maj = json!({ "Date": "2026-12-22T20:00:00", "Revo": { "Version": "2.7.5", "Erreur": "p" }, "Winget": { "Liste": [
            { "Id": "7zip.7zip", "Nom": "7-Zip 26.02 (x64)", "Version": "26.02", "Derniere": "26.03" }, { "Id": "REALiX.HWiNFO", "Nom": "HWiNFO® 64", "Version": "8.48", "Derniere": "8.54" },
            { "Id": "Ubisoft.Connect", "Nom": "Ubisoft Connect", "Version": "avant 174.0", "Derniere": "174.0.0.13368" }, { "Id": "Quel.BatteryHub", "Nom": "Battery Hub", "Version": "1", "Derniere": "2" }] , "Connues": { "GeekUninstaller.GeekUninstaller": "1.6.1.201", "OCBase.OCCT.Personal": "9.8.6" } } });
        let outils = json!({ "HWiNFO": [{ "Fichier": "h", "Version": "8.48", "Installe": true }], "Parsec": { "Fichier": "", "Version": "150", "Installe": true }, "Geek": [{ "Fichier": "C:\\x\\geek.exe", "Version": "1.4.7.142" }], "Occt": [{ "Fichier": "C:\\x\\OCCT.exe", "Version": "9.8" }], "UserDiag": [{ "Fichier": "u", "Version": "" }], "Dsx": { "Fichier": "d", "Version": "1", "Installe": true }, "NvCleanstall": [{ "Fichier": "n", "Version": "1", "Installe": true }] });
        let cat = crate::inventaire::essais::vrai_catalogue();
        if cat.is_null() {
            return;
        }
        let mut l = faux(maj, outils, cat);
        l.revo = Some(("r".into(), "2.7.2".into()));
        let v = l.suivis();
        let range = |s: Section| v.iter().filter(|x| x.section == s).map(|x| x.nom.as_str()).collect::<Vec<_>>().join(", ");
        assert_eq!(range(Section::Dispo), "Revo Uninstaller, HWiNFO, Geek Uninstaller, 7-Zip 26.02 (x64), Ubisoft Connect", "jamais Battery Hub, ni ce qui va avec l'autre marque de carte");
        assert_eq!((range(Section::AJour), range(Section::Inconnu), range(Section::Main)), ("Parsec".into(), "Opti Monor, Pilote AMD".into(), "BIOS de la carte mère, Windows, UserDiag, OCCT".into()));
        let dit = |cle: &str| v.iter().find(|x| x.cle == cle).unwrap().etat.phrase(false);
        assert_eq!(dit("HWiNFO"), "Version 8.48. La version 8.54 est disponible.");
        assert_eq!((dit("Parsec"), dit("Revo")), ("Version 150, à jour.".into(), "Version 2.7.2. La version 2.7.5 est disponible.".into()));
        assert_eq!(dit("Geek"), "Version 1.4.7.142, sans installation. La version 1.6.1.201 est disponible.");
        assert_eq!((dit("Occt"), dit("UserDiag")), ("Version 9.8, sans installation. Compare le numéro sur le site.".into(), "Version inconnue, sans installation. Compare le numéro sur le site.".into()));
        assert_eq!((dit("winget:Ubisoft.Connect"), dit(OPTI)), ("Version avant 174.0. La version 174.0.0.13368 est disponible.".into(), "Version 1.11.3. Pas encore vérifié.".into()));
        assert_eq!(EtatMaj { derniere: "2.7.5".into(), ..Default::default() }.phrase(false), "Pas installé. Dernière version : 2.7.5.");
        assert_eq!(EtatMaj::default().phrase(true), "Installé : non. Recherche en cours...");
        let e = l.etat_outil(l.outil("Geek").unwrap());
        assert_eq!(e.doublon, "Revo fait la même chose : un seul des deux suffit.");
        // Une copie remplacée, puis une panne de winget : « à jour » n'est plus promis.
        l.outils["Geek"][0]["Version"] = json!("1.6.1.201");
        let geek = |l: &Lu| l.etat_de(&l.etat_outil(l.outil("Geek").unwrap())).phrase(false);
        assert_eq!(geek(&l), "Version 1.6.1.201, sans installation, à jour.");
        l.maj["Winget"]["Erreur"] = json!("winget n'a pas répondu");
        assert_eq!(geek(&l), "Version 1.6.1.201, sans installation. Compare le numéro sur le site.");
        l.outils["Geek"][0] = json!({ "Fichier": "C:\\x\\WinGet\\Packages\\GeekUninstaller.GeekUninstaller_y\\geek.exe", "Version": "1.5.2" });
        l.maj["Winget"] = json!({ "Liste": [{ "Id": "GeekUninstaller.GeekUninstaller", "Derniere": "1.5.3" }] });
        assert_eq!(l.etat_outil(l.outil("Geek").unwrap()).nouvelle, "1.5.3", "rangé par winget : sa mise à jour est annoncée");
        assert!(muets(&json!({ "OptiMonorRust": { "Erreur": "p" }, "Revo": { "Erreur": "p" } })) && !muets(&json!({ "OptiMonorRust": { "Erreur": "p" }, "Revo": { "Erreur": "p" }, "Pilote": {} })));
    }
}
