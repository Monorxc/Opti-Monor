//! `Depart.exe` : ce que Windows ouvre à la place de l'Explorateur, si la personne l'a demandé (voir `depart.rs`). Tout petit, sans fenêtre, et
//! parti dès que le bureau est là.
//!
//!   Depart.exe --ouvrir-la-session   le travail de Windows seulement : ouvre la barre, attend la preuve qu'elle tient la place, sinon l'Explorateur
//!   Depart.exe --travail ...         la suite, sous la garde d'un interpréteur de commandes (voir `depart::garde`)
//!   Depart.exe --veiller-l-ouverture ouvert par la tâche planifiée, si `Barre.exe` n'a pas pu le faire (voir `veilleur.rs`)
//!   Depart.exe --activer             0 fait ; 2 dossier, 3 un autre programme, 4 une règle, 5 pas pu écrire, 6 la barre ne remplace pas encore l'Explorateur,
//!                                    7 le planificateur de tâches refuse ou ne répond pas
//!   Depart.exe --revenir             remet l'ouverture comme avant ; 0 fait
//!   Depart.exe --etat                0 éteint, 1 allumé, 2 allumé mais pas prêt (la dernière ouverture n'a pas fini)
//!   Depart.exe --programmes          les programmes du démarrage de la personne (voir `ouverture.rs`)
//!   --donnees <dossier> avec chacune
#![windows_subsystem = "windows"]
#[path = "../depart.rs"]
#[allow(dead_code)]
mod depart;
#[cfg(test)]
#[path = "../essai.rs"]
mod essai;
#[path = "../ouverture.rs"]
mod ouverture;
#[path = "../veilleur.rs"]
mod veilleur;

use depart::Racine;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use veilleur::{chemin, la_barre, ouvrir_l_explorateur, programme, sans_tuyaux, tenue_par, tout_arreter, Lieux};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CLEANBOOT};

/// Une barre ouverte ainsi sait que l'Explorateur n'est pas là, et ne l'attend pas. Elle finit avec ce code si elle ne doit pas le remplacer.
const SANS_LUI: &str = "--sans-explorateur";
const PAS_VOULU: i32 = 20;
/// Ou avec celui-ci : ses réglages existent, mais un autre programme les a tenus tout ce temps. Elle ne sait donc pas ce que la personne veut.
const REGLAGES_OCCUPES: i32 = 21;
/// Le temps laissé à la barre, sur un PC lent, pour tenir la place.
const BARRE: Duration = Duration::from_secs(30);
/// Quoi qu'il arrive, ce programme ne dure pas plus : l'Explorateur s'ouvre alors. Chaque étape a sa limite : lire et écrire quelques valeurs
/// (une fraction de seconde d'habitude), attendre la barre, puis, s'il le faut, l'Explorateur lui-même.
const PREPARER: Duration = Duration::from_secs(20);
const ATTENDRE_LA_BARRE: Duration = Duration::from_secs(45);
const AU_PLUS: Duration = Duration::from_secs(150);
/// Le temps laissé à `--travail` pour dire qu'il est là. Un antivirus ou une règle de ce PC peut arrêter l'interpréteur de commandes.
const SIGNE: Duration = Duration::from_secs(10);
/// Tenue d'affilée pendant ce temps, vue du dehors : c'est la preuve.
const PREUVE: Duration = Duration::from_millis(700);

// ------------------------------------------------------------------ La minuterie ------

