//! Les jeux installés, et le profil que chacun appelle quand il s'ouvre. Même logique que Jeux.ps1 : Steam, Epic Games, Riot Games et la liste des jeux que Windows a reconnus, seulement lus.
use crate::donnees::*;
use crate::motif::Motif;
use crate::pc;
use crate::systeme;
use serde_json::json;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jeu {
    pub cle: String,
    pub nom: String,
    /// Celui dont le profil sert, ou « aucun » : une appli vendue sur Steam, pas un jeu.
    pub lanceur: String,
    /// Où sont ses programmes, avec * pour ce qui change à chaque mise à jour.
    pub motif: String,
}
impl Jeu {
    fn nouveau(cle: String, nom: &str, lanceur: &str, motif: String) -> Jeu {
        let nom: String = nom.chars().filter(|c| !matches!(c, '®' | '™' | '©')).collect();
        Jeu { cle, nom: nom.split_whitespace().collect::<Vec<_>>().join(" "), lanceur: lanceur.into(), motif }
    }
    fn de(v: &Value) -> Option<Jeu> {
        let j = Jeu { cle: mot(&v["Cle"]), nom: mot(&v["Nom"]), lanceur: mot(&v["Lanceur"]), motif: mot(&v["Motif"]) };
        (!j.motif.is_empty()).then_some(j)
    }
    fn json(&self) -> Value {
        json!({ "Cle": self.cle, "Nom": self.nom, "Lanceur": self.lanceur, "Motif": self.motif })
    }
}

/// Comme -like de PowerShell, sans les crochets : * et ? seulement, majuscules ou non.
pub fn comme(s: &str, motif: &str) -> bool {
    let (s, m): (Vec<char>, Vec<char>) = (s.chars().flat_map(char::to_lowercase).collect(), motif.chars().flat_map(char::to_lowercase).collect());
    let (mut i, mut j, mut etoile, mut reprise) = (0, 0, None, 0);
    while i < s.len() {
        if j < m.len() && m[j] == '*' {
            etoile = Some(j);
            reprise = i;
            j += 1;
        } else if j < m.len() && (m[j] == '?' || m[j] == s[i]) {
            (i, j) = (i + 1, j + 1);
        } else if let Some(e) = etoile {
            j = e + 1;
            reprise += 1;
            i = reprise;
        } else {
            return false;
        }
    }
    m[j..].iter().all(|c| *c == '*')
}

// ----------------------------------------------------------------- Sources ------

fn variable(nom: &str) -> String {
    std::env::var(nom).unwrap_or_default()
}
fn epic() -> PathBuf {
    PathBuf::from(variable("ProgramData")).join("Epic\\EpicGamesLauncher\\Data\\Manifests")
}
/// Le nouveau lanceur d'Epic (décembre 2026), qui efface l'ancien dossier.
fn epic2() -> PathBuf {
    PathBuf::from(variable("LOCALAPPDATA")).join("com.epicgames.eglv2\\installations.jsonl")
}
fn riot() -> PathBuf {
    PathBuf::from(variable("ProgramData")).join("Riot Games\\RiotClientInstalls.json")
}
/// Un lanceur a-t-il laissé ses fichiers sur ce PC ? Immédiat, pour les trois qui ont un profil tout prêt.
pub fn trace(id: &str) -> bool {
    match id {
        "Steam" => !bibliotheques().is_empty(),
        "Epic" => epic().is_dir() || epic2().is_file(),
        "Riot" => riot().is_file(),
        _ => false,
    }
}
/// Leur nom dans la liste des programmes de Windows.
const NOMS: [(&str, &str); 8] = [("Steam", "Steam"), ("Epic", "Epic Games Launcher"), ("Riot", "Riot Client"), ("BattleNet", "Battle.net"), ("EA", "EA app"), ("Ubisoft", "Ubisoft Connect"), ("Rockstar", "Rockstar Games Launcher"), ("GOG", "GOG GALAXY")];
/// Les lanceurs installés. Un lanceur ajouté à la main dans Config.psd1 est toujours proposé.
pub struct Presents(pub HashSet<String>);
pub fn presents(config: &Value) -> Presents {
    let installes: HashSet<String> = pc::installes().into_iter().map(|p| p.nom.to_lowercase()).collect();
    Presents(liste(&config["Lanceurs"]).into_iter().map(|l| mot(&l["Id"])).filter(|id| NOMS.iter().find(|n| n.0 == id).is_none_or(|n| trace(id) || installes.contains(&n.1.to_lowercase()))).collect())
}

