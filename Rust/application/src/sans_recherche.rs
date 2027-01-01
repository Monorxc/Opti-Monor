//! Remplacer la recherche de Windows par celle d'Opti Monor.
//! La sienne se coupe par la règle officielle de Microsoft, « DisableSearch » : l'Explorateur la lit en s'ouvrant, et ne la lance ni ne la relance plus. Rien n'est supprimé ni bloqué de force.
//! La valeur d'avant est notée dans `recherche-windows.json` : la même ligne la remet.
use crate::batteries::{self, Choix, Logos};
use crate::chercheur::place;
use crate::choix::Fiche;
use crate::donnees::{Dossier, Value};
use crate::langue::{t, tf};
use crate::pc::{self, Reg, Rendu};
use crate::{programmes, systeme};
use serde_json::json;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

const REGLE: &str = "HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\Windows Search";
const VALEUR: &str = "DisableSearch";
/// Présente seulement quand ce Windows connaît la règle.
const CONNUE: &str = "HKLM:\\SOFTWARE\\Microsoft\\PolicyManager\\default\\Search\\DisableSearch";
const FICHIER: &str = "recherche-windows.json";

pub const TEXTES: &[(&str, &str)] = &[
    ("Recherche du menu Démarrer", "Start menu search"),
    ("Remplacer la recherche de Windows", "Replace Windows search"),
    ("Tape dans le menu Démarrer : c'est la recherche d'Opti Monor qui s'ouvre. Fermée, elle ne prend aucune mémoire.", "Type in the Start menu: Opti Monor's search opens. Closed, it uses no memory."),
    ("Tape dans le menu Démarrer : c'est la recherche d'Opti Monor qui s'ouvre. Fermée, elle ne prend aucune mémoire. Celle de Windows en garde %1 en ce moment.", "Type in the Start menu: Opti Monor's search opens. Closed, it uses no memory. The Windows one is using %1 right now."),
    ("Tape dans le menu Démarrer, ou fais %1. Coupe cette ligne pour retrouver celle de Windows.", "Type in the Start menu, or press %1. Turn this off to get the Windows one back."),
    ("Tape dans le menu Démarrer. Coupe cette ligne pour retrouver celle de Windows.", "Type in the Start menu. Turn this off to get the Windows one back."),
    ("Redémarre le PC pour finir : d'ici là, Windows peut encore ouvrir la sienne.", "Restart the PC to finish: until then, Windows can still open its own."),
    ("Windows a remis sa recherche. Coupe cette ligne, puis remets-la.", "Windows has turned its search back on. Turn this off, then on again."),
    ("Ce Windows ne permet pas de couper sa recherche.", "This version of Windows does not allow its search to be turned off."),
    ("La recherche d'Opti Monor", "Opti Monor's search"),
    ("Pour voir à quoi elle ressemble. Échap la ferme.", "To see what it looks like. Esc closes it."),
    ("Place de la fenêtre", "Window position"),
    ("À la place du menu Démarrer. Pour la mettre ailleurs, fais-la glisser avec la souris : elle s'y rouvrira.", "In place of the Start menu. To put it somewhere else, drag it with the mouse: it will open there again."),
    ("Là où tu l'as laissée. Tu peux encore la faire glisser ailleurs avec la souris.", "Where you left it. You can still drag it somewhere else with the mouse."),
    ("Remettre à sa place", "Put it back"),
    ("Elle s'ouvrira de nouveau à la place du menu Démarrer.", "It will open in place of the Start menu again."),
    ("Chercher sur le Web avec", "Search the web with"),
    ("Rien ne part sur Internet tant que tu ne choisis pas la ligne « sur le Web ».", "Nothing goes online until you pick the \"Search the web\" line."),
    ("Cachée : celle d'Opti Monor la remplace.", "Hidden: Opti Monor's search replaces it."),
    ("Remplacer la recherche de Windows ?", "Replace Windows search?"),
    ("Remplacer", "Replace"),
    ("Celle de Windows ne s'ouvrira plus, et Windows ne pourra plus la relancer. Il te demandera l'autorisation, puis il faudra redémarrer le PC.", "The Windows one will no longer open, and Windows will no longer be able to start it again. It will ask for your permission, then the PC needs a restart."),
    ("Ce qu'elle trouve", "What it finds"),
    ("Tes applications, les réglages de Windows, tes fichiers, un calcul, et de quoi chercher sur le Web.", "Your apps, Windows settings, your files, a calculation, and a way to search the web."),
    ("La recherche de Windows, dans le menu Démarrer et dans la barre des tâches. Celle de l'Explorateur de fichiers reste.", "Windows search, in the Start menu and on the taskbar. The one in File Explorer stays."),
    ("À savoir", "Good to know"),
    ("C'est le programme de l'icône d'Opti Monor qui écoute le menu Démarrer. Si tu le quittes, taper dans ce menu ne fait plus rien, jusqu'à ce que tu rouvres Opti Monor.", "The program behind Opti Monor's icon listens to the Start menu. If you quit it, typing in that menu does nothing until you open Opti Monor again."),
    ("Ton Windows est une version Famille", "Your Windows is a Home edition"),
    ("Microsoft ne promet ce réglage que pour les versions Pro et Entreprise. S'il n'a pas d'effet, coupe la ligne : rien d'autre n'aura changé.", "Microsoft only promises this setting for Pro and Enterprise editions. If it has no effect, turn the line off: nothing else will have changed."),
    ("Coupe la même ligne, puis redémarre le PC : la recherche de Windows revient comme avant.", "Turn the same line off, then restart the PC: Windows search comes back as before."),
    ("La recherche de Windows revient...", "Windows search is coming back..."),
    ("La recherche d'Opti Monor se met en place...", "Opti Monor's search is being set up..."),
    ("C'est fait. Redémarre le PC pour que Windows ferme la sienne.", "Done. Restart the PC so Windows closes its own."),
    ("La recherche de Windows est remise. Elle reviendra au prochain redémarrage du PC.", "Windows search is restored. It will come back when you restart the PC."),
    ("Taper dans le menu Démarrer ouvrira la recherche d'Opti Monor.", "Typing in the Start menu will open Opti Monor's search."),
    ("Opti Monor n'écoute plus le menu Démarrer.", "Opti Monor no longer listens to the Start menu."),
    ("La recherche de Windows n'est pas revenue.", "Windows search did not come back."),
    ("Sur le Web : %1.", "On the web: %1."),
    ("recherche du menu Démarrer", "Start menu search"),
    ("recherche de Windows", "Windows search"),
];

