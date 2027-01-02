//! Vue « Services » : choisir comment chaque service démarre, ou le désactiver pour de bon. Même contenu que Services.ps1.
//! Les choix attendent « Appliquer », en bas : Windows ne demande l'autorisation qu'une fois. Le démarrage d'avant est noté, pour pouvoir tout remettre.
use super::entrees::{self, Avis, Element, Verrou};
use super::*;
use crate::choix;
use crate::langue::tp;
use crate::pc::{self, Demarrage};
use crate::recherche::simple;
use serde_json::{json, Map};
use std::collections::HashMap;
use std::time::Duration;

const FICHIER: &str = "departs.json"; // nom du service -> son démarrage avant le premier changement
const CHOIX: [Demarrage; 3] = [Demarrage::Auto, Demarrage::Manuel, Demarrage::Coupe];

/// Comme dans le fichier de la 1.11.3.
fn cle(d: Demarrage) -> &'static str {
    match d {
        Demarrage::Auto => "Automatique",
        Demarrage::AutoDiffere => "AutoDiffere",
        Demarrage::Manuel => "Manuel",
        Demarrage::Coupe => "Desactive",
    }
}
fn de_cle(s: &str) -> Option<Demarrage> {
    [Demarrage::Auto, Demarrage::AutoDiffere, Demarrage::Manuel, Demarrage::Coupe].into_iter().find(|d| cle(*d) == s)
}
fn nom(d: Demarrage) -> String {
    match d {
        Demarrage::Manuel => t("Manuel"),
        Demarrage::Coupe => tp("Desactive=", "Désactivé"),
        _ => t("Automatique"),
    }
}
/// Le démarrage exact, ou rien pour un pilote ou un service qui n'existe pas.
fn depart(n: &str) -> Option<Demarrage> {
    pc::lire_nombre(&format!("{}\\{n}", entrees::SERVICES), "Start").filter(|s| (2..=4).contains(s))?;
    pc::service_demarrage(n)
}
/// Une ligne peut réunir plusieurs services qui vont ensemble : elle montre le plus actif. « Différé » se dit « Automatique ».
fn commun(v: impl Iterator<Item = Demarrage> + Clone) -> Demarrage {
    CHOIX.into_iter().find(|c| v.clone().any(|d| d == *c || (*c == Demarrage::Auto && d == Demarrage::AutoDiffere))).unwrap_or(Demarrage::Coupe)
}
fn origines(d: &Dossier) -> Map<String, Value> {
    d.lire(FICHIER).as_object().cloned().unwrap_or_default()
}
/// Les noms de services ne tiennent pas compte des majuscules.
fn origine(v: &Map<String, Value>, n: &str) -> Option<Demarrage> {
    v.iter().find(|x| x.0.eq_ignore_ascii_case(n)).and_then(|x| de_cle(x.1.as_str()?))
}

