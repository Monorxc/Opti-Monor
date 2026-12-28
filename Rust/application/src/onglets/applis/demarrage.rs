//! Vue « Au démarrage » : ce qui se lance avec Windows. Même contenu que Demarrage.ps1.
use super::entrees::{self, lire, Avis, Element, Lancement, Source, Verrou};
use super::*;
use crate::batteries;
use crate::langue::tp;
use crate::pc;
use crate::programmes;
use serde_json::json;
use std::time::Duration;

/// Le temps qu'un programme apparaisse, avant de regarder s'il tourne vraiment.
const ATTENTE: Duration = Duration::from_secs(2);

/// Ce qui vient d'être demandé : la phrase de fin attend la lecture qui suit.
#[derive(Clone, Debug)]
enum Fin {
    Change { cle: String, nom: String, actif: bool, logos: bool },
    Lance { cle: String, nom: String, suite: String },
}
struct Lecture {
    numero: u64,
    lus: Vec<Element>,
    fin: Option<(Fin, Rendu<()>)>,
    /// Pourquoi le programme de nos logos part encore.
    besoins: String,
}
impl Lecture {
    /// À part.
    fn faire(d: &Dossier, numero: u64, fin: Option<(Fin, Rendu<()>)>) -> Lecture {
        Lecture { numero, lus: lire(d), fin, besoins: entrees::besoins(d) }
    }
}

fn demander(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(Page::Applis, quoi, v)
}
/// « Pourquoi ? » : ce service ne se change pas d'ici, même en administrateur. Sert aussi à la vue « Services ».
pub fn protege(verrou: Verrou, service: &str, nom: &str, texte: &str, en_marche: bool) -> Fiche {
    let fermer = |s: &str| (t(s), false, Action::FermerVolet);
    if verrou != Verrou::Windows {
        let (titre, texte) = if verrou == Verrou::Organisation {
            ("%1 est géré par une organisation", "Un réglage d'entreprise ou d'école décide à la place de ce PC. Seule la personne qui s'en occupe peut le changer.")
        } else {
            ("%1 se règle dans ton antivirus", "Un antivirus protège ses services : personne d'autre que lui ne peut les couper, pas même un administrateur. Sinon, le premier virus venu le ferait. Pour l'arrêter, passe par ses propres réglages.")
        };
        return Fiche { titre: tf(titre, &[&nom]), texte: t(texte), boutons: vec![fermer("Fermer")], ..Default::default() };
    }
    let mut boutons = vec![fermer("Fermer"), (t("Ouvrir les applis installées"), false, demander("voir-installees", Value::Null))];
    if en_marche {
        boutons.push((t("L'arrêter pour cette fois"), true, demander("arreter", json!([service, nom]))));
    }
    Fiche {
        titre: tf("Pourquoi %1 ne se coupe pas ici", &[&nom]),
        texte: t("Ce service vient d'une appli du Microsoft Store. Windows garde ces services sous clé : même en administrateur, leur démarrage ne peut pas être changé, ni par Opti Monor, ni par le Gestionnaire des tâches. Pour ne plus l'avoir du tout, il faut désinstaller son appli."),
        blocs: vec![Bloc::Lignes(vec![Ligne::nouvelle(nom, texte).droite(Droite::Etat(t(if en_marche { "en marche" } else { "arrêté" }), Ton::Texte))])],
        boutons,
        ..Default::default()
    }
}
/// L'arrêter est permis à tout le monde ; il repartira avec Windows, ou quand son appli en aura besoin. À part.
fn arreter(service: &str, nom: &str) -> String {
    let r = pc::service_arreter(service, Duration::from_secs(10));
    if !pc::a_blanc() {
        std::thread::sleep(Duration::from_millis(800));
    }
    match r {
        Err(e) => tf("%1 n'a pas pu être arrêté : %2.", &[&nom, &e.trim_end_matches('.')]),
        _ if pc::service_en_marche(service) == Some(true) => tf("%1 s'est relancé tout seul : son appli s'en sert en ce moment.", &[&nom]),
        _ => tf("%1 est arrêté, jusqu'au prochain démarrage de Windows ou de son appli.", &[&nom]),
    }
}