/// Ce que l'onglet montre. Lu à l'ouverture de l'onglet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vue {
    /// Ce Windows sait couper sa recherche.
    pub possible: bool,
    pub coupee: bool,
    /// L'Explorateur était déjà ouvert quand la règle a changé : il ne la lira qu'à la prochaine ouverture.
    pub redemarrer: bool,
    /// Vide tant que Batteries.exe n'écoute pas.
    pub touche: String,
    /// En octets.
    pub memoire: u64,
    pub moteur: usize,
    /// La fenêtre a été mise ailleurs, à la souris.
    pub deplacee: bool,
}
pub fn coupee() -> bool {
    pc::lire_nombre(REGLE, VALEUR) == Some(1)
}
/// Mise par nous, ou remplacée par la nôtre : il y a quelque chose à remettre.
pub fn en_place(d: &Dossier) -> bool {
    d.donnee(FICHIER).is_file()
}
pub fn lire(d: &Dossier) -> Vue {
    // Pendant un essai, Windows n'a pas changé : on fait comme si.
    let coupee = coupee() || (pc::a_blanc() && en_place(d));
    let quand = d.lire(FICHIER)["Quand"].as_u64().unwrap_or(0);
    let choix = d.lire(crate::chercheur::CHOIX);
    Vue {
        possible: pc::existe(CONNUE),
        coupee,
        redemarrer: coupee && explorateur() < quand,
        touche: std::fs::read_to_string(d.donnee("recherche-touche.txt")).unwrap_or_default().trim().into(),
        memoire: memoire(),
        moteur: choix["Moteur"].as_u64().unwrap_or(0) as usize,
        deplacee: place::Gardee::lire(&choix[place::CLE]).is_some(),
    }
}
/// Quand la barre des tâches de cette session a été ouverte, dans l'heure de Windows.
fn explorateur() -> u64 {
    systeme::processus(&["explorer"]).iter().map(|p| programmes::naissance(p.numero)).min().unwrap_or(0)
}
fn maintenant() -> u64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

