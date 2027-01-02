//! Onglet Conseils : ce qui vaut le coup dans le BIOS et dans Windows, vérifié sur ce PC, avec un guide pas à pas. Même contenu que Conseils.ps1 ; les textes sont dans Conseils.psd1.
//! L'application ne touche jamais au BIOS. Pour un réglage risqué, elle note la date de l'essai puis compte les plantages depuis, grâce à l'analyse de l'onglet Événements.
use super::evenements::Evenements;
use super::*;
use crate::choix::Feuille;
use crate::dates::{self, JOUR};
use crate::donnees::{liste, lire_psd1, mot, vrai};
use crate::energie::Alimentation;
use crate::journal::{chercher, stabilite, Savoir, Stabilite, FICHIER};
use crate::langue::lire as dit;
use crate::materiel_pc::{self, carte_integree, ryzen, vitesse_annoncee, EtatPc};
use crate::moteur::{Lu, Reglages, Voulu};
use serde_json::json;

pub const TEXTES: &[(&str, &str)] = &[("Guide", "Guide"), ("la page", "the page")];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];

/// Étapes cochées et essais, un par guide. Toujours en français : ils restent bons si l'application change de langue.
const SUIVI: &str = "conseils.json";
/// Sans plantage aussi longtemps, un réglage est jugé stable.
const JOURS_ESSAI: i64 = 14;
const NORMAL: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const ECONOME: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const PUISSANT: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
/// La clé de secours du disque, dans le compte Microsoft.
const PAGE_CLE: &str = "https://account.microsoft.com/devices/recoverykey";
const NOTE: &str = "conseil";
const ICI: Page = Page::Conseils;

/// Les textes et le suivi, partagés : la fenêtre « Réglages conseillés » de l'accueil et l'onglet Réglages s'en servent aussi.
#[derive(Default)]
pub struct Conseils {
    textes: Value,
    suivi: Value,
}
impl Conseils {
    pub fn lire(d: &crate::donnees::Dossier) -> Conseils {
        let suivi = d.lire(SUIVI);
        Conseils { textes: lire_psd1(&d.0.join("Application").join("Conseils.psd1")), suivi: if suivi.is_object() { suivi } else { json!({}) } }
    }
    fn essaye(&self, id: &str) -> bool {
        let s = &self.suivi[id];
        vrai(&s["Debut"]) || !liste(&s["Faits"]).is_empty() || !self.anciens(id).is_empty()
    }
    fn anciens(&self, id: &str) -> Vec<&Value> {
        liste(&self.suivi[id]["Anciens"])
    }
    fn faits(&self, id: &str) -> Vec<String> {
        crate::ecrans_bleus::mots(&self.suivi[id]["Faits"])
    }
    fn noter(&mut self, id: &str, cle: &str, v: Value) {
        if !self.suivi[id].is_object() {
            self.suivi[id] = json!({ "Faits": [], "Debut": "", "Note": "", "Anciens": [] });
        }
        self.suivi[id][cle] = v;
    }
    fn cocher(&mut self, id: &str, etape: &str, faite: bool) {
        let mut v = self.faits(id);
        v.retain(|x| x != etape);
        if faite {
            v.push(etape.into());
        }
        self.noter(id, "Faits", json!(v));
    }
    /// L'essai en cours part dans l'historique, avec ce qu'il a donné.
    fn arreter(&mut self, id: &str, a: &Value) {
        let Some(b) = self.bilan(id, a) else { return };
        let mut v = vec![json!({ "Debut": self.suivi[id]["Debut"], "Fin": dates::iso(dates::ici()), "Note": b.note, "Plantages": b.plantages.len(), "Noms": noms(&b.plantages).join(", ") })];
        v.extend(self.anciens(id).into_iter().take(19).cloned());
        self.noter(id, "Anciens", json!(v));
        self.noter(id, "Debut", json!(""));
        self.noter(id, "Note", json!(""));
    }
    fn demarrer(&mut self, id: &str, note: &str, a: &Value) {
        self.arreter(id, a);
        self.noter(id, "Debut", json!(dates::iso(dates::ici())));
        self.noter(id, "Note", json!(note.trim().chars().take(60).collect::<String>()));
    }
    /// Les plantages depuis le début de l'essai. Rien s'il n'y a pas d'essai en cours.
    fn bilan<'a>(&self, id: &str, a: &'a Value) -> Option<Bilan<'a>> {
        let debut = dates::lire(&mot(&self.suivi[id]["Debut"]))?;
        let plantages: Vec<&Value> = liste(&a["Plantages"]).into_iter().filter(|p| crate::ecrans_bleus::quand(p, "Date") > debut).collect();
        let jours = (dates::ici() - debut).div_euclid(JOUR);
        let etat = if !plantages.is_empty() { Etape::Instable } else if jours >= JOURS_ESSAI { Etape::Stable } else { Etape::EnCours };
        Some(Bilan { debut, jours, note: mot(&self.suivi[id]["Note"]), plantages, etat })
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Etape {
    EnCours,
    Stable,
    Instable,
}
struct Bilan<'a> {
    debut: i64,
    jours: i64,
    note: String,
    plantages: Vec<&'a Value>,
    etat: Etape,
}
/// Chaque sorte de plantage une fois, en français.
fn noms(v: &[&Value]) -> Vec<&'static str> {
    let mut r = vec![];
    for p in v {
        let n = super::evenements::nom_plantage(&mot(&p["Type"]));
        if !r.contains(&n) {
            r.push(n);
        }
    }
    r
}
impl Bilan<'_> {
    fn dire(&self) -> String {
        let note = if self.note.is_empty() { String::new() } else { tf(" avec « %1 »", &[&self.note]) };
        let debut = dates::moment(self.debut);
        match self.etat {
            Etape::Stable => tf("Aucun plantage en %1 jours%2.", &[&self.jours, &note]),
            Etape::EnCours => tf("Essai commencé %1%2. Aucun plantage pour l'instant : encore %3 pour être sûr.", &[&debut, &note, &dire_jours(JOURS_ESSAI - self.jours)]),
            Etape::Instable => {
                let n = self.plantages.len();
                let combien = if n > 1 { tf("%1 plantages", &[&n]) } else { t("Un plantage") };
                tf("%1 depuis l'essai commencé %2%3 : %4. Reviens un cran en arrière.", &[&combien, &debut, &note, &noms(&self.plantages).into_iter().map(t).collect::<Vec<_>>().join(", ")])
            }
        }
    }
}
fn dire_jours(n: i64) -> String {
    if n > 1 { tf("%1 jours", &[&n]) } else { t("1 jour") }
}

