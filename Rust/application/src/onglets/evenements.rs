//! Onglet Événements : les plantages du PC, puis les messages de Windows triés par gravité et expliqués simplement. Même contenu qu'Evenements.ps1 et EcransBleus.ps1.
//! La lecture du journal est dans `journal.rs`, celle des rapports d'écran bleu dans `ecrans_bleus.rs`.
use super::*;
use crate::dates;
use crate::donnees::{liste, mot, vrai};
use crate::ecrans_bleus::{self as bleus, mots, quand};
use crate::journal::{self, chercher, fois, stabilite, texte_code, Savoir, FICHIER};
use crate::langue::lire as dit;
use crate::materiel_pc::{self, EtatPc};
use crate::moteur::{majuscule, Lu, Reglages, Voulu};
use crate::pages::ARRONDI;
use serde_json::json;

pub const TEXTES: &[(&str, &str)] = &[
    ("Code %1.", "Code %1."),
    ("version %1", "version %1"),
    // « Paramètres » seul est déjà pris par les Paramètres de Windows.
    ("Paramètres du code", "Code parameters"),
];
/// Lire les rapports protégés demande l'autorisation de Windows. Rien n'est écrit : la fenêtre garde ce qui revient.
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("evenements", |_, d, _| journal::analyser_ce_pc(d))];

