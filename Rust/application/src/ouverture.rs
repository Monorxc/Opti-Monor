//! « Ouvrir Windows sans l'Explorateur » (Rust/barre, `depart.rs`), vu d'ici. Ce réglage s'allume dans la barre, au clic de la personne, et jamais d'ici.
//! Opti Monor ne fait que trois choses : le rendre à Windows avant de partir, l'éteindre le temps d'une mise à jour, puis le remettre s'il était allumé,
//! et le rendre aussi quand `Depart.exe` n'a pas fait son travail à cette ouverture de Windows (voir `a_l_ouverture`).
//!
//! La valeur `Shell` de la personne (HKCU, jamais HKLM) n'est touchée que si elle contient `--ouvrir-la-session` : celle d'un autre programme reste.
//! Tout passe par `Monde` : les essais ont le leur, et ne touchent pas à Windows.
use crate::compagnons::Lequel;
use crate::donnees::{effet, Dossier};
use crate::langue::{t, tf};
use crate::pc::{self, Reg, Rendu};
use crate::remplacer;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const TEXTES: &[(&str, &str)] = &[
    ("Ouverture de Windows", "Opening Windows"),
    ("ouverture de Windows sans l'Explorateur", "opening Windows without Explorer"),
    ("Windows s'ouvre encore avec la barre d'Opti Monor, et ce réglage n'a pas pu être remis comme avant.", "Windows still opens with the Opti Monor taskbar, and this setting could not be put back as before."),
    ("Il faut d'abord que Windows s'ouvre de nouveau avec l'Explorateur : garde le dossier, et recommence.", "Windows must first open with Explorer again: keep the folder, and try again."),
    ("« Ouvrir Windows sans l'Explorateur » n'a pas pu être éteint. Éteins-le dans les réglages de la barre, « Écrans », puis recommence", "\"Open Windows without Explorer\" could not be turned off. Turn it off in the taskbar settings, \"Displays\", then try again"),
    ("« Ouvrir Windows sans l'Explorateur » est éteint depuis la mise à jour : %1. Il est dans les réglages de la barre, « Écrans », quand elle a la place de celle de Windows.", "\"Open Windows without Explorer\" has been off since the update: %1. It is in the taskbar settings, \"Displays\", when it has the place of the Windows one."),
    ("« Ouvrir Windows sans l'Explorateur » est encore éteint depuis la mise à jour : la barre n'a pas repris la place de l'Explorateur à temps. Opti Monor réessaiera à sa prochaine ouverture.", "\"Open Windows without Explorer\" is still off since the update: the taskbar did not take Explorer's place in time. Opti Monor will try again the next time it opens."),
    ("« Ouvrir Windows sans l'Explorateur » est encore éteint depuis la mise à jour : les tâches planifiées de Windows, dont il a besoin, ne répondent pas pour l'instant. Opti Monor réessaiera à sa prochaine ouverture.", "\"Open Windows without Explorer\" is still off since the update: Windows scheduled tasks, which it needs, are not responding for now. Opti Monor will try again the next time it opens."),
    ("la barre ne remplace plus l'Explorateur", "the taskbar no longer replaces Explorer"),
    ("« Ouvrir Windows sans l'Explorateur » n'a pas marché à cette ouverture, peut-être à cause d'un antivirus. Il est éteint : l'Explorateur ouvre de nouveau ta session.", "\"Open Windows without Explorer\" did not work this time, maybe because of an antivirus. It is off: Explorer opens your session again."),
    ("Opti Monor doit être dans un dossier de ce PC, sans signe spécial dans son nom", "Opti Monor must be in a folder on this PC, with no special character in its name"),
    ("un autre programme ouvre ta session", "another program opens your session"),
    ("ce PC est réglé par une entreprise, une école ou un autre outil", "this PC is managed by a company, a school or another tool"),
    ("Depart.exe n'est pas là ou ne s'ouvre pas, sans doute à cause d'un antivirus", "Depart.exe is missing or does not open, probably because of an antivirus"),
    ("Windows n'a pas voulu changer ce réglage", "Windows refused to change this setting"),
];

const WINLOGON: &str = "HKCU:\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon";
const SHELL: &str = "Shell";
/// Ses notes : ce que la personne a demandé, et la valeur d'avant.
const NOTES: &str = "HKCU:\\Software\\Opti Monor\\Depart";
/// Dans la ligne que Windows ouvre : elle est à nous, où que le dossier ait été.
const A_NOUS: &str = "--ouvrir-la-session";
/// Les notes d'une seule ouverture de Windows : la valeur posée pendant celle-ci, et `Depart.exe` qui l'a prise en main.
const SESSION: &str = "HKCU:\\Software\\Opti Monor\\Depart\\Session";
/// Pourquoi il s'est éteint, relu par la barre (`OUBLIEE` dans `Rust/barre/src/depart.rs`).
const OUBLIEE: &str = "Depart.exe n'a pas fait son travail";
/// La barre a mis jusqu'à 64 secondes à prendre la place sur les machines d'essai.
const PATIENCE: Duration = Duration::from_secs(240);
const PAUSE: Duration = Duration::from_secs(2);
/// Ce que `Monde::depart` rend quand `Depart.exe` s'est ouvert, mais n'a pas fini à temps : il a été arrêté.
const TROP_LONG: i32 = i32::MIN;
/// Le temps laissé à `Depart.exe`. Il pose et retire une tâche planifiée, et ce service de Windows répond parfois après de longues secondes.
fn patience(quoi: &str) -> Duration {
    Duration::from_secs(match quoi {
        "--activer" => 30,
        "--revenir" => 20,
        _ => 10,
    })
}