/// Ce que la recherche de Windows garde pour elle, avec les morceaux de navigateur qu'elle ouvre.
fn memoire() -> u64 {
    let mut tous = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return 0 };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut encore = Process32FirstW(s, &mut e).is_ok();
        while encore {
            tous.push((e.th32ProcessID, e.th32ParentProcessID, pc::u16z(&e.szExeFile).to_lowercase()));
            encore = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    famille(&tous, "searchhost.exe").into_iter().map(privee).sum()
}
/// Ce programme, et tous ceux qu'il a ouverts.
fn famille(tous: &[(u32, u32, String)], nom: &str) -> Vec<u32> {
    let mut v: Vec<u32> = tous.iter().filter(|p| p.2 == nom).map(|p| p.0).collect();
    let mut n = 0;
    while let Some(pere) = v.get(n).copied() {
        n += 1;
        let enfants: Vec<u32> = tous.iter().filter(|p| p.1 == pere && !v.contains(&p.0)).map(|p| p.0).collect();
        v.extend(enfants);
    }
    v
}
fn privee(numero: u32) -> u64 {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, numero) else { return 0 };
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let n = size_of_val(&m) as u32;
        let _ = GetProcessMemoryInfo(p, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, n);
        let _ = CloseHandle(p);
        m.PrivateUsage as u64
    }
}

/// La nôtre écoute d'abord : si l'autorisation est refusée, tout redevient comme avant. À part.
pub fn remplacer(d: &Dossier) -> Rendu<String> {
    let dit = batteries::appliquer(d, &Choix::Recherche(true));
    if !Logos::lire(d).oui("Recherche") {
        return Err(dit);
    }
    // Remplacée une première fois à moitié : ce qui avait été noté reste vrai.
    let avant = if en_place(d) { d.lire(FICHIER)["Avant"].clone() } else { json!(pc::lire_nombre(REGLE, VALEUR).filter(|n| *n == 0)) };
    let fait = d.ecrire(FICHIER, &json!({ "Avant": avant, "Quand": maintenant() })).map_err(|e| e.to_string());
    if let Err(e) = fait.and_then(|_| crate::admin::demander("recherche", json!({ "Actif": false }), d, &mut |_| {}).map(|_| ())) {
        batteries::appliquer(d, &Choix::Recherche(false));
        if !coupee() {
            oublier(d);
        }
        return Err(e);
    }
    Ok(t("C'est fait. Redémarre le PC pour que Windows ferme la sienne."))
}
/// Celle de Windows d'abord : on ne reste jamais sans aucune des deux. À part.
pub fn reprendre(d: &Dossier) -> Rendu<String> {
    if en_place(d) || coupee() {
        crate::admin::demander("recherche", json!({ "Actif": true }), d, &mut |_| {})?;
    }
    let dit = rendre(d)?;
    Ok(if pc::a_blanc() || !coupee() { t("La recherche de Windows est remise. Elle reviendra au prochain redémarrage du PC.") } else { dit })
}
/// La partie qui ne demande pas d'autorisation, une fois la règle remise.
pub fn rendre(d: &Dossier) -> Rendu<String> {
    let dit = batteries::appliquer(d, &Choix::Recherche(false));
    if Logos::lire(d).oui("Recherche") {
        return Err(dit);
    }
    oublier(d);
    Ok(dit)
}
fn oublier(d: &Dossier) {
    let _ = std::fs::remove_file(d.donnee(FICHIER));
    let _ = std::fs::remove_file(d.donnee(FICHIER).with_extension("json.bak"));
}
/// Avec les droits : cette règle seulement. Déjà coupée avant, c'était par un autre dossier d'Opti Monor : la remettre comme avant laisserait le PC sans aucune recherche.
pub fn regler(d: &Dossier, actif: bool) -> Rendu<()> {
    if !actif {
        return pc::ecrire(REGLE, VALEUR, &Reg::Mot(1));
    }
    match d.lire(FICHIER)["Avant"].as_u64() {
        Some(0) => pc::ecrire(REGLE, VALEUR, &Reg::Mot(0)),
        _ => pc::enlever(REGLE, VALEUR),
    }
}
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("recherche", |v, d, _| regler(d, v["Actif"] == true).map(|_| Value::Null))];

