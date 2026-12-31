//! La souris Logitech : sa fréquence et ses DPI, lus et changés à travers G HUB sur ce PC (ws://127.0.0.1:9010).
//! G HUB fermé : `Batteries.exe` parle directement à la souris.
//! Même méthode que la 1.11.3 : le préréglage de sensibilité du profil G HUB actif est mis à jour, comme par sa propre fenêtre.
use crate::donnees::{liste, mot, vrai, Dossier, A_BLANC, NOTES};
use crate::langue::{t, tf};
use crate::{batteries, pc, systeme};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU16, Ordering::Relaxed};
use std::sync::RwLock;
use std::time::{Duration, Instant};

const VRAI_PORT: u16 = 9010;
/// Les essais parlent à un faux G HUB, sur un autre port.
pub static PORT: AtomicU16 = AtomicU16::new(VRAI_PORT);

/// Des DPI acceptés, de `min` à `max`, de `pas` en `pas`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneDpi {
    pub min: i64,
    pub max: i64,
    pub pas: i64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Modele {
    pub id: String,
    pub prefixe: String,
    pub nom: String,
    pub sans_fil: bool,
    /// Sans fil, mais son câble de charge est branché.
    pub branchee: bool,
    /// Ses réglages sont ceux gardés dans la souris : G HUB ne la change plus.
    pub integree: bool,
    /// Lue et réglée sans G HUB.
    pub directe: bool,
    pub frequence: i64,
    pub frequences: Vec<i64>,
    /// 0 : elle ne les donne pas.
    pub dpi: i64,
    pub zones: Vec<ZoneDpi>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Souris {
    #[default]
    Inconnue,
    /// G HUB est installé, mais pas lancé.
    Ferme,
    SansGHub,
    /// Rien de Logitech n'est branché.
    Aucune,
    Absente,
    /// Ce que G HUB a répondu.
    Muette(String),
    Prete(Modele),
}
impl Souris {
    pub fn modele(&self) -> Option<&Modele> {
        if let Souris::Prete(m) = self { Some(m) } else { None }
    }
}

type Reponse<T> = Result<T, String>;
fn muet() -> String {
    t("G HUB ne répond pas.")
}

pub const HABITUELS: [i64; 6] = [400, 800, 1200, 1600, 2400, 3200];
impl Modele {
    /// La valeur acceptée par la souris la plus proche.
    pub fn dpi_proche(&self, dpi: i64) -> i64 {
        let loin = |z: &&ZoneDpi| (dpi - z.min).abs().min((dpi - z.max).abs());
        let Some(z) = self.zones.iter().find(|z| (z.min..=z.max).contains(&dpi)).or_else(|| self.zones.iter().min_by_key(loin)) else { return dpi };
        let v = dpi.clamp(z.min, z.max);
        z.max.min(z.min + ((v - z.min) as f64 / z.pas as f64).round_ties_even() as i64 * z.pas)
    }
    /// Les DPI proposés : les habituels que la souris accepte, et `autres` (la valeur du moment, celle du profil).
    pub fn choix_dpi(&self, autres: &[i64]) -> Vec<i64> {
        let mut v: Vec<i64> = HABITUELS.into_iter().filter(|d| self.dpi_proche(*d) == *d).chain(autres.iter().copied().filter(|d| *d > 0)).collect();
        v.sort();
        v.dedup();
        v
    }
}

pub fn ghub() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into())).join("LGHUB\\system_tray\\lghub_system_tray.exe")
}

pub fn lire() -> Souris {
    let absent = || if ghub().is_file() { Souris::Ferme } else { Souris::SansGHub };
    // Pour les mesures : comme sur un PC sans G HUB.
    #[cfg(feature = "scenario")]
    if std::env::var_os("OPTI_SANS_GHUB").is_some() {
        return directement().unwrap_or_else(absent);
    }
    // Sans lui, frapper à une porte fermée prendrait deux secondes.
    if PORT.load(Relaxed) == VRAI_PORT && systeme::processus(&["lghub_agent"]).is_empty() {
        return directement().unwrap_or_else(absent);
    }
    let Ok(prise) = Prise::ouvrir() else { return absent() };
    match demander(prise) {
        Ok(Some(s)) => Souris::Prete(s),
        Ok(None) => Souris::Absente,
        Err(e) => Souris::Muette(e),
    }
}

