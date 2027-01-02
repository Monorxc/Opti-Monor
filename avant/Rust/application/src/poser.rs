//! L'installateur : ce même programme, avec le paquet complet collé à la fin du fichier. Un double-clic retrouve l'Opti Monor déjà là et le met à jour sur place, ou l'installe s'il n'y en a pas.
//! L'échange est celui de remplacer.rs : profils, réglages et sauvegardes ne bougent pas, et tout revient au moindre problème.
use crate::donnees::{Dossier, PROGRAMME};
use crate::langue::{t, tf};
use crate::pc::{self, Reg, Rendu};
use crate::{compagnons, deballer, fenetre, liens, maj, remplacer, systeme};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{s, w, BOOL, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TEXTES: &[(&str, &str)] = &[
    ("Installer Opti Monor %1 ?", "Install Opti Monor %1?"),
    ("Mettre Opti Monor à jour ?", "Update Opti Monor?"),
    ("Réinstaller Opti Monor %1 ?", "Reinstall Opti Monor %1?"),
    ("Tu as la version %1, voici la %2.\n\nDossier : %3\n\nTes profils et tes réglages sont gardés. Opti Monor se ferme, se remplace et se rouvre ; la barre disparaît quelques secondes.", "You have version %1, this is %2.\n\nFolder: %3\n\nYour profiles and settings are kept. Opti Monor closes, is replaced and opens again; the bar disappears for a few seconds."),
    ("Tu as déjà cette version.\n\nDossier : %1\n\nLes fichiers abîmés ou manquants sont remis. Tes profils et tes réglages sont gardés.", "You already have this version.\n\nFolder: %1\n\nDamaged or missing files are put back. Your profiles and settings are kept."),
    ("Il ira dans ce dossier, avec un raccourci dans le menu Démarrer :\n%1\n\nTu as déjà Opti Monor ailleurs ? Choisis son dossier : il sera mis à jour, avec tes réglages.", "It will go in this folder, with a shortcut in the Start menu:\n%1\n\nDo you already have Opti Monor somewhere else? Choose its folder: it will be updated, with your settings."),
    ("Tu as déjà une version plus récente", "You already have a newer version"),
    ("Tu as la %1, ce fichier installe la %2. Rien n'a changé.\n\nDossier : %3", "You have %1, this file installs %2. Nothing has changed.\n\nFolder: %3"),
    ("Ce fichier est incomplet", "This file is incomplete"),
    ("L'installateur n'a pas été reçu en entier. Télécharge-le encore une fois. Rien n'a changé.", "The installer was not fully received. Download it again. Nothing has changed."),
    ("Opti Monor est bien dans ce dossier, mais il ne s'est pas ouvert : %1\n%2", "Opti Monor is in this folder, but it did not open: %1\n%2"),
    ("Réparer Opti Monor ?", "Repair Opti Monor?"),
    ("Réparer", "Repair"),
    ("Il manque l'application dans ce dossier, peut-être retirée par ton antivirus. Elle revient, en version %1.\n\nDossier : %2\n\nTes profils et tes réglages sont gardés.", "The app is missing from this folder, maybe removed by your antivirus. It is put back, in version %1.\n\nFolder: %2\n\nYour profiles and settings are kept."),
    ("Installer", "Install"),
    ("Réinstaller", "Reinstall"),
    ("Autre dossier...", "Other folder..."),
    ("Le dossier d'Opti Monor", "The Opti Monor folder"),
    ("Un instant...", "One moment..."),
    ("Opti Monor se ferme, puis la nouvelle version prend sa place. S'il te pose une question, réponds-lui. N'éteins pas le PC.", "Opti Monor closes, then the new version takes its place. If it asks you a question, answer it. Do not turn off the PC."),
    ("L'installation n'a pas marché", "The installation did not work"),
    ("%1\n\nRien n'a changé.", "%1\n\nNothing has changed."),
    ("Opti Monor est encore ouvert. Termine ce qu'il est en train de faire, ferme-le, puis recommence.", "Opti Monor is still open. Finish what it is doing, close it, then try again."),
    ("Ce dossier contient déjà autre chose. Choisis-en un vide.", "This folder already contains something else. Choose an empty one."),
    ("Ce dossier contient l'ancienne version 1.11. Choisis-en un autre : les deux peuvent rester côte à côte.", "This folder contains the old 1.11 version. Choose another one: both can stay side by side."),
];

/// Où l'installateur a mis Opti Monor, pour le retrouver la fois d'après.
const CLE: &str = "HKCU:\\Software\\Opti Monor";
const OU: &str = "Dossier";

// ----------------------------------------------------------------- Le paquet ------

/// Ce que ce fichier porte après le programme.
#[derive(Debug, PartialEq)]
enum Porte {
    /// Rien : l'application ordinaire.
    Rien,
    Paquet(Vec<u8>),
    /// Quelque chose, mais pas un paquet entier : un téléchargement coupé. Surtout ne pas s'ouvrir comme l'application, dans un dossier qui n'est pas le sien.
    Abime,
}
fn porte(f: &Path) -> Porte {
    let Some(mut f) = std::fs::File::open(f).ok() else { return Porte::Rien };
    let Some(fin) = fin_du_programme(&mut f) else { return Porte::Rien };
    if f.metadata().map_or(0, |m| m.len()) <= fin.0 || fin.1 == Some(fin.0) {
        return Porte::Rien;
    }
    let (fin, signature) = (fin.0, fin.1);
    let mut o = vec![];
    if f.seek(SeekFrom::Start(fin)).and_then(|_| f.read_to_end(&mut o)).is_err() {
        return Porte::Abime;
    }
    if let Some(s) = signature {
        // Signé, le paquet est entre le programme et la signature, avec quelques zéros pour l'aligner.
        o.truncate(s.saturating_sub(fin) as usize);
        for _ in 0..7 {
            if o.last() == Some(&0) && !deballer::entier(&o) {
                o.pop();
            }
        }
    }
    if !o.starts_with(b"PK\x03\x04") || !deballer::entier(&o) {
        return Porte::Abime;
    }
    Porte::Paquet(o)
}
/// Où s'arrête le programme lui-même, et où commence sa signature s'il en a une. Le reste a été ajouté.
fn fin_du_programme(f: &mut std::fs::File) -> Option<(u64, Option<u64>)> {
    let mut t = vec![];
    f.take(4096).read_to_end(&mut t).ok()?;
    let deux = |i: usize| t.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let quatre = |i: usize| t.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as u64);
    let pe = quatre(0x3c).filter(|_| t.starts_with(b"MZ"))? as usize;
    if !t.get(pe..)?.starts_with(b"PE\0\0") || deux(pe + 24)? != 0x20b {
        return None;
    }
    let (parties, options) = (deux(pe + 6)?, deux(pe + 20)?);
    let signature = quatre(pe + 24 + 144).filter(|n| *n > 0);
    let mut fin = 0;
    for n in 0..parties {
        let p = pe + 24 + options + n * 40;
        fin = fin.max(quatre(p + 16)? + quatre(p + 20)?);
    }
    Some((fin, signature))
}

