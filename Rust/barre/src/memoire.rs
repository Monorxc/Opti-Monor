//! Ce que la barre garde en mémoire, et ce qui la tient (`Barre.exe --etat`). Écrit dans `memoire.txt`, à côté de `barre.ini`, seulement quand on
//! le demande. Rien n'est envoyé, et aucun nom de fenêtre ni de fichier n'y est : des nombres, et le nom des bibliothèques d'autres programmes.
use crate::barre::Barre;
use crate::langue::{t, tf, virgule};
use crate::{interface, lieux, remplacer};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;

/// Une mesure toutes les dix minutes, un jour au plus : de quoi voir ce qui monte.
const PAS: u64 = 600;
const AU_PLUS: usize = 144;

static DEPART: OnceLock<Instant> = OnceLock::new();
thread_local! {
    static PASSE: RefCell<Vec<Mesure>> = const { RefCell::new(vec![]) };
}

#[derive(Clone, Copy, Default)]
pub struct Mesure {
    /// Secondes depuis l'ouverture.
    pub a: u64,
    pub prives: usize,
    pub presents: usize,
    /// Le tas : ce qui sert, ce qui est gardé.
    pub tas: (usize, usize),
    pub gdi: u32,
    pub user: u32,
    pub poignees: u32,
    modules: usize,
    prise: bool,
}

#[repr(C)]
#[derive(Default)]
struct Compteurs { cb: u32, fautes: u32, v: [usize; 9] }
#[repr(C)]
#[derive(Default)]
struct Resume { cb: u32, alloue: usize, engage: usize, reserve: usize, max: usize }
#[link(name = "kernel32")]
extern "system" {
    fn K32GetProcessMemoryInfo(p: HANDLE, c: *mut Compteurs, l: u32) -> i32;
    fn GetProcessHandleCount(p: HANDLE, n: *mut u32) -> i32;
    fn GetProcessHeaps(n: u32, l: *mut isize) -> u32;
    fn HeapSummary(h: isize, f: u32, r: *mut Resume) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn GetGuiResources(p: HANDLE, quoi: u32) -> u32;
}

