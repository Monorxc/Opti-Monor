//! Qui utilise la carte graphique, une fois par seconde : les mêmes compteurs que le Gestionnaire des tâches. Même lecture que Lecture.cs.
use crate::langue::t;
use crate::pc::{self, Rendu};
use crate::programmes::tous_ouverts;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Performance::*;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::*;

const MO: f64 = 1048576.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Carte {
    pub nom: String,
    pub utilisee: f64,
    pub totale: f64,
    pub charge: f64,
}
/// Un programme vu sur la carte graphique, ou qui affiche quelque chose par-dessus tout le reste.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vu {
    pub nom: String,
    pub chemin: String,
    /// Le programme qui se sert de cette page Edge WebView2 : « SearchHost.exe ».
    pub hote: String,
    pub memoire: f64,
    /// Chaque moteur de la carte, et ce qu'il en prend.
    pub moteurs: Vec<(String, f64)>,
    pub dessus: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Releve {
    pub cartes: Vec<Carte>,
    pub programmes: Vec<Vu>,
}

/// Les compteurs de Windows, ouverts tant que la lecture dure.
struct Compteurs {
    demande: PDH_HQUERY,
    usage: PDH_HCOUNTER,
    locale: PDH_HCOUNTER,
    autre: PDH_HCOUNTER,
    occupee: PDH_HCOUNTER,
    /// Le numéro d'une carte -> son nom, sa mémoire.
    cartes: HashMap<String, (String, f64)>,
}
// Un seul fil d'exécution s'en sert à la fois : ils sont derrière un verrou.
unsafe impl Send for Compteurs {}
impl Drop for Compteurs {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.demande) };
    }
}
static COMPTEURS: Mutex<Option<Compteurs>> = Mutex::new(None);

/// À part. La première fois, Windows a besoin de deux mesures : cela prend une demi-seconde de plus.
pub fn lire() -> Rendu<Releve> {
    let mut c = COMPTEURS.lock().unwrap_or_else(|e| e.into_inner());
    if c.is_none() {
        *c = Some(Compteurs::ouvrir()?);
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(c.as_ref().map(Compteurs::relever).unwrap_or_default())
}
/// Plus personne ne regarde. À part : une lecture finit peut-être.
pub fn arreter() {
    COMPTEURS.lock().unwrap_or_else(|e| e.into_inner()).take();
}

impl Compteurs {
    fn ouvrir() -> Rendu<Compteurs> {
        unsafe {
            let mut c = Compteurs { demande: Default::default(), usage: Default::default(), locale: Default::default(), autre: Default::default(), occupee: Default::default(), cartes: cartes() };
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut c.demande) != 0 {
                std::mem::forget(c);
                return Err(t("Les compteurs de Windows ne répondent pas."));
            }
            // Pas « Dedicated Usage » par programme : ce compteur annonce parfois plusieurs Go de trop. « Local Usage » retombe sur le total de la carte.
            let v = [
                (w!("\\GPU Engine(*)\\Utilization Percentage"), &mut c.usage),
                (w!("\\GPU Process Memory(*)\\Local Usage"), &mut c.locale),
                (w!("\\GPU Process Memory(*)\\Non Local Usage"), &mut c.autre),
                (w!("\\GPU Adapter Memory(*)\\Dedicated Usage"), &mut c.occupee),
            ];
            for (chemin, compteur) in v {
                if PdhAddEnglishCounterW(c.demande, chemin, 0, compteur) != 0 {
                    return Err(t("Cette version de Windows ne dit pas quels programmes utilisent la carte graphique."));
                }
            }
            PdhCollectQueryData(c.demande);
            Ok(c)
        }
    }
    fn relever(&self) -> Releve {
        unsafe { PdhCollectQueryData(self.demande) };
        let ouverts: HashMap<u32, (String, String)> = tous_ouverts().into_iter().map(|o| (o.numero, (o.nom, o.chemin))).collect();
        let mut r = trier(&valeurs(self.usage), &valeurs(self.locale), &valeurs(self.autre), &valeurs(self.occupee), &self.cartes, &par_dessus());
        r.1.retain_mut(|(numero, v)| {
            let Some((nom, chemin)) = ouverts.get(numero).filter(|_| *numero > 4) else { return false }; // fermé entre-temps
            (v.nom, v.chemin) = (nom.clone(), chemin.clone());
            if nom.eq_ignore_ascii_case("msedgewebview2") {
                v.hote = hote(&commande(*numero).unwrap_or_default());
            }
            true
        });
        Releve { cartes: r.0, programmes: r.1.into_iter().map(|x| x.1).collect() }
    }
}

/// Les cartes graphiques, par leur numéro.
fn cartes() -> HashMap<String, (String, f64)> {
    const DIRECTX: &str = "HKLM:\\SOFTWARE\\Microsoft\\DirectX";
    let nombre = |c: &str, n: &str| match pc::lire(c, n) {
        Some(pc::Reg::Grand(x)) => Some(x),
        _ => None,
    };
    let une = |s: String| {
        let c = format!("{DIRECTX}\\{s}");
        let nom = pc::lire_texte(&c, "Description");
        Some((format!("{:08X}", nombre(&c, "AdapterLuid")? as u32), (nom, nombre(&c, "DedicatedVideoMemory").unwrap_or(0) as f64)))
    };
    pc::cles(DIRECTX).into_iter().filter_map(une).filter(|x| !x.1 .0.is_empty()).collect()
}