// ------------------------------------------------------ Sans G HUB ------

static DOSSIER: RwLock<Option<Dossier>> = RwLock::new(None);
/// Où trouver le petit programme qui parle à la souris.
pub fn preparer(d: &Dossier) {
    if DOSSIER.read().is_ok_and(|x| x.as_ref().is_none_or(|x| x.0 != d.0)) {
        *DOSSIER.write().unwrap_or_else(|e| e.into_inner()) = Some(d.clone());
    }
}
fn appeler(mots: &[&str]) -> Option<String> {
    let d = DOSSIER.read().ok()?.clone().filter(batteries::sait_souris)?;
    let mots: Vec<&str> = ["souris"].iter().chain(mots).copied().collect();
    pc::commande(&d.batteries_exe().display().to_string(), &mots, 10).ok().map(|r| r.texte.trim().to_string())
}
/// `None` : ce Batteries.exe est trop ancien, ou n'a pas répondu.
fn directement() -> Option<Souris> {
    comprendre(&appeler(&[])?)
}
/// « prete », puis son nom, sans fil, réglée par sa mémoire, les Hz, ceux possibles, les DPI et leurs zones.
fn comprendre(texte: &str) -> Option<Souris> {
    let c: Vec<&str> = texte.split('\t').collect();
    let nombres = |s: &str| -> Vec<i64> { s.split(',').filter_map(|n| n.parse().ok()).collect() };
    Some(match c[..] {
        ["aucune"] => Souris::Aucune,
        ["absente"] => Souris::Absente,
        ["prete", nom, sans_fil, _, hz, frequences, dpi, zones] => Souris::Prete(Modele {
            nom: nom.into(),
            sans_fil: sans_fil == "1",
            directe: true,
            frequence: hz.parse().ok()?,
            frequences: nombres(frequences),
            dpi: dpi.parse().ok()?,
            zones: zones.split(',').filter_map(|z| if let [min, max, pas] = nombres(&z.replace('-', ","))[..] { Some(ZoneDpi { min, max, pas: pas.max(1) }) } else { None }).collect(),
            ..Default::default()
        }),
        _ => return None,
    })
}
/// Rend ce que la souris a vraiment pris.
fn regler_directement(quoi: &str, n: i64) -> Reponse<i64> {
    let r = appeler(&[quoi, &n.to_string()]).unwrap_or_default();
    let lu = r.split_once('\t').and_then(|(hz, dpi)| if quoi == "hz" { hz } else { dpi }.parse().ok());
    lu.ok_or_else(|| t("La souris n'a pas répondu."))
}
/// Note ce que la souris a en ce moment, pour le lui redonner plus tard.
pub fn retenir(d: &Dossier) -> bool {
    batteries::sait_souris(d) && pc::faire_commande(&d.batteries_exe().display().to_string(), &["souris", "retenir"], 10).is_ok_and(|r| r.code == 0)
}

