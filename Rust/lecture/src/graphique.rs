//! Qui utilise la carte graphique : les mêmes compteurs que le Gestionnaire des tâches.
use crate::base::{etroit, ligne, une_decimale, Arret, Rendu};
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::*;
use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::*;

const MO: f64 = 1048576.0;

/// Des noms et leurs valeurs, dans l'ordre où Windows les donne.
type Table = Vec<(String, f64)>;

struct Carte {
    nom: String,
    memoire: i64,
}
/// Un programme vu sur la carte graphique, ou qui affiche quelque chose par-dessus tout le reste.
#[derive(Debug, Default, PartialEq)]
struct Programme {
    pid: u32,
    /// Ce qu'il prend sur chaque carte.
    memoire: Table,
    /// Chaque moteur, et ce qu'il en prend.
    moteurs: Table,
    /// Le moteur le plus chargé.
    total: f64,
    partagee: f64,
}

/// Les compteurs de Windows, ouverts tant que la lecture dure.
pub struct Graphique {
    demande: Owned<PDH_HQUERY>,
    usage: PDH_HCOUNTER,
    locale: PDH_HCOUNTER,
    autre: PDH_HCOUNTER,
    occupee: PDH_HCOUNTER,
    /// Par leur numéro.
    cartes: HashMap<String, Carte>,
}
impl Graphique {
    pub fn ouvrir() -> Rendu<Graphique> {
        unsafe {
            let mut demande = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut demande) != 0 {
                return Err(Arret::Souci("Les compteurs de Windows ne répondent pas."));
            }
            let demande = Owned::new(demande);
            let compteur = |chemin| {
                let mut c = PDH_HCOUNTER::default();
                match PdhAddEnglishCounterW(*demande, chemin, 0, &mut c) {
                    0 => Ok(c),
                    _ => Err(Arret::Souci("Cette version de Windows ne dit pas quels programmes utilisent la carte graphique.")),
                }
            };
            let usage = compteur(w!("\\GPU Engine(*)\\Utilization Percentage"))?;
            // Pas « Dedicated Usage » : ce compteur annonce parfois plusieurs Go de trop (dwm surtout). « Local Usage » retombe sur le total de la carte.
            let locale = compteur(w!("\\GPU Process Memory(*)\\Local Usage"))?;
            let autre = compteur(w!("\\GPU Process Memory(*)\\Non Local Usage"))?;
            let occupee = compteur(w!("\\GPU Adapter Memory(*)\\Dedicated Usage"))?;
            PdhCollectQueryData(*demande);
            Ok(Graphique { demande, usage, locale, autre, occupee, cartes: cartes() })
        }
    }
    /// Les cartes, les programmes, puis FIN.
    pub fn relever(&self) -> String {
        unsafe { PdhCollectQueryData(*self.demande) };
        let (mut tous, charges) = trier(&valeurs(self.locale), &valeurs(self.autre), &valeurs(self.usage));
        let dessus = par_dessus();
        for pid in &dessus {
            trouver(&mut tous, *pid);
        }
        let noms = noms();
        let mut texte: String = valeurs(self.occupee).iter().filter_map(|(nom, n)| ligne_carte(nom, *n, &self.cartes, &charges)).collect();
        for p in tous.iter().filter(|p| p.pid > 4) {
            let Some(nom) = noms.get(&p.pid) else { continue }; // fermé entre-temps
            let devant = dessus.contains(&p.pid);
            if devant || p.compte() {
                let (chemin, commande) = decrire(p.pid);
                texte += &p.ligne(nom, &chemin, &commande, &self.cartes, devant);
            }
        }
        texte + "FIN\r\n"
    }
}

