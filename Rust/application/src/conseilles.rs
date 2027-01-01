//! « Réglages conseillés pour ton PC » : ce qui ne suit pas le conseil, ce qui reste à faire soi-même, et la fiche du PC. Même contenu qu'Adaptation.ps1.
use crate::adaptation::{self, Conseil, Materiel};
use crate::app::Action;
use crate::choix::{Feuille, Fiche};
use crate::donnees::{mot, Dossier, Value};
use crate::etat::{Etat, Page};
use crate::langue::{t, tf};
use crate::materiel_pc::{carte_integree, EtatPc};
use crate::moteur::{Reglage, Reglages, Voulu};
use crate::onglets::{Bloc, Droite, Ligne, Ton, B};
use crate::{bios, gpu};
use serde_json::json;

/// Les composants vus la dernière fois que la fenêtre s'est ouverte. Toujours écrits en français.
const FICHIER: &str = "adaptation.json";
/// Des points de l'onglet Conseils qui sont déjà des réglages à cocher.
const AILLEURS: [&str; 2] = ["Souris", "DemarrageRapide"];

/// Les pièces du PC, lues au démarrage. Partagé : `e.lu::<Pieces>()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pieces {
    pub processeur: String,
    pub carte: String,
    pub carte_mere: String,
    /// « 32 Go »
    pub memoire: String,
    pub bios: String,
    /// « 2026-05-14 »
    pub date_bios: String,
    pub windows: String,
    /// Changées depuis la dernière fois.
    pub nouvelles: Vec<String>,
    /// La fenêtre ne s'est encore jamais ouverte sur ce PC.
    pub premiere: bool,
}
/// Tout ce qui est lu une fois par ouverture. À lancer à part.
pub struct Lecture {
    pub materiel: Materiel,
    pub gpu: gpu::Materiel,
    pub etat: EtatPc,
    pub pieces: Pieces,
    pub conseils: Option<crate::onglets::conseils::Conseils>,
}
pub fn lire(d: Option<&Dossier>) -> Lecture {
    std::thread::scope(|s| {
        let materiel = s.spawn(adaptation::lire_materiel);
        let etat = s.spawn(crate::materiel_pc::lire);
        let fixe = s.spawn(bios::Fixe::lire);
        let gpu = gpu::lire();
        let materiel = materiel.join().unwrap_or_default();
        let fixe = fixe.join().unwrap_or_default();
        let mut p = Pieces {
            processeur: nom_processeur(&adaptation::processeur()),
            carte: nom_carte(gpu.carte.as_ref().map_or("", |c| &c.nom)),
            carte_mere: fixe.mere.nom(),
            memoire: if materiel.memoire > 0 { format!("{} Go", materiel.memoire) } else { String::new() },
            bios: fixe.mere.bios.clone(),
            date_bios: fixe.mere.date.clone(),
            windows: fixe.windows.clone(),
            ..Default::default()
        };
        if let Some(d) = d {
            let vus = d.lire(FICHIER);
            p.premiere = !vus.is_object();
            p.nouvelles = p.changees(&vus);
        }
        Lecture { materiel, gpu, etat: etat.join().unwrap_or_default(), pieces: p, conseils: d.map(crate::onglets::conseils::Conseils::lire) }
    })
}
impl Pieces {
    fn toutes(&self) -> [(&'static str, &'static str, &String); 4] {
        [("Processeur", "processeur", &self.processeur), ("Carte", "carte graphique", &self.carte), ("CarteMere", "carte mère", &self.carte_mere), ("Memoire", "mémoire", &self.memoire)]
    }
    fn changees(&self, vus: &Value) -> Vec<String> {
        let nu = |s: &str| s.trim_end_matches(" Go").trim_end_matches(" GB").to_string();
        self.toutes().iter().filter(|(cle, _, ici)| { let avant = mot(&vus[*cle]); !avant.is_empty() && !ici.is_empty() && nu(&avant) != nu(ici) }).map(|(_, nom, ici)| format!("{} {ici}", t(nom))).collect()
    }
    pub fn garder(&self, d: &Dossier) -> std::io::Result<()> {
        d.ecrire(FICHIER, &Value::Object(self.toutes().iter().map(|(cle, _, ici)| (cle.to_string(), json!(ici))).collect()))
    }
}

