//! Passer d'un mode à l'autre : les choix de la petite fenêtre (ce qui se ferme, se rouvre, se met en pause), et le compte rendu. Même contenu que Modes.ps1.
//! Les choix sont retenus dans le profil du mode. Rien ici ne touche au PC : voir jeu.rs pour ce qui ferme et rouvre, passer.rs pour l'enchaînement.
use crate::app::Action;
use crate::choix::{Feuille, Ligne as Avant};
use crate::donnees::{date_ici, liste, mot, secondes, vrai, Dossier, Mode, Value};
use crate::jeu::{self, Autre, Bilan, Concerne, Fait, Ouverte, Plan, Suspendu};
use crate::langue::{lire, t, td, tf};
use crate::moteur::{feuilles_effets, Effet, Genre, ICONE_REGLAGES};
use crate::onglets::{Bloc, Droite, Ligne, Ton};
use crate::pc::taille;
use serde_json::json;

pub const ICONE_APPLIS: char = '\u{ECAA}';
pub const ICONE_TACHES: char = '\u{E9D9}';
pub const ICONE_SERVICES: char = '\u{E9F5}';
pub const DERNIER: &str = "dernier-passage.json";
/// Les services de Windows. Ceux des autres logiciels sont montrés avec les tâches.
const GENRES: [(&str, &str); 2] = [(jeu::WINDOWS, "Services Windows"), (jeu::MAJ, "Mises à jour")];
const LANCEURS: &str = "Lanceurs de jeux";
const ICONES: &str = "Icônes près de l'heure";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sens {
    Fermer,
    Rouvrir,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Partie {
    Appli,
    Tache,
    Service,
}
/// Un interrupteur de la fenêtre. `coche` : ce qui sera fait si on ne touche à rien.
#[derive(Clone, Debug, PartialEq)]
pub struct Choix {
    pub nom: String,
    pub groupe: &'static str,
    /// Dans la feuille « Tâches », pas « Applis ».
    pub en_tache: bool,
    pub partie: Partie,
    pub cle: String,
    pub sens: Sens,
    pub coche: bool,
    pub mo: i64,
    pub exe: String,
    pub note: String,
    /// L'appli dont il suit l'interrupteur.
    pub suit: String,
    /// Un service : l'appli à qui il appartient.
    pub appli: String,
    /// Ce qui se ferait sans aucun choix dans le profil.
    pub habitude: bool,
    /// Touché à la main.
    pub change: bool,
    /// « Fermer le maximum » n'y touche pas : une partie, un VPN ou un travail en cours.
    pub prudence: bool,
    /// Ce qui se ferait sans « Fermer le maximum ».
    pub avant: bool,
}
impl Choix {
    fn nouveau(nom: String, groupe: &'static str, partie: Partie, sens: Sens) -> Choix {
        Choix { cle: nom.clone(), nom, groupe, en_tache: partie != Partie::Appli, partie, sens, coche: true, mo: 0, exe: String::new(), note: String::new(), suit: String::new(), appli: String::new(), habitude: true, change: false, prudence: false, avant: true }
    }
    /// Un service de Windows : « Mis en pause », « Reste en marche ».
    fn pause(&self) -> bool {
        self.partie == Partie::Service && !self.en_tache
    }
    fn mots(&self) -> &'static str {
        match (self.pause(), self.sens, self.coche) {
            (true, _, true) => "Mis en pause",
            (true, _, false) => "Reste en marche",
            (_, Sens::Fermer, true) => "Se ferme",
            (_, Sens::Fermer, false) => "Reste ouvert",
            (_, Sens::Rouvrir, true) => "Se rouvre",
            (_, Sens::Rouvrir, false) => "Reste fermé",
        }
    }
    fn ligne(&self, n: usize) -> Ligne {
        let mut detail: Vec<String> = vec![self.exe.clone(), if self.mo > 0 { dire_mo(self.mo) } else { String::new() }];
        detail.retain(|s| !s.is_empty());
        let detail = if detail.is_empty() { String::new() } else { format!("{}.", detail.join(", ")) };
        let nom = lire(&self.nom);
        let dit = tf(if self.sens == Sens::Fermer { "Fermer %1" } else { "Rouvrir %1" }, &[&nom]);
        Ligne::nouvelle(nom, format!("{detail} {}", self.note).trim())
            .droite(Droite::Etat(t(self.mots()), if self.coche { Ton::Accent } else { Ton::Discret }))
            .droite(Droite::Bascule(Some(self.coche), dit, Action::Mode("choix", json!(n))))
    }
}
fn dire_mo(mo: i64) -> String {
    taille((mo.max(0) as u64) << 20)
}

// ------------------------------------------------- Ce que Windows répond ------

/// Ce qui est ouvert, et ce qu'un passage peut changer. À lire à part.
#[derive(Clone, Default)]
pub struct Lecture {
    pub ouvertes: Vec<Ouverte>,
    pub autres: Vec<Autre>,
    pub services: Vec<Concerne>,
    pub plan: Plan,
    pub suspendu: Option<Suspendu>,
    pub steam: bool,
    pub vpn: bool,
}
pub fn lecture(d: &Dossier, config: &Value, m: Mode, lanceur: &str) -> Lecture {
    let tous = jeu::programmes();
    let ouvertes = jeu::ouvertes(config, &tous);
    let en_jeu = m == Mode::Jeu;
    std::thread::scope(|s| {
        let services = s.spawn(|| if en_jeu { jeu::concernes(config, &[], &[], &tous) } else { vec![] });
        let plan = s.spawn(|| if en_jeu && !lanceur.is_empty() { jeu::plan(config, lanceur) } else { Plan::default() });
        let autres = if en_jeu { jeu::autres(config, &ouvertes, &tous, &d.0) } else { vec![] };
        Lecture { autres, services: services.join().unwrap_or_default(), plan: plan.join().unwrap_or_default(), suspendu: jeu::suspendu(d), steam: jeu::jeu_steam(), vpn: jeu::vpn_actif(), ouvertes }
    })
}
/// `Config.psd1`, qui a pu être modifié avec « Modifier la liste ». Rien s'il contient une erreur de saisie.
pub fn config(d: &Dossier) -> Option<Value> {
    Some(crate::connues::config(d)).filter(|c| !c["Applis"].is_null())
}

// ------------------------------------------------------- Avant : les choix ------