impl Programme {
    /// Ceux qui ne prennent presque rien ne sont pas montrés.
    fn compte(&self) -> bool {
        self.memoire_totale() + self.partagee >= MO || self.total >= 0.1
    }
    fn memoire_totale(&self) -> f64 {
        self.memoire.iter().map(|m| m.1).sum()
    }
    fn ligne(&self, nom: &str, chemin: &str, commande: &str, cartes: &HashMap<String, Carte>, devant: bool) -> String {
        // La carte où il prend le plus de place.
        let (mut plus, mut carte) = (-1.0, "");
        for (numero, n) in &self.memoire {
            if *n > plus {
                (plus, carte) = (*n, numero);
            }
        }
        let carte = cartes.get(carte).map_or("", |c| &c.nom);
        let moteurs: Vec<String> = self.moteurs.iter().map(|(m, n)| format!("{m}={}", une_decimale(*n))).collect();
        ligne(&[
            &"P",
            &self.pid,
            &nom,
            &chemin,
            &option(commande, "--webview-exe-name="),
            &carte,
            &(self.memoire_totale() as i64),
            &(self.partagee as i64),
            &une_decimale(self.total),
            &moteurs.join(";"),
            &u8::from(devant),
        ])
    }
}
/// `None` : sans mémoire à elle, ce n'est pas une carte, c'est le rendu de base de Windows.
fn ligne_carte(nom: &str, occupee: f64, cartes: &HashMap<String, Carte>, charges: &Table) -> Option<String> {
    let numero = numero(nom)?;
    let c = cartes.get(&numero).filter(|c| c.memoire != 0)?;
    let charge = charges.iter().filter(|m| m.0.starts_with(&numero)).fold(0.0, |a: f64, m| a.max(m.1));
    Some(ligne(&[&"C", &c.nom, &(occupee as i64), &c.memoire, &une_decimale(charge.min(100.0))]))
}

/// Les valeurs de Windows rangées par programme, et l'utilisation de chaque moteur de chaque carte.
fn trier(locale: &Table, autre: &Table, usage: &Table) -> (Vec<Programme>, Table) {
    let (mut tous, mut charges) = (vec![], vec![]);
    for (nom, n) in locale {
        if let Some((pid, carte, _)) = decouper(nom).filter(|_| *n > 0.0) {
            ajouter(&mut trouver(&mut tous, pid).memoire, carte, *n);
        }
    }
    for (nom, n) in autre {
        if let Some((pid, ..)) = decouper(nom).filter(|_| *n > 0.0) {
            trouver(&mut tous, pid).partagee += n;
        }
    }
    for (nom, n) in usage {
        if let Some((pid, carte, moteur)) = decouper(nom).filter(|_| *n >= 0.05) {
            let p = trouver(&mut tous, pid);
            ajouter(&mut charges, format!("{carte}{moteur}"), *n);
            // Comme le Gestionnaire des tâches : le moteur le plus chargé.
            p.total = p.total.max(ajouter(&mut p.moteurs, moteur, *n));
            // La carte dont il se sert, même s'il n'y garde rien.
            ajouter(&mut p.memoire, carte, 0.0);
        }
    }
    (tous, charges)
}
fn trouver(tous: &mut Vec<Programme>, pid: u32) -> &mut Programme {
    let i = tous.iter().position(|p| p.pid == pid).unwrap_or_else(|| {
        tous.push(Programme { pid, ..Default::default() });
        tous.len() - 1
    });
    &mut tous[i]
}
/// Rend le nouveau total.
fn ajouter(table: &mut Table, cle: String, n: f64) -> f64 {
    let i = table.iter().position(|x| x.0 == cle).unwrap_or_else(|| {
        table.push((cle, 0.0));
        table.len() - 1
    });
    table[i].1 += n;
    table[i].1
}

/// « pid_1234_luid_0x00000000_0x0000ECCB_phys_0_eng_0_engtype_3D » -> 1234, 0000ECCB, 3D
fn decouper(nom: &str) -> Option<(u32, String, String)> {
    let pid = nom.strip_prefix("pid_")?.split('_').next()?.parse().ok()?;
    let moteur = nom.split_once("engtype_").map_or("", |x| x.1);
    Some((pid, numero(nom)?, moteur.to_string()))
}
/// « luid_0x00000000_0x0000ECCB » -> 0000ECCB
fn numero(nom: &str) -> Option<String> {
    let i = nom.find("luid_0x")? + 18;
    nom.get(i..i + 8).map(str::to_uppercase)
}
/// Le programme qui se sert d'une page Edge WebView2 : `--webview-exe-name=SearchHost.exe`
fn option(commande: &str, nom: &str) -> String {
    let Some((_, reste)) = commande.split_once(nom) else { return String::new() };
    match reste.strip_prefix('"') {
        Some(r) => r.split_once('"').map_or("", |x| x.0).to_string(),
        None => reste.split(' ').next().unwrap_or("").trim_end_matches('"').to_string(),
    }
}

// ------------------------------------------------------------ Ce que dit Windows ------

