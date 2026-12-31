//! Lire et changer les réglages de Windows décrits dans `Reglages.psd1`. Même logique et mêmes fichiers que Moteur.ps1, Lecteur.cs et Effets.ps1 de la 1.11.3.
//! Avant le premier changement, l'état d'origine est noté dans `suivi.json` : tout peut revenir comme avant.
use crate::choix::{Feuille, Ligne};
use crate::donnees::*;
use crate::etat::Page;
use crate::langue::{lire as traduire, t, tf};
use crate::onglets::{Bloc, Droite, Ton};
use crate::pc::{self, Demarrage, Reg, Rendu};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SERVICES: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Services";

/// L'état d'un réglage sur ce PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lu {
    Active,
    Desactive,
    Partiel,
    Inconnu,
    /// Rien de tout ça sur ce PC.
    Absent,
    /// Géré par une organisation, ou protégé par Windows.
    Verrouille,
}
impl Lu {
    pub fn cle(self) -> &'static str {
        match self {
            Lu::Active => "Active",
            Lu::Desactive => "Desactive",
            Lu::Partiel => "Partiel",
            Lu::Inconnu => "Inconnu",
            Lu::Absent => "Absent",
            Lu::Verrouille => "Verrouille",
        }
    }
    /// Dans une phrase : « activé ».
    pub fn dire(self) -> String {
        dire_etat(self.cle())
    }
    pub fn net(self) -> bool {
        matches!(self, Lu::Active | Lu::Desactive)
    }
}
pub fn dire_etat(cle: &str) -> String {
    t(match cle {
        "Active" => "activé",
        "Desactive" => "désactivé",
        "Partiel" => "activé en partie",
        "Absent" => "absent",
        _ => "inconnu",
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voulu {
    Active,
    Desactive,
    /// L'état d'avant le premier changement.
    Origine,
}
impl Voulu {
    pub fn cle(self) -> &'static str {
        match self {
            Voulu::Active => "Active",
            Voulu::Desactive => "Desactive",
            Voulu::Origine => "Origine",
        }
    }
    pub fn de(s: &str) -> Option<Voulu> {
        [Voulu::Active, Voulu::Desactive, Voulu::Origine].into_iter().find(|v| v.cle() == s)
    }
}

// ------------------------------------------------------------- Catalogue ------

#[derive(Clone, Debug)]
pub struct Reglage {
    pub id: String,
    /// En français : à montrer avec `nom_affiche`.
    pub nom: String,
    pub page: Page,
    /// Demande l'autorisation de Windows.
    pub admin: bool,
    /// La fiche entière, comme dans le catalogue.
    pub v: Value,
}
impl Reglage {
    pub fn nouveau(v: Value, page: Page) -> Reglage {
        let sous_hkcu = |c: &Value| {
            let c = mot(&c["Chemin"]).to_lowercase();
            c.starts_with("hkcu:") && !c.starts_with("hkcu:\\software\\policies\\")
        };
        let admin = ["Services", "Taches", "Demarrage", "Fonctions", "Defender"].iter().any(|k| vrai(&v[k])) || liste(&v["Registre"]).into_iter().any(|c| !sous_hkcu(c));
        Reglage { id: mot(&v["Id"]), nom: mot(&v["Nom"]), page, admin, v }
    }
    pub fn nom_affiche(&self) -> String {
        t(&self.nom)
    }
    pub fn texte(&self, k: &str) -> String {
        let s = mot(&self.v[k]);
        if s.is_empty() { s } else { t(&s) }
    }
    fn oui(&self, k: &str) -> bool {
        vrai(&self.v[k])
    }
    /// Un profil change ce réglage en passant d'un mode à l'autre. Pas ceux qui demandent un redémarrage, ni ceux qu'on choisit une fois pour toutes.
    pub fn profil(&self) -> bool {
        !self.oui("Redemarrage") && !self.oui("HorsProfil")
    }
    /// Ce qu'un code reçu d'un ami peut changer : jamais ce qui protège le PC ou l'ouvre à d'autres.
    pub fn partage(&self) -> bool {
        self.profil() && !self.oui("HorsPartage")
    }
    pub fn defender(&self) -> bool {
        self.oui("Defender")
    }
    /// L'avertissement avant de l'activer ou de le couper.
    pub fn alerte(&self, voulu: &str) -> String {
        self.texte(match voulu {
            "Active" => "AlerteActiver",
            "Desactive" => "AlerteDesactiver",
            _ => return String::new(),
        })
    }
    fn lignes(&self, k: &str) -> Vec<&Value> {
        liste(&self.v[k])
    }
}
#[derive(Clone, Debug)]
pub struct Groupe {
    pub nom: String,
    pub page: Page,
    /// Des lignes sans interrupteur, placées en premier.
    pub lignes: Vec<String>,
    pub reglages: Vec<Reglage>,
}
#[derive(Clone, Debug, Default)]
pub struct Catalogue(pub Vec<Groupe>);
impl Catalogue {
    pub fn lire(d: &Dossier) -> Catalogue {
        let v = lire_psd1(&d.0.join("Application\\Reglages.psd1"));
        Catalogue(liste(&v["Groupes"]).into_iter().map(|g| {
            let page = Page::de(&mot(&g["Onglet"])).unwrap_or(Page::Reglages);
            Groupe { nom: mot(&g["Nom"]), page, lignes: liste(&g["Lignes"]).into_iter().map(mot).collect(), reglages: liste(&g["Reglages"]).into_iter().map(|r| Reglage::nouveau(r.clone(), page)).collect() }
        }).collect())
    }
    pub fn tous(&self) -> impl Iterator<Item = &Reglage> {
        self.0.iter().flat_map(|g| &g.reglages)
    }
    pub fn trouver(&self, id: &str) -> Option<&Reglage> {
        self.tous().find(|r| r.id == id)
    }
}

/// Ce qu'Opti Monor sait des réglages, partagé entre tous les onglets : `e.lu::<Reglages>()`.
#[derive(Clone, Debug, Default)]
pub struct Reglages {
    pub catalogue: Arc<Catalogue>,
    pub etats: HashMap<String, Lu>,
    /// Changés, mais pas avant le prochain redémarrage.
    pub redemarrer: HashSet<String>,
    /// Ceux dont l'état d'origine est noté.
    pub origine: Vec<String>,
}
impl Reglages {
    pub fn lu(&self, id: &str) -> Lu {
        self.etats.get(id).copied().unwrap_or(Lu::Inconnu)
    }
    pub fn noms(&self, ids: impl IntoIterator<Item = String>) -> String {
        ids.into_iter().filter_map(|i| self.catalogue.trouver(&i).map(|r| r.nom_affiche())).collect::<Vec<_>>().join(", ")
    }
}
/// Lit l'état de tous les réglages. Quelques centièmes de seconde : à faire à part.
pub fn lire(d: &Dossier, catalogue: Option<Arc<Catalogue>>) -> Reglages {
    let catalogue = catalogue.filter(|c| !c.0.is_empty()).unwrap_or_else(|| Arc::new(Catalogue::lire(d)));
    let suivi = suivi(d);
    let mut r = Reglages { origine: catalogue.tous().filter(|r| !suivi["Origine"][&r.id].is_null()).map(|r| r.id.clone()).collect(), ..Default::default() };
    for x in catalogue.tous() {
        let a = &suivi["Redemarrage"][&x.id];
        let attend = secondes(&mot(&a["Demarrage"])).is_some_and(|s| (s - demarrage()).abs() < 300);
        let voulu = match a["Voulu"].as_str() {
            Some("Active") => Some(Lu::Active),
            Some("Desactive") => Some(Lu::Desactive),
            _ => None,
        };
        if attend {
            r.redemarrer.insert(x.id.clone());
        }
        r.etats.insert(x.id.clone(), voulu.filter(|_| attend).unwrap_or_else(|| etat(x, &suivi["Demarrage"])));
    }
    r.catalogue = catalogue;
    r
}

// ----------------------------------------------------------------- Suivi ------

pub fn suivi(d: &Dossier) -> Value {
    let mut v = d.lire("suivi.json");
    if !v.is_object() {
        v = json!({});
    }
    for k in ["Origine", "Redemarrage", "Demarrage"] {
        if !v[k].is_object() {
            v[k] = json!({});
        }
    }
    v
}
/// « 2026-12-27T09:12:03.0000000Z », comme le format « o » de PowerShell.
pub fn date_utc(s: i64) -> String {
    let (j, r) = (s.div_euclid(86400), s.rem_euclid(86400));
    let z = j + 719468;
    let (ere, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (jour, mois) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let an = yoe + ere * 400 + (mois <= 2) as i64;
    format!("{an:04}-{mois:02}-{jour:02}T{:02}:{:02}:{:02}.0000000Z", r / 3600, r / 60 % 60, r % 60)
}

// --------------------------------------------------- L'état d'un réglage ------

/// Les motifs du catalogue sont des listes de mots (« localhost|127\.0\.0\.1|^\s*$ ») : pas besoin de plus.
fn accepte(motif: &str, texte: &str) -> bool {
    let texte = texte.to_lowercase();
    motif.split('|').any(|m| if m == "^\\s*$" { texte.trim().is_empty() } else { texte.contains(&m.replace('\\', "").to_lowercase()) })
}
fn present(r: &Reglage) -> bool {
    let v = r.lignes("Presence");
    v.is_empty() || v.into_iter().any(|p| std::path::Path::new(&pc::etendre(&mot(p))).exists())
}
/// Un autre réglage de Windows peut couper celui-ci, quelle que soit sa propre valeur.
pub fn coupe_ailleurs(r: &Reglage) -> bool {
    let c = &r.v["CoupeSi"];
    c.is_object() && pc::lire(&mot(&c["Chemin"]), &mot(&c["Nom"])).is_some_and(|v| pc::egal(&v, &c["Valeur"]))
}
/// Windows tourne au-dessus d'un hyperviseur : la virtualisation est en marche.
pub fn hyperviseur() -> bool {
    core::arch::x86_64::__cpuid(1).ecx >> 31 & 1 == 1
}
/// `bcd` : la dernière lecture de bcdedit, réservée aux administrateurs.
pub fn etat(r: &Reglage, bcd: &Value) -> Lu {
    if r.defender() {
        return defender().etat();
    }
    let g = &r.v["Garde"];
    if g.is_object() && pc::lire(&mot(&g["Chemin"]), &mot(&g["Nom"])).is_some_and(|v| !accepte(&mot(&g["Accepte"]), &v.texte())) {
        return Lu::Verrouille;
    }
    if !present(r) {
        return Lu::Absent;
    }
    if coupe_ailleurs(r) {
        return Lu::Desactive;
    }
    if r.v["Detection"] == "Hyperviseur" {
        return if hyperviseur() { Lu::Active } else { Lu::Desactive };
    }
    // Ce que « désactiver » écrirait, puis ce qui doit seulement ne pas gêner.
    let (mut actifs, mut coupes, mut genes) = (0, 0, 0);
    for c in r.lignes("Registre") {
        let v = pc::lire(&mot(&c["Chemin"]), &mot(&c["Nom"]));
        if vrai(&c["NettoyageSeul"]) {
            genes += (c.get("Gene").is_some() && v.is_some_and(|v| pc::egal(&v, &c["Gene"]))) as i32;
        } else if v.map_or(vrai(&c["AbsentCoupe"]), |v| pc::egal(&v, &c["Desactive"])) {
            coupes += 1;
        } else {
            actifs += 1;
        }
    }
    for s in r.lignes("Services") {
        let Some(d) = pc::service_demarrage(&mot(&s["Nom"])) else { continue };
        match (d == Demarrage::Coupe, vrai(&s["GarderActif"])) {
            (true, true) => genes += 1,
            (false, true) => {}
            (true, false) => coupes += 1,
            (false, false) => actifs += 1,
        }
    }
    for x in r.lignes("Taches") {
        match pc::tache_active(&mot(x)) {
            Some(true) => actifs += 1,
            Some(false) => coupes += 1,
            None => {}
        }
    }
    for b in r.lignes("Demarrage") {
        if bcd.as_object().is_none_or(|o| o.is_empty()) {
            return Lu::Inconnu;
        }
        if mot(&bcd[mot(&b["Nom"])]).eq_ignore_ascii_case(&mot(&b["Desactive"])) { coupes += 1 } else { actifs += 1 }
    }
    match (actifs, coupes, genes) {
        (0, 0, _) => Lu::Absent,
        (0, ..) => Lu::Desactive,
        (_, 0, 0) => Lu::Active,
        _ => Lu::Partiel,
    }
}

// -------------------------------------------------------- Microsoft Defender ------
// La protection en temps réel ne se coupe par programme que si la « protection contre les falsifications » est déjà coupée dans Windows.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Defender {
    pub present: bool,
    pub actif: bool,
    /// La protection contre les falsifications.
    pub protege: bool,
    /// Defender est l'antivirus principal, pas en retrait derrière un autre.
    pub principal: bool,
}
impl Defender {
    fn etat(self) -> Lu {
        match self {
            Defender { present: false, .. } => Lu::Absent,
            Defender { protege: true, .. } | Defender { principal: false, .. } => Lu::Verrouille,
            Defender { actif, .. } => if actif { Lu::Active } else { Lu::Desactive },
        }
    }
}
/// Pendant un essai : ce qui aurait été demandé à Defender.
static FAUX_DEFENDER: Mutex<Option<bool>> = Mutex::new(None);
const ESPACE_DEFENDER: &str = "root\\Microsoft\\Windows\\Defender";
pub fn defender() -> Defender {
    let Some(s) = pc::wmi(ESPACE_DEFENDER, "SELECT RealTimeProtectionEnabled, IsTamperProtected, AMRunningMode FROM MSFT_MpComputerStatus").ok().and_then(|v| v.into_iter().next()) else { return Defender::default() };
    let faux = *FAUX_DEFENDER.lock().unwrap_or_else(|e| e.into_inner());
    let oui = |k: &str| s.get(k).is_some_and(vrai);
    Defender { present: true, actif: faux.unwrap_or(oui("RealTimeProtectionEnabled")), protege: oui("IsTamperProtected"), principal: s.get("AMRunningMode").is_some_and(|v| v == "Normal") }
}
fn regler_defender(actif: bool) -> Rendu<()> {
    if pc::a_blanc() {
        *FAUX_DEFENDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(actif);
    }
    pc::wmi_appeler(ESPACE_DEFENDER, "MSFT_MpPreference", "Set", &[("DisableRealtimeMonitoring", json!(!actif))])?;
    std::thread::sleep(Duration::from_millis(if pc::a_blanc() { 0 } else { 500 }));
    Ok(())
}

// --------------------------------------- Démarrage de Windows, fonctions ------

static FAUX_BCD: Mutex<Option<HashMap<String, Value>>> = Mutex::new(None);
fn lire_bcd() -> Rendu<Value> {
    let mut o = serde_json::Map::new();
    if !pc::a_blanc() {
        let s = pc::commande(&pc::systeme32("bcdedit.exe"), &["/enum", "{current}"], 20)?;
        if s.code != 0 {
            return Err(t("bcdedit est illisible (droits administrateur ?)"));
        }
        for l in s.texte.lines() {
            if let Some((k, v)) = l.split_once(char::is_whitespace).filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_')) {
                o.insert(k.into(), json!(v.trim()));
            }
        }
    }
    for (k, v) in FAUX_BCD.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten() {
        o.insert(k.clone(), v.clone());
    }
    Ok(Value::Object(o))
}
fn regler_bcd(nom: &str, v: &Value) -> Rendu<()> {
    if mot(&lire_bcd()?[nom]) == mot(v) {
        return Ok(());
    }
    let valeur = mot(v);
    let args = if v.is_null() { vec!["/deletevalue", "{current}", nom] } else { vec!["/set", "{current}", nom, &valeur] };
    if pc::a_blanc() {
        FAUX_BCD.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(nom.into(), v.clone());
    }
    let s = pc::faire_commande(&pc::systeme32("bcdedit.exe"), &args, 20)?;
    if s.code != 0 { Err(tf("bcdedit a refusé %1 : %2", &[&nom, &s.texte.split_whitespace().collect::<Vec<_>>().join(" ")])) } else { Ok(()) }
}
/// Vrai si elle est installée. Celles qui n'existent pas sur cette édition de Windows manquent. Plusieurs d'un coup : Windows met presque aussi longtemps pour une que pour toutes.
fn fonctions(noms: &[String]) -> HashMap<String, bool> {
    if noms.is_empty() {
        return HashMap::new();
    }
    let ou = noms.iter().map(|n| format!("Name='{n}'")).collect::<Vec<_>>().join(" OR ");
    let v = pc::wmi("root\\cimv2", &format!("SELECT Name, InstallState FROM Win32_OptionalFeature WHERE {ou}")).unwrap_or_default();
    v.into_iter().map(|f| (f.get("Name").map(mot).unwrap_or_default(), f.get("InstallState").and_then(|x| x.as_i64()) == Some(1))).collect()
}
static FONCTIONS: Mutex<Option<HashMap<String, Option<bool>>>> = Mutex::new(None);
/// La même chose, retenue : longues à lire, elles le sont une seule fois.
fn fonctions_lues(noms: &[String]) -> HashMap<String, Option<bool>> {
    let manque: Vec<String> = {
        let f = FONCTIONS.lock().unwrap_or_else(|e| e.into_inner());
        noms.iter().filter(|n| f.as_ref().is_none_or(|f| !f.contains_key(*n))).cloned().collect()
    };
    let lues = fonctions(&manque);
    let mut f = FONCTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let f = f.get_or_insert_default();
    for n in manque {
        let v = lues.get(&n).copied();
        f.insert(n, v);
    }
    f.clone()
}
/// À appeler dès qu'un interrupteur est activé : la fenêtre d'avant « Appliquer » s'ouvrira tout de suite.
pub fn preparer_fonctions(r: &Reglage) {
    fonctions_lues(&r.lignes("Fonctions").into_iter().map(mot).collect::<Vec<_>>());
}
fn regler_fonction(nom: &str, oui: bool) -> Rendu<()> {
    let nom = format!("/featurename:{nom}");
    let args = if oui { vec!["/online", "/enable-feature", &nom, "/all", "/norestart", "/quiet"] } else { vec!["/online", "/disable-feature", &nom, "/norestart", "/quiet"] };
    let s = pc::faire_commande(&pc::systeme32("dism.exe"), &args, 900)?;
    // 3010 : fait, à finir au redémarrage.
    if matches!(s.code, 0 | 3010) { Ok(()) } else { Err(format!("DISM : {}", s.code)) }
}

// ---------------------------------------------------------- Changements ------

fn trouver<'a>(photo: &'a Value, partie: &str, nom: &str, chemin: Option<&str>) -> Option<&'a Value> {
    liste(&photo[partie]).into_iter().find(|e| if partie == "Taches" { mot(&e["Chemin"]) == nom } else { mot(&e["Nom"]) == nom && chemin.is_none_or(|c| mot(&e["Chemin"]) == c) })
}
/// Photo de tout ce que le réglage peut toucher, prise avant le premier changement.
fn photo(r: &Reglage) -> Rendu<Value> {
    let registre: Vec<Value> = r.lignes("Registre").into_iter().map(|c| {
        let v = pc::lire(&mot(&c["Chemin"]), &mot(&c["Nom"]));
        json!({ "Chemin": c["Chemin"], "Nom": c["Nom"], "Existe": v.is_some(), "Valeur": v.as_ref().map(Reg::json), "Type": v.as_ref().map(Reg::genre) })
    }).collect();
    let services: Vec<Value> = r.lignes("Services").into_iter().filter_map(|s| {
        let nom = mot(&s["Nom"]);
        let c = format!("{SERVICES}\\{nom}");
        Some(json!({ "Nom": nom, "Start": pc::lire_nombre(&c, "Start")?, "Differe": pc::lire_nombre(&c, "DelayedAutostart").unwrap_or(0), "Actif": pc::service_en_marche(&nom) == Some(true) }))
    }).collect();
    let taches: Vec<Value> = r.lignes("Taches").into_iter().filter_map(|x| pc::tache_active(&mot(x)).map(|a| json!({ "Chemin": x, "Active": a }))).collect();
    let demarrage: Vec<Value> = if vrai(&r.v["Demarrage"]) {
        let bcd = lire_bcd()?;
        r.lignes("Demarrage").into_iter().map(|b| json!({ "Nom": b["Nom"], "Valeur": bcd[mot(&b["Nom"])] })).collect()
    } else {
        vec![]
    };
    let noms: Vec<String> = r.lignes("Fonctions").into_iter().map(mot).collect();
    let lues = fonctions(&noms);
    let fonctions: Vec<Value> = noms.iter().filter_map(|n| lues.get(n).map(|a| json!({ "Nom": n, "Active": a }))).collect();
    let mut v = json!({ "Date": date_ici(), "Registre": registre, "Services": services, "Taches": taches, "Demarrage": demarrage, "Fonctions": fonctions });
    if r.defender() {
        v["Defender"] = json!({ "RealTime": defender().actif });
    }
    Ok(v)
}
/// Une mise à jour de Windows, ou d'Opti Monor, a pu ajouter une tâche ou un service depuis la photo : sans lui, le retour à l'origine l'oublierait.
fn completer(vieille: &mut Value, r: &Reglage) -> Rendu<bool> {
    let neuve = photo(r)?;
    let cle = |e: &Value| format!("{} {}", mot(&e["Chemin"]), mot(&e["Nom"]));
    let mut ajoute = false;
    for partie in ["Registre", "Services", "Taches", "Demarrage", "Fonctions"] {
        let mut deja: Vec<Value> = liste(&vieille[partie]).into_iter().cloned().collect();
        let neufs: Vec<Value> = liste(&neuve[partie]).into_iter().filter(|e| !deja.iter().any(|d| cle(d) == cle(e))).cloned().collect();
        if !neufs.is_empty() {
            deja.extend(neufs);
            vieille[partie] = json!(deja);
            ajoute = true;
        }
    }
    Ok(ajoute)
}
/// Une valeur que Windows n'avait pas : dans la confidentialité, l'écrire serait donner un accord que la personne n'a jamais donné. On l'enlève.
fn sans_accord(r: &Reglage, c: &Value, origine: Option<&Value>) -> bool {
    r.page == Page::Confidentialite && origine.is_some_and(|o| !vrai(&o["Existe"])) && !vrai(&c["AbsentCoupe"]) && !vrai(&c["NettoyageSeul"])
}
fn poser(chemin: &str, nom: &str, v: &Value, genre: &str) -> Rendu<()> {
    if !v.is_null() {
        return pc::ecrire(chemin, nom, &Reg::de(genre, v));
    }
    if pc::lire(chemin, nom).is_some() { pc::enlever(chemin, nom) } else { Ok(()) }
}
/// `differe` : pour un démarrage automatique.
fn demarrage_service(nom: &str, start: i64, differe: bool) -> Rendu<()> {
    let voulu = match start {
        2 if differe => Demarrage::AutoDiffere,
        2 => Demarrage::Auto,
        4 => Demarrage::Coupe,
        _ => Demarrage::Manuel,
    };
    let c = format!("{SERVICES}\\{nom}");
    let bon = || pc::lire_nombre(&c, "Start") == Some(start);
    let _ = pc::service_regler(nom, voulu);
    // Les services par utilisateur (BluetoothUserService...) refusent parfois : registre.
    if !bon() {
        let _ = pc::ecrire(&c, "Start", &Reg::Mot(start as u32));
    }
    if bon() { Ok(()) } else { Err(tf("le service %1 n'a pas accepté le changement", &[&nom])) }
}
/// Le modèle et ses copies par session : BluetoothUserService, BluetoothUserService_87730.
fn est_copie(modele: &str, nom: &str) -> bool {
    nom.eq_ignore_ascii_case(modele) || nom.len() > modele.len() + 1 && nom.is_char_boundary(modele.len()) && nom[..modele.len()].eq_ignore_ascii_case(modele) && nom[modele.len()..].strip_prefix('_').is_some_and(|f| f.chars().all(|c| c.is_ascii_hexdigit()))
}
/// Rend vrai si le service est bien arrêté.
fn arreter(nom: &str) -> bool {
    pc::services().into_iter().filter(|s| est_copie(nom, &s.nom) && (s.en_marche || s.en_route)).all(|s| pc::service_arreter(&s.nom, Duration::from_secs(10)).unwrap_or(false))
}
fn demarrer(nom: &str, remarques: &mut Vec<String>) {
    if pc::service_en_marche(nom) == Some(false) && pc::service_demarrer(nom, Duration::from_secs(10)).is_err() {
        remarques.push(tf("%1 démarrera au prochain redémarrage", &[&nom]));
    }
}
/// Un service ou une tâche a refusé : le reste est fait quand même, puis c'est dit.
fn refus(r: Vec<String>, fait: bool) -> Rendu<()> {
    match (r.is_empty(), fait) {
        (true, _) => Ok(()),
        (_, true) => Err(tf("%1. Le reste est fait", &[&r.join(", ")])),
        _ => Err(r.join(", ")),
    }
}
fn tache(chemin: &str, oui: bool) -> Rendu<()> {
    let _ = pc::tache_regler(chemin, oui);
    if pc::tache_active(chemin) == Some(oui) { Ok(()) } else { Err(tf("la tâche %1 n'a pas accepté le changement", &[&chemin.rsplit('\\').next().unwrap_or(chemin)])) }
}