/// Ce qui peut se fermer ou se rouvrir en passant dans un mode, sans les services de Windows.
pub fn choix(m: Mode, p: &Value, l: &Lecture) -> Vec<Choix> {
    let mut v = vec![];
    let coche = |nom: &str, habitude: bool| match mot(&p["Applis"][nom]).as_str() {
        "" => habitude,
        c => c == "Fermer" || c == "Rouvrir",
    };
    if m == Mode::Bureau {
        for a in l.suspendu.iter().flat_map(|s| &s.applis) {
            let nom = mot(&a["Nom"]);
            if l.ouvertes.iter().any(|o| o.nom == nom) {
                continue;
            }
            let c = Choix::nouveau(nom.clone(), "À rouvrir", if vrai(&a["Tache"]) { Partie::Tache } else { Partie::Appli }, Sens::Rouvrir);
            v.push(if vrai(&a["Tache"]) {
                let cle = mot(&a["Cle"]);
                Choix { coche: mot(&p["Taches"][&cle]) != "Laisser", cle, ..c }
            } else {
                Choix { coche: coche(&nom, true), ..c }
            });
        }
    }
    let lanceur = mot(&p["Lanceur"]);
    for a in l.ouvertes.iter().filter(|a| m == Mode::Jeu || !a.lanceur.is_empty()) {
        // Un profil fait pour un lanceur ferme les autres. Sans lanceur choisi, ils restent ouverts pendant le jeu.
        let habitude = if m == Mode::Bureau {
            true
        } else if !a.lanceur.is_empty() {
            !lanceur.is_empty() && a.lanceur != lanceur
        } else {
            !vrai(&a.config["Garder"])
        };
        let en_jeu = a.lanceur == "Steam" && l.steam;
        let vpn = vrai(&a.config["Vpn"]) && l.vpn;
        let joue = a.fenetre && vrai(&a.config["Fenetre"]);
        let note = if en_jeu {
            t("Un jeu ou un outil Steam est ouvert.")
        } else if vpn {
            t("Ton VPN est connecté : le fermer peut couper Internet.")
        } else if !a.lanceur.is_empty() {
            t("Un téléchargement en cours s'arrêtera.")
        } else {
            lire(&mot(&a.config["Note"]))
        };
        let groupe = if !a.lanceur.is_empty() { LANCEURS } else if a.fond() { "Mises à jour et petits programmes" } else { "Applis" };
        v.push(Choix { en_tache: a.fond(), mo: a.mo, note, coche: !en_jeu && !vpn && !joue && coche(&a.nom, habitude), habitude: !en_jeu && !vpn && !joue && habitude, prudence: en_jeu || vpn || a.fenetre || vrai(&a.config["Prudence"]) || (!a.lanceur.is_empty() && (lanceur.is_empty() || a.lanceur == lanceur)), ..Choix::nouveau(a.nom.clone(), groupe, Partie::Appli, Sens::Fermer) });
    }
    if m == Mode::Jeu {
        let n = taches(p, l, &v);
        v.extend(n);
    }
    // Déjà au maximum la dernière fois : couper l'interrupteur ramène ce qui se ferait sans aucun choix.
    let plein = v.iter().filter(|c| du_maximum(c)).all(|c| c.coche);
    for c in &mut v {
        c.avant = if plein && du_maximum(c) { c.habitude } else { c.coche };
    }
    v
}
/// Ce que le Gestionnaire des tâches montre en plus des applis : les logiciels qui tournent en arrière-plan (des services, comme NordVPN),
/// ce que tes applis ont ouvert, et tous tes autres programmes.
fn taches(p: &Value, l: &Lecture, applis: &[Choix]) -> Vec<Choix> {
    let mut v = vec![];
    for s in l.services.iter().filter(|s| s.genre == jeu::AUTRE && s.raison.is_empty()) {
        // Le service d'une appli suit son interrupteur : garder Claude garde aussi le sien. Un choix différent, fait à la main, passe avant.
        let appli = applis.iter().find(|a| !s.appli.is_empty() && a.nom == s.appli);
        let habitude = appli.map_or_else(|| s.appli.is_empty() || mot(&p["Applis"][&s.appli]) != "Garder", |a| a.coche);
        let ferme = !vrai(&p["Services"][&s.modele]) && (habitude || mot(&p["Taches"][&s.affichage]) == "Fermer");
        v.push(Choix {
            cle: s.modele.clone(),
            exe: s.programme.clone(),
            mo: s.mo,
            note: if s.appli.is_empty() { String::new() } else { tf("Va avec %1.", &[&lire(&s.appli)]) },
            suit: appli.filter(|_| ferme == habitude).map(|a| a.nom.clone()).unwrap_or_default(),
            appli: s.appli.clone(),
            habitude,
            coche: ferme,
            ..Choix::nouveau(s.affichage.clone(), "Logiciels en arrière-plan", Partie::Service, Sens::Fermer)
        });
    }
    for x in l.autres.iter().filter(|x| !x.garde) {
        let choisi = mot(&p["Taches"][&x.cle]);
        let mut note = if x.parent.is_empty() { String::new() } else { tf("Ouvert par %1.", &[&lire(&x.parent)]) };
        if x.fenetre {
            note = format!("{note} {}", t("Il a une fenêtre ouverte : enregistre ton travail avant.")).trim().into();
        }
        // Une icône près de l'heure, sans fenêtre : il attend seulement qu'on ait besoin de lui.
        let icone = x.icone && x.parent.is_empty();
        if icone && !x.utile.is_empty() {
            note = format!("{note} {}", t(x.utile)).trim().into();
        }
        // Se ferme avec l'appli qui l'a ouvert, tant qu'on n'a pas choisi autre chose.
        let fermee = applis.iter().any(|a| a.coche && a.nom == x.parent);
        let habitude = (x.suit() && fermee) || (icone && !x.fenetre && x.utile.is_empty());
        v.push(Choix {
            cle: x.cle.clone(),
            exe: if x.ids.len() > 1 { format!("{} x {}", x.exe, x.ids.len()) } else { x.exe.clone() },
            mo: x.mo,
            note,
            suit: if x.suit() && choisi.is_empty() { x.parent.clone() } else { String::new() },
            coche: if choisi.is_empty() { habitude } else { choisi == "Fermer" },
            habitude,
            prudence: x.fenetre || !icone || !x.utile.is_empty(),
            en_tache: !icone,
            ..Choix::nouveau(x.nom.clone(), if icone { ICONES } else if x.parent.is_empty() { "Tes autres programmes" } else { "Ouverts par tes applis" }, Partie::Tache, Sens::Fermer)
        });
    }
    v
}
/// Un interrupteur pour chaque service de Windows que le mode Jeu met en pause.
pub fn pauses(p: &Value, l: &Lecture) -> Vec<Choix> {
    let mut v = vec![];
    for (genre, titre) in GENRES {
        v.extend(l.services.iter().filter(|s| s.genre == genre && s.raison.is_empty()).map(|s| Choix { cle: s.modele.clone(), en_tache: false, coche: !vrai(&p["Services"][&s.modele]), ..Choix::nouveau(s.affichage.clone(), titre, Partie::Service, Sens::Fermer) }));
    }
    v
}
/// Un interrupteur vient d'être touché. Les programmes ouverts par une appli et ses services la suivent, sauf ceux qu'on a réglés soi-même.
pub fn toucher(v: &mut [Choix], n: usize, oui: bool) {
    let Some(c) = v.get_mut(n) else { return };
    (c.coche, c.change) = (oui, true);
    if c.partie != Partie::Appli {
        return; // une tâche ou un service : rien ne les suit, même s'ils ont le nom de l'appli
    }
    let nom = c.nom.clone();
    for x in v.iter_mut().filter(|x| x.suit == nom && !x.change) {
        x.coche = oui;
    }
}
/// Un seul interrupteur pour tous les lanceurs.
pub fn toucher_lanceurs(v: &mut [Choix], oui: bool) {
    for n in 0..v.len() {
        if v[n].groupe == LANCEURS && v[n].coche != oui {
            toucher(v, n, oui);
        }
    }
}
fn du_maximum(c: &Choix) -> bool {
    !c.prudence && c.sens == Sens::Fermer && c.partie != Partie::Service
}
/// « Fermer le maximum » : tout ce qui peut l'être sans risquer une partie, un VPN ou un travail. Coupé, chacun retrouve ce qui était proposé.
pub fn toucher_maximum(v: &mut [Choix], oui: bool) {
    for n in 0..v.len() {
        let voulu = oui || v[n].avant;
        if du_maximum(&v[n]) && v[n].coche != voulu {
            toucher(v, n, voulu);
        }
    }
}
/// Retient les choix faits à la main dans le profil du mode. Rend faux s'il n'y en a pas.
pub fn retenir(p: &mut Value, v: &[Choix]) -> bool {
    if !v.iter().any(|c| c.change) {
        return false;
    }
    let poser = |p: &mut Value, ou: &str, cle: &str, x: Option<&str>| {
        if !p[ou].is_object() {
            p[ou] = json!({});
        }
        match (x, p[ou].as_object_mut()) {
            (Some(x), Some(o)) => drop(o.insert(cle.into(), json!(x))),
            (None, Some(o)) => drop(o.shift_remove(cle)),
            _ => {}
        }
    };
    for c in v {
        if c.partie == Partie::Service {
            // Celui d'une appli aussi : elle a pu changer.
            if !c.change && c.appli.is_empty() {
                continue;
            }
            // Retenu seulement s'il diffère de ce qui se ferait sans lui : il continue ainsi de suivre son appli.
            let habitude = v.iter().find(|a| a.partie == Partie::Appli && !c.appli.is_empty() && a.nom == c.appli).map_or(c.habitude, |a| a.coche);
            poser(p, "Services", &c.cle, None);
            poser(p, "Taches", &c.nom, None);
            if c.coche && !habitude {
                poser(p, "Taches", &c.nom, Some("Fermer"));
            } else if habitude && !c.coche {
                poser(p, "Services", &c.cle, Some(&c.nom));
            }
        } else if c.change {
            let x = match (c.sens, c.coche) {
                (Sens::Fermer, true) => "Fermer",
                (Sens::Fermer, false) => "Garder",
                (Sens::Rouvrir, true) => "Rouvrir",
                (Sens::Rouvrir, false) => "Laisser",
            };
            let (ou, cle) = if c.partie == Partie::Tache { ("Taches", &c.cle) } else { ("Applis", &c.nom) };
            poser(p, ou, cle, Some(x));
        }
    }
    true
}
/// Les noms cochés dans ce sens, sans les tâches ni les services quand il s'agit de fermer : ils ont leur propre liste.
pub fn noms(v: &[Choix], sens: Sens) -> Vec<String> {
    v.iter().filter(|c| c.coche && c.sens == sens && (sens == Sens::Rouvrir || c.partie == Partie::Appli)).map(|c| c.nom.clone()).collect()
}
/// Ce que demande le travail « mode-jeu ».
pub fn demande(p: &Value, v: &[Choix]) -> Value {
    let services: Vec<&Choix> = v.iter().filter(|c| c.partie == Partie::Service).collect();
    // Ceux qu'on voit : leur interrupteur. Les autres : ce que le profil a retenu.
    let retenus = p["Services"].as_object().into_iter().flatten().map(|x| x.0.clone()).filter(|k| !services.iter().any(|c| c.cle == *k));
    let laisser: Vec<String> = retenus.chain(services.iter().filter(|c| !c.coche).map(|c| c.cle.clone())).collect();
    let taches: Vec<&String> = v.iter().filter(|c| c.partie == Partie::Tache && c.coche).map(|c| &c.cle).collect();
    json!({ "Fermer": noms(v, Sens::Fermer), "Taches": taches, "Laisser": laisser, "Lanceur": mot(&p["Lanceur"]) })
}