fn entier(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| mot(v).parse().ok()).unwrap_or(0)
}
fn demander(mut g: Prise) -> Reponse<Option<Modele>> {
    let tout = g.lire("/devices/list")?;
    let Some(s) = liste(&tout["deviceInfos"]).into_iter().find(|s| s["deviceType"] == "MOUSE" && s["state"] == "ACTIVE") else { return Ok(None) };
    let id = mot(&s["id"]);
    let possibles = g.lire(&format!("/report_rate/{id}/report_rate_list"))?;
    let actuel = g.lire(&format!("/report_rate/{id}/report_rate"))?;
    // Souris sans fil : c'est la fréquence sans fil qui se règle, même quand le câble de charge est branché.
    let sans_fil = vrai(&s["hasWirelessInterface"]) && vrai(&possibles["wirelessRates"]);
    let mut frequences: Vec<i64> = liste(&possibles[if sans_fil { "wirelessRates" } else { "rates" }]).into_iter().map(entier).collect();
    frequences.sort();
    let (dpi, zones) = dpi_de(&mut g, &id).unwrap_or_default(); // une souris qui ne les donne pas garde sa fréquence réglable
    Ok(Some(Modele {
        id,
        prefixe: mot(&s["slotPrefix"]),
        nom: mot(&s["displayName"]),
        sans_fil,
        branchee: sans_fil && s["connectionType"] != "WIRELESS",
        integree: vrai(&s["onboardMode"]),
        directe: false,
        frequence: entier(&actuel[if sans_fil { "wirelessRate" } else { "value" }]),
        frequences,
        dpi,
        zones,
    }))
}
/// Les DPI du moment et ceux que la souris accepte. Une partie des souris a des pas plus larges en montant.
fn dpi_de(g: &mut Prise, id: &str) -> Reponse<(i64, Vec<ZoneDpi>)> {
    let dpi = entier(&g.lire(&format!("/mouse/{id}/dpi"))?["dpi"]);
    let infos = &g.lire(&format!("/mouse/{id}/info"))?["dpiInfo"];
    let zone = |z: &Value| ZoneDpi { min: entier(&z["min"]), max: entier(&z["max"]), pas: entier(&z["steps"]).max(1) };
    let plages = &infos["ranges"]["rangesX"];
    let mut zones: Vec<ZoneDpi> = if vrai(plages) {
        plages.as_object().map_or_else(|| liste(plages), |o| o.values().collect()).into_iter().map(zone).collect()
    } else if vrai(&infos["range"]) {
        vec![zone(&infos["range"])]
    } else {
        liste(&infos["values"]["valuesX"]).into_iter().chain(liste(&infos["levels"]["levels"])).map(entier).filter(|n| *n > 0).map(|n| ZoneDpi { min: n, max: n, pas: 1 }).collect()
    };
    zones.sort_by_key(|z| z.min);
    Ok((dpi, zones))
}

// ------------------------------------------------------------- Changer ------

/// Pendant les essais, la vraie souris n'est jamais changée : c'est seulement noté.
fn seulement_noter(quoi: String) -> bool {
    let faux = A_BLANC.load(Relaxed) && PORT.load(Relaxed) == VRAI_PORT;
    if faux {
        NOTES.lock().unwrap_or_else(|e| e.into_inner()).push(quoi);
    }
    faux
}

/// Rend une remarque éventuelle, ou ce qui a empêché le changement.
pub fn regler_frequence(s: &Modele, hz: i64) -> Reponse<String> {
    if seulement_noter(format!("souris à {hz} Hz")) {
        return Ok(String::new());
    }
    if s.directe {
        let obtenue = regler_directement("hz", hz)?;
        return if obtenue == hz { Ok(String::new()) } else { Err(tf("La souris est restée à %1 Hz.", &[&obtenue])) };
    }
    let mut g = Prise::ouvrir()?;
    let champ = if s.sans_fil { "wirelessRate" } else { "value" };
    let chemin = format!("/report_rate/{}/report_rate", s.id);
    let mut carte = g.prereglage(&s.prefixe)?;
    let modifiable = vrai(&carte["mouseSettings"]["reportRate"]) && !vrai(&carte["readOnly"]);
    if modifiable && entier(&carte["mouseSettings"]["reportRate"][champ]) != hz {
        carte["mouseSettings"]["reportRate"][champ] = json!(hz);
        g.ecrire("/card", &carte)?;
    }
    if !g.attendre(&chemin, champ, hz, 8)? {
        // G HUB n'a pas suivi le préréglage : on demande directement à la souris.
        let mut actuel = g.lire(&chemin)?;
        actuel["deviceId"] = json!(s.id);
        actuel[champ] = json!(hz);
        g.ecrire(&chemin, &actuel)?;
        g.attendre(&chemin, champ, hz, 8)?;
    }
    let obtenue = entier(&g.lire(&chemin)?[champ]);
    if obtenue != hz {
        return Err(tf("La souris est restée à %1 Hz.", &[&obtenue]));
    }
    Ok(if modifiable { String::new() } else { t("ton préréglage G HUB n'est pas modifiable, la fréquence reviendra à la reconnexion de la souris") })
}