/// La dernière analyse, partagée avec l'onglet Conseils : `e.lu::<Evenements>()`.
#[derive(Default)]
pub struct Evenements {
    /// Le contenu d'`evenements.json` ; vide avant la première analyse.
    pub a: Value,
    pub savoir: Savoir,
    pub en_cours: bool,
    pub ratee: bool,
}
impl Evenements {
    pub fn lue(&self) -> bool {
        self.a.is_object()
    }
    fn ancienne(&self) -> bool {
        !dates::lire(&mot(&self.a["Date"])).is_some_and(|d| (0..=600).contains(&(dates::ici() - d)))
    }
    fn bleu(&self, date: &str) -> Option<&Value> {
        liste(&self.a["Bleus"]).into_iter().find(|b| b["Date"] == date)
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Periode {
    Jour,
    #[default]
    Semaine,
    Mois,
}
use Periode::*;
impl Periode {
    fn cle(self) -> &'static str {
        match self {
            Jour => "Jour",
            Semaine => "Semaine",
            Mois => "Mois",
        }
    }
}
#[derive(Default)]
pub struct Ici {
    periode: Periode,
    /// Montre aussi les messages sans gravité.
    normaux: bool,
    /// L'écran bleu dont le rapport attend de connaître le PC pour être copié.
    a_copier: String,
}

/// Les autres sont dans la fenêtre « Plantages du PC ».
const MONTRES: usize = 5;
const PC: Page = Page::Evenements;

fn faire(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(PC, quoi, v)
}
fn lire_journal(c: &mut Ctx) {
    let Some(d) = c.dossier() else { return };
    let Some(e) = c.e.lu_mut::<Evenements>() else { return };
    if !std::mem::replace(&mut e.en_cours, true) {
        e.ratee = false;
        c.faire("analyse", move || journal::analyser_ce_pc(&d));
    }
}

// ------------------------------------------------------------------ La page ------

struct Tuile {
    icone: char,
    nom: String,
    valeur: String,
    detail: String,
}
/// Quatre chiffres sur un même verre, comme à l'accueil.
fn tuiles(v: Vec<Tuile>) -> Bloc {
    Bloc::dessin(move |p, x, y, l| {
        let t_ = *p.t;
        let colonnes = if l < 700.0 { 2 } else { 4 };
        let lt = l / colonnes as f32;
        let lt_dedans = lt - 2.0 * DEDANS;
        let place = p.d.panneaux.len();
        let mut bas = y;
        for (n, rang) in v.chunks(colonnes).enumerate() {
            let h = rang.iter().map(|t| 86.0 + p.haut(&t.detail, 13.0, NORMAL, lt_dedans).ceil() + 22.0).fold(130.0, f32::max);
            if n > 0 {
                p.boite(rect(x + DEDANS, bas, l - 2.0 * DEDANS, 1.0), 0.0, t_.trait_);
            }
            for (i, t) in rang.iter().enumerate() {
                let g = x + i as f32 * lt;
                if i > 0 {
                    p.boite(rect(g.round(), bas + 22.0, 1.0, h - 44.0), 0.0, t_.trait_);
                }
                let r = rect(g, bas, lt, h);
                p.groupe(r, |p| {
                    let x = g + DEDANS;
                    p.icone(t.icone, rect(x, bas + 20.0, 17.0, 20.0), 17.0, t_.accent);
                    // Plus petit plutôt que coupé.
                    let tenir = |s: &str, plein: f32, mini: f32, poids, l: f32| {
                        let mut taille = plein;
                        while taille > mini && p.large(s, taille, poids) > l {
                            taille -= 0.5;
                        }
                        taille
                    };
                    let (nom, valeur) = (tenir(&t.nom, 14.0, 11.5, NORMAL, lt_dedans - 26.0), tenir(&t.valeur, 26.0, 16.0, TITRE, lt_dedans));
                    p.texte(&t.nom, rect(x + 26.0, bas + 20.0, lt_dedans - 26.0, 20.0), style(nom, NORMAL, t_.discret));
                    p.texte(&t.valeur, rect(x, bas + 50.0, lt_dedans, 33.0), style(valeur, TITRE, t_.texte));
                    p.para(&t.detail, x, bas + 86.0, lt_dedans, 13.0, NORMAL, t_.discret, Align::Left);
                });
                p.zone(r.inset(6.0, 6.0), ARRONDI - 6.0, Role::Bouton, &format!("{} : {}. {}", t.nom, t.valeur, t.detail), faire("voir plantages", Value::Null)).aide = crate::langue::t("Voir tous les plantages");
            }
            bas += h;
        }
        p.d.panneaux.insert(place, Panneau { r: rect(x, y, l, bas - y), rayon: ARRONDI, genre: Genre::Carte });
        bas
    })
}
fn stabilite_du_pc(a: &Value) -> Bloc {
    let s = stabilite(a);
    let debut = dates::dans("depuis le {0:dd/MM/yyyy}", s.depuis);
    let compte = |n: i64, vide: &str| if n > 0 { n.to_string() } else { t(vide) };
    let tuile = |icone, nom: &str, valeur, detail| Tuile { icone, nom: t(nom), valeur, detail };
    let jours = match s.jours {
        ..=0 => t("Aujourd'hui"),
        1 => t("1 jour"),
        n => tf("%1 jours", &[&n]),
    };
    let dernier = match s.dernier.map(dates::moment) {
        None => tf("Aucun plantage %1", &[&debut]),
        Some(d) if s.jours > 0 => tf("sans plantage. Le dernier : %1", &[&d]),
        Some(d) => tf("Dernier plantage %1", &[&d]),
    };
    let materiels = if s.pilotes > 0 { tf("%1. Pilote graphique relancé : %2 fois", &[&debut, &s.pilotes]) } else { debut.clone() };
    tuiles(vec![
        tuile('\u{e95e}', "Stabilité", jours, dernier),
        tuile('\u{e7f8}', "Écrans bleus", compte(s.bleus, "Aucun"), debut.clone()),
        tuile('\u{e7e8}', "Arrêts brutaux", compte(s.arrets, "Aucun"), debut),
        tuile('\u{e950}', "Erreurs matérielles", compte(s.materiels, "Aucune"), materiels),
    ])
}
fn bouton_rapport(date: &Value) -> B {
    B::simple(t("Rapport"), faire("voir rapport", date.clone()))
}
/// Rien à dire : pas de partie.
fn ecrans_bleus(e: &Etat, ev: &Evenements) -> Option<Partie> {
    let v = liste(&ev.a["Bleus"]);
    let mut lignes: Vec<Ligne> = v.iter().take(MONTRES).map(|b| {
        let moment = quand(b, "Moment");
        let titre = tf("Écran bleu %1", &[&dates::moment(moment)]);
        let bouton = bouton_rapport(&b["Date"]).nom(format!("{} : {titre}", t("Rapport")));
        Ligne::nouvelle(titre, bleus::piste(&ev.savoir, b) + &bleus::texte_avant(&ev.a, moment, bleus::JOURS_AVANT)).signe('\u{e7f8}', Ton::Grave).bouton(bouton)
    }).collect();
    if e.lu::<Reglages>().is_some_and(|r| r.lu("RapportsPlantage") == Lu::Desactive) {
        let garder = Action::ReglerWindows(vec![("RapportsPlantage".into(), Voulu::Active)]);
        lignes.push(Ligne::nouvelle(t("Windows ne garde aucun rapport"), t("Au prochain écran bleu, impossible de trouver le pilote en cause. Un rapport pèse à peine quelques Mo.")).signe('\u{e946}', Ton::Alerte).bouton(B::simple(t("Les garder"), garder)).si(e.libre()));
    }
    if v.iter().any(|b| b["Etat"] == "Refuse") {
        lignes.push(Ligne::nouvelle(t("Rapports protégés"), t("Windows demande une autorisation pour les lire.")).signe('\u{e946}', Ton::Alerte).bouton(B::simple(t("Lire les rapports"), faire("proteges", Value::Null))).si(e.libre()));
    }
    if lignes.is_empty() {
        return None;
    }
    // Le même pilote dans plusieurs rapports : c'est le meilleur indice.
    let mut comptes: Vec<(String, usize)> = vec![];
    for nom in v.iter().map(|b| mot(&b["Pilote"]["Nom"])).filter(|n| !n.is_empty()) {
        match comptes.iter_mut().find(|c| c.0 == nom) {
            Some(c) => c.1 += 1,
            None => comptes.push((nom, 1)),
        }
    }
    comptes.sort_by_key(|c| std::cmp::Reverse(c.1));
    let conclusion = match comptes.first() {
        Some((nom, n)) if *n > 1 => tf("%1 revient dans %2 écrans bleus sur %3 : commence par lui.", &[&dit(nom), n, &v.len()]),
        _ if v.len() > MONTRES => tf("Les %1 derniers sur %2. Clique sur « Écrans bleus » au-dessus pour tout voir.", &[&MONTRES, &v.len()]),
        _ => String::new(),
    };
    let mut blocs = vec![Bloc::Lignes(lignes)];
    if !conclusion.is_empty() {
        blocs.insert(0, Bloc::Texte(conclusion, Ton::Texte));
    }
    Some(Partie::nouvelle(t("Écrans bleus"), blocs))
}

impl Ici {
    fn messages(&self, ev: &Evenements) -> Partie {
        let periode = self.periode.cle();
        let tries = journal::trier(&ev.savoir, &ev.a, periode);
        let lignes = |gravite: &str| -> Vec<Ligne> {
            tries.iter().filter(|(_, x)| x.gravite == gravite).map(|(g, x)| {
                let bouton = |texte: &str, quoi: &str, aide: &str| B::simple(t(texte), faire(quoi, g["Cle"].clone())).nom(format!("{} : {}", t(texte), x.nom)).aide(t(aide));
                let detail = format!("{}, {}. {}", fois(g[periode].as_i64().unwrap_or(0)), dates::moment(dates::lire(&mot(&g["Dates"][0])).unwrap_or(0)), x.texte);
                let (signe, ton) = match gravite {
                    "Grave" => ('\u{e7ba}', Ton::Grave),
                    "Surveiller" => ('\u{e7ba}', Ton::Alerte),
                    _ => ('\u{e946}', Ton::Discret),
                };
                Ligne::nouvelle(x.nom.clone(), detail).signe(signe, ton).bouton(bouton("Détails", "voir detail", "Que faire, les dates et le message complet")).bouton(bouton("Chercher", "voir chercher", "Chercher ce message sur Internet"))
            }).collect()
        };
        let (graves, moyens, normaux) = (lignes("Grave"), lignes("Surveiller"), lignes("Normal"));
        let piste = [(Jour, "24 heures"), (Semaine, "7 jours"), (Mois, "30 jours")].map(|(p, nom)| Choix::nouveau(t(nom), p == self.periode, faire("voir periode", p.cle()))).to_vec();
        let mut blocs = vec![Bloc::Piste(t("Messages de Windows"), piste)];
        let quand = t(match self.periode {
            Jour => "ces dernières 24 heures",
            Semaine => "ces 7 derniers jours",
            Mois => "ces 30 derniers jours",
        });
        if graves.is_empty() {
            blocs.push(Bloc::Texte(tf(if moyens.is_empty() { "Rien d'anormal %1." } else { "Rien de grave %1." }, &[&quand]), Ton::Bien));
        }
        for (nom, v) in [("À regarder", graves), ("À surveiller", moyens)] {
            if !v.is_empty() {
                blocs.extend([Bloc::Groupe(t(nom)), Bloc::Lignes(v)]);
            }
        }
        if !normaux.is_empty() {
            let combien = if normaux.len() > 1 { tf("les %1 messages", &[&normaux.len()]) } else { t("le message") };
            blocs.push(Bloc::Boutons(vec![B::simple(tf("%1 %2 sans gravité", &[&t(if self.normaux { "Cacher" } else { "Afficher" }), &combien]), faire("voir normaux", !self.normaux))]));
            if self.normaux {
                blocs.push(Bloc::Lignes(normaux));
            }
        }
        Partie::nouvelle(t("Messages de Windows"), blocs)
    }
}

// ---------------------------------------------------------------- Les fiches ------

/// Une sorte de plantage, en français : l'onglet Conseils l'enregistre.
pub fn nom_plantage(genre: &str) -> &'static str {
    match genre {
        "EcranBleu" => "écran bleu",
        "Bouton" => "PC éteint en maintenant le bouton",
        "Arret" => "arrêt brutal",
        "Materiel" => "erreur du processeur ou de la mémoire",
        _ => "pilote graphique relancé",
    }
}