/// Le texte de la fenêtre, tenu à jour à chaque interrupteur. `retour` : il y a des applis à rouvrir ou des services à relancer.
pub fn texte(m: Mode, p: &Value, v: &[Choix], retour: bool) -> String {
    let quoi = t(match (m, retour) {
        (Mode::Jeu, _) => "Choisis ce qui se ferme. Windows demandera ensuite ton autorisation.",
        (_, true) => "Choisis ce qui se rouvre et ce qui se ferme.",
        _ => "Des lanceurs de jeux sont ouverts : choisis ceux à fermer.",
    });
    let mo: i64 = v.iter().filter(|c| c.coche && c.sens == Sens::Fermer).map(|c| c.mo).sum();
    let memoire = if mo > 0 { tf(" Mémoire à libérer : environ %1.", &[&dire_mo(mo)]) } else { String::new() };
    tf("%1 Tes choix sont retenus dans le profil « %2 ».%3", &[&quoi, &lire(&mot(&p["Nom"])), &memoire])
}
pub fn titre(m: Mode, retour: bool) -> String {
    t(if m == Mode::Jeu { "Passer en mode Jeu" } else if retour { "Revenir en Bureautique" } else { "Réappliquer le profil" })
}
pub fn bouton(m: Mode, retour: bool) -> String {
    if m == Mode::Bureau && !retour { t("Appliquer") } else { titre(m, retour) }
}
/// La même fenêtre, encore vide : rien ne saute quand elle se remplit.
pub fn feuilles_vides(change: bool) -> Vec<Feuille> {
    let mut v = vec![("Réglages", ICONE_REGLAGES), ("Applis", ICONE_APPLIS)];
    if change {
        v.extend([("Tâches", ICONE_TACHES), ("Services", ICONE_SERVICES)]);
    }
    v.into_iter().map(|(n, i)| Feuille::lignes(t(n), Some(i), vec![], String::new())).collect()
}

