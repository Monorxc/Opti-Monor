//! « Retirer Opti Monor » : remet le PC comme avant, puis montre le dossier à supprimer. Même logique que Retirer.ps1.
//! Rien n'est effacé tout seul : ni les profils, ni le dossier. Ce qui reste est toujours relu dans Windows, jamais supposé.
use crate::batteries::{self, Logos};
use crate::donnees::{liste, mot, vrai, Dossier, Value};
use crate::langue::{lire as dire, t, tf};
use crate::liens::{self, PLACES};
use crate::manettes;
use crate::moteur::{self, Reglages, Voulu};
use crate::onglets::{barre, peripheriques};
use crate::pc::{self, Demarrage, Rendu};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

const REGLAGES: &str = "Reglages";
const SERVICES: &str = "Services";
const APPAREILS: &str = "Appareils";
const MANETTES: &str = "Manettes";
pub const PROGRAMME: &str = "Programme";
const BARRE: &str = "Barre";
const LIENS: &str = "Liens";
const RECHERCHE: &str = "Recherche";
/// La clé de chaque partie, et son nom.
pub const PARTIES: [(&str, &str); 6] = [(REGLAGES, "Réglages de Windows"), (SERVICES, "Services"), (APPAREILS, "Appareils"), (PROGRAMME, "Programme en arrière-plan"), (BARRE, "Taille de la barre des tâches"), (LIENS, "Raccourcis")];
/// Leur démarrage, et leur état, avant le premier changement : le nom ou l'identifiant, puis l'état.
const DEPARTS: &str = "departs.json";
const ORIGINES: &str = "peripheriques.json";
const EXPLORATEUR: &str = "Il faut d'abord que Windows s'ouvre de nouveau avec l'Explorateur : garde le dossier, et recommence.";
/// Devant l'identifiant d'une carte réseau : ses réglages sont à remettre, pas la carte elle-même.
const CARTE: &str = "reseau|";

/// Les noms du catalogue de la 1.11.3.
fn depart(v: &Value) -> Option<Demarrage> {
    if mot(v) == "Automatique" { Some(Demarrage::Auto) } else { Demarrage::de(&mot(v)) }
}