/// Privés, présents.
fn du_programme(p: HANDLE) -> (usize, usize) {
    let mut c = Compteurs { cb: size_of::<Compteurs>() as u32, ..Default::default() };
    unsafe { K32GetProcessMemoryInfo(p, &mut c, c.cb) };
    (c.v[8], c.v[1])
}
fn tas() -> (usize, usize) {
    let mut l = [0isize; 64];
    let n = unsafe { GetProcessHeaps(64, l.as_mut_ptr()) }.min(64) as usize;
    l[..n].iter().fold((0, 0), |a, h| {
        let mut r = Resume { cb: size_of::<Resume>() as u32, ..Default::default() };
        unsafe { HeapSummary(*h, 0, &mut r) };
        (a.0 + r.alloue, a.1 + r.engage)
    })
}
/// Les bibliothèques chargées dans ce programme.
fn modules() -> Vec<String> {
    let mut v = vec![];
    unsafe {
        // Une bibliothèque se charge ou s'en va pendant la lecture : Windows répond ERROR_BAD_LENGTH et demande de recommencer.
        let lire = || CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, 0);
        let (mut h, mut n) = (lire(), 0);
        while n < 100 && h.as_ref().is_err_and(|e| e.code() == ERROR_BAD_LENGTH.to_hresult()) {
            std::thread::yield_now();
            (h, n) = (lire(), n + 1);
        }
        let Ok(h) = h else { return v };
        let mut m = MODULEENTRY32W { dwSize: size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut encore = Module32FirstW(h, &mut m).is_ok();
        while encore {
            v.push(String::from_utf16_lossy(&m.szExePath[..m.szExePath.iter().position(|c| *c == 0).unwrap_or(m.szExePath.len())]));
            encore = Module32NextW(h, &mut m).is_ok();
        }
        let _ = CloseHandle(h);
    }
    v
}
/// Le nom de celles qui ne sont ni à Windows ni à nous.
fn etrangeres(modules: &[String], windows: &str) -> Vec<String> {
    let w = format!("{}\\", windows.trim_end_matches('\\').to_lowercase());
    let mut v: Vec<String> = modules.iter().skip(1).filter(|m| !m.to_lowercase().starts_with(&w)).filter_map(|m| Some(m.rsplit('\\').next()?.to_string())).collect();
    v.sort();
    v
}
/// Nos autres programmes ouverts : le bureau, le secours, l'aide. Mo privés de chacun.
fn les_autres() -> Vec<usize> {
    let mut v = vec![];
    unsafe {
        let moi = std::process::id();
        let Ok(h) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let moi_aussi = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
        let nom = moi_aussi.rsplit('\\').next().unwrap_or_default().to_string();
        let mut encore = Process32FirstW(h, &mut p).is_ok();
        while encore {
            let lui = String::from_utf16_lossy(&p.szExeFile[..p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len())]).to_lowercase();
            if lui == nom && p.th32ProcessID != moi {
                if let Ok(q) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p.th32ProcessID) {
                    // Les nôtres seulement : le même fichier, pas une autre barre d'un autre dossier.
                    let (mut o, mut n) = ([0u16; 1024], 1024);
                    let _ = QueryFullProcessImageNameW(q, PROCESS_NAME_WIN32, windows::core::PWSTR(o.as_mut_ptr()), &mut n);
                    if String::from_utf16_lossy(&o[..n as usize]).to_lowercase() == moi_aussi {
                        v.push(du_programme(q).0);
                    }
                    let _ = CloseHandle(q);
                }
            }
            encore = Process32NextW(h, &mut p).is_ok();
        }
        let _ = CloseHandle(h);
    }
    v.sort_by(|a, b| b.cmp(a));
    v
}
pub fn mesurer() -> Mesure {
    let p = unsafe { GetCurrentProcess() };
    let (prives, presents) = du_programme(p);
    let mut poignees = 0;
    let (gdi, user) = unsafe {
        GetProcessHandleCount(p, &mut poignees);
        (GetGuiResources(p, 0), GetGuiResources(p, 1))
    };
    Mesure { a: DEPART.get_or_init(Instant::now).elapsed().as_secs(), prives, presents, tas: tas(), gdi, user, poignees, modules: 0, prise: remplacer::actif() }
}
/// À chaque minute : note une mesure si la dernière est assez vieille.
pub fn suivre() {
    let a = DEPART.get_or_init(Instant::now).elapsed().as_secs();
    PASSE.with(|p| {
        let mut p = p.borrow_mut();
        if p.last().is_some_and(|m| a < m.a + PAS) {
            return;
        }
        if p.len() == AU_PLUS {
            p.remove(0);
        }
        p.push(Mesure { modules: modules().len(), ..mesurer() });
    });
}