/// Range des lignes sous des titres. Un groupe vide n'est pas montré.
fn ranger(groupes: Vec<(String, Vec<Ligne>)>) -> Vec<Bloc> {
    groupes.into_iter().filter(|g| !g.1.is_empty()).flat_map(|(titre, l)| if titre.is_empty() { vec![Bloc::Lignes(l)] } else { vec![Bloc::Groupe(titre), Bloc::Lignes(l)] }).collect()
}
fn feuille(nom: &str, icone: char, groupes: Vec<(String, Vec<Ligne>)>, vide: &str) -> Feuille {
    Feuille { nom: t(nom), icone: Some(icone), blocs: ranger(groupes), vide: t(vide) }
}
fn change(nom: &str, detail: String, avant: &str, apres: &str) -> Ligne {
    Ligne::nouvelle(nom, detail).droite(Droite::Change(t(avant), t(apres)))
}
fn souci(nom: &str, s: String) -> Ligne {
    Ligne::nouvelle(nom, s).ton(Ton::Alerte)
}
/// Les services que les réglages de Windows d'un profil coupent ou rallument.
fn services_changes(effets: &[Effet]) -> Vec<Ligne> {
    feuilles_effets(effets, &[Genre::Taches, Genre::Registre]).into_iter().flat_map(|f| f.blocs).filter_map(|b| if let Bloc::Lignes(v) = b { Some(v) } else { None }).flatten().collect()
}
fn dire_raison(s: &str) -> String {
    if let Some(x) = s.strip_prefix("utilisé par ") {
        return tf("utilisé par %1", &[&x]);
    }
    s.strip_suffix(" reste ouvert").map_or_else(|| t(s), |x| tf("%1 reste ouvert", &[&lire(x)]))
}
/// Les feuilles de la fenêtre. `lignes` : ce que le profil va régler ; `change` : le mode change vraiment.
pub fn feuilles_avant(m: Mode, v: &[Choix], l: &Lecture, lignes: &[Avant], effets: &[Effet], change_: bool) -> Vec<Feuille> {
    let du_groupe = |g: &str, en_tache: bool| -> Vec<Ligne> { v.iter().enumerate().filter(|(_, c)| c.groupe == g && c.en_tache == en_tache).map(|(n, c)| c.ligne(n)).collect() };
    let reglages = lignes.iter().map(Ligne::from).collect();
    let mut f = vec![feuille("Réglages", ICONE_REGLAGES, vec![(String::new(), reglages)], "Rien à changer : tout est déjà en place.")];

    let mut ordre: Vec<&'static str> = vec![];
    for c in v.iter().filter(|c| !c.en_tache && !c.pause()) {
        if !ordre.contains(&c.groupe) {
            ordre.push(c.groupe);
        }
    }
    let groupes = ordre.into_iter().map(|g| {
        let mut l = du_groupe(g, false);
        if g == LANCEURS && l.len() > 1 {
            let tous = v.iter().filter(|c| c.groupe == LANCEURS).all(|c| c.coche);
            let mut x = Ligne::nouvelle(t("Fermer tous les lanceurs"), t("Ou choisis-les un par un, juste en dessous.")).droite(Droite::Bascule(Some(tous), t("Fermer tous les lanceurs de jeux"), Action::Mode("tous", json!(!tous))));
            x.hors_compte = true;
            l.insert(0, x);
        }
        (t(g), l)
    }).collect();
    let mut groupes: Vec<(String, Vec<Ligne>)> = groupes;
    if m == Mode::Jeu && v.iter().filter(|c| du_maximum(c)).count() > 1 {
        let tout = v.iter().filter(|c| du_maximum(c)).all(|c| c.coche);
        let mut x = Ligne::nouvelle(t("Fermer le maximum"), t("Tout ce qui est ouvert, icônes près de l'heure comprises. Restent ouverts : ce qui a une fenêtre, le lanceur de ton profil, ton VPN, ton antivirus, et ce qui s'occupe du son, de tes manettes, des ventilateurs ou d'un enregistrement.")).droite(Droite::Bascule(Some(tout), t("Fermer le maximum"), Action::Mode("maximum", json!(!tout))));
        x.hors_compte = true;
        groupes.insert(0, (String::new(), vec![x]));
    }
    f.push(feuille("Applis", ICONE_APPLIS, groupes, "Aucune appli de la liste n'est ouverte."));

    if change_ {
        let relancer = |autres: bool| -> Vec<Ligne> {
            let s = l.suspendu.iter().filter(|s| s.meme_demarrage).flat_map(|s| &s.services).filter(|s| (mot(&s["Type"]) == jeu::AUTRE) == autres);
            s.map(|s| change(&lire(&mot(&s["Affichage"])), mot(&s["Programme"]), "en pause", "en marche")).collect()
        };
        let mut g: Vec<(String, Vec<Ligne>)> = ["Logiciels en arrière-plan", "Ouverts par tes applis", "Mises à jour et petits programmes", "Tes autres programmes", "À rouvrir"].iter().map(|g| (t(g), du_groupe(g, true))).collect();
        if m == Mode::Jeu {
            // Ce qui restera ouvert quoi qu'il arrive : le couper ferait perdre l'image, le son, la souris ou l'accès au jeu.
            let laisses = l.services.iter().filter(|s| s.genre == jeu::AUTRE && !s.raison.is_empty()).map(|s| Ligne::nouvelle(lire(&s.affichage), if s.raison.starts_with("gardé") { s.programme.clone() } else { format!("{}, {}", s.programme, dire_raison(&s.raison)) }));
            g.push((t("Laissés ouverts, utiles en jeu"), laisses.chain(l.autres.iter().filter(|x| x.garde).map(|x| Ligne::nouvelle(lire(&x.nom), x.exe.clone()))).collect()));
        } else {
            g.push((t("Logiciels à relancer"), relancer(true)));
        }
        f.push(feuille("Tâches", ICONE_TACHES, g, if m == Mode::Jeu { "Aucun autre programme n'est ouvert." } else { "Rien à rouvrir ni à relancer." }));

        let changes = services_changes(effets);
        let g = if m == Mode::Bureau {
            vec![(if changes.is_empty() { String::new() } else { t("À relancer") }, relancer(false)), (t("Changés par les réglages du profil"), changes)]
        } else {
            let nom = |s: &jeu::ServiceLanceur| s.affichage.clone();
            let mut g = vec![
                (tf("Lancés pour %1", &[&lire(&l.plan.nom)]), l.plan.demarrer.iter().map(|s| change(&nom(s), String::new(), "arrêté", "en marche")).collect()),
                (t("Autres lanceurs de jeux"), l.plan.arreter.iter().map(|s| change(&nom(s), String::new(), "en marche", "en pause")).collect()),
            ];
            g.extend(GENRES.iter().map(|(_, titre)| (t(titre), du_groupe(titre, false))));
            g.push((t("Changés par les réglages du profil"), changes));
            g.push((t("Laissés en marche"), l.services.iter().filter(|s| s.genre != jeu::AUTRE && !s.raison.is_empty()).map(|s| Ligne::nouvelle(lire(&s.affichage), dire_raison(&s.raison))).collect()));
            g
        };
        f.push(feuille("Services", ICONE_SERVICES, g, if m == Mode::Jeu { "Aucun service à mettre en pause." } else { "Rien à relancer : Windows s'en est déjà chargé." }));
    }
    f.extend(feuilles_effets(effets, if change_ { &[Genre::Services] } else { &[] }));
    f
}