/// Un seul à la fois : rien ne se rallume pendant que les fichiers changent, ni pendant qu'Opti Monor se retire.
static SEUL: Mutex<()> = Mutex::new(());
pub fn seul() -> MutexGuard<'static, ()> {
    SEUL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tout ce qui est hors d'ici : `Depart.exe`, le registre, la barre, l'heure, et ce qu'une mise à jour a noté.
pub trait Monde {
    /// `Depart.exe` est-il là ?
    fn present(&self) -> bool;
    /// Sa réponse, ou `TROP_LONG`. Rien : absent, ou refusé par Windows.
    fn depart(&mut self, quoi: &str) -> Option<i32>;
    fn lire(&self, cle: &str, nom: &str) -> Option<Reg>;
    fn ecrire(&mut self, cle: &str, nom: &str, v: &Reg) -> Rendu<()>;
    fn enlever(&mut self, cle: &str, nom: &str) -> Rendu<()>;
    fn enlever_cle(&mut self, cle: &str) -> Rendu<()>;
    /// La barre tient la place de celle de Windows.
    fn barre_tient(&mut self) -> bool;
    fn heure(&self) -> Duration;
    fn attendre(&mut self, d: Duration);
    /// Quand ses notes ont changé pour la dernière fois : allumer ou éteindre les change toujours. Zéro : on ne sait pas.
    fn marque(&self) -> u64;
    /// Éteint par une mise à jour, et pas encore rallumé : la marque laissée en l'éteignant.
    fn a_rallumer(&self) -> Option<u64>;
    fn noter(&mut self, a_rallumer: Option<u64>) -> Rendu<()>;
    /// La tâche planifiée posée avec le réglage (`Rust/barre/src/veilleur.rs`) s'en va. Sans elle, rien à faire.
    fn enlever_le_veilleur(&mut self) -> Rendu<()>;
    /// Les numéros de cette ouverture de Windows. Aucun : on ne sait pas, ou c'est le mode sans échec.
    fn ouvertures(&self) -> Vec<u64>;
    /// Le `Depart.exe` de ce dossier-ci.
    fn ici(&self) -> String;
    /// La personne veut-elle encore que la barre remplace l'Explorateur ?
    fn veut_la_barre(&self) -> bool;
}

/// Windows ouvre la session avec nous.
pub fn tient_la_session(m: &dyn Monde) -> bool {
    m.lire(WINLOGON, SHELL).is_some_and(|v| v.texte().contains(A_NOUS))
}
fn voulu(m: &dyn Monde) -> bool {
    m.lire(NOTES, "Voulu").is_some_and(|v| v.nombre() == Some(1))
}
/// Ce qu'en dit `Depart.exe` ; sans lui, ce qui est écrit.
fn allume(m: &mut dyn Monde) -> bool {
    match m.depart("--etat") {
        Some(1 | 2) => true,
        Some(0) => false,
        _ => voulu(m) || tient_la_session(m),
    }
}
/// Pour « Retirer Opti Monor » : il reste quelque chose à rendre.
pub fn reste(m: &mut dyn Monde) -> bool {
    allume(m) || tient_la_session(m)
}
/// Windows s'ouvre de nouveau comme avant. `Depart.exe` d'abord ; sinon la même chose, faite d'ici.
pub fn rendre(m: &mut dyn Monde) -> Rendu<()> {
    let fait = m.depart("--revenir") == Some(0);
    if tient_la_session(m) {
        // La valeur d'avant, avec son genre exact. Ratée ou pas, c'est la relecture qui compte.
        let _ = match m.lire(NOTES, "Avant").filter(|v| !v.texte().contains(A_NOUS)) {
            Some(avant) => m.ecrire(WINLOGON, SHELL, &avant),
            None => m.enlever(WINLOGON, SHELL),
        };
    }
    if tient_la_session(m) {
        return Err(t("Windows s'ouvre encore avec la barre d'Opti Monor, et ce réglage n'a pas pu être remis comme avant."));
    }
    if !fait && voulu(m) {
        // Sinon la barre, encore ouverte, le remettrait. En premier ce qui dit que la personne le veut.
        for n in ["Voulu", "Ligne", "Avant", "Rates"] {
            m.enlever(NOTES, n)?;
        }
    }
    // Plus rien à veiller. Pas pu : la tâche s'en va d'elle-même à la prochaine ouverture, ou avec nos notes.
    if m.lire(NOTES, "Veilleur").is_some() && m.enlever_le_veilleur().is_ok() {
        let _ = m.enlever(NOTES, "Veilleur");
    }
    Ok(())
}
/// Nos notes et la tâche planifiée, une fois la barre fermée. Jamais tant que Windows s'ouvre encore avec nous : la valeur d'avant y est.
pub fn oublier(m: &mut dyn Monde) -> Rendu<()> {
    if tient_la_session(m) {
        return Ok(());
    }
    m.enlever_le_veilleur().and(m.enlever_cle(NOTES))
}

// --------------------------------------------- À chaque ouverture d'Opti Monor ------

