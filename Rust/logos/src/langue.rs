//! Les textes montrés par ce programme, écrits en français dans le code. L'anglais est ici, le même que celui de l'application : un essai compare les deux.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::SystemTime;
use windows::Win32::Globalization::{GetSystemDefaultUILanguage, GetUserDefaultUILanguage};

static ANGLAIS: AtomicBool = AtomicBool::new(false);
pub fn traduite() -> bool {
    ANGLAIS.load(Relaxed)
}

const TEXTES: &[(&str, &str)] = &[
    ("La souris n'a pas répondu.", "The mouse did not answer."),
    // Les logos.
    ("chargé", "charged"),
    ("en charge", "charging"),
    ("encore %1 environ", "about %1 left"),
    ("en charge, pleine dans %1 environ", "charging, full in about %1"),
    ("déconnectée", "disconnected"),
    ("mesuré il y a %1", "measured %1 ago"),
    ("environ ", "about "),
    ("Batterie faible : %1 %", "Low battery: %1%"),
    ("Pense à recharger : %1.", "Remember to charge: %1."),
    // Les noms donnés par ce programme.
    ("Appareil Bluetooth", "Bluetooth device"),
    ("Appareil Logitech", "Logitech device"),
    ("Appareil sans fil", "Wireless device"),
    ("Casque RIG", "RIG headset"),
    ("Manette DualSense", "DualSense controller"),
    ("Manette DualSense Edge", "DualSense Edge controller"),
    ("Manette DualShock 4", "DualShock 4 controller"),
    ("Manette PlayStation", "PlayStation controller"),
    ("Manette Xbox", "Xbox controller"),
    // Le menu de l'icône.
    ("Ouvrir Opti Monor", "Open Opti Monor"),
    ("Mode Bureautique", "Desktop mode"),
    ("Mode Jeu", "Gaming mode"),
    ("Opti Monor, mode Bureautique", "Opti Monor, Desktop mode"),
    ("Opti Monor, mode Jeu", "Opti Monor, Gaming mode"),
    ("Rechercher les mises à jour", "Check for updates"),
    ("Régler cette icône", "Set up this icon"),
    ("Quitter Opti Monor", "Quit Opti Monor"),
    ("Souris : lecture...", "Mouse: reading..."),
    ("Souris : %1", "Mouse: %1"),
    ("DPI : %1", "DPI: %1"),
    ("aucune, ou en veille", "none, or asleep"),
    ("réglée par sa mémoire intégrée", "set by its onboard memory"),
    ("G HUB est fermé", "G HUB is closed"),
    ("G HUB ne répond pas", "G HUB is not responding"),
    ("Jusqu'au prochain changement de profil. Pour le garder, règle-le dans l'onglet Souris.", "Until the next profile change. To keep it, set it in the Mouse tab."),
    ("La souris n'a pas changé", "The mouse did not change"),
    ("La souris est restée à %1 DPI.", "The mouse stayed at %1 DPI."),
    ("La souris est restée à %1 Hz.", "The mouse stayed at %1 Hz."),
    ("Ton préréglage G HUB n'est pas modifiable : change les DPI dans G HUB.", "Your G HUB preset cannot be changed: change the DPI in G HUB."),
    // Le menu d'une manette.
    ("Déconnecter la manette", "Disconnect the controller"),
    ("Remettre la manette", "Reconnect the controller"),
    ("Déconnectée : appuie sur son bouton pour la remettre", "Disconnected: press its button to bring it back"),
    ("Cette manette n'est pas connectée", "This controller is not connected"),
    ("Revient quand on rebranche son câble", "Comes back when its cable is plugged in again"),
    ("Revient quand on appuie sur son bouton", "Comes back when its button is pressed"),
    ("Un programme se sert de la manette", "A program is using the controller"),
    ("Windows demande ton autorisation pour la déconnecter quand même.", "Windows asks for your permission to disconnect it anyway."),
    ("Manette remise", "Controller back"),
    ("Elle marche de nouveau.", "It works again."),
    ("Appuie sur son bouton pour la rallumer.", "Press its button to turn it on again."),
    ("Manette déconnectée", "Controller disconnected"),
    ("Elle le reste jusqu'à ce que tu la remettes : clic droit sur son logo, ou onglet Batteries.", "It stays that way until you bring it back: right-click its icon, or use the Batteries tab."),
    ("Pour la remettre : rebranche son câble, ou fais un clic droit sur son logo.", "To bring it back: plug its cable in again, or right-click its icon."),
    ("Appuie sur son bouton pour la remettre.", "Press its button to bring it back."),
    ("Débranche son câble, puis rebranche-le.", "Unplug its cable, then plug it in again."),
    ("Windows a refusé. Tu peux débrancher son câble.", "Windows refused. You can unplug its cable."),
    ("Cette manette ne s'éteint pas depuis le PC. Garde son bouton appuyé quelques secondes.", "This controller cannot be turned off from the PC. Hold its button for a few seconds."),
    ("Windows n'a pas eu ton autorisation.", "Windows did not get your permission."),
    ("Elle n'est plus là.", "It is no longer there."),
    ("La manette est restée connectée", "The controller stayed connected"),
    ("La manette n'est pas revenue", "The controller did not come back"),
    ("Ta manette est revenue", "Your controller is back"),
    ("Un programme s'en sert : %1 n'a pas pu rester déconnectée.", "A program is using it: %1 could not stay disconnected."),
];
fn chercher(francais: &str) -> Option<&'static str> {
    TEXTES.iter().find(|x| x.0 == francais).map(|x| x.1)
}
/// Un texte du programme.
pub fn t(francais: &'static str) -> &'static str {
    if traduite() { chercher(francais).unwrap_or(francais) } else { francais }
}
/// Le même, avec ses trous : %1, %2...
pub fn tf(francais: &'static str, trous: &[&dyn std::fmt::Display]) -> String {
    let texte = t(francais);
    let mut s = String::new();
    let mut reste = texte.chars().peekable();
    while let Some(c) = reste.next() {
        let trou = (c == '%').then(|| reste.peek().and_then(|x| x.to_digit(10))).flatten().and_then(|n| trous.get((n as usize).wrapping_sub(1)));
        match trou {
            Some(x) => {
                reste.next();
                s += &x.to_string();
            }
            None => s.push(c),
        }
    }
    s
}
/// Un nom ou un message écrit en français par ce programme. Un numéro peut le suivre : « Manette Xbox 2 ». Tout autre texte reste comme il est.
pub fn lire(texte: &str) -> String {
    if !traduite() {
        return texte.into();
    }
    if let Some(a) = chercher(texte) {
        return a.into();
    }
    match texte.rsplit_once(' ') {
        Some((debut, n)) if n.parse::<u32>().is_ok() => chercher(debut).map_or(texte.into(), |a| format!("{a} {n}")),
        _ => texte.into(),
    }
}

fn fichier(dossier: &Path) -> PathBuf {
    dossier.join("Application\\Donnees\\langue.txt")
}
/// Un Windows qui n'est pas en français : anglais.
fn windows_francais() -> bool {
    unsafe { [GetSystemDefaultUILanguage(), GetUserDefaultUILanguage()] }.iter().any(|l| l & 0x3FF == 0x0C)
}
/// Au départ : ce que la personne a choisi dans l'application, sinon la langue de Windows.
pub fn choisir(dossier: &Path) {
    let voulue = std::fs::read_to_string(fichier(dossier)).unwrap_or_default().trim_start_matches('\u{feff}').trim().to_lowercase();
    ANGLAIS.store(voulue == "en" || voulue != "fr" && !windows_francais(), Relaxed);
}
/// Le programme déjà ouvert : oui si le choix vient de changer.
#[derive(Default)]
pub struct Suivi(Option<Option<SystemTime>>);
impl Suivi {
    pub fn change(&mut self, dossier: &Path) -> bool {
        let date = std::fs::metadata(fichier(dossier)).and_then(|m| m.modified()).ok();
        let change = self.0.is_some_and(|d| d != date);
        self.0 = Some(date);
        if change {
            choisir(dossier);
        }
        change
    }
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use std::sync::Mutex;
    /// Les essais qui changent la langue passent un par un.
    pub static TOUR: Mutex<()> = Mutex::new(());
    pub fn en<T>(anglais: bool, f: impl FnOnce() -> T) -> T {
        let _tour = TOUR.lock().unwrap_or_else(|e| e.into_inner());
        ANGLAIS.store(anglais, Relaxed);
        let r = f();
        ANGLAIS.store(false, Relaxed);
        r
    }
    #[test]
    fn memes_que_l_application() {
        let tsv = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\..\\Application\\Langues\\en.tsv")).unwrap();
        for (fr, an) in TEXTES {
            let siens: Vec<&str> = tsv.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|c| c.len() > 1 && c[0] == *fr).map(|c| c[1]).collect();
            assert!(siens.contains(an), "{fr} : {siens:?}");
            assert_eq!(fr.contains("%1"), an.contains("%1"), "{fr}");
            assert_eq!(TEXTES.iter().filter(|x| x.0 == *fr).count(), 1, "{fr}");
        }
    }
    #[test]
    fn tout_est_traduit() {
        // Chaque texte passé à t( ou tf( dans le code a sa traduction.
        for f in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap().flatten() {
            if f.file_name() == "langue.rs" {
                continue;
            }
            // Les essais d'un fichier sont à sa fin : ce qu'ils écrivent ne se montre jamais.
            let code = std::fs::read_to_string(f.path()).unwrap();
            let code = code.split("#[cfg(test)]").next().unwrap();
            for debut in ["t(\"", "tf(\"", "t(if "] {
                for (i, _) in code.match_indices(debut) {
                    if code[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let ligne = code[i..].lines().next().unwrap();
                    // « t(if cable { "..." } else { "..." }) » : les deux.
                    let fin = if debut == "t(if " { ligne.find("})").unwrap_or(ligne.len()) } else { ligne[debut.len()..].find('"').map_or(ligne.len(), |n| debut.len() + n + 1) };
                    for texte in ligne[..fin].split('"').skip(1).step_by(2) {
                        assert!(chercher(texte).is_some(), "{:?} : {texte}", f.file_name());
                    }
                }
            }
        }
    }
    #[test]
    fn dire() {
        en(true, || {
            assert_eq!(tf("Batterie faible : %1 %", &[&12]), "Low battery: 12%");
            assert_eq!(lire("Manette Xbox 3"), "Xbox controller 3");
            assert_eq!(lire("Manette DualSense"), "DualSense controller");
            assert_eq!(lire("Arctis 7"), "Arctis 7");
        });
        en(false, || {
            assert_eq!(tf("Batterie faible : %1 %", &[&12]), "Batterie faible : 12 %");
            assert_eq!(lire("Manette Xbox 3"), "Manette Xbox 3");
        });
    }
    #[test]
    fn choix() {
        let _tour = TOUR.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("opti-logos-langue-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Application\\Donnees")).unwrap();
        let mut s = Suivi::default();
        assert!(!s.change(&d), "la première fois, rien n'a changé");
        for (lu, anglais) in [("en", true), ("\u{feff}FR\r\n", false), ("windows", !windows_francais())] {
            std::fs::write(fichier(&d), lu).unwrap();
            choisir(&d);
            assert_eq!(traduite(), anglais, "{lu}");
        }
        assert!(s.change(&d) && !s.change(&d));
        ANGLAIS.store(false, Relaxed);
        std::fs::remove_dir_all(d).unwrap();
    }
}
