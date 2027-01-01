//! Les textes sont écrits en français dans le code ; l'anglais est ici. La langue est celle choisie dans Opti Monor, sinon celle de Windows.
use std::sync::OnceLock;

static ANGLAIS: OnceLock<bool> = OnceLock::new();
pub const TEXTES: &[(&str, &str)] = &[
    ("Mélangeur", "Volume mixer"),
    ("Sons système", "System sounds"),
    ("Appareil sans nom", "Unnamed device"),
    ("Aucun appareil audio branché", "No audio device connected"),
    ("Aucune sortie audio", "No audio output"),
    ("%1 : son coupé", "%1: muted"),
    ("%1 : %2 %", "%1: %2%"),
    ("Sortie du son", "Sound output"),
    ("Micro", "Microphone"),
    ("Sortie du son : %1", "Sound output: %1"),
    ("Micro : %1", "Microphone: %1"),
    ("Choisir la sortie de chaque application…", "Choose the output of each app…"),
    ("Fenêtre « Son » (lecture, enregistrement)…", "\"Sound\" window (playback, recording)…"),
    ("Paramètres du son…", "Sound settings…"),
    ("Lancer au démarrage de Windows", "Open with Windows"),
    ("Quitter", "Quit"),
    ("Par défaut (%1)", "Default (%1)"),
    ("aucun", "none"),
    ("Tout afficher", "Show all"),
    ("Seulement ce qui joue", "Only what is playing"),
    ("%1 · %2 sorties", "%1 · %2 outputs"),
    ("Appareil choisi, débranché", "Chosen device, unplugged"),
];

fn anglais() -> bool {
    *ANGLAIS.get_or_init(|| {
        // Livré dans Application\Lanceur : la langue choisie est dans Application\Donnees.
        let choix = std::env::current_exe().ok().and_then(|e| std::fs::read_to_string(e.parent()?.parent()?.join(r"Donnees\langue.txt")).ok()).unwrap_or_default();
        match choix.trim().trim_start_matches('\u{feff}') {
            "fr" => false,
            "en" => true,
            _ => (unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff) != 0x0c,
        }
    })
}
pub fn t(fr: &'static str) -> &'static str {
    if anglais() { TEXTES.iter().find(|x| x.0 == fr).map_or(fr, |x| x.1) } else { fr }
}
/// Un texte à trous : %1, %2.
pub fn tf(fr: &'static str, trous: &[&str]) -> String {
    trous.iter().enumerate().rev().fold(t(fr).to_string(), |r, (i, x)| r.replace(&format!("%{}", i + 1), x))
}

#[cfg(test)]
mod essais {
    /// Chaque texte du code a son anglais.
    #[test]
    fn tout_est_traduit() {
        for code in [include_str!("fenetre.rs"), include_str!("fil.rs"), include_str!("panneau.rs"), include_str!("audio.rs")] {
            for appel in ["t(\"", "tf(\""] {
                for (n, _) in code.match_indices(appel) {
                    if code[..n].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let texte = code[n + appel.len()..].split('"').next().unwrap();
                    assert!(super::TEXTES.iter().any(|x| x.0 == texte), "sans anglais : {texte}");
                }
            }
        }
    }
}
