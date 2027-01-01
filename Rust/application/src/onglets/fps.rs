//! Onglet FPS : mesure les images par seconde dans un jeu, puis compare deux mesures et montre ce qui a changé entre les deux. Même contenu et même fichier que Fps.ps1.
use super::carte::noms_et_etats;
use super::peripheriques;
use super::*;
use crate::donnees::{liste, mot};
use crate::mesure::{self, Demande};
use crate::moteur::{self, dire_etat, Catalogue, Lu};
use crate::{affichage, energie, gpu, souris};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

pub const TEXTES: &[(&str, &str)] = &[];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("fps", mesure::mesurer)];

const FICHIER: &str = "fps.json";
const GARDEES: usize = 60;
const CHAMP: &str = "fps-note";
const NOUVELLE: &str = "Lance ton jeu, clique sur « Mesurer », puis retourne dans le jeu. Un son annonce le début, 10 secondes plus tard ; deux sons annoncent la fin, une minute après.";

// --------------------------------------------------------------- Les mesures ------

/// Une mesure, comme dans `fps.json`. Sa date sert d'identifiant.
type Mesure = Value;
fn n(m: &Mesure, quoi: &str) -> f64 {
    m[quoi].as_f64().unwrap_or(0.0)
}
/// Jour, mois, heure, minute. `None` : illisible.
fn date(s: &str) -> Option<(u32, usize, u32, u32)> {
    let (jour, heure) = s.split_once('T')?;
    let entiers = |s: &str, par: char| s.split(par).map(|x| x.split('.').next().unwrap_or("").parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    let (j, h) = (entiers(jour, '-')?, entiers(heure, ':')?);
    let (&[_, mois, jour], [h, m, ..]) = (j.as_slice().first_chunk::<3>()?, h.as_slice()) else { return None };
    ((1..=12).contains(&mois) && (1..=31).contains(&jour) && *h < 24 && *m < 60).then_some((jour, mois as usize, *h, *m))
}
/// La plus récente en premier. Une date illisible ou une mesure vide est laissée de côté.
fn charger(d: &Dossier) -> Vec<Mesure> {
    liste(&d.lire(FICHIER)["Mesures"]).into_iter().filter(|m| date(&mot(&m["Date"])).is_some() && n(m, "Moyenne") != 0.0).cloned().collect()
}

/// Comme Windows écrit les nombres : 0,5 monte.
fn arrondi(x: f64, chiffres: i32) -> String {
    let k = 10f64.powi(chiffres);
    let r = (x.abs() * k * (1.0 + 1e-12) + 0.5).floor() / k;
    let s = format!("{}{r}", if x < 0.0 && r > 0.0 { "-" } else { "" });
    if crate::langue::anglais() { s } else { s.replace('.', ",") }
}
fn fps(x: f64) -> String {
    arrondi(x, if x >= 100.0 { 0 } else { 1 })
}
fn dire_fps(x: f64) -> String {
    format!("{} FPS", fps(x))
}
fn ecart(p: f64) -> String {
    tf("%1%2 %", &[&if p > 0.0 { "+" } else { "" }, &arrondi(p, if p.abs() >= 10.0 { 0 } else { 1 })])
}
fn dire_date(m: &Mesure) -> String {
    const FR: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let Some((jour, mois, h, m)) = date(&mot(&m["Date"])) else { return String::new() };
    let nom = if crate::langue::anglais() { EN } else { FR }[mois - 1];
    t("d MMM à HH:mm").replacen('d', &jour.to_string(), 1).replace("HH", &format!("{h:02}")).replace("mm", &format!("{m:02}")).replace("MMM", nom)
}

// ------------------------------------------------------------------ Comparer ------

struct Comparaison {
    moyenne: f64,
    un: f64,
    dixieme: f64,
    /// 1 : plus fluide, -1 : moins, 0 : on ne peut rien en dire.
    sens: i32,
    titre: String,
    texte: String,
    /// Réglage, avant, après.
    changes: Vec<(String, String, String)>,
}
/// Deux mesures sans rien changer diffèrent déjà un peu : sous 3 %, ou sous ce que les mesures elles-mêmes varient, l'écart ne prouve rien.
fn comparer(avant: &Mesure, apres: &Mesure) -> Comparaison {
    let pour_cent = |quoi: &str| if n(avant, quoi) > 0.0 { 100.0 * (n(apres, quoi) - n(avant, quoi)) / n(avant, quoi) } else { 0.0 };
    let moyenne = pour_cent("Moyenne");
    let seuil = (2.0 * n(avant, "Incertitude").hypot(n(apres, "Incertitude"))).max(3.0);
    let meme_jeu = mot(&avant["Jeu"]).eq_ignore_ascii_case(&mot(&apres["Jeu"]));
    let sens = if !meme_jeu || moyenne.abs() < seuil { 0 } else { moyenne.signum() as i32 };
    // Les réglages sont notés en clair, dans la langue du moment. Avant la 1.11 : en français.
    let langue = |m: &Mesure| mot(&m["Langue"]).replace("fr", "");
    let pareille = langue(avant) == langue(apres);
    let reglages = |m: &Mesure| liste(&m["Reglages"]).into_iter().map(|x| (mot(&x["Nom"]), mot(&x["Valeur"]))).collect::<Vec<_>>();
    let ancien: HashMap<String, String> = if pareille { reglages(avant).into_iter().map(|(nom, v)| (nom.to_lowercase(), v)).collect() } else { HashMap::new() };
    let lire = crate::langue::lire;
    let changes: Vec<_> = reglages(apres).into_iter().filter_map(|(nom, v)| ancien.get(&nom.to_lowercase()).filter(|a| **a != v).map(|a| (lire(&nom), lire(a), lire(&v)))).collect();

    let titre = t(match sens {
        _ if !meme_jeu => "Deux jeux différents",
        0 => "Pas de différence nette",
        1 => "Plus fluide",
        _ => "Moins fluide",
    });
    // À moins de 2 % de la fréquence de l'écran, des deux côtés : quelque chose bloque les FPS.
    let bloquee = |m: &Mesure| n(m, "Ecran") > 0.0 && (n(m, "Moyenne") - n(m, "Ecran")).abs() / n(m, "Ecran") < 0.02;
    let texte = if !meme_jeu {
        t("L'écart vient des jeux, pas de tes réglages. Choisis deux mesures du même jeu.")
    } else if bloquee(avant) && bloquee(apres) {
        tf("Tes FPS sont bloqués à %1, la fréquence de ton écran : une limite cache la différence. Enlève-la le temps de mesurer (limite de FPS du jeu et synchronisation verticale).", &[&n(apres, "Ecran")])
    } else if sens == 0 {
        tf("Sous %1 %, l'écart peut venir du hasard : l'endroit du jeu, les autres joueurs.", &[&seuil.ceil()])
    } else if changes.len() > 1 {
        tf("%1 réglages ont changé entre les deux : pour savoir lequel compte, change-en un seul à la fois.", &[&changes.len()])
    } else if !changes.is_empty() {
        t("Un seul réglage a changé entre les deux. Refais la mesure une fois pour en être sûr.")
    } else if !pareille {
        t("Ces deux mesures n'ont pas été faites dans la même langue : leurs réglages ne se comparent pas.")
    } else {
        t("Aucun réglage lu par Opti Monor n'a changé : l'écart vient du jeu, du BIOS ou d'un autre logiciel.")
    };
    Comparaison { moyenne, un: pour_cent("Un"), dixieme: pour_cent("Dixieme"), sens, titre, texte, changes }
}
/// Les deux mesures montrées : celles choisies, sinon la dernière et celle d'avant du même jeu.
fn paire<'a>(mesures: &'a [Mesure], choisies: &[String; 2]) -> Option<(&'a Mesure, &'a Mesure)> {
    let de = |date: &str| mesures.iter().position(|m| m["Date"] == date);
    let apres = de(&choisies[1]).unwrap_or(0);
    let meme_jeu = || mesures.iter().skip(apres + 1).position(|m| m["Jeu"] == mesures[apres]["Jeu"]).map(|i| apres + 1 + i);
    let avant = de(&choisies[0]).or_else(meme_jeu).or_else(|| (0..mesures.len()).find(|i| *i != apres))?;
    Some((&mesures[avant], mesures.get(apres)?))
}

