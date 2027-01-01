//! D'où viennent les pourcentages : les appareils lus directement, G HUB, les pilotes de Battery Hub, puis les fichiers des autres logiciels. Un appareil vu par deux sources ne compte qu'une fois.
use crate::base::{self, maintenant, mot, nombre, vrai};
use crate::ghub::Prise;
use serde_json::Value;
use std::path::Path;
use std::time::{Duration, Instant};

/// Les sortes d'appareils, dans l'ordre où ils sont montrés.
pub const ORDRE: [&str; 5] = ["souris", "clavier", "casque", "manette", "autre"];
const SANS_NOM: &str = "Appareil Logitech";
const SEMAINE: i64 = 7 * 1440;

#[derive(Clone, Debug, PartialEq)]
pub struct Batterie {
    pub nom: String,
    pub genre: String,
    pub source: &'static str,
    /// Son nom de code chez Battery Hub, le seul à en avoir un.
    pub modele: String,
    pub pourcent: i32,
    pub charge: bool,
    pub logitech: bool,
    /// L'appareil ne donne que quelques niveaux.
    pub environ: bool,
    /// Une manette déconnectée d'ici.
    pub coupee: bool,
    /// En minutes, 0 si on ne sait pas : jusqu'à la batterie vide, ou pleine si elle se charge. Voir autonomie.rs.
    pub reste: i64,
    /// En millisecondes depuis 1970.
    pub mesure: i64,
}
impl Default for Batterie {
    fn default() -> Self {
        Batterie { nom: String::new(), genre: "autre".into(), source: "", modele: String::new(), pourcent: 0, charge: false, logitech: false, environ: false, coupee: false, reste: 0, mesure: maintenant() }
    }
}
impl Batterie {
    pub fn age(&self) -> i64 {
        ((maintenant() - self.mesure) / 60_000).max(0)
    }
    /// En veille ou éteint. BatteryHub écrit une mesure par demi-heure environ.
    pub fn veille(&self) -> bool {
        self.coupee || self.age() > if self.source == "BatteryHub" { 75 } else { 5 }
    }
    pub fn en_charge(&self) -> bool {
        self.charge && !self.veille()
    }
}

/// Toutes les batteries. `memoire` : le fichier des dernières mesures. `seule` : ne rien demander aux appareils (essais).
pub fn lire(memoire: &Path, seule: bool) -> Vec<Batterie> {
    let choix = memoire.with_extension("json");
    let ghub = !seule && ghub_ouvert();
    let rig = crate::rig::permis(&choix);
    let mut tout = vec![];
    let mut endormis = vec![];
    if !seule {
        let pilotes = base::ici().join("Pilotes.js");
        let debut = Instant::now();
        let reste = |ms: u64| Duration::from_millis(ms).saturating_sub(debut.elapsed());
        crate::pilotes::lire(&pilotes, ghub, Duration::ZERO); // part tout de suite : certains appareils mettent quelques secondes à répondre
        crate::rig::batteries(&choix, Duration::ZERO);
        fusionner(&mut tout, crate::appareils::casques());
        fusionner(&mut tout, crate::appareils::playstation());
        let (lues, dorment) = if ghub { de_ghub() } else { Default::default() };
        endormis = dorment;
        fusionner(&mut tout, lues);
        fusionner(&mut tout, crate::appareils::bluetooth());
        fusionner(&mut tout, crate::appareils::xbox());
        fusionner(&mut tout, crate::rig::batteries(&choix, reste(5000)));
        fusionner(&mut tout, crate::pilotes::lire(&pilotes, ghub, reste(5500)));
    }
    let anciennes = rappeler(memoire).into_iter().filter(|b| !remplacee(b, &tout, ghub) && (rig || !crate::rig::est_sienne(b))).collect();
    fusionner(&mut tout, anciennes);
    if !seule {
        fusionner(&mut tout, battery_hub(&base::donnees_itinerantes().join("battery-hub\\battery-hub.json")));
        fusionner(&mut tout, historique(&base::donnees_locales().join("WirelessBattery\\battery_history.tsv")));
    }
    nommer(&mut tout, &endormis);
    tout.sort_by(|a, b| rang(&a.genre).cmp(&rang(&b.genre)).then_with(|| base::comparer(&a.nom, &b.nom)));
    if !seule {
        retenir(memoire, &tout);
    }
    crate::autonomie::estimer(&memoire.with_file_name("batteries-temps.tsv"), &mut tout, seule);
    tout
}
fn rang(genre: &str) -> usize {
    ORDRE.iter().position(|o| *o == genre).unwrap_or(ORDRE.len())
}
/// Un appareil Logitech lu sans son nom : si un seul de cette sorte dort chez G HUB, c'est lui.
fn nommer(tout: &mut [Batterie], endormis: &[(String, String)]) {
    for b in tout.iter_mut().filter(|b| b.nom == SANS_NOM) {
        let mut noms = endormis.iter().filter(|e| e.0 == b.genre);
        if let (Some(e), None) = (noms.next(), noms.next()) {
            b.nom = e.1.clone();
        }
    }
}