/// Une ligne de la vue : un service, ou plusieurs qui vont ensemble.
#[derive(Clone, Debug)]
pub struct Service {
    pub id: String,
    pub nom: String,
    pub texte: String,
    pub avis: Avis,
    /// De Windows, sinon d'un logiciel.
    windows: bool,
    /// Sert à certains (carte à puce, carte SIM...) : il ne sera coupé avec les autres que si la personne le coche.
    certains: bool,
    souci: String,
    pub verrou: Verrou,
    /// Chacun avec son démarrage, dans l'ordre des noms.
    departs: Vec<(String, Demarrage)>,
    etat: Demarrage,
    avant: Demarrage,
    /// Un seul service du groupe a pu changer : la ligne se ressemble alors qu'il reste quelque chose à remettre.
    change: bool,
    pub en_marche: bool,
}
/// Ce qu'on sait d'un service en ce moment. Les essais en donnent d'autres.
struct Pc<'a> {
    depart: &'a dyn Fn(&str) -> Option<Demarrage>,
    en_marche: &'a dyn Fn(&str) -> bool,
    avant: &'a Map<String, Value>,
}
impl Service {
    fn de(pc: &Pc, id: &str, noms: &[String], fiche: (&str, &str, Avis)) -> Option<Service> {
        let mut departs: Vec<(String, Demarrage)> = noms.iter().filter_map(|n| Some((n.clone(), (pc.depart)(n)?))).collect();
        departs.sort_by_key(|x| x.0.to_lowercase());
        if departs.is_empty() {
            return None;
        }
        let avant = |x: &(String, Demarrage)| origine(pc.avant, &x.0).unwrap_or(x.1);
        Some(Service {
            id: id.into(),
            nom: fiche.0.into(),
            texte: fiche.1.into(),
            avis: fiche.2,
            windows: true,
            certains: false,
            souci: String::new(),
            verrou: Verrou::Aucun,
            etat: commun(departs.iter().map(|x| x.1)),
            avant: commun(departs.iter().map(avant)),
            change: departs.iter().any(|x| avant(x) != x.1),
            en_marche: departs.iter().any(|x| (pc.en_marche)(&x.0)),
            departs,
        })
    }
    /// Changé en partie : l'état commun est celui d'avant, mais un des services du groupe est resté différent.
    fn partiel(&self) -> bool {
        self.change && self.etat == self.avant
    }
    fn dire(&self) -> String {
        nom(self.etat) + &if self.partiel() { t(", en partie") } else { String::new() }
    }
    /// Windows n'a jamais lancé un service « Manuel » tout seul : « Automatique » n'est proposé que s'il l'était.
    fn options(&self) -> impl Iterator<Item = Demarrage> + '_ {
        CHOIX.into_iter().filter(|d| *d != Demarrage::Auto || !self.windows || [self.etat, self.avant].contains(d))
    }
    fn a_remettre(&self) -> bool {
        (self.change || self.etat != self.avant) && self.verrou == Verrou::Aucun
    }
    fn conseille(&self) -> bool {
        self.windows && self.avis == Avis::Inutile && self.etat != Demarrage::Coupe
    }
    /// En marche, ce qu'il y avait avant, et l'avis.
    fn situation(&self) -> String {
        let mut v = vec![];
        if self.en_marche {
            v.push(t("En marche."));
        }
        if self.etat != self.avant {
            v.push(tf("Avant : %1.", &[&nom(self.avant).to_lowercase()]));
        } else if self.change {
            v.push(t("Changé en partie seulement."));
        }
        if self.verrou != Verrou::Aucun {
            v.push(format!("{}.", self.verrou.dire()));
        } else if self.souci.is_empty() {
            match self.avis {
                Avis::Inutile => v.push(t("Conseillé : désactiver.")),
                Avis::Garder => v.push(t("Conseillé : garder.")),
                Avis::Selon if self.windows => v.push(t("Selon ton usage.")),
                Avis::Selon => {}
            }
        }
        v.join(" ")
    }
}

/// Les groupes de Windows, puis les services des logiciels. À part.
fn lire(d: &Dossier) -> Vec<Service> {
    let (windows, mut logiciels) = std::thread::scope(|s| {
        let w = s.spawn(|| {
            let v = crate::donnees::lire_psd1(&d.0.join("Application\\Services.psd1"));
            let libre = |n: &String| depart(n).is_some() && !entrees::service_ferme(n);
            crate::donnees::liste(&v["Windows"]).into_iter().map(|x| (x.clone(), crate::donnees::liste(&x["Noms"]).into_iter().map(crate::donnees::mot).filter(libre).collect::<Vec<_>>())).collect::<Vec<_>>()
        });
        let noms = entrees::Noms::lire(d);
        let l: Vec<Element> = entrees::des_services(d, true).into_iter().map(|entree| Element { fiche: noms.fiche(&entree), entree }).collect();
        (w.join().unwrap_or_default(), l)
    });
    entrees::distinguer(&mut logiciels);
    let avant = origines(d);
    let pc = Pc { depart: &depart, en_marche: &|n| pc::service_en_marche(n) == Some(true), avant: &avant };
    let mot = |v: &Value| crate::donnees::mot(v);
    let mut v: Vec<Service> = windows
        .iter()
        .filter_map(|(x, noms)| {
            let texte = mot(&x["Texte"]);
            let s = Service::de(&pc, &mot(&x["Id"]), noms, (&t(&mot(&x["Nom"])), &t(&texte), Avis::de(&x["Avis"])))?;
            Some(Service { certains: texte.contains("À garder si"), ..s })
        })
        .collect();
    v.extend(logiciels.iter().filter_map(|x| {
        let (e, f) = (&x.entree, &x.fiche);
        let s = Service::de(&pc, &e.nom, std::slice::from_ref(&e.nom), (&f.nom, &f.texte, f.avis))?;
        Some(Service { windows: false, souci: if f.absent { f.souci.clone() } else { String::new() }, verrou: e.verrou, ..s })
    }));
    ranger(v)
}
/// Windows : les inutiles d'abord. Logiciels : d'abord ceux qui partent avec Windows, les désactivés à la fin.
fn ranger(mut v: Vec<Service>) -> Vec<Service> {
    v.sort_by_cached_key(|s| {
        let rang = if s.windows {
            (s.avis != Avis::Inutile) as u8
        } else {
            match s.etat {
                Demarrage::Coupe => 2,
                Demarrage::Manuel => 1,
                _ => 0,
            }
        };
        (!s.windows, rang, simple(&s.nom))
    });
    v
}

