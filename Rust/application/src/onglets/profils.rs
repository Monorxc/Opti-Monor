//! Onglet Profils : ce que chaque profil règle, un profil à la fois, le partage par un code, et le profil de chaque jeu. Même contenu que Profils.ps1, Partage.ps1 et Automatique.ps1.
use super::*;
use crate::affichage::format_taille;
use crate::batteries;
use crate::choix::{poser_valeur, Changement, Ligne as Avant, Partie as Quoi, Valeur};
use crate::donnees::{date_ici, liste, mot, secondes, vrai, Mode};
use crate::energie::{self, Alimentation, DUREES, MODES};
use crate::jeux::{self, Jeux, Presents};
use crate::langue::{lire, td};
use crate::moteur::{dire_etat, Reglages};
use crate::partage::{self, NOM_MAXI};
use crate::profil::{comparer, lire_pc, Pc};
use serde_json::json;
use std::time::{Duration, Instant};

pub const TEXTES: &[(&str, &str)] = &[
    ("Profil", "Profile"),
    ("Tes profils", "Your profiles"),
    ("Nom du profil", "Profile name"),
    ("Le profil « %1 » n'a pas encore été lu en entier. Réessaie dans un instant.", "The profile \"%1\" has not been fully read yet. Try again in a moment."),
    ("Lecture de ton PC...", "Reading your PC..."),
    ("Ferme : %1.", "Closes: %1."),
    ("Garde ouvert : %1.", "Keeps open: %1."),
    ("Rouvre : %1.", "Reopens: %1."),
    ("Laisse fermé : %1.", "Keeps closed: %1."),
    ("Fréquence, %1", "Refresh rate, %1"),
    ("Profil « %1 » : changement en cours...", "Profile \"%1\": change in progress..."),
    ("Services Windows en pause", "Windows services paused"),
    ("Mises à jour en pause", "Updates paused"),
    (" (native)", " (native)"),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];
const CHAMP: &str = "nom-profil";

#[derive(Default)]
pub struct Ici {
    /// Le mode choisi sur la piste, tant que le profil affiché reste celui-ci.
    mode: Option<(Mode, String)>,
    /// Le champ du nom est ouvert : pour renommer, ou pour créer.
    renomme: Option<bool>,
    /// Le profil du PC vient de changer, mais pas encore le PC.
    modifie: String,
    presents: Option<Presents>,
    jeux: Jeux,
    recherche: bool,
    cherches: Option<Instant>,
    recu: Option<Value>,
}

fn a_faire(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(Page::Profils, quoi, v)
}
/// Un choix de menu : ce qu'il règle dans le profil, et sa valeur.
fn regler(partie: &str, id: &str, titre: &str, v: Value) -> Action {
    a_faire("regler", json!([partie, id, titre, v]))
}
fn partie_de(s: &str) -> Option<Quoi> {
    Some(match s {
        "Souris" => Quoi::Souris,
        "Dpi" => Quoi::Dpi,
        "Alimentation" => Quoi::Alimentation,
        "Hdr" => Quoi::Hdr,
        "Resolution" => Quoi::Resolution,
        "Frequence" => Quoi::Frequence,
        _ => return None,
    })
}
fn dire_date(d: &Value) -> String {
    let d = mot(d);
    if d.is_empty() {
        return t("Profil de départ, à personnaliser");
    }
    secondes(&d).map_or_else(|| t("Enregistré"), |s| td("Enregistré le {0:dd/MM/yyyy à HH:mm}", s))
}
/// Les choix d'applis, de tâches et de services faits en changeant de mode.
fn dire_applis(p: &Value) -> String {
    let mut v = vec![];
    let ranges = |mut n: Vec<String>| {
        n.sort_by_key(|x| x.to_lowercase());
        n.join(", ")
    };
    for (choix, phrase) in [("Fermer", "Ferme : %1."), ("Garder", "Garde ouvert : %1."), ("Rouvrir", "Rouvre : %1."), ("Laisser", "Laisse fermé : %1.")] {
        let noms: Vec<String> = ["Applis", "Taches"].iter().filter_map(|k| p[*k].as_object()).flatten().filter(|x| mot(x.1) == choix).map(|x| lire(x.0)).collect();
        if !noms.is_empty() {
            v.push(tf(phrase, &[&ranges(noms)]));
        }
    }
    let services: Vec<String> = p["Services"].as_object().into_iter().flatten().map(|x| lire(&mot(x.1))).collect();
    if !services.is_empty() {
        v.push(tf("Laisse en marche : %1.", &[&ranges(services)]));
    }
    v.join(" ")
}

