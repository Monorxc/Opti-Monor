//! Ce que l'application sait et ce qui est choisi. Rien ici ne touche à la fenêtre.
use crate::batteries::{Autre, Batterie, EssaiRig, Logos};
use crate::couleurs::Theme;
use crate::themes::{Ambiance, FICHES};
use crate::donnees::*;
use crate::langue::{t, tf, tp};
use crate::maj::Maj;
use crate::souris::Souris;
use crate::affichage::Ecran;
use crate::choix::{Changement, Essai, Fiche};
use crate::systeme;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Accueil,
    Profils,
    Souris,
    Ecrans,
    Batteries,
    BarreTaches,
    Alimentation,
    Reglages,
    Confidentialite,
    Applis,
    Outils,
    NosProgrammes,
    Maj,
    Peripheriques,
    CarteGraphique,
    Fps,
    Nettoyage,
    Fichiers,
    Evenements,
    Conseils,
    OptiMonor,
    Recherche,
}
/// Dans l'ordre du menu : la page, son icône, son nom, et le nom de son onglet dans la 1.11.3. `None` : un trait.
pub const MENU: [Option<(Page, char, &str, &str)>; 24] = [
    Some((Page::Accueil, '\u{E80F}', "Accueil", "OngletAccueil")),
    Some((Page::Profils, '\u{E81E}', "Profils", "OngletProfils")),
    None,
    Some((Page::Souris, '\u{E962}', "Souris", "OngletSouris")),
    Some((Page::Ecrans, '\u{E7F4}', "Écrans", "OngletEcrans")),
    Some((Page::Batteries, '\u{EBA5}', "Batteries", "OngletBatteries")),
    Some((Page::BarreTaches, '\u{E90E}', "Barre des tâches", "OngletBarreTaches")),
    Some((Page::Alimentation, '\u{E945}', "Alimentation", "OngletAlimentation")),
    Some((Page::Reglages, '\u{E713}', "Réglages", "OngletReglages")),
    Some((Page::Confidentialite, '\u{E72E}', "Confidentialité", "OngletConfidentialite")),
    None,
    Some((Page::Applis, '\u{ECAA}', "Applis", "OngletApplis")),
    Some((Page::Outils, '\u{E90F}', "Outils", "OngletOutils")),
    Some((Page::NosProgrammes, '\u{E74C}', "Nos programmes", "OngletNosProgrammes")),
    Some((Page::Maj, '\u{E895}', "Mises à jour", "OngletMaj")),
    Some((Page::Peripheriques, '\u{E772}', "Périphériques", "OngletPeripheriques")),
    Some((Page::CarteGraphique, '\u{E950}', "Carte graphique", "OngletMateriel")),
    Some((Page::Fps, '\u{EC4A}', "FPS", "OngletFps")),
    None,
    Some((Page::Nettoyage, '\u{EA99}', "Nettoyage", "OngletNettoyage")),
    Some((Page::Fichiers, '\u{E8B7}', "Fichiers", "OngletFichiers")),
    Some((Page::Evenements, '\u{E9D9}', "Événements", "OngletEvenements")),
    Some((Page::Conseils, '\u{E82F}', "Conseils", "OngletConseils")),
    Some((Page::OptiMonor, '\u{E946}', "Opti Monor", "OngletApplication")),
];
impl Page {
    pub fn fiche(self) -> (char, &'static str) {
        MENU.iter().flatten().find(|m| m.0 == self).map_or(('\u{E721}', "Recherche"), |m| (m.1, m.2))
    }
    pub fn nom(self) -> String {
        tp("Onglets", self.fiche().1)
    }
    /// Les pages qui montrent un profil : ce qui y attend va avec « Appliquer les paramètres ».
    pub fn a_profil(self) -> bool {
        matches!(self, Page::Accueil | Page::Profils | Page::Souris | Page::Ecrans | Page::Alimentation | Page::Reglages | Page::Confidentialite)
    }
    pub fn de(onglet: &str) -> Option<Page> {
        MENU.iter().flatten().find(|m| m.3 == onglet).map(|m| m.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoixTheme {
    Sombre,
    Clair,
    Windows,
}

/// Les choix de cette version-ci, rangés à côté d'elle. Les fichiers de la 1.11.3 ne sont jamais changés pour l'apparence.
#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub theme: ChoixTheme,
    pub ambiance: Ambiance,
    /// Le verre : de 0 (clair) à 100 (teinté).
    pub verre: i64,
    pub ouverture: bool,
}
pub const VERRE_DEPART: i64 = 20;
impl Prefs {
    pub fn lire(f: &std::path::Path, d: Option<&Dossier>) -> Prefs {
        let a = d.map(|d| d.lire("apparence.json")).unwrap_or(Value::Null);
        let v = lire_json(f).unwrap_or(Value::Null);
        let un = |k: &str| if v[k].is_null() { mot(&a[k]) } else { mot(&v[k]) };
        Prefs {
            theme: match un("Theme").as_str() {
                "Clair" => ChoixTheme::Clair,
                "Windows" => ChoixTheme::Windows,
                _ => ChoixTheme::Sombre,
            },
            // Sans choix fait ici : le dégradé de la 1.11.3 donne le ton.
            ambiance: match (mot(&v["Fond"]).as_str(), un("Degrade").as_str()) {
                ("", "Rouge") => Ambiance::Braise,
                ("", "Aucun") => Ambiance::Nuit,
                (f, _) => FICHES.iter().map(|x| x.ambiance).find(|a| format!("{a:?}") == f).unwrap_or_default(),
            },
            verre: v["Verre"].as_i64().unwrap_or(VERRE_DEPART).clamp(0, 100),
            ouverture: v["Ouverture"].as_bool().or(a["Ouverture"].as_bool()).unwrap_or(true),
        }
    }
    pub fn ecrire(&self, f: &std::path::Path) -> std::io::Result<()> {
        let v = json!({ "Theme": format!("{:?}", self.theme), "Fond": format!("{:?}", self.ambiance), "Verre": self.verre, "Ouverture": self.ouverture });
        std::fs::write(f, serde_json::to_string_pretty(&v)?)
    }
    pub fn couleurs(&self) -> Theme {
        let sombre = match self.theme {
            ChoixTheme::Sombre => true,
            ChoixTheme::Clair => false,
            ChoixTheme::Windows => !systeme::theme_clair(),
        };
        Theme::nouveau(sombre, self.ambiance)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Champ {
    Recherche,
    Filtre,
    /// Une autre valeur de DPI.
    Dpi,
    /// Celui d'un onglet ou d'une petite fenêtre, par son nom. Son texte est dans `Etat::champs`.
    Libre(&'static str),
}

pub struct Etat {
    pub dossier: Option<Dossier>,
    pub fichier_prefs: PathBuf,
    pub prefs: Prefs,
    pub t: Theme,
    pub page: Page,
    pub visites: Vec<Page>,
    pub visite: usize,
    pub version: String,
    pub config: Value,
    pub profils: Profils,
    pub situation: Situation,
    pub ecrans: Vec<Ecran>,
    /// Branchés, mais que Windows n'utilise pas.
    pub eteints: Vec<crate::eteints::Eteint>,
    pub souris: Souris,
    pub maj: Option<Maj>,
    /// `None` : pas encore lues.
    pub batteries: Option<Vec<Batterie>>,
    pub erreur_batteries: String,
    pub lecture: bool,
    pub logos: Logos,
    pub taille_logos: i64,
    /// Chaque écran a sa place pour les logos.
    pub par_ecran: bool,
    /// Le programme des logos sait déconnecter une manette et cacher la barre des tâches d'un écran.
    pub sait_couper: bool,
    /// Batteries.exe sait régler la souris sans G HUB, et G HUB est installé.
    pub sait_souris: bool,
    /// Il sait aussi ouvrir la recherche quand on tape dans le menu Démarrer.
    pub sait_recherche: bool,
    pub ghub: bool,
    pub manettes: Option<crate::manettes::Manettes>,
    /// Le curseur qui déplace les logos d'un écran, pendant qu'il bouge.
    pub glisse: Option<(String, i64)>,
    pub centree: bool,
    pub partout: bool,
    pub rig_connu: bool,
    pub rig: EssaiRig,
    pub autres: Vec<Autre>,
    pub en_liste: bool,
    pub dernier: bool,
    /// Le dernier lanceur de jeux dont les services ont été réglés, depuis l'ouverture.
    pub lanceur_actif: String,
    pub recherche: String,
    pub filtre: String,
    pub saisie: Option<Champ>,
    /// Place du curseur, en lettres ; tout est choisi.
    pub curseur: usize,
    pub tout_choisi: bool,
    pub clignote: bool,
    /// La liste écrite de la recherche ; `index` y ajoute ce que montrent les onglets.
    pub ecrites: Vec<crate::recherche::Entree>,
    pub index: Vec<crate::recherche::Entree>,
    pub trouves: crate::recherche::Trouves,
    pub etroit: bool,
    /// La hauteur de page qui se voit.
    pub haut: f32,
    pub dpi: String,
    /// Le profil affiché ; `None` : celui du PC.
    pub vu: Option<String>,
    /// Ce qui attend « Appliquer les paramètres ».
    pub attente: Vec<Changement>,
    /// Un changement est en cours auprès de Windows ou de la souris.
    pub occupe: bool,
    pub phrase_occupe: String,
    pub essai: Option<Essai>,
    /// La fréquence habituelle de chaque écran.
    pub habituelles: HashMap<String, u32>,
    pub fiche: Fiche,
    /// Ce qui vient de changer, et les profils qui l'ont déjà.
    pub resultat: String,
    pub a_sauver: Vec<Changement>,
    pub deja: Vec<String>,
    /// Le mode du profil qui se crée depuis la fenêtre « Sauvegarder dans un profil ».
    pub nouveau: Option<Mode>,
    /// Secondes qui restent à attendre G HUB.
    pub attente_ghub: u32,
    /// Ce qui est écrit dans les champs des onglets.
    pub champs: HashMap<&'static str, String>,
    /// Le menu ouvert : ses choix.
    pub menu: Vec<crate::onglets::Choix>,
    /// Ce que les onglets se partagent, une chose par genre : l'alimentation lue, les réglages lus...
    pub commun: HashMap<std::any::TypeId, Box<dyn std::any::Any>>,
    /// Vide le temps qu'un onglet travaille.
    pub onglets: Vec<(Page, Option<Box<dyn crate::onglets::Onglet>>)>,
}

impl Etat {
    /// Ce qu'un onglet a mis en commun, s'il l'a déjà fait.
    pub fn lu<T: 'static>(&self) -> Option<&T> {
        self.commun.get(&std::any::TypeId::of::<T>())?.downcast_ref()
    }
    pub fn lu_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.commun.get_mut(&std::any::TypeId::of::<T>())?.downcast_mut()
    }
    pub fn poser<T: 'static>(&mut self, v: T) {
        self.commun.insert(std::any::TypeId::of::<T>(), Box::new(v));
    }
    pub fn onglet(&self, p: Page) -> Option<&dyn crate::onglets::Onglet> {
        self.onglets.iter().find(|o| o.0 == p)?.1.as_deref()
    }
    pub fn champ(&self, nom: &str) -> &str {
        self.champs.get(nom).map_or("", |s| s.as_str())
    }
    pub fn nouveau(dossier: Option<Dossier>, fichier_prefs: PathBuf) -> Etat {
        let prefs = Prefs::lire(&fichier_prefs, dossier.as_ref());
        let mut e = Etat {
            t: prefs.couleurs(),
            prefs,
            fichier_prefs,
            page: Page::Accueil,
            visites: vec![Page::Accueil],
            visite: 0,
            version: dossier.as_ref().map(crate::maj::version_opti).unwrap_or_default(),
            config: dossier.as_ref().map(|d| crate::connues::config(d)).unwrap_or(Value::Null),
            profils: Profils::default(),
            situation: Situation::default(),
            ecrans: vec![],
            eteints: vec![],
            souris: Souris::Inconnue,
            maj: None,
            batteries: None,
            erreur_batteries: String::new(),
            lecture: false,
            logos: Logos(json!({})),
            taille_logos: 0,
            par_ecran: false,
            sait_couper: false,
            sait_souris: false,
            sait_recherche: false,
            ghub: false,
            manettes: None,
            glisse: None,
            centree: false,
            partout: true,
            rig_connu: false,
            rig: EssaiRig::default(),
            autres: vec![],
            en_liste: false,
            dernier: false,
            lanceur_actif: String::new(),
            recherche: String::new(),
            filtre: String::new(),
            saisie: None,
            curseur: 0,
            tout_choisi: false,
            clignote: true,
            ecrites: vec![],
            index: vec![],
            trouves: Default::default(),
            etroit: false,
            haut: 800.0,
            dpi: String::new(),
            vu: None,
            attente: vec![],
            occupe: false,
            phrase_occupe: String::new(),
            essai: None,
            habituelles: HashMap::new(),
            fiche: Fiche::default(),
            resultat: String::new(),
            a_sauver: vec![],
            deja: vec![],
            nouveau: None,
            attente_ghub: 0,
            champs: HashMap::new(),
            menu: vec![],
            commun: HashMap::new(),
            onglets: crate::onglets::tous().into_iter().map(|(p, o)| (p, Some(o))).collect(),
            dossier,
        };
        e.relire();
        e
    }
    /// Relit ce que la 1.11.3 a pu changer. Quelques petits fichiers : moins d'une milliseconde.
    pub fn relire(&mut self) {
        let Some(d) = &self.dossier else { return };
        self.profils = Profils(d.lire("profils.json"));
        // Rien n'est écrit par-dessus un fichier illisible.
        let lisible = self.profils.0.is_object() || !d.donnee("profils.json").exists();
        if lisible && crate::profil::de_base(&mut self.profils, &self.config, &crate::jeux::trace) && !crate::app::ouverte_ailleurs() {
            let _ = d.ecrire("profils.json", &self.profils.0);
        }
        self.situation = situation(d);
        self.logos = Logos::lire(d);
        self.taille_logos = self.logos.taille();
        self.par_ecran = crate::batteries::par_ecran(d);
        self.sait_couper = crate::batteries::sait_couper(d);
        self.sait_souris = crate::batteries::sait_souris(d);
        self.sait_recherche = crate::batteries::sait_recherche(d);
        self.ghub = crate::sans_ghub::installe();
        crate::souris::preparer(d);
        self.en_liste = d.options()["VueBatteries"] == "Liste";
        self.dernier = d.donnee("dernier-passage.json").is_file();
        for (id, hz) in d.lire("ecrans.json").as_object().into_iter().flatten() {
            if let Some(hz) = hz.as_u64().filter(|h| *h > 0) {
                self.habituelles.insert(id.clone(), hz as u32);
            }
        }
        self.centree = systeme::barre_centree();
        self.partout = systeme::barre_partout();
        self.tenir();
    }
    /// Un écran jamais vu : sa fréquence du moment devient l'habituelle.
    pub fn recevoir_ecrans(&mut self, v: Vec<Ecran>) {
        for e in &v {
            self.habituelles.entry(e.id.clone()).or_insert(e.frequence);
        }
        self.eteints.retain(|x| !v.iter().any(|e| e.id == x.id));
        self.ecrans = v;
    }
    pub fn mode(&self) -> Mode {
        if self.situation.en_jeu { Mode::Jeu } else { Mode::Bureau }
    }
    pub fn souris_prete(&self) -> bool {
        self.souris.modele().is_some()
    }
    pub fn texte_champ(&mut self) -> Option<&mut String> {
        match self.saisie? {
            Champ::Recherche => Some(&mut self.recherche),
            Champ::Filtre => Some(&mut self.filtre),
            Champ::Dpi => Some(&mut self.dpi),
            Champ::Libre(n) => Some(self.champs.entry(n).or_default()),
        }
    }
    pub fn valeur_champ(&self, c: Champ) -> &str {
        match c {
            Champ::Recherche => &self.recherche,
            Champ::Filtre => &self.filtre,
            Champ::Dpi => &self.dpi,
            Champ::Libre(n) => self.champ(n),
        }
    }
    /// Le curseur du champ, s'il est en train d'être rempli et visible à cet instant.
    pub fn curseur_de(&self, c: Champ) -> Option<usize> {
        (self.saisie == Some(c)).then_some(if self.clignote { self.curseur } else { usize::MAX })
    }

    // ------------------------------------------- Les phrases de l'accueil ------

    pub fn titre_accueil(&self) -> String {
        t(if self.situation.en_jeu { "Tu es en mode Jeu" } else { "Tu es en Bureautique" })
    }
    pub fn texte_bouton(&self, m: Mode) -> String {
        if m != self.mode() {
            return t(if m == Mode::Jeu { "Passer en mode Jeu" } else { "Passer en Bureautique" });
        }
        if m == Mode::Bureau && self.situation.a_rouvrir {
            return t("Rouvrir mes applis");
        }
        if m == Mode::Bureau && self.profils.a_remettre(&self.ecrans, self.souris_prete()) {
            return t("Remettre mes réglages de bureau");
        }
        t("Réappliquer ce profil")
    }
    /// Il y a quelque chose d'utile à faire : le bouton est plein.
    pub fn bouton_plein(&self, m: Mode) -> bool {
        m != self.mode() || (m == Mode::Bureau && (self.situation.a_rouvrir || self.profils.a_remettre(&self.ecrans, self.souris_prete())))
    }
    pub fn texte_mode(&self, m: Mode) -> String {
        let s = &self.situation;
        if let (Some((nom, profil, rate)), true) = (&s.partie, m == self.mode()) {
            return if *rate { tf("%1 est fermé, mais tout n'a pas pu être remis comme avant.", &[nom]) } else { tf("%1 est ouvert : le profil « %2 » s'est appliqué tout seul.", &[nom, profil]) };
        }
        match (m, s.en_jeu) {
            (Mode::Jeu, true) => tf("%1 services en pause, %2 applis à rouvrir ensuite.", &[&s.services, &s.applis]),
            (Mode::Jeu, false) => t("Ferme les applis que tu choisis et met en pause les services inutiles en jeu."),
            (Mode::Bureau, true) => t("Rouvre tes applis et relance les services."),
            (Mode::Bureau, false) if s.a_rouvrir => t("Le PC a redémarré pendant le mode Jeu : tes applis sont encore à rouvrir."),
            (Mode::Bureau, false) if self.profils.a_remettre(&self.ecrans, self.souris_prete()) => t("Des réglages du profil Jeu sont encore en place."),
            _ => t("Tes applis et tes services tournent normalement."),
        }
    }
    pub fn tuile_souris(&self) -> (String, String) {
        match &self.souris {
            Souris::Inconnue => (t("..."), String::new()),
            Souris::Ferme => (t("G HUB fermé"), t("Clique pour le démarrer.")),
            Souris::SansGHub => (t("Pas de G HUB"), t("Marche avec les souris Logitech.")),
            Souris::Aucune => (t("Pas de souris Logitech"), String::new()),
            Souris::Absente => (t("En veille"), t("Bouge la souris pour la réveiller.")),
            Souris::Muette(_) => (t("Illisible"), t("G HUB ne répond pas.")),
            Souris::Prete(s) => (format!("{} Hz", s.frequence), if s.dpi > 0 { format!("{}, {} DPI", s.nom, s.dpi) } else { s.nom.clone() }),
        }
    }
    pub fn tuile_ecrans(&self) -> (String, String) {
        let v = &self.ecrans;
        if v.is_empty() {
            return (t("..."), String::new());
        }
        let hz = format!("{} Hz", v.iter().map(|e| e.frequence.to_string()).collect::<Vec<_>>().join(" / "));
        let hdr: Vec<&Ecran> = v.iter().filter(|e| e.hdr).collect();
        let detail = match (v.len(), hdr.len()) {
            (1, n) => format!("{} × {}{}", v[0].largeur, v[0].hauteur, if n > 0 { t(", HDR activé") } else { String::new() }),
            (n, 0) => tf("%1 écrans, de gauche à droite", &[&n]),
            (n, h) if n == h => tf("De gauche à droite, HDR sur %1", &[&tf("les %1", &[&n])]),
            _ => tf("De gauche à droite, HDR sur %1", &[&hdr.iter().map(|e| e.titre.as_str()).collect::<Vec<_>>().join(", ")]),
        };
        (hz, detail)
    }
    pub fn tuile_maj(&self) -> (String, String) {
        let Some(m) = &self.maj else { return (t("..."), String::new()) };
        let d = &m.disponibles;
        if !d.is_empty() {
            let detail = if d.len() > 3 { tf("%1 et %2 autres", &[&d[..2].join(", "), &(d.len() - 2)]) } else { d.join(", ") };
            return (if d.len() > 1 { tf("%1 disponibles", &[&d.len()]) } else { t("1 disponible") }, detail);
        }
        if !m.cherche {
            return (t("Pas vérifié"), t("Pilote graphique et logiciels"));
        }
        if !m.rates.is_empty() {
            return (t("À vérifier"), tf("Pas de réponse : %1", &[&m.rates.join(", ")]));
        }
        let quand = secondes(&m.date).map(|s| tf("Vérifié le %1", &[&date_courte(s)]));
        (t("À jour"), quand.unwrap_or_else(|| t("Pilote graphique et logiciels")))
    }
    pub fn nom_onglet(&self, p: Page) -> String {
        match (&self.maj, p) {
            (Some(m), Page::Maj) if !m.disponibles.is_empty() => tf("Mises à jour (%1)", &[&m.disponibles.len()]),
            _ => p.nom(),
        }
    }
}
/// « 27/12 à 10:32 », à l'heure d'ici.
fn date_courte(s: i64) -> String {
    let [_, m, j, h, min, _] = heure_ici(s);
    tf("%1/%2 à %3", &[&format!("{j:02}"), &format!("{m:02}"), &format!("{h:02}:{min:02}")])
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn preferences() {
        let f = std::env::temp_dir().join(format!("opti-prefs-{}.json", std::process::id()));
        for ambiance in FICHES.map(|f| f.ambiance) {
            let p = Prefs { theme: ChoixTheme::Windows, ambiance, verre: 70, ouverture: false };
            p.ecrire(&f).unwrap();
            assert_eq!(Prefs::lire(&f, None), p);
        }
        // Les choix de la version d'avant.
        std::fs::write(&f, r#"{"Degrade":"Rouge","FondEcran":true}"#).unwrap();
        assert_eq!(Prefs::lire(&f, None).ambiance, Ambiance::Braise);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(Prefs::lire(&f, None).verre, VERRE_DEPART);
    }
}