// -------------------------------------------------- Après : ce qui a changé ------

/// La phrase qui commence le compte rendu.
pub fn debut(m: Mode, b: &Bilan) -> String {
    if m == Mode::Jeu {
        let mut memoire = String::new();
        if b.avant > 0.0 {
            let n = |x: f64| if crate::langue::anglais() { format!("{x:.1}") } else { format!("{x:.1}").replace('.', ",") };
            memoire = t(" Mémoire utilisée : {0:N1} Go → {1:N1} Go.").replace("{0:N1}", &n(b.avant)).replace("{1:N1}", &n(b.apres));
        }
        return tf("Mode Jeu activé.%1", &[&memoire]);
    }
    let rate = b.applis.iter().chain(&b.taches).chain(&b.services).any(|f| ["echec", "introuvable", "refus"].contains(&f.resultat.as_str()));
    t(if rate { "Mode Bureautique : presque tout est fait." } else { "Mode Bureautique : tout est en place." })
}
/// `rouvertes` : en jeu, les applis que la Bureautique rouvrira.
fn applis_apres(v: &[Fait], rouvertes: &[String]) -> Vec<(String, Vec<Ligne>)> {
    let mut g: Vec<(&str, Vec<Ligne>)> = ["À vérifier", "Rouvertes", "Fermées, et rouvertes en Bureautique", "Fermées", "Laissées ouvertes", "Laissées fermées"].iter().map(|n| (*n, vec![])).collect();
    for a in v {
        let place = if a.mo > 0 { dire_mo(a.mo) } else { String::new() };
        let nom = lire(&a.nom);
        let (n, l) = match a.resultat.as_str() {
            "refus" | "echec" | "introuvable" => (0, souci(&nom, lire(&a.detail))),
            "revenue" => (0, souci(&nom, t("Fermé, puis relancé tout seul."))),
            "rouverte" => (1, change(&nom, String::new(), "fermé", "ouvert")),
            "fermee" | "forcee" => {
                let mut d = vec![place];
                if a.resultat == "forcee" {
                    d.push(t("arrêté de force"));
                }
                d.retain(|s| !s.is_empty());
                (if rouvertes.contains(&a.nom) { 2 } else { 3 }, change(&nom, d.join(", "), "ouvert", "fermé"))
            }
            "gardee" | "dejaouverte" => (4, Ligne::nouvelle(nom, place)),
            "laissee" => (5, Ligne::nouvelle(nom, "")),
            _ => continue,
        };
        g[n].1.push(l);
    }
    g.into_iter().map(|(n, l)| (t(n), l)).collect()
}
/// D'abord les logiciels en arrière-plan (des services), puis les programmes.
fn taches_apres(b: &Bilan, rouvertes: &[String]) -> Vec<(String, Vec<Ligne>)> {
    let mut v = vec![];
    for s in b.services.iter().filter(|s| s.genre == jeu::AUTRE) {
        let mut d = vec![s.programme.clone(), if s.mo > 0 { dire_mo(s.mo) } else { String::new() }];
        d.retain(|s| !s.is_empty());
        let (d, nom) = (d.join(", "), lire(&s.affichage));
        v.push(match s.resultat.as_str() {
            "pause" => change(&nom, d, "ouvert", "fermé"),
            "relance" => change(&nom, d, "fermé", "ouvert"),
            "plustard" => Ligne::nouvelle(nom, t("Windows le relancera au besoin.")),
            "echec" => souci(&nom, t("Pas relancé. Un redémarrage du PC règle ça.")),
            "refus" => souci(&nom, lire(&s.detail)),
            "revenu" => souci(&nom, t("Fermé, puis relancé tout seul.")),
            "reste" => souci(&nom, t("Ne s'est pas fermé.")),
            _ => continue,
        });
    }
    let mut g = vec![(t("Logiciels en arrière-plan"), v)];
    g.extend(applis_apres(&b.taches, rouvertes));
    g
}
fn services_apres(b: Option<&Bilan>, lanceurs: &[Avant], changes: Vec<Ligne>) -> Vec<(String, Vec<Ligne>)> {
    let (soucis, bien): (Vec<&Avant>, Vec<&Avant>) = lanceurs.iter().partition(|l| !l.souci.is_empty());
    let en_ligne = |v: Vec<&Avant>| v.into_iter().map(Ligne::from).collect::<Vec<_>>();
    const TITRES: [&str; 8] = ["À vérifier", "Lanceurs de jeux", "Changés par les réglages du profil", "Relancés", "Services Windows en pause", "Mises à jour en pause", "Restés en marche", "Windows les relancera au besoin"];
    let mut g: Vec<Vec<Ligne>> = vec![en_ligne(soucis), en_ligne(bien), changes, vec![], vec![], vec![], vec![], vec![]];
    for s in b.iter().flat_map(|b| &b.services).filter(|s| s.genre != jeu::AUTRE) {
        let nom = lire(&s.affichage);
        let (n, l) = match s.resultat.as_str() {
            "refus" => (0, souci(&nom, lire(&s.detail))),
            "echec" => (0, souci(&nom, t("Pas relancé. Un redémarrage du PC règle ça."))),
            "demarre" => (1, change(&nom, String::new(), "arrêté", "en marche")),
            "pause" => (if s.genre == jeu::WINDOWS { 4 } else if s.genre == jeu::MAJ { 5 } else { 1 }, change(&nom, String::new(), "en marche", "en pause")),
            "relance" => (3, change(&nom, String::new(), "en pause", "en marche")),
            "plustard" => (7, Ligne::nouvelle(nom, "")),
            "revenu" => (6, Ligne::nouvelle(nom, t("Arrêté, puis relancé par Windows."))),
            "reste" => (6, Ligne::nouvelle(nom, t("Ne s'est pas arrêté."))),
            _ => continue,
        };
        g[n].push(l);
    }
    TITRES.iter().zip(g).map(|(n, l)| (t(n), l)).collect()
}
/// Les feuilles de la fenêtre avant → après. Vide si les lignes seules suffisent. `b` : ce qui a été fermé et rouvert, si le mode a changé ; `lanceurs` : les services de lanceurs changés par le profil lui-même.
pub fn feuilles_apres(b: Option<&Bilan>, lignes: &[Avant], lanceurs: &[Avant], effets: &[Effet], rouvertes: &[String]) -> Vec<Feuille> {
    let changes = services_changes(effets);
    let details = feuilles_effets(effets, &[Genre::Services]);
    if b.is_none() && lanceurs.is_empty() && changes.is_empty() && details.is_empty() {
        return vec![];
    }
    let mut f = vec![feuille("Réglages", ICONE_REGLAGES, vec![(String::new(), lignes.iter().map(Ligne::from).collect())], "Rien à changer : tout était déjà en place.")];
    if let Some(b) = b {
        f.push(feuille("Applis", ICONE_APPLIS, applis_apres(&b.applis, rouvertes), "Rien à fermer ni à rouvrir."));
        f.push(feuille("Tâches", ICONE_TACHES, taches_apres(b, rouvertes), "Rien à fermer ni à rouvrir."));
    }
    if b.is_some() || !lanceurs.is_empty() || !changes.is_empty() {
        f.push(feuille("Services", ICONE_SERVICES, services_apres(b, lanceurs, changes), "Rien à changer."));
    }
    f.extend(details);
    f
}