impl Ici {
    fn mode(&self, e: &Etat) -> Mode {
        self.mode.as_ref().filter(|m| m.1 == mot(&e.profil_vu()["Id"])).map_or_else(|| e.mode_vu(), |m| m.0)
    }
    fn id(&self, e: &Etat) -> String {
        mot(&e.profil_montre(self.mode(e))["Id"])
    }
    fn nom(&self, e: &Etat) -> String {
        lire(&mot(&e.profil_montre(self.mode(e))["Nom"]))
    }

    fn lignes(&self, e: &Etat, p: &Value, m: Mode) -> Vec<Ligne> {
        let libre = e.libre();
        let suffixe = tf("profil %1", &[&m.nom()]);
        let menu = |nom: String, v: Vec<Choix>, large: f32| Droite::Menu(format!("{nom}, {suffixe}"), v, large, libre);
        let hz = |quoi: &str, id: &str, titre: &str, possibles: Vec<i64>, voulue: i64| -> Vec<Choix> {
            let mut l = vec![Choix::nouveau(t("Ne pas changer"), voulue == 0, regler(quoi, id, titre, Value::Null))];
            let autre = Some(voulue).filter(|v| *v != 0 && !possibles.contains(v));
            l.extend(autre.into_iter().chain(possibles).map(|f| Choix::nouveau(format!("{f} Hz"), f == voulue, regler(quoi, id, titre, json!(f)))));
            l
        };
        let mut v = vec![];

        // La souris.
        let s = e.souris.modele();
        let (voulue, dpi) = (p["Souris"]["Frequence"].as_i64().unwrap_or(0), p["Souris"]["Dpi"].as_i64().unwrap_or(0));
        let mut l = Ligne::nouvelle(t("Souris"), s.map_or_else(|| t("Souris Logitech non détectée"), |s| s.nom.clone())).droite(menu(t("Fréquence de la souris"), hz("Souris", "", "", s.map(|s| s.frequences.clone()).unwrap_or_default(), voulue), 170.0));
        let ici = s.map_or(0, |s| s.dpi);
        if dpi > 0 || ici > 0 {
            let possibles = s.map_or_else(|| vec![dpi], |s| s.choix_dpi(&[dpi, ici]));
            let mut c = vec![Choix::nouveau(t("DPI : ne pas changer"), dpi == 0, regler("Dpi", "", "", Value::Null))];
            c.extend(possibles.into_iter().filter(|d| *d > 0).map(|d| Choix::nouveau(format!("{d} DPI"), d == dpi, regler("Dpi", "", "", json!(d)))));
            l = l.droite(menu(t("DPI de la souris"), c, 190.0));
        }
        v.push(l);

        // Les écrans branchés, puis ceux que le profil retient mais qui ne le sont pas.
        let retenus = liste(&p["Ecrans"]["Liste"]);
        let absents = retenus.iter().filter(|r| e.ecran(&mot(&r["Id"])).is_none()).map(|r| mot(&r["Id"]));
        for id in e.ecrans.iter().map(|x| x.id.clone()).chain(absents) {
            let (x, r) = (e.ecran(&id), retenus.iter().find(|r| mot(&r["Id"]) == id).copied().unwrap_or(&Value::Null));
            let retenu = mot(&r["Titre"]);
            let (titre, detail) = x.map_or_else(|| e.eteints.iter().find(|x| x.id == id).map_or_else(|| (t("Écran débranché"), tf("« %1 » quand il était branché", &[&retenu])), |x| (t("Écran éteint"), x.nom.clone())), |x| (x.titre.clone(), x.nom.clone()));
            let garde = x.map_or(retenu, |x| x.titre.clone());
            let taille = if vrai(&r["Resolution"]) { mot(&r["Resolution"]) } else { String::new() };
            let mut c = vec![Choix::nouveau(t("Résolution inchangée"), taille.is_empty(), regler("Resolution", &id, &garde, Value::Null))];
            let tailles = x.map_or_else(|| Some(taille.clone()).filter(|t| !t.is_empty()).into_iter().map(|t| (t.clone(), format_taille(&t))).collect(), |x| x.options(&taille));
            c.extend(tailles.into_iter().map(|(cle, texte)| Choix::nouveau(texte, cle == taille, regler("Resolution", &id, &garde, json!(cle)))));
            let f = r["Frequence"].as_i64().unwrap_or(0);
            let possibles = x.map(|x| Some(taille.as_str()).filter(|t| !t.is_empty()).and_then(|t| x.frequences_a(t)).filter(|f| !f.is_empty()).unwrap_or(&x.frequences).iter().map(|f| *f as i64).collect()).unwrap_or_default();
            let mut l = Ligne::nouvelle(titre.clone(), detail)
                .droite(menu(tf("%1, résolution", &[&titre]), c, 200.0))
                .droite(menu(tf("Fréquence, %1", &[&titre]), hz("Frequence", &id, &garde, possibles, f), 150.0));
            if x.map_or(!r["Hdr"].is_null(), |x| x.hdr_possible) {
                let h = r["Hdr"].as_bool();
                let c = [("HDR : ne pas changer", None), ("HDR activé", Some(true)), ("HDR désactivé", Some(false))];
                l = l.droite(menu(format!("HDR, {titre}"), c.into_iter().map(|(s, x)| Choix::nouveau(t(s), h == x, regler("Hdr", &id, &garde, json!(x)))).collect(), 190.0));
            }
            v.push(l);
        }

        // L'alimentation.
        let portable = e.lu::<Alimentation>().is_some_and(|a| a.portable);
        let mut l = Ligne::nouvelle(t("Alimentation"), t("Délai avant d'éteindre l'écran, puis avant la mise en veille."));
        for (cle, rien, debut) in [("Ecran", "Écran : ne pas changer", "Écran : "), ("Veille", "Veille : ne pas changer", "Veille : "), ("Mode", "Mode : ne pas changer", "Mode : ")] {
            let ici = mot(&p["Alimentation"][cle]);
            let mut valeurs: Vec<String> = if cle == "Mode" {
                // Le dernier n'existe que sur certains PC : montré s'il est choisi, jamais proposé.
                MODES.iter().enumerate().filter(|(n, m)| *n < 3 || m.0 == ici).map(|x| x.1.0.to_string()).collect()
            } else {
                DUREES.iter().map(|d| if portable { format!("{d},{d}") } else { d.to_string() }).collect()
            };
            if !ici.is_empty() && !valeurs.contains(&ici) {
                valeurs.insert(0, ici.clone());
            }
            let mut c = vec![Choix::nouveau(t(rien), ici.is_empty(), regler("Alimentation", cle, "", Value::Null))];
            c.extend(valeurs.into_iter().map(|x| Choix::nouveau(format!("{}{}", t(debut), energie::dire(cle, &x)), x == ici, regler("Alimentation", cle, "", json!(x)))));
            l = l.droite(menu(energie::nom(cle), c, 200.0));
        }
        v.push(l);

        // Le lanceur de jeux : ceux qui sont sur ce PC, et celui que le profil a déjà.
        let lanceurs = liste(&e.config["Lanceurs"]);
        if m == Mode::Jeu && !lanceurs.is_empty() {
            let ici = mot(&p["Lanceur"]);
            let present = |id: &str| id == ici || self.presents.as_ref().is_some_and(|p| p.0.contains(id));
            let mut c = vec![Choix::nouveau(t("Tous les lanceurs"), ici.is_empty(), regler("Lanceur", "", "", json!("")))];
            c.extend(lanceurs.iter().map(|l| (mot(&l["Id"]), mot(&l["Nom"]))).filter(|l| present(&l.0)).map(|(id, nom)| Choix::nouveau(lire(&nom), id == ici, regler("Lanceur", "", "", json!(id)))));
            v.push(Ligne::nouvelle(t("Lanceur de jeux"), t(if ici.is_empty() { "Aucun service de lanceur n'est arrêté." } else { "Les services des autres lanceurs sont arrêtés." })).droite(menu(t("Lanceur de jeux"), c, 220.0)));
        }
        let applis = dire_applis(p);
        if !applis.is_empty() {
            v.push(Ligne::nouvelle(t("Applis et tâches"), applis));
        }

        // Les réglages de Windows, tous ensemble.
        let etats = p["Reglages"]["Etats"].as_object().map_or(0, |o| o.len());
        let inclus = etats > 0 && vrai(&p["Reglages"]["Inclus"]);
        let mut c = vec![Choix::nouveau(t("Ne pas changer"), !inclus, regler("Inclus", "", "", json!(false)))];
        if etats > 0 {
            c.push(Choix::nouveau(if etats > 1 { tf("Les %1 enregistrés", &[&etats]) } else { t("Celui enregistré") }, inclus, regler("Inclus", "", "", json!(true))));
        }
        let detail = if etats == 0 {
            t("Choisis-les dans l'onglet Réglages, puis « Enregistrer mes réglages actuels ».")
        } else if !inclus {
            String::new()
        } else {
            let ecarts: Vec<String> = e.lu::<Reglages>().map(|r| r.catalogue.tous().filter_map(|x| {
                let voulu = mot(&p["Reglages"]["Etats"][&x.id]);
                (x.profil() && !voulu.is_empty() && r.lu(&x.id).net() && r.lu(&x.id).cle() != voulu).then(|| format!("{} {}", x.nom_affiche(), dire_etat(&voulu)))
            }).collect()).unwrap_or_default();
            if ecarts.is_empty() { t("Identiques à l'état actuel.") } else { tf("Changera : %1.", &[&ecarts.join(", ")]) }
        };
        let nom = format!("{}, {suffixe}", t("Réglages Windows"));
        v.push(Ligne::nouvelle(t("Réglages Windows"), detail).droite(Droite::Menu(nom, c, 200.0, libre && etats > 0)));
        v
    }

