//! Les Hz et les DPI de la souris, changés par G HUB comme dans l'onglet Souris. Aucun profil n'est modifié.
use crate::base::{ecoute, mot, nombre, vrai};
use crate::ghub::Prise;
use crate::langue::{t, tf};
use crate::logitech;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EtatSouris {
    pub id: String,
    pub prefixe: String,
    /// Pourquoi elle n'est pas réglable, vide si elle l'est.
    pub souci: &'static str,
    /// Sans G HUB : la souris elle-même répond.
    pub directe: bool,
    pub sans_fil: bool,
    pub hz: i32,
    pub dpi: i32,
    pub frequences: Vec<i32>,
    /// Les DPI acceptés : minimum, maximum, pas.
    pub zones: Vec<[i32; 3]>,
}
const HABITUELS: [i32; 6] = [400, 800, 1200, 1600, 2400, 3200];
const FERMEE: &str = "G HUB est fermé";
const MUETTE: &str = "G HUB ne répond pas";
impl EtatSouris {
    pub fn choix_dpi(&self) -> Vec<i32> {
        let accepte = |d: i32| self.zones.is_empty() || self.zones.iter().any(|z| d >= z[0] && d <= z[1] && (d - z[0]) % z[2].max(1) == 0);
        let mut v: Vec<i32> = HABITUELS.into_iter().filter(|d| accepte(*d)).chain([self.dpi]).filter(|d| *d > 0).collect();
        v.sort();
        v.dedup();
        v
    }
    fn souci(souci: &'static str) -> EtatSouris {
        EtatSouris { souci, ..Default::default() }
    }
}
fn entier(v: &Value) -> i32 {
    nombre(v) as i32
}
fn liste(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn nombres(v: &Value) -> Vec<i32> {
    let mut n: Vec<i32> = liste(v).map(entier).collect();
    n.sort();
    n
}
fn zone(z: &Value) -> [i32; 3] {
    [entier(&z["min"]), entier(&z["max"]), entier(&z["steps"])]
}
/// Une connexion le temps de l'action.
fn prise() -> Result<Prise, &'static str> {
    if !ecoute(9010) {
        return Err(FERMEE);
    }
    Prise::ouvrir().ok_or(MUETTE)
}

/// Jamais d'erreur : ce qui empêche de la régler est dans `souci`.
pub fn lire() -> EtatSouris {
    match prise() {
        Ok(mut p) => lire_par(&mut p),
        Err(FERMEE) => logitech::pour_le_menu(),
        Err(e) => EtatSouris::souci(e),
    }
}
fn lire_par(p: &mut Prise) -> EtatSouris {
    let mut demander = |chemin: String| p.lire(&chemin).unwrap_or_default();
    let tous = demander("/devices/list".into());
    let Some(a) = liste(&tous["deviceInfos"]).find(|x| x["deviceType"] == "MOUSE" && x["state"] == "ACTIVE") else { return EtatSouris::souci("aucune, ou en veille") };
    if vrai(&a["onboardMode"]) {
        return EtatSouris::souci("réglée par sa mémoire intégrée");
    }
    let id = mot(&a["id"]);
    let possibles = demander(format!("/report_rate/{id}/report_rate_list"));
    let actuelle = demander(format!("/report_rate/{id}/report_rate"));
    let dpi = entier(&demander(format!("/mouse/{id}/dpi"))["dpi"]);
    let infos = &demander(format!("/mouse/{id}/info"))["dpiInfo"];
    let par_radio = nombres(&possibles["wirelessRates"]);
    // C'est la fréquence sans fil qui se règle, même quand le câble de charge est branché.
    let sans_fil = vrai(&a["hasWirelessInterface"]) && !par_radio.is_empty();
    let zones = if let Some(z) = infos["ranges"]["rangesX"].as_object() {
        z.values().map(zone).collect()
    } else if infos["range"].is_object() {
        vec![zone(&infos["range"])]
    } else {
        nombres(&infos["values"]["valuesX"]).into_iter().chain(nombres(&infos["levels"]["levels"])).map(|d| [d, d, 1]).collect()
    };
    EtatSouris {
        prefixe: mot(&a["slotPrefix"]),
        souci: "",
        directe: false,
        sans_fil,
        hz: entier(&actuelle[if sans_fil { "wirelessRate" } else { "value" }]),
        dpi,
        frequences: if sans_fil { par_radio } else { nombres(&possibles["rates"]) },
        zones,
        id,
    }
}