/// Tous les dossiers où Steam installe des jeux.
pub fn bibliotheques() -> Vec<String> {
    let steam = pc::lire_texte("HKCU:\\Software\\Valve\\Steam", "SteamPath").replace('/', "\\");
    if steam.is_empty() {
        return vec![];
    }
    let mut v = vec![steam.clone()];
    if let Ok(s) = std::fs::read_to_string(format!("{steam}\\steamapps\\libraryfolders.vdf")) {
        v.extend(valeurs_vdf(&s, "path").map(|x| x.replace("\\\\", "\\")));
    }
    let mut v: Vec<String> = v.into_iter().map(|x| x.trim_end_matches('\\').to_string()).collect();
    v.sort_by_key(|x| x.to_lowercase());
    v.dedup_by_key(|x| x.to_lowercase());
    v.retain(|b| Path::new(&format!("{b}\\steamapps")).is_dir());
    v
}
/// `"clé"   "valeur"`, partout dans le texte.
fn valeurs_vdf<'a>(s: &'a str, cle: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    s.lines().filter_map(move |l| {
        let l = l.trim().strip_prefix('"')?;
        let (k, l) = l.split_once('"')?;
        let v = l.trim_start().strip_prefix('"')?;
        (k.eq_ignore_ascii_case(cle)).then(|| v.rsplit_once('"').map(|x| x.0)).flatten()
    })
}
fn lire_steam(savoir: &Value) -> Vec<Jeu> {
    let exclus = Motif::nouveau(&mot(&savoir["NomsExclus"]));
    let mut v = vec![];
    for b in bibliotheques() {
        let mut f: Vec<PathBuf> = std::fs::read_dir(format!("{b}\\steamapps")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| comme(&n.to_string_lossy(), "appmanifest_*.acf"))).collect();
        f.sort();
        for f in f {
            let Ok(s) = std::fs::read_to_string(&f) else { continue };
            let de = |k: &str| valeurs_vdf(&s, k).next().unwrap_or_default().to_string();
            let (id, nom, ou) = (de("appid"), de("name"), de("installdir"));
            let dossier = format!("{b}\\steamapps\\common\\{ou}");
            if ou.is_empty() || !Path::new(&dossier).is_dir() {
                continue; // désinstallé, ou pas encore téléchargé
            }
            let nom = if nom.is_empty() || nom.strip_prefix("appid_").is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())) { ou } else { nom };
            let exclu = !savoir["PasDesJeux"][&id].is_null() || exclus.trouve(&nom);
            v.push(Jeu::nouveau(format!("steam:{id}"), &nom, if exclu { "aucun" } else { "Steam" }, format!("{dossier}\\*")));
        }
    }
    v
}
fn feuille(chemin: &str) -> String {
    chemin.rsplit('\\').next().unwrap_or_default().to_string()
}
fn lire_epic(savoir: &Value) -> Vec<Jeu> {
    let mut v = vec![];
    let mut f: Vec<PathBuf> = std::fs::read_dir(epic()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("item"))).collect();
    f.sort();
    for f in f {
        let Some(j) = lire_json(&f) else { continue };
        let genres = liste(&j["AppCategories"]);
        if !vrai(&j["InstallLocation"]) || !vrai(&j["DisplayName"]) || (!genres.is_empty() && !genres.iter().any(|x| mot(x) == "games")) {
            continue; // Unreal Engine n'est pas un jeu
        }
        let dossier = mot(&j["InstallLocation"]).replace('/', "\\").trim_end_matches('\\').to_string();
        if Path::new(&dossier).is_dir() {
            v.push(Jeu::nouveau(format!("epic:{}", feuille(&dossier).to_lowercase()), &mot(&j["DisplayName"]), "Epic", format!("{dossier}\\*")));
        }
    }
    // Le nouveau lanceur : une ligne par morceau installé, sans le nom du jeu. Seul le morceau principal a un programme à lancer.
    for l in std::fs::read_to_string(epic2()).unwrap_or_default().lines() {
        let Ok(j) = serde_json::from_str::<Value>(l) else { continue };
        if !vrai(&j["dir"]) || !vrai(&j["launchExecutable"]) || j["namespace"] == "ue" {
            continue;
        }
        let dossier = mot(&j["dir"]).replace('/', "\\").trim_end_matches('\\').to_string();
        let exe = format!("{dossier}\\{}", mot(&j["launchExecutable"]).replace('/', "\\"));
        if Path::new(&exe).is_file() {
            v.push(Jeu::nouveau(format!("epic:{}", feuille(&dossier).to_lowercase()), &nom_du_jeu(&exe, savoir), "Epic", format!("{dossier}\\*")));
        }
    }
    v
}
fn lire_riot() -> Vec<Jeu> {
    let j = lire_json(&riot()).unwrap_or_default();
    let cles: Vec<String> = j["associated_client"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    cles.into_iter().filter_map(|d| {
        // C:\Riot Games\VALORANT\live
        let d = d.replace('/', "\\").trim_end_matches('\\').to_string();
        let d = d.rsplit_once('\\').filter(|x| x.1.eq_ignore_ascii_case("live") || x.1.eq_ignore_ascii_case("pbe")).map_or(d.clone(), |x| x.0.to_string());
        Path::new(&d).is_dir().then(|| Jeu::nouveau(format!("riot:{}", feuille(&d).to_lowercase()), &feuille(&d), "Riot", format!("{d}\\*")))
    }).collect()
}
/// Le dossier d'un jeu juste après celui d'un lanceur : « …\Epic Games\Fortnite\… » rend « …\Epic Games\Fortnite » et « Fortnite ».
fn dossier_apres<'a>(exe: &'a str, lanceur: &str, sauf: &str) -> Option<(&'a str, &'a str)> {
    let bas = exe.to_lowercase();
    if bas.len() != exe.len() {
        return None; // une majuscule rare change de longueur : la place ne serait plus la bonne
    }
    let quoi = format!("\\{}\\", lanceur.to_lowercase());
    let n = bas.rfind(&quoi)? + quoi.len();
    let fin = n + exe[n..].find('\\')?;
    let nom = &exe[n..fin];
    (!nom.is_empty() && !nom.eq_ignore_ascii_case(sauf)).then_some((&exe[..fin], nom))
}
fn lire_windows(savoir: &Value) -> Vec<Jeu> {
    const CLE: &str = "HKCU:\\System\\GameConfigStore\\Children";
    pc::cles(CLE).into_iter().filter_map(|k| {
        let exe = pc::lire_texte(&format!("{CLE}\\{k}"), "MatchedExeFullPath");
        if exe.is_empty() || !Path::new(&exe).is_file() {
            return None;
        }
        // Tout le dossier : l'anti-triche s'ouvre avant le jeu.
        if let Some((d, n)) = dossier_apres(&exe, "Epic Games", "Launcher") {
            return Some(Jeu::nouveau(format!("epic:{}", n.to_lowercase()), &nom_du_jeu(&exe, savoir), "Epic", format!("{d}\\*")));
        }
        if let Some((d, n)) = dossier_apres(&exe, "Riot Games", "Riot Client") {
            return Some(Jeu::nouveau(format!("riot:{}", n.to_lowercase()), n, "Riot", format!("{d}\\*")));
        }
        Some(du_programme(&exe, &nom_du_jeu(&exe, savoir)))
    }).collect()
}
/// Un programme seul, sans lanceur connu.
pub fn du_programme(exe: &str, nom: &str) -> Jeu {
    let m = motif(exe);
    Jeu::nouveau(format!("exe:{}", m.to_lowercase()), nom, "", m)
}