    fn automatique(&self, e: &Etat) -> Vec<Ligne> {
        let n = self.jeux.nombre();
        let combien = if n > 0 {
            tf("%1 jeux trouvés. Fortnite, Steam et Riot Games appellent le profil fait pour eux ; les autres, le profil Jeu choisi.", &[&n])
        } else {
            t(if self.recherche { "Recherche des jeux installés..." } else { "Aucun jeu trouvé pour l'instant." })
        };
        let detail = t("Quand un jeu s'ouvre, son profil s'applique : souris, écrans, alimentation et réglages Windows. Quand il se ferme, ton profil Bureautique revient. Les applis et les services ne bougent pas : pour ça, passe en mode Jeu.");
        let actif = e.logos.oui("Jeux");
        let mut v = vec![
            Ligne::nouvelle(t("Changer de profil tout seul"), detail).droite(Droite::Bascule(Some(actif), t("Changer de profil tout seul au lancement d'un jeu"), a_faire("auto", !actif))).si(e.libre()),
            Ligne::nouvelle(t("Le profil de chaque jeu"), combien).bouton(B::simple(t("Choisir"), a_faire("jeux", Value::Null)).nom(t("Le profil de chaque jeu"))),
        ];
        if let Some((nom, profil, rate)) = &e.situation.partie {
            v.push(Ligne::nouvelle(
                t("En ce moment"),
                if *rate {
                    tf("%1 est fermé, mais tout n'est pas encore remis : nouvel essai dans une minute ou deux.", &[nom])
                } else {
                    tf("%1 est ouvert : profil « %2 » en place depuis %3.", &[nom, &lire(profil), &e.situation.depuis])
                },
            ));
        }
        v
    }
    fn fiche_jeux(&self, c: &mut Ctx) {
        let p = &c.e.profils;
        let mut options = vec![(String::new(), t("Profil Jeu choisi"))];
        options.extend(p.du_mode(Mode::Jeu).into_iter().map(|(id, nom)| (id, tf("Profil « %1 »", &[&lire(&nom)]))));
        options.push(("aucun".into(), t("Ne rien changer")));
        let mut jeux: Vec<&jeux::Jeu> = self.jeux.trouves.iter().collect();
        jeux.sort_by_key(|j| (j.lanceur == "aucun", j.nom.to_lowercase()));
        let lignes: Vec<Ligne> = jeux.into_iter().map(|j| {
            let ici = self.jeux.profil(j, p);
            let v = options.iter().map(|(id, nom)| Choix::nouveau(nom.clone(), *id == ici, a_faire("jeu", json!([j.cle, id])))).collect();
            Ligne::nouvelle(j.nom.clone(), "").droite(Droite::Menu(tf("Profil pour %1", &[&j.nom]), v, 230.0, true))
        }).collect();
        let vide = t("Aucun jeu trouvé pour l'instant. Ouvre un jeu une fois : Windows le reconnaîtra. Tu peux aussi l'ajouter toi-même.");
        c.fiche(Fiche {
            titre: t("Le profil de chaque jeu"),
            texte: t("Jeux trouvés avec Steam, Epic Games, Riot Games et Windows. « Profil Jeu choisi » : celui qui est sélectionné dans l'onglet Profils au moment où le jeu s'ouvre."),
            blocs: vec![if lignes.is_empty() { Bloc::Texte(vide, Ton::Discret) } else { Bloc::Lignes(lignes) }],
            boutons: vec![(t("Ajouter un jeu"), false, a_faire("ajouter-jeu", Value::Null)), (t("Fermer"), true, Action::FermerVolet)],
            ..Default::default()
        });
    }
    /// Lire les disques peut prendre quelques secondes.
    fn chercher(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| !self.recherche) else { return };
        self.recherche = true;
        self.cherches = Some(Instant::now());
        let ajoutes = self.jeux.ajoutes.clone();
        c.faire("jeux", move || Some(jeux::chercher(&jeux::savoir(&d), &ajoutes)));
    }
    fn garder_jeux(&self, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| !crate::app::ouverte_ailleurs()) else { return };
        if let Err(x) = self.jeux.garder(&d, &c.e.profils) {
            c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&x]));
        }
    }
    /// Lit tout ce qu'un profil peut régler ; la suite se fait dans `recevoir`.
    fn relire(&mut self, cle: &str, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        let catalogue = c.e.lu::<Reglages>().map(|r| r.catalogue.clone());
        c.occuper(&t("Lecture de ton PC..."));
        c.faire(cle, move || lire_pc(&d, catalogue));
    }
    fn valider_nom(&mut self, c: &mut Ctx) {
        let Some(renomme) = self.renomme else { return };
        let (m, nom) = (self.mode(c.e), c.e.champ(CHAMP).trim().to_string());
        let id = if renomme { self.id(c.e) } else { String::new() };
        if let Some(x) = c.e.erreur_nom(&nom, m, &id) {
            return c.dire(x);
        }
        if !renomme {
            return self.relire("creer", c);
        }
        let fait = c.e.changer_profils(|e| {
            if let Some(p) = e.profils.trouver(&id) {
                p["Nom"] = json!(nom);
            }
        });
        self.fini_nom(c);
        c.dire(fait.map_or_else(|x| x, |_| tf("Profil renommé en « %1 ».", &[&nom])));
    }
    fn fini_nom(&mut self, c: &mut Ctx) {
        self.renomme = None;
        if c.e.saisie == Some(Champ::Libre(CHAMP)) {
            c.e.saisie = None;
        }
    }
    /// Un choix dans un menu : enregistré tout de suite dans le profil, appliqué au prochain passage ou sur demande.
    fn regler(&mut self, v: &Value, c: &mut Ctx) {
        let (quoi, cible, titre, valeur) = (mot(&v[0]), mot(&v[1]), mot(&v[2]), v[3].clone());
        let id = self.id(c.e);
        let fait = c.e.changer_profils(|e| {
            if let Some(partie) = partie_de(&quoi) {
                // Il remplace ce qui attendait dans un autre onglet.
                if mot(&e.profil_vu()["Id"]) == id {
                    e.attente.retain(|x| x.partie != partie || x.id != cible);
                }
            }
            let Some(p) = e.profils.trouver(&id) else { return };
            match (partie_de(&quoi), quoi.as_str()) {
                (Some(partie), _) => {
                    let valeur = match (partie, &valeur) {
                        (_, Value::Null) => None,
                        (_, Value::Bool(b)) => Some(Valeur::Oui(*b)),
                        (Quoi::Resolution, x) => Some(Valeur::Taille(mot(x))),
                        (_, Value::Number(n)) => n.as_i64().map(Valeur::Nombre),
                        (_, x) => Some(Valeur::Texte(mot(x))),
                    };
                    poser_valeur(p, &Changement { partie, id: cible.clone(), titre: titre.clone(), depart: None, valeur, suivie: false });
                }
                (_, "Lanceur") => p["Lanceur"] = valeur.clone(),
                (_, "Inclus") => p["Reglages"]["Inclus"] = valeur.clone(),
                _ => {}
            }
        });
        if let Err(x) = fait {
            return c.dire(x);
        }
        let (m, nom) = (self.mode(c.e), self.nom(c.e));
        if id == mot(&c.e.profil_actif()["Id"]) {
            let change = c.e.profil(&id).is_some_and(|p| !c.e.apercu(p).is_empty());
            self.modifie = if change { id } else { String::new() };
        } else if m == c.e.mode() {
            c.dire(tf("Enregistré dans « %1 ».", &[&nom]));
        } else {
            c.dire(tf("Enregistré dans « %1 » : s'appliquera en passant en mode %2.", &[&nom, &m.nom()]));
        }
    }
    fn partager(&mut self, c: &mut Ctx) {
        let nom = self.nom(c.e);
        if c.e.lu::<Reglages>().is_none() {
            return c.dire(tf("Le profil « %1 » n'a pas encore été lu en entier. Réessaie dans un instant.", &[&nom]));
        }
        let code = partage::ecrire(c.e, c.e.profil_montre(self.mode(c.e)));
        // Relu comme chez l'ami : ce qui s'affiche est ce qui part.
        let Ok(lu) = partage::lire(c.e, &code) else { return c.dire(tf("Le profil « %1 » ne règle encore rien : il n'y a rien à partager.", &[&nom])) };
        if !c.copier_maintenant(&code) {
            return c.dire(t("Le code n'a pas pu être copié : une autre appli utilise le presse-papiers. Réessaie."));
        }
        c.dire(tf("Code du profil « %1 » copié.", &[&nom]));
        let lignes = lu.lignes.into_iter().map(|l| Ligne { detail: String::new(), ..l }).collect();
        c.fiche(Fiche {
            titre: tf("Code du profil « %1 » copié", &[&nom]),
            texte: t("Colle-le dans un message à ton ami. Chez lui : il copie ton message, puis « Importer un profil » dans l'onglet Profils d'Opti Monor. Voici ce que le code contient. Les applis à fermer, la résolution des écrans, Windows Update et les accès à distance n'y sont pas : à chacun de choisir."),
            blocs: vec![Bloc::Lignes(lignes)],
            boutons: vec![(t("Fermer"), false, Action::FermerVolet)],
            ..Default::default()
        });
    }
    fn importer(&mut self, c: &mut Ctx) {
        let mut lu = match partage::lire(c.e, &c.papier()) {
            Ok(lu) => lu,
            Err(x) => return c.dire(x),
        };
        let m = if lu.profil["Mode"] == "Jeu" { Mode::Jeu } else { Mode::Bureau };
        let base = mot(&lu.profil["Nom"]);
        let mut nom = base.clone();
        // Le tien reste comme il est.
        for i in 2.. {
            if c.e.erreur_nom(&nom, m, "").is_none() {
                break;
            }
            nom = format!("{base} ({i})");
        }
        lu.profil["Nom"] = json!(nom);
        let mut texte = format!("{} ", tf("Pour le mode %1.", &[&m.nom()]));
        texte += &if !c.e.logos.oui("Jeux") {
            t("Rien ne change sur ton PC tant que tu ne l'appliques pas.")
        } else {
            tf("Rien ne change tout de suite. Comme « Changer de profil tout seul » est activé, il s'appliquera %1.", &[&t(if m == Mode::Jeu { "au prochain jeu que tu ouvriras" } else { "quand ton jeu se fermera" })])
        };
        if !lu.ignores.is_empty() {
            texte += &tf(" Laissé de côté : %1.", &[&lu.ignores.join(", ")]);
        }
        self.recu = Some(lu.profil);
        c.fiche(Fiche {
            titre: tf("Ajouter le profil « %1 »", &[&nom]),
            texte,
            blocs: vec![Bloc::Lignes(lu.lignes)],
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Ajouter ce profil"), true, a_faire("importer-oui", Value::Null))],
            ..Default::default()
        });
    }
    fn ajouter_recu(&mut self, c: &mut Ctx) {
        c.fermer_fiche();
        let Some(mut p) = self.recu.take() else { return };
        p["Date"] = json!(date_ici());
        let m = if p["Mode"] == "Jeu" { Mode::Jeu } else { Mode::Bureau };
        let (id, nom) = (mot(&p["Id"]), mot(&p["Nom"]));
        let fait = c.e.changer_profils(|e| {
            e.profils.ajouter(p);
            e.profils.choisir(m, &id);
        });
        self.mode = Some((m, mot(&c.e.profil_vu()["Id"])));
        c.dire(match fait {
            Err(x) => x,
            Ok(()) if m == c.e.mode() => tf("Profil « %1 » ajouté et choisi : clique sur « Appliquer maintenant » pour l'utiliser.", &[&nom]),
            Ok(()) => tf("Profil « %1 » ajouté et choisi : il s'appliquera en passant en mode %2.", &[&nom, &m.nom()]),
        });
    }
}