// ------------------------------------------------------------ Ce qui reste ------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chose {
    pub id: String,
    pub nom: String,
}
#[derive(Clone, Default)]
pub struct Restes {
    pub lus: Reglages,
    services: Vec<Chose>,
    appareils: Vec<Chose>,
    /// Déconnectées d'ici, encore branchées à leur câble.
    manettes: Vec<Chose>,
    /// Notés avant un changement, mais pas branchés en ce moment : ce qu'ils sont devenus ne peut pas être relu.
    absents: Vec<String>,
    /// Ceux qui ne reviendront qu'au prochain redémarrage.
    redemarrer: Vec<String>,
    logos: Vec<String>,
    /// La recherche de Windows est remise : elle revient avec le prochain redémarrage.
    redemarrer_recherche: bool,
    barre: bool,
    liens: Vec<String>,
    pub spotify: bool,
}
/// Une seconde environ : à lancer à part.
pub fn lire(d: &Dossier, lus: Reglages) -> Restes {
    let mut r = Restes { lus, logos: [roles(&Logos::lire(d)), crate::compagnons::restes(d)].concat(), barre: barre::en_place(), spotify: spotify_modifie(), ..Default::default() };
    for (n, avant) in d.lire(DEPARTS).as_object().into_iter().flatten() {
        if let (Some(ici), Some(avant)) = (pc::service_demarrage(n), depart(avant)) {
            if ici != avant {
                r.services.push(Chose { id: n.clone(), nom: pc::service_nom_affiche(n).unwrap_or(n.clone()) });
            }
        }
    }
    let origine = d.lire(ORIGINES);
    if let Some(o) = origine.as_object().filter(|o| !o.is_empty()) {
        let branches = peripheriques::lire();
        r.absents = o.keys().filter(|id| !branches.iter().any(|a| a.id == **id)).cloned().collect();
        for a in branches {
            let Some(voulu) = origine[&a.id].as_str() else { continue };
            if (voulu == "Active") != a.actif {
                r.appareils.push(Chose { id: a.id.clone(), nom: a.nom.clone() });
            }
            if a.attente {
                r.redemarrer.push(a.nom);
            }
        }
    }
    r.appareils.extend(crate::reseau::restees(d).into_iter().map(|(id, nom)| Chose { id: format!("{CARTE}{id}"), nom }));
    if batteries::sait_couper(d) {
        r.manettes = manettes::lire(d).unwrap_or_default().liste.into_iter().filter(|m| m.cable() && m.etat == "coupee").map(|m| Chose { nom: dire(&m.nom), id: m.id }).collect();
    }
    r.liens = PLACES.iter().zip(liens::lire_tous(d)).filter(|x| x.1.iter().any(|l| l.ici)).map(|x| t(x.0.court())).collect();
    if crate::archives::clic_droit() {
        r.liens.push(t("clic droit de Windows (archives)"));
    }
    r
}
/// Le programme des logos, des jeux et des icônes : ce qu'il fait encore.
fn roles(l: &Logos) -> Vec<String> {
    [(l.oui("Actif"), "logos des batteries"), (l.oui("Jeux"), "profil qui change tout seul"), (l.oui("Icones"), "icônes toujours visibles"), (l.raccourcis(), "icône d'Opti Monor"), (l.oui("Rig"), "batterie du casque RIG"), (l.barres_cachees(), "barre des tâches cachée"), (l.oui("Souris"), "réglages de la souris"), (l.oui("Recherche"), "recherche du menu Démarrer")].into_iter().filter(|x| x.0).map(|x| t(x.1)).collect()
}
/// Spicetify remplace les fichiers .spa de Spotify par des dossiers.
fn spotify_modifie() -> bool {
    let apps = Path::new(&pc::etendre("%APPDATA%\\Spotify\\Apps")).to_path_buf();
    let v: Vec<_> = std::fs::read_dir(&apps).into_iter().flatten().flatten().map(|f| f.path()).collect();
    apps.with_file_name("Spotify.exe").is_file() && v.iter().any(|f| f.is_dir()) && !v.iter().any(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("spa")))
}
impl Restes {
    /// Ce qu'il reste à remettre dans cette partie, par son nom.
    fn noms(&self, cle: &str) -> Vec<String> {
        let choses = |v: &[Chose]| v.iter().map(|x| x.nom.clone()).collect();
        match cle {
            REGLAGES => self.a_remettre().map(|x| x.nom_affiche()).collect(),
            SERVICES => choses(&self.services),
            APPAREILS => choses(&[&self.appareils[..], &self.manettes].concat()),
            PROGRAMME => self.logos.clone(),
            BARRE => if self.barre { vec!["TrayCompact".into()] } else { vec![] },
            _ => self.liens.clone(),
        }
    }
    /// Pendant les essais, rien n'a changé dans Windows : l'application se comporte comme si.
    fn comme_si(&mut self, parties: &[&str]) {
        for cle in parties {
            match *cle {
                SERVICES => self.services.clear(),
                APPAREILS => {
                    self.appareils.clear();
                    self.manettes.clear();
                }
                BARRE => self.barre = false,
                LIENS => self.liens.clear(),
                _ => {}
            }
        }
    }
    fn a_remettre(&self) -> impl Iterator<Item = &moteur::Reglage> {
        self.lus.catalogue.tous().filter(|x| self.lus.origine.contains(&x.id))
    }
    /// Les parties où il reste quelque chose : la clé, le nom, puis ce qu'il y a dedans.
    pub fn parties(&self) -> Vec<(&'static str, String, String)> {
        PARTIES.iter().map(|(cle, nom)| (*cle, t(nom), enumerer(&self.noms(cle)))).filter(|x| !x.2.is_empty()).collect()
    }
}
/// « a, b, c, d, e et 3 autres »
pub fn enumerer(v: &[String]) -> String {
    if v.len() > 6 { tf("%1 et %2 autres", &[&v[..5].join(", "), &(v.len() - 5)]) } else { v.join(", ") }
}

// --------------------------------------------------------------- Remettre ------