// ------------------------------------------------------------------ Où il va ------

/// Opti Monor en Rust est ici. Son programme a pu être retiré par un antivirus : ses données et sa barre le disent encore.
fn la(d: &Path) -> bool {
    let reste = || d.join("Application\\Donnees").is_dir() && d.join("Application\\Lanceur\\Barre.exe").is_file() && !ancienne(d);
    d.is_absolute() && d == vrai(d) && d.join("Application").is_dir() && (d.join(PROGRAMME).is_file() || reste())
}
/// La version 1.11, à laquelle l'installateur ne touche jamais.
fn ancienne(d: &Path) -> bool {
    d.join(crate::donnees::ANCIEN).is_file() || d.join("ModeJeu.ps1").is_file()
}
/// Un programme resté ouvert pendant une mise à jour tourne depuis la version mise de côté, dans les données : le vrai dossier est au-dessus.
fn vrai(d: &Path) -> &Path {
    let est = |p: &Path, n: &str| p.file_name().is_some_and(|x| x.eq_ignore_ascii_case(n));
    d.ancestors().filter(|p| est(p, "Donnees") && p.parent().is_some_and(|x| est(x, "Application"))).last().and_then(|p| p.parent()?.parent()).unwrap_or(d)
}
/// Les fenêtres d'Opti Monor ouvertes, et leur programme.
fn fenetres() -> Vec<(HWND, Option<PathBuf>)> {
    let mut v = vec![];
    let mut f = None;
    // Dix au plus : une fenêtre fermée pendant la lecture ferait repartir du début.
    for _ in 0..10 {
        let Ok(x) = (unsafe { FindWindowExW(None, f, fenetre::CLASSE, None) }) else { break };
        let mut n = 0;
        unsafe { GetWindowThreadProcessId(x, Some(&mut n)) };
        v.push((x, systeme::Processus { numero: n, nom: String::new() }.chemin().map(PathBuf::from)));
        f = Some(x);
    }
    v
}
/// Celui qui sert déjà : ouvert, noté la dernière fois, lancé avec Windows, ou au bout d'un raccourci.
fn trouver() -> Option<PathBuf> {
    #[cfg(feature = "scenario")]
    if let Ok(d) = std::env::var("OPTI_ESSAI_ICI") {
        return Some(PathBuf::from(d)).filter(|d| la(d));
    }
    let ouvert = fenetres().into_iter().filter_map(|f| f.1?.parent().map(Path::to_path_buf));
    let batteries = compagnons::dossier_de(Path::new(crate::batteries::programme_de_windows().trim().trim_matches('"')));
    ouvert.chain(compagnons::dossiers_connus()).chain([PathBuf::from(pc::lire_texte(CLE, OU))]).chain(batteries).chain(liens::dossiers_connus()).chain(a_cote()).chain(d_habitude(1)).map(|d| vrai(&d).to_path_buf()).find(|d| la(d))
}
/// Là où est l'installateur, ou juste à côté : un ZIP déballé dans Téléchargements, jamais ouvert depuis.
fn a_cote() -> Vec<PathBuf> {
    let ici = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    ici.map_or(vec![], |d| vec![d.clone(), d.join("Opti Monor Rust"), d.join("Opti Monor")])
}
fn d_habitude(n: u32) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs").join(if n < 2 { "Opti Monor".into() } else { format!("Opti Monor ({n})") }))
}
/// Où en mettre un nouveau : jamais dans un dossier qui contient déjà quelque chose.
fn place_libre() -> Option<PathBuf> {
    (1..50).filter_map(d_habitude).find(|d| vide(d))
}
/// Le dossier que la personne montre : celui d'Opti Monor, un de ceux qu'il contient, ou un endroit où en mettre un nouveau.
fn montre(d: &Path) -> Rendu<PathBuf> {
    let d = vrai(d);
    if let Some(x) = d.ancestors().take(3).find(|x| la(x)).map(Path::to_path_buf).or_else(|| ["Opti Monor Rust", "Opti Monor"].iter().map(|n| d.join(n)).find(|x| la(x))) {
        return Ok(x);
    }
    if d.ancestors().take(4).any(ancienne) {
        return Err(t("Ce dossier contient l'ancienne version 1.11. Choisis-en un autre : les deux peuvent rester côte à côte."));
    }
    let x = if vide(d) { d.to_path_buf() } else { d.join("Opti Monor") };
    if vide(&x) { Ok(x) } else { Err(t("Ce dossier contient déjà autre chose. Choisis-en un vide.")) }
}
fn vide(d: &Path) -> bool {
    std::fs::read_dir(d).map_or(!d.exists(), |mut x| x.next().is_none())
}
/// « Retirer Opti Monor » : plus rien à retrouver.
pub fn oublier(d: &Dossier) {
    if pc::lire_texte(CLE, OU).eq_ignore_ascii_case(&d.0.display().to_string()) {
        let _ = pc::enlever(CLE, OU);
    }
}