// --------------------------------------------------------- Les réglages du moment ------

type Releve = Vec<(String, String)>;
/// Tout ce qu'Opti Monor sait lire et qui peut jouer sur les FPS, en clair, et la fréquence de l'écran principal. Ce qui ne répond pas est laissé de côté.
fn relever(d: &Dossier, catalogue: Option<Arc<Catalogue>>, mode: String) -> (Releve, u32) {
    fn un(nom: &str, v: String) -> (String, String) {
        (t(nom), v)
    }
    let mut ecrans = affichage::lire();
    ecrans.sort_by_key(|e| !e.principal);
    let dire_ecran = |e: &affichage::Ecran| {
        let hdr = if e.hdr_possible { format!(", {}", t(if e.hdr { "HDR activé" } else { "HDR désactivé" })) } else { String::new() };
        (e.titre.clone(), affichage::format_mode(&e.ici(), e.frequence) + &hdr)
    };
    let mut v = vec![un("Mode", mode)];
    v.extend(ecrans.iter().map(dire_ecran));
    // Chacun de son côté : un pilote lent ne retarde pas les autres, et une panne ne les empêche pas.
    let souris = || souris::lire().modele().map(|m| un("Souris", format!("{} Hz", m.frequence))).into_iter().collect::<Releve>();
    let courant = || {
        let Ok(a) = energie::lire() else { return vec![] };
        let mut v = vec![];
        if a.portable {
            v.push(un("Courant", t(if a.secteur == "1" { "sur secteur" } else { "sur batterie" })));
        }
        v.push(un("Mode d'alimentation", energie::dire("Mode", &a.mode)));
        v.extend(a.plans.iter().find(|p| p.actif).map(|p| un("Plan d'alimentation", p.nom.clone())));
        v
    };
    let windows = || {
        let r = moteur::lire(d, catalogue);
        r.catalogue.tous().filter_map(|x| matches!(r.lu(&x.id), Lu::Active | Lu::Desactive | Lu::Partiel).then(|| (x.nom_affiche(), dire_etat(r.lu(&x.id).cle())))).collect()
    };
    let carte = || {
        let Some(c) = gpu::lire().carte else { return vec![] };
        let mut v = vec![un("Carte graphique", c.nom), un("Pilote graphique", c.version)];
        if let Ok(r) = gpu::reglages(c.marque) {
            v.extend(noms_et_etats(c.marque, &r));
        }
        v
    };
    let appareils = || {
        // Plusieurs appareils du même nom : leurs états, ensemble.
        let mut v: Vec<(String, Vec<String>)> = vec![];
        for a in peripheriques::lire() {
            let etat = dire_etat(if a.actif { "Active" } else { "Desactive" });
            match v.iter_mut().find(|x| x.0.eq_ignore_ascii_case(&a.nom)) {
                Some(x) => x.1.push(etat),
                None => v.push((a.nom, vec![etat])),
            }
        }
        v.into_iter().map(|(nom, mut e)| {
            e.sort();
            (nom, e.join(", "))
        }).collect()
    };
    std::thread::scope(|s| {
        for x in [s.spawn(souris), s.spawn(courant), s.spawn(windows), s.spawn(carte), s.spawn(appareils)] {
            v.extend(x.join().unwrap_or_default());
        }
    });
    v.retain(|x| !x.1.is_empty());
    (v, ecrans.first().map_or(0, |e| e.frequence))
}