/// L'heure, en millisecondes depuis l'allumage, où tout s'arrête.
static LIMITE: AtomicU64 = AtomicU64::new(0);
/// Ce programme a ouvert la barre.
static OUVRE: AtomicBool = AtomicBool::new(false);
fn encore(d: Duration) {
    LIMITE.store(unsafe { GetTickCount64() } + d.as_millis() as u64, Ordering::Relaxed);
}
/// À poser avant toute autre chose : si la suite se fige, la personne a quand même l'Explorateur. `garde` : l'interpréteur de commandes
/// attend derrière et l'ouvrira ; sinon, c'est fait ici.
fn minuterie(garde: bool) {
    encore(PREPARER);
    let _ = std::thread::Builder::new().spawn(move || {
        loop {
            let reste = LIMITE.load(Ordering::Relaxed).saturating_sub(unsafe { GetTickCount64() });
            if reste == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(reste));
        }
        // Figé, mais après coup : le bureau est là, il n'y a rien à ouvrir.
        if veilleur::quelqu_un_tient() {
            fin_nette(0);
        }
        // Une barre ouverte d'ici et qui ne tient rien garderait la place.
        if OUVRE.load(Ordering::Relaxed) {
            au_plus(Duration::from_secs(6), || tout_arreter(&Lieux::ici(None)));
        }
        if !garde {
            // Lui d'abord. Le reste ensuite, et sans l'attendre longtemps : c'est peut-être ça qui est figé.
            let _ = l_explorateur_seul();
            au_plus(Duration::from_secs(3), || {
                let r = Racine::la_personne();
                depart::desarmer(r);
                if depart::ouverture().is_some_and(|n| depart::commence(r, n)) {
                    depart::compter(r);
                }
                depart::ratee(r, "Depart.exe s'est figé");
                Lieux::ici(None).noter("trop long : Depart.exe s'arrête, l'Explorateur est ouvert");
            });
        }
        fin_nette(9);
    });
}
/// Fait ceci sans l'attendre plus longtemps.
fn au_plus(d: Duration, f: impl FnOnce() + Send + 'static) {
    let (dire, entendre) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().spawn(move || {
        f();
        let _ = dire.send(());
    });
    let _ = entendre.recv_timeout(d);
}
/// Sans passer par la fin ordinaire d'un programme : elle attendrait ce qui est figé.
fn fin_nette(code: u32) {
    let _ = unsafe { TerminateProcess(GetCurrentProcess(), code) };
}
fn l_explorateur_seul() -> std::io::Result<Child> {
    sans_tuyaux(&mut Command::new(veilleur::dossier_de_windows().join("explorer.exe"))).spawn()
}
/// Les pannes que les essais provoquent, par la variable `OPTI_DEPART_PANNE` : « plante@retire », « fige@travail », « lent@travail »... plusieurs avec des
/// virgules. Jamais dans la version donnée : là, cette fonction est vide et la variable n'est lue nulle part.
#[cfg(feature = "scenario")]
fn panne(ou: &str) {
    let v = std::env::var("OPTI_DEPART_PANNE").unwrap_or_default();
    for p in v.split(',').filter_map(|p| p.trim().split_once('@')).filter(|p| p.1 == ou) {
        Lieux::ici(None).noter(&format!("essai : {}@{}", p.0, p.1));
        match p.0 {
            "plante" => _ = unsafe { TerminateProcess(GetCurrentProcess(), 0xC000_0005) },
            "fige" => loop {
                std::thread::sleep(Duration::from_secs(3600));
            },
            "panique" => panic!("essai"),
            // Plus que `SIGNE`, moins que `PREPARER`.
            "lent" => std::thread::sleep(Duration::from_secs(14)),
            _ => {}
        }
    }
}
#[cfg(not(feature = "scenario"))]
#[inline(always)]
fn panne(_: &str) {}

/// Dit à Windows que le bureau est là : il peut quitter l'écran de bienvenue. Rend combien l'ont entendu.
fn le_bureau_est_la() -> usize {
    [w!("ShellDesktopSwitchEvent"), w!("msgina: ShellReadyEvent")]
        .into_iter()
        .filter(|n| unsafe { OpenEventW(EVENT_MODIFY_STATE, false, *n).is_ok_and(|h| { let r = SetEvent(h); let _ = CloseHandle(h); r.is_ok() }) })
        .count()
}
/// Maj, gardée enfoncée pendant l'ouverture : la personne veut Windows comme avant, cette fois-ci.
fn maj() -> bool {
    (unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) }) < 0
}

// ------------------------------------------------------------- Ouvrir la session ------

