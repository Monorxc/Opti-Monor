//! Le réglage « Ouvrir Windows sans l'Explorateur », côté barre : ce que le panneau montre, et les deux gestes. Le reste est dans `depart.rs`.
use crate::depart::{self, Racine, Refus};
use crate::panneau::Ligne;
use crate::{interface, noter};
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geste {
    /// Expliquer d'abord : rien n'est changé.
    Demander,
    Annuler,
    Allumer,
    Eteindre,
}
thread_local! {
    /// L'explication est à l'écran ; pourquoi ce PC ne l'a pas permis.
    static DEMANDE: Cell<bool> = const { Cell::new(false) };
    static REFUS: Cell<Option<Refus>> = const { Cell::new(None) };
}
fn exe() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|d| d.join("Depart.exe")).filter(|f| f.is_file())
}
/// L'explication est-elle ouverte ?
pub fn demande() -> bool {
    DEMANDE.get()
}
pub fn est_allume() -> bool {
    interface::le_vrai_bureau() && depart::est_voulu(Racine::la_personne())
}
/// Un clic de la personne, et rien d'autre, mène à `Allumer`.
pub fn agir(g: Geste) {
    REFUS.set(None);
    DEMANDE.set(g == Geste::Demander);
    if !interface::le_vrai_bureau() {
        return;
    }
    match g {
        // Seulement une fois que la barre a prouvé, sur ce PC, qu'elle tient la place.
        Geste::Allumer if interface::tenue() => {
            let Some(f) = exe().map(|f| f.to_string_lossy().into_owned()) else { return };
            let r = if marche(&f) { depart::activer(Racine::la_personne(), &f, &depart::ce_pc(&f)) } else { Err(Refus::Bloque) };
            match r {
                Ok(()) => noter("Windows s'ouvrira sans l'Explorateur, à la demande de la personne"),
                Err(e) => {
                    noter(&format!("Windows ne s'ouvrira pas sans l'Explorateur : {e:?}"));
                    REFUS.set(Some(e));
                }
            }
        }
        Geste::Eteindre => rendre(),
        _ => {}
    }
}
/// `Depart.exe` s'ouvre-t-il sur ce PC ? Un antivirus qui l'arrête ici l'arrêterait aussi à l'ouverture.
fn marche(f: &str) -> bool {
    let Ok(mut p) = std::process::Command::new(f).arg("--etat").spawn() else { return false };
    for _ in 0..60 {
        if let Ok(Some(c)) = p.try_wait() {
            return c.code().is_some_and(|c| (0..=2).contains(&c));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = p.kill();
    false
}
/// La barre ne remplace plus l'Explorateur, ou la personne l'a éteint : l'ouverture de Windows redevient comme avant.
pub fn rendre() {
    if est_allume() {
        let fait = depart::revenir(Racine::la_personne());
        noter(if fait { "l'ouverture de Windows est comme avant" } else { "l'ouverture de Windows n'a pas pu être remise comme avant" });
    }
}
/// Cette barre a été ouverte par `Depart.exe` : lui seul remet la valeur, une fois la preuve faite.
pub static OUVERTE_PAR_LUI: AtomicBool = AtomicBool::new(false);
/// La barre tient la place. La dernière ouverture avait été coupée net (panne de courant) : elle est à refaire, mais pas sans fin.
pub fn apres_une_coupure() {
    let r = Racine::la_personne();
    if let Some(f) = exe().map(|f| f.to_string_lossy().into_owned()).filter(|f| est_allume() && depart::ailleurs(r, f)) {
        if depart::activer(r, &f, &depart::ce_pc(&f)).is_ok() {
            noter("l'ouverture de Windows suit Opti Monor dans son nouveau dossier");
        }
        return;
    }
    if !OUVERTE_PAR_LUI.load(Ordering::Relaxed) && est_allume() && !depart::est_arme(r) {
        let fait = depart::reprendre(r);
        noter(if fait { "la dernière ouverture de Windows avait été coupée : un autre essai la prochaine fois" } else { "l'ouverture de Windows reste celle de l'Explorateur" });
    }
}

/// Ce que le panneau montre sous le remplacement.
pub fn lignes(v: &mut Vec<Ligne>) {
    // Une version d'essai le montre toujours, et n'y touche jamais.
    if !cfg!(feature = "scenario") && (exe().is_none() || !(interface::tenue() || est_allume())) {
        return;
    }
    v.push(Ligne::Depart);
    v.push(Ligne::Note(match REFUS.get() {
        Some(Refus::Dossier) => "Impossible ici : Opti Monor doit être dans un dossier de ce PC, sans signe spécial dans son nom.",
        Some(Refus::Autre) => "Impossible ici : un autre programme ouvre déjà ta session.",
        Some(Refus::Regle) => "Impossible ici : ce PC est réglé par une entreprise, une école ou un autre outil.",
        Some(Refus::Bloque) => "Impossible ici : Windows ou un antivirus empêche ce programme de s'ouvrir.",
        Some(Refus::Ecriture) => "Windows n'a pas voulu changer ce réglage. Rien n'a bougé.",
        None if est_allume() => "La prochaine fois, la barre s'ouvrira à la place de l'Explorateur. S'il y a un souci, il s'ouvrira tout seul.",
        None if depart::raison(Racine::la_personne()).is_some() => "La barre n'a pas tenu à l'ouverture, deux fois de suite : l'Explorateur ouvre de nouveau ta session.",
        None => "Aujourd'hui, Windows ouvre l'Explorateur, puis la barre le ferme. Ici, il ne s'ouvre plus du tout.",
    }));
}
pub fn explication() -> Vec<Ligne> {
    use Ligne::*;
    vec![
        Titre("Avant d'ouvrir Windows sans l'Explorateur"),
        Note("Un réglage de Windows change : le programme qui ouvre ta session. Pour toi seulement, pas pour les autres personnes de ce PC."),
        Titre("Le risque"),
        Note("Si la barre ne s'ouvre pas, l'Explorateur s'ouvre à sa place. Après deux fois de suite, tout redevient comme avant."),
        Note("Si l'écran reste noir : Ctrl + Maj + Échap, Exécuter une nouvelle tâche, puis explorer.exe."),
        Titre("Ce qui change"),
        Note("Tes programmes du démarrage s'ouvrent comme d'habitude, sauf les applications du Store."),
        Titre("Pour revenir"),
        Note("Le même interrupteur, ou Ctrl + Alt + Maj + B."),
        DepartReponses,
    ]
}