/// Le même appareil vu par deux sources ne compte qu'une fois : le nom de la première, la mesure la plus récente.
pub fn fusionner(tout: &mut Vec<Batterie>, lues: Vec<Batterie>) {
    let mut avant = tout.clone(); // deux manettes identiques lues ensemble restent deux
    let mut change = vec![false; avant.len()];
    let mut pris: Vec<usize> = vec![]; // un appareil connu ne peut pas être à la fois deux appareils aux noms différents
    let toutes = lues.clone();
    for mut b in lues.into_iter().filter(|b| b.age() < SEMAINE) {
        // Les autres logiciels gardent des appareils oubliés depuis des mois.
        let mut x = avant.iter().position(|t| meme_nom(t, &b));
        if x.is_none() {
            x = avant.iter().enumerate().position(|(i, t)| (b.nom == SANS_NOM || !pris.contains(&i)) && !toutes.iter().any(|l| meme_nom(l, t)) && meme(t, &b));
            pris.extend(x);
        }
        let Some(i) = x else {
            // BatteryHub ne dit pas quel appareil Logitech il a lu : s'il y en a déjà, on ne devine pas.
            if !(b.logitech && b.source == "BatteryHub" && avant.iter().any(|t| t.logitech)) {
                tout.push(b);
            }
            continue;
        };
        let t = &mut avant[i];
        if t.nom == SANS_NOM && b.nom != SANS_NOM {
            if t.mesure > b.mesure {
                (b.pourcent, b.charge, b.mesure, b.source) = (t.pourcent, t.charge, t.mesure, t.source);
            }
            if !change[i] {
                tout[i] = b;
                change[i] = true;
            }
        } else if b.mesure > t.mesure + 60_000 {
            (t.pourcent, t.charge, t.mesure, t.reste, t.source) = (b.pourcent, b.charge, b.mesure, b.reste, b.source);
            if !change[i] {
                tout[i] = t.clone();
            }
        }
    }
}
/// Une souris Logitech lue sans G HUB n'a pas toujours le même nom avec : l'ancienne mesure ne doit pas en faire deux.
pub fn remplacee(b: &Batterie, tout: &[Batterie], ghub: bool) -> bool {
    let (ancienne, nouvelle) = if ghub { ("Opti Monor", "G HUB") } else { ("G HUB", "Opti Monor") };
    b.logitech && b.source == ancienne && tout.iter().any(|t| t.logitech && t.source == nouvelle)
}
fn meme_nom(a: &Batterie, b: &Batterie) -> bool {
    a.genre == b.genre && a.nom.to_lowercase() == b.nom.to_lowercase()
}
fn meme(a: &Batterie, b: &Batterie) -> bool {
    if !a.modele.is_empty() && a.modele == b.modele {
        return true;
    }
    if a.genre != b.genre {
        return false;
    }
    let (x, y) = (a.nom.to_lowercase(), b.nom.to_lowercase());
    // En Bluetooth, Windows connaît le vrai nom d'une manette Xbox ; les autres lectures l'appellent seulement « Manette Xbox ».
    if x.contains("xbox") && y.contains("xbox") && x.starts_with("manette xbox") != y.starts_with("manette xbox") {
        return true;
    }
    // Les autres logiciels ne donnent pas toujours le même nom : la marque suffit. Entre nos propres mesures, deux noms sont deux appareils.
    if a.source != "Battery Hub" && b.source != "Battery Hub" && a.nom != SANS_NOM && b.nom != SANS_NOM {
        return false;
    }
    a.logitech && b.logitech || ["hyperx", "dualsense", "dualshock", "xbox"].iter().any(|m| x.contains(m) && y.contains(m))
}