fn carte(p: &mut Prise, id: &str) -> Value {
    p.lire_avec("/card", &json!({ "@type": "type.googleapis.com/logi.protocol.cards.Card.Id", "id": id })).unwrap_or_default()
}
/// Le préréglage de sensibilité du profil G HUB actif, celui que montre G HUB.
fn prereglage(p: &mut Prise, prefixe: &str) -> Value {
    let actif = mot(&p.lire("/profile/active").unwrap_or_default()["id"]);
    let tous = p.lire("/profiles").unwrap_or_default();
    let voulu = format!("{prefixe}_mouse_sensitivity");
    let place = liste(&tous["profiles"]).find(|x| mot(&x["id"]) == actif).and_then(|x| liste(&x["assignments"]).find(|a| a["slotId"] == *voulu));
    let numero = place.map_or(String::new(), |x| mot(&x["cardId"]));
    if numero.is_empty() {
        return Value::Null;
    }
    match mot(&carte(p, &numero)["mouseSensitivity"]["presetId"]) {
        id if id.is_empty() => Value::Null,
        id => carte(p, &id),
    }
}
/// Change le niveau de DPI en cours dans un préréglage, et lui seul. Faux si aucune case ne correspond. Un niveau déjà dans la liste est seulement choisi : les autres restent.
fn changer_dpi(reglages: &mut Value, avant: i32, niveau: i32, dpi: i32) -> bool {
    let table = &mut reglages["advancedDpiTable"];
    let defaut = mot(&table["defaultIndex"]);
    if let Some(cases) = table["entries"].as_object_mut() {
        let libre = |c: &Value| !vrai(&c["disabled"]);
        let ici = niveau.to_string();
        let la = cases.iter().find(|(k, c)| libre(c) && **k == ici && entier(&c["dpi"]) == avant).or_else(|| cases.iter().find(|(k, c)| libre(c) && **k == defaut)).map(|(k, _)| k.clone());
        let Some(c) = la.and_then(|k| cases.get_mut(&k)) else { return false };
        for champ in ["dpi", "dpiX", "dpiY"] {
            if c.get(champ).is_some_and(|v| !v.is_null()) {
                c[champ] = dpi.into();
            }
        }
        return true;
    }
    let table = &mut reglages["dpiTable"]; // souris plus anciennes : une simple liste
    let mut niveaux = nombres(&table["levels"]);
    if !niveaux.contains(&avant) {
        return false;
    }
    if !niveaux.contains(&dpi) {
        niveaux.iter_mut().filter(|d| **d == avant).for_each(|d| *d = dpi);
        niveaux.sort();
        niveaux.dedup();
        table["levels"] = niveaux.into();
    }
    for champ in ["defaultDpi", "shiftDpi", "activeDpi"] {
        if table.get(champ).is_some_and(|v| entier(v) == avant) {
            table[champ] = dpi.into();
        }
    }
    true
}
fn suivie(p: &mut Prise, chemin: &str, champ: &str, voulu: i32) -> bool {
    (0..12).any(|_| {
        entier(&p.lire(chemin).unwrap_or_default()[champ]) == voulu || {
            std::thread::sleep(Duration::from_millis(80));
            false
        }
    })
}
/// L'erreur peut être montrée telle quelle.
pub fn regler(donnees: &Path, e: &EtatSouris, dpi: bool, valeur: i32) -> Result<(), String> {
    if e.directe {
        let Some((hz, points)) = logitech::regler(donnees, (!dpi).then_some(valeur), dpi.then_some(valeur)) else { return Err(t("La souris n'a pas répondu.").into()) };
        return match dpi {
            false if hz != valeur => Err(tf("La souris est restée à %1 Hz.", &[&hz])),
            true if points != valeur => Err(tf("La souris est restée à %1 DPI.", &[&points])),
            _ => Ok(()),
        };
    }
    let p = &mut prise().map_err(t)?;
    let (chemin, champ) = if dpi { (format!("/mouse/{}/dpi", e.id), "dpi") } else { (format!("/report_rate/{}/report_rate", e.id), if e.sans_fil { "wirelessRate" } else { "value" }) };
    let mut actuel = p.lire(&chemin).unwrap_or_default();
    let (avant, niveau) = (entier(&actuel[champ]), entier(&actuel["dpiIndex"]));
    if avant == valeur {
        return Ok(());
    }
    let mut c = prereglage(p, &e.prefixe);
    let intacte = c.clone();
    let modifiable = c["mouseSettings"].is_object() && !vrai(&c["readOnly"]);
    if dpi {
        if !modifiable || !changer_dpi(&mut c["mouseSettings"], avant, niveau, valeur) {
            return Err(t("Ton préréglage G HUB n'est pas modifiable : change les DPI dans G HUB.").into());
        }
        p.ecrire("/card", &c);
        if suivie(p, &chemin, champ, valeur) {
            return Ok(());
        }
        p.ecrire("/card", &intacte); // rien ne reste à moitié
        return Err(tf("La souris est restée à %1 DPI.", &[&avant]));
    }
    if modifiable && c["mouseSettings"]["reportRate"].is_object() {
        c["mouseSettings"]["reportRate"][champ] = valeur.into();
        p.ecrire("/card", &c);
        if suivie(p, &chemin, champ, valeur) {
            return Ok(());
        }
    }
    // G HUB n'a pas suivi le préréglage : on demande directement à la souris.
    if !actuel.is_object() {
        actuel = json!({});
    }
    actuel["deviceId"] = e.id.clone().into();
    actuel[champ] = valeur.into();
    p.ecrire(&chemin, &actuel);
    if suivie(p, &chemin, champ, valeur) { Ok(()) } else { Err(tf("La souris est restée à %1 Hz.", &[&avant])) }
}