/// Les seuls réglages : le compte rendu d'un profil appliqué tout seul.
pub fn feuille_seule(lignes: &[Avant]) -> Vec<Feuille> {
    vec![feuille("Réglages", ICONE_REGLAGES, vec![(String::new(), lignes.iter().map(Ligne::from).collect())], "Rien à changer : tout était déjà en place.")]
}

// ----------------------------------------------------- Le dernier passage ------

/// Garde ce compte rendu, dans la forme que lit aussi la 1.11.3.
pub fn garder_dernier(d: &Dossier, titre: &str, texte: &str, f: &[Feuille]) {
    let onglets: Vec<Value> = f.iter().map(|f| {
        let mut l = vec![];
        for b in &f.blocs {
            match b {
                Bloc::Groupe(s) => l.push(json!({ "Groupe": s })),
                Bloc::Lignes(v) => l.extend(v.iter().map(|x| {
                    let mut o = json!({ "Nom": x.titre });
                    let mut poser = |k: &str, s: &str| {
                        if !s.is_empty() {
                            o[k] = json!(s);
                        }
                    };
                    poser(if x.ton == Ton::Alerte { "Souci" } else { "Detail" }, &x.detail);
                    if !x.note.is_empty() {
                        poser("Souci", &x.note);
                    }
                    for d in &x.droite {
                        if let Droite::Change(a, b) = d {
                            poser("Avant", a);
                            poser("Apres", b);
                        }
                    }
                    o
                })),
                _ => {}
            }
        }
        json!({ "Nom": f.nom, "Icone": f.icone.map(String::from).unwrap_or_default(), "Lignes": l, "Vide": f.vide })
    }).collect();
    let langue = if crate::langue::anglais() { "en" } else { "fr" };
    let _ = d.ecrire(DERNIER, &json!({ "Date": date_ici(), "Langue": langue, "Titre": titre, "Texte": texte, "Onglets": onglets }));
}
/// Le dernier changement de mode : son titre, son texte, ses feuilles. Rien s'il est illisible.
pub fn dernier(d: &Dossier) -> Option<(String, String, Vec<Feuille>)> {
    let v = d.lire(DERNIER);
    let quand = secondes(&mot(&v["Date"]))?;
    let langue = mot(&v["Langue"]);
    let mut texte = td("Le {0:dd/MM/yyyy à HH:mm}. {1}", quand).replace("{1}", &lire(&mot(&v["Texte"]))).trim().to_string();
    if !langue.is_empty() && langue != "fr" && !crate::langue::anglais() {
        texte += &t(" Ce compte rendu est resté dans la langue choisie ce jour-là."); // seul le français se retraduit
    }
    let f = liste(&v["Onglets"]).into_iter().map(|o| {
        let mut groupes: Vec<(String, Vec<Ligne>)> = vec![(String::new(), vec![])];
        for l in liste(&o["Lignes"]) {
            let g = mot(&l["Groupe"]);
            if !g.is_empty() {
                groupes.push((lire(&g), vec![]));
                continue;
            }
            let (detail, s, apres) = (lire(&mot(&l["Detail"])), lire(&mot(&l["Souci"])), mot(&l["Apres"]));
            let mut x = Ligne::nouvelle(lire(&mot(&l["Nom"])), detail.clone());
            if !s.is_empty() {
                x = if detail.is_empty() { Ligne { detail: s, ..x }.ton(Ton::Alerte) } else { x.note(s, Ton::Alerte) };
            }
            if !apres.is_empty() {
                x = x.droite(Droite::Change(lire(&mot(&l["Avant"])), lire(&apres)));
            }
            if let Some(g) = groupes.last_mut() {
                g.1.push(x);
            }
        }
        Feuille { nom: lire(&mot(&o["Nom"])), icone: mot(&o["Icone"]).chars().next(), blocs: ranger(groupes), vide: lire(&mot(&o["Vide"])) }
    }).collect();
    Some((lire(&mot(&v["Titre"])), texte, f))
}