// ------------------------------------------------------------ Les dernières mesures ------

/// Les sources que cette version ou une autre a pu écrire.
fn source_connue(s: &str) -> &'static str {
    ["Opti Monor", "G HUB", "Battery Hub", "BatteryHub", "Windows"].into_iter().find(|x| *x == s).unwrap_or("")
}
/// Une souris en veille ne répond plus : sa dernière mesure reste affichée, en pâle.
fn rappeler(fichier: &Path) -> Vec<Batterie> {
    let texte = base::lire_texte(fichier, 0).unwrap_or_default();
    let ligne = |l: &str| {
        let c: Vec<&str> = l.trim_end_matches('\r').split('\t').collect();
        if c.len() < 7 {
            return None;
        }
        let (pourcent, secondes) = (c[2].trim().parse().ok()?, c[4].trim().parse::<i64>().ok()?);
        let b = Batterie { nom: c[0].into(), genre: c[1].into(), pourcent, charge: c[3] == "1", mesure: secondes * 1000, source: source_connue(c[5]), logitech: c[6].contains('L'), environ: c[6].contains('E'), ..Default::default() };
        (b.age() < SEMAINE && ORDRE.contains(&c[1])).then_some(b)
    };
    texte.lines().filter_map(ligne).collect()
}
fn retenir(fichier: &Path, tout: &[Batterie]) {
    if tout.is_empty() || !fichier.parent().is_some_and(|p| p.is_dir()) {
        return;
    }
    let texte: String = tout.iter().map(|b| format!("{}\t{}\t{}\t{}\t{}\t{}\t{}{}.\n", b.nom.replace('\t', " "), b.genre, b.pourcent, b.charge as u8, b.mesure / 1000, b.source, if b.logitech { "L" } else { "" }, if b.environ { "E" } else { "" })).collect();
    // Écrit à côté puis remplacé : l'application lit aussi ce fichier.
    let _ = base::poser(fichier, texte.as_bytes());
}

// ------------------------------------------------------------------------- G HUB ------

pub fn genre_de(texte: &str) -> &'static str {
    const GENRES: [(&str, &[&str]); 4] = [
        ("souris", &["mouse", "souris"]),
        ("clavier", &["keyboard", "clavier"]),
        ("manette", &["gamepad", "controller", "manette", "xbox", "dualsense"]),
        ("casque", &["head", "ear", "audio", "casque", "buds", "pods", "wh-", "wf-", "airpods"]),
    ];
    let t = texte.to_lowercase();
    GENRES.iter().find(|g| g.1.iter().any(|m| t.contains(m))).map_or("autre", |g| g.0)
}
fn ghub_ouvert() -> bool {
    base::ecoute(9010)
}
/// La même interface locale que sa propre fenêtre. Rend aussi les appareils sans fil connus mais éteints : sorte et nom.
fn de_ghub() -> (Vec<Batterie>, Vec<(String, String)>) {
    let (mut v, mut endormis) = (vec![], vec![]);
    let Some(mut g) = Prise::ouvrir() else { return (v, endormis) };
    let liste = g.lire("/devices/list").unwrap_or_default();
    for a in liste["deviceInfos"].as_array().into_iter().flatten().filter(|a| a.is_object()) {
        let nom = Some(mot(&a["displayName"])).filter(|n| !n.is_empty()).unwrap_or_else(|| mot(&a["extendedDisplayName"]));
        let genre = genre_de(&mot(&a["deviceType"])).to_string();
        if a["state"] != "ACTIVE" {
            if a["connectionType"] == "WIRELESS" {
                endormis.push((genre, nom));
            }
            continue;
        }
        let Some(e) = g.lire(&format!("/battery/{}/state", mot(&a["id"]))) else { break }; // il ne répond plus : on garde ce qui est déjà lu
        if e.get("percentage").is_none() || vrai(&e["isBatteryRemoved"]) {
            continue; // appareil sans batterie
        }
        v.push(Batterie { nom, genre, source: "G HUB", logitech: true, pourcent: nombre(&e["percentage"]) as i32, charge: vrai(&e["charging"]) || vrai(&e["fullyCharged"]), reste: (nombre(&e["mileage"]) * 60.0) as i64, ..Default::default() });
    }
    (v, endormis)
}

