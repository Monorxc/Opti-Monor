//! Ce que l'application voit de ce PC, pour comprendre un souci qui n'arrive que chez quelqu'un d'autre : ses écrans, sa barre des tâches, ses batteries, et chaque lecture essayée avec le temps qu'elle prend.
//! Lecture seule. `signaler.rs` le met dans son message : la personne le lit avant, et rien ne part tout seul.
use crate::affichage::{self, Ecran};
use crate::batteries::{self, Batterie, Logos};
use crate::donnees::{mot, Dossier};
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
use crate::signaler::dire_oui;
use crate::{disque, gpu, journal, materiel_pc, nettoyer, systeme};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetPropW, GetWindowRect, IsWindowVisible};

pub const TEXTES: &[(&str, &str)] = &[
    ("Version en Rust %1", "Rust version %1"),
    ("Écrans", "Displays"),
    ("Vérifications", "Checks"),
    ("Écran %1 : %2, %3, échelle %4 %, à la place %5", "Display %1: %2, %3, scale %4%, at position %5"),
    (" (principal)", " (main)"),
    (", dalle %1", ", panel %1"),
    (", HDR allumé", ", HDR on"),
    (", HDR éteint", ", HDR off"),
    (", sans HDR", ", no HDR"),
    ("Aucun écran lu", "No display read"),
    ("Boutons au centre : %1, sur tous les écrans : %2, se cache toute seule : %3", "Buttons centered: %1, on all displays: %2, hides itself: %3"),
    ("Barre %1 : %2 × %3, à la place %4", "Taskbar %1: %2 × %3, at position %4"),
    (" (cachée)", " (hidden)"),
    ("Aucune barre trouvée", "No taskbar found"),
    ("Explorateur %1, Batteries.exe %2, TrayCompact %3", "Explorer %1, Batteries.exe %2, TrayCompact %3"),
    ("Place des logos : %1", "Logo position: %1"),
    ("écran %1 : %2", "display %1: %2"),
    ("Autres programmes qui touchent à la barre ou aux jeux : %1", "Other programs that affect the taskbar or games: %1"),
    ("Antivirus : %1", "Antivirus: %1"),
    ("absent", "missing"),
    ("aucun", "none"),
    ("Aucune batterie trouvée", "No battery found"),
    ("%1 : %2 %, lu par %3", "%1: %2%, read by %3"),
    (", en charge", ", charging"),
    (", en veille", ", asleep"),
    (", dernière mesure il y a %1 min", ", last reading %1 min ago"),
    ("Cartes graphiques", "Graphics cards"),
    ("Réglages du pilote graphique", "Graphics driver settings"),
    ("Processeur, mémoire et BIOS", "Processor, memory and BIOS"),
    ("Services de Windows", "Windows services"),
    ("Logiciels installés", "Installed programs"),
    ("Tâches planifiées", "Scheduled tasks"),
    ("Journal de Windows", "Windows log"),
    ("Appareils débranchés", "Unplugged devices"),
    ("Écriture dans le dossier", "Writing to the folder"),
    ("%1 trouvés", "%1 found"),
    ("%1 : %2 (%3 ms)", "%1: %2 (%3 ms)"),
    ("rien trouvé", "nothing found"),
    ("%1 réglages, dont %2 possibles", "%1 settings, %2 of them available"),
    ("ni AMD ni NVIDIA", "neither AMD nor NVIDIA"),
    ("pas de réponse au bout de %1 s", "no answer after %1 s"),
    ("Souris Bluetooth", "Bluetooth mouse"),
    ("Clavier Bluetooth", "Bluetooth keyboard"),
    ("Casque Bluetooth", "Bluetooth headset"),
    ("Manette Bluetooth", "Bluetooth controller"),
    ("Appareil Bluetooth", "Bluetooth device"),
    ("s'est arrêté net", "stopped abruptly"),
];