// ----------------------------------------------------------- Le nom des pièces ------

fn sans_marques(s: &str) -> String {
    ["(R)", "(TM)", "(r)", "(tm)"].iter().fold(s.to_string(), |s, m| s.replace(m, "")).split_whitespace().collect::<Vec<_>>().join(" ")
}
fn sans_debut<'a>(s: &'a str, debuts: &[&str]) -> &'a str {
    debuts.iter().find_map(|d| s.get(..d.len()).filter(|x| x.eq_ignore_ascii_case(d)).map(|_| &s[d.len()..])).unwrap_or(s)
}
/// « AMD Ryzen 7 7800X3D 8-Core Processor » : « Ryzen 7 7800X3D ».
fn nom_processeur(nom: &str) -> String {
    let nom = sans_marques(nom);
    let mut mots: Vec<&str> = nom.split(' ').collect();
    // « 13th Gen Intel Core i7-13700K »
    if mots.len() > 2 && mots[1].eq_ignore_ascii_case("Gen") && mots[0].starts_with(|c: char| c.is_ascii_digit()) {
        mots.drain(..2);
    }
    let fin = mots.iter().enumerate().position(|(n, m)| {
        let suit = mots.get(n + 1).copied().unwrap_or("");
        let coeurs = m.to_lowercase().strip_suffix("-core").is_some_and(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()));
        *m == "@" || (n > 0 && (m.eq_ignore_ascii_case("Processor") || m.eq_ignore_ascii_case("CPU") && (suit.is_empty() || suit == "@"))) || coeurs && suit.eq_ignore_ascii_case("Processor") || (m.eq_ignore_ascii_case("with") || m.eq_ignore_ascii_case("w/")) && suit.eq_ignore_ascii_case("Radeon")
    });
    let nom = mots[..fin.unwrap_or(mots.len())].join(" ");
    sans_debut(&nom, &["AMD ", "Intel "]).to_string()
}
fn nom_carte(nom: &str) -> String {
    let nom = sans_marques(nom);
    sans_debut(&nom, &["AMD ", "NVIDIA ", "Intel "]).to_string()
}

// -------------------------------------------------------------- L'accueil ------

/// Ce que dit le lien de l'accueil. Vide tant que rien n'est lu.
pub fn lien(e: &Etat) -> String {
    let Some(p) = e.lu::<Pieces>() else { return String::new() };
    if !p.nouvelles.is_empty() {
        return tf("Nouveau depuis la dernière fois : %1. Regarde ce qui est conseillé maintenant.", &[&p.nouvelles.join(", ")]);
    }
    let pieces: Vec<String> = [&p.processeur, &p.carte, &go(&p.memoire)].into_iter().filter(|s| !s.is_empty()).cloned().collect();
    if pieces.is_empty() {
        return t("Tes composants n'ont pas pu être lus. Les conseils sont les mêmes que pour tous les PC.");
    }
    let debut = format!("{}.", pieces.join(", "));
    if e.lu::<Reglages>().is_none() {
        return debut;
    }
    let combien = e.proposees().iter().filter(|x| x.1.coche).count();
    let fin = match combien {
        0 => t("Windows suit déjà les conseils pour ce PC."),
        1 => t("Un réglage est conseillé ici."),
        n => tf("%1 réglages sont conseillés ici.", &[&n]),
    };
    format!("{debut} {fin}")
}
fn go(memoire: &str) -> String {
    memoire.strip_suffix(" Go").map(|n| tf("%1 Go", &[&n])).unwrap_or_default()
}

// ------------------------------------------------------------- La fenêtre ------