/// Un choix à faire, tel que la ligne était au moment du clic.
#[derive(Clone, Debug)]
struct Demande {
    lu: Service,
    voulu: Demarrage,
}
/// Ce qui est à demander à Windows, service par service. Note dans `origines` le démarrage de ceux qui n'y sont pas encore.
fn preparer(v: &[Demande], origines: &mut Map<String, Value>) -> Vec<(String, Demarrage)> {
    let mut r = vec![];
    for d in v {
        for (n, actuel) in &d.lu.departs {
            let avant = origine(origines, n).unwrap_or(*actuel);
            if origine(origines, n).is_none() {
                origines.insert(n.clone(), json!(cle(avant)));
            }
            // Remis à sa place d'avant, il retrouve son démarrage exact : différé, ou resté désactivé quand les autres de la ligne ne l'étaient pas.
            let voulu = if commun([avant].into_iter()) == d.voulu || d.lu.avant == d.voulu { avant } else { d.voulu };
            if voulu != *actuel {
                r.push((n.clone(), voulu));
            }
        }
    }
    r
}
/// Note de quoi revenir, puis demande à Windows de tout changer en une fois. Rend les remarques, service par service. À part.
fn changer(d: &Dossier, v: &[Demande], s: &Suivi) -> Rendu<HashMap<String, String>> {
    let mut avant = origines(d);
    let voulus = preparer(v, &mut avant);
    // Un service de logiciel qui ne part plus avec Windows reste ainsi dans la vue « Au démarrage ».
    for x in v.iter().filter(|x| !x.lu.windows && x.lu.etat == Demarrage::Auto) {
        entrees::noter_coupe(d, &x.lu.departs[0].0)?;
    }
    d.ecrire(FICHIER, &Value::Object(avant)).map_err(|e| e.to_string())?;
    let arg: Vec<Value> = voulus.iter().map(|(n, d)| json!([n, cle(*d)])).collect();
    let r = crate::admin::demander("applis-services", json!(arg), d, &mut |x| {
        if x.is_none() {
            s.dire(crate::app::Phrase(t("Changement des services...")));
        }
    })?;
    Ok(crate::donnees::liste(&r).into_iter().map(|x| (crate::donnees::mot(&x[0]), crate::donnees::mot(&x[1]))).filter(|x| !x.1.is_empty()).collect())
}
/// Note le démarrage d'un service avant qu'une autre partie d'Opti Monor le change. L'onglet Applis et « Remettre comme avant » le retrouvent.
pub fn retenir(d: &Dossier, n: &str) -> Rendu<()> {
    let mut v = origines(d);
    let Some(x) = depart(n).filter(|_| origine(&v, n).is_none()) else { return Ok(()) };
    v.insert(n.into(), json!(cle(x)));
    d.ecrire(FICHIER, &Value::Object(v)).map_err(|e| e.to_string())?;
    entrees::noter_coupe(d, n)
}
pub fn avant(d: &Dossier, n: &str) -> Option<Demarrage> {
    origine(&origines(d), n)
}
pub fn retenu(d: &Dossier, n: &str) -> bool {
    avant(d, n).is_some()
}
/// Revenu à son démarrage d'avant : plus rien à retenir pour lui.
pub fn oublier(d: &Dossier) {
    let mut v = origines(d);
    let n = v.len();
    v.retain(|n, x| depart(n).map(cle) != x.as_str());
    if v.len() < n {
        let _ = d.ecrire(FICHIER, &Value::Object(v));
    }
}

/// Avec l'autorisation de Windows : une remarque par service, vide si tout va bien. Seulement ceux que cette vue montre, et que Windows laisse changer.
pub fn regler_admin(v: &Value, d: &Dossier) -> Rendu<Value> {
    let connus: Vec<String> = lire(d).into_iter().filter(|s| s.verrou == Verrou::Aucun).flat_map(|s| s.departs).map(|x| x.0).collect();
    let refus = windows::core::Error::from(windows::Win32::Foundation::ERROR_ACCESS_DENIED).message();
    let temps = Duration::from_secs(20);
    let un = |x: &Value| -> Rendu<String> {
        let (n, voulu) = (crate::donnees::mot(&x[0]), de_cle(&crate::donnees::mot(&x[1])));
        let voulu = voulu.filter(|_| connus.contains(&n)).ok_or_else(|| t("demande inconnue"))?;
        pc::service_regler(&n, voulu).map_err(|e| if refus.trim().trim_end_matches('.') == e { t("Windows interdit de changer ce service") } else { e })?;
        Ok(match voulu {
            Demarrage::Coupe if pc::service_arreter(&n, temps) != Ok(true) => t("S'arrêtera au prochain redémarrage du PC."),
            Demarrage::Auto | Demarrage::AutoDiffere if pc::service_demarrer(&n, temps) != Ok(true) => t("Partira au prochain redémarrage du PC."),
            _ => String::new(),
        })
    };
    Ok(crate::donnees::liste(v).into_iter().map(|x| json!([x[0], un(x).unwrap_or_else(|e| e)])).collect())
}