/// `origine` : la photo d'avant le premier changement. Réactiver remet ce que la personne avait choisi, par exemple un UAC plus strict que celui de Windows, pas une valeur moyenne.
/// Rend les remarques éventuelles.
fn regler(r: &Reglage, activer: bool, origine: &Value) -> Rendu<Vec<String>> {
    if r.defender() {
        let d = defender();
        if !d.present {
            return Err(t("Microsoft Defender est introuvable sur ce PC"));
        }
        if !d.principal {
            return Err(t("un autre antivirus protège le PC : coupe-le depuis son propre menu, pas ici"));
        }
        if d.protege {
            return Err(t("la protection contre les falsifications empêche de couper Defender ; coupe-la d'abord dans Sécurité Windows, puis réessaie"));
        }
        if d.actif != activer {
            regler_defender(activer)?;
            if defender().actif != activer {
                return Err(t("Windows a aussitôt rétabli la protection (la protection contre les falsifications est peut-être encore active)"));
            }
        }
        return Ok(vec![]);
    }
    let (mut refuses, mut remarques, mut fait) = (vec![], vec![], vrai(&r.v["Registre"]) || vrai(&r.v["Demarrage"]));
    for c in r.lignes("Registre") {
        let (chemin, nom) = (mot(&c["Chemin"]), mot(&c["Nom"]));
        if !activer {
            if !vrai(&c["NettoyageSeul"]) {
                poser(&chemin, &nom, &c["Desactive"], "")?;
            }
            continue;
        }
        // Absent : Windows applique déjà son défaut. Inutile d'écrire, sauf si ce défaut est « coupé ».
        if pc::lire(&chemin, &nom).is_none() {
            if vrai(&c["AbsentCoupe"]) {
                poser(&chemin, &nom, &c["Active"], "")?;
            }
            continue;
        }
        let o = trouver(origine, "Registre", &nom, Some(&chemin));
        if sans_accord(r, c, o) {
            poser(&chemin, &nom, &Value::Null, "")?;
        } else if let Some(o) = o.filter(|o| vrai(&o["Existe"]) && !vrai(&c["NettoyageSeul"]) && mot(&o["Valeur"]) != mot(&c["Desactive"])) {
            poser(&chemin, &nom, &o["Valeur"], &mot(&o["Type"]))?;
        } else {
            poser(&chemin, &nom, &c["Active"], "")?;
        }
    }
    if activer {
        let noms: Vec<String> = r.lignes("Fonctions").into_iter().map(mot).collect();
        let lues = fonctions(&noms);
        for f in noms.iter().filter(|f| lues.get(*f) == Some(&false)) {
            regler_fonction(f, true)?;
        }
    }
    for b in r.lignes("Demarrage") {
        regler_bcd(&mot(&b["Nom"]), &b[if activer { "Active" } else { "Desactive" }])?;
    }
    for x in r.lignes("Taches").into_iter().map(mot) {
        if pc::tache_active(&x).is_some_and(|a| a != activer) {
            match tache(&x, activer) {
                Ok(()) => fait = true,
                Err(e) => refuses.push(e),
            }
        }
    }
    let services: Vec<&Value> = r.lignes("Services").into_iter().filter(|s| pc::service_demarrage(&mot(&s["Nom"])).is_some()).collect();
    if activer {
        for s in services.iter().filter(|s| pc::service_demarrage(&mot(&s["Nom"])) == Some(Demarrage::Coupe)) {
            let nom = mot(&s["Nom"]);
            let (start, differe) = match trouver(origine, "Services", &nom, None).map(|o| (o["Start"].as_i64().unwrap_or(0), vrai(&o["Differe"]))) {
                Some((n @ (2 | 3), d)) => (n, d),
                _ => (if s["Active"] == "Manuel" { 3 } else { 2 }, s["Active"] == "AutoDiffere"),
            };
            match demarrage_service(&nom, start, differe) {
                Ok(()) => fait = true,
                Err(e) => refuses.push(e),
            }
        }
        for s in services.iter().filter(|s| vrai(&s["Demarrer"]) || s["Active"] == "Auto") {
            demarrer(&mot(&s["Nom"]), &mut remarques);
        }
    } else {
        for s in services.iter().filter(|s| !vrai(&s["GarderActif"])) {
            let nom = mot(&s["Nom"]);
            match demarrage_service(&nom, 4, false) {
                Ok(()) => fait = true,
                Err(e) => {
                    refuses.push(e);
                    continue;
                }
            }
            if !arreter(&nom) {
                remarques.push(tf("%1 s'arrêtera au prochain redémarrage", &[&nom]));
            }
        }
    }
    refus(refuses, fait).map(|_| remarques)
}
/// Remet tout comme sur la photo.
fn retablir(photo: &Value) -> Rendu<Vec<String>> {
    if photo["Defender"].get("RealTime").is_some() {
        let (d, voulu) = (defender(), vrai(&photo["Defender"]["RealTime"]));
        if d.present && d.principal && !d.protege && d.actif != voulu {
            regler_defender(voulu).map_err(|e| tf("Microsoft Defender n'a pas accepté le retour en arrière : %1", &[&e]))?;
        }
        return Ok(vec![]);
    }
    let (mut refuses, mut remarques, mut fait) = (vec![], vec![], vrai(&photo["Registre"]) || vrai(&photo["Demarrage"]));
    for c in liste(&photo["Registre"]) {
        poser(&mot(&c["Chemin"]), &mot(&c["Nom"]), if vrai(&c["Existe"]) { &c["Valeur"] } else { &Value::Null }, &mot(&c["Type"]))?;
    }
    for s in liste(&photo["Services"]) {
        let (nom, start) = (mot(&s["Nom"]), s["Start"].as_i64().unwrap_or(3));
        if pc::lire_nombre(&format!("{SERVICES}\\{nom}"), "Start").is_none_or(|x| x == start) {
            continue;
        }
        match demarrage_service(&nom, start, vrai(&s["Differe"])) {
            Ok(()) => fait = true,
            Err(e) => {
                refuses.push(e);
                continue;
            }
        }
        if start == 4 {
            if !arreter(&nom) {
                remarques.push(tf("%1 s'arrêtera au prochain redémarrage", &[&nom]));
            }
        } else if start == 2 || vrai(&s["Actif"]) {
            demarrer(&nom, &mut remarques); // il tournait : Windows ne relance pas toujours lui-même un service « Manuel »
        }
    }
    for x in liste(&photo["Taches"]) {
        let (chemin, voulu) = (mot(&x["Chemin"]), vrai(&x["Active"]));
        if pc::tache_active(&chemin).is_some_and(|a| a != voulu) {
            match tache(&chemin, voulu) {
                Ok(()) => fait = true,
                Err(e) => refuses.push(e),
            }
        }
    }
    for b in liste(&photo["Demarrage"]) {
        regler_bcd(&mot(&b["Nom"]), &b["Valeur"])?;
    }
    let voulues = liste(&photo["Fonctions"]);
    let lues = fonctions(&voulues.iter().map(|f| mot(&f["Nom"])).collect::<Vec<_>>());
    for f in voulues {
        let nom = mot(&f["Nom"]);
        if lues.get(&nom).is_some_and(|a| *a != vrai(&f["Active"])) {
            regler_fonction(&nom, vrai(&f["Active"]))?;
        }
    }
    refus(refuses, fait).map(|_| remarques)
}

