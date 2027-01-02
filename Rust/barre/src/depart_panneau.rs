//! Le réglage « Ouvrir Windows sans l'Explorateur », côté barre : ce que le panneau montre, et les deux gestes. Le reste est dans `depart.rs`.
//!
//! Le planificateur de tâches de Windows répond parfois après plusieurs secondes, ou jamais. La barre ne l'attend pas : tout ce qui lui parle se
//! fait à part (`a_part`), une chose après l'autre. Seul le registre est touché d'ici : éteindre se fait donc tout de suite.
use crate::depart::{self, Racine, Refus};
use crate::panneau::Ligne;
use crate::{interface, noter};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetPropW};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geste {
    /// Expliquer d'abord : rien n'est changé.
    Demander,
    Annuler,
    Allumer,
    Eteindre,
}
thread_local! {
    /// L'explication est à l'écran.
    static DEMANDE: Cell<bool> = const { Cell::new(false) };
}
/// Pourquoi ce PC ne l'a pas permis.
static REFUS: Mutex<Option<Refus>> = Mutex::new(None);
fn refuser(r: Option<Refus>) {
    *REFUS.lock().unwrap_or_else(|e| e.into_inner()) = r;
}

// ------------------------------------------------------------------ À part ------

type Travail = Box<dyn FnOnce() + Send>;
static ATELIER: Mutex<Option<mpsc::Sender<Travail>>> = Mutex::new(None);
/// Ce qui n'est pas encore fait.
static RESTE: (Mutex<u32>, Condvar) = (Mutex::new(0), Condvar::new());
/// Fait ceci sur un fil à part, après ce qui a été demandé avant.
fn a_part(quoi: impl FnOnce() + Send + 'static) {
    let mut a = ATELIER.lock().unwrap_or_else(|e| e.into_inner());
    let fil = a.get_or_insert_with(|| {
        let (dire, entendre) = mpsc::channel::<Travail>();
        let _ = std::thread::Builder::new().spawn(move || {
            for t in entendre {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(t));
                *RESTE.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
                RESTE.1.notify_all();
            }
        });
        dire
    });
    *RESTE.0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
    if fil.send(Box::new(quoi)).is_err() {
        *RESTE.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        *a = None; // ce fil n'a pas pu s'ouvrir : un autre, la prochaine fois
    }
}
/// Avant de fermer ce programme : tout est-il fait ? Attend, mais pas plus longtemps.
pub fn finir(au_plus: Duration) -> bool {
    let n = RESTE.0.lock().unwrap_or_else(|e| e.into_inner());
    RESTE.1.wait_timeout_while(n, au_plus, |n| *n > 0).is_ok_and(|(n, _)| *n == 0)
}
/// Une volonté de la personne par numéro : ce qui finit après coup, sur une volonté d'avant, est défait.
static VOLONTE: AtomicU32 = AtomicU32::new(0);
fn nouvelle_volonte() -> u32 {
    VOLONTE.fetch_add(1, Ordering::SeqCst) + 1
}
/// Il s'allume, à part.
static S_ALLUME: AtomicBool = AtomicBool::new(false);
/// À la fin d'un travail à part. Éteint entre-temps : la personne a le dernier mot.
fn sauf_si_eteint(r: Racine, volonte: u32) {
    if VOLONTE.load(Ordering::SeqCst) != volonte {
        depart::eteindre(r);
    }
}
/// Le registre tout de suite ; la tâche planifiée ensuite, à part.
fn eteindre(r: Racine) -> bool {
    nouvelle_volonte();
    let fait = depart::rendre_la_valeur(r);
    if fait {
        depart::oublier_la_raison(r);
    }
    fait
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
/// Ce que montre l'interrupteur : déjà allumé pendant qu'il s'allume.
pub fn se_montre_allume() -> bool {
    S_ALLUME.load(Ordering::Relaxed) || est_allume()
}
/// Un clic de la personne, et rien d'autre, mène à `Allumer`.
pub fn agir(g: Geste) {
    refuser(None);
    DEMANDE.set(g == Geste::Demander);
    if !interface::le_vrai_bureau() {
        return;
    }
    match g {
        // Seulement une fois que la barre a prouvé, sur ce PC, qu'elle tient la place.
        Geste::Allumer if interface::tenue() => {
            let Some(f) = exe().map(|f| f.to_string_lossy().into_owned()) else { return };
            let (volonte, chef) = (nouvelle_volonte(), crate::chef().0 as isize);
            S_ALLUME.store(true, Ordering::Relaxed);
            a_part(move || {
                let r = Racine::la_personne();
                let fait = if marche(&f) { depart::activer(r, &f, &depart::ce_pc(&f)) } else { Err(Refus::Bloque) };
                sauf_si_eteint(r, volonte);
                if VOLONTE.load(Ordering::SeqCst) == volonte {
                    match fait {
                        Ok(()) => noter("Windows s'ouvrira sans l'Explorateur, à la demande de la personne"),
                        Err(e) => {
                            noter(&format!("Windows ne s'ouvrira pas sans l'Explorateur : {e:?}"));
                            refuser(Some(e));
                        }
                    }
                    S_ALLUME.store(false, Ordering::Relaxed);
                }
                let _ = unsafe { PostMessageW(Some(HWND(chef as _)), crate::M_DEPART, WPARAM(0), LPARAM(0)) };
            });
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
/// La barre ne remplace plus l'Explorateur, ou la personne l'a éteint : l'ouverture de Windows redevient comme avant. Tout de suite, même si le
/// planificateur de tâches ne répond pas.
pub fn rendre() {
    if !interface::le_vrai_bureau() {
        return;
    }
    let r = Racine::la_personne();
    if S_ALLUME.swap(false, Ordering::Relaxed) || est_allume() {
        let fait = eteindre(r);
        noter(if fait { "l'ouverture de Windows est comme avant" } else { "l'ouverture de Windows n'a pas pu être remise comme avant" });
    }
    // Celle d'une fois d'avant aussi, si un programme s'est fermé avant de l'avoir retirée. Une seule demande à la fois.
    static EN_COURS: AtomicBool = AtomicBool::new(false);
    if depart::veilleur_a_congedier(r) && !EN_COURS.swap(true, Ordering::Relaxed) {
        a_part(|| {
            depart::congedier_le_veilleur(Racine::la_personne());
            EN_COURS.store(false, Ordering::Relaxed);
        });
    }
}
/// Pareil, mais pas par la personne : elle verra pourquoi.
pub fn rendre_parce_que(raison: &str) {
    let allume = est_allume();
    rendre();
    if allume && !est_allume() {
        depart::noter_raison(Racine::la_personne(), raison);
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
    if !est_allume() {
        return;
    }
    let volonte = VOLONTE.load(Ordering::SeqCst);
    a_part(move || {
        apres_l_ouverture();
        sauf_si_eteint(Racine::la_personne(), volonte);
    });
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
    if S_ALLUME.load(Ordering::Relaxed) {
        return v.push(Ligne::Note("Un instant : Windows prépare ce réglage."));
    }
    let refus = *REFUS.lock().unwrap_or_else(|e| e.into_inner());
    v.push(Ligne::Note(mot(refus, est_allume().then(|| (exe().is_some(), depart::est_arme(r))), depart::raison(r).as_deref())));
}
/// La phrase sous l'interrupteur. `allume` : rien s'il est éteint ; sinon, si `Depart.exe` est là, et s'il est prêt pour la prochaine ouverture.
fn mot(refus: Option<Refus>, allume: Option<(bool, bool)>, raison: Option<&str>) -> &'static str {
    match (refus, allume, raison) {
        (Some(Refus::Dossier), ..) => "Impossible ici : Opti Monor doit être dans un dossier de ce PC, sans signe spécial dans son nom.",
        (Some(Refus::Autre), ..) => "Impossible ici : un autre programme ouvre déjà ta session.",
        (Some(Refus::Regle), ..) => "Impossible ici : ce PC est réglé par une entreprise, une école ou un autre outil.",
        (Some(Refus::Bloque), ..) => "Impossible ici : Windows ou un antivirus empêche ce programme de s'ouvrir.",
        (Some(Refus::Ecriture), ..) => "Windows n'a pas voulu changer ce réglage. Rien n'a bougé.",
        (Some(Refus::Veilleur), ..) => "Les tâches planifiées de Windows ne répondent pas, et ce réglage en a besoin pour surveiller l'ouverture. Rien n'a bougé : réessaie dans un moment.",
        (None, Some((false, _)), _) => "Il manque Depart.exe à côté de la barre : un antivirus l'a peut-être retiré. Windows s'ouvre avec l'Explorateur. Éteins ce réglage, ou réinstalle Opti Monor.",
        (None, Some((true, true)), _) => "La prochaine fois, la barre s'ouvrira à la place de l'Explorateur. S'il y a un souci, il s'ouvrira tout seul.",
        (None, Some((true, false)), _) => "Allumé, mais pas prêt : la prochaine fois, c'est l'Explorateur qui s'ouvrira. Éteins-le, puis rallume-le.",
        (None, None, Some(depart::COUPEE)) => "Deux fois de suite, l'ouverture de Windows a été coupée avant la fin : l'Explorateur ouvre de nouveau ta session. Tu peux le rallumer.",
        (None, None, Some(depart::OUBLIEE)) => "Le programme qui devait ouvrir ta session n'a pas marché, peut-être à cause d'un antivirus : l'Explorateur ouvre de nouveau ta session.",
        (None, None, Some(depart::PAS_VOULUE)) => "La barre ne remplaçait plus celle de Windows à l'ouverture : l'Explorateur ouvre de nouveau ta session.",
        (None, None, Some(depart::SECOURS_TOMBE)) => "Le programme qui surveille la barre s'arrêtait sans cesse, peut-être à cause d'un antivirus : l'Explorateur ouvre de nouveau ta session.",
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
        Note("Sinon, Ctrl + Maj + Échap, Exécuter une nouvelle tâche, puis explorer.exe. Éteins ensuite ce réglage."),
        Note("Si ça recommence : garde Maj enfoncée dès le début de l'ouverture, juste après ton mot de passe. L'Explorateur s'ouvre, pour cette fois."),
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
        let mut v = [Refus::Dossier, Refus::Autre, Refus::Regle, Refus::Bloque, Refus::Ecriture, Refus::Veilleur].map(|r| mot(Some(r), None, None)).to_vec();
        v.extend([(true, true), (true, false), (false, true)].map(|a| mot(None, Some(a), None)));
        v.extend([None, Some(depart::COUPEE), Some(depart::OUBLIEE), Some(depart::PAS_VOULUE), Some(depart::SECOURS_TOMBE), Some("x")].map(sans));
        let n = v.len();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), n);
        let table = include_str!("anglais.tsv");
        for m in v {
            assert!(table.lines().any(|l| l.split_once('\t').is_some_and(|x| x.0 == m)), "{m}");
        }
    }
    /// Le planificateur de Windows fige parfois des secondes : la barre ne l'attend jamais, et tout se fait dans l'ordre demandé.
    #[test]
    fn la_barre_n_attend_pas() {
        use std::sync::Arc;
        let (debut, vu) = (Instant::now(), Arc::new(Mutex::new(vec![])));
        for n in 0..3 {
            let vu = vu.clone();
            a_part(move || {
                std::thread::sleep(Duration::from_millis(300));
                vu.lock().unwrap().push((n, std::thread::current().id()));
            });
        }
        a_part(|| panic!("une panne ne bloque pas la suite"));
        assert!(debut.elapsed() < Duration::from_millis(200), "{:?}", debut.elapsed());
        assert!(!finir(Duration::from_millis(50)), "pas encore");
        assert!(finir(Duration::from_secs(20)));
        let vu = vu.lock().unwrap();
        assert!(vu.iter().map(|x| x.0).eq(0..3) && vu.iter().all(|x| x.1 != std::thread::current().id()));
    }
    /// Éteint pendant qu'il s'allume encore, à part : il reste éteint, quel que soit celui qui finit le dernier.
    #[test]
    fn la_personne_a_le_dernier_mot() {
        use crate::depart::essais::Faux;
        use crate::veilleur::planificateur::{DEMANDES, TACHE};
        let (f, pc) = (Faux::nouveau("dernier-mot"), depart::Pc { machine: None, regle: false, disque_fixe: true });
        let (r, exe) = (f.0, "C:\\Opti\\Depart.exe");
        let volonte = nouvelle_volonte();
        depart::activer(r, exe, &pc).unwrap();
        sauf_si_eteint(r, volonte);
        assert!(depart::est_arme(r), "personne n'a changé d'avis");
        // Éteint : la valeur est rendue tout de suite, sans une question au planificateur sur ce fil.
        let avant = DEMANDES.get();
        assert!(eteindre(r) && !depart::est_arme(r) && depart::raison(r).is_none());
        assert_eq!(DEMANDES.get(), avant);
        // L'allumage d'avant finit seulement maintenant.
        depart::activer(r, exe, &pc).unwrap();
        sauf_si_eteint(r, volonte);
        assert!(!depart::est_arme(r) && !depart::est_voulu(r) && TACHE.with(|t| t.borrow().is_none()));
    }
    /// Les deux sorties sont dites avant d'allumer.
    #[test]
    fn les_sorties_sont_dites_avant() {
        let t: Vec<&str> = explication().into_iter().filter_map(|l| if let Ligne::Note(t) = l { Some(t) } else { None }).collect();
        let ou = |mots: &[&str]| t.iter().position(|t| mots.iter().all(|m| t.contains(m)));
        // Maj demande que `Depart.exe` marche : ce n'est donc pas le premier geste à essayer.
        let (gestionnaire, maj) = (ou(&["Ctrl + Maj + Échap", "Exécuter une nouvelle tâche", "explorer.exe", "Éteins ensuite"]), ou(&["Maj enfoncée dès le début"]));
        assert!(gestionnaire.is_some() && gestionnaire < maj, "{gestionnaire:?} {maj:?}");
        let table = include_str!("anglais.tsv");
        for m in t {
            assert!(table.lines().any(|l| l.split_once('\t').is_some_and(|x| x.0 == m)), "{m}");
        }
    }
    /// Un antivirus tient `barre.ini` : on l'attend. Toujours tenu : rien n'est conclu. Absent : ce sont les valeurs de départ.
    #[test]
    fn des_reglages_occupes_s_attendent() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = crate::essai::place("opti-depart-occupe.ini");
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
