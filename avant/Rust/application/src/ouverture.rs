//! « Ouvrir Windows sans l'Explorateur » (Rust/barre, `depart.rs`), vu d'ici. Ce réglage s'allume dans la barre, au clic de la personne, et jamais d'ici.
//! Opti Monor ne fait que deux choses : le rendre à Windows avant de partir, et l'éteindre le temps d'une mise à jour, puis le remettre s'il était allumé.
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
    ("la barre n'a pas repris la place de l'Explorateur à temps", "the taskbar did not take Explorer's place in time"),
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
/// La barre a mis jusqu'à 64 secondes à prendre la place sur les machines d'essai.
const PATIENCE: Duration = Duration::from_secs(240);
const PAUSE: Duration = Duration::from_secs(2);

/// Un seul à la fois : rien ne se rallume pendant que les fichiers changent, ni pendant qu'Opti Monor se retire.
static SEUL: Mutex<()> = Mutex::new(());
pub fn seul() -> MutexGuard<'static, ()> {
    SEUL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tout ce qui est hors d'ici : `Depart.exe`, le registre, la barre, l'heure, et ce qu'une mise à jour a noté.
pub trait Monde {
    /// `Depart.exe` est-il là ?
    fn present(&self) -> bool;
    /// Sa réponse. Rien : absent, refusé par Windows, ou arrêté parce qu'il ne répondait pas.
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
    Ok(())
}
/// Nos notes, une fois la barre fermée. Jamais tant que Windows s'ouvre encore avec nous : la valeur d'avant y est.
pub fn oublier(m: &mut dyn Monde) -> Rendu<()> {
    if tient_la_session(m) { Ok(()) } else { m.enlever_cle(NOTES) }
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
/// Après une mise à jour, réussie ou non. Rien s'il n'était pas allumé avant. Rend ce qu'il faut dire à la personne quand il reste éteint.
pub fn rallumer(m: &mut dyn Monde) -> Option<String> {
    let mut debut = m.heure();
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
            if let Some(p) = pourquoi.or(fini.then_some("la barre n'a pas repris la place de l'Explorateur à temps")) {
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
}
/// Sans fenêtre, dix secondes au plus. Trop long : arrêté, pour qu'il ne change rien après coup.
fn demander(exe: &std::path::Path, quoi: &str) -> std::io::Result<Option<i32>> {
    let mut p = std::process::Command::new(exe).arg(quoi).current_dir(exe.parent().unwrap_or(exe)).creation_flags(0x0800_0000).spawn()?;
    let fin = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(s) = p.try_wait()? {
            return Ok(s.code());
        }
        if Instant::now() > fin {
            let _ = p.kill();
            let _ = p.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::collections::BTreeMap;
    const LIGNE: &str = "\"D:\\Opti\\Application\\Lanceur\\Depart.exe\" --ouvrir-la-session";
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
            self.mettre(WINLOGON, SHELL, Some(Reg::Texte(LIGNE.into())));
        }
        fn eteindre(&mut self) {
            if tient_la_session(self) {
                let avant = self.lire(NOTES, "Avant");
                self.mettre(WINLOGON, SHELL, avant);
            }
            self.registre.retain(|k, _| k.0 != NOTES);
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
            if let Some(c) = self.forces.get(quoi) {
                return *c;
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
            self.registre.retain(|k, _| k.0 != cle);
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
        // La barre ne revient pas ; ou elle tient, mais `Depart.exe` ne le voit jamais.
        for mut f in [Faux { tient_a: None, ..Faux::allume(true) }, Faux { pas_encore: 999, ..Faux::allume(true) }] {
            assert!(dit(&mut f).contains("à temps") && f.heure == PATIENCE);
        }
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