// -------------------------------------------------- Les fichiers des autres logiciels ------

/// Battery Hub (github.com/battery-hub/battery-hub).
fn battery_hub(fichier: &Path) -> Vec<Batterie> {
    let Some(tout) = base::lire_texte(fichier, 0).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return vec![] };
    let lire = |(cle, a): (&String, &Value)| {
        let mesure = a.get("lastReading").filter(|m| m.get("capacity").is_some())?;
        if vrai(&a["hidden"]) {
            return None;
        }
        let nom = Some(mot(&a["customName"])).filter(|n| !n.is_empty()).unwrap_or_else(|| mot(&a["product"]));
        Some(Batterie {
            nom,
            genre: genre_de(&format!("{} {}", mot(&a["customIcon"]), mot(&a["deviceType"]))).into(),
            source: "Battery Hub",
            modele: cle.clone(),
            logitech: mot(&a["driverId"]).to_lowercase().contains("logi"),
            pourcent: nombre(&mesure["capacity"]) as i32,
            charge: vrai(&mesure["charging"]),
            mesure: moment(&mot(&a["lastReadingAt"])),
            ..Default::default()
        })
    };
    tout["devices"].as_object().into_iter().flatten().filter_map(lire).collect()
}
/// Un nombre de millisecondes, ou une date écrite. Rien de lisible : 1970, donc trop vieux.
fn moment(texte: &str) -> i64 {
    texte.trim().parse::<f64>().map(|ms| ms as i64).ok().or_else(|| base::date(texte)).unwrap_or(0)
}

/// BatteryHub (Wireless Device Battery Monitor) : date, appareil, pourcentage, en charge.
fn historique(fichier: &Path) -> Vec<Batterie> {
    let texte = base::lire_texte(fichier, 65536).unwrap_or_default();
    let mut dernieres: Vec<Vec<&str>> = vec![];
    for l in texte.lines() {
        let c: Vec<&str> = l.trim_end_matches('\r').split('\t').collect();
        if c.len() < 4 {
            continue;
        }
        match dernieres.iter_mut().find(|d| d[1] == c[1]) {
            Some(d) => *d = c,
            None => dernieres.push(c),
        }
    }
    let lire = |c: Vec<&str>| {
        let (secondes, pourcent) = (c[0].trim().parse::<i64>().ok()?, c[2].trim().parse::<i32>().ok()?);
        if !(0..=100).contains(&pourcent) {
            return None;
        }
        let id = decoder(c[1]);
        let genre = if id.starts_with("logi:") { "souris" } else if id.starts_with("ps:") || id.starts_with("xbox") { "manette" } else { genre_de(&id) };
        Some(Batterie { nom: nom_de(&id).into(), genre: genre.into(), source: "BatteryHub", logitech: id.starts_with("logi:"), pourcent, charge: c[3] == "1", mesure: secondes * 1000, ..Default::default() })
    };
    dernieres.into_iter().filter_map(lire).collect()
}
/// L'appareil est écrit lettre par lettre, huit chiffres hexadécimaux chacune.
fn decoder(hexa: &str) -> String {
    hexa.as_bytes().chunks_exact(8).filter_map(|m| u32::from_str_radix(std::str::from_utf8(m).ok()?, 16).ok()).filter(|c| (32..65536).contains(c)).filter_map(char::from_u32).collect()
}
fn nom_de(id: &str) -> &'static str {
    const NOMS: [(&str, &str); 5] = [("ps:0DF2", "Manette DualSense Edge"), ("ps:0CE6", "Manette DualSense"), ("ps:", "Manette PlayStation"), ("xbox", "Manette Xbox"), ("logi:", SANS_NOM)];
    NOMS.iter().find(|n| id.starts_with(n.0)).map_or("Appareil sans fil", |n| n.1)
}