#[derive(Default)]
pub struct Vue {
    lus: Option<Vec<Element>>,
    /// La dernière lecture demandée, et la dernière montrée.
    numero: u64,
    montree: u64,
    /// L'interrupteur qu'on vient de toucher montre déjà ce qui est demandé, le temps de le faire.
    touche: Option<(String, bool)>,
    /// Ce qui attend l'autorisation de Windows.
    attend: Option<Fin>,
}
impl Vue {
    fn tous(&self) -> &[Element] {
        self.lus.as_deref().unwrap_or(&[])
    }
    fn trouver(&self, cle: &str) -> Option<&Element> {
        self.tous().iter().find(|x| x.entree.cle() == cle)
    }
    /// Relit tout, après avoir fait ce travail. La lecture se fait à part.
    fn apres(&mut self, c: &mut Ctx, travail: impl FnOnce(&Dossier) -> Option<(Fin, Rendu<()>)> + Send + 'static) {
        let Some(d) = c.dossier() else { return };
        self.numero += 1;
        let n = self.numero;
        c.faire("demarrage", move || {
            let fin = travail(&d);
            Lecture::faire(&d, n, fin)
        });
    }
    pub fn relire(&mut self, c: &mut Ctx) {
        self.apres(c, |_| None);
    }

    fn groupes(&self) -> [Vec<&Element>; 3] {
        let ceux = |f: &dyn Fn(&Element) -> bool| self.tous().iter().filter(|x| f(x)).collect::<Vec<_>>();
        let service = |x: &Element| x.entree.source == Source::Service;
        [ceux(&|x| x.entree.actif && !service(x)), ceux(&|x| x.entree.actif && service(x)), ceux(&|x| !x.entree.actif)]
    }
    fn resume(&self) -> String {
        let [actifs, services, _] = self.groupes();
        let inutiles = actifs.iter().chain(&services).filter(|x| x.fiche.avis == Avis::Inutile).count();
        let s = |n: usize| if n > 1 { "s" } else { "" };
        let debut = match (actifs.len(), services.len()) {
            (n, m) if n > 0 && m > 0 => tf("%1 programme%2 et %3 service%4 se lancent", &[&n, &s(n), &m, &s(m)]),
            (0, _) => t("Aucun programme ne se lance"),
            (1, _) => t("Un programme se lance"),
            (n, _) => tf("%1 programmes se lancent", &[&n]),
        };
        let fin = match inutiles {
            0 => String::new(),
            1 => t(", dont un à couper sans risque"),
            n => tf(", dont %1 à couper sans risque", &[&n]),
        };
        tf("%1 avec Windows%2.", &[&debut, &fin])
    }
    fn ligne(&self, x: &Element, libre: bool) -> Ligne {
        let (e, f) = (&x.entree, &x.fiche);
        let texte = if f.souci.is_empty() { f.texte.clone() } else { format!("{}\n{}", f.texte, f.souci) };
        let conseil = if e.ouvert && !e.actif {
            "Ouvert en ce moment"
        } else {
            match f.avis {
                Avis::Garder => "Conseillé : garder",
                Avis::Inutile => "Conseillé : couper",
                Avis::Selon => "Selon ton usage",
            }
        };
        let mut l = Ligne::nouvelle(f.nom.clone(), texte).ton(if f.souci.is_empty() { Ton::Discret } else { Ton::Alerte }).note(t(conseil), if e.ouvert && !e.actif { Ton::Accent } else { Ton::Discret }).mots(e.nom.clone());
        let etat = if e.verrou != Verrou::Aucun { e.verrou.dire() } else { t(if e.actif { "Se lance" } else { "Coupé" }) };
        l = l.droite(Droite::Etat(etat, Ton::Texte));
        let cle = e.cle();
        if !e.ouvert && x.lancable() {
            l = l.bouton(B::simple(tp("New-Bouton", "Lancer"), demander("lancer", cle.clone())).nom(tf("Lancer %1", &[&f.nom])).si(libre));
        }
        // Un interrupteur grisé ne dit pas pourquoi : à sa place, un bouton qui l'explique.
        if e.verrou != Verrou::Aucun {
            return l.bouton(B::simple(t("Pourquoi ?"), demander("pourquoi", cle)).nom(tf("Pourquoi %1 ne peut pas être coupé", &[&f.nom])));
        }
        let oui = self.touche.as_ref().filter(|x| x.0 == cle).map_or(e.actif, |x| x.1);
        l.bascule(oui, demander("demarrage", json!([cle, !oui]))).si(libre)
    }
    pub fn parties(&self, e: &Etat) -> Vec<Partie> {
        // Un changement d'une seconde ne fait pas pâlir la page.
        let libre = super::libre(e);
        let intro = Bloc::Texte(t("Ce qui se lance tout seul avec Windows. Moins il y en a, plus le PC démarre vite et plus il reste de mémoire. Rien n'est supprimé : tu peux tout remettre quand tu veux, ici ou dans le Gestionnaire des tâches."), Ton::Discret);
        if self.lus.is_none() {
            return vec![Partie::nouvelle("", vec![intro, Bloc::Texte(t("Lecture de ce qui se lance avec Windows…"), Ton::Texte)])];
        }
        let [actifs, services, coupes] = self.groupes();
        let lignes = |v: &[&Element]| Bloc::Lignes(v.iter().map(|x| self.ligne(x, libre)).collect());
        let mut v = vec![Partie::nouvelle("", vec![intro, resume(self.resume(), None, true), lignes(&actifs)])];
        if !services.is_empty() {
            v.push(Partie::nouvelle(tf("Services d'autres logiciels (%1)", &[&services.len()]), vec![lignes(&services)]).texte(t("Ils tournent sans fenêtre. Un service coupé ne part plus avec Windows, mais son logiciel peut encore l'ouvrir s'il en a besoin. Les pilotes ne sont pas dans cette liste : en couper un au hasard peut empêcher Windows de démarrer.")));
        }
        if !coupes.is_empty() {
            v.push(Partie::nouvelle(t("Coupés"), vec![lignes(&coupes)]).texte(t("Ils ne partent plus avec Windows. Besoin de l'un d'eux ? « Lancer » l'ouvre tout de suite, pour cette fois seulement.")));
        }
        v
    }