/// La valeur était là à l'ouverture de cette session, et `Depart.exe` n'a rien fait : planté, arrêté ou figé d'entrée. L'écran serait noir à chaque
/// allumage. Ce n'est vrai que du dossier d'ici : déplacé, l'ancien chemin ne s'ouvre pas, et la barre suit d'elle-même.
fn oubliee(m: &dyn Monde) -> bool {
    let ici = m.ouvertures();
    let marquee = |n: &str| matches!(m.lire(SESSION, n), Some(Reg::Grand(x)) if ici.contains(&x));
    !ici.is_empty() && m.lire(WINLOGON, SHELL).is_some_and(|v| v.texte().contains(A_NOUS) && v.texte().to_lowercase().contains(&m.ici().to_lowercase())) && !marquee("Armee") && !marquee("Ouverte")
}
/// Rend l'ouverture à Windows si elle n'a pas marché ; sinon, rallume ce qu'une mise à jour a éteint. Rend ce qu'il faut dire à la personne.
pub fn a_l_ouverture(m: &mut dyn Monde) -> Option<String> {
    let rendue = {
        let _seul = seul();
        oubliee(m).then(|| {
            rendre(m).map(|_| {
                let _ = m.ecrire(NOTES, "Raison", &Reg::Texte(OUBLIEE.into()));
                t("« Ouvrir Windows sans l'Explorateur » n'a pas marché à cette ouverture, peut-être à cause d'un antivirus. Il est éteint : l'Explorateur ouvre de nouveau ta session.")
            })
        })
    };
    rendue.map(|r| r.unwrap_or_else(|e| e)).or_else(|| rallumer(m))
}

// --------------------------------------------------- Autour d'une mise à jour ------

/// Éteint avant d'échanger les fichiers. C'est noté d'abord : Opti Monor ou le PC peut s'arrêter à tout moment. `Err` : la mise à jour ne doit pas commencer.
pub fn avant_la_mise_a_jour(m: &mut dyn Monde) -> Rendu<()> {
    if !reste(m) {
        return Ok(()); // celui d'une mise à jour d'avant, encore à rallumer, reste noté
    }
    m.noter(Some(0))?;
    // Là, lui seul décide. Absent, la mise à jour va justement le ramener.
    let fait = if m.present() { m.depart("--revenir") == Some(0) && !tient_la_session(m) } else { rendre(m).is_ok() };
    // Arrêté trop tard, il l'a peut-être éteint quand même : la note reste alors, pour le rallumer.
    if !fait && reste(m) {
        m.noter(None)?;
    } else {
        // Si la personne s'en sert ensuite elle-même, la marque ne sera plus la même. Pas écrite : la note d'avant suffit.
        let _ = m.noter(Some(m.marque()));
    }
    if fait {
        return Ok(());
    }
    Err(t("« Ouvrir Windows sans l'Explorateur » n'a pas pu être éteint. Éteins-le dans les réglages de la barre, « Écrans », puis recommence"))
}
/// Après une mise à jour, réussie ou non. Rien s'il n'était pas allumé avant. Rend ce qu'il faut dire à la personne quand il reste éteint. La barre
/// tarde trop : la note reste, et ce sera refait à la prochaine ouverture d'Opti Monor.
pub fn rallumer(m: &mut dyn Monde) -> Option<String> {
    let mut debut = m.heure();
    let mut muets = 0;
    loop {
        m.a_rallumer()?;
        let tient = m.barre_tient();
        {
            let avant = m.heure();
            let _seul = seul();
            // Une autre mise à jour a pu passer : ce temps-là ne compte pas.
            debut += m.heure().saturating_sub(avant);
            // Relu ici : la personne a pu retirer Opti Monor, ou le rallumer elle-même, pendant que la barre répondait.
            let marque = m.a_rallumer()?;
            // Elle s'en est servie depuis, puis l'a éteint : c'est son choix, il reste éteint.
            let pourquoi = if allume(m) || (marque != 0 && m.marque() != marque) {
                let _ = m.noter(None);
                return None;
            } else if tient {
                match m.depart("--activer") {
                    Some(0) => {
                        let _ = m.noter(None);
                        return None;
                    }
                    Some(6) => None, // pas encore
                    // Le planificateur de tâches de Windows. Arrêté au milieu, `Depart.exe` en a peut-être laissé une moitié : elle s'en va, et la note
                    // suit, sinon ce serait pris pour un choix de la personne.
                    Some(7 | TROP_LONG) => {
                        muets += 1;
                        let _ = rendre(m);
                        let _ = m.noter(Some(m.marque()));
                        None
                    }
                    Some(2) => Some("Opti Monor doit être dans un dossier de ce PC, sans signe spécial dans son nom"),
                    Some(3) => Some("un autre programme ouvre ta session"),
                    Some(4) => Some("ce PC est réglé par une entreprise, une école ou un autre outil"),
                    None => Some("Depart.exe n'est pas là ou ne s'ouvre pas, sans doute à cause d'un antivirus"),
                    Some(_) => Some("Windows n'a pas voulu changer ce réglage"),
                }
            } else {
                None
            };
            let fini = m.heure().saturating_sub(debut) >= PATIENCE;
            // Trois refus de suite du planificateur : inutile d'insister jusqu'au bout.
            if (fini || muets >= 3) && pourquoi.is_none() && m.veut_la_barre() {
                if muets > 0 {
                    return Some(t("« Ouvrir Windows sans l'Explorateur » est encore éteint depuis la mise à jour : les tâches planifiées de Windows, dont il a besoin, ne répondent pas pour l'instant. Opti Monor réessaiera à sa prochaine ouverture."));
                }
                return Some(t("« Ouvrir Windows sans l'Explorateur » est encore éteint depuis la mise à jour : la barre n'a pas repris la place de l'Explorateur à temps. Opti Monor réessaiera à sa prochaine ouverture."));
            }
            if let Some(p) = pourquoi.or(fini.then_some("la barre ne remplace plus l'Explorateur")) {
                // Éteint pour de bon : arrêté au milieu, il a pu en laisser une moitié.
                let _ = rendre(m);
                let _ = m.noter(None);
                return Some(tf("« Ouvrir Windows sans l'Explorateur » est éteint depuis la mise à jour : %1. Il est dans les réglages de la barre, « Écrans », quand elle a la place de celle de Windows.", &[&t(p)]));
            }
        }
        m.attendre(PAUSE);
    }
}

