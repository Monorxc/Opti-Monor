//! Les menus : clic droit sur l'icône d'Opti Monor, et sur le logo d'une manette. Ce sont ceux de Windows, clairs ou sombres comme sa barre.
use crate::base::{date, large, lire_json, maintenant, mot, p};
use crate::langue::{self, t, tf, traduite};
use crate::manettes::Manette;
use crate::registre::Cle;
use crate::souris::EtatSouris;
use crate::systeme::fonction;
use crate::win::{h, Fen};
use std::path::Path;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Geste {
    Ouvrir,
    /// Lu par l'application dans raccourci.json.
    Demander(&'static str),
    Souris { dpi: bool, valeur: i32 },
    Quitter,
    Manette(Manette, &'static str),
    Revient(bool),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ligne {
    /// Vide : un trait.
    pub texte: String,
    pub coche: bool,
    pub gras: bool,
    pub dedans: Vec<Ligne>,
    /// Sans geste ni sous-menu, elle est grisée, sauf un titre.
    pub geste: Option<Geste>,
}
fn ligne(texte: impl Into<String>, geste: Option<Geste>) -> Ligne {
    Ligne { texte: texte.into(), geste, ..Default::default() }
}
fn trait_() -> Ligne {
    Ligne::default()
}

/// Le profil choisi, s'il porte un autre nom que son mode (dans chaque langue). « & » soulignerait la lettre suivante.
fn nommer(mode: &str, profil: &str, ordinaires: [&str; 2]) -> String {
    if profil.is_empty() || ordinaires.contains(&profil) {
        return mode.into();
    }
    format!("{mode}{}{}", if traduite() { ": " } else { " : " }, profil.replace('&', "&&"))
}
/// Le profil choisi pour chaque mode : Jeu, puis Bureautique.
pub fn profils(fichier: &Path) -> [String; 2] {
    let v = lire_json(fichier).unwrap_or_default();
    ["Jeu", "Bureau"].map(|m| {
        let voulu = mot(&v["Choix"][m]);
        v["Liste"].as_array().into_iter().flatten().find(|x| !voulu.is_empty() && mot(&x["Id"]) == voulu).map_or(String::new(), |x| mot(&x["Nom"]))
    })
}
/// etat.json est là tant que le mode Jeu est actif. Un état d'avant le dernier démarrage du PC ne compte plus.
pub fn en_jeu(fichier: &Path) -> bool {
    en_jeu_depuis(fichier, maintenant() - unsafe { GetTickCount64() } as i64)
}
fn en_jeu_depuis(fichier: &Path, demarrage: i64) -> bool {
    fichier.is_file() && lire_json(fichier).and_then(|v| date(&mot(&v["Demarrage"]))).is_some_and(|d| (demarrage - d).abs() < 5 * 60_000)
}

/// Le menu de l'icône. `souris` : `None` tant qu'elle n'a pas été lue.
pub fn principal(en_jeu: bool, noms: &[String; 2], souris: Option<&EtatSouris>) -> Vec<Ligne> {
    let prete = souris.filter(|s| s.souci.is_empty());
    let choix = |valeurs: Vec<i32>, actuelle: i32, unite: &str, dpi: bool| -> Vec<Ligne> {
        valeurs.into_iter().map(|v| Ligne { coche: v == actuelle, ..ligne(format!("{v} {unite}"), Some(Geste::Souris { dpi, valeur: v })) }).collect()
    };
    let hz = match (souris, prete) {
        (None, _) => ligne(t("Souris : lecture..."), None),
        (_, Some(s)) => Ligne { dedans: choix(s.frequences.clone(), s.hz, "Hz", false), ..ligne(tf("Souris : %1", &[&format!("{} Hz", s.hz)]), None) },
        (Some(s), _) => ligne(tf("Souris : %1", &[&langue::lire(s.souci)]), None),
    };
    let mut m = vec![
        Ligne { gras: true, ..ligne(t("Ouvrir Opti Monor"), Some(Geste::Ouvrir)) },
        trait_(),
        Ligne { coche: !en_jeu, ..ligne(nommer(t("Mode Bureautique"), &noms[1], ["Bureautique", "Desktop"]), Some(Geste::Demander("Bureau"))) },
        Ligne { coche: en_jeu, ..ligne(nommer(t("Mode Jeu"), &noms[0], ["Jeu", "Gaming"]), Some(Geste::Demander("Jeu"))) },
        trait_(),
        hz,
    ];
    if let Some(s) = prete.filter(|s| s.dpi > 0) {
        m.push(Ligne { dedans: choix(s.choix_dpi(), s.dpi, "DPI", true), ..ligne(tf("DPI : %1", &[&s.dpi]), None) });
    }
    m.extend([
        trait_(),
        ligne(t("Rechercher les mises à jour"), Some(Geste::Demander("MisesAJour"))),
        ligne(t("Régler cette icône"), Some(Geste::Demander("Icone"))),
        trait_(),
        ligne(t("Quitter Opti Monor"), Some(Geste::Quitter)),
    ]);
    m
}
/// Le menu du logo d'une manette.
pub fn manette(liste: &[Manette], revient: bool) -> Vec<Ligne> {
    let mut m = vec![];
    for x in liste {
        m.push(Ligne { gras: true, ..ligne(langue::lire(&x.nom).replace('&', "&&"), None) });
        m.push(if x.etat == "la" {
            ligne(t("Déconnecter la manette"), Some(Geste::Manette(x.clone(), "couper")))
        } else if x.lien == "usb" || x.garder {
            ligne(t("Remettre la manette"), Some(Geste::Manette(x.clone(), "remettre")))
        } else {
            ligne(t("Déconnectée : appuie sur son bouton pour la remettre"), None)
        });
    }
    if liste.is_empty() {
        m.push(ligne(t("Cette manette n'est pas connectée"), None));
    } else if liste.iter().any(|x| x.lien != "xbox") {
        let cable = liste.iter().all(|x| x.lien == "usb");
        m.push(trait_());
        m.push(Ligne { coche: revient, ..ligne(t(if cable { "Revient quand on rebranche son câble" } else { "Revient quand on appuie sur son bouton" }), Some(Geste::Revient(!revient))) });
    }
    m.push(trait_());
    m.push(ligne(t("Ouvrir Opti Monor"), Some(Geste::Ouvrir)));
    m
}
/// Après une demande : le titre, puis ce qu'il faut faire.
pub fn phrase(lien: &str, quoi: &str, mot: &str, revient: bool) -> (&'static str, &'static str) {
    let (cable, couper) = (lien == "usb", quoi == "couper");
    if mot == "fait" && !couper {
        return (t("Manette remise"), t(if cable { "Elle marche de nouveau." } else { "Appuie sur son bouton pour la rallumer." }));
    }
    if mot == "fait" {
        let suite = if revient || lien == "xbox" {
            t(if cable { "Pour la remettre : rebranche son câble, ou fais un clic droit sur son logo." } else { "Appuie sur son bouton pour la remettre." })
        } else {
            t("Elle le reste jusqu'à ce que tu la remettes : clic droit sur son logo, ou onglet Batteries.")
        };
        return (t("Manette déconnectée"), suite);
    }
    let raison = match mot {
        "refus" => t("Windows n'a pas eu ton autorisation."),
        "introuvable" => t("Elle n'est plus là."),
        _ if couper => t(if cable { "Windows a refusé. Tu peux débrancher son câble." } else { "Cette manette ne s'éteint pas depuis le PC. Garde son bouton appuyé quelques secondes." }),
        _ => t("Débranche son câble, puis rebranche-le."),
    };
    (t(if couper { "La manette est restée connectée" } else { "La manette n'est pas revenue" }), raison)
}

/// Windows ne propose ses menus sombres qu'à ses propres programmes : on le lui demande comme eux. Sans effet avant la version 1903.
fn teinter(clair: bool) {
    let version = Cle::ouvrir(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", false).and_then(|c| c.texte("CurrentBuildNumber")).and_then(|v| v.parse::<u32>().ok());
    if version.unwrap_or(0) < 18362 {
        return;
    }
    let (choisir, refaire) = (135usize, 136usize);
    let voulu = if clair { 3 } else { 2 }; // toujours clair, toujours sombre
    if let (Some(a), Some(b)) = (fonction("uxtheme.dll", PCSTR(choisir as _)), fonction("uxtheme.dll", PCSTR(refaire as _))) {
        unsafe {
            std::mem::transmute::<_, unsafe extern "system" fn(i32) -> i32>(a)(voulu);
            std::mem::transmute::<_, unsafe extern "system" fn()>(b)();
        }
    }
}
fn batir<'a>(lignes: &'a [Ligne], gestes: &mut Vec<&'a Geste>) -> Option<HMENU> {
    unsafe {
        let m = CreatePopupMenu().ok()?;
        for l in lignes {
            if l.texte.is_empty() {
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
                continue;
            }
            let mut sorte = MF_STRING;
            if l.coche {
                sorte |= MF_CHECKED;
            }
            let mut numero = 0;
            if let Some(d) = (!l.dedans.is_empty()).then(|| batir(&l.dedans, gestes)).flatten() {
                sorte |= MF_POPUP;
                numero = d.0 as usize;
            } else if let Some(g) = &l.geste {
                gestes.push(g);
                numero = gestes.len();
            } else if !l.gras {
                sorte |= MF_GRAYED; // un titre reste bien lisible : cliqué, il ferme seulement le menu
            }
            let _ = AppendMenuW(m, sorte, numero, p(&large(&l.texte)));
            if l.gras {
                let _ = SetMenuDefaultItem(m, GetMenuItemCount(Some(m)) as u32 - 1, 1);
            }
        }
        Some(m)
    }
}
/// Montre le menu au-dessus de ce point, sans couvrir `barre`, et attend le choix. Les autres messages continuent d'arriver pendant ce temps.
pub fn montrer(lignes: &[Ligne], fen: Fen, point: POINT, barre: Option<RECT>, clair: bool) -> Option<Geste> {
    teinter(clair);
    let mut gestes = vec![];
    let m = batir(lignes, &mut gestes)?;
    let zone = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, rcExclude: barre.unwrap_or_default() };
    let choix = unsafe {
        // Sans ça, le menu resterait ouvert en cliquant ailleurs.
        let _ = SetForegroundWindow(h(fen));
        let c = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_VERTICAL).0, point.x, point.y, h(fen), barre.is_some().then_some(&zone as *const _));
        let _ = PostMessageW(Some(h(fen)), WM_NULL, Default::default(), Default::default());
        let _ = DestroyMenu(m);
        c.0 as usize
    };
    choix.checked_sub(1).and_then(|i| gestes.get(i)).map(|g| (*g).clone())
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::langue::essais::en;
    fn ecrit(m: &[Ligne]) -> String {
        let un = |l: &Ligne| {
            let dedans = l.dedans.iter().map(|x| format!("{}{}", if x.coche { "*" } else { "" }, x.texte)).collect::<Vec<_>>().join(", ");
            match (l.texte.is_empty(), l.dedans.is_empty()) {
                (true, _) => "-".to_string(),
                (_, false) => format!("{} [{dedans}]", l.texte),
                _ => format!("{}{}{}", if l.coche { "*" } else { "" }, l.texte, if l.geste.is_none() { " (grisé)" } else { "" }),
            }
        };
        m.iter().map(un).collect::<Vec<_>>().join(" | ")
    }
    fn dossier(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("opti-logos-{nom}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn icone() {
        let d = dossier("menu");
        std::fs::write(d.join("profils.json"), r#"{"Choix":{"Bureau":"b1","Jeu":"j2"},"Liste":[{"Id":"b1","Nom":"Bureautique","Mode":"Bureau"},{"Id":"j1","Nom":"Jeu","Mode":"Jeu"},{"Id":"j2","Nom":"Tir & Co","Mode":"Jeu"}]}"#).unwrap();
        let noms = profils(&d.join("profils.json"));
        assert_eq!(profils(&d.join("rien.json")), ["", ""]);
        let (debut, fin) = ("Ouvrir Opti Monor | - | *Mode Bureautique | Mode Jeu : Tir && Co | - | ", " | - | Rechercher les mises à jour | Régler cette icône | - | Quitter Opti Monor");
        let souris = crate::souris::essais::exemple();
        en(false, || {
            assert_eq!(ecrit(&principal(false, &noms, None)), format!("{debut}Souris : lecture... (grisé){fin}"));
            let m = principal(false, &noms, Some(&souris));
            assert_eq!(ecrit(&m), format!("{debut}Souris : 1000 Hz [125 Hz, *1000 Hz, 4000 Hz, 8000 Hz] | DPI : 1230 [400 DPI, 800 DPI, 1200 DPI, *1230 DPI, 1600 DPI]{fin}"));
            assert_eq!((m[3].geste.clone(), m[5].dedans[2].geste.clone(), m[6].dedans[0].geste.clone(), m[11].geste.clone()), (Some(Geste::Demander("Jeu")), Some(Geste::Souris { dpi: false, valeur: 4000 }), Some(Geste::Souris { dpi: true, valeur: 400 }), Some(Geste::Quitter)));
            let ferme = EtatSouris { souci: "G HUB est fermé", ..Default::default() };
            assert_eq!(ecrit(&principal(false, &noms, Some(&ferme))), format!("{debut}Souris : G HUB est fermé (grisé){fin}"));
            assert!(ecrit(&principal(true, &noms, None)).starts_with("Ouvrir Opti Monor | - | Mode Bureautique | *Mode Jeu : Tir && Co"));
        });
        en(true, || assert!(ecrit(&principal(false, &noms, Some(&souris))).contains("| Gaming mode: Tir && Co | - | Mouse: 1000 Hz [")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn manettes() {
        let m = |nom: &str, lien, etat, garder| Manette { id: "x".into(), nom: nom.into(), lien, etat, garder, ..Default::default() };
        en(false, || {
            assert_eq!(ecrit(&manette(&[m("Manette DualSense", "usb", "la", false)], true)), "Manette DualSense (grisé) | Déconnecter la manette | - | *Revient quand on rebranche son câble | - | Ouvrir Opti Monor");
            assert_eq!(ecrit(&manette(&[m("Manette DualSense", "bluetooth", "coupee", false)], true)), "Manette DualSense (grisé) | Déconnectée : appuie sur son bouton pour la remettre (grisé) | - | *Revient quand on appuie sur son bouton | - | Ouvrir Opti Monor");
            assert_eq!(ecrit(&manette(&[m("A & B", "usb", "coupee", true), m("Manette Xbox", "xbox", "la", false)], false)), "A && B (grisé) | Remettre la manette | Manette Xbox (grisé) | Déconnecter la manette | - | Revient quand on appuie sur son bouton | - | Ouvrir Opti Monor");
            assert_eq!(ecrit(&manette(&[m("Manette Xbox", "xbox", "la", false)], false)), "Manette Xbox (grisé) | Déconnecter la manette | - | Ouvrir Opti Monor");
            assert_eq!(ecrit(&manette(&[], true)), "Cette manette n'est pas connectée (grisé) | - | Ouvrir Opti Monor");
            assert_eq!(phrase("usb", "couper", "fait", true), ("Manette déconnectée", "Pour la remettre : rebranche son câble, ou fais un clic droit sur son logo."));
            assert_eq!(phrase("bluetooth", "couper", "fait", false).1, "Elle le reste jusqu'à ce que tu la remettes : clic droit sur son logo, ou onglet Batteries.");
            assert_eq!(phrase("xbox", "couper", "fait", false).1, "Appuie sur son bouton pour la remettre.");
            assert_eq!(phrase("usb", "remettre", "fait", true), ("Manette remise", "Elle marche de nouveau."));
            assert_eq!(phrase("bluetooth", "couper", "impossible", true), ("La manette est restée connectée", "Cette manette ne s'éteint pas depuis le PC. Garde son bouton appuyé quelques secondes."));
            assert_eq!(phrase("usb", "remettre", "rate", true), ("La manette n'est pas revenue", "Débranche son câble, puis rebranche-le."));
            assert_eq!((phrase("usb", "couper", "refus", true).1, phrase("usb", "couper", "introuvable", true).1), ("Windows n'a pas eu ton autorisation.", "Elle n'est plus là."));
        });
    }
    #[test]
    fn mode_actif() {
        let d = dossier("etat");
        let f = d.join("etat.json");
        let ici = date("2026-12-28T10:00:00Z").unwrap();
        for (ecrit, oui) in [("2026-12-28T10:01:00.1234567Z", true), ("2026-12-28T11:01:00.1234567+01:00", true), ("2026-12-27T10:00:00Z", false), ("zut", false)] {
            std::fs::write(&f, format!(r#"{{"Demarrage":"{ecrit}","Services":[]}}"#)).unwrap();
            assert_eq!(en_jeu_depuis(&f, ici), oui, "{ecrit}");
        }
        assert!(!en_jeu_depuis(&d.join("rien.json"), ici));
        std::fs::remove_dir_all(d).unwrap();
    }
}