/// Ce qu'il faut attendre au plus. Une lecture bloquée est justement ce qu'on cherche : les autres n'attendent pas après elle.
const LIMITE: Duration = Duration::from_secs(12);
/// Ceux qui changent la barre des tâches, ou s'affichent sur les jeux. Rien d'autre n'est nommé : le reste ne regarde personne.
const AUTRES: [&str; 22] = [
    "StartAllBackCfg", "ep_gui", "Start11_64", "Start11Srv", "windhawk", "TranslucentTB", "RoundedTB", "TaskbarX", "7+ Taskbar Tweaker", "wallpaper32", "wallpaper64", "Lively", "Rainmeter", "yasb", "zebar", "EarTrumpet", "RTSS", "MSIAfterburner",
    "Overwolf", "DisplayFusion", "ActualTools", "FancyZones",
];

/// Le modèle d'un écran, sans son numéro : `\\?\DISPLAY#GSM5BBF#5&2f…` donne GSM5BBF.
fn modele(id: &str) -> &str {
    id.split(['#', '\\']).skip_while(|x| !x.eq_ignore_ascii_case("DISPLAY")).nth(1).unwrap_or("")
}
fn echelle(e: &Ecran) -> u32 {
    let (mut x, mut y) = (96, 96);
    unsafe {
        let m = MonitorFromPoint(POINT { x: e.x + 1, y: e.y + 1 }, MONITOR_DEFAULTTONEAREST);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    (x * 100).div_ceil(96)
}
fn dire_ecrans(ecrans: &[Ecran], echelle: &dyn Fn(&Ecran) -> u32) -> Vec<String> {
    if ecrans.is_empty() {
        return vec![t("Aucun écran lu")];
    }
    ecrans.iter().enumerate().map(|(n, e)| {
        let nom = [e.nom.as_str(), modele(&e.id), e.marque.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
        let mode = affichage::format_mode(&format!("{}x{}", e.largeur, e.hauteur), e.frequence);
        let mut l = tf("Écran %1 : %2, %3, échelle %4 %, à la place %5", &[&(n + 1), &nom, &mode, &echelle(e), &format!("{}, {}", e.x, e.y)]);
        if e.principal {
            l += &t(" (principal)");
        }
        if !e.native.is_empty() {
            l += &tf(", dalle %1", &[&affichage::format_taille(&e.native)]);
        }
        l + &t(if e.hdr { ", HDR allumé" } else if e.hdr_possible { ", HDR éteint" } else { ", sans HDR" })
    }).collect()
}

pub struct Barre {
    pub fen: isize,
    place: RECT,
    visible: bool,
}
pub fn barres() -> Vec<Barre> {
    let mut v = vec![];
    for classe in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut f = HWND::default();
        while let Ok(x) = unsafe { FindWindowExW(None, Some(f), classe, None) } {
            // Dix au plus : une fenêtre fermée pendant la lecture ferait repartir du début.
            if x.is_invalid() || v.len() >= 10 {
                break;
            }
            f = x;
            // Celle où notre barre reçoit les icônes des programmes : ce n'est pas une barre de Windows.
            if !unsafe { GetPropW(x, w!("OptiMonor.Plateau")) }.is_invalid() {
                continue;
            }
            let mut place = RECT::default();
            unsafe {
                let _ = GetWindowRect(x, &mut place);
                v.push(Barre { fen: x.0 as isize, place, visible: IsWindowVisible(x).as_bool() });
            }
        }
    }
    v
}
fn version(f: &Path) -> String {
    systeme::fiche_fichier(f, "FileVersion").filter(|v| !v.is_empty()).map_or_else(|| t("absent"), |v| v.split_whitespace().next().unwrap_or("").into())
}
fn dire_barre(d: &Dossier, ecrans: &[Ecran]) -> Vec<String> {
    let mut etat = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    let cachee = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut etat) } as u32 & ABS_AUTOHIDE != 0;
    let mut v = vec![tf("Boutons au centre : %1, sur tous les écrans : %2, se cache toute seule : %3", &[&dire_oui(systeme::barre_centree()), &dire_oui(systeme::barre_partout()), &dire_oui(cachee)])];
    let b = barres();
    if b.is_empty() {
        v.push(t("Aucune barre trouvée"));
    }
    for (n, b) in b.iter().enumerate() {
        let p = b.place;
        let l = tf("Barre %1 : %2 × %3, à la place %4", &[&(n + 1), &(p.right - p.left), &(p.bottom - p.top), &format!("{}, {}", p.left, p.top)]);
        v.push(if b.visible { l } else { l + &t(" (cachée)") });
    }
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let compact = systeme::processus(&["TrayCompact"]).first().and_then(|p| p.chemin()).map_or_else(|| t("absent"), |f| version(Path::new(&f)));
    v.push(tf("Explorateur %1, Batteries.exe %2, TrayCompact %3", &[&version(&Path::new(&windir).join("explorer.exe")), &version(&d.batteries_exe()), &compact]));
    let logos = Logos::lire(d);
    if logos.oui("Actif") {
        let places: Vec<String> = ecrans.iter().enumerate().map(|(n, e)| tf("écran %1 : %2", &[&(n + 1), &logos.place(&e.id).mot()])).collect();
        v.push(tf("Place des logos : %1", &[&places.join(", ")]));
    }
    v
}
/// Un appareil Bluetooth porte le nom que la personne lui a donné, donc souvent un prénom : son genre suffit. Les autres ont celui de leur fabricant.
fn nom_sans_risque(b: &Batterie) -> String {
    if b.source != "Windows" {
        return sans_prenom(&b.nom);
    }
    t(match b.genre.as_str() {
        "souris" => "Souris Bluetooth",
        "clavier" => "Clavier Bluetooth",
        "casque" => "Casque Bluetooth",
        "manette" => "Manette Bluetooth",
        _ => "Appareil Bluetooth",
    })
}
fn sans_prenom(nom: &str) -> String {
    let moi = t("(nom)");
    if let Some((_, reste)) = nom.split_once("'s ").or_else(|| nom.split_once("’s ")) {
        return format!("{moi} {reste}");
    }
    for lien in [" de ", " d'", " d’", " von ", " di "] {
        if let Some((debut, _)) = nom.split_once(lien) {
            return format!("{debut}{lien}{moi}");
        }
    }
    nom.into()
}
fn dire_batteries(lues: &Rendu<Vec<Batterie>>) -> Vec<String> {
    let v = match lues {
        Err(e) => return vec![e.clone()],
        Ok(v) if v.is_empty() => return vec![t("Aucune batterie trouvée")],
        Ok(v) => v,
    };
    v.iter().map(|b| {
        let mut l = tf("%1 : %2 %, lu par %3", &[&nom_sans_risque(b), &b.pourcent, &b.source]);
        if b.charge {
            l += &t(", en charge");
        }
        if b.veille {
            l += &t(", en veille");
        }
        if b.minutes > 1 { l + &tf(", dernière mesure il y a %1 min", &[&b.minutes]) } else { l }
    }).collect()
}
fn logiciels() -> Vec<String> {
    let mut vus: Vec<String> = systeme::processus(&AUTRES).into_iter().map(|p| p.nom).collect();
    vus.sort_by_key(|n| n.to_lowercase());
    vus.dedup();
    let antivirus: Vec<String> = pc::wmi("ROOT\\SecurityCenter2", "SELECT displayName FROM AntiVirusProduct").unwrap_or_default().iter().map(|x| mot(&x["displayName"])).filter(|x| !x.is_empty()).collect();
    let dire = |v: Vec<String>| if v.is_empty() { t("aucun") } else { v.join(", ") };
    vec![tf("Autres programmes qui touchent à la barre ou aux jeux : %1", &[&dire(vus)]), tf("Antivirus : %1", &[&dire(antivirus)])]
}