/// Un dossier au nom d'une version (Roblox, Java) change à chaque mise à jour : une étoile à sa place.
pub fn motif(chemin: &str) -> String {
    let version = |s: &str| {
        let bas = s.to_lowercase();
        // « 1.21.4 » n'importe où, ou « 17.0 » au début.
        let suites = |debut: &str| {
            let mut n = 0;
            for x in debut.split('.') {
                let chiffres = x.bytes().take_while(u8::is_ascii_digit).count();
                if chiffres == 0 {
                    break;
                }
                n += 1;
                if chiffres < x.len() {
                    break;
                }
            }
            n
        };
        let trois = bas.char_indices().any(|(i, c)| c.is_ascii_digit() && suites(&bas[i..]) >= 3);
        bas.starts_with("version-") || (bas.len() >= 16 && bas.bytes().all(|c| c.is_ascii_hexdigit())) || suites(&bas) >= 2 || trois
    };
    let v: Vec<&str> = chemin.split('\\').collect();
    let n = v.len();
    v.into_iter().enumerate().map(|(i, s)| if i > 0 && i + 1 < n && version(s) { "*" } else { s }).collect::<Vec<_>>().join("\\")
}

pub fn savoir(d: &Dossier) -> Value {
    lire_psd1(&d.0.join("Application\\Jeux.psd1"))
}
pub fn nom_du_jeu(exe: &str, savoir: &Value) -> String {
    if let Some(n) = liste(&savoir["Noms"]).into_iter().find(|n| Motif::nouveau(&mot(&n["Dans"])).trouve(exe)) {
        return mot(&n["Nom"]);
    }
    let moteur = Motif::nouveau("BootstrapPackagedGame|Unreal|Unity|Platform|Launcher$");
    for quoi in ["ProductName", "FileDescription"] {
        let nom = systeme::fiche_fichier(Path::new(exe), quoi).unwrap_or_default().trim().to_string();
        if nom.chars().count() > 2 && !moteur.trouve(&nom) {
            return nom;
        }
    }
    // Sans nom : celui du programme, sans ce que les moteurs de jeu y ajoutent.
    let court = Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let bas = court.to_lowercase();
    let fin = ["client-win64-shipping", "-win64-shipping", "-wingdk-shipping", "bootstrapper", "_x64", "_64", "64"].iter().find(|f| bas.ends_with(**f) && bas.len() == court.len()).map_or(0, |f| f.len());
    court[..court.len() - fin].split(['_', '-']).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ").trim().to_string()
}