fn fermer() -> (String, bool, Action) {
    (t("Fermer"), false, Action::FermerVolet)
}
fn internet(quoi: String) -> (String, bool, Action) {
    (t("Chercher sur Internet"), true, faire("voir internet", quoi))
}
fn fiche_detail(ev: &Evenements, cle: &str, periode: &str) -> Option<Fiche> {
    let g = liste(&ev.a["Groupes"]).into_iter().find(|g| g["Cle"] == cle)?;
    let x = journal::expliquer(&ev.savoir, g, periode);
    let dates: Vec<String> = liste(&g["Dates"]).iter().filter_map(|d| dates::lire(&mot(d))).map(dates::moment).collect();
    let mois = g["Mois"].as_i64().unwrap_or(0);
    let mut lignes = vec![];
    if !x.faire.is_empty() {
        lignes.push(Ligne::nouvelle(t("Quoi essayer"), &x.faire));
    }
    lignes.push(Ligne::nouvelle(tf("%1 en 30 jours", &[&fois(mois)]), format!("{}{}.", dates.join(", "), if mois > dates.len() as i64 { "..." } else { "" })));
    lignes.push(Ligne::nouvelle(tf("Message de Windows (%1, numéro %2)", &[&mot(&g["Source"]), &mot(&g["Id"])]), mot(&g["Message"])));
    Some(Fiche { titre: x.nom, texte: x.texte, blocs: vec![Bloc::Lignes(lignes)], boutons: vec![internet(x.recherche), fermer()], ..Default::default() })
}
fn fiche_plantages(ev: &Evenements) -> Fiche {
    let lignes: Vec<Ligne> = liste(&ev.a["Plantages"]).into_iter().map(|p| {
        let (date, genre) = (quand(p, "Date"), mot(&p["Type"]));
        let bleu = (genre == "EcranBleu").then(|| ev.bleu(&mot(&p["Date"]))).flatten();
        let combien = || fois(p["Nombre"].as_i64().unwrap_or(0));
        let mut detail = match genre.as_str() {
            "EcranBleu" => texte_code(&ev.savoir, &mot(&p["Code"])) + &bleu.filter(|b| b["Pilote"].is_object()).map(|b| format!(" {}", bleus::piste(&ev.savoir, b))).unwrap_or_default(),
            "Bouton" => t("Quelqu'un a gardé le bouton appuyé, sans doute parce que le PC ne répondait plus."),
            "Arret" => t("Windows n'a noté aucune cause : coupure de courant, bouton de l'alimentation ou blocage complet."),
            "Materiel" => tf("%1 ce jour-là. Signe classique d'un undervolt, d'un overclocking ou d'un EXPO trop poussé.", &[&combien()]),
            _ => tf("%1 ce jour-là. La carte graphique n'a pas répondu à temps.", &[&combien()]),
        };
        if genre != "Materiel" && genre != "Pilote" {
            if p["Materiel"].as_i64().unwrap_or(0) > 0 {
                detail += &t(" Au même moment, Windows a noté une erreur du processeur ou de la mémoire.");
            }
            if p["Pilote"].as_i64().unwrap_or(0) > 0 {
                detail += &t(" Au même moment, la carte graphique n'a pas répondu à temps.");
            }
            detail += &bleus::texte_avant(&ev.a, date, 3);
        }
        let l = Ligne::nouvelle(tf("%1 : %2", &[&majuscule(&dates::moment(date)), &t(nom_plantage(&genre))]), detail);
        match bleu {
            Some(b) => l.bouton(bouton_rapport(&b["Date"])),
            None => l,
        }
    }).collect();
    let mut texte = tf("Tout ce que Windows a gardé depuis le %1. L'heure est celle du redémarrage.", &[&dates::jour(stabilite(&ev.a).depuis)]);
    if lignes.is_empty() {
        texte = format!("{texte} {}", t("Aucun plantage : tout va bien."));
    }
    Fiche { titre: t("Plantages du PC"), texte, blocs: vec![Bloc::Lignes(lignes)], boutons: vec![fermer()], ..Default::default() }
}
fn fiche_rapport(ev: &Evenements, b: &Value) -> Fiche {
    let (s, moment, code, p) = (&ev.savoir, quand(b, "Moment"), mot(&b["Code"]), &b["Pilote"]);
    let c = s.code(&code);
    let ligne = |titre: String, detail: String| Ligne::nouvelle(titre, detail);
    let mut blocs = vec![];
    let mut groupe = |nom: &str, lignes: Vec<Ligne>| {
        if !lignes.is_empty() {
            blocs.extend([Bloc::Groupe(t(nom)), Bloc::Lignes(lignes)]);
        }
    };
    groupe("Pilote probable", if p.is_object() {
        let version = Some(mot(&p["Version"])).filter(|v| !v.is_empty() && !vrai(&p["Change"])).map(|v| tf("version %1", &[&v])).unwrap_or_default();
        let detail: Vec<String> = [mot(&p["Fichier"]), version, mot(&p["Editeur"])].into_iter().filter(|x| !x.is_empty()).collect();
        let souci = if vrai(&p["Change"]) { t("Il a été remplacé depuis ce plantage : attends de voir si ça recommence.") } else if vrai(&p["Parti"]) { t("Il n'est plus sur ce PC.") } else { String::new() };
        let mut v = vec![ligne(dit(&mot(&p["Nom"])), detail.join(", ")).note(souci, Ton::Alerte), ligne(t("Pourquoi lui"), bleus::preuve(b))];
        let autres: Vec<String> = mots(&b["Autres"]).iter().map(|x| dit(x)).collect();
        if !autres.is_empty() {
            v.push(ligne(t("Aussi en marche à ce moment"), autres.join(", ") + "."));
        }
        v
    } else {
        vec![ligne(t("Pas trouvé"), bleus::sans_pilote(s, b))]
    });
    groupe("Ce qui avait changé juste avant", bleus::changes_avant(&ev.a, moment, bleus::JOURS_AVANT).into_iter().take(4).map(|c| {
        let (d, noms) = (quand(c, "Date"), mots(&c["Noms"]));
        let suite = if noms.len() > 6 { "..." } else { "." };
        ligne(majuscule(&bleus::dire_change(c)), tf("%1 avant, %2. %3%4", &[&bleus::ecart(moment - d), &dates::moment(d), &noms[..noms.len().min(6)].join(", "), &suite]))
    }).collect());
    groupe("Quoi essayer, dans l'ordre", bleus::solutions(s, b).into_iter().map(|x| {
        let l = ligne(dit(&mot(&x["Nom"])), dit(&mot(&x["Detail"])));
        if vrai(&x["Bouton"]) { l.bouton(B::simple(dit(&mot(&x["Bouton"])), faire("voir solution", json!([x["Onglet"], x["Programme"]])))) } else { l }
    }).collect());
    let mut details = vec![];
    if let Some(n) = b["Allume"].as_i64().filter(|n| *n > 0) {
        details.push(ligne(tf("Le PC tournait depuis %1", &[&bleus::ecart(n)]), String::new()));
    }
    details.push(ligne(t("Paramètres du code"), bleus::parametres(b)));
    let fichier = mot(&b["Fichier"]);
    if !fichier.is_empty() {
        let efface = b["Etat"] == "Efface";
        let l = ligne(t("Rapport"), format!("{fichier}{}", if efface { t(" (effacé)") } else { String::new() }));
        details.push(if efface { l } else { l.bouton(B::simple(t("Montrer le fichier"), faire("voir fichier", b["Date"].clone()))) });
    }
    groupe("Détails techniques", details);
    Fiche {
        titre: tf("Écran bleu %1", &[&dates::moment(moment)]),
        texte: if c.is_object() { tf("%1 (%2). Piste donnée par ce code : %3.", &[&mot(&c["Nom"]), &code, &dit(&mot(&c["Texte"]))]) } else { tf("Code %1.", &[&code]) },
        blocs,
        boutons: vec![(t("Copier le rapport"), false, faire("voir copier", b["Date"].clone())), internet(bleus::recherche(s, b)), fermer()],
        ..Default::default()
    }
}
fn copier(date: &str, c: &mut Ctx) {
    let texte = c.e.lu::<Evenements>().and_then(|ev| Some(bleus::texte_rapport(&ev.a, &ev.savoir, ev.bleu(date)?, c.e.lu::<EtatPc>()?)));
    match texte {
        Some(s) => {
            c.copier(&s);
            c.dire(t("Rapport copié : colle-le dans un message."));
        }
        None => c.dire(t("Le rapport n'a pas pu être copié. Réessaie.")),
    }
}

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        match c.e.lu::<Evenements>() {
            Some(ev) if ev.ancienne() => lire_journal(c),
            Some(_) => {}
            None => {
                let Some(d) = c.dossier() else { return };
                c.faire("fichier", move || (Savoir::lire(&d), d.lire(FICHIER)));
            }
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let mut p = Contenu { intro: t("L'Observateur d'événements de Windows, trié et expliqué simplement. Rien n'est modifié ici : c'est pour comprendre un plantage ou repérer un souci."), ..Default::default() };
        let ev = e.lu::<Evenements>();
        let en_cours = ev.is_none_or(|x| x.en_cours);
        p.tete = vec![B::simple(t(if en_cours { "Lecture en cours..." } else { "Relancer l'analyse" }), faire("voir relancer", Value::Null)).si(!en_cours)];
        if ev.is_some_and(|x| x.ratee) {
            p.alerte = t("Le journal de Windows n'a pas répondu. Réessaie avec « Relancer l'analyse ».");
        }
        let Some(ev) = ev.filter(|x| x.lue()) else {
            if en_cours {
                p.parties.push(Partie::nouvelle("", vec![Bloc::Texte(t("Lecture du journal de Windows..."), Ton::Discret)]));
            }
            return p;
        };
        let plein = if vrai(&ev.a["Complet"]) { String::new() } else { t(" Le journal est très rempli : seuls les messages les plus récents ont été lus.") };
        let faite = tf("Analyse faite %1.%2", &[&dates::moment(quand(&ev.a, "Date")), &plein]);
        p.parties.push(Partie::nouvelle(t("Plantages du PC"), vec![stabilite_du_pc(&ev.a)]).texte(faite));
        p.parties.extend(ecrans_bleus(e, ev));
        p.parties.push(self.messages(ev));
        let outil = |nom: &str, quoi: &str| B::simple(t(nom), faire(quoi, Value::Null));
        p.parties.push(Partie::nouvelle(t("Les outils de Windows"), vec![Bloc::Boutons(vec![outil("Historique de fiabilité", "voir fiabilite"), outil("Observateur d'événements", "voir observateur")])]));
        p
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        let texte = mot(v);
        match quoi {
            "voir periode" => self.periode = [Jour, Semaine, Mois].into_iter().find(|p| p.cle() == texte).unwrap_or_default(),
            "voir normaux" => self.normaux = v == true,
            "voir relancer" => lire_journal(c),
            // Demandé par l'onglet Conseils : seulement si la dernière lecture date.
            "voir analyse" => self.ouvrir(c),
            "proteges" => c.admin("analyse", &t("Lecture des rapports..."), "evenements", Value::Null),
            "voir internet" => {
                c.fermer_fiche();
                c.page_web(&chercher(&texte));
            }
            "voir fiabilite" => c.ouvrir(&t("Historique de fiabilité"), &crate::pc::systeme32("perfmon.exe"), "/rel", ""),
            "voir observateur" => c.ouvrir(&t("Observateur d'événements"), &crate::pc::systeme32("eventvwr.exe"), "", ""),
            "voir solution" => {
                if let Some(p) = v[0].as_str().and_then(Page::de) {
                    c.fermer_fiche();
                    c.aller(p);
                } else if v[1] == "mdsched.exe" {
                    c.ouvrir("mdsched.exe", &crate::pc::systeme32("mdsched.exe"), "", "");
                }
            }
            "voir copier" => {
                c.fermer_fiche();
                if c.e.lu::<EtatPc>().is_some() {
                    return copier(&texte, c);
                }
                self.a_copier = texte;
                c.faire("pc", materiel_pc::lire);
            }
            _ => {
                let Some(ev) = c.e.lu::<Evenements>() else { return };
                match quoi {
                    "voir detail" => {
                        if let Some(f) = fiche_detail(ev, &texte, self.periode.cle()) {
                            c.fiche(f);
                        }
                    }
                    "voir chercher" => {
                        let Some(g) = liste(&ev.a["Groupes"]).into_iter().find(|g| g["Cle"] == *v) else { return };
                        let x = journal::expliquer(&ev.savoir, g, self.periode.cle());
                        c.page_web(&chercher(&x.recherche));
                    }
                    "voir plantages" => {
                        let f = fiche_plantages(ev);
                        c.fiche(f);
                    }
                    "voir rapport" => {
                        if let Some(f) = ev.bleu(&texte).map(|b| fiche_rapport(ev, b)) {
                            c.fiche(f);
                        }
                    }
                    "voir fichier" => {
                        // Le chemin vient du journal de Windows, pas du bouton.
                        let f = ev.bleu(&texte).map(|b| mot(&b["Fichier"])).unwrap_or_default();
                        if f.contains('"') || !std::path::Path::new(&f).is_file() {
                            return c.dire(t("Windows n'a pas ouvert cet outil."));
                        }
                        c.ouvrir(&t("Rapport"), &format!("{}\\explorer.exe", crate::pc::etendre("%SystemRoot%")), &format!("/select,\"{f}\""), "");
                    }
                    _ => {}
                }
            }
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "fichier" => {
                let Some((savoir, a)) = prendre::<(Savoir, Value)>(r) else { return };
                if c.e.lu::<Evenements>().is_none() {
                    c.e.poser(Evenements { a, savoir, ..Default::default() });
                }
                if c.e.lu::<Evenements>().is_some_and(|e| e.ancienne()) {
                    lire_journal(c);
                }
            }
            "analyse" => {
                let r = prendre::<Rendu<Value>>(r).unwrap_or_else(|| Err(String::new()));
                let d = c.dossier();
                let Some(ev) = c.e.lu_mut::<Evenements>() else { return };
                ev.en_cours = false;
                match r {
                    Ok(a) => {
                        ev.ratee = false;
                        // Sert au prochain lancement ; sans lui, l'analyse sera refaite.
                        let _ = d.map(|d| d.ecrire(FICHIER, &a));
                        ev.a = a;
                    }
                    Err(x) if crate::admin::refuse(&x) => c.dire(x),
                    Err(_) => ev.ratee = true,
                }
            }
            "pc" => {
                if let Some(pc) = prendre::<EtatPc>(r) {
                    c.e.poser(pc);
                }
                copier(&std::mem::take(&mut self.a_copier), c);
            }
            _ => {}
        }
    }
    fn montrer(&mut self, titre: &str, c: &mut Ctx) {
        let normal = |ev: &Evenements| journal::trier(&ev.savoir, &ev.a, self.periode.cle()).iter().any(|(_, x)| x.nom == titre && x.gravite == "Normal");
        self.normaux |= c.e.lu::<Evenements>().is_some_and(normal);
    }
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::ecrans_bleus::essais::{dans, dossier, octets, quand, Faux1, FauxPc};
    use crate::journal::essais::{savoir, Faux};
    use crate::journal::Plantage;

    /// Trois écrans bleus, un arrêt brutal et deux changements, comme Tests-Diagnostic.ps1.
    pub fn faux() -> Evenements {
        let (d, s, q) = (dossier("onglet"), savoir(), quand());
        std::fs::write(d.join("un.dmp"), octets(&Faux1 { code: 0x116, p: [1, dans("nvlddmkm.sys", 1), 0, 0], date: q, ..Default::default() })).unwrap();
        std::fs::write(d.join("deux.dmp"), octets(&Faux1 { code: 0x3b, p: [1, dans("nvlddmkm.sys", 1), 0, 0], pile: vec![dans("RTCore64.sys", 1)], date: q + 86400, ..Default::default() })).unwrap();
        let p = |jours: i64, code: &str, fichier: &str| Plantage { genre: "EcranBleu", date: q + jours * 86400 + 60, code: code.into(), fichier: fichier.into(), parametres: vec!["0x1".into()], ..Default::default() };
        let bleus = bleus::lire(&Faux(vec![]), &s, &FauxPc { dossier: d.clone(), marque: 777 }, &[p(0, "0x116", "C:\\Windows\\Minidump\\un.dmp"), p(1, "0x3B", "C:\\Windows\\MEMORY.DMP"), p(-1, "0x9F", "C:\\Windows\\Minidump\\parti.dmp")], &Value::Null);
        let _ = std::fs::remove_dir_all(d);
        let bleu = |jours: i64, code: &str| json!({ "Type": "EcranBleu", "Date": dates::iso(q + jours * 86400 + 60), "Code": code, "Nombre": 1 });
        let a = json!({
            "Date": dates::iso(dates::ici()), "Depuis": dates::iso(q - 60 * 86400), "Total": 1, "Complet": true, "Bleus": bleus,
            "Changements": [{ "Date": dates::iso(q - 4 * 3600), "Editeur": "AMD", "Classes": ["carte graphique", "son"], "Noms": ["Un", "Deux"] }, { "Date": dates::iso(q - 50 * 3600), "Editeur": "Intel", "Classes": ["réseau"], "Noms": ["Wi-Fi"] }],
            "Plantages": [bleu(1, "0x3B"), { "Type": "Arret", "Date": dates::iso(q + 3600), "Code": "", "Nombre": 1, "Materiel": 2 }, bleu(0, "0x116"), bleu(-1, "0x9F"), { "Type": "Materiel", "Date": dates::iso(q - 9 * 86400), "Nombre": 3 }],
            "Groupes": [
                { "Cle": "a", "Source": "Microsoft-Windows-WHEA-Logger", "Id": 18, "Niveau": 2, "Sujet": "", "Message": "Une erreur matérielle.\r\nSuite", "Jour": 0, "Semaine": 2, "Mois": 3, "Dates": [dates::iso(q), dates::iso(q - 60)] },
                { "Cle": "b", "Source": "Truc", "Id": 7, "Niveau": 2, "Sujet": "", "Message": "Message d'un inconnu.", "Jour": 0, "Semaine": 5, "Mois": 5, "Dates": [dates::iso(q)] },
                { "Cle": "c", "Source": "Machin", "Id": 9, "Niveau": 3, "Sujet": "", "Message": "Sans importance.", "Jour": 0, "Semaine": 1, "Mois": 1, "Dates": [dates::iso(q)] },
            ],
        });
        Evenements { a, savoir: s, ..Default::default() }
    }
    fn dire(l: &Ligne) -> String {
        format!("{} | {}", l.titre, l.detail)
    }
    fn lignes(b: &[Bloc]) -> Vec<&Ligne> {
        b.iter().filter_map(|b| if let Bloc::Lignes(v) = b { Some(v) } else { None }).flatten().collect()
    }

    #[test]
    fn page_et_fiches() {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("absent.json"));
        let mut o = Ici::default();
        assert_eq!(o.page(&e).parties.len(), 1, "rien de lu : seulement « Lecture du journal »");
        let ev = faux();
        let p = ecrans_bleus(&e, &ev).unwrap();
        assert_eq!(p.blocs[0], Bloc::Texte("Pilote graphique NVIDIA revient dans 2 écrans bleus sur 3 : commence par lui.".into(), Ton::Texte));
        let l: Vec<String> = lignes(&p.blocs).into_iter().map(dire).collect();
        assert_eq!(l.len(), 3);
        assert!(l[1].ends_with(" à 02:00 | Pilote probable : Pilote graphique NVIDIA (nvlddmkm.sys). Changé 4 h avant : pilotes AMD (carte graphique, son)."), "{}", l[1]);
        assert!(l[2].contains(" | Piste : un pilote resté bloqué pendant une mise en veille") && l[2].ends_with("Changé 26 h avant : pilotes Intel (réseau)."), "{}", l[2]);

        let b = |n: usize| ev.a["Bleus"][n].clone();
        let f = fiche_rapport(&ev, &b(2));
        let tout: Vec<String> = lignes(&f.blocs).into_iter().map(dire).collect();
        let suite = |v: &[&str]| {
            let mut n = 0;
            v.iter().for_each(|x| n += 1 + tout[n..].iter().position(|l| l.contains(x)).unwrap_or_else(|| panic!("{x} absent de {tout:#?}")));
        };
        suite(&["Pas trouvé | Le rapport de Windows n'existe plus", "Pilotes Intel (réseau)", "Mets à jour le réseau, le Wi-Fi et la carte graphique", "Débranche les appareils USB", "Mets à jour la carte graphique, le réseau"]);
        let f = fiche_rapport(&ev, &b(0));
        let tout: Vec<String> = lignes(&f.blocs).into_iter().map(dire).collect();
        let suite = |v: &[&str]| {
            let mut n = 0;
            v.iter().for_each(|x| n += 1 + tout[n..].iter().position(|l| l.contains(x)).unwrap_or_else(|| panic!("{x} absent de {tout:#?}")));
        };
        suite(&["Pilote graphique NVIDIA | nvlddmkm.sys, version 3.4.0.0, X", "Pourquoi lui | L'erreur s'est produite dans son code.", "Aussi en marche à ce moment | MSI Afterburner", "Pilotes AMD (carte graphique, son) | 28 h avant", "Enlève l'undervolt", "Le PC tournait depuis 4 h"]);
        assert_eq!(chercher(&bleus::recherche(&ev.savoir, &b(0))), "https://www.google.com/search?q=0x3B%20SYSTEM_SERVICE_EXCEPTION%20nvlddmkm.sys%20Windows");
        let pc = EtatPc { processeur: "Processeur X".into(), cartes: vec![crate::gpu::Branchee { nom: "Carte Y".into(), ..Default::default() }], bios: materiel_pc::Bios { marque: "ASRock".into(), modele: "B650".into(), version: "3.50".into(), date: None }, ..Default::default() };
        let copie = bleus::texte_rapport(&ev.a, &ev.savoir, &b(0), &pc);
        assert!(copie.contains("Code : 0x3B SYSTEM_SERVICE_EXCEPTION (0x1") && copie.contains("nvlddmkm.sys (Pilote graphique NVIDIA, version 3.4.0.0), trouvé par : Adresse") && copie.contains("Changé 28 h avant : pilotes AMD (carte graphique, son) : Un, Deux") && copie.contains("ASRock B650 BIOS 3.50"), "{copie}");
        assert!(!copie.contains("\\Users\\") && !copie.contains(&std::env::var("COMPUTERNAME").unwrap()));

        let f = fiche_plantages(&ev);
        let tout: Vec<String> = lignes(&f.blocs).into_iter().map(dire).collect();
        assert!(tout[1].starts_with("Le ") && tout[1].contains(": arrêt brutal | Windows n'a noté aucune cause") && tout[1].ends_with("Au même moment, Windows a noté une erreur du processeur ou de la mémoire. Changé 5 h avant : pilotes AMD (carte graphique, son)."), "{}", tout[1]);
        assert!(tout[4].contains("erreur du processeur ou de la mémoire | 3 fois ce jour-là."), "{}", tout[4]);
        assert_eq!(fiche_detail(&ev, "b", "Semaine").unwrap().titre, "Truc");

        // Les messages, selon la période.
        let titres = |p: &Partie| lignes(&p.blocs).iter().map(|l| l.titre.clone()).collect::<Vec<_>>();
        let m = o.messages(&ev);
        assert_eq!(titres(&m).len(), 2, "{:?}", titres(&m));
        o.normaux = true;
        assert_eq!(titres(&o.messages(&ev)).last().unwrap(), "Machin");
        o.periode = Jour;
        assert!(o.messages(&ev).blocs.contains(&Bloc::Texte("Rien d'anormal ces dernières 24 heures.".into(), Ton::Bien)));

        // Chaque conseil mène à un vrai onglet, et chaque genre a les siens.
        let s = &ev.savoir;
        let codes = || s.evenements["Codes"].as_object().unwrap().values();
        let genres = s.bleus["Genres"].as_object().unwrap();
        for x in genres.values().flat_map(liste).chain(codes().flat_map(|c| liste(&c["Faire"]))).filter(|x| vrai(&x["Onglet"])) {
            assert!(Page::de(&mot(&x["Onglet"])).is_some(), "{x}");
        }
        for g in liste(&s.bleus["Pilotes"]).into_iter().chain(codes()).map(|x| mot(&x["Genre"])).filter(|g| !g.is_empty()) {
            assert!(genres.contains_key(&g), "{g}");
        }
        e.poser(Evenements { a: json!({ "Date": dates::iso(dates::ici()), "Depuis": dates::iso(dates::ici() - 86400), "Complet": true }), savoir: savoir(), ..Default::default() });
        assert_eq!(o.page(&e).parties.iter().map(|p| p.titre.as_str()).collect::<Vec<_>>(), ["Plantages du PC", "Messages de Windows", "Les outils de Windows"], "aucun écran bleu : pas de partie");
    }
    #[test]
    fn lecture_ratee() {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("rien.json"));
        let o = Ici::default();
        assert!(!o.page(&e).tete[0].actif, "pas encore lu : le bouton attend");
        e.poser(Evenements { ratee: true, ..Default::default() });
        let p = o.page(&e);
        assert_eq!((p.alerte.as_str(), p.tete[0].actif), ("Le journal de Windows n'a pas répondu. Réessaie avec « Relancer l'analyse ».", true));
        assert!(p.parties.is_empty(), "rien d'inventé quand rien n'a été lu");
    }
    /// Pour les photos : `FAUX=<dossier Donnees d'un essai> cargo test -- --ignored ecrire_faux`.
    #[test]
    #[ignore]
    fn ecrire_faux() {
        let d = std::env::var("FAUX").unwrap();
        assert!(d.contains("scratchpad"));
        std::fs::write(std::path::Path::new(&d).join(FICHIER), faux().a.to_string()).unwrap();
    }
}
