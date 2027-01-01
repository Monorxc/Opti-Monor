//! Une nouvelle version ouverte dans un autre dossier part de zéro : ni profils, ni logos, ni l'état d'origine de Windows. Ici, elle reprend ce que l'ancien dossier savait.
//! L'ancien dossier n'est jamais modifié. Ce qu'il y avait ici est gardé dans `Application\Donnees\avant-reprise`.
use crate::adaptation::meme_pc;
use crate::donnees::*;
use crate::langue::{t, tf};
use crate::pc::Rendu;
use serde_json::json;
use std::path::PathBuf;

/// Les choix de la personne : ceux de l'ancien dossier remplacent ceux d'ici.
const CHOIX: [&str; 6] = ["batteries.json", "profils.json", "jeux.json", "souris.json", "recherche.json", "apparence.json"];
/// Ce qui permet de tout remettre comme avant, et les options : réunis. Le plus ancien gagne, c'est lui qui a vu Windows avant nous.
const REUNIS: [&str; 7] = ["suivi.json", "services.json", "peripheriques.json", "departs.json", "ghub.json", "ecrans.json", "options.json"];
/// Des fichiers de texte, pris seulement s'il n'y en a pas ici.
const TEXTES_BRUTS: [&str; 7] = ["manettes.tsv", "langue.txt", "barre\\barre.ini", "barre\\tailles.ini", "dossiers\\dossiers.ini", "taches\\taches.ini", "musique\\musique.json"];
/// Dans `options.json` : « repris » ou « non ».
const CLE: &str = "AncienDossier";
/// Où il est : une fois écarté, Windows ne le dit plus.
const OU: &str = "AncienChemin";

/// L'ancien dossier, d'après le programme que Windows lance encore au démarrage. Le même PC et le même compte seulement.
pub fn trouver(d: &Dossier) -> Option<Dossier> {
    if d.options()[CLE] == "repris" {
        return None;
    }
    let programme = if crate::pc::a_blanc() { std::env::var("OPTI_ESSAI_ANCIEN").unwrap_or_default() } else { crate::batteries::programme_de_windows() };
    valable(d, &programme).or_else(|| valable(d, &mot(&d.options()[OU])))
}
fn valable(d: &Dossier, programme: &str) -> Option<Dossier> {
    let ancien = PathBuf::from(programme.trim().trim_matches('"')).ancestors().nth(3).map(|p| Dossier(p.to_path_buf()))?;
    let bas = |x: &Dossier| x.0.display().to_string().trim_end_matches('\\').to_lowercase();
    let quelque_chose = ["batteries.json", "profils.json"].iter().any(|n| ancien.donnee(n).is_file());
    (bas(&ancien) != bas(d) && ancien.complet() && quelque_chose && meme_pc(d, &ancien)).then_some(ancien)
}
/// La personne n'a pas encore répondu, et rien n'a été choisi ici, ou les deux dossiers se contredisent : on le lui propose en s'ouvrant.
pub fn a_proposer(d: &Dossier, autre_ouvert: bool) -> bool {
    d.options()[CLE].is_null() && (autre_ouvert || !["batteries.json", "suivi.json"].iter().any(|n| d.donnee(n).exists()))
}
fn noter(d: &Dossier, mot: &str) -> Rendu<()> {
    let mut o = d.options();
    if !o.is_object() {
        o = json!({});
    }
    o[CLE] = json!(mot);
    d.ecrire("options.json", &o).map_err(|e| e.to_string())
}
/// Les deux ne tournent pas ensemble : l'ancien remettrait sans arrêt ses réglages à la souris.
pub fn refuser(d: &Dossier, ancien: &Dossier) -> Rendu<()> {
    noter(d, "non")?;
    let mut o = d.options();
    o[OU] = json!(ancien.batteries_exe().display().to_string());
    d.ecrire("options.json", &o).map_err(|e| e.to_string())?;
    crate::batteries::ecarter_anciens(d)
}
/// Les profils de l'ancien dossier, et ceux que la personne a déjà réglés ici : aucun n'est perdu.
fn profils(ancien: Value, ici: &Value) -> Value {
    let mut v = ancien;
    let mut l: Vec<Value> = liste(&v["Liste"]).into_iter().cloned().collect();
    for p in liste(&ici["Liste"]).into_iter().filter(|p| !p["Date"].is_null()) {
        let mut p = p.clone();
        if l.iter().any(|x| x["Nom"] == p["Nom"]) {
            p["Nom"] = json!(tf("%1 (nouveau)", &[&mot(&p["Nom"])]));
        }
        if !l.iter().any(|x| x["Id"] == p["Id"]) {
            l.push(p);
        }
    }
    v["Liste"] = json!(l);
    v
}
/// Les deux ensemble : le premier gagne, les listes s'ajoutent.
fn joindre(a: Value, b: Value) -> Value {
    match (a, b) {
        (Value::Object(mut a), Value::Object(b)) => {
            for (k, v) in b {
                let v = if let Some(x) = a.remove(&k) { joindre(x, v) } else { v };
                a.insert(k, v);
            }
            Value::Object(a)
        }
        (Value::Array(mut a), Value::Array(b)) => {
            for x in b {
                if !a.contains(&x) {
                    a.push(x);
                }
            }
            Value::Array(a)
        }
        (Value::Null, b) => b,
        (a, _) => a,
    }
}
/// Dans `suivi.json`, un réglage déjà noté par l'ancien dossier reste entier : mélanger deux relevés en donnerait un faux.
fn reunir(nom: &str, ancien: Value, ici: Value) -> Value {
    if nom != "suivi.json" {
        return joindre(ancien, ici);
    }
    let (Value::Object(mut a), Value::Object(b)) = (ancien.clone(), ici) else { return ancien };
    for (partie, v) in b {
        match (a.get_mut(&partie), v) {
            (Some(Value::Object(x)), Value::Object(y)) => {
                for (k, v) in y {
                    x.entry(k).or_insert(v);
                }
            }
            (Some(_), _) => {}
            (None, v) => drop(a.insert(partie, v)),
        }
    }
    Value::Object(a)
}