/// Les cartes graphiques, par leur numéro.
fn cartes() -> HashMap<String, Carte> {
    let mut v = HashMap::new();
    unsafe {
        let mut racine = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\DirectX"), None, KEY_READ, &mut racine) != ERROR_SUCCESS {
            return v;
        }
        let racine = Owned::new(racine);
        for i in 0.. {
            let mut cle = [0u16; 256];
            let mut n = cle.len() as u32;
            if RegEnumKeyExW(*racine, i, Some(PWSTR(cle.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            let cle = PCWSTR(cle.as_ptr());
            let nombre = |nom: PCWSTR| {
                let (mut x, mut taille) = (0i64, 8u32);
                let lu = RegGetValueW(*racine, cle, nom, RRF_RT_REG_QWORD, None, Some(&mut x as *mut i64 as *mut c_void), Some(&mut taille));
                (lu == ERROR_SUCCESS).then_some(x)
            };
            let mut nom = [0u16; 512];
            let mut taille = size_of_val(&nom) as u32;
            let lu = RegGetValueW(*racine, cle, w!("Description"), RRF_RT_REG_SZ, None, Some(nom.as_mut_ptr() as *mut c_void), Some(&mut taille));
            if let (Some(numero), ERROR_SUCCESS) = (nombre(w!("AdapterLuid")), lu) {
                v.insert(format!("{:08X}", numero as u32), Carte { nom: etroit(&nom), memoire: nombre(w!("DedicatedVideoMemory")).unwrap_or(0) });
            }
        }
    }
    v
}

/// Ce que donne un compteur, pour chaque programme ou chaque carte.
fn valeurs(compteur: PDH_HCOUNTER) -> Table {
    let format = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000); // nombres à virgule, sans plafond à 100
    let (mut taille, mut nombre) = (0u32, 0u32);
    unsafe {
        PdhGetFormattedCounterArrayW(compteur, format, &mut taille, &mut nombre, None);
        if taille == 0 {
            return vec![];
        }
        // Les noms sont rangés après les valeurs, dans la même place.
        let mut place = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); taille as usize / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() + 1];
        if PdhGetFormattedCounterArrayW(compteur, format, &mut taille, &mut nombre, Some(place.as_mut_ptr())) != 0 {
            return vec![];
        }
        // 0 et 1 : la valeur est bonne.
        let bonnes = place.iter().take(nombre as usize).filter(|v| v.FmtValue.CStatus <= 1);
        bonnes.map(|v| (String::from_utf16_lossy(v.szName.as_wide()), v.FmtValue.Anonymous.doubleValue)).collect()
    }
}

/// Les programmes ouverts, sans le « .exe » de leur nom.
fn noms() -> HashMap<u32, String> {
    let mut v = HashMap::new();
    unsafe {
        let Ok(liste) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let liste = Owned::new(liste);
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut encore = Process32FirstW(*liste, &mut e).is_ok();
        while encore {
            v.insert(e.th32ProcessID, sans_exe(&etroit(&e.szExeFile), e.th32ProcessID));
            encore = Process32NextW(*liste, &mut e).is_ok();
        }
    }
    v
}
/// Un programme sans nom prend son numéro.
fn sans_exe(nom: &str, pid: u32) -> String {
    match nom.rsplit_once('.') {
        _ if nom.is_empty() => pid.to_string(),
        Some((debut, fin)) if fin.eq_ignore_ascii_case("exe") => debut.to_string(),
        _ => nom.to_string(),
    }
}

/// Chemin et ligne de commande. Vides pour les programmes de Windows qui refusent d'être ouverts.
fn decrire(pid: u32) -> (String, String) {
    let (mut chemin, mut commande) = Default::default();
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return (chemin, commande) };
        let p = Owned::new(p);
        let mut nom = [0u16; 1024];
        let mut n = nom.len() as u32;
        if QueryFullProcessImageNameW(*p, PROCESS_NAME_FORMAT(0), PWSTR(nom.as_mut_ptr()), &mut n).is_ok() {
            chemin = etroit(&nom);
        }
        // La taille d'abord. Puis la longueur du texte, son adresse, et le texte lui-même, dans la même place.
        let mut utile = 0u32;
        let _ = NtQueryInformationProcess(*p, ProcessCommandLineInformation, std::ptr::null_mut(), 0, &mut utile);
        if utile == 0 || utile > 1 << 20 {
            return (chemin, commande);
        }
        let mut place = vec![0u64; (utile as usize).max(size_of::<UNICODE_STRING>()).div_ceil(8)];
        if NtQueryInformationProcess(*p, ProcessCommandLineInformation, place.as_mut_ptr() as *mut c_void, utile, &mut utile) == STATUS_SUCCESS {
            let texte = &*(place.as_ptr() as *const UNICODE_STRING);
            if !texte.Buffer.is_null() {
                commande = String::from_utf16_lossy(std::slice::from_raw_parts(texte.Buffer.0, texte.Length as usize / 2));
            }
        }
    }
    (chemin, commande)
}