/// Change les DPI du niveau en cours. Rien ne reste à moitié : sans réponse de la souris, G HUB retrouve l'ancienne valeur.
pub fn regler_dpi(s: &Modele, dpi: i64) -> Reponse<()> {
    if seulement_noter(format!("souris à {dpi} DPI")) {
        return Ok(());
    }
    if s.directe {
        let obtenus = regler_directement("dpi", dpi)?;
        return if obtenus == dpi { Ok(()) } else { Err(tf("La souris est restée à %1 DPI.", &[&obtenus])) };
    }
    let mut g = Prise::ouvrir()?;
    let chemin = format!("/mouse/{}/dpi", s.id);
    let avant = g.lire(&chemin)?;
    if entier(&avant["dpi"]) == dpi {
        return Ok(());
    }
    let intact = g.prereglage(&s.prefixe)?;
    if !vrai(&intact["mouseSettings"]) || vrai(&intact["readOnly"]) {
        return Err(t("Ton préréglage G HUB n'est pas modifiable : change les DPI dans G HUB."));
    }
    let mut carte = intact.clone();
    if !niveau_dpi(&mut carte["mouseSettings"], entier(&avant["dpi"]), entier(&avant["dpiIndex"]), dpi) {
        return Err(t("G HUB n'a pas donné les DPI de cette souris : change-les dans G HUB."));
    }
    g.ecrire("/card", &carte)?;
    if g.attendre(&chemin, "dpi", dpi, 15)? {
        return Ok(());
    }
    let obtenus = entier(&g.lire(&chemin)?["dpi"]);
    if obtenus == dpi {
        return Ok(());
    }
    g.ecrire("/card", &intact)?;
    Err(tf("La souris est restée à %1 DPI.", &[&obtenus]))
}
/// Change le niveau de DPI en cours dans un préréglage. Un niveau déjà dans la liste est seulement choisi : les autres restent. Rend faux si rien n'a été trouvé.
fn niveau_dpi(reglages: &mut Value, avant: i64, niveau: i64, dpi: i64) -> bool {
    let defaut = mot(&reglages["advancedDpiTable"]["defaultIndex"]);
    // `get_mut` : écrire `reglages["…"]` ajouterait la case manquante, et G HUB refuserait la demande.
    if let Some(cases) = reglages.get_mut("advancedDpiTable").and_then(|t| t.get_mut("entries")).and_then(Value::as_object_mut).filter(|c| !c.is_empty()) {
        let utile = |c: &Value| !vrai(&c["disabled"]);
        let niveau = niveau.to_string();
        let cle = if cases.get(&niveau).is_some_and(|c| utile(c) && entier(&c["dpi"]) == avant) { niveau } else { defaut };
        let Some(case) = cases.get_mut(&cle).filter(|c| utile(c)) else { return false };
        for champ in ["dpi", "dpiX", "dpiY"] {
            if !case[champ].is_null() {
                case[champ] = json!(dpi);
            }
        }
        return true;
    }
    // Souris plus anciennes : une simple liste.
    let Some(table) = reglages.get_mut("dpiTable") else { return false };
    let mut niveaux: Vec<i64> = liste(&table["levels"]).into_iter().map(entier).collect();
    if !niveaux.contains(&avant) {
        return false;
    }
    if !niveaux.contains(&dpi) {
        niveaux.iter_mut().filter(|n| **n == avant).for_each(|n| *n = dpi);
        niveaux.sort();
        niveaux.dedup();
        table["levels"] = json!(niveaux);
    }
    for champ in ["defaultDpi", "shiftDpi", "activeDpi"] {
        if !table[champ].is_null() && entier(&table[champ]) == avant {
            table[champ] = json!(dpi);
        }
    }
    true
}