/// Tout est lu et vérifié avant d'écrire quoi que ce soit. Si une écriture rate, ce qu'il y avait ici revient.
pub fn reprendre(d: &Dossier, ancien: &Dossier) -> Rendu<()> {
    // Mis à la main ou par un jeu : ce qu'il a fermé et mis en pause n'est noté que là-bas.
    let s = situation(ancien);
    if s.en_jeu || s.a_rouvrir || s.partie.is_some() {
        return Err(t("L'ancien Opti Monor est encore en mode Jeu : ouvre-le, repasse en Bureautique, puis recommence."));
    }
    let lire = |x: &Dossier, nom: &str| -> Rendu<Option<Value>> {
        if !x.donnee(nom).is_file() {
            return Ok(None);
        }
        Some(x.lire(nom)).filter(|v| !v.is_null()).map(Some).ok_or_else(|| tf("Le fichier %1 est illisible.", &[&x.donnee(nom).display()]))
    };
    let mut ecrire: Vec<(&str, Value)> = vec![];
    for nom in CHOIX {
        let Some(v) = lire(ancien, nom)? else { continue };
        ecrire.push((nom, match nom {
            "profils.json" => profils(v, &lire(d, nom)?.unwrap_or(Value::Null)),
            // La souris a pu être réglée ici depuis : c'est ce choix-là qui compte.
            "souris.json" => joindre(lire(d, nom)?.unwrap_or(Value::Null), v),
            _ => v,
        }));
    }
    for nom in REUNIS {
        if let Some(v) = lire(ancien, nom)? {
            ecrire.push((nom, reunir(nom, v, lire(d, nom)?.unwrap_or(Value::Null))));
        }
    }
    let textes: Vec<&str> = TEXTES_BRUTS.into_iter().filter(|n| ancien.donnee(n).is_file() && !d.donnee(n).exists()).collect();
    let garde = d.donnee("avant-reprise");
    let dit = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(&garde).map_err(dit)?;
    let mut avant: Vec<(&str, Vec<u8>)> = vec![];
    for nom in ecrire.iter().map(|x| x.0).chain(["options.json"]).filter(|n| d.donnee(n).is_file()) {
        let o = std::fs::read(d.donnee(nom)).map_err(dit)?;
        // Une première reprise ratée puis refaite ne doit pas écraser ce qu'il y avait au tout début.
        if !garde.join(nom).exists() {
            std::fs::write(garde.join(nom), &o).map_err(dit)?;
        }
        avant.push((nom, o));
    }
    let fait = (|| {
        for (nom, v) in &ecrire {
            d.ecrire(nom, v).map_err(dit)?;
        }
        for nom in &textes {
            std::fs::create_dir_all(d.donnee(nom).parent().unwrap_or(&d.0)).map_err(dit)?;
            std::fs::copy(ancien.donnee(nom), d.donnee(nom)).map_err(dit)?;
        }
        noter(d, "repris")
    })();
    if fait.is_err() {
        for nom in ecrire.iter().map(|x| x.0).chain(textes.iter().copied()).chain(["options.json"]) {
            // Ce qu'il y avait juste avant cet essai-ci, pas au premier.
            let _ = match avant.iter().find(|x| x.0 == nom) {
                Some((_, o)) => std::fs::write(d.donnee(nom), o),
                None => std::fs::remove_file(d.donnee(nom)),
            };
        }
    }
    fait
}