/// Les programmes qui affichent quelque chose par-dessus tout le reste, et que la souris traverse : c'est ce qui distingue un overlay d'une fenêtre normale.
fn par_dessus() -> Vec<u32> {
    unsafe extern "system" fn une(f: HWND, v: LPARAM) -> BOOL {
        unsafe {
            let style = WINDOW_EX_STYLE(GetWindowLongW(f, GWL_EXSTYLE) as u32);
            if !style.contains(WS_EX_TOPMOST | WS_EX_TRANSPARENT) || !IsWindowVisible(f).as_bool() {
                return TRUE;
            }
            let mut cachee = 0u32;
            if DwmGetWindowAttribute(f, DWMWA_CLOAKED, &mut cachee as *mut u32 as *mut c_void, 4).is_ok() && cachee != 0 {
                return TRUE;
            }
            let mut r = RECT::default();
            if GetWindowRect(f, &mut r).is_ok() && r.right - r.left >= 40 && r.bottom - r.top >= 20 {
                let mut pid = 0;
                GetWindowThreadProcessId(f, Some(&mut pid));
                let trouves = &mut *(v.0 as *mut Vec<u32>);
                if !trouves.contains(&pid) {
                    trouves.push(pid);
                }
            }
            TRUE
        }
    }
    let mut trouves: Vec<u32> = vec![];
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&mut trouves as *mut Vec<u32> as isize)) };
    trouves
}