/// Ce qu'a donné une demande.
#[derive(Clone, Debug, PartialEq)]
pub struct Resultat {
    pub id: String,
    pub nom: String,
    pub voulu: Voulu,
    pub ok: bool,
    pub message: String,
}
impl Resultat {
    fn json(&self) -> Value {
        json!({ "Id": self.id, "Nom": self.nom, "Voulu": self.voulu.cle(), "Ok": self.ok, "Message": self.message })
    }
    fn de(v: &Value) -> Option<Resultat> {
        Some(Resultat { id: mot(&v["Id"]), nom: mot(&v["Nom"]), voulu: Voulu::de(&mot(&v["Voulu"]))?, ok: vrai(&v["Ok"]), message: mot(&v["Message"]) })
    }
}
pub type Demande = (String, Voulu);

/// Fait ce qui est demandé, avec les droits du moment. L'état d'origine est écrit sur le disque AVANT de toucher à quoi que ce soit.
fn executer(d: &Dossier, cat: &Catalogue, demandes: &[Demande], suivre: &mut dyn FnMut(usize)) -> Vec<Resultat> {
    let mut s = suivi(d);
    let mut v = vec![];
    for (n, (id, voulu)) in demandes.iter().enumerate() {
        suivre(n);
        let r = cat.trouver(id);
        let mut un = || -> Rendu<Vec<String>> {
            let r = r.ok_or_else(|| t("réglage inconnu"))?;
            if !r.defender() && etat(r, &s["Demarrage"]) == Lu::Verrouille {
                return Err(t("géré par une organisation, laissé tel quel"));
            }
            if *voulu == Voulu::Active && coupe_ailleurs(r) {
                return Err(t(&mot(&r.v["CoupeSi"]["Raison"])));
            }
            let garder = |s: &Value| d.ecrire("suivi.json", s).map_err(|e| tf("l'état d'origine n'a pas pu être noté : %1", &[&e]));
            let mut remarques = if *voulu == Voulu::Origine {
                let p = s["Origine"][id].clone();
                if p.is_null() {
                    return Err(t("aucun état d'origine enregistré"));
                }
                let x = retablir(&p)?;
                s["Origine"].as_object_mut().map(|o| o.remove(id));
                x
            } else {
                if s["Origine"][id].is_null() {
                    s["Origine"][id] = photo(r)?;
                    garder(&s)?;
                } else if completer(&mut s["Origine"][id], r)? {
                    garder(&s)?;
                }
                regler(r, *voulu == Voulu::Active, &s["Origine"][id])?
            };
            if vrai(&r.v["Redemarrage"]) {
                s["Redemarrage"][id] = json!({ "Voulu": voulu.cle(), "Demarrage": date_utc(demarrage()) });
            }
            if vrai(&r.v["Souris"]) && souris_relue().is_err() {
                remarques.push(t("pris en compte à la prochaine ouverture de session"));
            }
            Ok(remarques)
        };
        let fait = un();
        if r.is_some_and(|r| vrai(&r.v["Demarrage"])) {
            if let Ok(b) = lire_bcd() {
                s["Demarrage"] = b;
            }
        }
        let _ = d.ecrire("suivi.json", &s);
        v.push(Resultat { id: id.clone(), nom: r.map(|r| r.nom.clone()).unwrap_or_default(), voulu: *voulu, ok: fait.is_ok(), message: fait.map_or_else(|e| e, |m| m.join(", ")) });
    }
    v
}
/// Applique tout de suite l'accélération de la souris écrite dans le registre.
fn souris_relue() -> Rendu<()> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let n = |k: &str| pc::lire_nombre("HKCU:\\Control Panel\\Mouse", k).unwrap_or(0) as i32;
    let mut v = [n("MouseThreshold1"), n("MouseThreshold2"), n("MouseSpeed")];
    effet("accélération de la souris prise en compte", || unsafe { SystemParametersInfoW(SPI_SETMOUSE, 0, Some(v.as_mut_ptr() as _), SPIF_SENDCHANGE) })
}
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("reglages", |v, d, suivre| {
    let demandes: Vec<Demande> = liste(&v["Demandes"]).into_iter().filter_map(|x| Some((mot(&x[0]), Voulu::de(&mot(&x[1]))?))).collect();
    let c = Catalogue::lire(d);
    Ok(json!(executer(d, &c, &demandes, &mut |n| suivre(json!(n))).iter().map(Resultat::json).collect::<Vec<_>>()))
}), ("bios", |_, _, _| {
    // Windows refuse parfois la première demande : la seconde passe.
    for n in 0..2 {
        let s = pc::faire_commande(&pc::systeme32("shutdown.exe"), &["/r", "/fw", "/t", "3"], 20)?;
        if s.code == 0 {
            return Ok(Value::Null);
        }
        if n == 1 {
            return Err(s.erreur.trim().to_string());
        }
    }
    Ok(Value::Null)
})];