// ---------------------------------------------------------- Ce qui s'affiche ------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Groupe {
    Faire,
    Tester,
    Fait,
    Eviter,
}
use Groupe::*;
struct Point {
    groupe: Groupe,
    id: String,
    /// Deux lignes peuvent mener au même guide, donc au même essai.
    suivi: String,
    nom: String,
    texte: String,
    bouton: Option<(String, Action)>,
    alerte: bool,
}
fn point(groupe: Groupe, id: &str, nom: &str, texte: String, bouton: Option<(String, Action)>) -> Point {
    Point { groupe, id: id.into(), suivi: id.into(), nom: t(nom), texte, bouton, alerte: false }
}
fn guide(id: &str) -> Option<(String, Action)> {
    Some((t("Guide"), Action::faire(ICI, "voir guide", id)))
}
/// Une page de Windows ou un site, d'après le catalogue ou d'ici.
fn page(texte: &str, adresse: &str) -> Option<(String, Action)> {
    Some((t(texte), Action::faire(ICI, "voir page", adresse)))
}
/// « RX 7900 » : la famille, puis un chiffre parmi ceux-là, puis trois autres.
fn modele(nom: &str, famille: &str, chiffres: &str) -> bool {
    let nom = nom.to_uppercase();
    nom.match_indices(famille).any(|(i, m)| {
        let r = nom[i + m.len()..].as_bytes();
        r.len() >= 4 && chiffres.as_bytes().contains(&r[0]) && r[1..4].iter().all(u8::is_ascii_digit)
    })
}
/// Les Core de 13e et 14e génération des PC fixes ; celles des portables (HX, H, U, P) n'ont pas ce défaut.
fn intel_fragile(processeur: &str) -> bool {
    let p = processeur.to_uppercase();
    p.match_indices('I').any(|(i, _)| {
        let o = &p.as_bytes()[i..];
        o.len() >= 8 && matches!(o[1], b'5' | b'7' | b'9') && &o[2..4] == b"-1" && matches!(o[4], b'3' | b'4') && o[5..8].iter().all(u8::is_ascii_digit) && !o.get(8).is_some_and(|c| b"HUP".contains(c))
    })
}