impl Onglet for Ici {
    fn demarrer(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        self.jeux = Jeux::lire(&d);
        // Un jeu installé depuis la dernière fois doit être reconnu, même sans ouvrir cet onglet.
        if c.e.logos.oui("Jeux") {
            self.chercher(c);
        }
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        if self.presents.is_none() {
            let config = c.e.config.clone();
            c.faire("presents", move || jeux::presents(&config));
        }
        if self.cherches.is_none_or(|q| q.elapsed() > Duration::from_secs(600)) {
            self.chercher(c);
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let m = self.mode(e);
        let p = e.profil_montre(m);
        let (id, libre) = (mot(&p["Id"]), e.libre());
        let intro = t("Choisis dans les menus ce que chaque profil doit régler. Le profil choisi s'applique chaque fois que tu passes dans son mode. « Ne pas changer » : le profil laisse cet élément comme il est.");
        let modes = [Mode::Bureau, Mode::Jeu].map(|x| Choix::nouveau(x.nom(), x == m, a_faire("voir mode", x.cle()))).to_vec();
        let choisi = mot(&e.profils.choisi(m)["Id"]);
        let du_mode = e.profils.du_mode(m);
        let profils = du_mode.iter().map(|(i, nom)| {
            let texte = if *i != id && *i == choisi { tf("%1 (choisi)", &[&lire(nom)]) } else { lire(nom) };
            Choix::nouveau(texte, *i == id, Action::ChoisirProfil(m, i.clone()))
        }).collect();
        let mut haut = vec![Bloc::Piste(t("Profil"), profils)];
        if let Some(renomme) = self.renomme {
            haut.push(Bloc::Champ(CHAMP, t("Nom du profil"), 320.0, vec![B::plein(t(if renomme { "Renommer" } else { "Créer" }), a_faire("valider-nom", Value::Null)).si(libre), B::simple(t("Annuler"), a_faire("voir annuler", Value::Null))]));
        }
        let mut tete = vec![B::simple(t("Renommer"), a_faire("renommer", Value::Null)).si(libre), B::simple(t("Partager"), a_faire("partager", Value::Null)).si(libre)];
        if du_mode.len() > 1 {
            tete.push(B::simple(t("Supprimer"), a_faire("supprimer", Value::Null)).si(libre));
        }
        let boutons = vec![
            B::plein(t("Appliquer maintenant"), Action::EmployerProfil(id.clone())).si(libre),
            B::simple(t("Enregistrer mes réglages actuels"), a_faire("enregistrer", Value::Null)).si(libre),
        ];
        Contenu {
            intro,
            tete: vec![B::simple(t("Importer un profil"), a_faire("importer", Value::Null)).si(libre)],
            parties: vec![
                Partie::nouvelle("", vec![Bloc::Piste(t("Mode"), modes)]),
                Partie::nouvelle(t("Tes profils"), haut).tete(vec![B::simple(t("+ Nouveau"), a_faire("nouveau", Value::Null)).si(libre).nom(t("+ Nouveau profil"))]),
                Partie::nouvelle(lire(&mot(&p["Nom"])), vec![Bloc::Lignes(self.lignes(e, p, m)), Bloc::Boutons(boutons)]).texte(dire_date(&p["Date"])).tete(tete),
                Partie::lignes(t("Au lancement d'un jeu"), self.automatique(e)),
            ],
            ..Default::default()
        }
    }
    fn pied(&self, e: &Etat) -> Option<Pied> {
        let actif = e.profil_actif();
        let id = mot(&actif["Id"]);
        (!self.modifie.is_empty() && self.modifie == id && e.vue_active()).then(|| Pied {
            texte: tf("« %1 » a changé, mais pas encore ton PC.", &[&e.nom_actif()]),
            detail: String::new(),
            boutons: vec![(t("Appliquer les paramètres"), true, Action::EmployerProfil(id))],
            libre: !e.occupe,
        })
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "voir mode" => {
                self.fini_nom(c);
                self.mode = Some((if v == "Jeu" { Mode::Jeu } else { Mode::Bureau }, mot(&c.e.profil_vu()["Id"])));
            }
            "voir annuler" => self.fini_nom(c),
            "nouveau" | "renommer" => {
                let renomme = quoi == "renommer";
                self.renomme = Some(renomme);
                let nom = if renomme { self.nom(c.e) } else { String::new() };
                c.e.champs.insert(CHAMP, nom);
                c.agir(Action::Saisir(Champ::Libre(CHAMP)));
                if !renomme {
                    c.dire(t(if self.mode(c.e) == Mode::Jeu { "Donne un nom au profil, par exemple celui du jeu. Il partira de tes réglages actuels." } else { "Donne un nom au profil. Il partira de tes réglages actuels." }));
                }
            }
            "tape" if v == CHAMP => {
                let court: String = c.e.champ(CHAMP).chars().filter(|x| !x.is_control()).take(NOM_MAXI).collect();
                c.e.curseur = c.e.curseur.min(court.chars().count());
                c.e.champs.insert(CHAMP, court);
            }
            "entree" if v == CHAMP => self.valider_nom(c),
            "valider-nom" => self.valider_nom(c),
            "regler" => self.regler(v, c),
            "enregistrer" => self.relire("enregistrer", c),
            "supprimer" => c.fiche(Fiche {
                titre: tf("Supprimer le profil « %1 » ?", &[&self.nom(c.e)]),
                boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Supprimer"), true, a_faire("supprimer-oui", self.id(c.e)))],
                ..Default::default()
            }),
            "supprimer-oui" => {
                c.fermer_fiche();
                let id = mot(v);
                let Some(p) = c.e.profil(&id) else { return };
                let (m, nom) = (if p["Mode"] == "Jeu" { Mode::Jeu } else { Mode::Bureau }, lire(&mot(&p["Nom"])));
                let vu = mot(&c.e.profil_vu()["Id"]) == id;
                let fait = c.e.changer_profils(|e| {
                    if e.profils.du_mode(m).len() < 2 {
                        return;
                    }
                    if vu {
                        e.attente.clear();
                        e.vu = None;
                    }
                    if let Some(l) = e.profils.0["Liste"].as_array_mut() {
                        l.retain(|p| mot(&p["Id"]) != id);
                    }
                    if mot(&e.profils.0["Choix"][m.cle()]) == id {
                        let premier = e.profils.du_mode(m)[0].0.clone();
                        e.profils.choisir(m, &premier);
                    }
                });
                self.mode = Some((m, mot(&c.e.profil_vu()["Id"])));
                c.dire(fait.map_or_else(|x| x, |_| tf("Profil « %1 » supprimé.", &[&nom])));
            }
            "partager" => self.partager(c),
            "importer" => self.importer(c),
            "importer-oui" => self.ajouter_recu(c),
            "auto" => {
                let (Some(d), actif) = (c.dossier(), v == true) else { return };
                c.occuper("");
                c.faire("auto", move || (actif, batteries::appliquer(&d, &batteries::Choix::Jeux(actif))));
            }
            "jeux" => self.fiche_jeux(c),
            "jeu" => {
                self.jeux.choix.insert(mot(&v[0]), v[1].clone());
                self.garder_jeux(c);
                self.fiche_jeux(c);
            }
            "ajouter-jeu" => c.choisir_fichier("jeu-choisi", &t("Choisis le programme du jeu"), &t("Programmes (*.exe)"), "*.exe"),
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "presents" => self.presents = prendre(r),
            "jeux" => {
                self.recherche = false;
                if let Some(v) = prendre::<Option<Vec<jeux::Jeu>>>(r).flatten().filter(|v| *v != self.jeux.trouves) {
                    self.jeux.trouves = v;
                    self.garder_jeux(c);
                }
            }
            "jeu-choisi" => {
                let Some(exe) = prendre::<Option<String>>(r).flatten() else { return self.fiche_jeux(c) };
                if let Some(j) = self.jeux.trouves.iter().find(|j| jeux::comme(&exe, &j.motif)) {
                    c.dire(tf("%1 est déjà dans la liste.", &[&j.nom]));
                    return self.fiche_jeux(c);
                }
                let nom = c.dossier().map(|d| jeux::nom_du_jeu(&exe, &jeux::savoir(&d))).unwrap_or_default();
                self.jeux.ajoutes.push(json!({ "Nom": nom, "Chemin": exe }));
                self.jeux.trouves.push(jeux::du_programme(&exe, &nom));
                self.garder_jeux(c);
                self.fiche_jeux(c);
                c.dire(tf("%1 ajouté.", &[&nom]));
            }
            "enregistrer" => {
                c.liberer();
                let Some(pc) = prendre::<Pc>(r) else { return };
                c.e.recevoir_pc(pc);
                let id = self.id(c.e);
                let avant = c.e.profil(&id).map(|p| c.e.contenu(p)).unwrap_or_default();
                if let Err(x) = c.e.changer_profils(|e| e.etat_dans(&id)) {
                    return c.dire(x);
                }
                self.modifie.clear();
                let nom = self.nom(c.e);
                let lignes: Vec<Avant> = c.e.profil(&id).map(|p| comparer(&avant, &c.e.contenu(p))).unwrap_or_default();
                let mut texte = t("Ce que le profil retient, avant et après.");
                if !c.e.attente.is_empty() {
                    texte += &t(" Les changements pas encore appliqués ne sont pas compris.");
                }
                c.dire(tf("Réglages actuels enregistrés dans « %1 ».", &[&nom]));
                let blocs = if lignes.is_empty() { vec![Bloc::Texte(t("Rien de nouveau : il contenait déjà ces réglages."), Ton::Discret)] } else { vec![] };
                c.fiche(Fiche { titre: tf("Enregistré dans « %1 »", &[&nom]), texte, lignes, blocs, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], ..Default::default() });
            }
            "creer" => {
                c.liberer();
                let (Some(pc), m) = (prendre::<Pc>(r), self.mode(c.e)) else { return };
                let nom = c.e.champ(CHAMP).trim().to_string();
                c.e.recevoir_pc(pc);
                let fait = c.e.changer_profils(|e| {
                    let id = e.ajouter_profil(&nom, m);
                    e.profils.choisir(m, &id);
                    // Les autres onglets le montrent, prêt à être réglé.
                    if e.attente.is_empty() {
                        e.vu = Some(id);
                    }
                });
                self.fini_nom(c);
                self.mode = Some((m, mot(&c.e.profil_vu()["Id"])));
                c.dire(fait.map_or_else(|x| x, |_| tf("Profil « %1 » créé avec tes réglages actuels.", &[&nom])));
            }
            "auto" => {
                c.liberer();
                let Some((actif, phrase)) = prendre::<(bool, String)>(r) else { return };
                c.e.relire();
                if actif {
                    self.garder_jeux(c);
                    self.chercher(c);
                } else if let Some(d) = c.dossier().filter(|_| c.e.situation.partie.is_some() && !c.e.logos.oui("Jeux")) {
                    crate::automatique::effacer(&d);
                    c.e.relire();
                    c.agir(Action::Mode("coupe", Value::Null));
                }
                c.dire(phrase);
            }
            _ => {}
        }
    }
}