#[cfg(test)]
pub mod essais {
    use super::*;
    pub fn exemple() -> EtatSouris {
        EtatSouris { id: "dev0".into(), sans_fil: true, hz: 1000, dpi: 1230, frequences: vec![125, 1000, 4000, 8000], zones: vec![[100, 1000, 5], [1000, 2000, 10]], ..Default::default() }
    }
    #[test]
    fn dpi_proposes() {
        assert_eq!(exemple().choix_dpi(), [400, 800, 1200, 1230, 1600], "ceux que la souris accepte, et le sien");
    }
    #[test]
    fn preregles() {
        let lu = |s: &str| serde_json::from_str::<Value>(s).unwrap();
        let mut r = lu(r#"{"advancedDpiTable":{"defaultIndex":2,"entries":{"1":{"disabled":false,"dpi":800,"dpiX":800,"dpiY":800},"2":{"disabled":false,"dpi":1200,"dpiX":1200,"dpiY":1200},"3":{"disabled":true,"dpi":1200}}}}"#);
        assert!(changer_dpi(&mut r, 1200, 2, 1600), "G HUB récent : le niveau en cours, et lui seul");
        assert_eq!(r.to_string(), r#"{"advancedDpiTable":{"defaultIndex":2,"entries":{"1":{"disabled":false,"dpi":800,"dpiX":800,"dpiY":800},"2":{"disabled":false,"dpi":1600,"dpiX":1600,"dpiY":1600},"3":{"disabled":true,"dpi":1200}}}}"#);
        let mut v = lu(r#"{"dpiTable":{"levels":[400,800,1600],"defaultDpi":800,"shiftDpi":400}}"#);
        assert!(changer_dpi(&mut v, 800, 1, 1000));
        assert_eq!(v["dpiTable"].to_string(), r#"{"levels":[400,1000,1600],"defaultDpi":1000,"shiftDpi":400}"#);
        assert!(!changer_dpi(&mut v, 555, 1, 1000));
        assert!(changer_dpi(&mut v, 1000, 1, 1600), "un niveau déjà dans la liste : aucun autre ne disparaît");
        assert_eq!(v["dpiTable"].to_string(), r#"{"levels":[400,1000,1600],"defaultDpi":1600,"shiftDpi":400}"#);
    }
    /// La vraie souris, lue seulement.
    #[test]
    fn la_vraie() {
        let e = lire();
        println!("{e:?}");
        assert!(e.souci.is_empty() == e.frequences.contains(&e.hz), "{e:?}");
    }
}