/// Ce qui est arrivé à la barre.
enum Fin {
    Tenue,
    PasVoulu,
    Maj,
    Ratee(String),
}
fn ouvrir_la_barre(l: &Lieux) -> std::result::Result<Child, String> {
    if !l.barre.is_file() {
        return Err("la barre manque".into());
    }
    encore(ATTENDRE_LA_BARRE);
    OUVRE.store(true, Ordering::Relaxed);
    sans_tuyaux(Command::new(&l.barre).arg(SANS_LUI).arg("--donnees").arg(&l.donnees)).spawn().map_err(|e| format!("la barre n'a pas pu s'ouvrir : {e}"))
}
fn attendre_la_preuve(mut b: Child) -> Fin {
    let debut = Instant::now();
    let mut depuis: Option<Instant> = None;
    let mut maj_depuis: Option<Instant> = None;
    loop {
        if let Ok(Some(c)) = b.try_wait() {
            let c = c.code().unwrap_or(0);
            return match c {
                PAS_VOULU => Fin::PasVoulu,
                REGLAGES_OCCUPES => Fin::Ratee("les réglages de la barre étaient tenus par un autre programme".into()),
                c => Fin::Ratee(format!("la barre s'est arrêtée (code {c:#x})")),
            };
        }
        if maj() {
            if maj_depuis.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(400) {
                return Fin::Maj;
            }
        } else {
            maj_depuis = None;
        }
        if tenue_par(b.id()) {
            if depuis.get_or_insert_with(Instant::now).elapsed() >= PREUVE {
                return Fin::Tenue;
            }
        } else {
            depuis = None;
        }
        if debut.elapsed() > BARRE {
            return Fin::Ratee("la barre n'a pas tenu la place à temps".into());
        }
        unsafe { WaitForSingleObject(HANDLE(b.as_raw_handle() as _), 60) };
    }
}
/// `--travail` s'ouvre parfois après qu'on a cessé de l'attendre (un antivirus qui regarde l'interpréteur de commandes) : l'autre a pu tout finir,
/// et une seconde barre ou un second Explorateur ferait du désordre.
#[derive(Debug, PartialEq)]
enum Tour {
    AMoi,
    /// Un bureau est déjà là, et personne n'a pris ce travail : il ne reste qu'à préparer la prochaine ouverture.
    DejaTenue,
    /// Un autre `Depart.exe` l'a pris, et finira ou a fini.
    AUnAutre,
}
/// `a_lui` : ce travail n'a encore été pris par personne. Une nouvelle demande de Windows en pleine session, elle, n'est pas un retard.
fn a_qui_le_tour(tenue: bool, premiere: bool, a_lui: impl FnOnce() -> bool) -> Tour {
    match () {
        _ if !premiere => Tour::AMoi,
        _ if !a_lui() => Tour::AUnAutre,
        _ if tenue => Tour::DejaTenue,
        _ => Tour::AMoi,
    }
}
/// Un seul programme ouvre la session à la fois : l'interpréteur de commandes a pu ouvrir `--travail` juste quand on ne l'attendait plus.
fn seul_au_travail() -> bool {
    unsafe { CreateMutexW(None, true, w!("Local\\OptiMonor.Depart.Travail")).is_err() || GetLastError() != ERROR_ALREADY_EXISTS }
}
fn nom_du_signe(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\OptiMonor.Depart.Signe.{pid}"))
}
/// Ce que Windows ouvre : la valeur est retirée tout de suite, puis la suite est confiée à un interpréteur de commandes sans fenêtre, qui
/// ouvrira l'Explorateur si elle finit mal. Sans signe de lui, ce programme fait la suite lui-même.
fn commencer(l: &Lieux) -> i32 {
    panne("debut");
    let r = Racine::la_personne();
    // La valeur d'abord : à partir d'ici, une coupure rend l'ouverture suivante à Windows.
    let arme = depart::est_arme(r);
    depart::desarmer(r);
    panne("retire");
    // Comptée ratée dès maintenant : quoi qu'il arrive ensuite, elle compte.
    let premiere = depart::ouverture().is_none_or(|n| depart::commence(r, n));
    if premiere && depart::est_voulu(r) {
        depart::compter(r);
    }
    panne("compte");
    let pid = std::process::id();
    let signe = unsafe { CreateEventW(None, true, false, &nom_du_signe(pid)) };
    let suite = format!("{}{}{SIGNER} {pid}", if arme { "--arme " } else { "" }, if premiere { "" } else { "--encore " });
    let garde = sans_tuyaux(Command::new(veilleur::dossier_de_windows().join("System32\\cmd.exe")).raw_arg(depart::garde(&l.depart.to_string_lossy(), &suite)).creation_flags(CREATE_NO_WINDOW.0)).spawn();
    match (garde, signe) {
        (Ok(mut g), Ok(signe)) => {
            match unsafe { WaitForMultipleObjects(&[signe, HANDLE(g.as_raw_handle() as _)], false, SIGNE.as_millis() as u32) } {
                WAIT_OBJECT_0 => return 0,
                // `--travail` a planté aussitôt : l'Explorateur est déjà demandé.
                _ if matches!(g.try_wait(), Ok(Some(c)) if c.code() == Some(depart::EXPLORATEUR_OUVERT)) => {
                    depart::ratee(r, "Depart.exe s'est arrêté");
                    return 0;
                }
                _ => {
                    let _ = (g.kill(), g.wait());
                    l.noter("l'interpréteur de commandes n'a pas répondu : Depart.exe continue sans lui");
                }
            }
        }
        (Err(e), _) => l.noter(&format!("l'interpréteur de commandes ne s'ouvre pas ({e}) : Depart.exe continue sans lui")),
        (Ok(_), Err(_)) => return 0, // pas de signe possible, mais il est ouvert, et il garde
    }
    encore(PREPARER);
    if !seul_au_travail() {
        return 0;
    }
    ouvrir_la_session(l, arme, premiere)
}
const ARME: &str = "--arme";
const ENCORE: &str = "--encore";
const SIGNER: &str = "--signe";
/// `--travail`, sous la garde de l'interpréteur de commandes.
fn travailler(l: &Lieux, args: &[String]) -> i32 {
    panne("travail");
    if !seul_au_travail() {
        return 0;
    }
    if let Some(pid) = args.iter().position(|a| a == SIGNER).and_then(|i| args.get(i + 1)?.parse().ok()) {
        unsafe {
            if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &nom_du_signe(pid)) {
                let _ = (SetEvent(h), CloseHandle(h));
            }
        }
    }
    panne("signe");
    let la = |n: &str| args.iter().any(|a| a == n);
    ouvrir_la_session(l, la(ARME), !la(ENCORE))
}
/// Ce que devient le réglage, une fois l'Explorateur ouvert.
enum Apres {
    Reessayer,
    PourDeBon,
    Rien,
}
/// Zéro seulement si un bureau est là, le nôtre ou celui de Windows, ou la barre seule quand aucun des deux ne peut venir. Tout autre code, et l'interpréteur de commandes ouvre l'Explorateur.
fn ouvrir_la_session(l: &Lieux, etait_arme: bool, premiere: bool) -> i32 {
    let r = Racine::la_personne();
    match a_qui_le_tour(veilleur::quelqu_un_tient(), premiere, || depart::ouverture().is_none_or(|n| depart::prendre_le_travail(r, n))) {
        Tour::AMoi => {}
        Tour::AUnAutre => {
            l.noter("arrivé trop tard : un autre Depart.exe ouvre ou a ouvert la session");
            return 0;
        }
        Tour::DejaTenue => {
            encore(AU_PLUS);
            depart::ne_pas_compter(r);
            let arme = etait_arme && depart::armer(r);
            l.noter(if arme { "un bureau est déjà là : rien à ouvrir, prêt pour la prochaine fois" } else { "un bureau est déjà là : rien à ouvrir" });
            return 0;
        }
    }
    let _ = std::fs::create_dir_all(&l.donnees);
    let voulu = depart::est_voulu(r);
    // Lui d'abord, toujours : la valeur est déjà retirée, et le reste demande parfois un service de Windows qui n'est pas encore prêt.
    let rendre = |apres: Apres, pourquoi: &str| {
        l.noter(pourquoi);
        encore(AU_PLUS);
        let la = ouvrir_l_explorateur(l);
        match apres {
            Apres::Reessayer if la => _ = depart::armer(r),
            Apres::PourDeBon => _ = depart::revenir(r),
            _ => {}
        }
        // Avec la barre seule non plus, rien à ouvrir derrière : à côté d'un inconnu, l'Explorateur ne montre qu'un dossier.
        i32::from(!la && !veilleur::faute_de_mieux(l))
    };
    // Windows rouvre l'interface quand elle plante : la session, elle, est ouverte depuis longtemps.
    if !premiere {
        return rendre(if etait_arme { Apres::Reessayer } else { Apres::Rien }, "Windows redemande une interface en pleine session : l'Explorateur");
    }
    if !voulu {
        return rendre(Apres::Rien, "éteint : l'Explorateur");
    }
    // Laissée exprès à l'Explorateur : ce n'est pas un raté.
    let expres = |pourquoi: &str| {
        depart::ne_pas_compter(r);
        rendre(Apres::Reessayer, pourquoi)
    };
    if unsafe { GetSystemMetrics(SM_CLEANBOOT) } != 0 {
        return expres("mode sans échec : l'Explorateur");
    }
    if maj() {
        return expres("Maj est enfoncée : l'Explorateur, cette fois-ci");
    }
    if depart::laisser_finir(r, ouverture::a_finir(r, Racine(HKEY_LOCAL_MACHINE))) {
        return expres("une installation attend l'Explorateur pour finir : à lui, cette fois-ci");
    }
    if depart::rates(r) > depart::RATES {
        return rendre(Apres::PourDeBon, "trop d'ouvertures ratées : tout est rendu à Windows");
    }
    let debut = Instant::now();
    let fin = ouvrir_la_barre(l).map_or_else(Fin::Ratee, attendre_la_preuve);
    panne("preuve");
    match fin {
        Fin::Tenue => {
            let n = le_bureau_est_la();
            depart::reussie(r);
            if let Err(e) = sans_tuyaux(Command::new(&l.depart).arg("--programmes").arg("--donnees").arg(&l.donnees)).spawn() {
                l.noter(&format!("programmes du démarrage : {e}"));
            }
            panne("tenue");
            let ms = debut.elapsed().as_millis();
            let arme = depart::armer(r);
            l.noter(&format!("la barre tient la place après {ms} ms ; Windows prévenu ({n} sur 2) ; {}", if arme { "prêt pour la prochaine fois" } else { "pas remis pour la prochaine fois" }));
            0
        }
        Fin::PasVoulu => {
            tout_arreter(l);
            depart::noter_raison(r, depart::PAS_VOULUE);
            rendre(Apres::PourDeBon, "la barre ne remplace plus l'Explorateur : l'ouverture est rendue à Windows")
        }
        Fin::Maj => {
            tout_arreter(l);
            depart::reussie(r);
            rendre(Apres::Reessayer, "Maj est enfoncée : l'Explorateur, cette fois-ci")
        }
        Fin::Ratee(p) => {
            tout_arreter(l);
            depart::noter_raison(r, &p);
            let (apres, suite) = if depart::rates(r) < depart::RATES { (Apres::Reessayer, "l'Explorateur, et un autre essai la prochaine fois") } else { (Apres::PourDeBon, "deux fois de suite, tout est rendu à Windows") };
            rendre(apres, &format!("{p} : {suite}"))
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let demande = |n: &str| args.iter().any(|a| a == n);
    let ouvre = demande(depart::OUVRIR);
    if ouvre {
        panne("avant");
        minuterie(false);
    } else if demande(depart::TRAVAIL) {
        minuterie(true);
    }
    let l = Lieux::ici(args.iter().position(|a| a == "--donnees").and_then(|i| args.get(i + 1)).map(PathBuf::from));
    let r = Racine::la_personne();
    let code = if ouvre {
        // Rien derrière lui : s'il finit mal, même sur une erreur de notre fait, l'Explorateur s'ouvre d'ici.
        let code = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| commencer(&l))).unwrap_or(101);
        if code != 0 {
            let _ = l_explorateur_seul();
        }
        code
    } else if demande(depart::TRAVAIL) {
        travailler(&l, &args)
    } else if demande(veilleur::VEILLER) {
        panne("veiller");
        veilleur::veiller(&l)
    } else if demande("--programmes") {
        ouverture::tout_ouvrir(&args, &|t| l.noter(t))
    } else if demande("--activer") {
        activer(r, &l)
    } else if demande("--revenir") {
        i32::from(!depart::eteindre(r))
    } else if demande("--etat") {
        match (depart::est_voulu(r), depart::est_arme(r)) {
            (true, true) => 1,
            (true, false) => 2,
            _ => 0,
        }
    } else {
        1
    };
    std::process::exit(code);
}
fn activer(r: Racine, l: &Lieux) -> i32 {
    // La preuve que la barre sait le faire sur ce PC : elle le fait en ce moment.
    let pid = la_barre().map_or(0, programme);
    if pid == 0 || !chemin(pid).eq_ignore_ascii_case(&l.barre.to_string_lossy()) || !tenue_par(pid) {
        return 6;
    }
    let exe = l.depart.to_string_lossy();
    match depart::activer(r, &exe, &depart::ce_pc(&exe)) {
        Ok(()) => 0,
        Err(depart::Refus::Dossier) => 2,
        Err(depart::Refus::Autre) => 3,
        Err(depart::Refus::Regle) => 4,
        Err(depart::Refus::Ecriture | depart::Refus::Bloque) => 5,
        Err(depart::Refus::Veilleur) => 7,
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn un_travail_en_retard_ne_recommence_rien() {
        let f = depart::essais::Faux::nouveau("retard");
        let r = f.0;
        let prendre = |n| move || depart::prendre_le_travail(r, n);
        assert_eq!(a_qui_le_tour(false, true, prendre(7)), Tour::AMoi, "le premier fait le travail");
        assert_eq!(a_qui_le_tour(false, true, prendre(7)), Tour::AUnAutre, "fini par l'autre, et l'Explorateur s'ouvre encore");
        assert_eq!(a_qui_le_tour(true, true, prendre(7)), Tour::AUnAutre, "fini par l'autre, et la barre est là");
        assert_eq!(a_qui_le_tour(true, true, prendre(8)), Tour::DejaTenue, "un bureau est déjà là : la valeur reste à remettre");
        for tenue in [true, false] {
            assert_eq!(a_qui_le_tour(tenue, false, prendre(8)), Tour::AMoi, "l'interface a planté en pleine session : il faut bien la rouvrir");
        }
    }
}