/// Ce qui a changé, ce qui n'a pas voulu : la phrase du bas, et la fiche s'il y a plus à dire.
fn bilan(v: &[Demande], lus: &[Service], notes: &HashMap<String, String>) -> (String, Option<Fiche>) {
    let (mut lignes, mut entames) = (vec![], 0);
    for d in v {
        let Some(s) = lus.iter().find(|s| s.id == d.lu.id) else { continue };
        let mut dites: Vec<&str> = d.lu.departs.iter().filter_map(|x| notes.get(&x.0)).map(|n| n.as_str()).collect();
        dites.dedup();
        let dites = dites.join(" ");
        if s.etat == d.voulu && !(d.voulu == s.avant && s.partiel()) {
            lignes.push(choix::Ligne { nom: s.nom.clone(), avant: d.lu.dire(), apres: nom(d.voulu), souci: dites });
            continue;
        }
        let partie = d.lu.departs.iter().filter(|x| s.departs.iter().any(|y| y.0 == x.0 && y.1 != x.1)).count();
        entames += (partie > 0) as usize;
        let debut = if partie > 0 { tf("Changé en partie : %1 service%2 sur %3. ", &[&partie, &if partie > 1 { "s" } else { "" }, &d.lu.departs.len()]) } else { String::new() };
        lignes.push(choix::Ligne::souci(s.nom.clone(), debut + &if dites.is_empty() { t("Windows n'a pas gardé ce changement.") } else { dites }));
    }
    let faits: Vec<&choix::Ligne> = lignes.iter().filter(|l| !l.apres.is_empty()).collect();
    let phrase = match faits.len() {
        0 if entames > 0 => t("Une partie des services a changé."),
        0 => t("Aucun service n'a été changé."),
        1 => tf("%1 : %2 → %3.", &[&faits[0].nom, &faits[0].avant, &faits[0].apres]),
        n => tf("%1 services changés.", &[&n]),
    };
    let titre = t(if faits.len() == lignes.len() { "Services changés" } else if !faits.is_empty() || entames > 0 { "Une partie des services a changé" } else { "Rien n'a été changé" });
    let montrer = lignes.len() > 1 || lignes.iter().any(|l| !l.souci.is_empty());
    (phrase, montrer.then(|| Fiche { titre, lignes, boutons: vec![(t("Fermer"), true, Action::FermerVolet)], ..Default::default() }))
}

// -------------------------------------------------------------------- La vue ------

fn demander(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(Page::Applis, quoi, v)
}
#[derive(Default)]
pub struct Vue {
    lus: Option<Vec<Service>>,
    /// Les choix qui attendent « Appliquer ».
    voulus: HashMap<String, Demarrage>,
    /// « Désactiver les conseillés » : ceux qui sont cochés.
    coches: Vec<(String, bool)>,
}
impl Vue {
    fn tous(&self) -> &[Service] {
        self.lus.as_deref().unwrap_or(&[])
    }
    fn trouver(&self, id: &str) -> Option<&Service> {
        self.tous().iter().find(|s| s.id == id)
    }
    /// Relit tout, à part. La dernière lecture demandée est la bonne : les autres arrivent avant elle.
    pub fn relire(&self, c: &mut Ctx) {
        if let Some(d) = c.dossier() {
            c.faire("services", move || lire(&d));
        }
    }
    fn garder(&mut self, v: Vec<Service>) {
        self.voulus.retain(|id, d| v.iter().any(|s| s.id == *id && s.verrou == Verrou::Aucun && (s.etat != *d || s.partiel())));
        self.lus = Some(v);
    }
    /// Ce qui attend, dans l'ordre de la page.
    fn demandes(&self) -> Vec<Demande> {
        self.tous().iter().filter_map(|s| Some(Demande { voulu: *self.voulus.get(&s.id)?, lu: s.clone() })).collect()
    }