// ------------------------------------------------- Chaque lecture, chronométrée ------

type Essai = (&'static str, Box<dyn FnOnce() -> Rendu<String> + Send>);
/// Toutes à la fois. Une ligne par lecture, dans l'ordre donné.
fn essayer(essais: Vec<Essai>, limite: Duration) -> Vec<String> {
    let (dire, ecouter) = std::sync::mpsc::channel();
    let noms: Vec<&str> = essais.iter().map(|e| e.0).collect();
    let debut = Instant::now();
    for (n, (_, f)) in essais.into_iter().enumerate() {
        let dire = dire.clone();
        std::thread::spawn(move || {
            let depart = Instant::now();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(t("s'est arrêté net")));
            let _ = dire.send((n, r, depart.elapsed()));
        });
    }
    drop(dire);
    let mut v: Vec<Option<String>> = vec![None; noms.len()];
    while let Ok((n, r, temps)) = ecouter.recv_timeout(limite.saturating_sub(debut.elapsed())) {
        let (signe, texte) = match r {
            Ok(x) => ("[OK]", x),
            Err(x) => ("[!]", x),
        };
        v[n] = Some(format!("{signe} {}", tf("%1 : %2 (%3 ms)", &[&t(noms[n]), &texte, &temps.as_millis()])));
    }
    v.into_iter().zip(noms).map(|(l, nom)| l.unwrap_or_else(|| format!("[!] {}", tf("%1 : %2", &[&t(nom), &pas_de_reponse(limite)])))).collect()
}
fn compter(n: usize) -> Rendu<String> {
    if n == 0 { Err(t("rien trouvé")) } else { Ok(tf("%1 trouvés", &[&n])) }
}
fn lectures(d: &Dossier) -> Vec<Essai> {
    let essai = format!("essai-ecriture-{}.tmp", std::process::id());
    // Neuf, le dossier des données n'est pas encore là.
    let ici = Some(d.donnee(&essai)).filter(|f| f.parent().is_some_and(|x| x.is_dir())).unwrap_or_else(|| d.0.join("Application").join(&essai));
    let logs = || journal::Source::lire(&journal::Windows, &journal::Filtre { journaux: &["System"], jours: 14, ..Default::default() }, 50);
    vec![
        ("Cartes graphiques", Box::new(|| {
            let m = gpu::lire();
            let noms: Vec<String> = m.cartes.iter().map(|c| format!("{} {}", c.nom, pc::taille(c.memoire << 20))).collect();
            if noms.is_empty() { Err(t("rien trouvé")) } else { Ok(noms.join(", ") + &m.carte.map(|c| format!(", {}", c.version)).unwrap_or_default()) }
        })),
        ("Réglages du pilote graphique", Box::new(|| match gpu::lire().marque() {
            m @ ("AMD" | "NVIDIA") => gpu::reglages(m).map(|v| tf("%1 réglages, dont %2 possibles", &[&v.len(), &v.iter().filter(|r| r.possible).count()])),
            _ => Ok(t("ni AMD ni NVIDIA")),
        })),
        ("Processeur, mémoire et BIOS", Box::new(|| {
            let p = materiel_pc::lire();
            if p.processeur.is_empty() { Err(t("rien trouvé")) } else { Ok(format!("{}, BIOS {}", p.bios.carte(), p.bios.version)) }
        })),
        ("Services de Windows", Box::new(|| compter(pc::services().len()))),
        ("Logiciels installés", Box::new(|| compter(pc::installes().len()))),
        ("Tâches planifiées", Box::new(|| compter(pc::taches().len()))),
        ("Journal de Windows", Box::new(move || logs().and_then(|v| compter(v.len())))),
        ("Nettoyage de disque", Box::new(|| disque::tailles().ok_or_else(|| t("rien trouvé")).and_then(|x| compter(x.values().map(|v| v.len()).sum())))),
        ("Appareils débranchés", Box::new(|| Ok(tf("%1 trouvés", &[&nettoyer::debranches().len()])))),
        ("Écriture dans le dossier", Box::new(move || {
            let r = std::fs::write(&ici, "essai").map(|_| "OK".to_string()).map_err(|e| e.to_string());
            let _ = std::fs::remove_file(&ici);
            r
        })),
    ]
}
fn pas_de_reponse(limite: Duration) -> String {
    tf("pas de réponse au bout de %1 s", &[&limite.as_secs()])
}
/// Un travail à part. Bloqué, il est laissé là : c'est justement ce que le message doit dire.
fn a_part<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (dire, ecouter) = std::sync::mpsc::channel();
    std::thread::spawn(move || dire.send(f()));
    ecouter
}
fn recevoir<T>(r: &Receiver<T>, debut: Instant, limite: Duration) -> Rendu<T> {
    r.recv_timeout(limite.saturating_sub(debut.elapsed())).map_err(|e| if e == RecvTimeoutError::Timeout { pas_de_reponse(limite) } else { t("s'est arrêté net") })
}
fn lignes(r: Rendu<Vec<String>>) -> Vec<String> {
    r.unwrap_or_else(|e| vec![format!("[!] {e}")])
}
/// Les parties du message. À lancer à part : une douzaine de secondes au plus, même si Windows ne répond pas.
pub fn parties(d: &Dossier) -> Vec<(&'static str, Vec<String>)> {
    let debut = Instant::now();
    let (dire, ecrans) = std::sync::mpsc::channel();
    let barre = a_part({
        let d = d.clone();
        move || {
            let e = affichage::lire();
            let _ = dire.send(dire_ecrans(&e, &echelle));
            dire_barre(&d, &e)
        }
    });
    let batteries = a_part({
        let d = d.clone();
        move || dire_batteries(&batteries::lire(&d))
    });
    let autres = a_part(logiciels);
    let essais = a_part({
        let v = lectures(d);
        move || essayer(v, LIMITE)
    });
    // Les vérifications s'arrêtent d'elles-mêmes à la limite : un peu plus, pour lire leur réponse.
    let attendre = |r: &Receiver<Vec<String>>, plus| lignes(recevoir(r, debut, LIMITE + plus));
    let mut barre = attendre(&barre, Duration::ZERO);
    barre.extend(attendre(&autres, Duration::ZERO));
    vec![("Écrans", attendre(&ecrans, Duration::ZERO)), ("Barre des tâches", barre), ("Batteries", attendre(&batteries, Duration::ZERO)), ("Vérifications", attendre(&essais, Duration::from_secs(2)))]
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_lecture() {
        crate::langue::forcer(None);
        let v: Vec<Essai> = vec![("Écrans", Box::new(|| compter(3))), ("Batteries", Box::new(|| panic!("exprès"))), ("Vérifications", Box::new(|| {
            std::thread::sleep(Duration::from_secs(5));
            compter(1)
        })), ("Antivirus", Box::new(|| compter(0)))];
        let debut = Instant::now();
        let l = essayer(v, Duration::from_secs(1));
        assert!(debut.elapsed() < Duration::from_secs(4), "une lecture bloquée ne retient pas les autres");
        assert!(l[0].starts_with("[OK] Écrans : 3 trouvés (") && l[1].starts_with("[!] Batteries : s'est arrêté net (") && l[3].starts_with("[!] Antivirus : rien trouvé ("), "{l:?}");
        assert_eq!(l[2], "[!] Vérifications : pas de réponse au bout de 1 s");
    }
    #[test]
    fn rien_ne_bloque_le_message() {
        crate::langue::forcer(None);
        let debut = Instant::now();
        let (lent, casse, bon) = (a_part(|| std::thread::sleep(Duration::from_secs(5))), a_part(|| if true { panic!("exprès") }), a_part(|| 7));
        let limite = Duration::from_secs(1);
        assert_eq!(recevoir(&lent, debut, limite), Err("pas de réponse au bout de 1 s".into()));
        assert_eq!(recevoir(&casse, debut, limite), Err("s'est arrêté net".into()));
        assert_eq!(recevoir(&bon, debut, limite), Ok(7), "déjà prêt, même après la limite");
        assert!(debut.elapsed() < Duration::from_secs(4));
    }
    #[test]
    fn sans_rien_de_personnel() {
        crate::langue::forcer(None);
        assert_eq!(["AirPods de Marie", "Marie's Buds", "Casque d’Hugo", "DualSense Edge", "G Pro X 2 de chez moi"].map(sans_prenom), ["AirPods de (nom)", "(nom) Buds", "Casque d’(nom)", "DualSense Edge", "G Pro X 2 de (nom)"]);
        assert_eq!(modele("\\\\?\\DISPLAY#GSM5BBF#5&2f1a&0&UID4352#{e6f07b5f}"), "GSM5BBF");
        assert_eq!(modele("autre"), "");
    }
    #[test]
    fn les_ecrans() {
        crate::langue::forcer(None);
        let mut e = Ecran { id: "\\\\?\\DISPLAY#GSM5BBF#5&2f1a".into(), nom: "LG ULTRAGEAR".into(), marque: "AMD".into(), largeur: 2560, hauteur: 1440, frequence: 240, native: "2560x1440".into(), principal: true, hdr_possible: true, hdr: true, ..ecran_vide() };
        assert_eq!(dire_ecrans(&[e.clone()], &|_| 125), [format!("Écran 1 : LG ULTRAGEAR, GSM5BBF, AMD, {}, échelle 125 %, à la place 0, 0 (principal), dalle 2560 × 1440, HDR allumé", affichage::format_mode("2560x1440", 240))]);
        (e.principal, e.hdr, e.hdr_possible) = (false, false, false);
        assert!(dire_ecrans(&[e], &|_| 100)[0].ends_with(", sans HDR"));
        assert_eq!(dire_ecrans(&[], &|_| 100), ["Aucun écran lu"]);
    }
    fn ecran_vide() -> Ecran {
        Ecran { id: String::new(), sortie: String::new(), titre: String::new(), nom: String::new(), largeur: 0, hauteur: 0, frequence: 0, frequences: vec![], resolutions: vec![], native: String::new(), marque: String::new(), principal: false, x: 0, y: 0, hdr_possible: false, hdr: false, temporaire: false }
    }
    /// Le vrai message de ce PC : `OPTI_DOSSIER=<dossier> cargo test tout_ce_pc -- --ignored --nocapture`.
    #[test]
    #[ignore = "lit ce PC"]
    fn tout_ce_pc() {
        let d = Dossier(std::env::var("OPTI_DOSSIER").unwrap().into());
        for (titre, l) in parties(&d) {
            println!("[{titre}]\n{}\n", crate::signaler::cacher(&l.join("\n"), &crate::signaler::Qui::ici(&d)));
        }
    }
    #[test]
    fn les_batteries() {
        crate::langue::forcer(None);
        let v = batteries::comprendre("Souris\tsouris\t80\t0\t0\tLogitech\t0\t0\t0\nCasque de Marie\tcasque\t40\t1\t12\tWindows\t0\t1\t0\n");
        assert_eq!(dire_batteries(&Ok(v)), ["Souris : 80 %, lu par Logitech", "Casque Bluetooth : 40 %, lu par Windows, en charge, en veille, dernière mesure il y a 12 min"]);
        assert_eq!(dire_batteries(&Ok(vec![])), ["Aucune batterie trouvée"]);
        assert_eq!(dire_batteries(&Err("panne".into())), ["panne"]);
    }
}