/// Tous les conseils pour ce PC, avant de tenir compte des essais.
fn points(e: &Etat, pc: &EtatPc, k: &Conseils, a: &Value) -> Vec<Point> {
    let mut v = vec![];
    let s = a.is_object().then(|| stabilite(a)).unwrap_or_default();
    let instable = s.instable;
    let alim = e.lu::<Alimentation>();
    let portable = alim.is_some_and(|a| a.portable);
    let integree = pc.cartes.iter().find(|c| carte_integree(&c.nom));
    let mut carte: Option<&crate::gpu::Branchee> = None;
    for c in pc.cartes.iter().filter(|c| !carte_integree(&c.nom)) {
        if carte.is_none_or(|x| c.memoire > x.memoire) {
            carte = Some(c);
        }
    }
    let puce = ryzen(&pc.processeur);

    // Le PC plante : chercher la cause avant tout le reste.
    if instable || k.bilan("Stabilite", a).is_some() {
        v.push(point(Faire, "Stabilite", "Trouver ce qui fait planter le PC", t("Mémoire, processeur, carte graphique, alimentation : un test à la fois, pour savoir quelle pièce est en cause."), guide("Stabilite")));
    }

    // ---- BIOS ----
    let b = &pc.bios;
    if !b.version.is_empty() {
        let date = b.date.map(|d| dates::dans(" du {0:dd/MM/yyyy}", d)).unwrap_or_default();
        let recent = b.date.is_some_and(|d| dates::ici() - d < 180 * JOUR);
        let texte = if recent {
            tf("Version %1%2 : elle est récente.", &[&b.version, &date])
        } else {
            tf("Tu as la version %1%2. Regarde s'il y a plus récent : une mise à jour règle souvent des plantages.%3", &[&b.version, &date, &if pc.chiffre { t(" Ton disque est chiffré : note d'abord ta clé BitLocker.") } else { String::new() }])
        };
        v.push(point(if recent { Fait } else { Faire }, "Bios", "BIOS à jour", texte, Some((t("Vérifier"), Action::Aller(Page::Maj)))));
    }
    if let Some(actuelle) = pc.barrettes.iter().map(|b| b.actuelle).filter(|n| *n > 0).min() {
        let annoncee = pc.barrettes.iter().filter_map(|b| vitesse_annoncee(&b.reference)).min();
        let base = pc.barrettes.iter().map(|b| b.base).max().unwrap_or(0);
        let pleine = "Mémoire à pleine vitesse (EXPO ou XMP)";
        match annoncee {
            Some(n) if actuelle >= n - 50 => v.push(point(Fait, "Memoire", pleine, tf("Elle tourne à %1 MHz, la vitesse annoncée par le fabricant.", &[&actuelle]), None)),
            Some(n) if !portable => v.push(point(Faire, "Memoire", "Mémoire bridée (EXPO ou XMP)", tf("Elle tourne à %1 MHz, alors qu'elle est faite pour %2. C'est souvent le réglage qui rapporte le plus.", &[&actuelle, &n]), guide("Memoire"))),
            _ if actuelle > base => v.push(point(Fait, "Memoire", pleine, tf("Elle tourne à %1 MHz, au-dessus de sa vitesse de base (%2).", &[&actuelle, &base]), None)),
            _ if !portable => v.push(point(Faire, "Memoire", "Vitesse de la mémoire (EXPO ou XMP)", tf("Elle tourne à %1 MHz. Si la boîte annonce plus, active EXPO ou XMP dans le BIOS.", &[&actuelle]), guide("Memoire"))),
            _ => {}
        }
    }
    let nom = carte.map_or("", |c| &c.nom);
    let radeon = modele(nom, "RX ", "5679");
    if let Some(c) = carte.filter(|c| c.memoire >= 2048 && (radeon || modele(nom, "RTX ", "3456789") || nom.to_lowercase().contains("arc"))) {
        v.push(if c.rebar() {
            point(Fait, "Rebar", "Resizable BAR", tf("Actif : le processeur voit toute la mémoire de la carte graphique (%1 Go).", &[&(c.memoire as f64 / 1024.0).round_ties_even()]), None)
        } else {
            point(Faire, "Rebar", "Resizable BAR", t("Coupé. L'activer donne quelques FPS de plus dans beaucoup de jeux."), if portable { None } else { guide("Rebar") })
        });
    }
    let nom_sb = "Démarrage sécurisé (Secure Boot)";
    if pc.secure_boot {
        v.push(point(Fait, "SecureBoot", nom_sb, t("Actif : VALORANT, Battlefield 6 et les tournois Fortnite le demandent."), None));
    } else if pc.uefi {
        v.push(point(Faire, "SecureBoot", nom_sb, t("Coupé. VALORANT, Battlefield 6 et les tournois Fortnite le demandent. Inutile si tu n'y joues pas."), guide("SecureBoot")));
    }

    // ---- Windows ----
    if pc.hags_possible {
        let nom = "Planification graphique (HAGS)";
        v.push(if pc.hags {
            point(Fait, "Hags", nom, t("Active : la carte graphique gère elle-même sa file d'attente."), None)
        } else {
            point(Faire, "Hags", nom, t("Coupée. Elle est nécessaire à la génération d'images de NVIDIA, et sinon presque sans effet. Demande un redémarrage."), page("Ouvrir le réglage", "ms-settings:display-advancedgraphics"))
        });
    }
    let regle = |id: &str| e.lu::<Reglages>().map(|r| r.lu(id)).filter(|l| *l != Lu::Inconnu);
    let couper = |id: &str| Some((t("Couper"), Action::ReglerWindows(vec![(id.into(), Voulu::Desactive)])));
    match regle("AccelerationSouris") {
        Some(Lu::Desactive) => v.push(point(Fait, "Souris", "Accélération de la souris", t("Coupée : le même geste donne toujours le même déplacement."), None)),
        Some(_) => v.push(point(Faire, "Souris", "Accélération de la souris", t("Active : le pointeur va plus loin quand tu bouges vite, ce qui gêne pour viser."), couper("AccelerationSouris"))),
        None => {}
    }
    match regle("DemarrageRapide") {
        Some(Lu::Desactive) => v.push(point(Fait, "DemarrageRapide", "Démarrage rapide de Windows", t("Coupé : « Arrêter » éteint vraiment Windows, ce qui évite des bugs de pilotes."), None)),
        Some(_) => v.push(point(if instable { Faire } else { Tester }, "DemarrageRapide", "Démarrage rapide de Windows", t("Actif : « Arrêter » garde les pilotes en mémoire, et leurs bugs avec. À couper si le PC plante au réveil ou au démarrage."), couper("DemarrageRapide"))),
        None => {}
    }
    if let Some(plan) = alim.and_then(|a| a.plans.iter().find(|p| p.actif)) {
        let (id, nom) = (plan.id.to_lowercase(), plan.nom.to_lowercase());
        let (groupe, texte) = if id == NORMAL {
            (Fait, "« %1 » suffit, même pour jouer. Les plans « Ultimate » chauffent plus, sans FPS en plus.")
        } else if id == ECONOME {
            (Faire, "« %1 » bride le processeur, donc moins de FPS en jeu. « Utilisation normale » est conseillé.")
        } else if id == PUISSANT || nom.contains("ultimate") || nom.contains("performance") {
            (Faire, "« %1 » chauffe plus, sans gain visible en jeu. « Utilisation normale » est conseillé.")
        } else {
            (Tester, "« %1 » a été ajouté par un logiciel ou par le fabricant. « Utilisation normale » suffit en général, même pour jouer.")
        };
        v.push(point(groupe, "Plan", "Plan d'alimentation", tf(texte, &[&plan.nom]), (groupe != Fait).then(|| (t("Changer"), Action::Aller(Page::Alimentation)))));
    }
    let nom_noyau = "Isolation du noyau (intégrité de la mémoire)";
    v.push(if pc.noyau {
        point(Tester, "Noyau", nom_noyau, t("Active : Windows est mieux protégé, contre quelques % de FPS. La garder est plus sûr. Certains anti-triche la demandent."), page("Ouvrir le réglage", "windowsdefender://coreisolation"))
    } else {
        point(Fait, "Noyau", nom_noyau, t("Coupée : un peu plus de FPS, un peu moins de protection contre les faux pilotes."), None)
    });

    // ---- Réglages avancés, un par un, avec un suivi ----
    if !portable {
        let attendre = if instable { t(" À faire une fois le PC stable.") } else { String::new() };
        let nom_puce = "Puce graphique intégrée";
        if let (Some(i), Some(_)) = (integree, carte) {
            v.push(point(Tester, "Integree", nom_puce, tf("« %1 » est active en plus de ta carte. La couper enlève un pilote et libère un peu de mémoire.", &[&i.nom]), guide("Integree")));
        } else if carte.is_some() && k.essaye("Integree") {
            let fini = !k.anciens("Integree").is_empty();
            v.push(point(if fini { Fait } else { Tester }, "Integree", nom_puce, tf("Elle est coupée%1.", &[&if fini { String::new() } else { t(" : démarre le suivi dans le guide, pour voir si le PC reste stable") }]), guide("Integree")));
        }
        if puce.serie.is_some() {
            v.push(point(Tester, "UndervoltCpu", "Undervolt du processeur", tf("Moins de chaleur, et des fréquences mieux tenues.%1", &[&attendre]), guide("UndervoltCpu")));
        } else if intel_fragile(&pc.processeur) {
            v.push(point(Faire, "Intel", "Réglages d'usine Intel", t("Les Core de 13e et 14e génération peuvent s'abîmer avec un ancien BIOS. Mets-le à jour, puis choisis « Intel Default Settings » dans le BIOS."), Some((t("Vérifier"), Action::Aller(Page::Maj)))));
        }
        match carte.map(|c| c.marque) {
            Some("AMD") if radeon => v.push(point(Tester, "UndervoltAmd", "Undervolt de la carte graphique", tf("Moins de chaleur et de bruit, avec autant de FPS ou un peu plus. Puis la mémoire.%1", &[&attendre]), guide("UndervoltAmd"))),
            Some("NVIDIA") if nom.contains("RTX") || nom.contains("GTX 1") => v.push(point(Tester, "UndervoltNvidia", "Undervolt de la carte graphique", tf("Moins de chaleur et de bruit, avec autant de FPS.%1", &[&attendre]), guide("UndervoltNvidia"))),
            _ => {}
        }
        v.push(point(Tester, "TimingsRam", "Timings de la mémoire", tf("En tout dernier : %1, et beaucoup de tests.%2", &[&t(if puce.x3d { "quelques % au mieux avec un processeur X3D" } else { "quelques % de FPS" }), &attendre]), guide("TimingsRam")));
    }
    for c in liste(&k.textes["Eviter"]) {
        if (vrai(&c["X3D"]) && !puce.bride) || (vrai(&c["Ryzen"]) && (puce.serie.is_none() || puce.bride)) {
            continue;
        }
        let g = mot(&c["Guide"]);
        let bouton = if !g.is_empty() { guide(&g) } else { Some(mot(&c["Reglage"])).filter(|r| !r.is_empty()).map(|r| (t("Voir"), Action::faire(ICI, "voir reglage", r))) };
        let id = mot(&c["Id"]);
        v.push(Point { suivi: if g.is_empty() { id.clone() } else { g }, id, groupe: Eviter, nom: dit(&mot(&c["Nom"])), texte: dit(&mot(&c["Texte"])), bouton, alerte: false });
    }
    v
}
/// Un essai en cours change le texte de sa ligne. Réussi, il la fait passer dans « Déjà fait ».
fn suivre(mut p: Point, k: &Conseils, a: &Value) -> Point {
    if let Some(b) = k.bilan(&p.suivi, a) {
        p.texte = b.dire();
        p.alerte = b.etat == Etape::Instable;
        if b.etat == Etape::Stable {
            p.groupe = Fait;
        }
        if let Some(x) = &mut p.bouton {
            x.0 = t("Suivi");
        }
    }
    p
}
/// Tout ce qu'il faut pour montrer les conseils.
fn lus(e: &Etat) -> Option<(&EtatPc, &Conseils, &Value)> {
    const RIEN: &Value = &Value::Null;
    Some((e.lu::<EtatPc>()?, e.lu::<Conseils>()?, e.lu::<Evenements>().map_or(RIEN, |x| &x.a)))
}
/// Ce qu'il y a à faire sur ce PC, pour la fenêtre « Réglages conseillés » : clé, nom, texte. Vide tant que le PC n'a pas été lu : `Action::faire(Page::Conseils, "voir lire", Null)` le demande.
#[allow(dead_code)]
pub fn a_faire(e: &Etat) -> Vec<(String, String, String)> {
    let Some((pc, k, a)) = lus(e) else { return vec![] };
    points(e, pc, k, a).into_iter().filter(|p| p.groupe == Faire).map(|p| (p.id, p.nom, p.texte)).collect()
}
fn ligne_stabilite(e: &Etat) -> Ligne {
    let ev = e.lu::<Evenements>();
    let a = ev.map(|x| &x.a).filter(|a| a.is_object());
    let (titre, texte, icone, ton) = match a.map(|a| (a, stabilite(a))) {
        None if ev.is_some_and(|x| x.ratee) => (t("Stabilité du PC"), t("Le journal de Windows n'a pas répondu. Réessaie dans l'onglet Événements."), '\u{e95e}', Ton::Discret),
        None => (t("Stabilité du PC"), t("Lecture du journal de Windows..."), '\u{e95e}', Ton::Discret),
        Some((a, s)) => dire_stabilite(a, &s),
    };
    Ligne::nouvelle(titre, texte).signe(icone, ton).bouton(B::simple(t("Voir les événements"), Action::Aller(Page::Evenements)))
}
fn dire_stabilite(a: &Value, s: &Stabilite) -> (String, String, char, Ton) {
    let depuis = dates::jour(s.depuis);
    match s.dernier {
        _ if !s.stable && !s.instable => (t("Aucun plantage pour l'instant"), tf("Le journal de Windows commence le %1 : c'est trop court pour être sûr. Attends 2 semaines sans plantage avant d'essayer les réglages avancés.", &[&depuis]), '\u{e95e}', Ton::Discret),
        None => (t("Ton PC est stable"), tf("Aucun plantage depuis le %1. Tu peux essayer les réglages avancés, un seul à la fois.", &[&depuis]), '\u{e95e}', Ton::Bien),
        Some(_) if s.stable => (t("Ton PC est stable"), tf("Aucun plantage depuis %1 jours. Tu peux essayer les réglages avancés, un seul à la fois.", &[&s.jours]), '\u{e95e}', Ton::Bien),
        Some(d) => {
            let n = liste(&a["Plantages"]).iter().filter(|p| ["EcranBleu", "Arret", "Bouton"].contains(&mot(&p["Type"]).as_str())).count();
            let quoi = match n {
                0 => t("Des erreurs matérielles"),
                1 => t("Un arrêt brutal ou écran bleu"),
                _ => tf("%1 arrêts brutaux ou écrans bleus", &[&n]),
            };
            (t("Ton PC n'est pas encore stable"), tf("%1 depuis le %2, le dernier plantage %3. Cherche d'abord la cause : sinon, impossible de savoir si un nouveau réglage est fautif.", &[&quoi, &depuis, &dates::moment(d)]), '\u{e7ba}', Ton::Alerte)
        }
    }
}