    pub fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "demarrage" => {
                let (cle, actif) = (crate::donnees::mot(&v[0]), v[1] == true);
                if let Some(x) = self.trouver(&cle).filter(|x| x.entree.verrou == Verrou::Aucun).cloned() {
                    self.changer(x, actif, c);
                }
            }
            "lancer" => {
                if let Some(x) = self.trouver(v.as_str().unwrap_or("")).filter(|x| x.lancable()).cloned() {
                    self.lancer(x, c);
                }
            }
            "pourquoi" => {
                if let Some(x) = self.trouver(v.as_str().unwrap_or("")) {
                    c.fiche(protege(x.entree.verrou, &x.entree.nom, &x.fiche.nom, &x.fiche.texte, x.entree.ouvert));
                }
            }
            "arreter" => {
                let (service, nom) = (crate::donnees::mot(&v[0]), crate::donnees::mot(&v[1]));
                c.fermer_fiche();
                c.occuper("");
                c.faire("arrete", move || arreter(&service, &nom));
            }
            "voir-installees" => {
                c.fermer_fiche();
                c.ouvrir("", "ms-settings:appsfeatures", "", "");
            }
            _ => {}
        }
    }
    fn changer(&mut self, x: Element, actif: bool, c: &mut Ctx) {
        let (source, id, nom) = (x.entree.source, x.entree.nom.clone(), x.fiche.nom.clone());
        let logos = source == Source::Tache && id == entrees::LOGOS;
        let fin = Fin::Change { cle: x.entree.cle(), nom: nom.clone(), actif, logos };
        if logos || !source.admin() {
            self.touche = Some((x.entree.cle(), actif));
            c.occuper("");
            return self.apres(c, move |d| {
                let r = if logos {
                    batteries::appliquer(d, &batteries::Choix::Demarrage(actif)); // même choix que dans l'onglet Batteries
                    Ok(())
                } else {
                    entrees::regler(source, &id, actif)
                };
                Some((fin, r))
            });
        }
        if source == Source::Service && !actif {
            // Avant : sans ce nom, il ne serait plus dans aucune liste.
            if let Some(Err(e)) = c.dossier().map(|d| entrees::noter_coupe(&d, &id)) {
                return c.dire(tf("%1 n'a pas été changé : %2.", &[&nom, &e]));
            }
        }
        self.attend = Some(fin);
        c.admin("demarrage-admin", &tf("%1 : changement en cours...", &[&nom]), "applis-demarrage", json!({ "Source": source.cle(), "Nom": id, "Actif": actif }));
    }
    /// Ouvre maintenant ce qui ne part plus avec Windows. Son démarrage reste coupé.
    fn lancer(&mut self, x: Element, c: &mut Ctx) {
        let nom = x.fiche.nom.clone();
        let fin = Fin::Lance { cle: x.entree.cle(), nom: nom.clone(), suite: x.fiche.suite.clone() };
        let phrase = tf("%1 s'ouvre...", &[&nom]);
        if x.entree.source == Source::Service {
            self.attend = Some(fin);
            return c.admin("demarrage-admin", &phrase, "applis-demarrage", json!({ "Source": "Service", "Nom": x.entree.nom, "Lancer": true }));
        }
        c.dire(phrase);
        self.apres(c, move |_| {
            let fait = match x.lancement() {
                Some(Lancement::Programme(p, a)) => programmes::lancer(&p, &a, std::path::Path::new(&p).parent().map(|d| d.display().to_string()).unwrap_or_default().as_str()),
                // L'identifiant d'une appli du Store dans le menu Démarrer.
                Some(Lancement::Famille(f)) => programmes::identifiant(&f).ok_or_else(String::new).and_then(|i| programmes::lancer(&format!("shell:AppsFolder\\{i}"), "", "")),
                None => Err(String::new()),
            };
            if fait.is_ok() && !pc::a_blanc() {
                std::thread::sleep(ATTENTE);
            }
            Some((fin, fait))
        });
    }

    /// Ce qui est dit à la fin, d'après ce que Windows répond maintenant.
    fn dire(&self, fin: &Fin, fait: &Rendu<()>, besoins: &str) -> String {
        match fin {
            Fin::Change { cle, nom, actif, logos } => {
                let x = self.trouver(cle);
                let ici = x.is_some_and(|x| x.entree.actif);
                match fait {
                    Err(e) if crate::admin::refuse(e) => tf("Autorisation refusée : rien n'a changé pour %1.", &[nom]),
                    Err(e) => tf("%1 n'a pas été changé : %2.", &[nom, &e.trim_end_matches('.')]),
                    _ if *logos && !actif && x.is_none() => t("Les logos ne s'afficheront plus au démarrage. Pour les remettre : onglet Batteries."),
                    _ if *logos && !actif && ici && !besoins.is_empty() => tf("Les logos ne s'afficheront plus au démarrage. Leur programme se lance encore, pour %1.", &[&besoins]),
                    _ if x.is_none() || ici != *actif => tf("%1 : le changement n'a pas été pris en compte.", &[nom]),
                    _ if *actif => tf("%1 se lancera avec Windows.", &[nom]),
                    _ => {
                        let service = if x.is_some_and(|x| x.entree.source == Source::Service) { t(", à partir du prochain redémarrage") } else { String::new() };
                        let suite = t(if x.is_some_and(Element::lancable) { "Pour l'ouvrir quand tu en as besoin : « Lancer », dans « Coupés »." } else { "Tu peux le remettre ici quand tu veux." });
                        tf("%1 ne se lancera plus avec Windows%2. %3", &[nom, &service, &suite])
                    }
                }
            }
            Fin::Lance { cle, nom, suite } => {
                let e = self.trouver(cle).map(|x| &x.entree);
                match fait {
                    Err(e) if crate::admin::refuse(e) => tf("Autorisation refusée : %1 n'est pas lancé.", &[nom]),
                    Err(e) if e.is_empty() => tf("%1 ne peut pas s'ouvrir d'ici : passe par le menu Démarrer.", &[nom]),
                    Err(x) if e.is_some_and(|e| e.source != Source::Service) => tf("%1 ne s'est pas ouvert : %2.", &[nom, &x.trim_end_matches('.')]),
                    _ if e.is_some_and(|e| e.ouvert) => tf("%1 est ouvert, pour cette fois : il ne part toujours pas avec Windows. %2", &[nom, suite]).trim().into(),
                    _ if e.is_some_and(|e| e.source == Source::Service) => tf("%1 n'a pas voulu s'ouvrir. %2", &[nom, suite]).trim().into(),
                    _ => tf("%1 a été lancé. %2", &[nom, suite]).trim().into(),
                }
            }
        }
    }
    pub fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "demarrage" => {
                let Some(l) = prendre::<Lecture>(r) else {
                    // Arrêtée brusquement : l'interrupteur touché redit ce qui est connu.
                    if self.touche.take().is_some() {
                        c.liberer();
                    }
                    return;
                };
                // Une lecture plus ancienne que celle qui est montrée ne dit plus vrai.
                if l.numero > self.montree {
                    (self.montree, self.lus) = (l.numero, Some(l.lus));
                }
                if let Some((fin, fait)) = l.fin {
                    if matches!(fin, Fin::Change { .. }) && self.touche.take().is_some() {
                        c.liberer();
                    }
                    let phrase = self.dire(&fin, &fait, &l.besoins);
                    c.dire(phrase);
                }
            }
            "demarrage-admin" => {
                let (Some(r), Some(fin)) = (prendre::<Rendu<Value>>(r), self.attend.take()) else { return };
                self.apres(c, move |_| Some((fin, r.map(|_| ()))));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod essais {
    use super::super::entrees::{ranger, Entree, Fiche as Clair};
    use super::*;
    fn el(source: Source, nom: &str, actif: bool, clair: &str, avis: Avis) -> Element {
        Element { entree: Entree { source, nom: nom.into(), commande: "C:\\Windows\\explorer.exe".into(), actif, verrou: Verrou::Aucun, affichage: nom.into(), aussi: false, ouvert: false }, fiche: Clair { nom: clair.into(), avis, texte: "T.".into(), ..Default::default() } }
    }
    fn vue(v: Vec<Element>) -> Vue {
        crate::langue::forcer(None);
        Vue { lus: Some(ranger(v)), ..Default::default() }
    }
    #[test]
    fn applis_resume_du_demarrage() {
        let p = |n: usize| (0..n).map(|i| el(Source::CU, &format!("p{i}"), true, &format!("P{i}"), if i < 2 { Avis::Inutile } else { Avis::Selon })).collect::<Vec<_>>();
        let s = |n: usize| (0..n).map(|i| el(Source::Service, &format!("s{i}"), true, &format!("S{i}"), if i < 1 { Avis::Inutile } else { Avis::Garder })).collect::<Vec<_>>();
        let dit = |a: usize, b: usize| vue([p(a), s(b)].concat()).resume();
        assert_eq!(dit(9, 3), "9 programmes et 3 services se lancent avec Windows, dont 3 à couper sans risque.");
        assert_eq!(dit(1, 1), "1 programme et 1 service se lancent avec Windows, dont 2 à couper sans risque.");
        assert_eq!(dit(1, 0), "Un programme se lance avec Windows, dont un à couper sans risque.");
        assert_eq!(vue(vec![]).resume(), "Aucun programme ne se lance avec Windows.");
    }
    #[test]
    fn applis_phrases_du_demarrage() {
        let mut coupe = el(Source::Service, "s", false, "Mon service", Avis::Selon);
        let v = |x: Element| vue(vec![x]);
        let change = |actif: bool| Fin::Change { cle: "Service|s".into(), nom: "Mon service".into(), actif, logos: false };
        assert_eq!(v(coupe.clone()).dire(&change(false), &Ok(()), ""), "Mon service ne se lancera plus avec Windows, à partir du prochain redémarrage. Pour l'ouvrir quand tu en as besoin : « Lancer », dans « Coupés ».");
        assert_eq!(v(coupe.clone()).dire(&change(true), &Ok(()), ""), "Mon service : le changement n'a pas été pris en compte.");
        assert_eq!(v(coupe.clone()).dire(&change(true), &Err(t("Autorisation administrateur refusée : rien n'a été changé.")), ""), "Autorisation refusée : rien n'a changé pour Mon service.");
        let lance = Fin::Lance { cle: "Service|s".into(), nom: "Mon service".into(), suite: "Suite.".into() };
        assert_eq!(v(coupe.clone()).dire(&lance, &Ok(()), ""), "Mon service n'a pas voulu s'ouvrir. Suite.");
        coupe.entree.ouvert = true;
        assert_eq!(v(coupe).dire(&lance, &Ok(()), ""), "Mon service est ouvert, pour cette fois : il ne part toujours pas avec Windows. Suite.");
        // Nos logos.
        let logos = Fin::Change { cle: format!("Tache|{}", entrees::LOGOS), nom: "Logos".into(), actif: false, logos: true };
        assert_eq!(vue(vec![]).dire(&logos, &Ok(()), ""), "Les logos ne s'afficheront plus au démarrage. Pour les remettre : onglet Batteries.");
        assert_eq!(v(el(Source::Tache, entrees::LOGOS, true, "Logos", Avis::Garder)).dire(&logos, &Ok(()), "l'icône d'Opti Monor"), "Les logos ne s'afficheront plus au démarrage. Leur programme se lance encore, pour l'icône d'Opti Monor.");
    }
    #[test]
    fn applis_lignes_du_demarrage() {
        let v = vue(vec![]);
        let quoi = |x: &Element| v.ligne(x, true).droite.iter().map(|d| match d { Droite::Etat(s, _) => s.clone(), Droite::Bouton(b) => b.texte.clone(), Droite::Bascule(o, ..) => format!("{o:?}"), _ => "?".into() }).collect::<Vec<_>>().join(" / ");
        let mut x = el(Source::LM, "x", false, "X", Avis::Selon);
        assert_eq!(quoi(&x), "Coupé / Lancer / Some(false)");
        x.entree.ouvert = true; // déjà ouvert : rien à lancer
        assert_eq!(quoi(&x), "Coupé / Some(false)");
        x.entree.actif = true;
        assert_eq!(quoi(&x), "Se lance / Some(true)");
        x.entree.verrou = Verrou::Antivirus;
        assert_eq!(quoi(&x), "Géré par ton antivirus / Pourquoi ?");
        assert_eq!(protege(Verrou::Windows, "s", "X", "T", true).boutons.len(), 3);
        assert_eq!(protege(Verrou::Antivirus, "s", "X", "T", true).titre, "X se règle dans ton antivirus");
    }
}