// ------------------------------------------------- Dialogue avec G HUB ------

struct Prise {
    s: TcpStream,
    n: u32,
}
impl Prise {
    fn ouvrir() -> Reponse<Prise> {
        Self::frapper().map_err(|_| muet())
    }
    fn frapper() -> std::io::Result<Prise> {
        let port = PORT.load(Relaxed);
        let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(2))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.set_write_timeout(Some(Duration::from_secs(2)))?;
        s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: b3B0aW1vbm9yLXJ1c3QtMQ==\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: json\r\nOrigin: file://\r\n\r\n").as_bytes())?;
        let mut tete = vec![];
        let mut o = [0u8];
        while !tete.ends_with(b"\r\n\r\n") && tete.len() < 4096 {
            s.read_exact(&mut o)?;
            tete.push(o[0]);
        }
        if !tete.starts_with(b"HTTP/1.1 101") {
            return Err(std::io::Error::other("refus"));
        }
        Ok(Prise { s, n: 0 })
    }
    fn lire(&mut self, chemin: &str) -> Reponse<Value> {
        self.demander("GET", chemin, &Value::Null)
    }
    fn ecrire(&mut self, chemin: &str, contenu: &Value) -> Reponse<Value> {
        self.demander("SET", chemin, contenu)
    }
    fn carte(&mut self, id: &Value) -> Reponse<Value> {
        self.demander("GET", "/card", &json!({ "@type": "type.googleapis.com/logi.protocol.cards.Card.Id", "id": id }))
    }
    /// Le préréglage de sensibilité du profil G HUB actif, celui que montre G HUB. `Null` : aucun.
    fn prereglage(&mut self, prefixe: &str) -> Reponse<Value> {
        let actif = self.lire("/profile/active")?["id"].clone();
        let profils = self.lire("/profiles")?;
        let place = json!(format!("{prefixe}_mouse_sensitivity"));
        let carte = liste(&profils["profiles"]).into_iter().find(|p| p["id"] == actif).and_then(|p| liste(&p["assignments"]).into_iter().find(|a| a["slotId"] == place).map(|a| a["cardId"].clone()));
        let Some(carte) = carte.filter(vrai) else { return Ok(Value::Null) };
        let id = self.carte(&carte)?["mouseSensitivity"]["presetId"].clone();
        if vrai(&id) { self.carte(&id) } else { Ok(Value::Null) }
    }
    /// La souris met un instant à suivre. Rend vrai dès que `champ` vaut `voulu`.
    fn attendre(&mut self, chemin: &str, champ: &str, voulu: i64, fois: usize) -> Reponse<bool> {
        for _ in 0..fois {
            if entier(&self.lire(chemin)?[champ]) == voulu {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        Ok(false)
    }
    /// G HUB envoie aussi des notifications : on attend la réponse à notre message.
    fn demander(&mut self, verbe: &str, chemin: &str, contenu: &Value) -> Reponse<Value> {
        self.n += 1;
        let id = format!("optimonor-{}", self.n);
        let mut m = json!({ "msgId": id, "verb": verbe, "path": chemin });
        if !contenu.is_null() {
            m["payload"] = contenu.clone();
        }
        self.s.write_all(&trame(1, m.to_string().as_bytes())).map_err(|_| muet())?;
        let fin = Instant::now() + Duration::from_secs(3);
        while Instant::now() < fin {
            let m = self.message().map_err(|_| muet())?;
            let Ok(v) = serde_json::from_slice::<Value>(&m) else { continue };
            if v["msgId"] == *id {
                let code = mot(&v["result"]["code"]);
                return if code == "SUCCESS" { Ok(v["payload"].clone()) } else { Err(tf("G HUB a refusé la demande (%1).", &[&code])) };
            }
        }
        Err(muet())
    }
    fn message(&mut self) -> std::io::Result<Vec<u8>> {
        let casse = |quoi: &str| std::io::Error::other(quoi.to_string());
        let mut tout = vec![];
        loop {
            let mut t = [0u8; 2];
            self.s.read_exact(&mut t)?;
            let n = match t[1] & 0x7f {
                126 => {
                    let mut l = [0u8; 2];
                    self.s.read_exact(&mut l)?;
                    u16::from_be_bytes(l) as u64
                }
                127 => {
                    let mut l = [0u8; 8];
                    self.s.read_exact(&mut l)?;
                    u64::from_be_bytes(l)
                }
                n => n as u64,
            };
            if n > 16 << 20 {
                return Err(casse("trop long"));
            }
            let mut c = vec![0u8; n as usize];
            self.s.read_exact(&mut c)?;
            match t[0] & 0x0f {
                8 => return Err(casse("fermé")),
                9 => self.s.write_all(&trame(10, &c))?,
                10 => {}
                _ => {
                    tout.extend(c);
                    if t[0] & 0x80 != 0 {
                        return Ok(tout);
                    }
                }
            }
        }
    }
}
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = self.s.write_all(&trame(8, &[]));
    }
}
/// Un message comme le veut le protocole : ce qui part d'un client est toujours brouillé.
fn trame(genre: u8, c: &[u8]) -> Vec<u8> {
    const CLE: [u8; 4] = [0x4f, 0x70, 0x74, 0x69];
    let mut v = vec![0x80 | genre];
    match c.len() {
        n @ 0..=125 => v.push(0x80 | n as u8),
        n @ 126..=65535 => {
            v.push(0x80 | 126);
            v.extend((n as u16).to_be_bytes());
        }
        n => {
            v.push(0x80 | 127);
            v.extend((n as u64).to_be_bytes());
        }
    }
    v.extend(CLE);
    v.extend(c.iter().enumerate().map(|(i, o)| o ^ CLE[i % 4]));
    v
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn trames() {
        let t = trame(1, b"abc");
        assert_eq!(t[..2], [0x81, 0x83]);
        assert_eq!(t[6] ^ t[2], b'a');
        assert_eq!(trame(1, &[0; 300])[1..4], [0xfe, 1, 44]);
    }
    #[test]
    fn souris_directe() {
        let Some(Souris::Prete(m)) = comprendre("prete\tPRO X2\t1\t0\t1000\t125,1000,8000\t1200\t100-200-1,202-500-2") else { panic!() };
        assert_eq!((m.nom.as_str(), m.sans_fil, m.directe, m.integree, m.frequence, m.dpi), ("PRO X2", true, true, false, 1000, 1200));
        assert_eq!((m.frequences, m.zones), (vec![125, 1000, 8000], vec![ZoneDpi { min: 100, max: 200, pas: 1 }, ZoneDpi { min: 202, max: 500, pas: 2 }]));
        assert!(matches!(comprendre("prete\tG\t0\t1\t500\t500\t0\t"), Some(Souris::Prete(m)) if m.dpi == 0 && m.zones.is_empty()));
        assert_eq!([comprendre("absente"), comprendre("aucune"), comprendre(""), comprendre("prete\tx")], [Some(Souris::Absente), Some(Souris::Aucune), None, None]);
    }
    #[test]
    fn dpi_acceptes() {
        let z = |min, max, pas| ZoneDpi { min, max, pas };
        let s = Modele { zones: vec![z(100, 1000, 50), z(1100, 25600, 100)], ..Default::default() };
        assert_eq!([90, 125, 175, 1620, 1049, 1051, 99999].map(|d| s.dpi_proche(d)), [100, 100, 200, 1600, 1000, 1100, 25600]);
        assert_eq!(s.choix_dpi(&[1200, 0, 450]), [400, 450, 800, 1200, 1600, 2400, 3200]);
        assert_eq!(Modele::default().dpi_proche(777), 777, "une souris qui ne dit pas ce qu'elle accepte");
        let vieille = Modele { zones: vec![z(400, 400, 1), z(1600, 1600, 1)], ..Default::default() };
        assert_eq!(vieille.choix_dpi(&[]), [400, 1600]);
    }
    #[test]
    fn niveaux_de_ghub() {
        let c = |d: i64, off: bool| json!({ "disabled": off, "dpi": d, "dpiX": d, "dpiY": d });
        let mut r = json!({ "advancedDpiTable": { "defaultIndex": 2, "entries": { "1": c(800, false), "2": c(1200, false), "3": { "disabled": true, "dpi": 1200 } } } });
        assert!(niveau_dpi(&mut r, 1200, 2, 1600));
        assert_eq!(r["advancedDpiTable"]["entries"], json!({ "1": c(800, false), "2": c(1600, false), "3": { "disabled": true, "dpi": 1200 } }));
        assert!(niveau_dpi(&mut r, 1200, 3, 900), "un niveau éteint : celui par défaut change");
        assert_eq!(r["advancedDpiTable"]["entries"]["2"]["dpiY"], 900);
        let mut v = json!({ "dpiTable": { "levels": [400, 800, 1600], "defaultDpi": 800, "shiftDpi": 1600, "activeDpi": 800 } });
        assert!(niveau_dpi(&mut v, 800, 0, 1600));
        assert_eq!(v, json!({ "dpiTable": { "levels": [400, 800, 1600], "defaultDpi": 1600, "shiftDpi": 1600, "activeDpi": 1600 } }), "aucune case ajoutée");
        assert!(!niveau_dpi(&mut v, 750, 0, 1600));
        assert!(!niveau_dpi(&mut json!({}), 800, 0, 1600));
    }
    /// Contre un faux G HUB, dans les mêmes situations que la 1.11.3 : ce qui est dit s'écrit de la même façon pour être comparé.
    #[test]
    #[ignore = "demande un faux G HUB"]
    fn comme_la_1113() {
        crate::langue::forcer(None);
        PORT.store(std::env::var("OPTI_FAUX").unwrap().parse().unwrap(), Relaxed);
        let mut o = vec![];
        match lire() {
            Souris::Prete(s) => {
                let oui = |b: bool| if b { "True" } else { "False" };
                let joindre = |v: Vec<String>| v.join(" ");
                o.push(format!("lu : {} | {} | {} | {} | {} | {} | {} | {}", s.nom, oui(s.sans_fil), oui(s.branchee), oui(s.integree), s.frequence, joindre(s.frequences.iter().map(|f| f.to_string()).collect()), s.dpi, joindre(s.zones.iter().map(|z| format!("{}-{}/{}", z.min, z.max, z.pas)).collect())));
                for f in [4000, 1000] {
                    o.push(regler_frequence(&s, f).map_or_else(|e| format!("{f} Hz : erreur {e}"), |r| format!("{f} Hz : {r}")));
                }
                for d in [1600, 1200, 400] {
                    o.push(regler_dpi(&s, d).map_or_else(|e| format!("{d} DPI : erreur {e}"), |_| format!("{d} DPI :")));
                }
                let l = lire();
                o.push(l.modele().map_or_else(|| "apres :".into(), |s| format!("apres : {} {}", s.frequence, s.dpi)));
            }
            Souris::Muette(e) => o.push(format!("lecture : {e}")),
            _ => o.push("aucune".into()),
        }
        std::fs::write(std::env::var("OPTI_SORTIE").unwrap(), o.join("\n")).unwrap();
    }
}
