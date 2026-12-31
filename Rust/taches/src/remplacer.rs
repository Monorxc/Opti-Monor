//! Prendre la place du Gestionnaire de Windows, et la rendre. Comme Process Explorer de Microsoft : la valeur `Debugger` de `Image File Execution Options\taskmgr.exe`. Le fichier de Windows n'est jamais touché.
//!
//! Windows appelle alors `Taches-relais.exe`, copié avec `Taches.exe` dans « Program Files » : ils y restent si Opti Monor est déplacé ou effacé, et seul un administrateur peut les changer. C'est important : Windows les ouvre parfois avec ses droits.
use crate::langue::mot;
use crate::registre as reg;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::Debug::{DebugActiveProcessStop, DebugSetProcessKillOnExit};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;

const CLE: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";
/// Au même endroit, pour nos deux programmes : Windows leur donne la priorité haute dès leur création. Se la donner soi-même arrive trop tard quand un jeu prend tous les cœurs, car le chargement attend déjà derrière lui.
const OPTIONS: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\";
const DEVANT: &str = "CpuPriorityClass";
const HAUTE: u32 = 3;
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
pub const RATES: [&str; 6] = [
    mot("Un autre programme tient déjà la place du Gestionnaire de Windows : son réglage n'est pas touché."),
    mot("Windows n'a pas dit où ranger les programmes."),
    mot("La copie dans « Program Files » n'a pas réussi : rien n'a changé."),
    mot("Le programme copié ne s'ouvre pas : un antivirus l'a sans doute arrêté. Celui de Windows reste en place."),
    mot("Windows n'a pas laissé écrire son réglage : il faut les droits d'administrateur."),
    mot("Windows n'a pas laissé effacer le réglage : il faut les droits d'administrateur."),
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
/// Ceux de Program Files sont-ils les mêmes que ceux d'à côté ? Non : une mise à jour est passée.
pub fn a_jour(source: &Path) -> bool {
    dossier().is_some_and(|d| [RELAIS, TACHES].iter().all(|n| std::fs::read(source.join(n)).is_ok_and(|a| std::fs::read(d.join(n)).is_ok_and(|b| a == b))))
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
    copier(source, &d)?;
    // Un antivirus les arrête parfois dès le premier lancement : mieux vaut le savoir maintenant.
    for n in [RELAIS, TACHES] {
        let marche = std::process::Command::new(d.join(n)).arg("--present").status().is_ok_and(|s| s.code() == Some(0));
        if !marche {
            if ici != Etat::Nous && ici != Etat::Abime {
                let _ = std::fs::remove_dir_all(&d);
            }
            // Sinon la place reste à nous : le relais, s'il marche, ouvre celui de Windows.
            else if n == RELAIS {
                let _ = rendre();
            }
            return Err(13);
        }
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
    // Sans elle, tout marche, moins vite devant un jeu très gourmand : un refus ne fait pas tout échouer.
    for n in [RELAIS, TACHES] {
        let c = format!("{OPTIONS}{n}\\PerfOptions");
        if reg::nombre(HKEY_LOCAL_MACHINE, &c, DEVANT).is_none() {
            let _ = reg::ecrire(HKEY_LOCAL_MACHINE, &c, DEVANT, REG_DWORD, &HAUTE.to_le_bytes());
        }
    }
    Ok(())
}
/// Efface une clé, seulement si elle ne contient plus rien.
fn effacer_vide(c: &str) {
    if reg::ouvrir(HKEY_LOCAL_MACHINE, c, KEY_READ).is_some() && reg::noms(HKEY_LOCAL_MACHINE, c, false).is_empty() && reg::noms(HKEY_LOCAL_MACHINE, c, true).is_empty() {
        let _ = unsafe { RegDeleteKeyW(HKEY_LOCAL_MACHINE, &HSTRING::from(c)) };
    }
}
fn copier(source: &Path, d: &Path) -> Fait {
    const RATE: u32 = 12;
    if source.to_string_lossy().eq_ignore_ascii_case(&d.to_string_lossy()) {
        return Ok(());
    }
    std::fs::create_dir_all(d).map_err(|_| RATE)?;
    for n in [RELAIS, TACHES] {
        let (neuf, place) = (d.join(format!("{n}.neuf")), d.join(n));
        std::fs::copy(source.join(n), &neuf).map_err(|_| RATE)?;
        let vieux = mettre_de_cote(&place);
        if std::fs::rename(&neuf, &place).is_err() {
            if let Some(v) = vieux {
                let _ = std::fs::rename(v, &place);
            }
            return Err(RATE);
        }
    }
    balayer(d);
    Ok(())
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
    if neuve {
        effacer_vide(CLE);
    }
    for n in [RELAIS, TACHES] {
        let (a, c) = (format!("{OPTIONS}{n}"), format!("{OPTIONS}{n}\\PerfOptions"));
        if reg::nombre(HKEY_LOCAL_MACHINE, &c, DEVANT) == Some(HAUTE) {
            let _ = reg::effacer(HKEY_LOCAL_MACHINE, &c, DEVANT);
            effacer_vide(&c);
            effacer_vide(&a);
        }
    }
    if let Some(d) = dossier() {
        for n in [RELAIS, TACHES] {
            let _ = std::fs::remove_file(d.join(format!("{n}.neuf")));
            // Encore ouvert (c'est peut-être lui qui demande) : il part au prochain démarrage.
            mettre_de_cote(&d.join(n));
        }
        balayer(&d);
        if std::fs::remove_dir(&d).is_err() {
            use windows::Win32::Storage::FileSystem::*;
            // Vide au prochain démarrage, sauf si le remplacement a été remis d'ici là : Windows n'efface pas un dossier plein.
            let _ = unsafe { MoveFileExW(&HSTRING::from(d.as_os_str()), None, MOVEFILE_DELAY_UNTIL_REBOOT) };
        }
        // Seulement s'il est vide.
        let _ = d.parent().map(std::fs::remove_dir);
    }
    Ok(())
}
/// Ouvre celui de Windows, même quand sa place est prise. Lancé « à déboguer », Windows ne lit pas la valeur ci-dessus ; il est lâché aussitôt, et vit sa vie.
pub fn celui_de_windows(mots: &[String]) -> bool {
    let mut o = [0u16; 300];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut o)) } as usize;
    let exe = PathBuf::from(String::from_utf16_lossy(&o[..n.min(300)])).join("Taskmgr.exe");
    let mut l = crate::droits::large(&std::iter::once(format!("\"{}\"", exe.display())).chain(mots.iter().map(|m| if m.contains(' ') { format!("\"{m}\"") } else { m.clone() })).collect::<Vec<_>>().join(" "));
    // Sans droits, il demanderait à être administrateur et Windows refuserait de l'ouvrir ainsi : il prend alors ceux de la personne.
    let mut autour: Vec<u16> = std::env::vars().filter(|(k, _)| !k.eq_ignore_ascii_case("__COMPAT_LAYER")).chain((!crate::droits::admin()).then(|| ("__COMPAT_LAYER".into(), "RunAsInvoker".into()))).flat_map(|(k, v)| crate::droits::large(&format!("{k}={v}"))).collect();
    autour.push(0);
    unsafe {
        let (si, mut pi) = (STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() }, PROCESS_INFORMATION::default());
        if CreateProcessW(&HSTRING::from(exe.as_os_str()), Some(PWSTR(l.as_mut_ptr())), None, None, false, DEBUG_ONLY_THIS_PROCESS | CREATE_UNICODE_ENVIRONMENT, Some(autour.as_ptr() as _), None, &si, &mut pi).is_err() {
            return false;
        }
        let _ = DebugSetProcessKillOnExit(false);
        let lache = DebugActiveProcessStop(pi.dwProcessId).is_ok();
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pi.dwProcessId);
        let _ = CloseHandle(pi.hThread);
        let _ = CloseHandle(pi.hProcess);
        lache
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
    #[test]
    fn ce_que_windows_ajoute() {
        let v = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(page_voulue(&v("C:\\Windows\\system32\\taskmgr.exe /7 /startup")), Some("demarrage"));
        assert_eq!(page_voulue(&v("C:\\Windows\\system32\\taskmgr.exe /4")), None);
    }
}