    fn resume(&self) -> String {
        let auto = self.tous().iter().filter(|s| !s.windows && s.etat == Demarrage::Auto).count();
        let inutiles = self.tous().iter().filter(|s| s.conseille()).count();
        let mut r = String::new();
        if auto > 0 {
            r = tf("%1 service%2 de tes logiciels part%3 avec Windows. ", &[&auto, &if auto > 1 { "s" } else { "" }, &if auto > 1 { "ent" } else { "" }]);
        }
        r + &if inutiles > 0 { tf("%1 service%2 de Windows ne te ser%3 sûrement à rien.", &[&inutiles, &if inutiles > 1 { "s" } else { "" }, &if inutiles > 1 { "vent" } else { "t" }]) } else { t("Les services inutiles de Windows sont déjà désactivés.") }
    }
    fn ligne(&self, s: &Service, libre: bool) -> Ligne {
        let l = Ligne::nouvelle(s.nom.clone(), s.texte.clone() + &if s.souci.is_empty() { String::new() } else { format!("\n{}", s.souci) });
        let l = l.ton(if s.souci.is_empty() { Ton::Discret } else { Ton::Alerte }).note(s.situation(), Ton::Discret);
        if s.verrou != Verrou::Aucun {
            return l.bouton(B::simple(t("Pourquoi ?"), demander("pourquoi-service", s.id.clone())).nom(tf("Pourquoi %1 ne peut pas être coupé", &[&s.nom])));
        }
        let ici = self.voulus.get(&s.id).copied();
        let v = s.options().map(|d| Choix::nouveau(nom(d), d == ici.unwrap_or(s.etat), demander("service", json!([s.id, cle(d)])))).collect();
        l.droite(Droite::Menu(tf("Démarrage de %1", &[&s.nom]), v, 150.0, true)).marque(ici.is_some()).si(libre)
    }
    pub fn parties(&self, e: &Etat) -> Vec<Partie> {
        let libre = super::libre(e);
        let mut v = vec![Partie::nouvelle("", vec![Bloc::Texte(t("Un service travaille sans fenêtre. « Automatique » : il part avec Windows. « Manuel » : seulement quand un programme en a besoin. « Désactivé » : plus rien ne peut l'ouvrir. Ceux dont Windows a besoin pour marcher ne sont pas dans la liste."), Ton::Discret)])];
        if self.lus.is_none() {
            v[0].blocs.push(Bloc::Texte(t("Lecture des services de ce PC…"), Ton::Texte));
            return v;
        }
        let retour = self.tous().iter().any(Service::a_remettre).then(|| (t("Remettre comme avant"), demander("services-avant", Value::Null)));
        v[0].blocs.push(resume(self.resume(), retour, libre));
        let conseilles = self.tous().iter().filter(|s| s.conseille()).count() > 1;
        let tete = if conseilles { vec![B::simple(t("Désactiver les conseillés"), demander("services-conseilles", Value::Null)).si(libre)] } else { vec![] };
        for (windows, titre, tete) in [(true, "Services de Windows", tete), (false, "Services de tes logiciels", vec![])] {
            let lignes: Vec<Ligne> = self.tous().iter().filter(|s| s.windows == windows).map(|s| self.ligne(s, libre)).collect();
            if !lignes.is_empty() {
                v.push(Partie::lignes(t(titre), lignes).tete(tete));
            }
        }
        v
    }
    pub fn pied(&self, libre: bool) -> Option<Pied> {
        let v = self.demandes();
        (!v.is_empty()).then(|| Pied {
            texte: if v.len() > 1 { format!("{}{}.", tf("%1 changements", &[&v.len()]), t(" pas encore appliqués")) } else { tf("%1 : %2 → %3.", &[&v[0].lu.nom, &v[0].lu.dire(), &nom(v[0].voulu)]) },
            detail: String::new(),
            boutons: vec![(t("Annuler"), false, demander("services-annuler", Value::Null)), (if v.len() > 1 { tf("Appliquer %1 changements", &[&v.len()]) } else { t("Appliquer 1 changement") }, true, demander("services-appliquer", Value::Null))],
            libre,
        })
    }