#[cfg(test)]
mod essais {
    use super::*;
    fn dossier(nom: &str) -> Dossier {
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-reprise-{nom}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&d.0);
        std::fs::create_dir_all(d.donnee("")).unwrap();
        std::fs::create_dir_all(d.batteries_exe().parent().unwrap()).unwrap();
        std::fs::write(d.exe(), "").unwrap();
        d.ecrire("pc.json", &json!({ "Windows": "W", "Compte": "C" })).unwrap();
        d
    }
    fn effacer(v: &[&Dossier]) {
        v.iter().for_each(|d| std::fs::remove_dir_all(&d.0).unwrap());
    }
    #[test]
    fn le_bon_dossier() {
        let (d, a) = (dossier("ici"), dossier("ancien"));
        let exe = a.batteries_exe().display().to_string();
        assert!(valable(&d, &exe).is_none(), "il n'y a rien à y reprendre");
        a.ecrire("batteries.json", &json!({ "Actif": true })).unwrap();
        assert_eq!(valable(&d, &format!("\"{exe}\"")).unwrap().0, a.0);
        assert!(valable(&a, &exe.to_uppercase()).is_none(), "c'est ce dossier-ci");
        assert!(valable(&d, "").is_none() && valable(&d, "C:\\x.exe").is_none() && valable(&d, "C:\\a\\b\\c\\d.exe").is_none());
        a.ecrire("pc.json", &json!({ "Windows": "W", "Compte": "Autre" })).unwrap();
        assert!(valable(&d, &exe).is_none(), "l'état d'origine d'un autre compte serait faux ici");
        effacer(&[&d, &a]);
    }
    #[test]
    fn reprise_entiere() {
        let (d, a) = (dossier("neuf"), dossier("vieux"));
        assert!(a_proposer(&d, false));
        a.ecrire("batteries.json", &json!({ "Actif": true, "Places": { "x": "horloge" } })).unwrap();
        a.ecrire("profils.json", &json!({ "Liste": [{ "Nom": "Tir" }] })).unwrap();
        a.ecrire("suivi.json", &json!({ "Origine": { "Un": { "Valeur": 1 } } })).unwrap();
        a.ecrire("services.json", &json!({ "Coupes": ["a", "b"] })).unwrap();
        a.ecrire("options.json", &json!({ "VueBatteries": "Liste" })).unwrap();
        std::fs::write(a.donnee("langue.txt"), "en").unwrap();
        for (x, nom, s) in [(&a, "barre", "Remplacer=1"), (&a, "dossiers", "theme=3"), (&d, "dossiers", "theme=1")] {
            std::fs::create_dir_all(x.donnee(nom)).unwrap();
            std::fs::write(x.donnee(nom).join(format!("{nom}.ini")), s).unwrap();
        }
        d.ecrire("profils.json", &json!({ "Liste": [{ "Id": "1", "Nom": "Tir", "Date": "2026-12-31T00:23:17" }, { "Id": "2", "Nom": "Steam", "Date": null }] })).unwrap();
        a.ecrire("souris.json", &json!({ "Hz": 1000, "Dpi": 1200 })).unwrap();
        d.ecrire("souris.json", &json!({ "Hz": 4000 })).unwrap();
        d.ecrire("suivi.json", &json!({ "Origine": { "Un": { "Valeur": 0, "Type": "x" }, "Deux": 2 } })).unwrap();
        d.ecrire("services.json", &json!({ "Coupes": ["b", "c"] })).unwrap();
        assert!(!a_proposer(&d, false), "quelque chose a déjà été changé d'ici : la ligne de l'onglet suffit");
        assert!(a_proposer(&d, true), "sauf si l'ancien programme tourne encore : il remettrait ses réglages");
        reprendre(&d, &a).unwrap();
        assert_eq!(d.lire("batteries.json")["Places"]["x"], "horloge");
        let noms: Vec<String> = liste(&d.lire("profils.json")["Liste"]).iter().map(|p| mot(&p["Nom"])).collect();
        assert_eq!(noms, ["Tir", "Tir (nouveau)"], "celui réglé ici reste, ceux de départ laissent la place");
        assert_eq!(d.lire("souris.json"), json!({ "Hz": 4000, "Dpi": 1200 }), "le dernier choix de la personne");
        assert_eq!(d.lire("suivi.json"), json!({ "Origine": { "Un": { "Valeur": 1 }, "Deux": 2 } }), "le plus ancien gagne, entier");
        assert_eq!(d.lire("services.json")["Coupes"], json!(["a", "b", "c"]));
        assert_eq!((d.options()["VueBatteries"].clone(), d.options()[CLE].clone()), (json!("Liste"), json!("repris")));
        assert_eq!(std::fs::read_to_string(d.donnee("langue.txt")).unwrap(), "en");
        assert_eq!(["barre\\barre.ini", "dossiers\\dossiers.ini"].map(|n| std::fs::read_to_string(d.donnee(n)).unwrap()), ["Remplacer=1", "theme=1"], "ceux de nos programmes aussi, sauf s'ils ont déjà servi ici");
        assert_eq!(lire_json(&d.donnee("avant-reprise").join("profils.json")).unwrap()["Liste"][1]["Nom"], "Steam");
        assert_eq!(a.lire("suivi.json"), json!({ "Origine": { "Un": { "Valeur": 1 } } }), "l'ancien dossier ne bouge pas");
        assert!(trouver(&d).is_none() && !a.donnee("avant-reprise").exists());
        effacer(&[&d, &a]);
    }
    #[test]
    fn rien_a_moitie() {
        let (d, a) = (dossier("sain"), dossier("abime"));
        d.ecrire("profils.json", &json!({ "Liste": ["ici"] })).unwrap();
        a.ecrire("batteries.json", &json!({ "Actif": true })).unwrap();
        std::fs::write(a.donnee("suivi.json"), "{ coupé").unwrap();
        assert!(reprendre(&d, &a).unwrap_err().contains("suivi.json"));
        assert!(!d.donnee("batteries.json").exists() && d.lire("profils.json")["Liste"][0] == "ici");
        // Une écriture qui rate au milieu : un dossier porte le nom du fichier à écrire.
        std::fs::remove_file(a.donnee("suivi.json")).unwrap();
        a.ecrire("profils.json", &json!({ "Liste": ["ancien"] })).unwrap();
        a.ecrire("souris.json", &json!({ "Hz": 1000 })).unwrap();
        std::fs::create_dir_all(d.donnee("souris.json").join("x")).unwrap();
        assert!(reprendre(&d, &a).is_err());
        assert!(!d.donnee("batteries.json").exists() && d.lire("profils.json")["Liste"][0] == "ici");
        // Un deuxième essai raté rend ce qu'il y avait juste avant lui, pas avant le premier.
        d.ecrire("profils.json", &json!({ "Liste": ["changé depuis"] })).unwrap();
        assert!(reprendre(&d, &a).is_err());
        assert_eq!(d.lire("profils.json")["Liste"][0], "changé depuis");
        // Le mode Jeu mis à la main n'écrit que ce fichier-là.
        let a_la_main = a.0.join("etat.json");
        ecrire_json(&a_la_main, &json!({ "Demarrage": "2020-01-01T00:00:00Z", "Services": [], "Applis": [{ "Nom": "x" }] })).unwrap();
        assert!(reprendre(&d, &a).unwrap_err().contains("mode Jeu"));
        std::fs::remove_file(a_la_main).unwrap();
        a.ecrire("partie.json", &json!({})).unwrap();
        assert!(reprendre(&d, &a).unwrap_err().contains("mode Jeu"));
        noter(&d, "non").unwrap();
        assert!(!a_proposer(&d, true));
        effacer(&[&d, &a]);
    }
}