// ------------------------------------------------- Le guide et le suivi d'un essai ------

fn fiche_guide(pc: &EtatPc, k: &Conseils, a: &Value, id: &str, suivi: bool) -> Option<Fiche> {
    let g = &k.textes["Guides"][id];
    if !g.is_object() {
        return None;
    }
    let dire = |v: &Value| dit(&mot(v));
    let ouvrir = |b: &Value| B::simple(dire(&b["Texte"]), Action::faire(ICI, "voir page", mot(&b["Adresse"])));
    let mut blocs = vec![];
    let risques = liste(&g["Risques"]);
    if !risques.is_empty() {
        let v = risques.iter().map(|r| {
            let l = Ligne::nouvelle(dire(&r["Nom"]), dire(&r["Detail"]));
            if r["Bouton"].is_object() { l.bouton(ouvrir(&r["Bouton"])) } else { l }
        });
        blocs.extend([Bloc::Groupe(t("Les risques")), Bloc::Lignes(v.collect()), Bloc::Groupe(t("Comment faire"))]);
    }
    let mut lignes = vec![];
    if vrai(&g["Bios"]) {
        let carte = pc.bios.carte();
        lignes.push(Ligne::nouvelle(t("Où ça se trouve sur ta carte mère"), tf("%1. Chaque BIOS range ses menus à sa façon.", &[&carte])).bouton(B::simple(t("Chercher"), Action::faire(ICI, "voir page", chercher(&format!("{carte} BIOS {}", dire(&g["Bios"])))))));
        if pc.chiffre {
            lignes.push(Ligne::nouvelle(t("D'abord : note ta clé BitLocker"), t("Ton disque est chiffré. Après un changement dans le BIOS, Windows peut la demander pour démarrer.")).bouton(B::simple(t("Voir ma clé"), Action::faire(ICI, "voir page", PAGE_CLE))));
        }
    }
    let faits = k.faits(id);
    let s = a.is_object().then(|| stabilite(a));
    for (n, etape) in liste(&g["Etapes"]).into_iter().enumerate() {
        let (cle, nom, mut detail) = (mot(&etape["Nom"]), dire(&etape["Nom"]), dire(&etape["Detail"]));
        let seule = vrai(&etape["Stable"]);
        let mut faite = faits.contains(&cle);
        if seule {
            faite = s.as_ref().is_some_and(|s| s.stable);
            if let Some(s) = s.as_ref().filter(|_| !faite) {
                detail += &tf(" Pour l'instant : %1.", &[&if s.jours > 0 { dire_jours(s.jours) } else { t("moins d'un jour") }]);
            }
        }
        let l = Ligne::nouvelle(format!("{}. {nom}", n + 1), detail);
        lignes.push(if etape["Bouton"].is_object() {
            l.bouton(ouvrir(&etape["Bouton"]))
        } else if vrai(&g["SansCases"]) {
            l
        } else {
            let l = l.droite(Droite::Bascule(Some(faite), tf("Fait : %1", &[&nom]), Action::faire(ICI, "etape", json!([id, cle, !faite])))).si(!seule);
            if seule { l.note(t("Coché par l'application"), Ton::Discret) } else { l }
        });
    }
    if vrai(&g["Souci"]) {
        lignes.push(Ligne::nouvelle(t("Revenir en arrière"), dire(&g["Souci"])));
    }
    blocs.push(Bloc::Lignes(lignes));

    let mut f = Fiche { titre: dire(&g["Nom"]), texte: dire(&g["Intro"]), ..Default::default() };
    if vrai(&g["Bios"]) && pc.uefi {
        f.boutons.push((t("Redémarrer dans le BIOS"), false, Action::faire(ICI, "voir bios", Value::Null)));
    }
    if g["Page"].is_object() {
        f.boutons.push((dire(&g["Page"]["Texte"]), true, Action::faire(ICI, "voir page", mot(&g["Page"]["Adresse"]))));
    }
    if vrai(&g["Exemple"]) {
        let bilan = k.bilan(id, a);
        let mut v = vec![];
        if let Some(b) = &bilan {
            let nom = match b.etat {
                Etape::EnCours => "Essai en cours",
                Etape::Stable => "Réglage stable",
                Etape::Instable => "Essai raté",
            };
            let ton = if b.etat == Etape::Instable { Ton::Alerte } else { Ton::Discret };
            v.push(Bloc::Lignes(vec![Ligne::nouvelle(t(nom), b.dire()).ton(ton).bouton(B::simple(t("Arrêter"), Action::faire(ICI, "arreter", id)))]));
        }
        let encore = if bilan.is_some() { t("Note-le et relance un essai : le compte repart de zéro. ") } else { String::new() };
        let regle = t("Ce que tu as réglé");
        v.push(Bloc::Lignes(vec![Ligne::nouvelle(if bilan.is_some() { t("Tu as changé quelque chose ?") } else { regle.clone() }, tf("%1Par exemple : %2.", &[&encore, &dire(&g["Exemple"])]))]));
        v.push(Bloc::Champ(NOTE, regle, 420.0, vec![]));
        let anciens: Vec<Ligne> = k.anciens(id).into_iter().map(|x| {
            let jour = |c: &str| dates::jour(crate::ecrans_bleus::quand(x, c));
            let note = mot(&x["Note"]);
            let noms = if vrai(&x["Plantages"]) { mot(&x["Noms"]).split(", ").map(t).collect::<Vec<_>>().join(", ") } else { t("aucun plantage") };
            Ligne::nouvelle(if note.is_empty() { t("Sans précision") } else { tf("« %1 »", &[&note]) }, tf("Du %1 au %2 : %3.", &[&jour("Debut"), &jour("Fin"), &noms]))
        }).collect();
        if !anciens.is_empty() {
            v.extend([Bloc::Groupe(t("Essais d'avant")), Bloc::Lignes(anciens)]);
        }
        f.feuilles = vec![Feuille { nom: t("Étapes"), icone: Some('\u{e9d5}'), blocs, vide: String::new() }, Feuille { nom: t("Suivi"), icone: Some('\u{e9d9}'), blocs: v, vide: String::new() }];
        f.ouverte = suivi as usize;
        f.boutons.push((t(if bilan.is_some() { "Relancer un essai" } else { "Démarrer le suivi" }), true, Action::faire(ICI, "demarrer", id)));
    } else {
        f.blocs = blocs;
    }
    f.boutons.push((t("Fermer"), false, Action::FermerVolet));
    Some(f)
}

