//! Le réglage « Ouvrir Windows sans l'Explorateur », côté barre : ce que le panneau montre, et les deux gestes. Le reste est dans `depart.rs`.
use crate::depart::{self, Racine, Refus};
use crate::panneau::Ligne;
use crate::{interface, noter};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::UI::WindowsAndMessaging::SetPropW;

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
        let fait = depart::eteindre(Racine::la_personne());
        noter(if fait { "l'ouverture de Windows est comme avant" } else { "l'ouverture de Windows n'a pas pu être remise comme avant" });
    }
}
/// Cette barre a été ouverte par `Depart.exe` : lui seul remet la valeur, une fois la preuve faite.
pub static OUVERTE_PAR_LUI: AtomicBool = AtomicBool::new(false);
/// Ses réglages, à l'ouverture de la session : un antivirus ou une sauvegarde les tient parfois quelques secondes. Illisibles ne veut pas
/// dire « ne pas remplacer l'Explorateur » : faux s'ils le restent, et rien n'est conclu.
pub fn reglages_lisibles() -> bool {
    lisible(&crate::lieux::reglages(), Duration::from_secs(8))
}
fn lisible(f: &Path, patience: Duration) -> bool {
    let debut = Instant::now();
    loop {
        match std::fs::read(f) {
            Ok(_) => return true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true, // jamais réglée : ses valeurs de départ
            Err(_) if debut.elapsed() >= patience => return false,
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}
/// La barre est à sa place, avec notre bureau : `f` est sa fenêtre. `Depart.exe` lit cette marque, que la barre se voie ou non.
pub fn installee(f: HWND) {
    let _ = unsafe { SetPropW(f, crate::veilleur::INSTALLEE, Some(HANDLE(1 as _))) };
    apres_l_ouverture();
}
/// Comment la dernière ouverture de Windows s'est-elle passée ? Si `Depart.exe` n'a rien fait, elle est rendue à l'Explorateur. Coupée net
/// (panne de courant), elle est à refaire, mais pas sans fin.
fn apres_l_ouverture() {
    let r = Racine::la_personne();
    if let Some(f) = exe().map(|f| f.to_string_lossy().into_owned()).filter(|f| est_allume() && depart::ailleurs(r, f)) {
        if depart::activer(r, &f, &depart::ce_pc(&f)).is_ok() {
            noter("l'ouverture de Windows suit Opti Monor dans son nouveau dossier");
        }
        return;
    }
    if est_allume() && depart::oubliee(r, &depart::ouvertures()) {
        depart::noter_raison(r, depart::OUBLIEE);
        depart::revenir(r);
        return noter("Depart.exe n'a pas fait son travail à l'ouverture de Windows : elle est rendue à l'Explorateur");
    }
    if !OUVERTE_PAR_LUI.load(Ordering::Relaxed) && est_allume() && !depart::est_arme(r) {
        let fait = depart::reprendre(r);
        noter(if fait { "la dernière ouverture de Windows avait été coupée : un autre essai la prochaine fois" } else { "l'ouverture de Windows reste celle de l'Explorateur" });
    }
}

/// Ce que le panneau montre sous le remplacement.
pub fn lignes(v: &mut Vec<Ligne>) {
    // Une version d'essai le montre toujours, et n'y touche jamais. Allumé, il reste là même si `Depart.exe` manque : il faut pouvoir l'éteindre.
    if !cfg!(feature = "scenario") && !est_allume() && (exe().is_none() || !interface::tenue()) {
        return;
    }
    let r = Racine::la_personne();
    v.push(Ligne::Depart);
    v.push(Ligne::Note(mot(REFUS.get(), est_allume().then(|| (exe().is_some(), depart::est_arme(r))), depart::raison(r).as_deref())));
}
/// La phrase sous l'interrupteur. `allume` : rien s'il est éteint ; sinon, si `Depart.exe` est là, et s'il est prêt pour la prochaine ouverture.
fn mot(refus: Option<Refus>, allume: Option<(bool, bool)>, raison: Option<&str>) -> &'static str {
    match (refus, allume, raison) {
        (Some(Refus::Dossier), ..) => "Impossible ici : Opti Monor doit être dans un dossier de ce PC, sans signe spécial dans son nom.",
        (Some(Refus::Autre), ..) => "Impossible ici : un autre programme ouvre déjà ta session.",
        (Some(Refus::Regle), ..) => "Impossible ici : ce PC est réglé par une entreprise, une école ou un autre outil.",
        (Some(Refus::Bloque), ..) => "Impossible ici : Windows ou un antivirus empêche ce programme de s'ouvrir.",
        (Some(Refus::Ecriture), ..) => "Windows n'a pas voulu changer ce réglage. Rien n'a bougé.",
        (None, Some((false, _)), _) => "Il manque Depart.exe à côté de la barre : un antivirus l'a peut-être retiré. Windows s'ouvre avec l'Explorateur. Éteins ce réglage, ou réinstalle Opti Monor.",
        (None, Some((true, true)), _) => "La prochaine fois, la barre s'ouvrira à la place de l'Explorateur. S'il y a un souci, il s'ouvrira tout seul.",
        (None, Some((true, false)), _) => "Allumé, mais pas prêt : la prochaine fois, c'est l'Explorateur qui s'ouvrira. Éteins-le, puis rallume-le.",
        (None, None, Some(depart::COUPEE)) => "Deux fois de suite, l'ouverture de Windows a été coupée avant la fin : l'Explorateur ouvre de nouveau ta session. Tu peux le rallumer.",
        (None, None, Some(depart::OUBLIEE)) => "Le programme qui devait ouvrir ta session n'a pas marché, peut-être à cause d'un antivirus : l'Explorateur ouvre de nouveau ta session.",
        (None, None, Some(depart::PAS_VOULUE)) => "La barre ne remplaçait plus celle de Windows à l'ouverture : l'Explorateur ouvre de nouveau ta session.",
        (None, None, Some(_)) => "La barre n'a pas tenu à l'ouverture, deux fois de suite : l'Explorateur ouvre de nouveau ta session.",
        (None, None, None) => "Aujourd'hui, Windows ouvre l'Explorateur, puis la barre le ferme. Ici, il ne s'ouvre plus du tout.",
    }
}
pub fn explication() -> Vec<Ligne> {
    use Ligne::*;
    vec![
        Titre("Avant d'ouvrir Windows sans l'Explorateur"),
        Note("Un réglage de Windows change : le programme qui ouvre ta session. Une tâche planifiée surveille chaque ouverture. Pour toi seulement, pas pour les autres personnes de ce PC."),
        Titre("Le risque"),
        Note("Si la barre ne s'ouvre pas, l'Explorateur s'ouvre à sa place. Après deux fois de suite, tout redevient comme avant."),
        Titre("Si l'écran reste noir"),
        Note("Attends une minute : l'Explorateur doit s'ouvrir tout seul."),
        Note("Sinon, redémarre et garde Maj enfoncée dès le début de l'ouverture, juste après ton mot de passe : l'Explorateur s'ouvre, pour cette fois."),
        Note("Ou Ctrl + Maj + Échap, Exécuter une nouvelle tâche, puis explorer.exe. Éteins ensuite ce réglage."),
        Titre("Ce qui change"),
        Note("Tes programmes du démarrage s'ouvrent comme d'habitude, sauf les applications du Store."),
        Titre("Pour revenir"),
        Note("Le même interrupteur, ou Ctrl + Alt + Maj + B."),
        DepartReponses,
    ]
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn chaque_cas_a_sa_phrase() {
        let sans = |raison| mot(None, None, raison);
        // Éteint par la personne : aucune trace d'un vieux souci.
        assert!(sans(None).starts_with("Aujourd'hui"));
        assert!(sans(Some(depart::COUPEE)).contains("coupée") && sans(Some("la barre manque")).contains("n'a pas tenu") && sans(Some(depart::OUBLIEE)).contains("antivirus"));
        // « La prochaine fois, la barre s'ouvrira » seulement si c'est vrai.
        for (la, arme) in [(true, true), (true, false), (false, true), (false, false)] {
            for raison in [None, Some(depart::COUPEE), Some("x")] {
                assert_eq!(mot(None, Some((la, arme)), raison).starts_with("La prochaine fois, la barre"), la && arme);
            }
        }
        assert!(mot(None, Some((false, true)), None).contains("Depart.exe"));
        // Toutes différentes, et toutes traduites.
        let mut v = [Refus::Dossier, Refus::Autre, Refus::Regle, Refus::Bloque, Refus::Ecriture].map(|r| mot(Some(r), None, None)).to_vec();
        v.extend([(true, true), (true, false), (false, true)].map(|a| mot(None, Some(a), None)));
        v.extend([None, Some(depart::COUPEE), Some(depart::OUBLIEE), Some(depart::PAS_VOULUE), Some("x")].map(sans));
        let n = v.len();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), n);
        let table = include_str!("anglais.tsv");
        for m in v {
            assert!(table.lines().any(|l| l.split_once('\t').is_some_and(|x| x.0 == m)), "{m}");
        }
    }
    /// Les deux sorties sont dites avant d'allumer.
    #[test]
    fn les_sorties_sont_dites_avant() {
        let t: Vec<&str> = explication().into_iter().filter_map(|l| if let Ligne::Note(t) = l { Some(t) } else { None }).collect();
        assert!(t.iter().any(|t| t.contains("Maj enfoncée dès le début")) && t.iter().any(|t| t.contains("Ctrl + Maj + Échap") && t.contains("explorer.exe") && t.contains("Éteins ensuite")));
    }
    /// Un antivirus tient `barre.ini` : on l'attend. Toujours tenu : rien n'est conclu. Absent : ce sont les valeurs de départ.
    #[test]
    fn des_reglages_occupes_s_attendent() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = std::env::temp_dir().join(format!("opti-depart-occupe-{}.ini", std::process::id()));
        assert!(lisible(&f, Duration::ZERO), "absent");
        std::fs::write(&f, "Remplacer=1").unwrap();
        let tenir = || std::fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        let lui = tenir();
        assert!(!lisible(&f, Duration::from_millis(250)), "tenu sans fin");
        let fil = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            drop(lui);
        });
        assert!(lisible(&f, Duration::from_secs(10)), "lâché après un moment");
        fil.join().unwrap();
        std::fs::remove_file(f).unwrap();
    }
}