// ------------------------------------------------------------ Les lanceurs ------

/// Un lanceur ouvert, dans la fenêtre « Fermer les lanceurs de jeux ».
#[derive(Clone, Debug, PartialEq)]
pub struct Lanceur {
    pub nom: String,
    pub mo: i64,
    pub coche: bool,
    pub en_jeu: bool,
}
pub fn lanceurs(config: &Value) -> Vec<Lanceur> {
    let steam = jeu::jeu_steam();
    jeu::ouvertes(config, &jeu::programmes()).into_iter().filter(|a| !a.lanceur.is_empty()).map(|a| Lanceur { en_jeu: a.lanceur == "Steam" && steam, coche: !(a.lanceur == "Steam" && steam), nom: a.nom, mo: a.mo }).collect()
}
impl Lanceur {
    pub fn ligne(&self, n: usize) -> Ligne {
        let note = if self.en_jeu { t("Un jeu ou un outil Steam est ouvert.") } else { String::new() };
        let nom = lire(&self.nom);
        Ligne::nouvelle(nom.clone(), format!("{}. {note}", dire_mo(self.mo)).trim()).droite(Droite::Bascule(Some(self.coche), tf("Fermer %1", &[&nom]), Action::Mode("lanceur", json!(n))))
    }
}
/// Ce qui est dit après les avoir fermés.
pub fn lanceurs_fermes(b: &Bilan) -> String {
    let (fermes, restes): (Vec<&Fait>, Vec<&Fait>) = b.applis.iter().partition(|f| f.resultat == "fermee" || f.resultat == "forcee");
    let mo: i64 = fermes.iter().map(|f| f.mo).sum();
    let mut s = match fermes.as_slice() {
        [] => String::new(),
        [x] => tf("%1 est fermé", &[&lire(&x.nom)]),
        v => tf("%1 lanceurs fermés", &[&v.len()]),
    };
    if !s.is_empty() {
        if mo > 0 {
            s += &tf(", environ %1 de mémoire libérés", &[&dire_mo(mo)]);
        }
        s += ".";
    }
    if !restes.is_empty() {
        s += &tf(" Resté ouvert : %1.", &[&restes.iter().map(|f| lire(&f.nom)).collect::<Vec<_>>().join(", ")]);
    }
    s.trim().into()
}