/// `ajoutes` : les programmes choisis à la main, { Nom, Chemin }.
pub fn chercher(savoir: &Value, ajoutes: &[Value]) -> Vec<Jeu> {
    let sauf = |f: &dyn Fn() -> Vec<Jeu>| std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_default(); // une source illisible n'empêche pas les autres
    let mut v: Vec<Jeu> = ajoutes.iter().map(|a| du_programme(&mot(&a["Chemin"]), &mot(&a["Nom"]))).collect();
    v.extend(sauf(&|| lire_steam(savoir)));
    v.extend(sauf(&|| lire_epic(savoir)));
    v.extend(sauf(&lire_riot));
    v.extend(sauf(&|| lire_windows(savoir)));
    reunir(v)
}
/// Deux jeux dans le même dossier (campagne et multijoueur) : une seule ligne. Pareil pour ce que couvre déjà le dossier d'un autre.
fn reunir(v: Vec<Jeu>) -> Vec<Jeu> {
    let mut l: Vec<Jeu> = vec![];
    for j in v {
        let exemple = j.motif.strip_suffix("\\*").map_or(j.motif.clone(), |m| format!("{m}\\x"));
        if j.motif.is_empty() || l.iter().any(|x| x.motif.eq_ignore_ascii_case(&j.motif) || comme(&exemple, &x.motif)) {
            continue;
        }
        l.push(j);
    }
    l
}

// ------------------------------------------------- Quel jeu, quel profil ------