#[cfg(test)]
mod essais {
    use super::*;
    fn b(nom: &str, genre: &str, pourcent: i32, source: &'static str, age: i64) -> Batterie {
        Batterie { nom: nom.into(), genre: genre.into(), pourcent, source, mesure: maintenant() - age * 60_000 - 1000, ..Default::default() }
    }
    fn logi(nom: &str, pourcent: i32, source: &'static str, age: i64) -> Batterie {
        Batterie { logitech: true, ..b(nom, "souris", pourcent, source, age) }
    }
    /// Une lecture par élément, l'une après l'autre.
    fn lectures(l: &[&[Batterie]]) -> String {
        let mut tout = vec![];
        for x in l {
            fusionner(&mut tout, x.to_vec());
        }
        tout.iter().map(|b| format!("{} {} {}", b.nom, b.pourcent, b.source)).collect::<Vec<_>>().join(", ")
    }
    #[test]
    fn genres() {
        assert_eq!(["WH-1000XM4", "Xbox Wireless Controller", "MX Keys Keyboard", "MX Master Mouse", "Truc"].map(genre_de), ["casque", "manette", "clavier", "souris", "autre"]);
    }
    #[test]
    fn plusieurs_logiciels() {
        let (ghub, ancien) = (logi("PRO X2", 80, "G HUB", 0), logi(SANS_NOM, 92, "BatteryHub", 40));
        assert_eq!(lectures(&[&[ghub.clone()], &[ancien.clone()]]), "PRO X2 80 G HUB");
        assert_eq!(lectures(&[&[ancien.clone()], &[logi("PRO X2", 85, "G HUB", 300)]]), "PRO X2 92 BatteryHub", "le nom retenu remplace « Appareil Logitech »");
        assert_eq!(lectures(&[&[logi("PRO X2", 85, "G HUB", 300)], &[ancien]]), "PRO X2 92 BatteryHub", "en veille : la mesure la plus récente gagne");
        let hyperx = b("HyperX Cloud II Wireless", "casque", 98, "Opti Monor", 0);
        assert_eq!(lectures(&[&[hyperx.clone()], &[b("HyperX Cloud II", "casque", 90, "Battery Hub", 9)]]), "HyperX Cloud II Wireless 98 Opti Monor");
        let ds = |n| b("Manette DualSense", "manette", n, "Opti Monor", 0);
        assert_eq!(lectures(&[&[ds(50), ds(70)]]), "Manette DualSense 50 Opti Monor, Manette DualSense 70 Opti Monor", "deux manettes identiques restent deux");
        let hub = |nom: &str, n, age| logi(nom, n, "Battery Hub", age);
        assert_eq!(lectures(&[&[hub("G502", 80, 300), hub("PRO X2", 70, 300)], &[hub("G502", 60, 0), hub("PRO X2", 50, 0)]]), "G502 60 Battery Hub, PRO X2 50 Battery Hub");
        assert_eq!(lectures(&[&[hub("G502", 80, 300)], &[hub("PRO X2", 50, 0), hub("G502", 60, 0)]]), "G502 60 Battery Hub, PRO X2 50 Battery Hub", "une nouvelle souris ne remplace pas l'autre");
        let xbox = |nom: &str, n, environ| Batterie { environ, ..b(nom, "manette", n, "Windows", 0) };
        assert_eq!(lectures(&[&[xbox("Xbox Wireless Controller", 73, false)], &[xbox("Manette Xbox", 60, true)]]), "Xbox Wireless Controller 73 Windows", "une seule, au niveau exact");
        assert_eq!(lectures(&[&[xbox("Xbox Wireless Controller", 73, false)], &[xbox("Manette Xbox", 60, true), xbox("Manette Xbox 2", 25, true)]]), "Xbox Wireless Controller 73 Windows, Manette Xbox 2 25 Windows");
        assert_eq!(lectures(&[&[ghub], &[b("Vieux casque", "casque", 40, "Battery Hub", 137_000)]]), "PRO X2 80 G HUB", "oublié depuis des mois");
        assert_eq!(lectures(&[&[hyperx], &[b("WH-1000XM4", "casque", 50, "Windows", 0)]]).matches(',').count(), 1, "deux casques différents restent deux");
    }
    #[test]
    fn memoire() {
        let d = std::env::temp_dir().join(format!("opti-logos-memoire-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("batteries.tsv");
        retenir(&f, &[Batterie { charge: true, ..b("Casque\té", "casque", 98, "Opti Monor", 20) }, logi("Souris", 40, "G HUB", 0), Batterie { environ: true, ..b("Xbox", "manette", 60, "Opti Monor", 0) }, b("Vieux", "autre", 9, "Opti Monor", 12_000)]);
        let relus = rappeler(&f);
        let vu: Vec<_> = relus.iter().map(|b| (b.nom.as_str(), b.pourcent, b.charge, b.logitech, b.environ, b.age())).collect();
        assert_eq!(vu, [("Casque é", 98, true, false, false, 20), ("Souris", 40, false, true, false, 0), ("Xbox", 60, false, false, true, 0)], "sans ce qui a plus d'une semaine");
        assert!(relus[0].veille() && !relus[0].en_charge(), "un casque éteint n'est plus « en charge »");
        let mut texte = std::fs::read_to_string(&f).unwrap();
        texte += "abîmé\tx\n\nA\tcasque\tzut\t0\t0\tx\t\n";
        std::fs::write(&f, texte).unwrap();
        assert_eq!(rappeler(&f).len(), 3, "lignes abîmées ignorées");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "aucun fichier provisoire oublié");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn autres_logiciels() {
        let d = std::env::temp_dir().join(format!("opti-logos-autres-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let ici = maintenant();
        std::fs::write(d.join("hub.json"), format!(r#"{{"devices":{{"a":{{"product":"Cloud II","customIcon":"headset","driverId":"hyperx","lastReading":{{"capacity":55,"charging":true}},"lastReadingAt":{ici}}},"b":{{"product":"Caché","hidden":true,"lastReading":{{"capacity":5}},"lastReadingAt":{ici}}},"c":{{"product":"Sans mesure"}},"d":{{"product":"G502","customName":"Ma souris","deviceType":"mouse","driverId":"logitech-hidpp","lastReading":{{"capacity":"41.6"}},"lastReadingAt":"2020-01-01T00:00:00Z"}}}}}}"#)).unwrap();
        let v = battery_hub(&d.join("hub.json"));
        assert_eq!(v.iter().map(|b| (b.nom.as_str(), b.genre.as_str(), b.pourcent, b.charge, b.logitech, b.age() > 9999)).collect::<Vec<_>>(), [("Cloud II", "casque", 55, true, false, false), ("Ma souris", "souris", 41, false, true, true)]);
        let code = |s: &str| s.chars().map(|c| format!("{:08x}", c as u32)).collect::<String>();
        let s = ici / 1000;
        std::fs::write(d.join("h.tsv"), format!("{s}\t{0}\t70\t0\n{s}\t{1}\t30\t0\n{s}\t{0}\t71\t1\nabîmé\n{s}\t{2}\t300\t0\n", code("logi:1"), code("ps:0DF2:x"), code("truc"))).unwrap();
        let v = historique(&d.join("h.tsv"));
        assert_eq!(v.iter().map(|b| (b.nom.as_str(), b.genre.as_str(), b.pourcent, b.charge)).collect::<Vec<_>>(), [(SANS_NOM, "souris", 71, true), ("Manette DualSense Edge", "manette", 30, false)]);
        assert!(battery_hub(&d.join("rien")).is_empty() && historique(&d.join("rien")).is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
}