// ------------------------------------------------------------------ Le travail ------

/// Demande aux fenêtres ouvertes de se fermer, comme un clic sur leur croix : elles finissent leur travail, ou posent leur question.
fn fermer(patience: Duration) -> Rendu<()> {
    let fin = Instant::now() + patience;
    let mut dit: Option<Instant> = None;
    while !fenetre::prendre_la_place() {
        // Un changement en cours la retient : elle est priée de nouveau, sans la harceler.
        if dit.is_none_or(|d| d.elapsed() > Duration::from_secs(15)) {
            for (f, _) in fenetres() {
                let _ = unsafe { PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            dit = Some(Instant::now());
        }
        if Instant::now() > fin {
            return Err(t("Opti Monor est encore ouvert. Termine ce qu'il est en train de faire, ferme-le, puis recommence."));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}
/// Ce qui n'a pas marché, tel qu'il faut le dire.
struct Rate {
    message: String,
    /// Tout est resté, ou revenu, comme avant.
    intact: bool,
    /// Le programme qui était ouvert, à rouvrir.
    rouvrir: Option<PathBuf>,
}
fn poser(zip: &[u8], ou: &Path) -> std::result::Result<(), Rate> {
    let d = Dossier(ou.to_path_buf());
    let ouvert = fenetres().into_iter().find_map(|f| f.1);
    // Pas encore fermée : elle est toujours là, rien à rouvrir.
    fermer(Duration::from_secs(300)).map_err(|message| Rate { message, intact: true, rouvrir: None })?;
    let rate = |message, intact| Rate { message, intact, rouvrir: ouvert.clone() };
    if !la(ou) {
        neuf(zip, ou).map_err(|e| rate(e, true))?;
        if !cfg!(feature = "scenario") {
            // Sans son raccourci, il s'ouvre quand même : rien à défaire pour ça.
            let _ = liens::regler(liens::Place::Demarrer, &d, true);
        }
        noter(ou);
        return remplacer::ouvrir_la_nouvelle(&ou.join(PROGRAMME), Duration::from_secs(20)).map_err(|e| rate(tf("Opti Monor est bien dans ce dossier, mais il ne s'est pas ouvert : %1\n%2", &[&e, &ou.display()]), false));
    }
    let r = remplacer::reparer_ici(&d).and_then(|_| remplacer::installer_ici(&d, zip, &maj::version_ici()));
    let (message, intact) = match r {
        Ok(true) => {
            noter(ou);
            return Ok(());
        }
        Ok(false) => remplacer::bilan(&d).map(|b| (b.message, !b.incomplet)).unwrap_or_default(),
        Err(e) => (e, true),
    };
    let _ = std::fs::remove_dir_all(d.donnee("maj"));
    let mut r = rate(message, intact);
    // « Ouvrir Windows sans l'Explorateur » a été éteint pour l'échange : c'est Opti Monor qui le rallume, il s'ouvre même s'il était fermé.
    r.rouvrir = r.rouvrir.or_else(|| remplacer::depart_note(&d).map(|_| ou.join(PROGRAMME)));
    Err(r)
}
fn noter(ou: &Path) {
    if !cfg!(feature = "scenario") {
        let _ = pc::ecrire(CLE, OU, &Reg::Texte(ou.display().to_string()));
    }
}
/// Déballé à côté, puis mis à sa place d'un coup : jamais un dossier à moitié rempli.
fn neuf(zip: &[u8], ou: &Path) -> Rendu<()> {
    let dit = |e: std::io::Error| e.to_string();
    let a_cote = ou.with_file_name(format!("Opti Monor.{}.neuf", std::process::id()));
    let r = (|| {
        std::fs::create_dir_all(&a_cote).map_err(dit)?;
        let f = a_cote.join("paquet.zip");
        std::fs::write(&f, zip).map_err(dit)?;
        let v = deballer::deballer(&f, &a_cote.join("x"))?;
        std::thread::sleep(Duration::from_millis(1500)); // le temps qu'un antivirus retire un fichier
        let manque = v.iter().map(|f| a_cote.join("x").join(f)).find(|f| !f.is_file());
        let racine = v.iter().find(|f| f.file_name().is_some_and(|n| n == PROGRAMME)).and_then(|f| f.parent()).map(|p| a_cote.join("x").join(p)).filter(|p| la(p));
        match (manque, racine) {
            (Some(f), _) => Err(tf("%1 a été retiré, sans doute par ton antivirus", &[&f.file_name().unwrap_or_default().to_string_lossy()])),
            (_, None) => Err(t("le fichier reçu est incomplet")),
            (None, Some(x)) => {
                if ou.exists() {
                    std::fs::remove_dir(ou).map_err(dit)?; // vide : sinon, Windows refuse
                }
                std::fs::create_dir_all(ou.parent().unwrap_or(ou)).and_then(|_| remplacer::patient(20, 250, || std::fs::rename(&x, ou))).map_err(dit)
            }
        }
    })();
    let _ = std::fs::remove_dir_all(&a_cote);
    r
}

// ----------------------------------------------------------------- La fenêtre ------

/// La boîte de dialogue moderne de Windows. Elle demande ses propres composants : le manifeste n°2, pour elle seule.
type Montrer = unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;
fn montrer() -> Option<Montrer> {
    use windows::Win32::System::ApplicationInstallationAndServicing::{ActivateActCtx, CreateActCtxW, ACTCTXW};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    unsafe {
        let exe = HSTRING::from(std::env::current_exe().ok()?.as_os_str());
        // 8 : le nom de la ressource est donné.
        let a = ACTCTXW { cbSize: size_of::<ACTCTXW>() as u32, dwFlags: 8, lpSource: PCWSTR(exe.as_ptr()), lpResourceName: PCWSTR(2 as _), ..Default::default() };
        let h = CreateActCtxW(&a).ok()?;
        let mut reste = 0;
        ActivateActCtx(Some(h), &mut reste).ok()?;
        let m = LoadLibraryW(w!("comctl32.dll")).ok()?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Montrer>(GetProcAddress(m, s!("TaskDialogIndirect"))?))
    }
}
const OUI: i32 = 100;
const AILLEURS: i32 = 101;
const ANNULER: i32 = 2;
fn boite(titre: &str, texte: &str, boutons: &[(i32, String)], occupe: Option<&std::sync::atomic::AtomicBool>) -> i32 {
    #[cfg(feature = "scenario")]
    {
        println!("[{titre}] {} {}", texte.replace('\n', " / "), boutons.iter().map(|b| format!("<{}>", b.1)).collect::<String>());
        if let Ok(r) = std::env::var("OPTI_ESSAI_REPONSE") {
            while occupe.is_some_and(|o| o.load(std::sync::atomic::Ordering::Acquire)) {
                std::thread::sleep(Duration::from_millis(50));
            }
            return if r == "non" { ANNULER } else { boutons.first().map_or(ANNULER, |b| b.0) };
        }
    }
    let (nom, titre, texte) = (HSTRING::from("Opti Monor"), HSTRING::from(titre), HSTRING::from(texte));
    let noms: Vec<HSTRING> = boutons.iter().map(|b| HSTRING::from(b.1.as_str())).collect();
    let b: Vec<TASKDIALOG_BUTTON> = boutons.iter().zip(&noms).map(|(b, n)| TASKDIALOG_BUTTON { nButtonID: b.0, pszButtonText: PCWSTR(n.as_ptr()) }).collect();
    let icone = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None) }.unwrap_or_default();
    let mut c = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: icone.into(),
        dwFlags: TDF_SIZE_TO_CONTENT | if occupe.is_some() { TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER } else { TDF_ALLOW_DIALOG_CANCELLATION },
        dwCommonButtons: if occupe.is_some() { TDCBF_CANCEL_BUTTON } else { Default::default() },
        pszWindowTitle: PCWSTR(nom.as_ptr()),
        pszMainInstruction: PCWSTR(titre.as_ptr()),
        pszContent: PCWSTR(texte.as_ptr()),
        cButtons: b.len() as u32,
        pButtons: b.as_ptr(),
        pfCallback: Some(suivre),
        lpCallbackData: occupe.map_or(0, |o| o as *const _ as isize),
        ..Default::default()
    };
    c.Anonymous1.pszMainIcon = PCWSTR(1 as _);
    let mut r = ANNULER;
    match montrer() {
        Some(f) if unsafe { f(&c, &mut r, std::ptr::null_mut(), std::ptr::null_mut()) }.is_ok() => r,
        // Sans elle, la boîte ordinaire.
        _ if occupe.is_some() => {
            while occupe.is_some_and(|o| o.load(std::sync::atomic::Ordering::Acquire)) {
                std::thread::sleep(Duration::from_millis(50));
            }
            ANNULER
        }
        _ => {
            let dit = HSTRING::from(format!("{titre}\n\n{texte}"));
            let genre = if boutons.iter().any(|b| b.0 == OUI) { MB_OKCANCEL } else { MB_OK };
            if unsafe { MessageBoxW(None, &dit, &nom, genre) } == IDOK && genre == MB_OKCANCEL { OUI } else { ANNULER }
        }
    }
}
/// Pendant le travail : rien ne la ferme. Il est fini : elle s'en va seule.
unsafe extern "system" fn suivre(f: HWND, quoi: TASKDIALOG_NOTIFICATIONS, _: WPARAM, _: LPARAM, d: isize) -> HRESULT {
    use windows::Win32::Foundation::{S_FALSE, S_OK};
    let Some(occupe) = (d as *const std::sync::atomic::AtomicBool).as_ref() else { return S_OK };
    let occupe = occupe.load(std::sync::atomic::Ordering::Acquire);
    let dire = |m: TASKDIALOG_MESSAGES, a: usize, b: isize| _ = SendMessageW(f, m.0 as u32, Some(WPARAM(a)), Some(LPARAM(b)));
    match quoi {
        TDN_CREATED => {
            dire(TDM_SET_PROGRESS_BAR_MARQUEE, 1, 0);
            dire(TDM_ENABLE_BUTTON, ANNULER as usize, 0);
        }
        TDN_TIMER if !occupe => {
            dire(TDM_ENABLE_BUTTON, ANNULER as usize, 1);
            dire(TDM_CLICK_BUTTON, ANNULER as usize, 0);
        }
        TDN_BUTTON_CLICKED if occupe => return S_FALSE,
        _ => {}
    }
    S_OK
}
/// Vrai : ce programme est l'installateur, et il a fini.
pub fn executer() -> bool {
    let porte = std::env::current_exe().map_or(Porte::Rien, |e| porte(&e));
    if porte == Porte::Rien {
        return false;
    }
    crate::langue::charger_sans_dossier(&if let Porte::Paquet(z) = &porte { deballer::un(z, "Langues/en.tsv") } else { None }.unwrap_or_default());
    let fermer = || vec![(ANNULER, t("Fermer"))];
    let Porte::Paquet(zip) = porte else {
        boite(&t("Ce fichier est incomplet"), &t("L'installateur n'a pas été reçu en entier. Télécharge-le encore une fois. Rien n'a changé."), &fermer(), None);
        return true;
    };
    let mut ou = trouver();
    loop {
        let neuve = maj::version_ici();
        let cible = ou.clone().or_else(place_libre).unwrap_or_default();
        let deja = ou.as_deref().filter(|d| la(d)).map(|d| remplacer::version_de(&d.join(PROGRAMME)));
        let chemin = cible.display().to_string();
        let (titre, texte, oui) = match &deja {
            None => (tf("Installer Opti Monor %1 ?", &[&neuve]), tf("Il ira dans ce dossier, avec un raccourci dans le menu Démarrer :\n%1\n\nTu as déjà Opti Monor ailleurs ? Choisis son dossier : il sera mis à jour, avec tes réglages.", &[&chemin]), Some(t("Installer"))),
            Some(v) if maj::plus_recent(v, &neuve) == Some(true) => (t("Tu as déjà une version plus récente"), tf("Tu as la %1, ce fichier installe la %2. Rien n'a changé.\n\nDossier : %3", &[v, &neuve, &chemin]), None),
            Some(v) if v.is_empty() => (t("Réparer Opti Monor ?"), tf("Il manque l'application dans ce dossier, peut-être retirée par ton antivirus. Elle revient, en version %1.\n\nDossier : %2\n\nTes profils et tes réglages sont gardés.", &[&neuve, &chemin]), Some(t("Réparer"))),
            Some(v) if *v == neuve => (tf("Réinstaller Opti Monor %1 ?", &[&neuve]), tf("Tu as déjà cette version.\n\nDossier : %1\n\nLes fichiers abîmés ou manquants sont remis. Tes profils et tes réglages sont gardés.", &[&chemin]), Some(t("Réinstaller"))),
            Some(v) => (t("Mettre Opti Monor à jour ?"), tf("Tu as la version %1, voici la %2.\n\nDossier : %3\n\nTes profils et tes réglages sont gardés. Opti Monor se ferme, se remplace et se rouvre ; la barre disparaît quelques secondes.", &[v, &neuve, &chemin]), Some(t("Mettre à jour"))),
        };
        let mut boutons: Vec<(i32, String)> = oui.into_iter().map(|o| (OUI, o)).collect();
        boutons.extend([(AILLEURS, t("Autre dossier...")), (ANNULER, t("Annuler"))]);
        match boite(&titre, &texte, &boutons, None) {
            OUI => {}
            AILLEURS => {
                // Dans un fil neuf : celui-ci a déjà parlé aux tâches de Windows, et cette fenêtre-là demande un autre mode.
                match std::thread::spawn(|| systeme::choisir_dossier(0, &t("Le dossier d'Opti Monor"))).join().ok().flatten().map(|d| montre(Path::new(&d))) {
                    Some(Ok(d)) => ou = Some(d),
                    Some(Err(e)) => _ = boite(&t("Autre dossier..."), &e, &fermer(), None),
                    None => {}
                }
                continue;
            }
            _ => return true,
        }
        let occupe = std::sync::atomic::AtomicBool::new(true);
        let r = std::thread::scope(|s| {
            let travail = s.spawn(|| {
                let r = std::panic::catch_unwind(|| poser(&zip, &cible)).unwrap_or_else(|_| Err(Rate { message: t("Windows n'a pas répondu."), intact: false, rouvrir: None }));
                occupe.store(false, std::sync::atomic::Ordering::Release);
                r
            });
            boite(&t("Un instant..."), &t("Opti Monor se ferme, puis la nouvelle version prend sa place. S'il te pose une question, réponds-lui. N'éteins pas le PC."), &[], Some(&occupe));
            travail.join()
        });
        if let Ok(Err(e)) = r {
            // Le verrou est rendu : Opti Monor peut s'ouvrir pendant que ce message est lu.
            fenetre::rendre_la_place();
            if let Some(exe) = e.rouvrir.filter(|x| x.is_file()) {
                let _ = std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(&cible)).spawn();
            }
            let message = crate::langue::lire(&e.message);
            boite(&t("L'installation n'a pas marché"), &if e.intact { tf("%1\n\nRien n'a changé.", &[&message]) } else { message }, &fermer(), None);
        }
        return true;
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn base(nom: &str) -> PathBuf {
        let b = std::env::temp_dir().join(format!("OptiMonorPoser-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        std::fs::create_dir_all(&b).unwrap();
        b
    }
    fn zip() -> Vec<u8> {
        deballer::emballer(&[("Opti Monor Rust/OptiMonorRust.exe", b"neuf"), ("Opti Monor Rust/Application/Applis.psd1", b"liste")])
    }
    #[test]
    fn seulement_un_programme_qui_porte_un_paquet() {
        let b = base("paquet");
        let moi = std::env::current_exe().unwrap();
        assert_eq!(porte(&moi), Porte::Rien);
        assert_eq!(porte(&b.join("absent.exe")), Porte::Rien);
        let (f, programme) = (b.join("x.exe"), std::fs::read(&moi).unwrap());
        let avec = |suite: &[u8]| {
            std::fs::write(&f, [&programme, suite].concat()).unwrap();
            porte(&f)
        };
        assert_eq!(avec(&zip()), Porte::Paquet(zip()));
        // « git archive » écrit le numéro de la version à la fin du paquet : le premier installateur ne s'y est pas reconnu.
        let mut signe = zip();
        let n = signe.len();
        signe[n - 2] = 40;
        signe.extend([b'a'; 40]);
        assert_eq!(avec(&signe), Porte::Paquet(signe.clone()));
        // Coupé, à n'importe quel endroit : jamais l'application ordinaire.
        for l in [1, 10, n / 2, n - 1, n, n + 39] {
            assert_eq!(avec(&signe[..l]), Porte::Abime, "{l}");
        }
        // Signé plus tard : la signature se met après le paquet, et le programme dit où elle commence.
        let pe = u32::from_le_bytes(programme[0x3c..0x40].try_into().unwrap()) as usize + 24 + 144;
        let signer = |suite: &[u8]| {
            let mut o = [&programme, suite].concat();
            o.resize(o.len().div_ceil(8) * 8, 0);
            let ou = o.len() as u32;
            o[pe..pe + 4].copy_from_slice(&ou.to_le_bytes());
            o[pe + 4..pe + 8].copy_from_slice(&64u32.to_le_bytes());
            o.extend([5; 64]);
            std::fs::write(&f, o).unwrap();
            porte(&f)
        };
        assert_eq!(signer(&signe), Porte::Paquet(signe.clone()));
        assert_eq!(signer(&[]), Porte::Rien);
        let _ = std::fs::remove_dir_all(b);
    }
    #[test]
    fn ni_la_version_mise_de_cote_ni_le_dossier_courant() {
        let b = base("vrai");
        let d = b.join("Opti");
        neuf(&zip(), &d).unwrap();
        let cote = d.join("Application\\Donnees\\version-precedente");
        std::fs::create_dir_all(cote.join("Application")).unwrap();
        std::fs::write(cote.join(PROGRAMME), "x").unwrap();
        assert!(la(&d) && !la(&cote) && !la(Path::new("")) && !la(Path::new("Opti")));
        assert_eq!(montre(&cote).unwrap(), d);
        // Le programme retiré par un antivirus : le dossier est toujours le bon. Celui de la 1.11, jamais.
        std::fs::remove_file(d.join(PROGRAMME)).unwrap();
        assert!(!la(&d));
        std::fs::create_dir_all(d.join("Application\\Lanceur")).unwrap();
        std::fs::write(d.join("Application\\Lanceur\\Barre.exe"), "x").unwrap();
        assert!(la(&d));
        std::fs::write(d.join("ModeJeu.ps1"), "x").unwrap();
        assert!(!la(&d) && montre(&d.join("Application")).is_err());
        let _ = std::fs::remove_dir_all(b);
    }
    #[test]
    fn premiere_installation() {
        let b = base("neuf");
        let ou = b.join("Programs\\Opti Monor");
        std::fs::create_dir_all(ou.parent().unwrap()).unwrap();
        neuf(&zip(), &ou).unwrap();
        assert!(la(&ou) && std::fs::read_dir(ou.parent().unwrap()).unwrap().count() == 1);
        // Un paquet abîmé ne laisse rien.
        let autre = b.join("Programs\\Autre");
        assert!(neuf(b"PK rien", &autre).is_err() && !autre.exists());
        let _ = std::fs::remove_dir_all(b);
    }
    #[test]
    fn dossier_montre() {
        crate::langue::forcer(None);
        let b = base("montre");
        let d = b.join("Opti Monor Rust");
        neuf(&zip(), &d).unwrap();
        for x in [d.clone(), d.join("Application"), b.clone()] {
            assert_eq!(montre(&x).unwrap(), d);
        }
        let v = b.join("vide");
        std::fs::create_dir_all(&v).unwrap();
        assert_eq!(montre(&v).unwrap(), v);
        std::fs::write(v.join("a.txt"), "à moi").unwrap();
        assert_eq!(montre(&v).unwrap(), v.join("Opti Monor"));
        std::fs::create_dir_all(v.join("Opti Monor\\x")).unwrap();
        assert!(montre(&v).is_err());
        std::fs::write(v.join(crate::donnees::ANCIEN), "x").unwrap();
        assert!(montre(&v).is_err());
        let _ = std::fs::remove_dir_all(b);
    }
    #[test]
    fn dossier_d_un_programme() {
        assert_eq!(compagnons::dossier_de(Path::new("D:\\Jeux\\Opti\\Application\\Lanceur\\Barre.exe")), Some(PathBuf::from("D:\\Jeux\\Opti")));
        assert_eq!(compagnons::dossier_de(Path::new("D:\\Melangeur\\Melangeur.exe")), None);
    }
}