fn valeurs(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
    let format = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000); // sans plafond à 100
    let (mut taille, mut nombre) = (0u32, 0u32);
    unsafe {
        PdhGetFormattedCounterArrayW(c, format, &mut taille, &mut nombre, None);
        if taille == 0 {
            return vec![];
        }
        // Les noms sont rangés après les valeurs, dans la même place.
        let mut place = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); taille as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1];
        if PdhGetFormattedCounterArrayW(c, format, &mut taille, &mut nombre, Some(place.as_mut_ptr())) != 0 {
            return vec![];
        }
        // 0 et 1 : la valeur est bonne.
        place.iter().take(nombre as usize).filter(|v| v.FmtValue.CStatus <= 1).filter_map(|v| Some((v.szName.to_string().ok()?, v.FmtValue.Anonymous.doubleValue))).collect()
    }
}

/// « luid_0x00000000_0x0000ECCB » -> « 0000ECCB »
fn numero(nom: &str) -> Option<String> {
    let i = nom.find("luid_0x")? + 18;
    nom.get(i..i + 8).map(str::to_uppercase)
}
/// « pid_1234_luid_0x00000000_0x0000ECCB_phys_0_eng_0_engtype_3D » -> 1234, 0000ECCB, 3D
fn decouper(nom: &str) -> Option<(u32, String, String)> {
    let pid = nom.strip_prefix("pid_")?.split('_').next()?.parse().ok()?;
    Some((pid, numero(nom)?, nom.find("engtype_").map(|i| nom[i + 8..].to_string()).unwrap_or_default()))
}
fn ajouter(v: &mut Vec<(String, f64)>, cle: String, n: f64) -> f64 {
    let i = v.iter().position(|x| x.0 == cle).unwrap_or_else(|| {
        v.push((cle, 0.0));
        v.len() - 1
    });
    v[i].1 += n;
    v[i].1
}
/// Les valeurs de Windows, rangées par carte et par programme. Ceux qui ne prennent presque rien ne sont pas gardés.
type Valeurs = [(String, f64)];
fn trier(usage: &Valeurs, locale: &Valeurs, autre: &Valeurs, occupee: &Valeurs, cartes: &HashMap<String, (String, f64)>, dessus: &HashSet<u32>) -> (Vec<Carte>, Vec<(u32, Vu)>) {
    let mut tous: HashMap<u32, (Vu, f64, f64)> = dessus.iter().map(|p| (*p, Default::default())).collect(); // la mémoire partagée, le moteur le plus chargé
    let mut charges = vec![];
    for (nom, n) in locale {
        if let Some((pid, ..)) = decouper(nom).filter(|_| *n > 0.0) {
            tous.entry(pid).or_default().0.memoire += n;
        }
    }
    for (nom, n) in autre {
        if let Some((pid, ..)) = decouper(nom).filter(|_| *n > 0.0) {
            tous.entry(pid).or_default().1 += n;
        }
    }
    for (nom, n) in usage {
        if let Some((pid, carte, moteur)) = decouper(nom).filter(|_| *n >= 0.05) {
            let p = tous.entry(pid).or_default();
            ajouter(&mut charges, format!("{carte}{moteur}"), *n);
            p.2 = p.2.max(ajouter(&mut p.0.moteurs, moteur, *n));
        }
    }
    // Sans mémoire à elle, ce n'est pas une carte : le rendu de base de Windows.
    let carte = |(nom, n): &(String, f64)| {
        let numero = numero(nom)?;
        let (nom, totale) = cartes.get(&numero).filter(|c| c.1 > 0.0)?;
        Some(Carte { nom: nom.clone(), utilisee: *n, totale: *totale, charge: charges.iter().filter(|c| c.0.starts_with(&numero)).fold(0.0, |a: f64, c| a.max(c.1)).min(100.0) })
    };
    let programmes = tous.into_iter().filter(|(pid, (v, partagee, total))| v.memoire + partagee >= MO || *total >= 0.1 || dessus.contains(pid));
    (occupee.iter().filter_map(carte).collect(), programmes.map(|(pid, (v, ..))| (pid, Vu { dessus: dessus.contains(&pid), ..v })).collect())
}

