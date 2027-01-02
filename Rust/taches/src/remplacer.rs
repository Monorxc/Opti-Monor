//! Prendre la place du Gestionnaire de Windows, et la rendre. Comme Process Explorer de Microsoft : la valeur `Debugger` de `Image File Execution Options\taskmgr.exe`. Le fichier de Windows n'est jamais touché.
//!
//! Windows appelle alors `Taches-relais.exe`, copié avec `Taches.exe` dans « Program Files » : ils y restent si Opti Monor est déplacé ou effacé, et seul un administrateur peut les changer. C'est important : Windows les ouvre parfois avec ses droits.
use crate::langue::mot;
use crate::registre as reg;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::Debug::{DebugActiveProcessStop, DebugSetProcessKillOnExit};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, IsWindow, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_NULL};

/// La classe de la fenêtre principale. Ici pour que le relais la connaisse aussi.
pub const CLASSE: PCWSTR = if cfg!(feature = "scenario") { w!("OptiMonorTachesEssai") } else { w!("OptiMonorTaches") };
const CLE: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";
const VALEUR: &str = "Debugger";
/// Ce qu'il y avait avant nous, s'il y avait quelque chose.
const AVANT: &str = "OptiMonorAvant";
/// La clé n'existait pas : elle s'en va avec nous.
const NEUVE: &str = "OptiMonorCle";
pub const RELAIS: &str = "Taches-relais.exe";
pub const TACHES: &str = "Taches.exe";
/// Après ce mot, dans la ligne de commande : ce que Windows ajoute.
pub const FIN: &str = "--";