/// `jeux.json` : les jeux trouvés, le profil choisi pour certains, et ceux ajoutés à la main.
#[derive(Clone, Default)]
pub struct Jeux {
    pub trouves: Vec<Jeu>,
    pub choix: serde_json::Map<String, Value>,
    pub ajoutes: Vec<Value>,
}
impl Jeux {
    pub fn lire(d: &Dossier) -> Jeux {
        let v = d.lire("jeux.json");
        Jeux {
            trouves: liste(&v["Trouves"]).into_iter().filter_map(Jeu::de).collect(),
            choix: v["Choix"].as_object().cloned().unwrap_or_default(),
            ajoutes: liste(&v["Ajoutes"]).into_iter().filter(|a| vrai(&a["Chemin"])).cloned().collect(),
        }
    }
    /// Garde la liste, et prévient Batteries.exe.
    pub fn garder(&self, d: &Dossier, p: &Profils) -> std::io::Result<()> {
        d.ecrire("jeux.json", &json!({ "Trouves": self.trouves.iter().map(Jeu::json).collect::<Vec<_>>(), "Choix": self.choix, "Ajoutes": self.ajoutes }))?;
        veiller(d, p, self);
        Ok(())
    }
    /// Celui d'un profil, « aucun », ou vide pour « celui choisi pour le mode Jeu ». Sans choix : le premier profil fait pour son lanceur.
    pub fn profil(&self, j: &Jeu, p: &Profils) -> String {
        if let Some(c) = self.choix.get(&j.cle).filter(|c| !c.is_null()).map(mot) {
            if c.is_empty() || c == "aucun" || p.du_mode(Mode::Jeu).iter().any(|x| x.0 == c) {
                return c;
            }
        }
        if j.lanceur == "aucun" { "aucun".into() } else { du_lanceur(p, &j.lanceur) }
    }
    /// Combien de vrais jeux.
    pub fn nombre(&self) -> usize {
        self.trouves.iter().filter(|j| j.lanceur != "aucun").count()
    }
}
fn du_lanceur(p: &Profils, lanceur: &str) -> String {
    if lanceur.is_empty() {
        return String::new();
    }
    liste(&p.0["Liste"]).into_iter().find(|x| x["Mode"] == "Jeu" && mot(&x["Lanceur"]) == lanceur).map(|x| mot(&x["Id"])).unwrap_or_default()
}
/// Ce que Batteries.exe doit reconnaître. Écrit seulement si l'option est active et si quelque chose a changé.
pub fn veiller(d: &Dossier, p: &Profils, j: &Jeux) {
    if !crate::batteries::Logos::lire(d).oui("Jeux") {
        return;
    }
    let mut regles: Vec<Value> = j.trouves.iter().map(|x| json!({ "Nom": x.nom, "Motif": x.motif, "Profil": j.profil(x, p) })).collect();
    // Les bibliothèques Steam entières, en dernier : un jeu installé plus tard est reconnu sans rouvrir l'application.
    let steam = du_lanceur(p, "Steam");
    regles.extend(bibliotheques().into_iter().map(|b| json!({ "Nom": "*", "Motif": format!("{b}\\steamapps\\common\\*"), "Profil": steam })));
    let v = json!({ "Jeux": regles });
    if d.lire("automatique.json") != v {
        let _ = d.ecrire("automatique.json", &v);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn reconnaitre() {
        assert!(comme("C:\\Jeux\\Rust\\rust.exe", "c:\\jeux\\*") && comme("EasyAntiCheat_EOS", "EasyAntiCheat*") && comme("abc", "a?c") && comme("x", "*") && comme("", "*") && !comme("abc", "a?") && !comme("nordvpn", "*vpm*") && comme("aXbXc", "a*x*c"));
        assert_eq!(motif("C:\\Users\\x\\AppData\\Local\\Roblox\\Versions\\version-a1b2\\Roblox.exe"), "C:\\Users\\x\\AppData\\Local\\Roblox\\Versions\\*\\Roblox.exe");
        assert_eq!(motif("C:\\Java\\jre-17.0.8\\1.2\\0123456789abcdef\\bin\\javaw.exe"), "C:\\Java\\*\\*\\*\\bin\\javaw.exe");
        assert_eq!(motif("C:\\Half-Life 2\\hl2.exe"), "C:\\Half-Life 2\\hl2.exe");
        assert_eq!(dossier_apres("D:\\Epic Games\\Fortnite\\Win64\\F.exe", "epic games", "Launcher"), Some(("D:\\Epic Games\\Fortnite", "Fortnite")));
        assert_eq!(dossier_apres("D:\\Epic Games\\Launcher\\E.exe", "Epic Games", "Launcher"), None);
        assert_eq!(valeurs_vdf("\t\"path\"\t\t\"D:\\\\Steam\"\n\"name\" \"a \\\"b\\\"\"", "path").collect::<Vec<_>>(), ["D:\\\\Steam"]);
        let j = |c: &str, m: &str| Jeu { cle: c.into(), motif: m.into(), ..Default::default() };
        assert_eq!(reunir(vec![j("a", "C:\\J\\*"), j("b", "c:\\j\\*"), j("c", "C:\\J\\x\\y.exe"), j("d", "C:\\K\\k.exe")]).iter().map(|x| x.cle.as_str()).collect::<Vec<_>>(), ["a", "d"]);
    }
    #[test]
    fn quel_profil() {
        let p = Profils(json!({ "Liste": [{ "Id": "f", "Mode": "Jeu", "Lanceur": "Epic" }, { "Id": "j", "Mode": "Jeu" }, { "Id": "b", "Mode": "Bureau" }] }));
        let mut x = Jeux::default();
        let j = |c: &str, l: &str| Jeu { cle: c.into(), lanceur: l.into(), ..Default::default() };
        x.choix = json!({ "1": "j", "2": "parti", "3": "aucun", "4": "" }).as_object().unwrap().clone();
        let dit = |c: &str, l: &str| x.profil(&j(c, l), &p);
        assert_eq!([dit("1", "Epic"), dit("2", "Epic"), dit("3", "Epic"), dit("4", "Epic"), dit("5", "aucun"), dit("6", "Steam")], ["j", "f", "aucun", "", "aucun", ""]);
    }
}