#[cfg(test)]
mod essais {
    use super::*;
    fn ouverte(nom: &str, lanceur: &str, config: Value) -> Ouverte {
        Ouverte { nom: nom.into(), lanceur: lanceur.into(), mo: 100, config, ..Default::default() }
    }
    fn lecture() -> Lecture {
        let s = |nom: &str, genre: &str, appli: &str, raison: &str| Concerne { nom: nom.into(), modele: nom.into(), affichage: nom.into(), genre: genre.into(), appli: appli.into(), raison: raison.into(), ..Default::default() };
        Lecture {
            ouvertes: vec![ouverte("Brave", "", json!({})), ouverte("Claude", "", json!({ "Garder": true })), ouverte("Petit", "", json!({ "Relancer": false })), ouverte("Steam", "Steam", json!({})), ouverte("Epic", "Epic", json!({}))],
            autres: vec![Autre { cle: "node.exe (Brave)".into(), nom: "Node".into(), exe: "node.exe".into(), parent: "Brave".into(), ids: vec![(1, 1), (2, 2)], ..Default::default() }, Autre { cle: "Seul.exe".into(), nom: "Seul".into(), exe: "Seul.exe".into(), fenetre: true, ..Default::default() }, Autre { nom: "Pilote".into(), garde: true, ..Default::default() }],
            services: vec![s("ClaudeSvc", jeu::AUTRE, "Claude", ""), s("SysMain", jeu::WINDOWS, "", ""), s("wuauserv", jeu::MAJ, "", ""), s("BITS", jeu::MAJ, "", "utilisé par X")],
            ..Default::default()
        }
    }
    fn dire(v: &[Choix]) -> String {
        v.iter().map(|c| format!("{}{}", c.nom, if c.coche { "+" } else { "-" })).collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn choix_en_jeu() {
        crate::langue::forcer(None);
        let l = lecture();
        let p = json!({ "Nom": "Jeu", "Lanceur": "", "Applis": {}, "Taches": {}, "Services": {} });
        let mut v = choix(Mode::Jeu, &p, &l);
        assert_eq!(dire(&v), "Brave+ Claude- Petit+ Steam- Epic- ClaudeSvc- Node+ Seul-");
        // Ce qui dépend d'une appli la suit, sauf ce qu'on a réglé soi-même.
        toucher(&mut v, 0, false);
        toucher(&mut v, 1, true);
        assert_eq!(dire(&v), "Brave- Claude+ Petit+ Steam- Epic- ClaudeSvc+ Node- Seul-");
        toucher(&mut v, 5, false);
        toucher(&mut v, 6, true);
        toucher(&mut v, 0, true);
        toucher(&mut v, 0, false);
        toucher_lanceurs(&mut v, true);
        assert_eq!(dire(&v), "Brave- Claude+ Petit+ Steam+ Epic+ ClaudeSvc- Node+ Seul-");
        v.extend(pauses(&p, &l));
        assert_eq!(dire(&v[8..]), "SysMain+ wuauserv+");
        toucher(&mut v, 8, false);
        let mut q = p.clone();
        assert!(retenir(&mut q, &v));
        assert_eq!(q["Applis"], json!({ "Brave": "Garder", "Claude": "Fermer", "Steam": "Fermer", "Epic": "Fermer" }));
        assert_eq!((&q["Taches"], &q["Services"]), (&json!({ "node.exe (Brave)": "Fermer" }), &json!({ "ClaudeSvc": "ClaudeSvc", "SysMain": "SysMain" })));
        assert_eq!(demande(&q, &v), json!({ "Fermer": ["Claude", "Petit", "Steam", "Epic"], "Taches": ["node.exe (Brave)"], "Laisser": ["ClaudeSvc", "SysMain"], "Lanceur": "" }));
        // Relus la fois d'après : les mêmes.
        let mut w = choix(Mode::Jeu, &q, &l);
        w.extend(pauses(&q, &l));
        assert_eq!(dire(&w), dire(&v));
        assert!(!retenir(&mut q, &w));
    }
    #[test]
    fn icones_et_maximum() {
        crate::langue::forcer(None);
        let mut l = lecture();
        let un = |nom: &str, utile: &'static str, fenetre: bool| Autre { cle: format!("{nom}.exe"), nom: nom.into(), icone: true, utile, fenetre, ..Default::default() };
        l.autres.extend([un("Inconnu", "", false), un("Manette", "Il s'occupe d'une manette, du clavier ou de la souris.", false), un("Ecrit", "", true)]);
        l.ouvertes.push(Ouverte { nom: "Roblox".into(), fenetre: true, config: json!({ "Fenetre": true, "Relancer": false }), ..Default::default() });
        let p = json!({ "Nom": "Steam", "Lanceur": "Steam", "Applis": {}, "Taches": {}, "Services": {} });
        let mut v = choix(Mode::Jeu, &p, &l);
        assert_eq!(dire(&v), "Brave+ Claude- Petit+ Steam- Epic+ Roblox- ClaudeSvc- Node+ Seul- Inconnu+ Manette- Ecrit-");
        toucher_maximum(&mut v, true);
        assert_eq!(dire(&v), "Brave+ Claude+ Petit+ Steam- Epic+ Roblox- ClaudeSvc+ Node+ Seul- Inconnu+ Manette- Ecrit-", "ni le lanceur du profil, ni la partie, ni une fenêtre, ni la manette");
        let mut q = p.clone();
        assert!(retenir(&mut q, &v));
        assert_eq!((&q["Applis"], &q["Taches"]), (&json!({ "Claude": "Fermer" }), &json!({})));
        // Au passage suivant, l'interrupteur est déjà mis : le couper ramène les habitudes.
        let mut w = choix(Mode::Jeu, &q, &l);
        toucher_maximum(&mut w, false);
        assert_eq!(dire(&w), "Brave+ Claude- Petit+ Steam- Epic+ Roblox- ClaudeSvc- Node+ Seul- Inconnu+ Manette- Ecrit-");
        // Une fenêtre ouverte, ou une prise en main à distance : jamais par cet interrupteur.
        let mut f = lecture();
        f.ouvertes.iter_mut().filter(|a| a.nom == "Claude").for_each(|a| a.fenetre = true);
        f.ouvertes.push(Ouverte { nom: "AnyDesk".into(), config: json!({ "Garder": true, "Prudence": true }), ..Default::default() });
        let mut w = choix(Mode::Jeu, &p, &f);
        toucher_maximum(&mut w, true);
        assert!(dire(&w).contains("Claude-") && dire(&w).contains("AnyDesk-"), "{}", dire(&w));
        toucher_maximum(&mut v, false);
        assert_eq!(dire(&v), "Brave+ Claude- Petit+ Steam- Epic+ Roblox- ClaudeSvc- Node+ Seul- Inconnu+ Manette- Ecrit-");
        let f = feuilles_avant(Mode::Jeu, &v, &l, &[], &[], true);
        assert!(f[1].blocs.iter().any(|b| matches!(b, Bloc::Groupe(g) if g == ICONES)) && f[1].compte().0 == 7, "{:?}", f[1].compte());
    }
    #[test]
    fn choix_selon_le_lanceur() {
        crate::langue::forcer(None);
        let mut l = lecture();
        let p = json!({ "Nom": "Steam", "Lanceur": "Steam" });
        assert!(dire(&choix(Mode::Jeu, &p, &l)).contains("Steam- Epic+"));
        // Un jeu Steam tourne : jamais fermé, même si le profil le demande.
        l.steam = true;
        assert!(dire(&choix(Mode::Jeu, &json!({ "Applis": { "Steam": "Fermer" } }), &l)).contains("Steam-"));
        l.suspendu = Some(Suspendu { applis: vec![json!({ "Nom": "Brave" }), json!({ "Nom": "Discord" }), json!({ "Nom": "Node", "Tache": true, "Cle": "node.exe" })], ..Default::default() });
        let v = choix(Mode::Bureau, &json!({ "Taches": { "node.exe": "Laisser" } }), &l);
        assert_eq!(dire(&v), "Discord+ Node- Steam- Epic+");
        assert_eq!((noms(&v, Sens::Rouvrir), noms(&v, Sens::Fermer)), (vec!["Discord".to_string()], vec!["Epic".to_string()]));
    }
    #[test]
    fn compte_rendu() {
        crate::langue::forcer(None);
        let f = |nom: &str, r: &str, genre: &str| Fait { nom: nom.into(), affichage: nom.into(), resultat: r.into(), genre: genre.into(), mo: 5, detail: if r == "refus" { "Refusé.".into() } else { String::new() }, ..Default::default() };
        let b = Bilan { applis: vec![f("Brave", "fermee", ""), f("Edge", "forcee", ""), f("Word", "refus", "")], taches: vec![], services: vec![f("SysMain", "pause", jeu::WINDOWS), f("Nord", "pause", jeu::AUTRE)], avant: 12.0, apres: 8.5, ..Default::default() };
        assert_eq!(debut(Mode::Jeu, &b), "Mode Jeu activé. Mémoire utilisée : 12,0 Go → 8,5 Go.");
        assert_eq!(debut(Mode::Bureau, &b), "Mode Bureautique : presque tout est fait.");
        let v = feuilles_apres(Some(&b), &[], &[], &[], &["Brave".into()]);
        assert_eq!(v.iter().map(|f| format!("{} {}", f.nom, f.compte().0)).collect::<Vec<_>>().join(", "), "Réglages 0, Applis 3, Tâches 1, Services 1");
        assert!(feuilles_apres(None, &[], &[], &[], &[]).is_empty());
        // Gardé, puis relu : la même fenêtre.
        let d = Dossier(std::env::temp_dir().join(format!("opti-dernier-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("x").parent().unwrap()).unwrap();
        garder_dernier(&d, "Profil", "Mode Jeu activé.", &v);
        let (titre, texte, w) = dernier(&d).unwrap();
        assert!(titre == "Profil" && texte.starts_with("Le ") && texte.ends_with(". Mode Jeu activé.") && w == v, "{w:?}\n{v:?}");
        std::fs::remove_dir_all(&d.0).unwrap();
        assert_eq!(lanceurs_fermes(&b), "2 lanceurs fermés, environ 10 Mo de mémoire libérés. Resté ouvert : Word.");
    }
}