    /// La liste de ce qui va changer, avant de demander l'autorisation.
    fn verifier(&self) -> Option<Fiche> {
        let v = self.demandes();
        let titre = match v.len() {
            0 => return None,
            1 => tf("Changer « %1 » ?", &[&v[0].lu.nom]),
            n => tf("Changer %1 services ?", &[&n]),
        };
        let souci = |d: &Demande| match d.voulu {
            Demarrage::Coupe if d.lu.avis == Avis::Garder => tf("Il est conseillé de le garder. %1", &[&d.lu.texte]),
            Demarrage::Coupe if !d.lu.windows => t("Son logiciel ne pourra plus l'ouvrir : il peut refuser de marcher."),
            _ => String::new(),
        };
        Some(Fiche {
            titre,
            texte: t("Rien n'est supprimé : « Remettre comme avant » rend à chaque service son démarrage d'origine. Windows va te demander l'autorisation."),
            lignes: v.iter().map(|d| choix::Ligne { nom: d.lu.nom.clone(), avant: d.lu.dire(), apres: nom(d.voulu), souci: souci(d) }).collect(),
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Appliquer"), true, demander("services-oui", Value::Null))],
            ..Default::default()
        })
    }
    /// « Désactiver les conseillés » : la liste avec des interrupteurs. Rien de coché : rien à désactiver.
    fn conseilles(&self) -> Fiche {
        let lignes = self.coches.iter().filter_map(|(id, oui)| {
            let s = self.trouver(id)?;
            let l = Ligne::nouvelle(s.nom.clone(), s.texte.clone()).droite(Droite::Change(nom(s.etat), nom(Demarrage::Coupe)));
            Some(l.droite(Droite::Bascule(Some(*oui), tf("Désactiver %1", &[&s.nom]), demander("voir-coche", id.clone()))))
        });
        let mut boutons = vec![(t("Annuler"), false, Action::FermerVolet)];
        if self.coches.iter().any(|x| x.1) {
            boutons.push((t("Désactiver"), true, demander("services-desactiver", Value::Null)));
        }
        Fiche {
            titre: t("Désactiver les services conseillés ?"),
            texte: t("Décoche ceux que tu veux garder. Un service « Manuel » ne tourne que si un programme le demande : le désactiver ne rend pas le PC plus rapide, il ne peut juste plus être ouvert. « Remettre comme avant » annule tout."),
            blocs: vec![Bloc::Lignes(lignes.collect())],
            boutons,
            ..Default::default()
        }
    }

