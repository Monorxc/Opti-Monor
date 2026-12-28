//! Se passer de G HUB : Opti Monor règle lui-même la souris Logitech, et G HUB n'est plus ouvert pour rien.
//! Tout ce qui est changé est noté avant dans `ghub.json` et `departs.json` : la même ligne remet G HUB comme il était.
use crate::batteries::{self, Choix, Logos};
use crate::choix::Fiche;
use crate::donnees::{effet, liste, mot, Dossier, Value};
use crate::langue::{t, tf};
use crate::onglets::applis::entrees::{self, Source};
use crate::onglets::applis::services;
use crate::pc::{self, Demarrage, Rendu};
use crate::{souris, systeme};
use serde_json::json;
use std::time::Duration;

/// Ce qui partait avec Windows avant qu'on y touche.
const FICHIER: &str = "ghub.json";
const SERVICE: &str = "LGHUBUpdaterService";
/// L'icône d'abord : c'est elle qui rouvre les autres.
const PROGRAMMES: [&str; 3] = ["lghub_system_tray", "lghub", "lghub_agent"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geste {
    /// Dire ce qui va changer, et demander.
    Demander,
    Quitter,
    Reprendre,
}
impl Geste {
    pub fn attente(self) -> String {
        t(if self == Geste::Reprendre { "G HUB revient..." } else { "G HUB se ferme..." })
    }
}
pub const TEXTES: &[(&str, &str)] = &[
    ("Se passer de G HUB", "Do without G HUB"),
    ("Opti Monor règle la souris lui-même. G HUB se ferme, ne part plus avec Windows et libère sa mémoire, environ 250 Mo.", "Opti Monor sets the mouse itself. G HUB closes, no longer starts with Windows and frees its memory, about 250 MB."),
    ("G HUB reste fermé. Ta souris retrouve ses réglages chaque fois qu'elle se rallume. Coupe cette ligne pour retrouver G HUB comme avant.", "G HUB stays closed. Your mouse gets its settings back every time it turns on. Turn this off to get G HUB back as before."),
    ("Redonner ses réglages à la souris", "Give the mouse its settings back"),
    ("Elle oublie sa fréquence et ses DPI en s'éteignant. Opti Monor les lui redonne quand elle se rallume.", "It forgets its polling rate and DPI when it turns off. Opti Monor gives them back when it turns on."),
    ("Réglée directement par Opti Monor, sans G HUB.", "Set directly by Opti Monor, without G HUB."),
    ("Se passer de G HUB ?", "Do without G HUB?"),
    ("Opti Monor garde les réglages de ta souris en ce moment, ferme G HUB et l'empêche de partir avec Windows. Rien n'est désinstallé. Windows te demandera l'autorisation.", "Opti Monor keeps your mouse's current settings, closes G HUB and stops it from starting with Windows. Nothing is uninstalled. Windows will ask for permission."),
    ("Ce qui reste", "What stays"),
    ("La fréquence, les DPI, et la profondeur des clics sur une PRO X2 SUPERSTRIKE.", "The polling rate, the DPI, and the click depth on a PRO X2 SUPERSTRIKE."),
    ("Ce qui s'arrête", "What stops"),
    ("Les macros, les boutons personnalisés, les profils par jeu et l'éclairage réglés dans G HUB, pour la souris comme pour tes autres appareils Logitech.", "Macros, custom buttons, per-game profiles and lighting set in G HUB, for the mouse and for your other Logitech devices."),
    ("Pour revenir", "To go back"),
    ("Coupe la même ligne : G HUB repart comme avant, avec tous ses réglages.", "Turn the same line off: G HUB starts again as before, with all its settings."),
    ("G HUB se ferme...", "G HUB is closing..."),
    ("G HUB revient...", "G HUB is coming back..."),
    ("G HUB est fermé et ne part plus avec Windows. Opti Monor règle la souris lui-même.", "G HUB is closed and no longer starts with Windows. Opti Monor sets the mouse itself."),
    ("Ta souris retrouvera ses réglages chaque fois qu'elle se rallume.", "Your mouse will get its settings back every time it turns on."),
    ("Opti Monor ne redonne plus ses réglages à la souris.", "Opti Monor no longer gives the mouse its settings back."),
    ("Rien n'a changé : %1", "Nothing changed: %1"),
    ("La souris n'a pas répondu. Bouge-la pour la réveiller, puis réessaie.", "The mouse did not answer. Move it to wake it up, then try again."),
    ("La souris n'a pas répondu.", "The mouse did not answer."),
    ("G HUB ne s'est pas fermé.", "G HUB did not close."),
    ("G HUB ne partira plus avec Windows, mais il n'a pas voulu se fermer : redémarre le PC pour finir.", "G HUB will no longer start with Windows, but it would not close: restart the PC to finish."),
    ("réglages de la souris", "mouse settings"),
    ("Pas de souris Logitech", "No Logitech mouse"),
    ("Aucune souris Logitech n'est branchée. Ce réglage ne marche qu'avec elles.", "No Logitech mouse is connected. This setting only works with them."),
];

pub fn installe() -> bool {
    souris::ghub().is_file()
}
fn de_ghub(commande: &str) -> bool {
    commande.to_lowercase().contains("\\lghub\\")
}
/// Ce qui ouvre G HUB avec Windows, et qui n'est pas déjà coupé.
fn departs() -> Vec<(Source, String)> {
    entrees::du_registre().into_iter().filter(|e| e.actif && de_ghub(&e.commande)).map(|e| (e.source, e.nom)).collect()
}
fn notes(d: &Dossier) -> Vec<(Source, String)> {
    liste(&d.lire(FICHIER)["Entrees"]).into_iter().filter_map(|x| Some((Source::de(&mot(&x[0]))?, mot(&x[1])))).collect()
}
fn oublier(d: &Dossier) {
    let _ = std::fs::remove_file(d.donnee(FICHIER));
    let _ = std::fs::remove_file(d.donnee(FICHIER).with_extension("json.bak"));
}
/// Son service, s'il part ou tourne en ce moment.
fn service_a_couper() -> bool {
    matches!(pc::service_demarrage(SERVICE), Some(Demarrage::Auto | Demarrage::AutoDiffere)) || pc::service_en_marche(SERVICE) == Some(true)
}

/// La souris garde ses réglages, puis G HUB se ferme. À part.
pub fn quitter(d: &Dossier) -> Rendu<String> {
    // D'abord ce que la souris a en ce moment : si elle dort, G HUB reste.
    if !souris::retenir(d) {
        return Err(t("La souris n'a pas répondu. Bouge-la pour la réveiller, puis réessaie."));
    }
    let mut reste_ouvert = false;
    if installe() {
        let v = departs();
        // Coupé une première fois à moitié : ce qui avait été noté reste vrai.
        let mut tout = notes(d);
        tout.extend(v.iter().filter(|x| !tout.contains(x)).cloned().collect::<Vec<_>>());
        d.ecrire(FICHIER, &json!({ "Entrees": tout.iter().map(|x| json!([x.0.cle(), x.1])).collect::<Vec<_>>() })).map_err(|e| e.to_string())?;
        if service_a_couper() || v.iter().any(|x| x.0.admin()) {
            services::retenir(d, SERVICE)?;
            if let Err(e) = crate::admin::demander("ghub", json!({ "Actif": false }), d, &mut |_| {}) {
                services::oublier(d);
                oublier(d);
                return Err(e);
            }
        }
        for (s, nom) in v.iter().filter(|x| !x.0.admin()) {
            entrees::regler(*s, nom, false)?;
        }
        reste_ouvert = fermer().is_err();
    }
    let dit = batteries::appliquer(d, &Choix::Souris(true));
    if !Logos::lire(d).oui("Souris") {
        return Err(dit);
    }
    Ok(if reste_ouvert { t("G HUB ne partira plus avec Windows, mais il n'a pas voulu se fermer : redémarre le PC pour finir.") } else if installe() { t("G HUB est fermé et ne part plus avec Windows. Opti Monor règle la souris lui-même.") } else { dit })
}
fn fermer() -> Rendu<()> {
    effet("G HUB fermé", || {
        for _ in 0..3 {
            // Un à la fois, dans l'ordre : l'icône rouvrirait les autres.
            for p in PROGRAMMES.iter().flat_map(|n| systeme::processus(&[n])) {
                let _ = p.arreter();
            }
            if systeme::processus(&PROGRAMMES).is_empty() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        Err(t("G HUB ne s'est pas fermé."))
    })
}
/// Remet G HUB comme avant. Vrai : il est à rouvrir maintenant. À part.
pub fn reprendre(d: &Dossier) -> Rendu<bool> {
    let v = notes(d);
    if installe() && (services::retenu(d, SERVICE) || v.iter().any(|x| x.0.admin())) {
        crate::admin::demander("ghub", json!({ "Actif": true }), d, &mut |_| {})?;
        services::oublier(d);
    }
    rendre(d)
}
/// La partie qui ne demande pas d'autorisation.
pub fn rendre(d: &Dossier) -> Rendu<bool> {
    let dit = batteries::appliquer(d, &Choix::Souris(false));
    if Logos::lire(d).oui("Souris") {
        return Err(dit);
    }
    for (s, nom) in notes(d).iter().filter(|x| !x.0.admin()) {
        entrees::regler(*s, nom, true)?;
    }
    let la = d.donnee(FICHIER).is_file();
    oublier(d);
    Ok(la && installe())
}
/// Avec les droits : seulement le service de G HUB, et ses départs pour tous les comptes.
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("ghub", |v, d, _| {
    let actif = v["Actif"] == true;
    for (s, nom) in if actif { notes(d) } else { departs() }.iter().filter(|x| x.0.admin()) {
        entrees::regler(*s, nom, actif)?;
    }
    if pc::service_demarrage(SERVICE).is_some() {
        pc::service_regler(SERVICE, if actif { services::avant(d, SERVICE).unwrap_or(Demarrage::Auto) } else { Demarrage::Manuel })?;
        // S'il traîne, son démarrage est déjà changé : la suite se fera au prochain redémarrage.
        let temps = Duration::from_secs(20);
        let _ = if actif { pc::service_demarrer(SERVICE, temps) } else { pc::service_arreter(SERVICE, temps) };
    }
    Ok(Value::Null)
})];

/// Ce qui va changer, avant de le faire.
pub fn question() -> Fiche {
    use crate::app::Action;
    use crate::onglets::{Bloc, Ligne};
    let l = |nom: &str, texte: &str| Ligne::nouvelle(t(nom), t(texte));
    Fiche {
        titre: t("Se passer de G HUB ?"),
        texte: t("Opti Monor garde les réglages de ta souris en ce moment, ferme G HUB et l'empêche de partir avec Windows. Rien n'est désinstallé. Windows te demandera l'autorisation."),
        blocs: vec![Bloc::Lignes(vec![
            l("Ce qui reste", "La fréquence, les DPI, et la profondeur des clics sur une PRO X2 SUPERSTRIKE."),
            l("Ce qui s'arrête", "Les macros, les boutons personnalisés, les profils par jeu et l'éclairage réglés dans G HUB, pour la souris comme pour tes autres appareils Logitech."),
            l("Pour revenir", "Coupe la même ligne : G HUB repart comme avant, avec tous ses réglages."),
        ])],
        boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Se passer de G HUB"), true, Action::GHub(Geste::Quitter))],
        ..Default::default()
    }
}
pub fn rate(e: &str) -> String {
    tf("Rien n'a changé : %1", &[&e])
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn ghub_reconnu() {
        assert!(de_ghub("\"C:\\Program Files\\LGHUB\\system_tray\\lghub_system_tray.exe\" --minimized"));
        assert!(!de_ghub("C:\\Program Files\\Logitech\\Options\\x.exe") && !de_ghub(""));
    }
    #[test]
    fn ghub_note() {
        let d = Dossier(std::env::temp_dir().join(format!("opti-sans-ghub-{}", std::process::id())));
        assert!(notes(&d).is_empty());
        std::fs::create_dir_all(d.donnee("x").parent().unwrap()).unwrap();
        d.ecrire(FICHIER, &json!({ "Entrees": [["CU", "LGHUB"], ["LM", "LGHUB"], ["rien", "x"], 5] })).unwrap();
        assert_eq!(notes(&d), [(Source::CU, "LGHUB".to_string()), (Source::LM, "LGHUB".to_string())]);
        oublier(&d);
        assert!(notes(&d).is_empty() && !d.donnee(FICHIER).exists());
        let _ = std::fs::remove_dir_all(&d.0);
    }
}