#[cfg(test)]
mod essais {
    use super::*;
    fn table(v: &[(&str, f64)]) -> Table {
        v.iter().map(|(a, b)| (a.to_string(), *b)).collect()
    }
    fn deux_cartes() -> HashMap<String, Carte> {
        [("0000ECCB".into(), Carte { nom: "Carte Test\t9000".into(), memoire: 16 << 20 }), ("00000001".into(), Carte { nom: "Rendu de base".into(), memoire: 0 })].into()
    }
    fn colonnes(l: &str) -> Vec<&str> {
        l.strip_suffix("\r\n").unwrap().split('\t').collect()
    }
    #[test]
    fn noms_des_compteurs() {
        assert_eq!(decouper("pid_1234_luid_0x00000000_0x0000eccb_phys_0_eng_0_engtype_3D"), Some((1234, "0000ECCB".into(), "3D".into())));
        assert_eq!(decouper("pid_7_luid_0x00000000_0x0000ECCB_phys_0"), Some((7, "0000ECCB".into(), "".into())));
        assert_eq!(decouper("pid_7_luid_0x00000000_0x0000ECCB_phys_0_eng_3_engtype_Video Decode_1").unwrap().2, "Video Decode_1");
        for faux in ["", "_Total", "pid_7", "pid_x_luid_0x00000000_0x0000ECCB", "luid_0x00000000_0x0000ECCB", "pid_7_luid_0x00000000_0x0000EC"] {
            assert_eq!(decouper(faux), None, "{faux}");
        }
        assert_eq!(numero("luid_0x00000000_0x0000eccb_phys_0").as_deref(), Some("0000ECCB"));
    }
    #[test]
    fn page_webview() {
        let o = |c| option(c, "--webview-exe-name=");
        assert_eq!(o("\"C:\\a.exe\" --x --webview-exe-name=SearchHost.exe --y"), "SearchHost.exe");
        assert_eq!(o("a --webview-exe-name=\"Mon appli.exe\" b"), "Mon appli.exe");
        assert_eq!(o("a \"--webview-exe-name=Teams.exe\""), "Teams.exe");
        assert_eq!((o("a --webview-exe-name=\"coupé"), o("a --webview-exe-name="), o("a --b"), o("")), ("".into(), "".into(), "".into(), "".into()));
    }
    #[test]
    fn noms_des_programmes() {
        assert_eq!((sans_exe("dwm.exe", 9), sans_exe("A.B.EXE", 9), sans_exe("Registry", 9), sans_exe("a.scr", 9), sans_exe("", 9)), ("dwm".into(), "A.B".into(), "Registry".into(), "a.scr".into(), "9".into()));
    }
    #[test]
    fn releve() {
        let e = |pid: u32, moteur: &str| format!("pid_{pid}_luid_0x00000000_0x0000ECCB_phys_0_eng_0_engtype_{moteur}");
        let (a, b, c, d) = (e(10, "3D"), e(10, "VideoDecode"), e(11, "3D"), e(12, "3D"));
        let locale = table(&[("pid_12_luid_0x00000000_0x0000ECCB_phys_0", 1000.0), ("pid_10_luid_0x00000000_0x0000ECCB_phys_0", 200.0 * MO), ("pid_13_luid_0x00000000_0x0000ECCB_phys_0", 0.0)]);
        let autre = table(&[("pid_10_luid_0x00000000_0x0000ECCB_phys_0", 3.0 * MO)]);
        let usage = table(&[(&a, 30.0), (&a, 5.25), (&b, 4.0), (&c, 7.0), (&d, 0.04)]);
        let (tous, charges) = trier(&locale, &autre, &usage);
        // Dans l'ordre où Windows les donne.
        assert_eq!(tous.iter().map(|p| (p.pid, p.compte())).collect::<Vec<_>>(), [(12, false), (10, true), (11, true)]);
        let cartes = deux_cartes();
        let l = tous[1].ligne("Jeu", "C:\\Jeu.exe", "x --webview-exe-name=Hote.exe", &cartes, true);
        assert_eq!(l, "P\t10\tJeu\tC:\\Jeu.exe\tHote.exe\tCarte Test 9000\t209715200\t3145728\t35.3\t3D=35.3;VideoDecode=4.0\t1\r\n");
        // Il se sert de la carte sans rien y garder.
        assert_eq!(tous[2].ligne("Autre", "", "", &cartes, false), "P\t11\tAutre\t\t\tCarte Test 9000\t0\t0\t7.0\t3D=7.0\t0\r\n");
        // Seulement par-dessus le reste.
        assert_eq!(colonnes(&Programme { pid: 20, ..Default::default() }.ligne("Overlay", "", "", &cartes, true)).len(), 11);
        assert_eq!(ligne_carte("luid_0x00000000_0x0000ECCB_phys_0", 2.0 * MO + 0.9, &cartes, &charges).unwrap(), "C\tCarte Test 9000\t2097152\t16777216\t42.3\r\n");
        assert_eq!(ligne_carte("luid_0x00000000_0x00000001_phys_0", 0.0, &cartes, &charges), None);
        assert_eq!(ligne_carte("luid_0x00000000_0x00000002_phys_0", 0.0, &cartes, &charges), None);
        let plein = table(&[("0000ECCB3D", 180.0), ("00000001Copy", 300.0)]);
        assert_eq!(colonnes(&ligne_carte("luid_0x00000000_0x0000ECCB_phys_0", 0.0, &cartes, &plein).unwrap()), ["C", "Carte Test 9000", "0", "16777216", "100.0"]);
    }
    /// De vraies fenêtres, loin de l'écran et fermées aussitôt.
    #[test]
    fn overlay() {
        let vu = |sorte: WINDOW_EX_STYLE, montree: WINDOW_STYLE, l, h| unsafe {
            let f = CreateWindowExW(sorte | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("Static"), None, WS_POPUP | montree, -20000, -20000, l, h, None, None, None, None).unwrap();
            let vu = par_dessus().contains(&std::process::id());
            DestroyWindow(f).unwrap();
            vu
        };
        let overlay = WS_EX_TOPMOST | WS_EX_TRANSPARENT;
        assert!(vu(overlay, WS_VISIBLE, 40, 20));
        assert!(!vu(overlay, WS_VISIBLE, 39, 20) && !vu(overlay, WS_VISIBLE, 40, 19), "trop petite");
        assert!(!vu(overlay, WINDOW_STYLE(0), 40, 20), "cachée");
        assert!(!vu(WS_EX_TOPMOST, WS_VISIBLE, 40, 20) && !vu(WS_EX_TRANSPARENT, WS_VISIBLE, 40, 20), "une fenêtre normale");
    }
    /// Une vraie lecture : elle ne change rien.
    #[test]
    fn lecture_reelle() {
        // Un PC sans ces compteurs : rien à vérifier.
        let Ok(g) = Graphique::ouvrir() else { return };
        let texte = g.relever();
        assert!(texte.ends_with("FIN\r\n"));
        for l in texte.split_terminator("\r\n") {
            let n = l.split('\t').count();
            assert!(matches!((&l[..1], n), ("C", 5) | ("P", 11) | ("F", 1)), "{l}");
        }
        let (chemin, commande) = decrire(std::process::id());
        assert!(chemin.to_lowercase().ends_with(".exe") && !commande.is_empty());
        assert_eq!(decrire(4), (String::new(), String::new()));
    }
}