/// La fenêtre, comme si on avait fait le raccourci. Elle peut y être déplacée : on lit la suite une fois refermée.
pub fn essayer() -> Rendu<Option<std::process::Child>> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    crate::donnees::effet("recherche ouverte", || std::process::Command::new(exe).args(["--recherche", "0"]).spawn().map(Some))
}

/// Ce qui va changer, avant de le faire.
pub fn question() -> Fiche {
    use crate::app::Action;
    use crate::onglets::{Bloc, Ligne};
    let l = |nom: &str, texte: &str| Ligne::nouvelle(t(nom), t(texte));
    let mut v = vec![
        l("Ce qu'elle trouve", "Tes applications, les réglages de Windows, tes fichiers, un calcul, et de quoi chercher sur le Web."),
        l("Ce qui s'arrête", "La recherche de Windows, dans le menu Démarrer et dans la barre des tâches. Celle de l'Explorateur de fichiers reste."),
        l("À savoir", "C'est le programme de l'icône d'Opti Monor qui écoute le menu Démarrer. Si tu le quittes, taper dans ce menu ne fait plus rien, jusqu'à ce que tu rouvres Opti Monor."),
    ];
    if pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "EditionID").starts_with("Core") {
        v.push(l("Ton Windows est une version Famille", "Microsoft ne promet ce réglage que pour les versions Pro et Entreprise. S'il n'a pas d'effet, coupe la ligne : rien d'autre n'aura changé."));
    }
    v.push(l("Pour revenir", "Coupe la même ligne, puis redémarre le PC : la recherche de Windows revient comme avant."));
    Fiche {
        titre: t("Remplacer la recherche de Windows ?"),
        texte: t("Celle de Windows ne s'ouvrira plus, et Windows ne pourra plus la relancer. Il te demandera l'autorisation, puis il faudra redémarrer le PC."),
        blocs: vec![Bloc::Lignes(v)],
        boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Remplacer"), true, Action::faire(crate::etat::Page::BarreTaches, "recherche remplacer", Value::Null))],
        ..Default::default()
    }
}
pub fn rate(e: &str) -> String {
    tf("Rien n'a changé : %1", &[&e])
}
/// Le site qui répond à « Chercher sur le Web ».
pub fn choisir_moteur(d: &Dossier, n: usize) -> Rendu<String> {
    let m = crate::chercheur::index::MOTEURS.get(n).ok_or("moteur inconnu")?;
    place::choix(d, "Moteur", Some(json!(n))).map_err(|e| e.to_string())?;
    Ok(tf("Sur le Web : %1.", &[&m.0]))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn memoire_de_la_famille() {
        let p = |n: u32, pere: u32, nom: &str| (n, pere, nom.to_string());
        let tous = [p(1, 0, "explorer.exe"), p(5, 1, "searchhost.exe"), p(6, 5, "msedgewebview2.exe"), p(7, 6, "msedgewebview2.exe"), p(8, 1, "msedgewebview2.exe"), p(9, 9, "x.exe")];
        assert_eq!(famille(&tous, "searchhost.exe"), [5, 6, 7]);
        assert!(famille(&tous, "absent.exe").is_empty());
        assert!(privee(std::process::id()) > 100_000 && privee(u32::MAX) == 0);
    }
    /// Sur ce PC, sans rien écrire.
    #[test]
    #[ignore]
    fn recherche_ici() {
        let d = Dossier(std::env::temp_dir().join("opti-recherche-rien"));
        println!("{:?}, {} Mo, explorateur {} avant {}", lire(&d), memoire() / 1_048_576, explorateur(), maintenant());
        assert!(explorateur() > 0 && explorateur() < maintenant());
    }
}