/// Ce qu'a donné une partie. `souci` : pas remis, ou pas en entier.
#[derive(Clone, Debug, PartialEq)]
pub struct Fait {
    pub nom: String,
    pub texte: String,
    pub souci: bool,
}
#[derive(Clone, Default)]
pub struct Bilan {
    pub restes: Restes,
    pub faits: Vec<Fait>,
    /// Une partie de ce qui est remis attend un redémarrage.
    pub redemarrer: bool,
    /// Notre gestionnaire ou l'ouverture de Windows n'a pas été rendu : rien d'autre n'a été touché, et le dossier ne doit pas être supprimé.
    pub arrete: bool,
    /// Ce qu'il faut d'abord, quand ce n'est pas le gestionnaire des tâches qui arrête tout.
    pub d_abord: String,
}
/// Remet les parties demandées, puis relit tout. À lancer à part. `suivre` : la phrase à montrer pendant ce temps.
pub fn remettre(d: &Dossier, r: &Restes, parties: &[&'static str], suivre: &mut dyn FnMut(String)) -> Bilan {
    let voulue = |cle: &str| parties.contains(&cle);
    let mut soucis: HashMap<&str, String> = HashMap::new();
    let mut noter = |cle, e: Rendu<()>| if let Err(e) = e { soucis.insert(cle, e); };
    // Avant tout le reste : la session de la personne s'ouvre peut-être encore avec un programme de ce dossier.
    if voulue(PROGRAMME) {
        if let Err(e) = crate::compagnons::rendre_l_ouverture(d) {
            return Bilan { faits: vec![Fait { nom: t("Ouverture de Windows"), texte: e, souci: true }], arrete: true, d_abord: t(EXPLORATEUR), restes: r.clone(), redemarrer: false };
        }
    }
    // Ensuite, et seul : sans Opti Monor, il n'y aurait plus rien pour rendre Ctrl + Maj + Échap à Windows.
    if voulue(PROGRAMME) && crate::compagnons::a_la_place_du_gestionnaire_ou_ses_restes(d) {
        suivre(t("Windows te demande l'autorisation..."));
        if let Err(e) = crate::compagnons::rendre_le_gestionnaire(d) {
            return Bilan { faits: vec![Fait { nom: t("Gestionnaire des tâches"), texte: e, souci: true }], arrete: true, restes: r.clone(), ..Default::default() };
        }
    }
    // Tant que la recherche de Windows est coupée, la nôtre reste : la sienne revient d'abord, avec l'autorisation.
    let recherche = voulue(PROGRAMME) && crate::sans_recherche::en_place(d);
    if voulue(PROGRAMME) {
        crate::poser::oublier(d);
        noter(PROGRAMME, crate::compagnons::retirer(d).and(if recherche { arreter_manettes(d) } else { arreter_programme(d) }));
    }
    if voulue(REGLAGES) {
        let directs: Vec<_> = r.a_remettre().filter(|x| !x.admin).map(|x| (x.id.clone(), Voulu::Origine)).collect();
        let rates: Vec<Value> = if directs.is_empty() { vec![] } else { moteur::changer(d, &r.lus, &directs, &mut |_| {}).resultats.iter().map(|x| json!({ "Ok": x.ok, "Nom": x.nom, "Message": x.message })).collect() };
        noter(REGLAGES, souci_de(&rates));
    }
    if voulue(LIENS) {
        noter(LIENS, liens::enlever(d).and(crate::archives::mettre_clic_droit(false)));
    }
    if voulue(BARRE) {
        suivre(t("La barre des tâches reprend sa taille…"));
        noter(BARRE, barre::enlever(d));
    }
    // Ce qui demande les droits administrateur, en une seule autorisation.
    let ids = |v: &[Chose]| v.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    let mut arg = json!({});
    if voulue(SERVICES) && !r.services.is_empty() {
        arg[SERVICES] = json!(ids(&r.services));
    }
    if voulue(APPAREILS) && !r.appareils.is_empty() {
        arg[APPAREILS] = json!(ids(&r.appareils));
    }
    if voulue(APPAREILS) && !r.manettes.is_empty() {
        arg[MANETTES] = json!(ids(&r.manettes));
    }
    let admin: Vec<&str> = r.a_remettre().filter(|x| x.admin).map(|x| x.id.as_str()).collect();
    if voulue(REGLAGES) && !admin.is_empty() {
        arg[REGLAGES] = json!(admin);
    }
    if recherche {
        arg[RECHERCHE] = json!(true);
    }
    let mut refus = false;
    if arg.as_object().is_some_and(|a| !a.is_empty()) {
        suivre(t("Windows te demande l'autorisation..."));
        let fait = crate::admin::demander("retirer", arg, d, &mut |x| if x.is_none() { suivre(t("Tout revient comme avant. La virtualisation peut prendre quelques minutes.")) });
        match fait {
            Ok(v) => {
                for cle in [SERVICES, APPAREILS, REGLAGES] {
                    if let Some(e) = v[cle].as_str().filter(|e| !e.is_empty()) {
                        let avant = soucis.get(cle).map(|x| format!("{x} ; ")).unwrap_or_default();
                        soucis.insert(cle, avant + e);
                    }
                }
            }
            Err(e) => {
                refus = crate::admin::refuse(&e);
                for cle in [SERVICES, REGLAGES, APPAREILS].into_iter().filter(|_| !refus) {
                    soucis.entry(cle).or_insert(e.clone());
                }
            }
        }
    }
    if recherche {
        let fait = if refus { Err(String::new()) } else if crate::sans_recherche::coupee() && !pc::a_blanc() { Err(t("La recherche de Windows n'est pas revenue.")) } else { arreter_programme(d) };
        if let Err(e) = fait {
            soucis.insert(PROGRAMME, e);
        }
    }
    // Sans rien demander, `changer` oublie ce qu'il avait en mémoire et relit Windows.
    let mut apres = lire(d, moteur::changer(d, &r.lus, &[], &mut |_| {}).lus);
    if pc::a_blanc() {
        apres.comme_si(parties);
    }
    if recherche && !crate::sans_recherche::en_place(d) {
        apres.redemarrer_recherche = true;
    }
    if voulue(SERVICES) {
        oublier(d, DEPARTS, |id| apres.services.iter().any(|x| x.id == id));
    }
    if voulue(APPAREILS) {
        oublier(d, ORIGINES, |id| apres.appareils.iter().any(|x| x.id == id) || apres.absents.iter().any(|x| x == id));
    }
    let mut b = bilan(apres, parties, &soucis, refus);
    // Rallumé entre-temps dans la barre, et pas rendu cette fois : le dossier sert encore.
    if voulue(PROGRAMME) && crate::compagnons::tient_la_session(d) {
        (b.arrete, b.d_abord) = (true, t(EXPLORATEUR));
    }
    b
}
fn souci_de(v: &[Value]) -> Rendu<()> {
    let rates: Vec<String> = v.iter().filter(|x| !vrai(&x["Ok"])).map(|x| tf("%1 : %2", &[&t(&mot(&x["Nom"])), &dire(&mot(&x["Message"]))])).collect();
    if rates.is_empty() { Ok(()) } else { Err(rates.join(" ; ")) }
}
/// Revenu comme avant : plus rien à retenir. $garder : ce qui ne l'est pas, ou qui n'a pas pu être relu.
fn oublier(d: &Dossier, fichier: &str, garder: impl Fn(&str) -> bool) {
    let mut v = d.lire(fichier);
    let Some(o) = v.as_object_mut() else { return };
    let avant = o.len();
    o.retain(|k, _| garder(k));
    if o.len() != avant {
        let _ = d.ecrire(fichier, &v);
    }
}
/// Une manette à garder déconnectée le tiendrait ouvert.
fn arreter_manettes(d: &Dossier) -> Rendu<()> {
    if manettes::gardees(d) { manettes::appeler(d, "revient", "1").map(|_| ()) } else { Ok(()) }
}
/// Il relit son fichier chaque seconde : plus rien à faire, il s'arrête de lui-même.
fn arreter_programme(d: &Dossier) -> Rendu<()> {
    // Un souci n'arrête pas la suite : sinon un seul fichier effacé par un antivirus laisserait tout le reste en place, et partir avec Windows.
    let mut r = Ok(());
    if Logos::lire(d).oui("Icones") {
        let dit = batteries::appliquer(d, &batteries::Choix::Icones(false));
        if Logos::lire(d).oui("Icones") && !pc::a_blanc() {
            r = Err(dit);
        }
    }
    r = r.and(arreter_manettes(d));
    // Pas rendu à Windows : reste noté, pour que « Recommencer » le rende.
    let mut pas_rendus = vec![];
    if Logos::lire(d).oui("Souris") {
        match crate::sans_ghub::rendre(d) {
            Ok(true) => {
                let exe = crate::souris::ghub().display().to_string();
                let _ = crate::donnees::effet("G HUB rouvert", || crate::systeme::ouvrir(&exe, "--minimized"));
            }
            Ok(false) => {}
            Err(e) => {
                pas_rendus.push("Souris");
                r = r.and(Err(e));
            }
        }
    }
    if Logos::lire(d).oui("Recherche") {
        if let Err(e) = crate::sans_recherche::rendre(d) {
            pas_rendus.push("Recherche");
            r = r.and(Err(e));
        }
    }
    let mut l = Logos::lire(d);
    l.0["BarresCachees"] = json!([]);
    for k in ["ToutesCachees", "Actif", "Jeux", "Icones", "Raccourcis", "Rig", "Souris", "Recherche"].into_iter().filter(|k| !pas_rendus.contains(k)) {
        l.0[k] = json!(false);
    }
    r = r.and(d.ecrire("batteries.json", &l.0).map_err(|e| e.to_string()));
    batteries::appliquer(d, &batteries::Choix::Jeux(false)); // plus rien à faire : il ne part plus avec Windows
    let encore = pc::tache_active("\\Opti Monor Batteries").is_some() || pc::lire("HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "Opti Monor Batteries").is_some();
    r.and(if encore && !pc::a_blanc() { Err(t("Windows le lance encore à chaque démarrage.")) } else { Ok(()) })
}
/// Avec les droits. Ne reçoit que des noms : ce que chacun redevient est relu dans les fichiers d'Opti Monor. Si l'un échoue, les autres sont faits quand même.
pub fn avec_droits(v: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let demandes = |cle: &str| liste(&v[cle]).into_iter().map(mot).collect::<Vec<_>>();
    let mut faits = json!({});
    let mut rates = vec![];
    let departs = d.lire(DEPARTS);
    for nom in demandes(SERVICES) {
        let Some(voulu) = depart(&departs[&nom]).filter(|_| !nom.contains(['"', '|', '=', '\\', '/'])) else { continue };
        if let Err(e) = pc::service_regler(&nom, voulu) {
            rates.push(tf("%1 : %2", &[&nom, &e]));
            continue;
        }
        // Le démarrage est remis : s'il ne part ou ne s'arrête pas tout de suite, ce sera au prochain redémarrage.
        let _ = match voulu {
            Demarrage::Coupe => pc::service_arreter(&nom, Duration::from_secs(10)),
            Demarrage::Manuel => Ok(true),
            _ => pc::service_demarrer(&nom, Duration::from_secs(10)),
        };
    }
    faits[SERVICES] = json!(rates.join(" ; "));
    let origine = d.lire(ORIGINES);
    let (remis, coupes): (Vec<String>, Vec<String>) = demandes(APPAREILS).into_iter().filter(|id| origine[id].is_string()).partition(|id| origine[id] == "Active");
    if !remis.is_empty() || !coupes.is_empty() {
        faits[APPAREILS] = json!(travail(peripheriques::ADMIN, "peripheriques", &json!({ "remis": remis, "coupes": coupes }), d).err().unwrap_or_default());
    }
    for id in demandes(APPAREILS).iter().filter_map(|x| x.strip_prefix(CARTE)) {
        if let Err(e) = travail(crate::reseau::ADMIN, "reseau", &json!({ "carte": id, "origine": true }), d) {
            faits[APPAREILS] = json!([mot(&faits[APPAREILS]), e].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" ; "));
        }
    }
    let restees: Vec<String> = demandes(MANETTES).into_iter().filter(|id| manettes::appeler(d, "remettre", id).ok().as_deref() != Some("fait")).collect();
    if !restees.is_empty() {
        let avant = mot(&faits[APPAREILS]);
        faits[APPAREILS] = json!([avant, t("Une manette n'est pas revenue : débranche son câble, puis rebranche-le.")].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" ; "));
    }
    if vrai(&v[RECHERCHE]) {
        // Ratée, elle se voit après : `remettre` relit Windows.
        let _ = crate::sans_recherche::regler(d, true);
    }
    let reglages = demandes(REGLAGES);
    if !reglages.is_empty() {
        let arg = json!({ "Demandes": reglages.iter().map(|x| json!([x, Voulu::Origine.cle()])).collect::<Vec<_>>() });
        let r = travail(moteur::ADMIN, "reglages", &arg, d).and_then(|v| souci_de(&liste(&v).into_iter().cloned().collect::<Vec<_>>()));
        faits[REGLAGES] = json!(r.err().unwrap_or_default());
    }
    Ok(faits)
}
fn travail(v: &[(&str, crate::admin::Travail)], nom: &str, arg: &Value, d: &Dossier) -> Rendu<Value> {
    v.iter().find(|x| x.0 == nom).map_or(Ok(Value::Null), |x| x.1(arg, d, &mut |_| {}))
}
/// Ce qui n'a pas pu être remis est dit.
fn bilan(restes: Restes, parties: &[&str], soucis: &HashMap<&str, String>, refus: bool) -> Bilan {
    let attentes = |cle: &str| match cle {
        REGLAGES => restes.lus.catalogue.tous().filter(|x| restes.lus.redemarrer.contains(&x.id)).map(|x| x.nom_affiche()).collect(),
        APPAREILS => restes.redemarrer.clone(),
        PROGRAMME if restes.redemarrer_recherche => vec![t("recherche de Windows")],
        _ => vec![],
    };
    let faits = PARTIES.iter().filter_map(|(cle, nom)| {
        let (reste, souci, attente) = (enumerer(&restes.noms(cle)), soucis.get(cle), attentes(cle));
        let (texte, rate) = if !parties.contains(cle) {
            (Some(tf("Gardé, comme tu l'as choisi : %1.", &[&reste])).filter(|_| !reste.is_empty())?, false)
        } else if let (true, Some(s)) = (reste.is_empty(), souci) {
            (s.clone(), true)
        } else if reste.is_empty() {
            let s = match *cle {
                PROGRAMME if attente.is_empty() => t("Arrêté."),
                LIENS => t("Enlevés."),
                _ if !attente.is_empty() => tf("Comme avant au prochain redémarrage : %1.", &[&enumerer(&attente)]),
                APPAREILS if !restes.absents.is_empty() => tf("Comme avant, sauf peut-être ce qui n'est pas branché (%1). Si tu avais désactivé un appareil ici, rebranche-le et recommence avant d'effacer le dossier.", &[&restes.absents.len()]),
                _ => t("Comme avant."),
            };
            (s, false)
        } else if refus && ([REGLAGES, SERVICES, APPAREILS].contains(cle) || souci.is_some_and(|s| s.is_empty())) {
            (tf("Autorisation refusée. Reste à remettre : %1.", &[&reste]), true)
        } else {
            (tf("Pas remis : %1.%2", &[&reste, &souci.map_or(String::new(), |s| format!(" {s}"))]), true)
        };
        Some(Fait { nom: t(nom), texte, souci: rate })
    }).collect();
    Bilan { faits, redemarrer: [REGLAGES, APPAREILS, PROGRAMME].iter().any(|c| parties.contains(c) && !attentes(c).is_empty()), restes, ..Default::default() }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::moteur::{Catalogue, Groupe, Reglage};
    fn restes(origine: &[&str]) -> Restes {
        let r = |id: &str| Reglage::nouveau(json!({ "Id": id, "Nom": id }), crate::etat::Page::Reglages);
        let c = Catalogue(vec![Groupe { nom: "G".into(), page: crate::etat::Page::Reglages, lignes: vec![], reglages: vec![r("Un"), r("Deux")] }]);
        Restes { lus: Reglages { catalogue: std::sync::Arc::new(c), origine: origine.iter().map(|x| x.to_string()).collect(), ..Default::default() }, ..Default::default() }
    }
    fn chose(id: &str) -> Chose {
        Chose { id: id.into(), nom: id.to_uppercase() }
    }
    #[test]
    fn ce_qui_reste() {
        crate::langue::forcer(None);
        assert!(restes(&[]).parties().is_empty());
        let r = Restes { services: vec![chose("a"), chose("b")], logos: roles(&Logos(json!({ "Actif": true, "Rig": true }))), barre: true, ..restes(&["Deux", "Inconnu"]) };
        assert_eq!(r.parties().into_iter().map(|x| format!("{}={}", x.0, x.2)).collect::<Vec<_>>(), ["Reglages=Deux", "Services=A, B", "Programme=logos des batteries, icône d'Opti Monor, batterie du casque RIG", "Barre=TrayCompact"]);
        let v: Vec<String> = (1..=7).map(|n| n.to_string()).collect();
        assert_eq!((enumerer(&v[..6]), enumerer(&v)), ("1, 2, 3, 4, 5, 6".into(), "1, 2, 3, 4, 5 et 2 autres".into()));
        assert_eq!([json!("Automatique"), json!("AutoDiffere"), json!("Desactive"), json!("x"), Value::Null].map(|v| depart(&v)), [Some(Demarrage::Auto), Some(Demarrage::AutoDiffere), Some(Demarrage::Coupe), None, None]);
    }
    #[test]
    fn ce_qui_est_dit() {
        crate::langue::forcer(None);
        let v = |r: Restes, parties: &[&str], soucis: &[(&'static str, &str)], refus| {
            let b = bilan(r, parties, &soucis.iter().map(|x| (x.0, x.1.to_string())).collect(), refus);
            (b.faits.iter().map(|f| format!("{}{} : {}", if f.souci { "! " } else { "" }, f.nom, f.texte)).collect::<Vec<_>>(), b.redemarrer)
        };
        let tout: Vec<&str> = PARTIES.iter().map(|p| p.0).collect();
        assert_eq!(v(restes(&[]), &tout, &[], false), (vec!["Réglages de Windows : Comme avant.".into(), "Services : Comme avant.".into(), "Appareils : Comme avant.".into(), "Programme en arrière-plan : Arrêté.".into(), "Taille de la barre des tâches : Comme avant.".into(), "Raccourcis : Enlevés.".into()], false));
        let r = Restes { services: vec![chose("a")], appareils: vec![chose("b")], barre: true, liens: vec!["bureau".into()], ..restes(&["Un"]) };
        assert_eq!(v(r.clone(), &[REGLAGES, SERVICES, BARRE], &[(BARRE, "Fermé.")], true).0, ["! Réglages de Windows : Autorisation refusée. Reste à remettre : Un.", "! Services : Autorisation refusée. Reste à remettre : A.", "Appareils : Gardé, comme tu l'as choisi : B.", "! Taille de la barre des tâches : Pas remis : TrayCompact. Fermé.", "Raccourcis : Gardé, comme tu l'as choisi : bureau."]);
        let r = Restes { absents: vec!["USB\\A".into()], ..restes(&[]) };
        assert!(v(r, &[APPAREILS], &[], false).0[0].starts_with("Appareils : Comme avant, sauf peut-être ce qui n'est pas branché (1)."));
        let mut r = restes(&[]);
        r.lus.redemarrer = ["Un".to_string()].into_iter().collect();
        assert_eq!(v(r, &[REGLAGES, PROGRAMME], &[(PROGRAMME, "Encore lancé.")], false), (vec!["Réglages de Windows : Comme avant au prochain redémarrage : Un.".into(), "! Programme en arrière-plan : Encore lancé.".into()], true));
        assert_eq!(souci_de(&[json!({ "Ok": true }), json!({ "Ok": false, "Nom": "Un", "Message": "non" })]), Err("Un : non".into()));
    }
    #[test]
    fn origines() {
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-retirer-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("")).unwrap();
        oublier(&d, DEPARTS, |_| false); // pas de fichier : rien n'est créé
        assert!(!d.donnee(DEPARTS).exists());
        d.ecrire(DEPARTS, &json!({ "a": "Manuel", "b": "Automatique" })).unwrap();
        oublier(&d, DEPARTS, |id| id == "b");
        assert_eq!(d.lire(DEPARTS), json!({ "b": "Automatique" }));
        // Un service ou un appareil qu'Opti Monor n'a pas noté n'est jamais touché, même s'il est demandé.
        assert_eq!(avec_droits(&json!({ "Services": ["Spooler", "x\\y"], "Appareils": ["USB\\x"] }), &d, &mut |_| {}).unwrap(), json!({ "Services": "" }));
        std::fs::remove_dir_all(&d.0).unwrap();
    }
}