// -------------------------------------------------------------------- Onglet ------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Etape {
    #[default]
    Attente,
    Vu,
    Mesure,
}
/// La mesure en cours.
#[derive(Debug)]
struct Cours {
    demande: Demande,
    etape: Etape,
    jeu: String,
    reste: u64,
    /// Le compteur a déjà parlé.
    entendu: bool,
    /// Il compte avec l'autorisation de Windows.
    droits: bool,
    /// Windows pose sa question : les autres boutons attendent la réponse.
    question: bool,
}
#[derive(Default)]
pub struct Ici {
    /// `None` : pas encore lues.
    mesures: Option<Vec<Mesure>>,
    /// Change à chaque écriture : une lecture partie avant ne compte plus.
    ecrites: u32,
    /// Les dates choisies dans les deux menus : avant, après.
    choisies: [String; 2],
    cours: Option<Cours>,
    /// La mesure dont la note est ouverte.
    notee: String,
}
fn faire(quoi: &str, v: Value) -> Action {
    Action::faire(Page::Fps, quoi, v)
}
impl Ici {
    fn toutes(&self) -> &[Mesure] {
        self.mesures.as_deref().unwrap_or_default()
    }
    fn trouver(&mut self, date: &str) -> Option<&mut Mesure> {
        self.mesures.iter_mut().flatten().find(|m| m["Date"] == date)
    }
    fn garder(&mut self, c: &mut Ctx) {
        self.ecrites += 1;
        if let Some(Err(e)) = c.dossier().map(|d| d.ecrire(FICHIER, &json!({ "Mesures": self.toutes() }))) {
            c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e]));
        }
    }

    // ---------------------------------------------------------- La mesure ------

    fn mesurer(&mut self, c: &mut Ctx) {
        if self.cours.is_some() || c.dossier().is_none() {
            return;
        }
        let demande = Demande::nouvelle();
        self.cours = Some(Cours { demande, etape: Etape::Attente, jeu: String::new(), reste: 0, entendu: false, droits: false, question: false });
        c.faire("libre", move || (demande.numero, mesure::libre()));
    }
    fn commencer(&mut self, libre: bool, c: &mut Ctx) {
        let (Some(x), Some(d)) = (&mut self.cours, c.dossier()) else { return };
        let (cle, arg) = (format!("mesure{}", x.demande.numero), x.demande.json());
        if libre {
            return c.faire_suivi(&cle, move |s| mesure::mesurer(&arg, &d, &mut |v| s.dire(v)));
        }
        (x.droits, x.question) = (true, true);
        c.admin(&cle, &t("Retourne dans ton jeu"), "fps", arg);
        c.occuper(&t("Windows demande ton autorisation : compter les images lui est réservé."));
    }
    fn arreter(&mut self, texte: String, c: &mut Ctx) {
        if let Some(x) = self.cours.take().filter(|x| x.question) {
            debug_assert!(x.droits);
            c.liberer();
        }
        c.dire(texte);
    }
    fn annuler(&mut self, c: &mut Ctx) {
        if let (Some(x), Some(d)) = (&self.cours, c.dossier()) {
            x.demande.arreter(&d);
        }
        self.arreter(t("Mesure annulée."), c);
    }
    /// Une étape dite par le compteur.
    fn suivre(&mut self, v: &Value, c: &mut Ctx) {
        let Some(x) = &mut self.cours else { return };
        x.entendu = true;
        // La réponse est donnée et le compteur tourne : le reste d'Opti Monor sert de nouveau.
        if std::mem::take(&mut x.question) {
            c.liberer();
        }
        let secondes = v[1].as_u64().unwrap_or(0);
        match v[0].as_str() {
            Some("Attente") => (x.etape, x.reste) = (if secondes > 0 { Etape::Vu } else { Etape::Attente }, secondes),
            Some("Jeu") => (x.etape, x.reste, x.jeu) = (Etape::Vu, mesure::ATTENTE, mot(&v[1])),
            Some("Mesure") => (x.etape, x.reste) = (Etape::Mesure, secondes),
            _ => {}
        }
    }
    fn finir(&mut self, r: Rendu<Value>, c: &mut Ctx) {
        let Some(x) = &self.cours else { return };
        let v = match r {
            Ok(v) => v,
            Err(e) if crate::admin::refuse(&e) => return self.arreter(t("Autorisation refusée : rien n'a été mesuré."), c),
            Err(_) if !x.entendu => return self.arreter(t("Le compteur d'images n'a pas démarré. Réessaie."), c),
            Err(_) => return self.arreter(t("La mesure s'est arrêtée toute seule. Réessaie."), c),
        };
        let texte = match (v[0].as_str().unwrap_or(""), v[1].as_str().unwrap_or("")) {
            ("Resultat", _) => {
                // Le jeu est encore devant : les réglages lus maintenant sont ceux de la mesure.
                let (Some(d), numero) = (c.dossier(), x.demande.numero) else { return };
                let (catalogue, mode) = (c.e.lu::<moteur::Reglages>().map(|r| r.catalogue.clone()), c.e.mode().nom());
                return c.faire("releve", move || (numero, v, relever(&d, catalogue, mode)));
            }
            ("Erreur", "acces") => t("Windows refuse de compter les images, même avec ton autorisation."),
            ("Erreur", e) => tf("Windows n'a pas pu compter les images : %1", &[&e]),
            (_, "attente") => t("Aucun jeu vu au premier plan : la mesure est annulée. Clique sur « Mesurer », puis retourne dans ton jeu."),
            (_, "quitte") => tf("Tu as quitté %1 avant la fin : cette mesure n'est pas gardée.", &[&x.jeu]),
            (_, "annulee") => t("Mesure annulée."),
            _ => tf("%1 n'a presque pas affiché d'images pendant la mesure : elle n'est pas gardée.", &[&x.jeu]),
        };
        self.arreter(texte, c);
    }
    fn completer(&mut self, v: &Value, (reglages, ecran): (Releve, u32), c: &mut Ctx) {
        let (Some(x), Some(d)) = (&self.cours, c.dossier()) else { return };
        let jeu = x.jeu.clone();
        let deux = |i: usize| (v[i].as_f64().unwrap_or(0.0) * 100.0).round_ties_even() / 100.0;
        let ici = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let date = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}", ici.wYear, ici.wMonth, ici.wDay, ici.wHour, ici.wMinute, ici.wSecond, ici.wMilliseconds);
        let reglages: Vec<Value> = reglages.into_iter().map(|(nom, valeur)| json!({ "Nom": nom, "Valeur": valeur })).collect();
        let langue = if crate::langue::anglais() { "en" } else { "fr" };
        let m = json!({ "Date": date, "Jeu": jeu, "Note": "", "Moyenne": deux(1), "Un": deux(2), "Dixieme": deux(3), "Images": v[4].as_u64().unwrap_or(0), "Incertitude": deux(5), "Ecran": ecran, "Reglages": reglages, "Langue": langue });
        let phrase = tf("%1 : %2 FPS en moyenne, %3 dans les moments les plus lents.", &[&jeu, &fps(n(&m, "Moyenne")), &fps(n(&m, "Un"))]);
        let mesures = self.mesures.get_or_insert_with(|| charger(&d));
        let avant = mesures.iter().find(|x| x["Jeu"] == m["Jeu"]).map(|x| mot(&x["Date"])).unwrap_or_default();
        self.choisies = [avant, date];
        mesures.insert(0, m);
        mesures.truncate(GARDEES);
        self.arreter(phrase, c);
        self.garder(c);
    }

    // ------------------------------------------------------------- La page ------

    fn ligne_mesure(&self, libre: bool) -> Ligne {
        let Some(x) = &self.cours else {
            return Ligne::nouvelle(t("Nouvelle mesure"), t(NOUVELLE)).bouton(B::plein(t("Mesurer"), faire("mesurer", Value::Null)).si(libre));
        };
        let (titre, detail) = match x.etape {
            Etape::Attente => (t("Retourne dans ton jeu"), "La mesure commencera 10 secondes après, au premier son."),
            Etape::Vu => (tf("%1 : la mesure commence dans %2 s", &[&x.jeu, &x.reste]), "Va à l'endroit du jeu que tu veux mesurer."),
            Etape::Mesure => (tf("%1 : encore %2 s", &[&x.jeu, &x.reste]), "Continue à jouer. Si tu quittes le jeu, la mesure s'arrête."),
        };
        Ligne::nouvelle(titre, t(detail)).bouton(B::simple(t("Annuler"), faire("voir-annuler", Value::Null)))
    }
    /// Une mesure dans un menu. Le nom du jeu n'y est que s'il y en a plusieurs.
    fn nommer(&self, m: &Mesure) -> String {
        let plusieurs = self.toutes().iter().any(|x| x["Jeu"] != self.toutes()[0]["Jeu"]);
        let morceaux = [if plusieurs { mot(&m["Jeu"]) } else { String::new() }, mot(&m["Note"]), dire_date(m)];
        morceaux.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    }
    fn comparaison(&self) -> Option<Bloc> {
        if self.toutes().len() < 2 {
            return None;
        }
        let (avant, apres) = paire(self.toutes(), &self.choisies)?;
        let r = comparer(avant, apres);
        let menu = |quoi: &str, m: &Mesure| {
            let choix = self.toutes().iter().map(|x| Choix::nouveau(self.nommer(x), x["Date"] == m["Date"], faire(quoi, x["Date"].clone()))).collect();
            (self.nommer(m), Action::Menu(choix), fps(n(m, "Moyenne")))
        };
        let colonnes = [(t("Avant"), t("Mesure d'avant"), menu("voir-avant", avant)), (t("Après"), t("Mesure d'après"), menu("voir-apres", apres))];
        let detail = |titre: &str, texte: &str, quoi: &str, p: f64| Ligne::nouvelle(t(titre), t(texte)).droite(Droite::Change(dire_fps(n(avant, quoi)), format!("{} ({})", dire_fps(n(apres, quoi)), ecart(p))));
        let ecarts = vec![
            detail("Moments les plus lents", "Les 1 % d'images les plus longues à arriver («\u{a0}1\u{a0}%\u{a0}low\u{a0}») : les ralentissements que tu sens.", "Un", r.un),
            detail("Plus grosses saccades", "Les 0,1 % les plus longues («\u{a0}0,1\u{a0}%\u{a0}low\u{a0}»). Varie beaucoup d'une mesure à l'autre.", "Dixieme", r.dixieme),
        ];
        let mut changes: Vec<Ligne> = r.changes.iter().map(|(nom, a, b)| Ligne::nouvelle(nom, "").droite(Droite::Change(a.clone(), b.clone()))).collect();
        if changes.is_empty() {
            changes.push(Ligne::nouvelle(t("Rien de ce qu'Opti Monor sait lire."), ""));
        }
        Some(Bloc::dessin(move |p, x, y, l| dessiner_comparaison(p, (x, y, l), &colonnes, &r, &ecarts, &changes)))
    }
    fn ligne(&self, m: &Mesure) -> Ligne {
        let note = mot(&m["Note"]);
        let detail = tf("%1%2, %3 FPS dans les moments les plus lents.", &[&if note.is_empty() { note.clone() } else { format!("{note}. ") }, &dire_date(m), &fps(n(m, "Un"))]);
        let pour = |s: String| format!("{s} : {}, {}", mot(&m["Jeu"]), dire_date(m));
        let (noter, oter) = (t(if note.is_empty() { "Ajouter une note" } else { "Changer la note" }), t("Supprimer"));
        Ligne::nouvelle(mot(&m["Jeu"]), detail)
            .droite(Droite::Etat(dire_fps(n(m, "Moyenne")), Ton::Texte))
            .bouton(B::simple(noter.clone(), faire("note", m["Date"].clone())).nom(pour(noter)))
            .bouton(B::simple(oter.clone(), faire("supprimer", m["Date"].clone())).nom(pour(oter)))
    }
    /// Pour ce qu'Opti Monor ne peut pas lire : un réglage du jeu, du BIOS, un undervolt.
    fn ouvrir_note(&mut self, date: &str, c: &mut Ctx) {
        let Some(m) = self.trouver(date).cloned() else { return };
        self.notee = date.into();
        c.e.champs.insert(CHAMP, mot(&m["Note"]));
        c.fiche(Fiche {
            titre: tf("Note pour %1, %2", &[&mot(&m["Jeu"]), &dire_date(&m)]),
            texte: t("Écris ce qu'Opti Monor ne peut pas voir : un réglage du jeu, du BIOS, un undervolt. Exemple : «\u{a0}ombres au minimum\u{a0}»."),
            blocs: vec![Bloc::Champ(CHAMP, t("Note de la mesure"), 300.0, vec![])],
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Enregistrer"), true, faire("noter", Value::Null))],
            ..Default::default()
        });
        c.agir(Action::Saisir(Champ::Libre(CHAMP)));
    }
    fn noter(&mut self, c: &mut Ctx) {
        c.fermer_fiche();
        let (date, note) = (std::mem::take(&mut self.notee), c.e.champ(CHAMP).trim().to_string());
        if let Some(m) = self.trouver(&date) {
            m["Note"] = json!(note);
            self.garder(c);
        }
    }
}