fn mo(n: usize) -> String {
    virgule(format!("{:.1}", n as f64 / 1048576.0))
}
fn duree(s: u64) -> String {
    format!("{} h {:02}", s / 3600, s / 60 % 60)
}
pub fn fichier() -> PathBuf {
    lieux::donnees().join("memoire.txt")
}
/// Le relevé, à lire.
pub fn relever(barres: &[Barre]) -> String {
    let m = mesurer();
    let modules = modules();
    let ailleurs = etrangeres(&modules, &std::env::var("WINDIR").unwrap_or_default());
    let mut l = vec![
        format!("Barre Opti Monor {}", env!("CARGO_PKG_VERSION")),
        tf("Ouverte depuis %1, barres : %2", &[&duree(m.a), &barres.len().to_string()]),
        t(if interface::tenue() { "À la place de celle de Windows, l'Explorateur fermé" } else if remplacer::actif() { "À la place de celle de Windows, l'Explorateur gardé" } else { "À côté de celle de Windows" }).to_string(),
        String::new(),
        tf("Mémoire de la barre : %1 Mo à elle ; %2 Mo présents en mémoire vive, avec ce qu'elle partage", &[&mo(m.prives), &mo(m.presents)]),
        tf("Dans le tas : %1 Mo servent, %2 Mo gardés", &[&mo(m.tas.0), &mo(m.tas.1)]),
        tf("Hors du tas : %1 Mo (dessin, carte graphique, polices, bibliothèques ; Windows ne les compte pas séparément)", &[&mo(m.prives.saturating_sub(m.tas.1))]),
    ];
    let autres = les_autres();
    if !autres.is_empty() {
        l.push(tf("Ses autres programmes (bureau, secours, aide) : %1 Mo", &[&autres.iter().map(|n| mo(*n)).collect::<Vec<_>>().join(" + ")]));
    }
    l.extend([String::new(), t("Ce que nos images tiennent :").to_string()]);
    if let Some(b) = barres.first() {
        let deux = if crate::langue::anglais() { ": " } else { " : " };
        let ligne = |quoi: &str, (n, octets): (usize, usize)| format!("- {}{deux}{n}, {} {}", t(quoi), virgule(format!("{:.2}", octets as f64 / 1048576.0)), if crate::langue::anglais() { "MB" } else { "Mo" });
        let des = |i: &crate::commun::Icones| (i.len(), i.values().flatten().map(|b| b.bgra.len()).sum::<usize>());
        let toutes = |f: &dyn Fn(&Barre) -> (usize, usize)| barres.iter().map(f).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        l.extend([
            ligne("Icônes des programmes", des(&b.c.icones.borrow())),
            ligne("Icônes près de l'heure", toutes(&|b| b.octets_des_avis())),
            ligne("Images de la recherche", des(&b.c.images.borrow())),
            ligne("Pochettes", toutes(&|b| b.pochette.as_ref().map_or((0, 0), |p| (1, p.1.bgra.len())))),
            ligne("Fonds d'écran adoucis", toutes(&|b| (1, b.decor.octets()))),
            format!("- {}{deux}{}", t("Fichiers connus de la recherche"), b.c.index.borrow().fichiers().len()),
            format!("- {}{deux}{}", t("Aperçus ouverts (Windows tient leurs images)"), barres.iter().map(|b| b.apercu.cartes().len()).sum::<usize>()),
        ]);
    }
    l.extend([
        String::new(),
        tf("Objets de Windows : %1 GDI, %2 USER, %3 poignées", &[&m.gdi.to_string(), &m.user.to_string(), &m.poignees.to_string()]),
        tf("Bibliothèques : %1, dont d'autres programmes : %2", &[&modules.len().to_string(), &if ailleurs.is_empty() { "0".into() } else { ailleurs.join(", ") }]),
        String::new(),
        t("Depuis l'ouverture (heures, Mo de la barre, Mo du tas, bibliothèques ; * : à la place de celle de Windows)").to_string(),
    ]);
    PASSE.with(|p| l.extend(p.borrow().iter().map(|m| format!("{}  {}  {}  {}{}", duree(m.a), mo(m.prives), mo(m.tas.1), m.modules, if m.prise { " *" } else { "" }))));
    l.join("\r\n") + "\r\n"
}
/// L'écrit dans son fichier, pour la commande qui l'a demandé.
pub fn ecrire(barres: &[Barre]) -> bool {
    std::fs::write(fichier(), relever(barres)).map_err(|e| crate::noter(&format!("mémoire non écrite : {e}"))).is_ok()
}
/// Montre le relevé à qui a lancé la commande : dans sa fenêtre de texte, ou dans ce qui lit sa sortie.
pub fn montrer() {
    use std::io::Write;
    use windows::Win32::System::Console::*;
    let Ok(texte) = std::fs::read(fichier()) else { return };
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|h| !h.is_invalid() && !h.0.is_null()) {
            let _ = std::io::stdout().write_all(&texte);
        } else if AttachConsole(ATTACH_PARENT_PROCESS).is_ok() {
            // Un programme à fenêtres n'a pas de sortie : celle de la fenêtre de texte s'ouvre par son nom.
            if let Ok(h) = GetStdHandle(STD_OUTPUT_HANDLE) {
                let large: Vec<u16> = format!("\r\n{}", String::from_utf8_lossy(&texte)).encode_utf16().collect();
                let _ = WriteConsoleW(h, &large, None, None);
            }
            let _ = FreeConsole();
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn mesure_plausible() {
        let m = mesurer();
        assert!(m.prives > 100 << 10 && m.prives < 4 << 30 && m.tas.0 <= m.tas.1 && m.tas.0 > 0, "{} {:?}", m.prives, m.tas);
        assert!(modules().len() > 3);
        suivre();
        suivre();
        assert_eq!(PASSE.with(|p| p.borrow().len()), 1, "une mesure toutes les dix minutes");
        assert_eq!(duree(7500), "2 h 05");
        let l = [r"C:\a\Barre.exe", r"C:\WINDOWS\System32\x.dll", r"C:\Program Files\Truc\y.dll", r"C:\Windows2\z.dll"].map(String::from);
        assert_eq!(etrangeres(&l, r"C:\Windows"), ["y.dll", "z.dll"]);
    }
}