/// Les programmes qui affichent quelque chose par-dessus tout le reste, et que la souris traverse : c'est ce qui distingue un overlay d'une fenêtre normale.
fn par_dessus() -> HashSet<u32> {
    unsafe extern "system" fn une(f: HWND, v: LPARAM) -> BOOL {
        unsafe {
            let style = WINDOW_EX_STYLE(GetWindowLongPtrW(f, GWL_EXSTYLE) as u32);
            if !style.contains(WS_EX_TOPMOST | WS_EX_TRANSPARENT) || !IsWindowVisible(f).as_bool() {
                return TRUE;
            }
            let mut cachee = 0u32;
            if DwmGetWindowAttribute(f, DWMWA_CLOAKED, &mut cachee as *mut _ as _, 4).is_ok() && cachee != 0 {
                return TRUE;
            }
            let mut r = RECT::default();
            if GetWindowRect(f, &mut r).is_ok() && r.right - r.left >= 40 && r.bottom - r.top >= 20 {
                let mut pid = 0;
                GetWindowThreadProcessId(f, Some(&mut pid));
                (*(v.0 as *mut HashSet<u32>)).insert(pid);
            }
            TRUE
        }
    }
    let mut v = HashSet::new();
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&mut v as *mut _ as isize)) };
    v
}

/// La ligne de commande d'un programme ouvert.
fn commande(pid: u32) -> Option<String> {
    type Demander = unsafe extern "system" fn(HANDLE, u32, *mut core::ffi::c_void, u32, *mut u32) -> i32;
    unsafe {
        let demander: Demander = std::mem::transmute(GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).ok()?, s!("NtQueryInformationProcess"))?);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut o = vec![0u64; 8192];
        let mut n = 0;
        let r = demander(h, 60, o.as_mut_ptr() as _, (o.len() * 8) as u32, &mut n);
        let _ = CloseHandle(h);
        // La longueur en octets, puis l'adresse du texte, dans la même place.
        let u = &*(o.as_ptr() as *const UNICODE_STRING);
        (r == 0 && !u.Buffer.is_null()).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(u.Buffer.0, u.Length as usize / 2)))
    }
}
fn hote(commande: &str) -> String {
    const NOM: &str = "--webview-exe-name=";
    let Some(i) = commande.find(NOM) else { return String::new() };
    let reste = &commande[i + NOM.len()..];
    match reste.strip_prefix('"') {
        Some(r) => r.split_once('"').map(|x| x.0.to_string()).unwrap_or_default(),
        None => reste.split(' ').next().unwrap_or("").trim_end_matches('"').to_string(),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn applis_compteurs() {
        let v = |x: &[(&str, f64)]| x.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>();
        let e = |pid: u32, moteur: &str| format!("pid_{pid}_luid_0x00000000_0x0000eccb_phys_0_eng_0_engtype_{moteur}");
        let (a, b, c, d) = (e(10, "3D"), e(10, "VideoDecode"), e(11, "3D"), e(12, "3D"));
        let usage = v(&[(&a, 30.0), (&a, 5.0), (&b, 4.0), (&c, 7.0), (&d, 0.01)]);
        let locale = v(&[("pid_10_luid_0x00000000_0x0000ECCB_phys_0", 200.0 * MO), ("pid_12_luid_0x00000000_0x0000ECCB_phys_0", 1000.0)]);
        let cartes = [("0000ECCB".to_string(), ("Carte".to_string(), 16.0 * MO)), ("00000001".to_string(), ("Rendu de base".to_string(), 0.0))].into();
        let occupee = v(&[("luid_0x00000000_0x0000ECCB_phys_0", 2.0 * MO), ("luid_0x00000000_0x00000001_phys_0", 0.0)]);
        let (k, mut p) = trier(&usage, &locale, &[], &occupee, &cartes, &[20].into());
        p.sort_by_key(|x| x.0);
        assert_eq!(k, [Carte { nom: "Carte".into(), utilisee: 2.0 * MO, totale: 16.0 * MO, charge: 42.0 }]);
        assert_eq!(p.iter().map(|x| (x.0, x.1.dessus)).collect::<Vec<_>>(), [(10, false), (11, false), (20, true)]);
        assert_eq!((p[0].1.memoire, &p[0].1.moteurs), (200.0 * MO, &v(&[("3D", 35.0), ("VideoDecode", 4.0)])));
        assert!(decouper("pid_x_luid_0x00000000_0x0000ECCB").is_none() && decouper("total").is_none());
    }
    #[test]
    fn applis_webview() {
        assert_eq!(hote("\"C:\\a.exe\" --x --webview-exe-name=SearchHost.exe --y"), "SearchHost.exe");
        assert_eq!(hote("a --webview-exe-name=\"Mon appli.exe\" b"), "Mon appli.exe");
        assert_eq!(hote("a --b"), "");
    }
    /// Une vraie lecture : elle ne change rien.
    #[test]
    fn applis_releve() {
        crate::langue::forcer(None);
        match lire() {
            Ok(r) => {
                println!("{:?}", r.cartes);
                r.programmes.iter().for_each(|p| println!("{} {:.0} Mo {:?} {} {}", p.nom, p.memoire / MO, p.moteurs, p.dessus, p.hote));
                assert!(r.programmes.iter().all(|p| !p.nom.is_empty()));
                let t = std::time::Instant::now();
                assert!(lire().is_ok());
                println!("relevé suivant en {:?}", t.elapsed());
                assert!(!commande(std::process::id()).unwrap().is_empty());
            }
            Err(e) => println!("{e}"), // un PC sans ces compteurs
        }
        arreter();
    }
}