/// Les deux mesures côte à côte et l'écart, puis le détail, dans une même carte.
fn dessiner_comparaison(p: &mut Toile, (x, y, l): (f32, f32, f32), colonnes: &[(String, String, (String, Action, String)); 2], r: &Comparaison, ecarts: &[Ligne], changes: &[Ligne]) -> f32 {
    let c = *p.t;
    let carte = p.d.panneaux.len();
    let (gauche, large) = (x + DEDANS, l - 2.0 * DEDANS);
    const FLECHE: f32 = 46.0;
    const VIDE: f32 = 32.0;
    let colonne = (large - FLECHE - VIDE) / 3.0;
    let verdict = p.haut(&r.titre, 14.0, GRAS, colonne).ceil();
    // Les trois nombres sont sur la même ligne, même quand le verdict en prend plusieurs.
    let nombres = (y + 18.0 + 24.0 + 34.0 + 12.0).max(y + 18.0 + verdict);
    for (n, (titre, nom, (texte, menu, valeur))) in colonnes.iter().enumerate() {
        let cx = gauche + n as f32 * (colonne + FLECHE);
        p.texte(titre, rect(cx, y + 18.0, colonne, 18.0), style(13.0, NORMAL, c.discret));
        p.combo(rect(cx, y + 42.0, colonne, 34.0), texte, &format!("{nom} : {texte}"), menu.clone());
        p.texte(valeur, rect(cx, nombres, colonne, 52.0), style(40.0, TITRE, c.texte));
        p.texte("FPS", rect(cx + p.large(valeur, 40.0, TITRE) + 8.0, nombres + 20.0, 40.0, 24.0), style(14.0, NORMAL, c.discret));
    }
    p.centre("→", rect(gauche + colonne, nombres + 4.0, FLECHE, 44.0), 24.0, NORMAL, c.discret);
    let cx = gauche + 2.0 * colonne + FLECHE + VIDE;
    p.para(&r.titre, cx, nombres - verdict, colonne, 14.0, GRAS, c.texte, Align::Left);
    let couleur = match r.sens {
        1 => c.charge,
        0 => c.discret,
        _ => c.critique,
    };
    p.texte(&ecart(r.moyenne), rect(cx, nombres, colonne, 52.0), style(40.0, TITRE, couleur));
    let mut y2 = nombres + 52.0 + 8.0;
    y2 += p.para(&r.texte, gauche, y2, large, 14.0, NORMAL, c.discret, Align::Left) + 10.0;
    p.boite(rect(gauche, y2, large, 1.0), 0.0, c.trait_);
    y2 = lignes(p, ecarts, gauche, y2, large) + 8.0;
    y2 += p.para(&t("Ce qui a changé entre les deux"), gauche, y2, large, 13.0, GRAS, c.discret, Align::Left);
    y2 = lignes(p, changes, gauche, y2, large) + 6.0;
    p.d.panneaux.insert(carte, Panneau { r: rect(x, y, l, y2 - y), rayon: crate::pages::ARRONDI, genre: Genre::Carte });
    y2
}

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        let (Some(d), ecrites) = (c.dossier(), self.ecrites) else { return };
        c.faire("lues", move || (ecrites, charger(&d)));
    }
    fn page(&self, e: &Etat) -> Contenu {
        let mut parties = vec![Partie::lignes("", vec![self.ligne_mesure(e.libre())])];
        if let Some(b) = self.comparaison() {
            parties.push(Partie::nouvelle(t("Avant et après"), vec![b]));
        }
        if !self.toutes().is_empty() {
            parties.push(Partie::lignes(t("Mes mesures"), self.toutes().iter().map(|m| self.ligne(m)).collect()));
        }
        Contenu {
            intro: t("Mesure un jeu avant et après un réglage, pour savoir s'il change vraiment quelque chose. Joue au même endroit les deux fois. C'est Windows qui compte les images : rien n'est ajouté au jeu."),
            parties,
            ..Default::default()
        }
    }
    /// Déjà décrit dans Recherche.psd1.
    fn index(&self, _: &Etat) -> Vec<Partie> {
        vec![]
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "mesurer" => self.mesurer(c),
            "voir-annuler" => self.annuler(c),
            "voir-avant" => self.choisies[0] = mot(v),
            "voir-apres" => self.choisies[1] = mot(v),
            "note" => self.ouvrir_note(&mot(v), c),
            "noter" => self.noter(c),
            "entree" if v == CHAMP => self.noter(c),
            "tape" if v == CHAMP => {
                if let Some(s) = c.e.champs.get_mut(CHAMP).filter(|s| s.chars().count() > 40) {
                    *s = s.chars().take(40).collect();
                    c.e.curseur = c.e.curseur.min(40);
                }
            }
            "supprimer" => {
                let date = mot(v);
                let Some(m) = self.trouver(&date).cloned() else { return };
                if let Some(x) = &mut self.mesures {
                    x.retain(|x| x["Date"] != date.as_str());
                }
                self.garder(c);
                c.dire(tf("Mesure de %1 du %2 supprimée.", &[&mot(&m["Jeu"]), &dire_date(&m)]));
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        let ici = self.cours.as_ref().map(|x| x.demande.numero);
        match quoi {
            "lues" => {
                if let Some((_, v)) = prendre::<(u32, Vec<Mesure>)>(r).filter(|x| x.0 == self.ecrites) {
                    self.mesures = Some(v);
                }
            }
            "libre" => {
                // Annulée entre-temps : plus rien à commencer.
                if let Some((_, libre)) = prendre::<(u32, bool)>(r).filter(|x| Some(x.0) == ici) {
                    self.commencer(libre, c);
                }
            }
            "releve" => {
                if let Some((_, v, releve)) = prendre::<(u32, Value, (Releve, u32))>(r).filter(|x| Some(x.0) == ici) {
                    self.completer(&v, releve, c);
                }
            }
            _ => {
                let numero = quoi.trim_start_matches('+').strip_prefix("mesure").and_then(|n| n.parse::<u32>().ok());
                let Some(numero) = numero else { return };
                let la_meme = Some(numero) == ici;
                if quoi.starts_with('+') {
                    if let Some(v) = prendre::<Value>(r).filter(|_| la_meme) {
                        self.suivre(&v, c);
                    }
                } else {
                    if let Some(d) = c.dossier() {
                        Demande::numero(numero).ranger(&d);
                    }
                    if let Some(x) = prendre::<Rendu<Value>>(r).filter(|_| la_meme) {
                        self.finir(x, c);
                    }
                }
            }
        }
    }
    fn vivant(&self) -> bool {
        self.cours.is_some()
    }
    /// Un changement demandé pendant la mesure passe avant : il aurait besoin de la même autorisation, et fausserait le résultat.
    fn seconde(&mut self, c: &mut Ctx) {
        if c.e.occupe && self.cours.as_ref().is_some_and(|x| x.droits && !x.question) {
            self.annuler(c);
        }
    }
    /// Fermer Opti Monor arrête la mesure, comme dans la 1.11.3.
    fn fermer(&mut self, c: &mut Ctx) -> Option<Fiche> {
        if let (Some(x), Some(d)) = (self.cours.take(), c.dossier()) {
            x.demande.arreter(&d);
            mesure::laisser_finir();
        }
        None
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::app::Messager;
    fn une(date: &str, jeu: &str, v: [f64; 4], reglages: &[(&str, &str)]) -> Mesure {
        let r: Vec<Value> = reglages.iter().map(|(a, b)| json!({ "Nom": a, "Valeur": b })).collect();
        json!({ "Date": date, "Jeu": jeu, "Note": "", "Moyenne": v[0], "Un": v[1], "Dixieme": v[2], "Images": 1, "Incertitude": v[3], "Ecran": 240, "Reglages": r, "Langue": "fr" })
    }
    fn vu(a: &Mesure, b: &Mesure) -> String {
        let r = comparer(a, b);
        format!("{} {} {} {} / {}", fps(n(a, "Moyenne")), fps(n(b, "Moyenne")), ecart(r.moyenne), r.titre, r.texte)
    }
    #[test]
    fn nombres_et_dates() {
        crate::langue::forcer(None);
        assert_eq!([187.42, 120.5, 80.25, 82.1, 58.94, 100.0, 60.0].map(fps), ["187", "121", "80,3", "82,1", "58,9", "100", "60"]);
        assert_eq!([9.43, 10.5, -31.6, 2.0, 0.0, -0.01].map(ecart), ["+9,4 %", "+11 %", "-32 %", "+2 %", "0 %", "0 %"]);
        let d = |s: &str| dire_date(&json!({ "Date": s }));
        assert_eq!((d("2026-12-05T09:07:03.120"), d("2026-08-31T23:59:00")), ("5 déc. à 09:07".into(), "31 août à 23:59".into()));
        assert!(["hier", "2026-13-01T00:00:00", "2026-01-01", ""].iter().all(|s| date(s).is_none()));
    }
    /// Les cas de Tests-Fps.ps1.
    #[test]
    fn comparaisons() {
        crate::langue::forcer(None);
        let base = [("Souris", "1000 Hz"), ("Mode Jeu de Windows", "activé"), ("Pilote graphique", "26.10.1"), ("Parti", "x")];
        let coupe = [("Souris", "1000 Hz"), ("Mode Jeu de Windows", "désactivé"), ("Pilote graphique", "26.10.1"), ("Nouveau", "x")];
        let trois = [("Souris", "8000 Hz"), ("Mode Jeu de Windows", "Activé"), ("Pilote graphique", "26.12.1")];
        let f = |v, r: &[(&str, &str)]| une("2026-12-01T10:00:00", "Fortnite", v, r);
        let un = f([187.42, 120.5, 80.25, 0.8], &base);
        let deux = f([205.1, 133.2, 82.1, 0.9], &coupe);
        assert_eq!(vu(&un, &deux), "187 205 +9,4 % Plus fluide / Un seul réglage a changé entre les deux. Refais la mesure une fois pour en être sûr.");
        let r = comparer(&un, &deux);
        assert_eq!((ecart(r.un), ecart(r.dixieme), r.changes), ("+11 %".into(), "+2,3 %".into(), vec![("Mode Jeu de Windows".into(), "activé".into(), "désactivé".into())]));
        assert_eq!(vu(&deux, &f([140.2, 110.0, 70.0, 0.5], &trois)), "205 140 -32 % Moins fluide / 3 réglages ont changé entre les deux : pour savoir lequel compte, change-en un seul à la fois.");
        assert_eq!(vu(&f([140.2, 1.0, 1.0, 0.5], &[]), &f([143.0, 1.0, 1.0, 0.6], &[])), "140 143 +2 % Pas de différence nette / Sous 3 %, l'écart peut venir du hasard : l'endroit du jeu, les autres joueurs.");
        assert_eq!(vu(&f([143.0, 1.0, 1.0, 0.6], &[]), &f([155.0, 1.0, 1.0, 6.0], &[])), "143 155 +8,4 % Pas de différence nette / Sous 13 %, l'écart peut venir du hasard : l'endroit du jeu, les autres joueurs.");
        assert!(vu(&f([171.0, 1.0, 1.0, 0.5], &[]), &f([200.0, 1.0, 1.0, 0.5], &[])).ends_with("Aucun réglage lu par Opti Monor n'a changé : l'écart vient du jeu, du BIOS ou d'un autre logiciel."));
        assert!(vu(&f([239.6, 1.0, 1.0, 0.1], &[]), &f([240.1, 1.0, 1.0, 0.1], &[])).contains("Tes FPS sont bloqués à 240, la fréquence de ton écran"));
        assert!(vu(&un, &une("x", "Mon Jeu", [58.94, 45.05, 30.0, 1.0], &[])).ends_with("Deux jeux différents / L'écart vient des jeux, pas de tes réglages. Choisis deux mesures du même jeu."));
        let mut anglaise = f([300.0, 1.0, 1.0, 0.5], &[("Souris", "2000 Hz")]);
        anglaise["Langue"] = json!("en");
        assert!(vu(&un, &anglaise).ends_with("leurs réglages ne se comparent pas."));
        let mut vieille = f([300.0, 1.0, 1.0, 0.5], &[("Souris", "2000 Hz")]);
        vieille["Langue"] = Value::Null;
        assert!(vu(&un, &vieille).contains("Un seul réglage"), "avant la 1.11 : en français");
        // Des mesures sans réglages, ni incertitude, ni 1 %.
        let nue = |x: f64| json!({ "Date": "2026-01-01T00:00:00", "Jeu": "x", "Moyenne": x });
        assert!(vu(&nue(50.0), &nue(100.0)).starts_with("50 100 +100 % Plus fluide"));
    }
    #[test]
    fn deux_par_deux() {
        let v: Vec<Mesure> = [("5", "A"), ("4", "B"), ("3", "A"), ("2", "B"), ("1", "C")].iter().map(|(d, j)| une(d, j, [1.0; 4], &[])).collect();
        let p = |v: &[Mesure], a: &str, b: &str| paire(v, &[a.into(), b.into()]).map(|(a, b)| format!("{} {}", mot(&a["Date"]), mot(&b["Date"])));
        assert_eq!([p(&v, "", ""), p(&v, "", "4"), p(&v, "1", "3"), p(&v, "", "1"), p(&v, "parti", "parti")], ["3 5", "2 4", "1 3", "5 1", "3 5"].map(|s| Some(s.to_string())));
        assert_eq!(p(&v[..1], "", ""), None);
    }
    /// Une mesure du début à la fin, sans compteur : ce qu'il dit arrive par `recevoir`.
    #[test]
    fn une_mesure() {
        crate::langue::forcer(None);
        let d = Dossier(std::env::temp_dir().join(format!("opti-rust-mesures-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("x").parent().unwrap()).unwrap();
        let mut e = Etat::nouveau(None, d.donnee("prefs.json"));
        e.dossier = Some(d.clone());
        let m = Messager::muet();
        let mut i = Ici::default();
        let mut dernier = String::new();
        let mut faire = |i: &mut Ici, f: &mut dyn FnMut(&mut Ici, &mut Ctx)| {
            let mut c = Ctx::nouveau(&mut e, Page::Fps, &m);
            f(i, &mut c);
            for s in std::mem::take(&mut c.suites) {
                if let Suite::Dire(s) = s {
                    dernier = s;
                }
            }
            dernier.clone()
        };
        let titre = |i: &Ici| {
            let l = i.ligne_mesure(true);
            let Droite::Bouton(b) = &l.droite[0] else { panic!() };
            format!("{} / {}", l.titre, b.texte)
        };
        let demarrer = |i: &mut Ici| i.cours = Some(Cours { demande: Demande::nouvelle(), etape: Etape::Attente, jeu: String::new(), reste: 0, entendu: false, droits: false, question: false });
        let suite = |i: &mut Ici, v: &[Value]| {
            let cle = format!("mesure{}", i.cours.as_ref().unwrap().demande.numero);
            v.iter().map(|x| (format!("{}{cle}", if x[0] == "Resultat" || x[0] == "Arret" || x[0] == "Erreur" { "" } else { "+" }), x.clone())).collect::<Vec<_>>()
        };
        let mut dire = |i: &mut Ici, v: &[Value]| {
            let v = suite(i, v);
            faire(i, &mut |i, c| {
                for (cle, x) in &v {
                    let r: Resultat = if cle.starts_with('+') { Box::new(x.clone()) } else { Box::new(Rendu::<Value>::Ok(x.clone())) };
                    i.recevoir(cle, r, c);
                }
            })
        };
        assert_eq!(titre(&i), "Nouvelle mesure / Mesurer");
        demarrer(&mut i);
        dire(&mut i, &[json!(["Attente", 0])]);
        assert_eq!(titre(&i), "Retourne dans ton jeu / Annuler");
        dire(&mut i, &[json!(["Jeu", "Fortnite"]), json!(["Attente", 7])]);
        assert_eq!(titre(&i), "Fortnite : la mesure commence dans 7 s / Annuler");
        dire(&mut i, &[json!(["Mesure", 43])]);
        assert_eq!(titre(&i), "Fortnite : encore 43 s / Annuler");
        assert_eq!(dire(&mut i, &[json!(["Arret", "quitte"])]), "Tu as quitté Fortnite avant la fin : cette mesure n'est pas gardée.");
        for (fin, texte) in [
            (json!(["Arret", "attente"]), "Aucun jeu vu au premier plan : la mesure est annulée. Clique sur « Mesurer », puis retourne dans ton jeu."),
            (json!(["Erreur", "acces"]), "Windows refuse de compter les images, même avec ton autorisation."),
            (json!(["Erreur", "Le disque"]), "Windows n'a pas pu compter les images : Le disque"),
        ] {
            demarrer(&mut i);
            assert_eq!(dire(&mut i, &[fin]), texte);
            assert!(i.cours.is_none());
        }
        // Refus, compteur muet, compteur mort en route.
        for (entendu, erreur, texte) in [(false, t("Autorisation administrateur refusée : rien n'a été changé."), "Autorisation refusée : rien n'a été mesuré."), (false, "x".into(), "Le compteur d'images n'a pas démarré. Réessaie."), (true, "x".into(), "La mesure s'est arrêtée toute seule. Réessaie.")] {
            demarrer(&mut i);
            i.cours.as_mut().unwrap().entendu = entendu;
            assert_eq!(faire(&mut i, &mut |i, c| i.finir(Err(erreur.clone()), c)), texte);
        }
        // Une vieille mesure annulée ne finit pas la nouvelle.
        demarrer(&mut i);
        let vieille = format!("mesure{}", i.cours.as_ref().unwrap().demande.numero);
        assert_eq!(faire(&mut i, &mut |i, c| i.annuler(c)), "Mesure annulée.");
        demarrer(&mut i);
        faire(&mut i, &mut |i, c| i.recevoir(&vieille, Box::new(Rendu::<Value>::Ok(json!(["Arret", "annulee"]))), c));
        assert!(i.cours.is_some());
        // Le résultat, gardé avec les réglages du moment.
        for (v, mode) in [([187.4231, 120.5, 80.25], "activé"), ([205.1, 133.2, 82.1], "désactivé")] {
            i.cours.as_mut().unwrap().jeu = "Fortnite".into();
            let r = json!(["Resultat", v[0], v[1], v[2], 11245, 0.8]);
            dernier_dit(&faire(&mut i, &mut |i, c| i.completer(&r, (vec![("Mode Jeu de Windows".into(), mode.into())], 240), c)), v[0]);
            std::thread::sleep(std::time::Duration::from_millis(3)); // la date sert d'identifiant
            demarrer(&mut i);
        }
        let relues = charger(&d);
        assert_eq!((relues.len(), n(&relues[1], "Moyenne"), relues[1]["Images"].clone(), relues[1]["Ecran"].clone(), mot(&relues[1]["Date"]).len()), (2, 187.42, json!(11245), json!(240), 23));
        let (a, b) = paire(i.toutes(), &i.choisies).unwrap();
        assert!(vu(a, b).starts_with("187 205 +9,4 % Plus fluide"));
        // La note, puis la suppression.
        let premiere = mot(&relues[1]["Date"]);
        faire(&mut i, &mut |i, c| {
            i.ouvrir_note(&premiere, c);
            c.e.champs.insert(CHAMP, " ombres au minimum ".into());
            i.noter(c);
        });
        assert_eq!(charger(&d)[1]["Note"], "ombres au minimum");
        assert!(i.nommer(&charger(&d)[1]).starts_with("ombres au minimum, "));
        assert!(faire(&mut i, &mut |i, c| i.agir("supprimer", &json!(premiere), c)).starts_with("Mesure de Fortnite du "));
        assert_eq!((charger(&d).len(), i.comparaison().is_none()), (1, true));
        // Pas plus de 60 gardées.
        i.mesures = Some((0..70).map(|k| une(&format!("2026-01-01T00:{k:02}:00"), "x", [1.0; 4], &[])).collect());
        i.cours.as_mut().unwrap().jeu = "x".into();
        faire(&mut i, &mut |i, c| i.completer(&json!(["Resultat", 100, 90, 80, 6000, 1]), (vec![], 60), c));
        assert_eq!(charger(&d).len(), 60);
        // Un fichier abîmé : la copie d'avant, puis plus rien.
        std::fs::write(d.donnee(FICHIER), "{ \"Mesures\": [ { \"Date\": \"hier\", \"Jeu\": \"x\", \"Moyenne\": 1 }, { \"Date\": \"2026-01-01T00:00:00\", \"Jeu\": \"y\", \"Moyenne\": 1 } ] }").unwrap();
        assert_eq!(charger(&d).iter().map(|m| mot(&m["Jeu"])).collect::<Vec<_>>(), ["y"]);
        std::fs::write(d.donnee(FICHIER), "{ abîmé").unwrap();
        assert!(!charger(&d).is_empty());
        std::fs::write(d.donnee(FICHIER).with_extension("json.bak"), "{ abîmé").unwrap();
        assert!(charger(&d).is_empty());
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    fn dernier_dit(s: &str, moyenne: f64) {
        assert_eq!(s, if moyenne < 200.0 { "Fortnite : 187 FPS en moyenne, 121 dans les moments les plus lents." } else { "Fortnite : 205 FPS en moyenne, 133 dans les moments les plus lents." });
    }
}