/// Un réglage proposé : ce qu'il deviendrait, et s'il est coché.
#[derive(Clone, Debug, PartialEq)]
pub struct Propose {
    pub id: String,
    pub voulu: Voulu,
    pub coche: bool,
}
pub fn proposes(e: &Etat) -> Vec<Propose> {
    e.proposees().into_iter().filter_map(|(r, c)| Some(Propose { id: r.id, voulu: c.etat?, coche: c.coche })).collect()
}
fn ligne(e: &Etat, r: &Reglage, c: &Conseil, coche: bool) -> Ligne {
    let lu = e.lu::<Reglages>().map(|x| x.lu(&r.id).dire()).unwrap_or_default();
    let voulu = c.etat.unwrap_or(Voulu::Active);
    let detail = format!("{} {}", r.texte("Description"), c.raison).trim().to_string();
    let alerte = r.alerte(voulu.cle());
    let nom = r.nom_affiche();
    let l = Ligne::nouvelle(nom.clone(), detail).droite(Droite::Change(lu, crate::moteur::dire_etat(voulu.cle())));
    let l = if alerte.is_empty() { l } else { l.note(alerte, Ton::Alerte) };
    l.droite(Droite::Bascule(Some(coche), tf("Appliquer : %1", &[&nom]), Action::faire(Page::Reglages, "voir cocher", json!(r.id))))
}
fn blocs_proposes(e: &Etat, choix: &[Propose]) -> Vec<Bloc> {
    let toutes = e.proposees();
    let lignes = |d_office: bool| -> Vec<Ligne> { toutes.iter().filter(|x| x.1.coche == d_office).map(|(r, c)| ligne(e, r, c, choix.iter().any(|p| p.id == r.id && p.coche))).collect() };
    let (oui, autres) = (lignes(true), lignes(false));
    let mut v = vec![];
    if !oui.is_empty() {
        if !autres.is_empty() {
            v.push(Bloc::Groupe(t("Conseillé sur ce PC")));
        }
        v.push(Bloc::Lignes(oui));
    }
    if !autres.is_empty() {
        v.extend([Bloc::Groupe(t("À toi de voir : laisse-les si c'est voulu")), Bloc::Lignes(autres)]);
    }
    v
}
/// Un écran plus lent que ce qu'il sait faire. Rien si un profil Jeu s'en charge, ni pour un petit écart.
fn ecrans_lents(e: &Etat) -> Vec<(String, u32, u32)> {
    let en_jeu = |id: &str| {
        crate::donnees::liste(&e.profils.0["Liste"]).iter().filter(|p| p["Mode"] == "Jeu").flat_map(|p| crate::donnees::liste(&p["Ecrans"]["Liste"])).filter(|x| x["Id"] == id).filter_map(|x| x["Frequence"].as_u64()).max().unwrap_or(0) as u32
    };
    crate::pages::ecrans::placement(&e.ecrans).into_iter().map(|n| &e.ecrans[n]).filter_map(|x| {
        let maxi = x.frequences.iter().copied().max()?;
        (maxi as f32 >= 1.3 * x.frequence.max(en_jeu(&x.id)) as f32).then(|| (x.titre.clone(), x.frequence, maxi))
    }).collect()
}
fn a_faire(e: &Etat) -> Vec<Ligne> {
    let voir = |titre: String, detail: String, page: Page, cible: String| Ligne::nouvelle(titre, detail).bouton(B::simple(t("Voir"), Action::faire(Page::Reglages, "voir ailleurs", json!([format!("{page:?}"), cible]))));
    let mut v: Vec<Ligne> = ecrans_lents(e).into_iter().map(|(titre, hz, maxi)| {
        voir(tf("%1 : %2 Hz possibles", &[&titre, &maxi]), tf("Il tourne à %1 Hz. Tu ne vois pas plus de %2 images par seconde, même si le jeu en calcule davantage. Laisse comme ça si c'est voulu.", &[&hz, &hz]), Page::Ecrans, titre.clone())
    }).collect();
    v.extend(crate::onglets::conseils::a_faire(e).into_iter().filter(|x| !AILLEURS.contains(&x.0.as_str())).map(|(_, nom, texte)| voir(nom.clone(), texte, Page::Conseils, nom)));
    v.push(voir(t("Ce qui se lance avec Windows"), t("Chaque programme et chaque service, avec un avis pour ceux qui sont connus. À trier une fois, après l'installation de nouveaux logiciels."), Page::Applis, String::new()));
    v
}
/// La fiche du PC : le nom de la pièce, puis ce qu'elle est.
pub fn ton_pc(e: &Etat) -> Vec<Ligne> {
    let (Some(p), Some(m)) = (e.lu::<Pieces>(), e.lu::<Materiel>()) else { return vec![] };
    let rien = String::new;
    let mut v = vec![];
    let mut mettre = |nom: String, detail: String| if !nom.is_empty() { v.push(Ligne::nouvelle(nom, detail)) };
    mettre(p.processeur.clone(), tf("Processeur%1", &[&if m.coeurs > 0 { tf(", %1 cœurs", &[&m.coeurs]) } else { rien() }]));
    let carte = e.lu::<gpu::Materiel>().and_then(|g| g.carte.clone()).unwrap_or_default();
    let giga = (carte.memoire as f64 / (1u64 << 30) as f64).round() as i64;
    mettre(p.carte.clone(), tf("Carte graphique%1%2", &[&if carte.memoire >= 1 << 30 { format!(", {}", tf("%1 Go", &[&giga])) } else { rien() }, &if carte.version.is_empty() { rien() } else { tf(", pilote %1", &[&carte.version]) }]));
    let etat = e.lu::<EtatPc>().cloned().unwrap_or_default();
    if let Some(puce) = etat.cartes.iter().map(|c| c.nom.as_str()).find(|n| carte_integree(n)).map(nom_carte).filter(|n| *n != p.carte) {
        mettre(puce, t("Puce graphique du processeur"));
    }
    let vitesse = etat.barrettes.iter().map(|b| b.actuelle).filter(|n| *n > 0).min();
    let n = etat.barrettes.len();
    mettre(go(&p.memoire), tf("Mémoire%1%2", &[&vitesse.map_or(rien(), |x| tf(" à %1 MHz", &[&x])), &if n > 1 { tf(", %1 barrettes", &[&n]) } else { rien() }]));
    let bios = format!("{}{}", if p.bios.is_empty() { rien() } else { format!(", BIOS {}", p.bios) }, crate::dates::lire(&format!("{}T00:00:00", p.date_bios)).map_or_else(rien, |d| tf(" du %1", &[&crate::dates::jour(d)])));
    mettre(p.carte_mere.clone(), t(if m.portable { "Carte mère du portable" } else { "Carte mère" }) + &bios);
    for x in crate::pages::ecrans::placement(&e.ecrans).into_iter().map(|n| &e.ecrans[n]) {
        let maxi = x.frequences.iter().copied().max().unwrap_or(0);
        let mut detail = x.titre.clone();
        if !x.nom.is_empty() {
            detail += &format!(", {}", x.nom);
        }
        if maxi > x.frequence {
            detail += &tf(", jusqu'à %1 Hz", &[&maxi]);
        }
        if x.hdr_possible {
            detail += &t(", HDR possible");
        }
        mettre(tf("%1 × %2 à %3 Hz", &[&x.largeur, &x.hauteur, &x.frequence]), detail);
    }
    if let Some(s) = e.souris.modele() {
        let maxi = s.frequences.iter().max().map_or(rien(), |h| tf(", jusqu'à %1 Hz", &[h]));
        mettre(s.nom.clone(), tf("Souris à %1 Hz%2", &[&s.frequence, &maxi]));
    }
    // « Windows 11 Pro 25H2 (26200.1234) »
    let edition = if m.edition.starts_with("Core") { t(" Famille") } else if m.edition.starts_with("Professional") { " Pro".into() } else { rien() };
    let mut mots = p.windows.splitn(3, ' ');
    let windows = format!("{} {}{edition} {}", mots.next().unwrap_or("Windows"), mots.next().unwrap_or(""), mots.next().unwrap_or(""));
    mettre(windows.trim().into(), "Windows".to_string() + &match m.disque.as_str() { "HDD" => t(", sur un disque dur"), "SSD" => t(", sur un SSD"), _ => rien() });
    let wifi = t(if m.en_wifi { "Connecté en Wi-Fi" } else if m.wifi { "Avec une carte Wi-Fi" } else { "Sans carte Wi-Fi" });
    mettre(t(if m.portable { "PC portable" } else { "PC fixe" }), format!("{wifi}, {} Bluetooth", t(if m.bluetooth { "avec" } else { "sans" })));
    v
}
/// `None` : rien n'est encore lu.
pub fn fenetre(e: &Etat, choix: &[Propose]) -> Option<Fiche> {
    e.lu::<Pieces>()?;
    e.lu::<Reglages>()?;
    let demandes: Vec<_> = choix.iter().filter(|p| p.coche).map(|p| (p.id.clone(), p.voulu)).collect();
    let boutons = if choix.is_empty() {
        vec![(t("Fermer"), false, Action::FermerVolet)]
    } else {
        let appliquer = match demandes.len() {
            0 => t("Appliquer"),
            1 => t("Appliquer ce réglage"),
            n => tf("Appliquer ces %1 réglages", &[&n]),
        };
        vec![(t("Plus tard"), false, Action::FermerVolet), (appliquer, true, Action::ReglerWindows(demandes.clone()))]
    };
    Some(Fiche {
        titre: t("Réglages conseillés pour ton PC"),
        texte: t("Choisis d'après tes composants et ce que tu utilises. Rien ne change tant que tu n'appliques pas, et tu pourras revenir à ton état d'origine dans Réglages."),
        feuilles: vec![
            Feuille { nom: t("Réglages"), blocs: blocs_proposes(e, choix), vide: t("Windows suit déjà tout ce qui est conseillé pour ce PC."), ..Default::default() },
            Feuille::lignes(t("À faire toi-même"), None, a_faire(e), String::new()),
            Feuille::lignes(t("Ton PC"), None, ton_pc(e), String::new()),
        ],
        boutons,
        attend: !choix.is_empty() && demandes.is_empty(),
        // Rien à cocher : elle s'ouvre sur ce qui reste à faire.
        ouverte: usize::from(choix.is_empty()),
        ..Default::default()
    })
}
/// La fenêtre s'ouvre : les pièces d'aujourd'hui sont connues.
pub fn vue(e: &mut Etat) {
    let d = e.dossier.clone();
    if let (Some(p), Some(d)) = (e.lu_mut::<Pieces>(), d) {
        p.nouvelles.clear();
        p.premiere = false;
        let _ = p.garder(&d);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn noms_des_pieces() {
        for (long, court) in [
            ("AMD Ryzen 7 7800X3D 8-Core Processor", "Ryzen 7 7800X3D"),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "Core i7-9700K"),
            ("13th Gen Intel(R) Core(TM) i7-13700K", "Core i7-13700K"),
            ("AMD Ryzen 7 PRO 5850U with Radeon Graphics", "Ryzen 7 PRO 5850U"),
            ("AMD Ryzen 9 7950X3D 16-Core Processor            ", "Ryzen 9 7950X3D"),
            ("Intel(R) Core(TM) Ultra 7 265K", "Core Ultra 7 265K"),
            ("", ""),
        ] {
            assert_eq!(nom_processeur(long), court);
        }
        assert_eq!((nom_carte("AMD Radeon RX 7900 XTX").as_str(), nom_carte("NVIDIA GeForce RTX 4070").as_str(), nom_carte("Intel(R) Arc(TM) A770 Graphics").as_str()), ("Radeon RX 7900 XTX", "GeForce RTX 4070", "Arc A770 Graphics"));
    }
    #[test]
    fn pieces_changees() {
        crate::langue::forcer(None);
        let p = Pieces { processeur: "Ryzen 7 7800X3D".into(), carte: "GeForce RTX 5080".into(), memoire: "32 Go".into(), ..Default::default() };
        assert_eq!(p.changees(&json!({ "Processeur": "Ryzen 7 7800X3D", "Carte": "Radeon RX 7900 XTX", "CarteMere": "ASRock B650", "Memoire": "32 GB" })), ["carte graphique GeForce RTX 5080"]);
        assert!(p.changees(&Value::Null).is_empty());
    }
}