// ------------------------------------------------------------------ Le vrai ------

pub struct Vrai<'a> {
    d: &'a Dossier,
    debut: Instant,
}
impl Vrai<'_> {
    pub fn nouveau(d: &Dossier) -> Vrai<'_> {
        Vrai { d, debut: Instant::now() }
    }
    fn exe(&self) -> PathBuf {
        Lequel::Barre.exe(self.d).with_file_name("Depart.exe")
    }
}
impl Monde for Vrai<'_> {
    fn present(&self) -> bool {
        self.exe().is_file()
    }
    fn depart(&mut self, quoi: &str) -> Option<i32> {
        let exe = self.exe();
        if !exe.is_file() {
            return None;
        }
        // À blanc, il n'a pas répondu : la suite se joue dans le registre retenu par `pc`.
        effet(&format!("Depart {quoi}"), || demander(&exe, quoi)).ok().flatten()
    }
    fn lire(&self, cle: &str, nom: &str) -> Option<Reg> {
        pc::lire(cle, nom)
    }
    fn ecrire(&mut self, cle: &str, nom: &str, v: &Reg) -> Rendu<()> {
        pc::ecrire(cle, nom, v)
    }
    fn enlever(&mut self, cle: &str, nom: &str) -> Rendu<()> {
        pc::enlever(cle, nom)
    }
    fn enlever_cle(&mut self, cle: &str) -> Rendu<()> {
        if pc::existe(cle) { pc::enlever_cle(cle) } else { Ok(()) }
    }
    fn barre_tient(&mut self) -> bool {
        crate::compagnons::barre_tient(self.d)
    }
    fn heure(&self) -> Duration {
        self.debut.elapsed()
    }
    fn attendre(&mut self, d: Duration) {
        std::thread::sleep(d);
    }
    fn marque(&self) -> u64 {
        pc::cle_changee(NOTES)
    }
    fn a_rallumer(&self) -> Option<u64> {
        remplacer::depart_note(self.d)
    }
    fn noter(&mut self, a_rallumer: Option<u64>) -> Rendu<()> {
        remplacer::noter_depart(self.d, a_rallumer)
    }
    fn enlever_le_veilleur(&mut self) -> Rendu<()> {
        pc::tache_enlever(&format!("\\Opti Monor - Ouverture de Windows {}", pc::sid()))
    }
    fn ouvertures(&self) -> Vec<u64> {
        ouvertures()
    }
    fn ici(&self) -> String {
        self.exe().display().to_string()
    }
    fn veut_la_barre(&self) -> bool {
        // Illisible à cet instant : on ne conclut rien.
        std::fs::read_to_string(self.d.donnee("barre").join("barre.ini")).map_or(true, |t| veut_la_barre(&t))
    }
}
fn veut_la_barre(ini: &str) -> bool {
    let oui = |c: &str| ini.lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim().eq_ignore_ascii_case(c) && v.trim() == "1"));
    oui("Remplacer") && !oui("Explorateur")
}
/// Un programme administrateur n'a pas le même numéro que les autres : les deux comptent.
fn ouvertures() -> Vec<u64> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CLEANBOOT};
    let mut v = vec![];
    unsafe {
        let mut j = HANDLE::default();
        if GetSystemMetrics(SM_CLEANBOOT) != 0 || OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j).is_err() {
            return v;
        }
        let (mut double, mut n) = (TOKEN_LINKED_TOKEN::default(), 0);
        let la = GetTokenInformation(j, TokenLinkedToken, Some(&mut double as *mut _ as _), size_of::<TOKEN_LINKED_TOKEN>() as u32, &mut n).is_ok();
        for h in [Some(j), la.then_some(double.LinkedToken)].into_iter().flatten() {
            let mut s = TOKEN_STATISTICS::default();
            if GetTokenInformation(h, TokenStatistics, Some(&mut s as *mut _ as _), size_of::<TOKEN_STATISTICS>() as u32, &mut n).is_ok() {
                v.push((s.AuthenticationId.HighPart as u32 as u64) << 32 | s.AuthenticationId.LowPart as u64);
            }
            let _ = CloseHandle(h);
        }
    }
    v
}
/// Sans fenêtre, et pas sans fin. Trop long : arrêté, pour qu'il ne change rien après coup.
fn demander(exe: &std::path::Path, quoi: &str) -> std::io::Result<Option<i32>> {
    demander_avant(exe, quoi, patience(quoi))
}
fn demander_avant(exe: &std::path::Path, quoi: &str, au_plus: Duration) -> std::io::Result<Option<i32>> {
    let mut p = std::process::Command::new(exe).arg(quoi).current_dir(exe.parent().unwrap_or(exe)).creation_flags(0x0800_0000).spawn()?;
    let fin = Instant::now() + au_plus;
    loop {
        if let Some(s) = p.try_wait()? {
            return Ok(s.code());
        }
        if Instant::now() > fin {
            let _ = p.kill();
            let _ = p.wait();
            return Ok(Some(TROP_LONG));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::collections::BTreeMap;
    const LIGNE: &str = "\"D:\\Opti\\Application\\Lanceur\\Depart.exe\" --ouvrir-la-session";
    const DEPART: &str = "D:\\Opti\\Application\\Lanceur\\Depart.exe";
    /// Cette ouverture de Windows, vue sans et avec les droits d'administrateur.
    const ICI: [u64; 2] = [7, 9];
    /// Ni vrai registre, ni vrai programme.
    #[derive(Default)]
    struct Faux {
        registre: BTreeMap<(String, String), Reg>,
        /// Absent ; sinon il fait le vrai travail, sauf pour les réponses forcées ici.
        depart: bool,
        forces: BTreeMap<&'static str, Option<i32>>,
        /// Windows refuse d'écrire.
        bloque: bool,
        /// La barre tient la place à partir de cette heure-là.
        tient_a: Option<Duration>,
        /// Les fois où `--activer` répond encore 6.
        pas_encore: u32,
        heure: Duration,
        note: Option<u64>,
        /// Change à chaque écriture dans les notes.
        marque: u64,
        demandes: Vec<String>,
        /// La tâche planifiée est là ; Windows refuse de la retirer ; la barre ne doit plus remplacer l'Explorateur.
        tache: bool,
        tache_tenue: bool,
        plus_de_barre: bool,
        /// Pendant la première attente.
        entre_temps: Option<fn(&mut Faux)>,
    }
    impl Faux {
        fn avec(depart: bool) -> Faux {
            Faux { depart, tient_a: Some(Duration::from_secs(40)), ..Default::default() }
        }
        fn allume(depart: bool) -> Faux {
            let mut f = Faux::avec(depart);
            f.allumer();
            f
        }
        fn mettre(&mut self, cle: &str, nom: &str, v: Option<Reg>) {
            self.marque += u64::from(cle == NOTES);
            let k = (cle.to_string(), nom.to_string());
            match v {
                Some(v) => drop(self.registre.insert(k, v)),
                None => drop(self.registre.remove(&k)),
            }
        }
        fn allumer(&mut self) {
            self.mettre(NOTES, "Voulu", Some(Reg::Mot(1)));
            self.mettre(NOTES, "Ligne", Some(Reg::Texte(LIGNE.into())));
            self.mettre(NOTES, "Veilleur", Some(Reg::Mot(1)));
            self.tache = true;
            self.mettre(SESSION, "Armee", Some(Reg::Grand(ICI[0])));
            self.mettre(WINLOGON, SHELL, Some(Reg::Texte(LIGNE.into())));
        }
        /// Windows efface ces notes-là en fermant la session.
        fn session_suivante(&mut self) {
            self.registre.retain(|k, _| k.0 != SESSION);
        }
        fn eteindre(&mut self) {
            if tient_la_session(self) {
                let avant = self.lire(NOTES, "Avant");
                self.mettre(WINLOGON, SHELL, avant);
            }
            self.registre.retain(|k, _| k.0 != NOTES);
            self.tache = false;
            self.marque += 1;
        }
        fn shell(&self) -> Option<Reg> {
            self.lire(WINLOGON, SHELL)
        }
        fn fois(&self, quoi: &str) -> usize {
            self.demandes.iter().filter(|d| *d == quoi).count()
        }
    }
    impl Monde for Faux {
        fn present(&self) -> bool {
            self.depart
        }
        fn depart(&mut self, quoi: &str) -> Option<i32> {
            if !self.depart {
                return None;
            }
            self.demandes.push(quoi.into());
            if let Some(c) = self.forces.get(quoi).copied() {
                // Arrêté au milieu, il avait déjà écrit ce que la personne veut, sans la valeur : ce n'est pas « allumé ».
                if (quoi, c) == ("--activer", Some(TROP_LONG)) {
                    self.mettre(NOTES, "Voulu", Some(Reg::Mot(1)));
                }
                return c;
            }
            Some(match quoi {
                "--etat" => if !voulu(self) { 0 } else if tient_la_session(self) { 1 } else { 2 },
                "--revenir" => {
                    self.eteindre();
                    0
                }
                "--activer" if self.pas_encore > 0 => {
                    self.pas_encore -= 1;
                    6
                }
                "--activer" => {
                    self.allumer();
                    0
                }
                _ => panic!("{quoi}"),
            })
        }
        fn lire(&self, cle: &str, nom: &str) -> Option<Reg> {
            self.registre.get(&(cle.to_string(), nom.to_string())).cloned()
        }
        fn ecrire(&mut self, cle: &str, nom: &str, v: &Reg) -> Rendu<()> {
            assert!(cle.starts_with("HKCU:\\"));
            if self.bloque {
                return Err("refusé".into());
            }
            self.mettre(cle, nom, Some(v.clone()));
            Ok(())
        }
        fn enlever(&mut self, cle: &str, nom: &str) -> Rendu<()> {
            assert!(cle.starts_with("HKCU:\\"));
            if self.bloque {
                return Err("refusé".into());
            }
            self.mettre(cle, nom, None);
            Ok(())
        }
        fn enlever_cle(&mut self, cle: &str) -> Rendu<()> {
            assert_eq!(cle, NOTES, "aucune autre clé ne s'enlève");
            self.registre.retain(|k, _| k.0 != cle && k.0 != SESSION);
            Ok(())
        }
        fn barre_tient(&mut self) -> bool {
            self.tient_a.is_some_and(|h| self.heure >= h)
        }
        fn heure(&self) -> Duration {
            self.heure
        }
        fn attendre(&mut self, d: Duration) {
            self.heure += d;
            if let Some(f) = self.entre_temps.take() {
                f(self);
            }
        }
        fn marque(&self) -> u64 {
            self.marque
        }
        fn a_rallumer(&self) -> Option<u64> {
            self.note
        }
        fn noter(&mut self, a_rallumer: Option<u64>) -> Rendu<()> {
            self.note = a_rallumer;
            Ok(())
        }
        fn enlever_le_veilleur(&mut self) -> Rendu<()> {
            if self.tache_tenue {
                return Err("refusé".into());
            }
            self.tache = false;
            Ok(())
        }
        fn ouvertures(&self) -> Vec<u64> {
            ICI.into()
        }
        fn ici(&self) -> String {
            DEPART.into()
        }
        fn veut_la_barre(&self) -> bool {
            !self.plus_de_barre
        }
    }
    fn autre() -> Reg {
        Reg::Texte("C:\\Autre\\coquille.exe".into())
    }

    #[test]
    fn rendu_par_lui_ou_d_ici() {
        crate::langue::forcer(None);
        for avant in [None, Some(Reg::Etendu("%SystemRoot%\\explorer.exe".into())), Some(Reg::Texte("explorer.exe".into()))] {
            // Il répond ; absent ; il dit non ; il ne répond pas ; il dit oui sans l'avoir fait.
            for (present, force) in [(true, None), (false, None), (true, Some(Some(1))), (true, Some(None)), (true, Some(Some(0)))] {
                let mut f = Faux::allume(present);
                f.mettre(NOTES, "Avant", avant.clone());
                force.into_iter().for_each(|c| _ = f.forces.insert("--revenir", c));
                assert!(reste(&mut f));
                assert_eq!(rendre(&mut f), Ok(()));
                assert_eq!(f.shell(), avant, "le genre aussi ({present}, {force:?})");
                assert!(!tient_la_session(&f));
                oublier(&mut f).unwrap();
                assert!(!f.tache, "la tâche planifiée aussi ({present}, {force:?})");
                assert!(f.registre.keys().all(|k| k.0 != NOTES) && !reste(&mut f));
            }
        }
        // Notre propre ligne n'est jamais « celle d'avant ».
        let mut f = Faux::allume(false);
        f.mettre(NOTES, "Avant", Some(Reg::Texte(LIGNE.into())));
        assert_eq!((rendre(&mut f), f.shell()), (Ok(()), None));
    }
    #[test]
    fn la_valeur_d_un_autre_reste() {
        for present in [true, false] {
            let mut f = Faux::allume(present);
            f.mettre(WINLOGON, SHELL, Some(autre()));
            f.forces.insert("--revenir", Some(1));
            assert_eq!(rendre(&mut f), Ok(()));
            assert_eq!(f.shell(), Some(autre()));
            assert!(!voulu(&f), "la barre ne le remettra pas");
        }
        // Jamais allumé : rien n'est écrit, même si Windows refuserait.
        let mut f = Faux { bloque: true, ..Faux::avec(false) };
        f.mettre(WINLOGON, SHELL, Some(autre()));
        assert!(!reste(&mut f));
        assert_eq!((rendre(&mut f), f.registre.len()), (Ok(()), 1));
    }
    #[test]
    fn windows_refuse() {
        crate::langue::forcer(None);
        let mut f = Faux { bloque: true, ..Faux::allume(false) };
        assert!(rendre(&mut f).is_err() && reste(&mut f));
        let avant = f.registre.clone();
        oublier(&mut f).unwrap();
        assert_eq!(f.registre, avant, "les notes restent tant que Windows s'ouvre avec nous");
    }
    #[test]
    fn mise_a_jour_normale() {
        let mut f = Faux { pas_encore: 3, ..Faux::allume(true) };
        avant_la_mise_a_jour(&mut f).unwrap();
        assert!(f.note.is_some() && f.shell().is_none() && !voulu(&f));
        assert_eq!(rallumer(&mut f), None);
        assert!(tient_la_session(&f) && f.note.is_none());
        assert_eq!((f.fois("--activer"), f.heure), (4, Duration::from_secs(46)), "pas avant que la barre tienne la place, puis toutes les deux secondes");
        // Éteint ensuite par la personne : plus jamais rallumé.
        f.eteindre();
        assert_eq!((rallumer(&mut f), f.shell()), (None, None));
    }
    #[test]
    fn eteint_avant_jamais_allume_apres() {
        for present in [true, false] {
            let mut f = Faux { tient_a: Some(Duration::ZERO), ..Faux::avec(present) };
            f.mettre(WINLOGON, SHELL, Some(autre()));
            avant_la_mise_a_jour(&mut f).unwrap();
            assert_eq!(rallumer(&mut f), None);
            assert_eq!((f.note, f.shell(), f.fois("--revenir"), f.fois("--activer")), (None, Some(autre()), 0, 0));
        }
    }
    #[test]
    fn mise_a_jour_interrompue() {
        // Arrêtée juste après la note, avant d'éteindre : toujours allumé, il n'y a rien à refaire.
        let mut f = Faux { note: Some(0), ..Faux::allume(true) };
        assert_eq!((rallumer(&mut f), f.note, f.fois("--activer")), (None, None, 0));
        // Arrêtée après l'avoir éteint : refait à l'ouverture d'après.
        let mut f = Faux::allume(true);
        avant_la_mise_a_jour(&mut f).unwrap();
        // Une seconde mise à jour commence avant que ce soit refait : le choix n'est pas perdu.
        avant_la_mise_a_jour(&mut f).unwrap();
        assert!(f.note.is_some());
        assert_eq!(rallumer(&mut f), None);
        assert!(tient_la_session(&f) && f.note.is_none());
    }
    /// Opti Monor fermé avant d'avoir pu le refaire ; la personne l'allume puis l'éteint dans la barre. Des semaines après, son choix tient.
    #[test]
    fn eteint_par_la_personne_depuis() {
        let mut f = Faux { tient_a: Some(Duration::ZERO), ..Faux::allume(true) };
        avant_la_mise_a_jour(&mut f).unwrap();
        f.allumer();
        f.eteindre();
        assert_eq!((rallumer(&mut f), f.note, f.shell(), f.fois("--activer")), (None, None, None, 0));
    }
    #[test]
    fn mise_a_jour_refusee() {
        crate::langue::forcer(None);
        for force in [Some(1), None] {
            let mut f = Faux::allume(true);
            f.forces.insert("--revenir", force);
            assert!(avant_la_mise_a_jour(&mut f).is_err());
            assert!(tient_la_session(&f) && voulu(&f) && f.note.is_none(), "comme avant");
        }
        // Absent : éteint d'ici, la mise à jour le ramène, et il se rallume.
        let mut f = Faux::allume(false);
        avant_la_mise_a_jour(&mut f).unwrap();
        assert!(f.note.is_some() && f.shell().is_none() && !voulu(&f));
        f.depart = true;
        assert_eq!(rallumer(&mut f), None);
        assert!(tient_la_session(&f));
        // Absent, et Windows refuse : pas commencée.
        let mut f = Faux { bloque: true, ..Faux::allume(false) };
        assert!(avant_la_mise_a_jour(&mut f).is_err() && f.note.is_none());
    }
    #[test]
    fn pas_rallume() {
        crate::langue::forcer(None);
        let dit = |f: &mut Faux| {
            avant_la_mise_a_jour(f).unwrap();
            let s = rallumer(f).unwrap();
            assert!(f.note.is_none() && f.shell().is_none() && !voulu(f));
            s
        };
        // La barre ne revient pas, et la personne n'en veut plus.
        let mut f = Faux { tient_a: None, plus_de_barre: true, ..Faux::allume(true) };
        assert!(dit(&mut f).contains("ne remplace plus") && f.heure == PATIENCE);
        for (code, mot) in [(Some(2), "dossier"), (Some(3), "autre programme"), (Some(4), "entreprise"), (Some(5), "pas voulu"), (None, "antivirus")] {
            let mut f = Faux::allume(true);
            f.forces.insert("--activer", code);
            assert!(dit(&mut f).contains(mot));
            assert_eq!(f.fois("--activer"), 1, "pas réessayé");
        }
        // Retiré par un antivirus pendant la mise à jour.
        let mut f = Faux::allume(true);
        avant_la_mise_a_jour(&mut f).unwrap();
        f.depart = false;
        assert!(rallumer(&mut f).unwrap().contains("antivirus") && f.shell().is_none());
    }
    /// La barre ne revient pas à temps ; ou elle tient, mais `Depart.exe` ne le voit jamais. Le choix de la personne n'est pas perdu pour autant.
    #[test]
    fn trop_lente_ce_sera_la_prochaine_fois() {
        crate::langue::forcer(None);
        for mut f in [Faux { tient_a: None, ..Faux::allume(true) }, Faux { pas_encore: 999, ..Faux::allume(true) }] {
            avant_la_mise_a_jour(&mut f).unwrap();
            let s = a_l_ouverture(&mut f).unwrap();
            assert!(s.contains("à temps") && s.contains("réessaiera") && f.heure == PATIENCE);
            assert!(f.note.is_some() && f.shell().is_none() && !voulu(&f));
            // Opti Monor se rouvre, et la barre est là.
            (f.tient_a, f.pas_encore) = (Some(Duration::ZERO), 0);
            assert_eq!(a_l_ouverture(&mut f), None);
            assert!(tient_la_session(&f) && f.note.is_none());
        }
        // Entre les deux, la personne s'en est servie elle-même, puis l'a éteint : son choix tient.
        let mut f = Faux { tient_a: None, ..Faux::allume(true) };
        avant_la_mise_a_jour(&mut f).unwrap();
        a_l_ouverture(&mut f).unwrap();
        f.allumer();
        f.eteindre();
        f.tient_a = Some(Duration::ZERO);
        assert_eq!((a_l_ouverture(&mut f), f.note, f.shell()), (None, None, None));
    }
    /// Le planificateur de tâches de Windows refuse, ou ne répond pas : ni l'antivirus ni la personne n'y sont pour rien, et ce sera réessayé.
    #[test]
    fn planificateur_muet_rien_n_est_perdu() {
        crate::langue::forcer(None);
        for reponse in [7, TROP_LONG] {
            let mut f = Faux::allume(true);
            avant_la_mise_a_jour(&mut f).unwrap();
            f.forces.insert("--activer", Some(reponse));
            let s = a_l_ouverture(&mut f).unwrap();
            assert!(s.contains("tâches planifiées") && s.contains("réessaiera") && !s.contains("antivirus"), "{s}");
            assert!(f.note.is_some() && f.shell().is_none() && !voulu(&f));
            // Il répond de nouveau : rallumé.
            f.forces.clear();
            assert_eq!(a_l_ouverture(&mut f), None);
            assert!(tient_la_session(&f) && f.note.is_none());
        }
    }
    #[test]
    fn planificateur_muet_trois_fois_puis_la_prochaine_ouverture() {
        crate::langue::forcer(None);
        let mut f = Faux::allume(true);
        avant_la_mise_a_jour(&mut f).unwrap();
        f.forces.insert("--activer", Some(7));
        assert!(a_l_ouverture(&mut f).unwrap().contains("réessaiera"));
        assert_eq!((f.fois("--activer"), f.note.is_some()), (3, true));
    }
    /// Lent n'est pas absent : il est arrêté, et c'est dit autrement. Un programme de Windows joue son rôle.
    #[test]
    fn lent_n_est_pas_absent() {
        assert!(patience("--activer") == Duration::from_secs(30) && patience("--revenir") > Duration::from_secs(16) && patience("--etat") == Duration::from_secs(10));
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        // Trois secondes à lui seul.
        assert_eq!(demander_avant(&windows.join("PING.EXE"), "127.0.0.1", Duration::from_millis(400)).unwrap(), Some(TROP_LONG));
        assert!(demander_avant(&windows.join("pas-la.exe"), "x", Duration::from_millis(400)).is_err());
    }
    /// `Depart.exe` s'ouvre, puis plante avant d'avoir rien fait : la personne ouvre Opti Monor comme elle peut, et c'est réparé.
    #[test]
    fn depart_n_a_pas_fait_son_travail() {
        crate::langue::forcer(None);
        for (present, avant) in [(true, None), (false, None), (false, Some(Reg::Etendu("%SystemRoot%\\explorer.exe".into())))] {
            let mut f = Faux::allume(present);
            f.mettre(NOTES, "Avant", avant.clone());
            assert_eq!(a_l_ouverture(&mut f), None, "allumé à l'instant : il servira la prochaine fois");
            f.session_suivante();
            assert!(a_l_ouverture(&mut f).unwrap().contains("éteint"));
            assert_eq!((f.shell(), f.tache, voulu(&f)), (avant, false, false));
            assert_eq!(f.lire(NOTES, "Raison").unwrap().texte(), OUBLIEE, "la barre le dira aussi");
            assert_eq!(a_l_ouverture(&mut f), None, "dit une fois");
        }
        // Une ouverture ordinaire, vue avec ou sans les droits d'administrateur ; puis remis par lui.
        for n in ICI {
            for marque in ["Ouverte", "Armee"] {
                let mut f = Faux::allume(true);
                f.session_suivante();
                f.mettre(SESSION, marque, Some(Reg::Grand(n)));
                assert_eq!((a_l_ouverture(&mut f), tient_la_session(&f)), (None, true));
                f.mettre(SESSION, marque, Some(Reg::Grand(n + 100)));
                assert!(a_l_ouverture(&mut f).is_some(), "une marque d'une autre ouverture ne compte pas");
            }
        }
        // Le dossier a changé de place : la barre s'en occupe. Un autre programme ouvre la session : rien à voir avec nous.
        for valeur in [Reg::Texte(LIGNE.replace("D:", "E:")), autre()] {
            let mut f = Faux::allume(true);
            f.session_suivante();
            f.mettre(WINLOGON, SHELL, Some(valeur.clone()));
            assert_eq!((a_l_ouverture(&mut f), f.shell()), (None, Some(valeur)));
        }
        // Windows refuse : c'est dit, et rien n'est oublié.
        let mut f = Faux { bloque: true, ..Faux::allume(false) };
        f.session_suivante();
        assert!(a_l_ouverture(&mut f).unwrap().contains("n'a pas pu être remis") && f.tache);
    }
    #[test]
    fn le_veilleur_s_en_va() {
        // `Depart.exe` répond, mais Windows a refusé de retirer la tâche : réessayé d'ici, puis en retirant Opti Monor.
        let mut f = Faux { tache_tenue: true, ..Faux::allume(false) };
        assert_eq!(rendre(&mut f), Ok(()));
        assert!(f.tache && f.lire(NOTES, "Veilleur").is_some(), "la note reste tant que la tâche est là");
        assert!(oublier(&mut f).is_err());
        f.tache_tenue = false;
        oublier(&mut f).unwrap();
        assert!(!f.tache);
    }
    #[test]
    fn ce_que_la_barre_doit_faire() {
        assert!(veut_la_barre("Version=8\r\nRemplacer=1\r\nExplorateur=0"));
        assert!(!veut_la_barre("Remplacer=0") && !veut_la_barre("Remplacer=1\nExplorateur=1") && !veut_la_barre(""));
    }
    /// Lecture seule : cette ouverture de Windows a bien un numéro, et la tâche n'est cherchée que par son nom exact.
    #[test]
    fn cette_ouverture_a_un_numero() {
        let v = ouvertures();
        assert!((1..=2).contains(&v.len()) && v.iter().all(|n| *n > 0), "{v:?}");
    }
    #[test]
    fn pendant_l_attente() {
        // Opti Monor se retire : la note part, rien ne se rallume.
        let mut f = Faux { note: Some(0), entre_temps: Some(|f| f.note = None), ..Faux::avec(true) };
        assert_eq!((rallumer(&mut f), f.shell(), f.fois("--activer")), (None, None, 0));
        // La personne l'a rallumé elle-même.
        let mut f = Faux { note: Some(0), entre_temps: Some(Faux::allumer), ..Faux::avec(true) };
        assert_eq!((rallumer(&mut f), f.note, f.fois("--activer")), (None, None, 0));
    }
    #[test]
    fn traduits() {
        assert!(TEXTES.iter().all(|(fr, en)| !en.is_empty() && fr != en && fr.matches('%').count() == en.matches('%').count()));
    }
    #[test]
    fn un_programme_absent_ne_repond_pas() {
        assert!(demander(std::path::Path::new("C:\\rien\\Depart.exe"), "--etat").is_err());
        let d = Dossier(std::env::temp_dir().join("OptiMonorEssai-ouverture-absent"));
        // Lecture seule : l'heure d'une clé qui existe toujours, et d'une qui n'existe pas.
        assert!(pc::cle_changee("HKCU:\\Software") > 0 && pc::cle_changee("HKCU:\\Software\\Opti rien de tel") == 0);
        assert!(!Vrai::nouveau(&d).present() && Vrai::nouveau(&d).depart("--etat").is_none());
    }
}