type Lecture = (Conseils, EtatPc, Option<(Savoir, Value)>);
#[derive(Default)]
pub struct Ici {
    en_cours: bool,
    /// Un guide demandé avant que le PC ait été lu.
    guide: Option<(String, bool)>,
}
impl Ici {
    /// Lit ce qui manque, à part. Le PC n'est lu qu'une fois : il ne change pas sans redémarrer.
    fn lire(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| !self.en_cours && lus(c.e).is_none()) else { return };
        self.en_cours = true;
        let (pc, ev) = (c.e.lu::<EtatPc>().cloned(), c.e.lu::<Evenements>().is_none());
        c.faire("lu", move || -> Lecture { (Conseils::lire(&d), pc.unwrap_or_else(materiel_pc::lire), ev.then(|| (Savoir::lire(&d), d.lire(FICHIER)))) });
    }
    fn guider(&mut self, id: &str, suivi: bool, c: &mut Ctx) {
        let Some((pc, k, a)) = lus(c.e) else {
            self.guide = Some((id.into(), suivi));
            return self.lire(c);
        };
        let note = mot(&k.suivi[id]["Note"]);
        if let Some(f) = fiche_guide(pc, k, a, id, suivi) {
            c.e.champs.insert(NOTE, note);
            c.fiche(f);
        }
    }
    /// Change le suivi, puis l'enregistre.
    fn noter(&mut self, c: &mut Ctx, f: impl FnOnce(&mut Conseils, &Value)) {
        let a = c.e.lu::<Evenements>().map(|x| x.a.clone()).unwrap_or_default();
        let d = c.dossier();
        let Some(k) = c.e.lu_mut::<Conseils>() else { return };
        f(k, &a);
        if let Some(Err(x)) = d.map(|d| d.ecrire(SUIVI, &k.suivi)) {
            c.dire(tf("Ce choix n'a pas pu être enregistré : %1", &[&x]));
        }
    }
}
/// Demande à l'onglet Événements une analyse, si la sienne date.
fn analyser(c: &mut Ctx) {
    c.agir(Action::faire(Page::Evenements, "voir analyse", Value::Null));
}

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.lire(c);
        if !self.en_cours {
            analyser(c);
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let mut p = Contenu { intro: t("Ce qui vaut le coup dans le BIOS et dans Windows, vérifié sur ce PC. L'application ne touche jamais au BIOS : elle t'explique quoi faire, puis surveille si le PC reste stable."), parties: vec![Partie::lignes("", vec![ligne_stabilite(e)])], ..Default::default() };
        let Some((pc, k, a)) = lus(e) else {
            p.parties.push(Partie::nouvelle("", vec![Bloc::Texte(t("Lecture en cours..."), Ton::Discret)]));
            return p;
        };
        let points: Vec<Point> = points(e, pc, k, a).into_iter().map(|p| suivre(p, k, a)).collect();
        for (groupe, titre, signe, ton) in [(Faire, "À faire ou à vérifier", '\u{e7c1}', Ton::Alerte), (Tester, "À tester, un par un", '\u{e90f}', Ton::Accent), (Fait, "Déjà fait", '\u{e73e}', Ton::Bien), (Eviter, "Déconseillé", '\u{e711}', Ton::Grave)] {
            let lignes: Vec<Ligne> = points.iter().filter(|p| p.groupe == groupe).map(|p| {
                let l = Ligne::nouvelle(&p.nom, &p.texte).signe(signe, ton).ton(if p.alerte { Ton::Alerte } else { Ton::Discret });
                match &p.bouton {
                    Some((texte, a)) => l.bouton(B::simple(texte.clone(), a.clone()).nom(format!("{texte} : {}", p.nom))),
                    None => l,
                }
            }).collect();
            if !lignes.is_empty() {
                p.parties.push(Partie::lignes(t(titre), lignes));
            }
        }
        p
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        let texte = mot(v);
        match quoi {
            "voir guide" => self.guider(&texte, false, c),
            "voir lire" => {
                self.lire(c);
                analyser(c);
            }
            "voir page" => {
                // Rien d'autre qu'une page de Windows ou un site.
                if texte.starts_with("https://") {
                    c.page_web(&texte);
                } else if ["windowsdefender://", "ms-settings:"].iter().any(|x| texte.starts_with(x)) {
                    c.ouvrir(&t("la page"), &texte, "", "");
                }
            }
            "voir reglage" => {
                let nom = c.e.lu::<Reglages>().and_then(|r| r.catalogue.trouver(&texte)).map(|r| r.nom_affiche());
                let n = nom.and_then(|nom| c.e.index.iter().position(|x| x.page == Page::Reglages && x.titre == nom));
                c.agir(n.map_or(Action::Aller(Page::Reglages), Action::AllerA));
            }
            "voir bios" => {
                let chiffre = c.e.lu::<EtatPc>().is_some_and(|p| p.chiffre);
                let suite = if chiffre { t(" Ton disque est chiffré : note ta clé BitLocker avant de changer quoi que ce soit.") } else { String::new() };
                c.fiche(Fiche {
                    titre: t("Redémarrer dans le BIOS ?"),
                    texte: tf("Windows ferme toutes tes applis, puis le PC s'ouvre directement dans le BIOS. Enregistre ton travail avant. Pour en sortir sans rien changer, choisis « Exit without saving ».%1", &[&suite]),
                    boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Redémarrer maintenant"), true, Action::faire(ICI, "bios", Value::Null))],
                    ..Default::default()
                });
            }
            "bios" => {
                c.fermer_fiche();
                c.admin("bios", &t("Le PC va redémarrer dans le BIOS..."), "bios", Value::Null);
            }
            "etape" => {
                let (id, etape, faite) = (mot(&v[0]), mot(&v[1]), v[2] == true);
                self.noter(c, |k, _| k.cocher(&id, &etape, faite));
                let ecrit = c.e.champ(NOTE).to_string();
                self.guider(&id, false, c);
                // La case ne doit pas effacer ce qui vient d'être écrit dans l'autre feuille.
                c.e.champs.insert(NOTE, ecrit);
            }
            "arreter" => {
                self.noter(c, |k, a| k.arreter(&texte, a));
                self.guider(&texte, true, c);
            }
            "demarrer" => {
                let note = c.e.champ(NOTE).to_string();
                self.noter(c, |k, a| k.demarrer(&texte, &note, a));
                c.fermer_fiche();
                c.dire(t("Suivi démarré : l'application compte les plantages à partir de maintenant."));
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "lu" => {
                self.en_cours = false;
                let Some((k, pc, ev)) = prendre::<Lecture>(r) else { return };
                c.e.poser(k);
                c.e.poser(pc);
                if let Some((savoir, a)) = ev.filter(|_| c.e.lu::<Evenements>().is_none()) {
                    c.e.poser(Evenements { a, savoir, ..Default::default() });
                }
                if c.e.page == ICI {
                    analyser(c);
                }
                if let Some((id, suivi)) = self.guide.take() {
                    self.guider(&id, suivi, c);
                }
            }
            "bios" => match prendre::<Rendu<Value>>(r) {
                Some(Err(x)) if crate::admin::refuse(&x) => c.dire(x),
                Some(Err(_)) => c.dire(t("Windows n'a pas pu ouvrir le BIOS. Redémarre le PC et appuie plusieurs fois sur Suppr ou F2.")),
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::app::Messager;
    use crate::donnees::Dossier;
    use crate::energie::Plan;
    use crate::gpu::Branchee;
    use crate::journal::dossier_essai;
    use crate::materiel_pc::{Barrette, Bios};

    fn barrette(reference: &str, base: i64, actuelle: i64) -> Barrette {
        Barrette { reference: reference.into(), base, actuelle }
    }
    fn carte(nom: &str, marque: &'static str, memoire: u64, visible: u64) -> Branchee {
        Branchee { nom: nom.into(), marque, memoire, visible }
    }
    fn amd() -> EtatPc {
        let b = barrette("CMH32GX5M2B6000Z30", 4800, 6000);
        EtatPc {
            processeur: "AMD Ryzen 7 7800X3D 8-Core Processor".into(),
            hags_possible: true,
            hags: true,
            uefi: true,
            secure_boot: true,
            barrettes: vec![b.clone(), b],
            cartes: vec![carte("AMD Radeon(TM) Graphics", "AMD", 512, 256), carte("AMD Radeon RX 7900 XTX", "AMD", 24560, 32768)],
            bios: Bios { marque: "ASRock".into(), modele: "B650M-HDV/M.2".into(), version: "3.50".into(), date: dates::lire("2025-09-01T00:00:00") },
            ..Default::default()
        }
    }
    fn intel() -> EtatPc {
        EtatPc {
            processeur: "Intel(R) Core(TM) i7-14700K".into(),
            intel: true,
            hags_possible: true,
            noyau: true,
            uefi: true,
            barrettes: vec![barrette("F5-6000J3038F16G", 4800, 4800)],
            cartes: vec![carte("NVIDIA GeForce RTX 4070", "NVIDIA", 12282, 256)],
            bios: Bios { marque: "ASUS".into(), modele: "Z790-P".into(), version: "1801".into(), date: Some(dates::ce_matin() - 20 * JOUR) },
            ..Default::default()
        }
    }
    fn plantage(genre: &str, jours: f64, code: &str) -> Value {
        json!({ "Type": genre, "Date": dates::iso(dates::ici() - (jours * 86400.0) as i64), "Code": code, "Nombre": 1 })
    }
    fn analyse(depuis: i64, plantages: Vec<Value>) -> Value {
        json!({ "Date": dates::iso(dates::ici()), "Depuis": dates::iso(dates::ici() - depuis * JOUR), "Complet": true, "Plantages": plantages, "Groupes": [] })
    }
    struct Essai {
        e: Etat,
        o: Ici,
        m: Messager,
        dit: String,
        fiche: Option<Fiche>,
        actions: Vec<Action>,
    }
    impl Essai {
        fn nouveau() -> Essai {
            crate::langue::forcer(None);
            let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-conseils-{}", std::process::id())));
            let mut e = Etat::nouveau(None, d.donnee("absent.json"));
            e.dossier = Some(d);
            e.poser(Conseils::lire(&dossier_essai()));
            e.lu_mut::<Conseils>().unwrap().suivi = json!({});
            Essai { e, o: Ici::default(), m: Messager::muet(), dit: String::new(), fiche: None, actions: vec![] }
        }
        fn pc(&mut self, pc: EtatPc, souris: Lu, rapide: Lu, plan: &str, portable: bool, a: Value) {
            self.e.poser(pc);
            self.e.poser(Alimentation { portable, plans: vec![Plan { id: plan.into(), nom: "Mon plan".into(), actif: true, ..Default::default() }], ..Default::default() });
            self.e.poser(Reglages { etats: [("AccelerationSouris".to_string(), souris), ("DemarrageRapide".to_string(), rapide)].into(), ..Default::default() });
            self.e.poser(Evenements { a, ..Default::default() });
        }
        fn agir(&mut self, quoi: &str, v: Value) {
            let mut c = Ctx::nouveau(&mut self.e, ICI, &self.m);
            self.o.agir(quoi, &v, &mut c);
            self.actions.clear();
            for s in std::mem::take(&mut c.suites) {
                match s {
                    Suite::Dire(s) => self.dit = s,
                    Suite::Fiche(f) | Suite::Question(f) => self.fiche = Some(*f),
                    Suite::FermerVolet => self.fiche = None,
                    Suite::Agir(a) => self.actions.push(a),
                    Suite::Ouvrir(_, cible, _, _) => self.dit = cible,
                    Suite::Copier(_) => {}
                }
            }
        }
        fn clic(&mut self, a: &Action) {
            let Action::Faire(ICI, quoi, v) = a else { panic!("{a:?}") };
            self.agir(quoi, v.clone());
        }
        fn groupe(&self, titre: &str) -> Vec<Ligne> {
            let p = self.o.page(&self.e);
            p.parties.into_iter().filter(|p| p.titre == titre).flat_map(|p| p.blocs).filter_map(|b| if let Bloc::Lignes(v) = b { Some(v) } else { None }).flatten().collect()
        }
        fn noms(&self, titre: &str) -> String {
            self.groupe(titre).iter().map(|l| l.titre.clone()).collect::<Vec<_>>().join(", ")
        }
        fn detail(&self, titre: &str, nom: &str) -> String {
            self.groupe(titre).into_iter().find(|l| l.titre == nom).map(|l| l.detail).unwrap_or_else(|| panic!("{nom} n'est pas dans {titre}"))
        }
        fn bouton(&self, titre: &str, nom: &str) -> B {
            let l = self.groupe(titre).into_iter().find(|l| l.titre == nom).unwrap();
            let Droite::Bouton(b) = &l.droite[0] else { panic!() };
            b.clone()
        }
        /// Les lignes de la feuille demandée, ou de la fiche.
        fn lignes(&self, feuille: usize) -> Vec<Ligne> {
            let f = self.fiche.as_ref().unwrap();
            f.feuilles.get(feuille).map_or(&f.blocs, |x| &x.blocs).iter().filter_map(|b| if let Bloc::Lignes(v) = b { Some(v.clone()) } else { None }).flatten().collect()
        }
        fn droite(&self, feuille: usize, debut: &str) -> Droite {
            self.lignes(feuille).into_iter().find(|l| l.titre.starts_with(debut)).unwrap().droite[0].clone()
        }
        fn stabilite(&self) -> Ligne {
            ligne_stabilite(&self.e)
        }
    }
    const FAIRE: &str = "À faire ou à vérifier";
    const TESTER: &str = "À tester, un par un";
    const FAIT: &str = "Déjà fait";
    const EVITER: &str = "Déconseillé";

    #[test]
    fn guides_complets() {
        let k = Conseils::lire(&dossier_essai());
        let v = k.textes["Guides"].as_object().unwrap();
        assert!(v.len() >= 11);
        for (id, g) in v {
            let r = liste(&g["Risques"]);
            let mut noms: Vec<String> = liste(&g["Etapes"]).iter().map(|x| mot(&x["Nom"])).collect();
            assert!(vrai(&g["Nom"]) && vrai(&g["Intro"]) && noms.len() >= if r.is_empty() { 4 } else { 3 } && noms.iter().all(|n| !n.is_empty()) && r.iter().all(|r| vrai(&r["Nom"]) && vrai(&r["Detail"])), "{id}");
            noms.sort();
            noms.dedup();
            assert_eq!(noms.len(), liste(&g["Etapes"]).len(), "{id}");
        }
    }
    #[test]
    fn un_pc_amd() {
        let mut x = Essai::nouveau();
        x.pc(amd(), Lu::Desactive, Lu::Desactive, NORMAL, false, analyse(90, vec![plantage("EcranBleu", 1.2, "0x9F"), plantage("Arret", 30.0, "")]));
        let s = x.stabilite();
        assert!(s.titre == "Ton PC n'est pas encore stable" && s.detail.starts_with("2 arrêts brutaux ou écrans bleus depuis le ") && s.detail.contains(". Cherche d'abord la cause"), "{s:?}");
        assert_eq!(x.noms(FAIRE), "Trouver ce qui fait planter le PC, BIOS à jour");
        assert_eq!(x.noms(FAIT), "Mémoire à pleine vitesse (EXPO ou XMP), Resizable BAR, Démarrage sécurisé (Secure Boot), Planification graphique (HAGS), Accélération de la souris, Démarrage rapide de Windows, Plan d'alimentation, Isolation du noyau (intégrité de la mémoire)");
        assert_eq!(x.noms(TESTER), "Puce graphique intégrée, Undervolt du processeur, Undervolt de la carte graphique, Timings de la mémoire");
        assert!(x.detail(TESTER, "Undervolt du processeur").ends_with("une fois le PC stable."));
        assert_eq!(x.noms(EVITER), "Boost +200 MHz et Scalar x10, Désactiver l'IOMMU, Couper Defender, SmartScreen ou l'UAC");
        assert!(!x.detail(FAIRE, "BIOS à jour").contains("BitLocker") && x.detail(EVITER, "Boost +200 MHz et Scalar x10").starts_with("Ton processeur est bridé d'usine"));
        assert_eq!(x.bouton(FAIRE, "BIOS à jour").action, Action::Aller(Page::Maj));
        assert_eq!(a_faire(&x.e).iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["Stabilite", "Bios"]);

        // Le guide et ses étapes.
        x.clic(&x.bouton(TESTER, "Undervolt du processeur").action);
        let l = x.lignes(0);
        assert_eq!((l.len(), format!("{} | {}", l[0].titre, l[0].detail)), (10, "Où ça se trouve sur ta carte mère | ASRock B650M-HDV/M.2. Chaque BIOS range ses menus à sa façon.".into()));
        assert_eq!(l[9].titre, "Revenir en arrière");
        assert!(l[1].inactif && l[1].detail.ends_with(" Pour l'instant : 1 jour.") && matches!(l[1].droite[0], Droite::Bascule(Some(false), ..)), "{:?}", l[1]);
        let Droite::Bouton(b) = x.droite(0, "Où ") else { panic!() };
        x.clic(&b.action);
        assert_eq!(x.dit, "https://www.google.com/search?q=ASRock%20B650M-HDV%2FM.2%20BIOS%20Curve%20Optimizer");
        for debut in ["2. ", "3. ", "3. "] {
            let Droite::Bascule(_, _, a) = x.droite(0, debut) else { panic!() };
            x.clic(&a);
        }
        let lu = x.e.dossier.clone().unwrap().lire(SUIVI);
        assert_eq!(lu["UndervoltCpu"]["Faits"], json!(["BIOS à jour"]));
        assert_eq!(x.lignes(1).iter().map(|l| format!("{} ({})", l.titre, l.detail)).collect::<Vec<_>>(), ["Ce que tu as réglé (Par exemple : -10 sur tous les cœurs.)"]);

        // Un essai : commencé, raté, recommencé, réussi, arrêté.
        let finir = |x: &Essai| x.fiche.as_ref().unwrap().boutons.iter().find(|b| b.1).cloned().unwrap();
        assert_eq!(finir(&x).0, "Démarrer le suivi");
        x.e.champs.insert(NOTE, " -10 ".into());
        x.clic(&finir(&x).2);
        assert!(x.fiche.is_none() && x.dit.starts_with("Suivi démarré"));
        let d = x.detail(TESTER, "Undervolt du processeur");
        assert!(d.starts_with("Essai commencé aujourd'hui à ") && d.ends_with(" avec « -10 ». Aucun plantage pour l'instant : encore 14 jours pour être sûr."), "{d}");
        assert_eq!(x.bouton(TESTER, "Undervolt du processeur").texte, "Suivi");
        x.e.poser(Evenements { a: analyse(90, vec![plantage("EcranBleu", -0.01, "0x124")]), ..Default::default() });
        let l = x.groupe(TESTER).into_iter().find(|l| l.titre == "Undervolt du processeur").unwrap();
        assert!(l.ton == Ton::Alerte && l.detail.starts_with("Un plantage depuis l'essai commencé ") && l.detail.ends_with(" avec « -10 » : écran bleu. Reviens un cran en arrière."), "{l:?}");
        x.agir("voir guide", json!("UndervoltCpu"));
        assert_eq!(x.lignes(1).iter().map(|l| l.titre.clone()).collect::<Vec<_>>(), ["Essai raté", "Tu as changé quelque chose ?"]);
        x.e.champs.insert(NOTE, "-5".into());
        x.clic(&finir(&x).2);
        let lu = x.e.dossier.clone().unwrap().lire(SUIVI);
        let s = &lu["UndervoltCpu"];
        assert_eq!((mot(&s["Note"]), mot(&s["Anciens"][0]["Note"]), &s["Anciens"][0]["Plantages"], mot(&s["Anciens"][0]["Noms"])), ("-5".into(), "-10".into(), &json!(1), "écran bleu".into()));
        x.e.lu_mut::<Conseils>().unwrap().noter("UndervoltCpu", "Debut", json!(dates::iso(dates::ici() - 15 * JOUR)));
        x.e.poser(Evenements { a: analyse(90, vec![]), ..Default::default() });
        assert_eq!(x.detail(FAIT, "Undervolt du processeur"), "Aucun plantage en 15 jours avec « -5 ».");
        assert!(x.stabilite().titre == "Ton PC est stable" && !x.noms(FAIRE).contains("planter"));
        x.agir("arreter", json!("UndervoltCpu"));
        let l = x.lignes(1);
        assert_eq!(l.iter().map(|l| l.titre.as_str()).collect::<Vec<_>>(), ["Ce que tu as réglé", "« -5 »", "« -10 »"]);
        assert!(l[1].detail.ends_with(" : aucun plantage.") && l[2].detail.ends_with(" : écran bleu."));
        assert_eq!(x.e.lu::<Conseils>().unwrap().suivi["UndervoltCpu"]["Debut"], "");

        // Ce qui est risqué : les risques avant les étapes.
        x.clic(&x.bouton(EVITER, "Désactiver l'IOMMU").action);
        let f = x.fiche.clone().unwrap();
        assert_eq!((f.titre.as_str(), &f.blocs[0], &f.blocs[2]), ("Désactiver l'IOMMU", &Bloc::Groupe("Les risques".into()), &Bloc::Groupe("Comment faire".into())));
        assert!(f.boutons.iter().any(|b| b.0 == "Redémarrer dans le BIOS"));
        let Droite::Bouton(b) = x.droite(0, "VALORANT") else { panic!() };
        x.clic(&b.action);
        assert_eq!(x.dit, "https://support.riotgames.com/en-us/riot/support-tools/enabling-iommu");
        x.clic(&x.bouton(EVITER, "Boost +200 MHz et Scalar x10").action);
        assert_eq!((x.fiche.as_ref().unwrap().titre.as_str(), x.fiche.as_ref().unwrap().feuilles.len()), ("Boost +200 MHz du processeur", 2));
        x.agir("voir guide", json!("Defender"));
        assert!(x.lignes(0).iter().flat_map(|l| &l.droite).all(|d| !matches!(d, Droite::Bascule(..))) && x.fiche.as_ref().unwrap().boutons.len() == 2);
        let Droite::Bouton(b) = x.droite(0, "1. Mieux") else { panic!() };
        x.clic(&b.action);
        assert_eq!(x.dit, "windowsdefender://exclusions");
        x.clic(&finir(&x).2);
        assert_eq!(x.dit, "windowsdefender://threatsettings");
        x.agir("voir page", json!("C:\\Windows\\notepad.exe"));
        assert_eq!(x.dit, "windowsdefender://threatsettings", "autre chose qu'une page : ignoré");

        // Redémarrer dans le BIOS demande toujours.
        x.agir("voir guide", json!("Integree"));
        x.clic(&x.fiche.as_ref().unwrap().boutons[0].2.clone());
        assert!(x.fiche.as_ref().unwrap().titre == "Redémarrer dans le BIOS ?" && !x.e.occupe);
        let _ = std::fs::remove_dir_all(&x.e.dossier.unwrap().0);
    }
    #[test]
    fn essais_qui_restent() {
        let mut x = Essai::nouveau();
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-conseils2-{}", std::process::id())));
        x.e.dossier = Some(d.clone());
        let sans = EtatPc { cartes: vec![amd().cartes[1].clone()], ..amd() };
        x.pc(sans, Lu::Desactive, Lu::Desactive, NORMAL, false, analyse(90, vec![]));
        assert!(!x.noms(TESTER).contains("Puce"));
        x.agir("etape", json!(["Integree", "Ouvre le BIOS", true]));
        assert_eq!(x.detail(TESTER, "Puce graphique intégrée"), "Elle est coupée : démarre le suivi dans le guide, pour voir si le PC reste stable.");
        for (id, note) in [("Integree", "coupée"), ("Boost", "+100 MHz")] {
            x.e.champs.insert(NOTE, note.into());
            x.agir("demarrer", json!(id));
        }
        let boost = "Boost +200 MHz et Scalar x10";
        assert!(x.detail(TESTER, "Puce graphique intégrée").starts_with("Essai commencé") && x.detail(EVITER, boost).contains("+100 MHz"));
        x.agir("arreter", json!("Integree"));
        x.agir("arreter", json!("Boost"));
        assert_eq!(x.detail(FAIT, "Puce graphique intégrée"), "Elle est coupée.");
        assert!(x.detail(EVITER, boost).starts_with("Ton processeur est bridé"));

        // Disque chiffré : la clé avant de toucher au BIOS.
        x.pc(EtatPc { chiffre: true, ..amd() }, Lu::Desactive, Lu::Desactive, NORMAL, false, analyse(90, vec![]));
        assert!(x.detail(FAIRE, "BIOS à jour").ends_with(" Ton disque est chiffré : note d'abord ta clé BitLocker."));
        x.agir("voir guide", json!("UndervoltCpu"));
        let Droite::Bouton(b) = x.droite(0, "D'abord ") else { panic!() };
        x.clic(&b.action);
        assert_eq!(x.dit, PAGE_CLE);
        x.agir("voir bios", Value::Null);
        assert!(x.fiche.as_ref().unwrap().texte.contains("note ta clé BitLocker avant"));
        // Windows tout neuf, puis journal illisible.
        x.e.poser(Evenements { a: analyse(5, vec![]), ..Default::default() });
        let s = x.stabilite();
        assert!(s.titre == "Aucun plantage pour l'instant" && s.detail.contains("trop court pour être sûr. Attends 2 semaines") && !x.noms(FAIRE).contains("planter"));
        x.e.poser(Evenements { ratee: true, ..Default::default() });
        assert_eq!(x.stabilite().detail, "Le journal de Windows n'a pas répondu. Réessaie dans l'onglet Événements.");
        let _ = std::fs::remove_dir_all(d.0);
    }
    #[test]
    fn autres_pc() {
        let mut x = Essai::nouveau();
        x.pc(intel(), Lu::Active, Lu::Active, PUISSANT, false, analyse(90, vec![]));
        assert_eq!(x.noms(FAIRE), "Mémoire bridée (EXPO ou XMP), Resizable BAR, Démarrage sécurisé (Secure Boot), Planification graphique (HAGS), Accélération de la souris, Plan d'alimentation, Réglages d'usine Intel");
        assert_eq!(x.noms(TESTER), "Démarrage rapide de Windows, Isolation du noyau (intégrité de la mémoire), Undervolt de la carte graphique, Timings de la mémoire");
        assert_eq!((x.noms(FAIT), x.noms(EVITER)), ("BIOS à jour".into(), "Désactiver l'IOMMU, Couper Defender, SmartScreen ou l'UAC".into()));
        assert_eq!(x.detail(FAIRE, "Mémoire bridée (EXPO ou XMP)"), "Elle tourne à 4800 MHz, alors qu'elle est faite pour 6000. C'est souvent le réglage qui rapporte le plus.");
        assert_eq!(x.detail(FAIRE, "Plan d'alimentation"), "« Mon plan » chauffe plus, sans gain visible en jeu. « Utilisation normale » est conseillé.");
        assert_eq!(x.bouton(FAIRE, "Accélération de la souris").action, Action::ReglerWindows(vec![("AccelerationSouris".into(), Voulu::Desactive)]));
        x.pc(intel(), Lu::Active, Lu::Active, ECONOME, false, analyse(90, vec![]));
        assert!(x.detail(FAIRE, "Plan d'alimentation").contains("bride le processeur"));
        x.pc(EtatPc { processeur: "Intel(R) Core(TM) i9-14900HX".into(), ..intel() }, Lu::Active, Lu::Active, "autre", false, analyse(90, vec![]));
        assert!(!x.noms(FAIRE).contains("Intel") && x.detail(TESTER, "Plan d'alimentation").contains("a été ajouté par un logiciel"));
        let portable = EtatPc { barrettes: vec![barrette("F4-3200C22S-16GRS", 2666, 2666)], cartes: vec![carte("Intel(R) UHD Graphics", "Intel", 128, 256)], ..intel() };
        x.pc(portable, Lu::Desactive, Lu::Absent, NORMAL, true, analyse(90, vec![]));
        assert_eq!((x.noms(TESTER), x.noms(FAIRE)), ("Démarrage rapide de Windows, Isolation du noyau (intégrité de la mémoire)".into(), "Démarrage sécurisé (Secure Boot), Planification graphique (HAGS)".into()));
        // Rien n'a encore été lu.
        let x = Essai::nouveau();
        assert!(a_faire(&x.e).is_empty() && x.o.page(&x.e).parties.len() == 2);
    }
}