#[derive(Clone, Debug, PartialEq)]
pub enum Etat {
    Nous,
    /// La place est à nous, mais un des deux fichiers manque.
    Abime,
    Windows,
    /// Un autre programme, et son fichier est bien là.
    Autre(String),
}
/// Ce qui a empêché le remplacement. Le code de fin de `--installer` est 10 plus sa place ici.
pub const RATES: [&str; 7] = [
    mot("Un autre programme tient déjà la place du Gestionnaire de Windows : son réglage n'est pas touché."),
    mot("Windows n'a pas dit où ranger les programmes."),
    mot("La copie dans « Program Files » n'a pas réussi : rien n'a changé."),
    mot("Le programme copié ne s'ouvre pas : un antivirus l'a sans doute arrêté. Rien n'a changé."),
    mot("Windows n'a pas laissé écrire son réglage : il faut les droits d'administrateur."),
    mot("Windows n'a pas laissé effacer le réglage : il faut les droits d'administrateur."),
    mot("Le gestionnaire installé ne s'ouvre plus : un antivirus l'a sans doute arrêté. Celui de Windows a repris sa place."),
];
pub fn phrase(code: u32) -> &'static str {
    RATES.get((code as usize).wrapping_sub(10)).copied().unwrap_or(RATES[4])
}
type Fait = std::result::Result<(), u32>;
/// Là où vivent les deux fichiers. Demandé à Windows, pas aux variables : la personne peut les changer, et ceci s'écrit avec les droits d'administrateur.
pub fn dossier() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Some(PathBuf::from(s.ok()?).join("Opti Monor").join("Gestionnaire"))
    }
}
/// Le programme d'une valeur `Debugger`.
fn programme(v: &str) -> PathBuf {
    let v = v.trim();
    match v.strip_prefix('"').and_then(|r| r.split_once('"')) {
        Some((p, _)) => p.into(),
        None => {
            let f = v.to_lowercase().find(".exe").map_or(v.len(), |i| i + 4);
            v[..f].into()
        }
    }
}
fn a_nous(p: &Path) -> bool {
    dossier().is_some_and(|d| p.to_string_lossy().eq_ignore_ascii_case(&d.join(RELAIS).to_string_lossy()))
}
/// Un nom sans dossier (« ntsd ») est cherché par Windows : dans le doute, il est là.
fn est_la(p: &Path) -> bool {
    !p.is_absolute() || p.is_file()
}
fn juger(v: Option<&str>, entiers: bool) -> Etat {
    match v.map(str::trim).filter(|v| !v.is_empty()).map(programme) {
        None => Etat::Windows,
        Some(p) if a_nous(&p) => if entiers { Etat::Nous } else { Etat::Abime },
        Some(p) => Etat::Autre(p.display().to_string()),
    }
}
pub fn etat() -> Etat {
    let entiers = dossier().is_some_and(|d| d.join(RELAIS).is_file() && d.join(TACHES).is_file());
    juger(reg::texte(HKEY_LOCAL_MACHINE, CLE, VALEUR).as_deref(), entiers)
}
/// La version écrite dans un programme (« FileVersion »).
pub fn version(f: &Path) -> Option<[u32; 4]> {
    use windows::Win32::Storage::FileSystem::*;
    let f = HSTRING::from(f.as_os_str());
    unsafe {
        let n = GetFileVersionInfoSizeW(&f, None);
        let mut v = vec![0u8; n as usize];
        GetFileVersionInfoW(&f, None, n, v.as_mut_ptr() as _).ok()?;
        let (mut p, mut l) = (std::ptr::null_mut(), 0);
        if n == 0 || !VerQueryValueW(v.as_ptr() as _, w!("\\"), &mut p, &mut l).as_bool() {
            return None;
        }
        let i = &*(p as *const VS_FIXEDFILEINFO);
        Some([i.dwFileVersionMS >> 16, i.dwFileVersionMS & 0xffff, i.dwFileVersionLS >> 16, i.dwFileVersionLS & 0xffff])
    }
}
/// Les programmes de `de` sont-ils plus récents que ceux de `que` ? Il en faut au moins un plus récent, et aucun plus ancien.
fn plus_recents(de: &Path, que: &Path, version: &dyn Fn(&Path) -> Option<[u32; 4]>) -> bool {
    let mut oui = false;
    for n in [RELAIS, TACHES] {
        let Some(a) = version(&de.join(n)) else { return false };
        match version(&que.join(n)) {
            Some(b) if a < b => return false,
            Some(b) => oui |= a > b,
            None => oui = true,
        }
    }
    oui
}
/// Ceux d'à côté sont-ils d'une version plus récente que ceux de Program Files ?
pub fn nouvelle_version(source: &Path) -> bool {
    dossier().is_some_and(|d| plus_recents(source, &d, &version))
}
/// La ligne que Windows appellera. `chez` : le dossier d'Opti Monor, pour la langue et les réglages.
fn ligne(relais: &Path, chez: &Path) -> String {
    format!("\"{}\" --chez \"{}\" {FIN}", relais.display(), chez.display().to_string().trim_end_matches('\\'))
}
/// D'où viennent les deux fichiers : à côté de ce programme, ou chez Opti Monor quand ce programme est déjà celui de Program Files.
pub fn source(ici: &Path, chez: &Path) -> PathBuf {
    let range = dossier().is_some_and(|d| d.to_string_lossy().eq_ignore_ascii_case(&ici.to_string_lossy()));
    if range && [RELAIS, TACHES].iter().all(|n| chez.join(n).is_file()) { chez.into() } else { ici.into() }
}
/// Avec les droits d'administrateur. `source` : le dossier des deux fichiers à copier.
pub fn prendre(source: &Path, chez: &Path) -> Fait {
    let ici = etat();
    let mut avant = None;
    if let Etat::Autre(p) = &ici {
        if est_la(Path::new(p)) {
            return Err(10);
        }
        // Celui qui tenait la place a été effacé : plus rien ne s'ouvrait. Sa valeur est gardée.
        avant = reg::texte(HKEY_LOCAL_MACHINE, CLE, VALEUR);
    }
    let d = dossier().ok_or(11u32)?;
    // Une copie plus récente que ce qu'il y a à côté reste : seule la ligne est redite (Opti Monor déplacé).
    let garder = ici == Etat::Nous && plus_recents(&d, source, &version);
    if let Err(c) = copier(if garder { &d } else { source }, &d, &se_lance) {
        // Rien de neuf à copier, et le relais en place ne s'ouvre plus : Ctrl + Maj + Échap n'ouvrirait rien.
        if c == 13 && meme_dossier(source, &d) && matches!(ici, Etat::Nous | Etat::Abime) && !se_lance(&d.join(RELAIS)) {
            rendre()?;
            return Err(16);
        }
        return Err(c);
    }
    let ecrire = || -> Result<()> {
        if reg::ouvrir(HKEY_LOCAL_MACHINE, CLE, KEY_READ).is_none() {
            reg::ecrire(HKEY_LOCAL_MACHINE, CLE, NEUVE, REG_DWORD, &1u32.to_le_bytes())?;
        }
        if let Some(a) = &avant {
            reg::ecrire_texte(HKEY_LOCAL_MACHINE, CLE, AVANT, a)?;
        }
        reg::ecrire_texte(HKEY_LOCAL_MACHINE, CLE, VALEUR, &ligne(&d.join(RELAIS), chez))
    };
    if ecrire().is_err() || etat() != Etat::Nous {
        let _ = rendre();
        return Err(14);
    }
    Ok(())
}
/// Un antivirus les arrête parfois dès le premier lancement : mieux vaut le savoir avant.
fn se_lance(p: &Path) -> bool {
    std::process::Command::new(p).arg("--present").status().is_ok_and(|s| s.code() == Some(0))
}
fn meme_dossier(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}
/// Lu, et tenu : tant qu'il est ouvert, personne ne peut l'écrire, le renommer ni l'effacer.
fn tenir(p: &Path) -> std::io::Result<(std::fs::File, Vec<u8>)> {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().read(true).share_mode(windows::Win32::Storage::FileSystem::FILE_SHARE_READ.0).open(p)?;
    let mut o = vec![];
    f.read_to_end(&mut o)?;
    Ok((f, o))
}
/// Les deux neufs sont écrits à côté et essayés (`marche`) avant de toucher aux anciens : au moindre raté, les anciens restent.
fn copier(source: &Path, d: &Path, marche: &dyn Fn(&Path) -> bool) -> Fait {
    const RATE: u32 = 12;
    let noms = [RELAIS, TACHES];
    if meme_dossier(source, d) {
        return if noms.iter().all(|n| marche(&d.join(n))) { Ok(()) } else { Err(13) };
    }
    // Les dossiers d'à côté peuvent être écrits sans droits : ce qui a été lu est ce qui est écrit, et rien ne change pendant ce temps.
    let lus = [tenir(&source.join(RELAIS)).map_err(|_| RATE)?, tenir(&source.join(TACHES)).map_err(|_| RATE)?];
    let existait = d.is_dir();
    let neufs = noms.map(|n| d.join(format!("{n}.neuf")));
    let essayer = || -> Fait {
        std::fs::create_dir_all(d).map_err(|_| RATE)?;
        for (neuf, lu) in neufs.iter().zip(&lus) {
            std::fs::write(neuf, &lu.1).map_err(|_| RATE)?;
        }
        if neufs.iter().all(|n| marche(n)) { Ok(()) } else { Err(13) }
    };
    let echanger = || -> Fait {
        let mut faits: Vec<(PathBuf, Option<PathBuf>)> = vec![];
        for (n, neuf) in noms.iter().zip(&neufs) {
            let place = d.join(n);
            faits.push((place.clone(), mettre_de_cote(&place)));
            if std::fs::rename(neuf, &place).is_err() {
                // Les deux vont ensemble : tous les anciens reviennent.
                for (place, vieux) in faits.iter().rev() {
                    if let Some(v) = vieux {
                        mettre_de_cote(place);
                        let _ = std::fs::rename(v, place);
                    }
                }
                return Err(RATE);
            }
        }
        Ok(())
    };
    let r = essayer().and_then(|()| echanger());
    if r.is_err() {
        neufs.iter().for_each(|n| drop(std::fs::remove_file(n)));
        // Les dossiers créés pour rien, s'ils sont vides.
        if !existait {
            let _ = std::fs::remove_dir(d).and_then(|()| d.parent().map_or(Ok(()), std::fs::remove_dir));
        }
    }
    balayer(d);
    r
}
/// Un programme ouvert ne s'efface pas, mais se renomme. Le nouveau nom ne sert qu'une fois : ce que Windows effacera au prochain démarrage n'est jamais un fichier remis en place depuis.
fn mettre_de_cote(p: &Path) -> Option<PathBuf> {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros());
    let v = p.with_extension(format!("{t}.vieux"));
    std::fs::rename(p, &v).ok()?;
    Some(v)
}
/// Efface les anciens, tout de suite ou au prochain démarrage de Windows.
fn balayer(d: &Path) {
    use windows::Win32::Storage::FileSystem::*;
    for f in std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()) {
        if f.extension().is_some_and(|e| e == "vieux") && std::fs::remove_file(&f).is_err() {
            let _ = unsafe { MoveFileExW(&HSTRING::from(f.as_os_str()), None, MOVEFILE_DELAY_UNTIL_REBOOT) };
        }
    }
}
/// Le dossier des deux programmes, puis « Opti Monor », seulement vides. Encore pleins à cause d'un programme ouvert : `plus_tard`, dans cet ordre.
fn enlever_les_dossiers(d: &Path, plus_tard: &dyn Fn(&Path)) {
    if std::fs::remove_dir(d).is_err() {
        plus_tard(d);
    }
    if let Some(p) = d.parent() {
        if std::fs::remove_dir(p).is_err() && d.exists() {
            plus_tard(p);
        }
    }
}
/// Avec les droits d'administrateur. Rend la place à Windows, ou à celui d'avant s'il est revenu. Celle d'un autre n'est pas touchée.
pub fn rendre() -> Fait {
    const RATE: u32 = 15;
    if matches!(etat(), Etat::Nous | Etat::Abime) {
        let avant = reg::texte(HKEY_LOCAL_MACHINE, CLE, AVANT).filter(|a| est_la(&programme(a)));
        match avant {
            Some(a) => reg::ecrire_texte(HKEY_LOCAL_MACHINE, CLE, VALEUR, &a),
            None => reg::effacer(HKEY_LOCAL_MACHINE, CLE, VALEUR),
        }.map_err(|_| RATE)?;
    }
    let neuve = reg::nombre(HKEY_LOCAL_MACHINE, CLE, NEUVE) == Some(1);
    for n in [AVANT, NEUVE] {
        reg::effacer(HKEY_LOCAL_MACHINE, CLE, n).map_err(|_| RATE)?;
    }
    if neuve && reg::noms(HKEY_LOCAL_MACHINE, CLE, false).is_empty() && reg::noms(HKEY_LOCAL_MACHINE, CLE, true).is_empty() {
        let _ = unsafe { RegDeleteKeyW(HKEY_LOCAL_MACHINE, &HSTRING::from(CLE)) };
    }
    if let Some(d) = dossier() {
        for n in [RELAIS, TACHES] {
            let _ = std::fs::remove_file(d.join(format!("{n}.neuf")));
            // Encore ouvert (c'est peut-être lui qui demande) : il part au prochain démarrage.
            mettre_de_cote(&d.join(n));
        }
        balayer(&d);
        enlever_les_dossiers(&d, &|v| {
            use windows::Win32::Storage::FileSystem::*;
            // Au prochain démarrage, sauf si le remplacement a été remis d'ici là : Windows n'efface pas un dossier plein.
            let _ = unsafe { MoveFileExW(&HSTRING::from(v.as_os_str()), None, MOVEFILE_DELAY_UNTIL_REBOOT) };
        });
    }
    Ok(())
}
/// Ouvre celui de Windows, même quand sa place est prise, d'abord comme d'habitude : avec ses droits. La question de Windows est alors posée pour ce programme-ci.
pub fn celui_de_windows(mots: &[String]) -> bool {
    let demander = || {
        let Ok(exe) = std::env::current_exe() else { return false };
        let tout: Vec<String> = std::iter::once("--celui-de-windows".to_string()).chain(mots.iter().cloned()).collect();
        crate::droits::avec_les_droits(&exe, &tout, true) == Some(Some(0))
    };
    dans_l_ordre(crate::droits::admin(), |sans_demander| lancer_celui_de_windows(mots, sans_demander), demander)
}
/// Comme d'habitude d'abord. Les droits ordinaires (`lancer(true)`) seulement si la personne les refuse, ou si cela rate.
fn dans_l_ordre(admin: bool, lancer: impl Fn(bool) -> std::result::Result<(), WIN32_ERROR>, demander: impl FnOnce() -> bool) -> bool {
    match lancer(false) {
        Ok(()) => true,
        Err(_) if admin => false,
        Err(e) => e == ERROR_ELEVATION_REQUIRED && demander() || lancer(true).is_ok(),
    }
}
/// Lancé « à déboguer », Windows ne lit pas la valeur ci-dessus ; il est lâché aussitôt, et vit sa vie.
fn lancer_celui_de_windows(mots: &[String], sans_demander: bool) -> std::result::Result<(), WIN32_ERROR> {
    let mut o = [0u16; 300];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut o)) } as usize;
    let exe = PathBuf::from(String::from_utf16_lossy(&o[..n.min(300)])).join("Taskmgr.exe");
    let mut l = crate::droits::large(&std::iter::once(format!("\"{}\"", exe.display())).chain(mots.iter().map(|m| if m.contains(' ') { format!("\"{m}\"") } else { m.clone() })).collect::<Vec<_>>().join(" "));
    // Sans droits, Windows refuse de l'ouvrir ainsi s'il réclame ceux d'administrateur : « RunAsInvoker » lui fait prendre ceux de la personne.
    // Ce qu'il lancera ensuite héritera de cette variable : Windows ne laisse pas la lui retirer sans écrire dans sa mémoire.
    let mut autour: Vec<u16> = std::env::vars().filter(|(k, _)| !k.eq_ignore_ascii_case("__COMPAT_LAYER")).chain(sans_demander.then(|| ("__COMPAT_LAYER".into(), "RunAsInvoker".into()))).flat_map(|(k, v)| crate::droits::large(&format!("{k}={v}"))).collect();
    autour.push(0);
    unsafe {
        let (si, mut pi) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
        CreateProcessW(&HSTRING::from(exe.as_os_str()), Some(PWSTR(l.as_mut_ptr())), None, None, false, DEBUG_ONLY_THIS_PROCESS | CREATE_UNICODE_ENVIRONMENT, Some(autour.as_ptr() as _), None, &si, &mut pi).map_err(|_| GetLastError())?;
        let _ = DebugSetProcessKillOnExit(false);
        let lache = DebugActiveProcessStop(pi.dwProcessId).is_ok();
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pi.dwProcessId);
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
        if lache { Ok(()) } else { Err(ERROR_GEN_FAILURE) }
    }
}
/// Une fenêtre de ce programme, de cette classe, qui ne répond pas dans ce temps-là.
fn figee(pid: u32, classe: PCWSTR, patience: Duration) -> bool {
    let mut f = None;
    while let Ok(n) = unsafe { FindWindowExW(None, f, classe, None) } {
        f = Some(n);
        let mut a = 0;
        unsafe {
            GetWindowThreadProcessId(n, Some(&mut a));
            // Refusé (il a plus de droits que nous) ou fenêtre fermée entre-temps : ce n'est pas une panne.
            if a == pid && SendMessageTimeoutW(n, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, patience.as_millis() as u32, None).0 == 0 && GetLastError() != ERROR_ACCESS_DENIED && IsWindow(Some(n)).as_bool() {
                return true;
            }
        }
    }
    false
}
/// Le nôtre vient de se montrer : il est encore surveillé `veille`. Faux s'il tombe, ou si sa fenêtre reste muette `patience` : il est alors arrêté. Parti avec 0, la personne l'a fermé.
#[allow(dead_code)] // pour le relais
pub fn tient(p: HANDLE, classe: PCWSTR, veille: Duration, patience: Duration) -> bool {
    let parti = |attente: Duration| unsafe {
        (WaitForSingleObject(p, attente.as_millis() as u32) == WAIT_OBJECT_0).then(|| {
            let mut c = 1;
            let _ = GetExitCodeProcess(p, &mut c);
            c == 0
        })
    };
    let (fin, pas) = (Instant::now() + veille, Duration::from_millis(250));
    loop {
        let reste = fin.saturating_duration_since(Instant::now());
        if let Some(bien) = parti(reste.min(pas)) {
            return bien;
        }
        if figee(unsafe { GetProcessId(p) }, classe, patience) {
            // Muette parce qu'elle se fermait : elle a un instant pour finir.
            if parti(pas) == Some(true) {
                return true;
            }
            // Figé, il resterait devant celui de Windows. `p` est la prise reçue en l'ouvrant : jamais un autre programme.
            let _ = unsafe { TerminateProcess(p, 1) };
            return false;
        }
        if reste <= pas {
            return true;
        }
    }
}
/// La page que Windows voulait ouvrir : « /7 /startup » mène au démarrage, comme depuis les Paramètres.
#[allow(dead_code)] // pour le relais
pub fn page_voulue(mots: &[String]) -> Option<&'static str> {
    mots.iter().any(|m| m.eq_ignore_ascii_case("/startup")).then_some("demarrage")
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn a_qui() {
        let nous = ligne(&dossier().unwrap().join(RELAIS), Path::new("D:\\Mes jeux\\Opti Monor\\"));
        assert!(nous.ends_with("--chez \"D:\\Mes jeux\\Opti Monor\" --"), "{nous}");
        assert_eq!((juger(Some(&nous), true), juger(Some(&nous.to_uppercase()), true), juger(Some(&nous), false)), (Etat::Nous, Etat::Nous, Etat::Abime));
        assert_eq!((juger(None, true), juger(Some(" "), true)), (Etat::Windows, Etat::Windows));
        assert_eq!(juger(Some("\"C:\\Sys internals\\PROCEXP64.EXE\""), true), Etat::Autre("C:\\Sys internals\\PROCEXP64.EXE".into()));
        assert_eq!(juger(Some("C:\\Sys internals\\procexp.exe /e"), true), Etat::Autre("C:\\Sys internals\\procexp.exe".into()));
        assert!(!est_la(Path::new("C:\\rien du tout\\x.exe")) && est_la(Path::new("ntsd.exe")));
    }
    /// Dans un autre programme d'essai : une fenêtre jamais montrée, qui répond ou non, jusqu'à ce qu'on l'arrête.
    #[test]
    fn une_fenetre_figee_ne_tient_pas() {
        use std::io::BufRead;
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::UI::WindowsAndMessaging::*;
        if let Ok(repond) = std::env::var("OPTI_ESSAI_FENETRE") {
            unsafe { CreateWindowExW(Default::default(), w!("STATIC"), w!("essai"), WS_POPUP, 0, 0, 1, 1, None, None, None, None).unwrap() };
            println!("pret");
            // Jamais plus longtemps, même oublié.
            let fin = Instant::now() + Duration::from_secs(30);
            while Instant::now() < fin {
                let mut m = MSG::default();
                while repond == "oui" && unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&m) };
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            return;
        }
        let juger = |repond: &str| {
            let mut e = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "remplacer::essais::une_fenetre_figee_ne_tient_pas", "--nocapture"]).env("OPTI_ESSAI_FENETRE", repond).stdout(std::process::Stdio::piped()).spawn().unwrap();
            let mut lu = std::io::BufReader::new(e.stdout.take().unwrap()).lines();
            assert!(lu.by_ref().any(|l| l.unwrap().ends_with("pret")));
            let tient = tient(HANDLE(e.as_raw_handle()), w!("STATIC"), Duration::from_millis(900), Duration::from_millis(400));
            std::thread::sleep(Duration::from_millis(200));
            let ouvert = e.try_wait().unwrap().is_none();
            let _ = e.kill();
            let _ = e.wait();
            (tient, ouvert)
        };
        assert_eq!(juger("oui"), (true, true), "elle répond : il reste ouvert");
        assert_eq!(juger("non"), (false, false), "figée : il est arrêté");
    }
    #[test]
    fn parti_avec_zero_ou_tombe() {
        use std::os::windows::io::AsRawHandle;
        let fin_de = |code: &str| {
            let mut e = std::process::Command::new("cmd").args(["/c", "exit", code]).spawn().unwrap();
            let r = tient(HANDLE(e.as_raw_handle()), w!("OptiMonorAucune"), Duration::from_secs(5), Duration::from_secs(1));
            let _ = e.wait();
            r
        };
        assert!(fin_de("0") && !fin_de("1"));
    }
    #[test]
    fn le_dossier_vide_part() {
        let (b, _, d) = faux("dossiers");
        let tard = std::cell::RefCell::new(vec![]);
        let noter = |p: &Path| tard.borrow_mut().push(p.to_path_buf());
        std::fs::create_dir_all(&d).unwrap();
        enlever_les_dossiers(&d, &noter);
        assert!(!d.parent().unwrap().exists() && tard.borrow().is_empty());
        // Encore un fichier ouvert : les deux attendent le prochain démarrage.
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("ouvert.vieux"), "").unwrap();
        enlever_les_dossiers(&d, &noter);
        assert_eq!(*tard.borrow(), [d.clone(), d.parent().unwrap().to_path_buf()]);
        std::fs::remove_dir_all(&b).unwrap();
    }
    #[test]
    fn celui_de_windows_d_abord_comme_d_habitude() {
        use std::cell::RefCell;
        let jouer = |admin, premier: WIN32_ERROR, accord: bool| {
            let fait = RefCell::new(vec![]);
            let r = dans_l_ordre(admin, |sans| {
                fait.borrow_mut().push(if sans { "ordinaire" } else { "habituel" });
                if sans || premier == ERROR_SUCCESS { Ok(()) } else { Err(premier) }
            }, || {
                fait.borrow_mut().push("demande");
                accord
            });
            (r, fait.into_inner())
        };
        assert_eq!(jouer(false, ERROR_SUCCESS, false), (true, vec!["habituel"]));
        assert_eq!(jouer(false, ERROR_ELEVATION_REQUIRED, true), (true, vec!["habituel", "demande"]));
        assert_eq!(jouer(false, ERROR_ELEVATION_REQUIRED, false), (true, vec!["habituel", "demande", "ordinaire"]));
        // Un autre raté : inutile de déranger avec une question.
        assert_eq!(jouer(false, ERROR_FILE_NOT_FOUND, true), (true, vec!["habituel", "ordinaire"]));
        assert_eq!(jouer(true, ERROR_FILE_NOT_FOUND, true), (false, vec!["habituel"]));
    }
    #[test]
    fn de_vraies_versions() {
        let w = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32");
        assert!(version(&w.join("kernel32.dll")).is_some_and(|v| v[0] >= 10));
        assert_eq!(version(&w.join("rien du tout.exe")), None);
        // Dans ces faux programmes, le contenu est la version.
        let (b, source, d) = faux("versions");
        std::fs::create_dir_all(&d).unwrap();
        let lire = |p: &Path| std::fs::read_to_string(p).ok().and_then(|s| s.parse().ok()).map(|v| [v, 0, 0, 0]);
        let cas = |a: [&str; 2], c: [&str; 2]| {
            for (n, (a, c)) in [RELAIS, TACHES].iter().zip(a.into_iter().zip(c)) {
                std::fs::write(source.join(n), a).unwrap();
                std::fs::write(d.join(n), c).unwrap();
            }
            plus_recents(&source, &d, &lire)
        };
        assert!(cas(["2", "2"], ["1", "1"]) && cas(["2", "1"], ["1", "1"]));
        assert!(!cas(["1", "1"], ["1", "1"]), "la même version, même octets différents");
        assert!(!cas(["1", "1"], ["2", "2"]) && !cas(["3", "1"], ["2", "2"]), "plus ancien : rien à proposer");
        assert!(cas(["1", "1"], ["sans", "sans"]) && !cas(["sans", "sans"], ["1", "1"]));
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Deux faux programmes dans des dossiers à nous.
    fn faux(nom: &str) -> (PathBuf, PathBuf, PathBuf) {
        let b = std::env::temp_dir().join(format!("opti-taches-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&b);
        let (source, d) = (b.join("source"), b.join("Opti Monor").join("Gestionnaire"));
        std::fs::create_dir_all(&source).unwrap();
        for n in [RELAIS, TACHES] {
            std::fs::write(source.join(n), format!("neuf {n}")).unwrap();
        }
        (b, source, d)
    }
    fn contenu(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|f| format!("{} = {}", f.file_name().to_string_lossy(), std::fs::read_to_string(f.path()).unwrap())).collect();
        v.sort();
        v
    }
    /// Le neuf qui ne s'ouvre pas n'est jamais mis à la place de l'ancien.
    #[test]
    fn essaye_avant_l_echange() {
        let (b, source, d) = faux("essai-avant");
        // Rien d'installé : il ne reste rien, pas même les dossiers.
        assert_eq!(copier(&source, &d, &|_| false), Err(13));
        assert!(!d.parent().unwrap().exists() && b.exists());
        std::fs::create_dir_all(&d).unwrap();
        for n in [RELAIS, TACHES] {
            std::fs::write(d.join(n), format!("vieux {n}")).unwrap();
        }
        let avant = contenu(&d);
        // Le second ne s'ouvre pas : le premier ne change pas non plus.
        let vus = std::cell::RefCell::new(vec![]);
        assert_eq!(copier(&source, &d, &|p| {
            vus.borrow_mut().push(p.file_name().unwrap().to_string_lossy().into_owned());
            !p.to_string_lossy().ends_with("Taches.exe.neuf")
        }), Err(13));
        assert_eq!(*vus.borrow(), ["Taches-relais.exe.neuf", "Taches.exe.neuf"]);
        assert_eq!(contenu(&d), avant);
        assert_eq!(copier(&source, &d, &|_| true), Ok(()));
        assert_eq!(contenu(&d), ["Taches-relais.exe = neuf Taches-relais.exe", "Taches.exe = neuf Taches.exe"]);
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Pendant la copie, les deux sources ne peuvent être ni écrites, ni remplacées.
    #[test]
    fn sources_tenues() {
        let (b, source, d) = faux("tenues");
        let essais = std::cell::Cell::new(0);
        assert_eq!(copier(&source, &d, &|_| {
            for n in [RELAIS, TACHES] {
                let s = source.join(n);
                assert!(std::fs::write(&s, "pirate").is_err(), "écrit : {n}");
                assert!(std::fs::rename(&s, source.join("parti")).is_err(), "renommé : {n}");
                assert!(std::fs::remove_file(&s).is_err(), "effacé : {n}");
                assert!(std::fs::read(&s).is_ok());
                essais.set(essais.get() + 1);
            }
            true
        }), Ok(()));
        assert_eq!(essais.get(), 4);
        assert_eq!(std::fs::read_to_string(d.join(TACHES)).unwrap(), "neuf Taches.exe");
        // Après, ils sont de nouveau libres.
        std::fs::write(source.join(TACHES), "après").unwrap();
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Windows lance bien un programme qui finit par « .neuf ».
    #[test]
    fn un_neuf_se_lance() {
        let (b, source, _) = faux("neuf");
        let p = source.join("essai.exe.neuf");
        std::fs::copy(std::env::current_exe().unwrap(), &p).unwrap();
        assert!(std::process::Command::new(&p).arg("--list").output().unwrap().status.success());
        assert!(!se_lance(&source.join(TACHES)), "un faux fichier n'est pas un programme");
        std::fs::remove_dir_all(&b).unwrap();
    }
    #[test]
    fn ce_que_windows_ajoute() {
        let v = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(page_voulue(&v("C:\\Windows\\system32\\taskmgr.exe /7 /startup")), Some("demarrage"));
        assert_eq!(page_voulue(&v("C:\\Windows\\system32\\taskmgr.exe /4")), None);
    }
}