    pub fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        let id = || v.as_str().unwrap_or("");
        match quoi {
            "service" => {
                let id = crate::donnees::mot(&v[0]);
                let (Some(d), Some(s)) = (v[1].as_str().and_then(de_cle), self.trouver(&id)) else { return };
                if s.etat == d && !s.partiel() {
                    self.voulus.remove(&id);
                } else if s.verrou == Verrou::Aucun {
                    self.voulus.insert(id, d);
                }
            }
            "services-annuler" => self.voulus.clear(),
            "services-appliquer" => {
                if let Some(f) = self.verifier() {
                    c.fiche(f);
                }
            }
            "services-avant" => {
                let v: Vec<_> = self.tous().iter().filter(|s| s.a_remettre()).map(|s| (s.id.clone(), s.avant)).collect();
                self.voulus.extend(v);
                self.agir("services-appliquer", &Value::Null, c);
            }
            "services-conseilles" => {
                self.coches = self.tous().iter().filter(|s| s.conseille()).map(|s| (s.id.clone(), !s.certains)).collect();
                if !self.coches.is_empty() {
                    c.fiche(self.conseilles());
                }
            }
            "voir-coche" => {
                if let Some(x) = self.coches.iter_mut().find(|x| x.0 == id()) {
                    x.1 = !x.1;
                    c.e.fiche = self.conseilles();
                }
            }
            "services-oui" => self.partir(self.demandes(), c),
            "services-desactiver" => {
                let v = self.coches.iter().filter(|x| x.1).filter_map(|x| Some(Demande { lu: self.trouver(&x.0)?.clone(), voulu: Demarrage::Coupe }));
                self.partir(v.collect(), c);
            }
            "pourquoi-service" => {
                if let Some(s) = self.trouver(id()) {
                    c.fiche(super::demarrage::protege(s.verrou, &s.id, &s.nom, &s.texte, s.en_marche));
                }
            }
            _ => {}
        }
    }
    fn partir(&self, v: Vec<Demande>, c: &mut Ctx) {
        c.fermer_fiche();
        let Some(d) = c.dossier().filter(|_| !v.is_empty()) else { return };
        c.occuper(&t("Windows te demande l'autorisation..."));
        c.faire_suivi("services-faits", move |s| {
            let r = changer(&d, &v, s);
            let lus = lire(&d);
            oublier(&d);
            let lus = if r.is_ok() { lire(&d) } else { lus };
            (v, r, lus)
        });
    }
    pub fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "services" => {
                // Pendant un changement, une lecture commencée avant ne dit plus vrai.
                if let Some(v) = prendre::<Vec<Service>>(r).filter(|_| !c.e.occupe) {
                    self.garder(v);
                }
            }
            "services-faits" => {
                c.liberer();
                let Some((v, r, lus)) = prendre::<(Vec<Demande>, Rendu<HashMap<String, String>>, Vec<Service>)>(r) else { return };
                match r {
                    // Les autres choix en attente restent.
                    Ok(notes) => {
                        for d in &v {
                            self.voulus.remove(&d.lu.id);
                        }
                        let (phrase, fiche) = bilan(&v, &lus, &notes);
                        self.garder(lus);
                        c.dire(phrase);
                        if let Some(f) = fiche {
                            c.fiche(f);
                        }
                    }
                    Err(x) => {
                        self.garder(lus);
                        c.dire(x);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use Demarrage::*;
    /// Le faux PC de Tests-Services.ps1.
    struct Faux(HashMap<&'static str, Demarrage>, Map<String, Value>);
    impl Faux {
        fn nouveau() -> Faux {
            crate::langue::forcer(None);
            Faux([("MapsBroker", AutoDiffere), ("TrkWks", Auto), ("SCardSvr", Manuel), ("CertPropSvc", Coupe), ("JeuUpdate", Auto), ("Garde", Manuel), ("Verrouille", Auto)].into(), Map::new())
        }
        fn lire(&self) -> Vec<Service> {
            let pc = Pc { depart: &|n| self.0.get(n).copied(), en_marche: &|n| ["MapsBroker", "JeuUpdate", "Verrouille"].contains(&n), avant: &self.1 };
            let s = |id: &str, noms: &[&str], nom: &str, texte: &str, avis| Service::de(&pc, id, &noms.iter().map(|n| n.to_string()).collect::<Vec<_>>(), (nom, texte, avis)).unwrap();
            ranger(vec![
                s("Cartes", &["MapsBroker"], "Cartes téléchargées", "Met à jour les cartes.", Avis::Inutile),
                s("Liens", &["TrkWks"], "Suivi des raccourcis", "Retrouve un fichier.", Avis::Selon),
                s("Puce", &["SCardSvr", "CertPropSvc"], "Cartes à puce", "Lecteurs.", Avis::Inutile),
                Service { windows: false, ..s("JeuUpdate", &["JeuUpdate"], "Mises à jour du jeu", "C:\\Jeu\\maj.exe", Avis::Garder) },
                Service { windows: false, souci: "Reste.".into(), ..s("Garde", &["Garde"], "Autre logiciel", "C:\\Autre\\a.exe", Avis::Selon) },
                Service { windows: false, verrou: Verrou::Windows, ..s("Verrouille", &["Verrouille"], "Service du Store", "Une appli du Store.", Avis::Selon) },
            ])
        }
        /// Comme `changer`, avec un service que Windows refuse.
        fn changer(&mut self, v: &[Demande], refus: &str) -> (String, Option<Fiche>, String) {
            let voulus = preparer(v, &mut self.1);
            let demande = voulus.iter().map(|(n, d)| format!("{n}={}", cle(*d))).collect::<Vec<_>>().join("|");
            let mut notes = HashMap::new();
            for (n, d) in voulus {
                if n == refus {
                    notes.insert(n, "Windows interdit de changer ce service".to_string());
                } else {
                    *self.0.get_mut(n.as_str()).unwrap() = d;
                }
            }
            let (phrase, fiche) = bilan(v, &self.lire(), &notes);
            let ici = self.0.clone();
            self.1.retain(|n, x| cle(ici[n.as_str()]) != x.as_str().unwrap());
            (phrase, fiche, demande)
        }
        fn vue(&self, voulus: &[(&str, Demarrage)]) -> Vue {
            let mut v = Vue { voulus: voulus.iter().map(|x| (x.0.to_string(), x.1)).collect(), ..Default::default() };
            v.garder(self.lire());
            v
        }
    }
    fn dire(f: &Fiche) -> String {
        let l = f.lignes.iter().map(|l| format!("{}{}{}", l.nom, if l.apres.is_empty() { String::new() } else { format!(" : {} → {}", l.avant, l.apres) }, if l.souci.is_empty() { String::new() } else { format!(" ! {}", l.souci) }));
        format!("{} / {}", f.titre, l.collect::<Vec<_>>().join(" | "))
    }
    #[test]
    fn applis_services_vue() {
        let v = Faux::nouveau().vue(&[]);
        let noms = |w: bool| v.tous().iter().filter(|s| s.windows == w).map(|s| s.nom.as_str()).collect::<Vec<_>>().join(", ");
        assert_eq!(noms(true), "Cartes à puce, Cartes téléchargées, Suivi des raccourcis");
        assert_eq!(noms(false), "Mises à jour du jeu, Service du Store, Autre logiciel");
        assert_eq!(v.resume(), "2 services de tes logiciels partent avec Windows. 2 services de Windows ne te servent sûrement à rien.");
        let options = |id: &str| v.trouver(id).unwrap().options().map(nom).collect::<Vec<_>>().join(" ");
        assert_eq!((options("Cartes"), options("Puce"), options("Garde")), ("Automatique Manuel Désactivé".into(), "Manuel Désactivé".into(), "Automatique Manuel Désactivé".into()));
        let situation = |id: &str| v.trouver(id).unwrap().situation();
        assert_eq!((situation("Cartes"), situation("Garde"), situation("Verrouille")), ("En marche. Conseillé : désactiver.".into(), String::new(), "En marche. Protégé par Windows.".into()));
        assert!(!v.tous().iter().any(Service::a_remettre) && v.pied(true).is_none());
    }
    #[test]
    fn applis_services_changer() {
        let mut pc = Faux::nouveau();
        // « Automatique » pour un différé, c'est déjà lui : rien n'attend.
        let v = pc.vue(&[("Cartes", Coupe), ("Puce", Coupe), ("JeuUpdate", Coupe), ("Liens", Auto)]);
        let pied = v.pied(true).unwrap();
        assert_eq!(pied.boutons[1].0, "Appliquer 3 changements");
        assert_eq!(dire(&v.verifier().unwrap()), "Changer 3 services ? / Cartes à puce : Manuel → Désactivé | Cartes téléchargées : Automatique → Désactivé | Mises à jour du jeu : Automatique → Désactivé ! Il est conseillé de le garder. C:\\Jeu\\maj.exe");
        let (phrase, fiche, demande) = pc.changer(&v.demandes(), "");
        assert_eq!((phrase.as_str(), demande.as_str()), ("3 services changés.", "SCardSvr=Desactive|MapsBroker=Desactive|JeuUpdate=Desactive"));
        assert_eq!(dire(&fiche.unwrap()), "Services changés / Cartes à puce : Manuel → Désactivé | Cartes téléchargées : Automatique → Désactivé | Mises à jour du jeu : Automatique → Désactivé");
        let mut gardes: Vec<String> = pc.1.iter().map(|(n, d)| format!("{n}={}", d.as_str().unwrap())).collect();
        gardes.sort();
        assert_eq!(gardes.join(" "), "JeuUpdate=Automatique MapsBroker=AutoDiffere SCardSvr=Manuel");
        assert!(pc.vue(&[]).trouver("Cartes").unwrap().situation().contains("Avant : automatique."));
        // Tout remettre : chacun son départ exact. Un refus est dit, le reste est fait.
        let v = pc.vue(&[("Puce", Manuel), ("Cartes", Auto), ("JeuUpdate", Auto)]);
        let (phrase, fiche, demande) = pc.changer(&v.demandes(), "JeuUpdate");
        assert!(demande.contains("MapsBroker=AutoDiffere") && demande.contains("SCardSvr=Manuel") && !demande.contains("CertPropSvc"), "{demande}");
        assert_eq!(phrase, "2 services changés.");
        assert_eq!(dire(&fiche.unwrap()), "Une partie des services a changé / Cartes à puce : Désactivé → Manuel | Cartes téléchargées : Désactivé → Automatique | Mises à jour du jeu ! Windows interdit de changer ce service");
        assert_eq!(pc.1.keys().cloned().collect::<Vec<_>>(), ["JeuUpdate"]);
    }
    #[test]
    fn applis_services_a_moitie() {
        let mut pc = Faux::nouveau();
        pc.0.insert("CertPropSvc", Manuel);
        let v = pc.vue(&[("Puce", Coupe), ("Cartes", Coupe)]);
        let (phrase, fiche, _) = pc.changer(&v.demandes(), "SCardSvr");
        assert_eq!(phrase, "Cartes téléchargées : Automatique → Désactivé.");
        assert_eq!(dire(&fiche.unwrap()), "Une partie des services a changé / Cartes à puce ! Changé en partie : 1 service sur 2. Windows interdit de changer ce service | Cartes téléchargées : Automatique → Désactivé");
        let v = pc.vue(&[]);
        let s = v.trouver("Puce").unwrap();
        assert!(s.situation().contains("Changé en partie seulement.") && s.a_remettre() && s.dire() == "Manuel, en partie");
        // Et « Remettre comme avant » ne l'oublie pas : l'état se ressemble, mais le choix reste.
        let v = pc.vue(&[("Puce", Manuel), ("Cartes", Auto)]);
        let (_, _, demande) = pc.changer(&v.demandes(), "");
        assert_eq!(demande, "CertPropSvc=Manuel|MapsBroker=AutoDiffere");
        assert!(pc.1.is_empty() && !pc.lire().iter().any(Service::a_remettre));
    }
    /// Les vrais services de ce PC, sans rien changer.
    #[test]
    fn applis_services_lecture() {
        crate::langue::forcer(None);
        let d = Dossier(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\donnees\\fr"));
        let debut = std::time::Instant::now();
        let v = lire(&d);
        println!("{} lignes en {:?}", v.len(), debut.elapsed());
        for s in &v {
            println!("SVC|{}|{}|{:?}|{}|{}|{}|{}", s.id, s.windows, s.avis, cle(s.etat), s.en_marche, s.nom, s.departs.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(","));
            assert!(!s.nom.is_empty());
        }
    }
}