/// Tout ce qu'un changement de réglages a donné.
pub struct Fait {
    pub resultats: Vec<Resultat>,
    /// L'état de chacun juste avant.
    pub avant: HashMap<String, Lu>,
    pub effets: Vec<Effet>,
    pub lus: Reglages,
}
/// Applique des réglages et relit tout. À lancer à part. `suivre` : la phrase à montrer pendant ce temps.
pub fn changer(d: &Dossier, avant: &Reglages, demandes: &[Demande], suivre: &mut dyn FnMut(String)) -> Fait {
    let c = &avant.catalogue;
    let prevus = effets(d, c, demandes);
    let est_admin = |x: &&Demande| c.trouver(&x.0).is_some_and(|r| r.admin);
    let (admin, directs): (Vec<Demande>, Vec<Demande>) = demandes.iter().cloned().partition(|x| est_admin(&x));
    let mut resultats = executer(d, c, &directs, &mut |_| {});
    if !admin.is_empty() {
        suivre(t("Windows te demande l'autorisation..."));
        let arg = json!({ "Demandes": admin.iter().map(|x| json!([x.0, x.1.cle()])).collect::<Vec<_>>() });
        let r = crate::admin::demander("reglages", arg, d, &mut |x| {
            if x.is_none() {
                suivre(t("Application des réglages. La virtualisation peut prendre quelques minutes."));
            }
        });
        let v: Vec<Resultat> = r.map(|v| liste(&v).into_iter().filter_map(Resultat::de).collect()).unwrap_or_default();
        if v.is_empty() {
            let m = t("autorisation administrateur refusée ou sans réponse");
            resultats.extend(admin.iter().map(|x| Resultat { id: x.0.clone(), nom: c.trouver(&x.0).map(|r| r.nom.clone()).unwrap_or_default(), voulu: x.1, ok: false, message: m.clone() }));
        } else {
            resultats.extend(v);
        }
    }
    FONCTIONS.lock().unwrap_or_else(|e| e.into_inner()).take();
    let effets = comparer(d, c, prevus, &resultats);
    Fait { resultats, avant: demandes.iter().map(|x| (x.0.clone(), avant.lu(&x.0))).collect(), effets, lus: lire(d, Some(c.clone())) }
}
impl Fait {
    pub fn reussis(&self) -> Vec<&str> {
        self.resultats.iter().filter(|r| r.ok).map(|r| r.id.as_str()).collect()
    }
    /// Une ligne par réglage demandé.
    pub fn lignes(&self) -> Vec<Ligne> {
        self.resultats.iter().map(|r| {
            let nom = if r.nom.is_empty() { r.id.clone() } else { t(&r.nom) };
            let message = if r.message.is_empty() { String::new() } else { majuscule(&point(&r.message)) };
            if !r.ok {
                return Ligne::souci(nom, message);
            }
            let attend = self.lus.redemarrer.contains(&r.id);
            let apres = if r.voulu == Voulu::Origine { self.lus.lu(&r.id).dire() } else { dire_etat(r.voulu.cle()) };
            Ligne { nom, avant: self.avant.get(&r.id).copied().unwrap_or(Lu::Inconnu).dire(), apres, souci: if message.is_empty() && attend { t("Au prochain redémarrage.") } else { message } }
        }).collect()
    }
}
fn point(s: &str) -> String {
    if s.ends_with(['.', '!', '?']) { s.into() } else { format!("{s}.") }
}
pub fn majuscule(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ------------------------------------- Ce qu'un réglage change vraiment ------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    Services,
    Taches,
    Registre,
}
/// Un morceau de Windows que ce réglage peut toucher.
#[derive(Clone, Debug, PartialEq)]
pub struct Effet {
    pub genre: Genre,
    pub id: String,
    pub reglage: String,
    pub nom: String,
    pub detail: String,
    pub avant: String,
    pub apres: String,
    pub souci: String,
    /// Une fonction de Windows, à installer.
    fonction: bool,
}
impl Effet {
    fn cle(&self) -> (Genre, &str, &str) {
        (self.genre, &self.detail, &self.nom)
    }
    pub fn change(&self) -> bool {
        self.avant != self.apres
    }
}
fn dire_service(marche: bool, start: i64) -> String {
    let d = t(match start {
        2 => "automatique",
        3 => "manuel",
        4 => "désactivé",
        _ => "géré par Windows",
    });
    format!("{}, {d}", t(if marche { "en marche" } else { "arrêté" }))
}
fn dire_valeur(v: Option<String>) -> String {
    match v {
        None => t("absent"),
        Some(s) if s.is_empty() => t("vide"),
        Some(s) if s.chars().count() > 32 => s.chars().take(30).collect::<String>() + "...",
        Some(s) => s,
    }
}
fn texte_reg(r: &Reg) -> String {
    if let Reg::Octets(o) = r { tf("%1 octets", &[&o.len()]) } else { r.json().as_str().map_or_else(|| mot(&r.json()), String::from) }
}
/// Ce que feront ces demandes, l'une après l'autre. À garder d'accord avec `regler` et `retablir`.
pub fn effets(d: &Dossier, cat: &Catalogue, demandes: &[Demande]) -> Vec<Effet> {
    let suivi = suivi(d);
    let services = pc::services();
    // Ce que les réglages d'avant, dans la même demande, auront déjà fait à un service.
    let mut prevus: HashMap<String, (i64, bool)> = HashMap::new();
    let mut tous: Vec<Effet> = vec![];
    for (id, voulu) in demandes {
        let Some(r) = cat.trouver(id) else { continue };
        for e in effets_de(r, *voulu, &services, &suivi, &mut prevus) {
            if let Some(x) = tous.iter_mut().find(|x| x.cle() == e.cle()) {
                x.apres = e.apres;
                x.reglage = format!("{}, {}", x.reglage, e.reglage);
            } else {
                tous.push(e);
            }
        }
    }
    tous
}
fn effets_de(r: &Reglage, voulu: Voulu, tous: &[pc::Service], suivi: &Value, prevus: &mut HashMap<String, (i64, bool)>) -> Vec<Effet> {
    let photo = &suivi["Origine"][&r.id];
    let (activer, origine) = (voulu == Voulu::Active, voulu == Voulu::Origine);
    let un = |genre, nom: String, detail: String, avant: String, apres: String| Effet { genre, id: r.id.clone(), reglage: r.nom_affiche(), nom, detail, avant, apres, souci: String::new(), fonction: false };
    let mut v = vec![];
    for s in r.lignes("Services") {
        let nom = mot(&s["Nom"]);
        let Some(ici) = pc::lire_nombre(&format!("{SERVICES}\\{nom}"), "Start") else { continue };
        let copies: Vec<&pc::Service> = tous.iter().filter(|x| est_copie(&nom, &x.nom)).collect();
        let marche = copies.iter().any(|x| x.en_marche || x.en_route);
        let affiche = copies.iter().map(|x| x.affichage.as_str()).find(|a| !a.is_empty()).unwrap_or_default();
        // La copie de la session porte un numéro au bout de son nom.
        let affiche = match affiche.rsplit_once('_') {
            Some((a, f)) if !f.is_empty() && f.chars().all(|c| c.is_ascii_hexdigit()) => a,
            _ => affiche,
        };
        let o = trouver(photo, "Services", &nom, None);
        let ancien = o.and_then(|o| o["Start"].as_i64());
        let (mut start, mut ensuite) = prevus.get(&nom).copied().unwrap_or((ici, marche));
        if origine {
            if let Some(n) = ancien.filter(|n| *n != start) {
                start = n;
                ensuite = if n == 4 { false } else { ensuite || n == 2 || o.is_some_and(|o| vrai(&o["Actif"])) };
            }
        } else if activer {
            if start == 4 {
                start = ancien.filter(|n| matches!(n, 2 | 3)).unwrap_or(if s["Active"] == "Manuel" { 3 } else { 2 });
            }
            ensuite |= vrai(&s["Demarrer"]) || s["Active"] == "Auto";
        } else if !vrai(&s["GarderActif"]) {
            (start, ensuite) = (4, false);
        }
        prevus.insert(nom.clone(), (start, ensuite));
        v.push(un(Genre::Services, if affiche.is_empty() { nom.clone() } else { affiche.into() }, nom, dire_service(marche, ici), dire_service(ensuite, start)));
    }
    let mots = |a: bool| t(if a { "activée" } else { "désactivée" });
    for x in r.lignes("Taches").into_iter().map(mot) {
        let Some(active) = pc::tache_active(&x) else { continue };
        let ensuite = if origine { trouver(photo, "Taches", &x, None).map_or(active, |o| vrai(&o["Active"])) } else { activer };
        let (dossier, nom) = x.rsplit_once('\\').unwrap_or(("", &x));
        v.push(un(Genre::Taches, nom.into(), dossier.trim_start_matches('\\').into(), mots(active), mots(ensuite)));
    }
    for c in r.lignes("Registre") {
        let (chemin, nom) = (mot(&c["Chemin"]), mot(&c["Nom"]));
        let lue = pc::lire(&chemin, &nom).map(|v| texte_reg(&v));
        // Pas encore de photo : elle sera prise juste avant de changer, donc c'est la valeur d'aujourd'hui.
        let maintenant = json!({ "Existe": lue.is_some(), "Valeur": lue });
        let o = if photo.is_null() { Some(&maintenant) } else { trouver(photo, "Registre", &nom, Some(&chemin)) };
        let nouvelle = |v: &Value| (!v.is_null()).then(|| mot(v));
        let ensuite = if origine {
            o.map_or(lue.clone(), |o| vrai(&o["Existe"]).then(|| mot(&o["Valeur"])))
        } else if activer {
            if lue.is_none() {
                if vrai(&c["AbsentCoupe"]) { nouvelle(&c["Active"]) } else { None }
            } else if sans_accord(r, c, o) {
                None
            } else if let Some(o) = o.filter(|o| vrai(&o["Existe"]) && !vrai(&c["NettoyageSeul"]) && mot(&o["Valeur"]) != mot(&c["Desactive"])) {
                Some(mot(&o["Valeur"]))
            } else {
                nouvelle(&c["Active"])
            }
        } else if vrai(&c["NettoyageSeul"]) {
            lue.clone()
        } else {
            nouvelle(&c["Desactive"])
        };
        v.push(un(Genre::Registre, nom, chemin.replacen(":\\", "\\", 1), dire_valeur(lue), dire_valeur(ensuite)));
    }
    for b in r.lignes("Demarrage") {
        let nom = mot(&b["Nom"]);
        let bcd = &suivi["Demarrage"];
        let dire = |v: &Value| if vrai(v) { mot(v) } else { t("par défaut") };
        let ensuite = if origine { trouver(photo, "Demarrage", &nom, None).map_or(&bcd[&nom], |o| &o["Valeur"]) } else { &b[if activer { "Active" } else { "Desactive" }] };
        let avant = if bcd.as_object().is_some_and(|o| !o.is_empty()) { dire(&bcd[&nom]) } else { t("inconnu") };
        v.push(un(Genre::Registre, nom.clone(), t("Démarrage de Windows (bcdedit)"), avant, dire(ensuite)));
    }
    // Installées à l'activation, laissées en place à la désactivation.
    if activer {
        let noms: Vec<String> = r.lignes("Fonctions").into_iter().map(mot).collect();
        let lues = if noms.is_empty() { HashMap::new() } else { fonctions_lues(&noms) };
        for f in noms.into_iter().filter(|f| lues.get(f) == Some(&Some(false))) {
            v.push(Effet { fonction: true, ..un(Genre::Registre, f, t("Fonction de Windows, à installer"), mots(false), mots(true)) });
        }
    }
    v
}
/// Après coup : tout est relu dans Windows.
fn comparer(d: &Dossier, cat: &Catalogue, prevus: Vec<Effet>, resultats: &[Resultat]) -> Vec<Effet> {
    let connus: Vec<Demande> = resultats.iter().map(|r| (r.id.clone(), r.voulu)).collect();
    let relus = effets(d, cat, &connus);
    let mut v = vec![];
    for p in prevus {
        let r = relus.iter().find(|r| r.cle() == p.cle());
        let mut e = p.clone();
        if p.fonction {
            // Installée, elle n'est plus à montrer. Sinon, Windows finit au redémarrage.
            if let Some(r) = r {
                (e.apres, e.souci) = (r.avant.clone(), t("S'installera au prochain redémarrage."));
            }
            v.push(e);
            continue;
        }
        let Some(r) = r else { continue };
        if r.avant == p.avant && !p.change() {
            continue;
        }
        e.apres = r.avant.clone();
        if r.avant == p.avant {
            e.souci = t("Windows n'a pas gardé ce changement.");
        } else if p.genre == Genre::Services && r.avant == dire_service(true, 4) {
            e.souci = t("S'arrêtera au prochain redémarrage.");
        }
        v.push(e);
    }
    // Un réglage refusé n'est montré que si une partie a changé quand même.
    let bouges = bouges(&v);
    v.retain(|e| bouges.contains(&e.id) || !resultats.iter().any(|r| r.id == e.id && !r.ok));
    v
}
/// Les réglages dont quelque chose a vraiment changé dans Windows.
pub fn bouges(v: &[Effet]) -> HashSet<String> {
    v.iter().filter(|e| e.change()).map(|e| e.id.clone()).collect()
}
/// « 2 services, 1 tâche planifiée et 3 valeurs du registre »
pub fn compter(v: &[Effet]) -> String {
    let m: Vec<String> = [(Genre::Services, "%1 service", "%1 services"), (Genre::Taches, "%1 tâche planifiée", "%1 tâches planifiées"), (Genre::Registre, "%1 valeur du registre", "%1 valeurs du registre")].iter().filter_map(|(g, un, plusieurs)| {
        let n = v.iter().filter(|e| e.genre == *g && e.change()).count();
        (n > 0).then(|| tf(if n > 1 { plusieurs } else { un }, &[&n]))
    }).collect();
    enumerer(&m)
}
/// « a, b et c »
pub fn enumerer(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [un] => un.clone(),
        [debut @ .., dernier] => tf("%1 et %2", &[&debut.join(", "), dernier]),
    }
}
pub const ICONE_REGLAGES: char = '\u{E713}';
pub const ICONE_SERVICES: char = '\u{E950}';
pub const ICONE_TACHES: char = '\u{E823}';
pub const ICONE_REGISTRE: char = '\u{E8F1}';
/// Les feuilles du détail : seulement celles qui ont quelque chose à montrer. Sous le nom de chaque réglage s'il y en a plusieurs.
pub fn feuilles_effets(v: &[Effet], sans: &[Genre]) -> Vec<Feuille> {
    let mut f = vec![];
    for (genre, nom, icone) in [(Genre::Services, "Services", ICONE_SERVICES), (Genre::Taches, "Tâches planifiées", ICONE_TACHES), (Genre::Registre, "Registre", ICONE_REGISTRE)] {
        let ici: Vec<&Effet> = v.iter().filter(|e| e.genre == genre && (e.change() || !e.souci.is_empty())).collect();
        if ici.is_empty() || sans.contains(&genre) {
            continue;
        }
        let mut groupes: Vec<(&str, Vec<crate::onglets::Ligne>)> = vec![];
        for e in ici {
            let l = crate::onglets::Ligne::nouvelle(e.nom.clone(), e.detail.clone()).note(e.souci.clone(), Ton::Alerte).droite(Droite::Change(e.avant.clone(), e.apres.clone()));
            match groupes.iter_mut().find(|g| g.0 == e.reglage) {
                Some(g) => g.1.push(l),
                None => groupes.push((&e.reglage, vec![l])),
            }
        }
        let seul = groupes.len() == 1;
        let blocs = groupes.into_iter().flat_map(|(n, l)| if seul { vec![Bloc::Lignes(l)] } else { vec![Bloc::Groupe(n.into()), Bloc::Lignes(l)] }).collect();
        f.push(Feuille { nom: t(nom), icone: Some(icone), blocs, vide: String::new() });
    }
    f
}
/// La fenêtre entière : les réglages, puis le détail. Vide s'il n'y a pas de détail : les lignes seules suffisent.
pub fn feuilles(lignes: &[Ligne], v: &[Effet]) -> Vec<Feuille> {
    let mut f = feuilles_effets(v, &[]);
    if !f.is_empty() {
        f.insert(0, Feuille::lignes(t("Réglages"), Some(ICONE_REGLAGES), lignes.iter().map(|l| l.into()).collect(), String::new()));
    }
    f
}
/// Un message venu d'un fichier écrit en français.
pub fn message(s: &str) -> String {
    traduire(s)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn petits_outils() {
        assert!(accepte("localhost|127\\.0\\.0\\.1|^\\s*$", "http://127.0.0.1:80") && accepte("^\\s*$", "  ") && !accepte("localhost|^\\s*$", "wsus.bureau.fr"));
        assert_eq!(date_utc(1709208000), "2024-02-29T12:00:00.0000000Z");
        assert_eq!(secondes(&date_utc(1798362000)), Some(1798362000));
        assert!(est_copie("BluetoothUserService", "BluetoothUserService_87730") && !est_copie("Bluetooth", "BluetoothUserService_87730") && est_copie("a", "A"));
        crate::langue::forcer(None);
        assert_eq!(enumerer(&["a".into(), "b".into(), "c".into()]), "a, b et c");
    }
}
