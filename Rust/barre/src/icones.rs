//! Les icônes du bureau ne bougent jamais à cause de nous.
//!
//! Quand la place libre de l'écran change (la barre de Windows se cache, la nôtre réserve la sienne, l'Explorateur revient), l'Explorateur recalcule
//! l'écart entre ses icônes, puis les raccroche toutes à cette nouvelle grille. Le bon relevé est donc pris avant, gardé sur disque pour chaque
//! disposition d'écrans, et remis après chaque changement qui vient de nous. Un relevé déjà dérangé ne le remplace jamais.
//!
//! Tout se fait dans un programme à part et bref (`--icones`) : l'Explorateur peut être figé, et la barre peut se fermer entre-temps.
use crate::{barre, explorateur, interface, langue, lieux, noter, secours};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// À notre bureau : le relevé gardé a changé, relis-le.
pub const RELIRE: u32 = WM_APP + 2;

/// Où est chaque icône, et comment elles sont montrées.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Releve {
    pub mode: i32,
    pub taille: i32,
    pub drapeaux: u32,
    /// D'une icône à la suivante. Le même que chez l'Explorateur, sinon la dixième colonne est déjà loin de sa place.
    pub pas: (i32, i32),
    pub icones: Vec<(String, i32, i32)>,
}
/// Alignées toutes seules, sur la grille, ou cachées : ce que la personne a choisi dans « Affichage ».
pub const CHOIX: u32 = (FWF_AUTOARRANGE.0 | FWF_SNAPTOGRID.0 | FWF_NOICONS.0) as u32;
impl Releve {
    pub fn texte(&self) -> String {
        let mut t = format!("vue\t{}\t{}\t{}\t{}\t{}\n", self.mode, self.taille, self.drapeaux, self.pas.0, self.pas.1);
        self.icones.iter().for_each(|(n, x, y)| t += &format!("{x}\t{y}\t{n}\n"));
        t
    }
    pub fn lire(t: &str) -> Option<Releve> {
        let mut l = t.lines();
        let mut v = l.next()?.strip_prefix("vue\t")?.split('\t');
        let mut r = Releve { mode: v.next()?.parse().ok()?, taille: v.next()?.parse().ok()?, drapeaux: v.next()?.parse().ok()?, ..Default::default() };
        let mut n = || v.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        r.pas = (n(), n());
        r.icones = l.filter_map(|l| { let mut c = l.splitn(3, '\t'); let (x, y) = (c.next()?.parse().ok()?, c.next()?.parse().ok()?); Some((c.next()?.to_string(), x, y)) }).collect();
        Some(r)
    }
    fn ou(&self, nom: &str) -> Option<(i32, i32)> {
        self.icones.iter().find(|i| i.0 == nom).map(|i| (i.1, i.2))
    }
    fn alignees(&self) -> bool {
        self.drapeaux & FWF_AUTOARRANGE.0 as u32 != 0
    }
}

// ------------------------------------------------------ Un relevé par disposition d'écrans ------

/// Les écrans, le principal d'abord : leur place et leur échelle.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Ecrans(Vec<(RECT, u32)>);
impl Ecrans {
    pub fn ici() -> Ecrans {
        Ecrans(barre::ecrans().into_iter().map(|m| {
            let (mut x, mut y) = (96, 96);
            let _ = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
            (barre::infos(m).rcMonitor, x)
        }).collect())
    }
    fn texte(&self) -> String {
        self.0.iter().map(|(r, e)| format!("{},{},{},{},{e}", r.left, r.top, r.right, r.bottom)).collect::<Vec<_>>().join("|")
    }
    fn lire(t: &str) -> Ecrans {
        Ecrans(t.split('|').filter_map(|e| {
            let v: Vec<i32> = e.split(',').filter_map(|n| n.parse().ok()).collect();
            let [left, top, right, bottom, e] = v[..] else { return None };
            Some((RECT { left, top, right, bottom }, e as u32))
        }).collect())
    }
    /// Les places sont comptées depuis le coin de l'ensemble des écrans.
    fn coin(&self) -> (i32, i32) {
        (self.0.iter().map(|e| e.0.left).min().unwrap_or(0), self.0.iter().map(|e| e.0.top).min().unwrap_or(0))
    }
    fn montre(&self, (x, y): (i32, i32), pas: (i32, i32)) -> bool {
        let c = self.coin();
        let (x, y) = (x + c.0 + pas.0 / 2, y + c.1 + pas.1 / 2);
        self.0.iter().any(|(r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Garde {
    ecrans: Ecrans,
    /// Les icônes ont bien été vues à ces places depuis notre dernier changement.
    sur: bool,
    releve: Releve,
}
fn fichier() -> std::path::PathBuf {
    lieux::donnees().join("icones.tsv")
}
fn lire_gardes(t: &str) -> Vec<Garde> {
    if t.starts_with("vue\t") {
        // Celui d'avant la 0.5.3 : une seule disposition, sans dire laquelle.
        return Releve::lire(t).map(|releve| Garde { ecrans: Ecrans::default(), sur: false, releve }).into_iter().collect();
    }
    format!("\n{t}").split("\necrans\t").skip(1).filter_map(|p| {
        let (tete, reste) = p.split_once('\n')?;
        let (e, sur) = tete.split_once('\t')?;
        Some(Garde { ecrans: Ecrans::lire(e), sur: sur.trim() == "1", releve: Releve::lire(reste)? })
    }).collect()
}
fn ecrire_gardes(v: &[Garde]) -> String {
    v.iter().map(|g| format!("ecrans\t{}\t{}\n{}", g.ecrans.texte(), g.sur as u8, g.releve.texte())).collect()
}
fn gardes() -> Vec<Garde> {
    let lire = |f: std::path::PathBuf| std::fs::read_to_string(f).ok().map(|t| lire_gardes(&t)).filter(|v| !v.is_empty());
    lire(fichier()).or_else(|| lire(lieux::donnees().join("bureau.tsv"))).unwrap_or_default()
}
fn garde_pour(e: &Ecrans) -> Option<Garde> {
    gardes().into_iter().find(|g| g.ecrans == *e)
}
/// Le garde, en tête : le plus récent d'abord, six dispositions au plus.
fn garder(g: Garde) {
    if g.releve.taille <= 0 {
        return;
    }
    let avant = gardes();
    if avant.first() == Some(&g) {
        return;
    }
    let v: Vec<Garde> = std::iter::once(g.clone()).chain(avant.into_iter().filter(|x| x.ecrans != g.ecrans && x.ecrans != Ecrans::default())).take(6).collect();
    // D'un coup : arrêté au milieu, le bon relevé reste entier.
    let neuf = fichier().with_extension(format!("{}.neuf", std::process::id()));
    if let Err(e) = std::fs::write(&neuf, ecrire_gardes(&v)).and_then(|_| std::fs::rename(&neuf, fichier())) {
        let _ = std::fs::remove_file(&neuf);
        noter(&format!("places des icônes du bureau non gardées : {e}"));
    }
}

// ------------------------------------------------------------------- Décider ------

/// Le bon relevé, mis à jour par ce qu'on lit maintenant. Une grille changée sans que la taille des icônes le soit ne vient pas de la personne :
/// ses places sont alors dérangées, et seules les icônes nouvelles y sont prises.
fn fondre(bon: &Releve, lu: &Releve, sur: bool, existe: impl Fn(&str) -> bool) -> Releve {
    // Rien de lu, ou un bureau pas encore rempli.
    if lu.taille <= 0 || lu.icones.is_empty() {
        return bon.clone();
    }
    let intacte = lu.taille != bon.taille || lu.pas == bon.pas && sur;
    let (mut r, autre) = if intacte { (lu.clone(), bon) } else { (Releve { drapeaux: lu.drapeaux, ..bon.clone() }, lu) };
    // Une vue qui se remplit encore n'a pas tout : ce qui manque est gardé, sauf ce qui a été supprimé.
    for i in &autre.icones {
        if r.ou(&i.0).is_none() {
            r.icones.push(i.clone());
        }
    }
    r.icones.retain(|i| lu.ou(&i.0).is_some() || existe(&i.0));
    r
}
fn existe(nom: &str) -> bool {
    nom.starts_with("::") || std::path::Path::new(nom).exists()
}
const TOLERE: i32 = 1;
fn loin(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() > TOLERE || (a.1 - b.1).abs() > TOLERE
}
/// Ce qu'il faut déplacer pour retrouver le bon relevé. Une icône nouvelle qui occupe la place d'une ancienne va sur une case libre.
fn plan(bon: &Releve, lu: &Releve, ecrans: &Ecrans) -> Vec<(String, (i32, i32))> {
    if bon.alignees() {
        return vec![]; // Windows les range lui-même
    }
    let mut v = vec![];
    let mut prises: Vec<(i32, i32)> = lu.icones.iter().filter_map(|i| bon.ou(&i.0)).collect();
    for (n, x, y) in &lu.icones {
        match bon.ou(n) {
            Some(la) if loin(la, (*x, *y)) => v.push((n.clone(), la)),
            Some(_) => {}
            None if occupee(&prises, (*x, *y), bon.pas) => {
                let la = case_libre(&prises, bon, ecrans).unwrap_or((*x, *y));
                prises.push(la);
                v.push((n.clone(), la));
            }
            None => prises.push((*x, *y)),
        }
    }
    v
}
fn occupee(prises: &[(i32, i32)], ici: (i32, i32), pas: (i32, i32)) -> bool {
    prises.iter().any(|p| (p.0 - ici.0).abs() < (pas.0 * 2 / 3).max(8) && (p.1 - ici.1).abs() < (pas.1 * 2 / 3).max(8))
}
/// La première case libre de l'écran principal, colonne après colonne, sur la même grille que les autres.
fn case_libre(prises: &[(i32, i32)], bon: &Releve, ecrans: &Ecrans) -> Option<(i32, i32)> {
    let (px, py) = (bon.pas.0.max(32), bon.pas.1.max(32));
    let (r, _) = *ecrans.0.first()?;
    let c = ecrans.coin();
    let (gx, gy) = bon.icones.first().map_or((0, 0), |i| (i.1, i.2));
    let debut = |d: i32, g: i32, p: i32| d + (g - d).rem_euclid(p);
    let (x0, y0) = (debut(r.left - c.0, gx, px), debut(r.top - c.1, gy, py));
    let (l, h) = (r.right - c.0, r.bottom - c.1);
    (0..).map(|n| x0 + n * px).take_while(|x| x + px <= l).flat_map(|x| (0..).map(move |n| (x, y0 + n * py)).take_while(|p| p.1 + py <= h)).find(|p| !occupee(prises, *p, bon.pas))
}
/// Le même relevé sur d'autres écrans : chaque icône reste où elle est sur le sien, celles d'un écran absent viennent sur le principal.
fn adapter(g: &Garde, ecrans: &Ecrans) -> Releve {
    let mut r = g.releve.clone();
    if g.ecrans == *ecrans || g.ecrans == Ecrans::default() || ecrans.0.is_empty() {
        return r;
    }
    let (a, b) = (g.ecrans.coin(), ecrans.coin());
    r.icones.iter_mut().for_each(|i| (i.1, i.2) = (i.1 + a.0 - b.0, i.2 + a.1 - b.1));
    let base = r.clone();
    let mut prises: Vec<(i32, i32)> = base.icones.iter().map(|i| (i.1, i.2)).filter(|p| ecrans.montre(*p, base.pas)).collect();
    for i in r.icones.iter_mut().filter(|i| !ecrans.montre((i.1, i.2), base.pas)) {
        if let Some(la) = case_libre(&prises, &base, ecrans) {
            (i.1, i.2) = la;
            prises.push(la);
        }
    }
    r
}

// ------------------------------------------------------------ Lire et poser ------

/// Le nom complet d'un élément : le même d'une vue à l'autre.
pub unsafe fn nom_de(d: &IShellFolder, p: *const ITEMIDLIST) -> Option<String> {
    let mut n = Common::STRRET::default();
    d.GetDisplayNameOf(p, SHGDN_FORPARSING, &mut n).ok()?;
    let mut t = PWSTR::null();
    StrRetToStrW(&mut n, Some(p), &mut t).ok()?;
    crate::fenetres::prendre(t)
}
unsafe fn relever(v: &IFolderView2) -> Result<Releve> {
    let mut r = Releve::default();
    let mut mode = FOLDERVIEWMODE::default();
    v.GetViewModeAndIconSize(&mut mode, &mut r.taille)?;
    r.mode = mode.0;
    r.drapeaux = v.GetCurrentFolderFlags()? & CHOIX;
    let mut pas = POINT::default();
    if v.GetSpacing(&mut pas).is_ok() {
        r.pas = (pas.x, pas.y);
    }
    let d: IShellFolder = v.GetFolder()?;
    for n in 0..v.ItemCount(SVGIO_ALLVIEW)? {
        let Ok(p) = v.Item(n) else { continue };
        if let (Some(nom), Ok(ou)) = (nom_de(&d, p), v.GetItemPosition(p)) {
            r.icones.push((nom, ou.x, ou.y));
        }
        CoTaskMemFree(Some(p as _));
    }
    Ok(r)
}
/// La vue du bureau de l'Explorateur, tant qu'il est là.
unsafe fn vue_de_l_explorateur() -> Result<IFolderView2> {
    let f: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let (rien, mut h) = (VARIANT::default(), 0);
    let d = f.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &rien, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
    let n: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
    n.QueryActiveShellView()?.cast()
}
/// Remet cette vue comme dans le relevé. Combien d'icônes ont dû être déplacées, et si toutes celles du relevé sont là.
pub unsafe fn poser(v: &IFolderView2, bon: &Releve, ecrans: &Ecrans) -> Result<(usize, bool)> {
    let mut lu = relever(v)?;
    let mut change = false;
    if bon.taille > 0 {
        if lu.drapeaux != bon.drapeaux {
            v.SetCurrentFolderFlags(CHOIX, bon.drapeaux)?;
            change = true;
        }
        if (lu.mode, lu.taille) != (bon.mode, bon.taille) {
            v.SetViewModeAndIconSize(FOLDERVIEWMODE(bon.mode), bon.taille)?;
            change = true;
        }
    }
    let mut pas = POINT::default();
    if bon.pas.0 > 0 && bon.pas.1 > 0 && v.GetSpacing(&mut pas).is_ok() && (pas.x, pas.y) != bon.pas {
        const ECARTER: u32 = 0x1000 + 53; // LVM_SETICONSPACING : deux nombres, rien à lire chez l'autre
        let vue = v.cast::<IShellView>()?.GetWindow()?;
        if let Ok(l) = FindWindowExW(Some(vue), None, w!("SysListView32"), None) {
            SendMessageTimeoutW(l, ECARTER, WPARAM(0), LPARAM((bon.pas.0 | bon.pas.1 << 16) as isize), SMTO_ABORTIFHUNG, 1000, None);
        }
        change = true;
    }
    if change {
        lu = relever(v)?;
    }
    let voulues = plan(bon, &lu, ecrans);
    if !voulues.is_empty() {
        let d: IShellFolder = v.GetFolder()?;
        let (mut ids, mut ou): (Vec<*const ITEMIDLIST>, Vec<POINT>) = (vec![], vec![]);
        for n in 0..v.ItemCount(SVGIO_ALLVIEW)? {
            let Ok(p) = v.Item(n) else { continue };
            match nom_de(&d, p).and_then(|n| voulues.iter().find(|i| i.0 == n)) {
                Some((_, la)) => {
                    ids.push(p);
                    ou.push(POINT { x: la.0, y: la.1 });
                }
                None => CoTaskMemFree(Some(p as _)),
            }
        }
        let r = if ids.is_empty() { Ok(()) } else { v.SelectAndPositionItems(ids.len() as u32, ids.as_ptr(), Some(ou.as_ptr()), SVSI_POSITIONITEM.0 as u32) };
        ids.iter().for_each(|p| CoTaskMemFree(Some(*p as _)));
        r?;
    }
    Ok((voulues.len(), bon.icones.iter().all(|i| lu.ou(&i.0).is_some())))
}

// --------------------------------------------- Notre bureau : ouvrir et garder ------

/// Pour notre bureau, à son ouverture : le bon relevé, d'après l'Explorateur s'il est encore là et n'a pas été dérangé.
pub unsafe fn pour_notre_bureau(ecrans: &Ecrans) -> Releve {
    let bon = garde_pour(ecrans);
    // En train d'être remises : ce qu'on lirait serait à moitié dérangé.
    let lu = if bon.is_some() && en_cours() {
        None
    } else {
        vue_de_l_explorateur().and_then(|v| relever(&v)).map_err(|e| noter(&format!("icônes de l'Explorateur non lues, le dernier relevé sert : {e}"))).ok().filter(|l| l.taille > 0)
    };
    let r = match (bon, lu) {
        (Some(b), Some(l)) => Garde { releve: fondre(&b.releve, &l, b.sur, existe), ..b },
        (Some(b), None) => return b.releve,
        (None, Some(l)) => Garde { ecrans: ecrans.clone(), sur: true, releve: l },
        (None, None) => return pour_ces_ecrans(ecrans),
    };
    garder(r.clone());
    r.releve
}
/// Le relevé de ces écrans-là, ou le dernier, adapté.
pub fn pour_ces_ecrans(ecrans: &Ecrans) -> Releve {
    garde_pour(ecrans).map(|g| g.releve).or_else(|| gardes().first().map(|g| adapter(g, ecrans))).unwrap_or_default()
}
/// Ce que la personne a déplacé dans notre bureau reste à sa place, et l'Explorateur le retrouvera à son retour.
pub unsafe fn garder_la_notre(v: &IFolderView2, ecrans: &Ecrans, bon: &Releve) -> Option<Releve> {
    let r = fondre(bon, &relever(v).ok()?, true, existe);
    garder(Garde { ecrans: ecrans.clone(), sur: true, releve: r.clone() });
    Some(r)
}

// ------------------------------------------------------- Le programme à part ------

fn nom(quoi: &str) -> HSTRING {
    HSTRING::from(format!("Local\\OptiMonor.Icones.{quoi}"))
}
/// Des icônes sont en train d'être remises.
fn en_cours() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &nom("Seul")).map(|m| CloseHandle(m)).is_ok() }
}
/// Sur un bureau d'essai, la seule vue à trouver serait celle de la personne : elle n'est jamais touchée.
fn permis() -> bool {
    interface::le_vrai_bureau() && unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } == 0
}
fn lancer(quoi: &str) -> Option<std::process::Child> {
    let r = std::env::current_exe().and_then(|e| Command::new(e).args(["--icones", quoi, "--langue", if langue::anglais() { "en" } else { "fr" }, "--donnees"]).arg(lieux::donnees()).creation_flags(CREATE_NO_WINDOW.0).spawn());
    r.map_err(|e| noter(&format!("places des icônes du bureau : {e}"))).ok()
}
/// La dernière fois que ce programme a demandé de les remettre : jusque-là, ce que montre l'Explorateur n'est pas sûr.
static REMISES: Mutex<Option<Instant>> = Mutex::new(None);
/// À appeler avant de changer quoi que ce soit : relève où sont les icônes, en l'attendant `ms` au plus.
pub fn avant(ms: u64) {
    static DERNIER: Mutex<Option<Instant>> = Mutex::new(None);
    if !permis() || interface::tenue() || !interface::explorateur_la() || en_cours() || REMISES.lock().is_ok_and(|r| r.is_some_and(|r| r.elapsed() < Duration::from_secs(10))) {
        return;
    }
    let mut d = DERNIER.lock().unwrap_or_else(|e| e.into_inner());
    if d.is_some_and(|d| d.elapsed() < Duration::from_secs(5)) {
        return;
    }
    if let Some(mut e) = lancer("=avant") {
        let fini = HANDLE(e.as_raw_handle() as _);
        if !explorateur::patienter(ms, Some(fini), || !matches!(e.try_wait(), Ok(None))) {
            // Il lirait des places déjà dérangées.
            let _ = (e.kill(), e.wait());
            noter("places des icônes du bureau non lues à temps : le dernier relevé sert");
        }
    }
    *d = Some(Instant::now());
}
/// À appeler après chaque changement : les icônes reviennent à leur place, et y sont encore quelques secondes plus tard.
pub fn remettre() {
    let s = unsafe { GetShellWindow() };
    if !permis() || !s.is_invalid() && interface::a_nous(s) {
        return;
    }
    let mut d = REMISES.lock().unwrap_or_else(|e| e.into_inner());
    // Plusieurs changements de suite : celui qui tourne déjà regarde encore plusieurs secondes.
    if d.is_some_and(|d| d.elapsed() < Duration::from_millis(1500)) {
        return;
    }
    *d = Some(Instant::now());
    lancer("=remettre");
}
/// L'Explorateur recalcule sa grille quand il veut, dans les secondes qui suivent. En millisecondes, d'un regard au suivant.
const REGARDS: [u32; 7] = [150, 250, 500, 900, 1700, 2500, 3500];
/// `--icones <quoi>`. Un nom de fichier : la personne demande de remettre les places qu'il contient.
pub fn commande(quoi: &str) -> i32 {
    if !permis() {
        return 2;
    }
    unsafe {
        if OleInitialize(None).is_err() {
            return 1;
        }
        let r = match quoi {
            "=avant" => lire_avant(),
            "=remettre" => suivre(),
            f => d_un_fichier(f),
        };
        match r {
            Ok(vrai) => !vrai as i32,
            Err(e) => {
                noter(&format!("icônes du bureau : {e}"));
                1
            }
        }
    }
}
unsafe fn lire_avant() -> Result<bool> {
    if en_cours() {
        return Ok(false);
    }
    let ecrans = Ecrans::ici();
    let lu = relever(&vue_de_l_explorateur()?)?;
    // Rien de changé par nous : ce que montre l'Explorateur est ce que la personne a voulu.
    let propre = secours::etat_note().is_none() && !secours::interface_notee() && !explorateur::barres().iter().any(|f| explorateur::vide(*f));
    garder(match garde_pour(&ecrans) {
        Some(b) if !propre || !b.sur => Garde { releve: fondre(&b.releve, &lu, b.sur, existe), ..b },
        _ => Garde { ecrans, sur: true, releve: lu },
    });
    Ok(true)
}
/// Un seul à la fois : un second dit au premier de recommencer.
unsafe fn suivre() -> Result<bool> {
    let encore = CreateEventW(None, false, false, &nom("Encore"))?;
    let _seul = CreateMutexW(None, true, &nom("Seul"))?;
    if GetLastError() == ERROR_ALREADY_EXISTS {
        return SetEvent(encore).map(|_| true);
    }
    let debut = Instant::now();
    let (mut n, mut remises, mut calmes, mut dernier) = (0, 0, 0, None::<Garde>);
    while n < REGARDS.len() {
        if WaitForSingleObject(encore, REGARDS[n]) == WAIT_OBJECT_0 {
            (n, calmes) = (0, 0);
            continue;
        }
        // Notre bureau tient les icônes : ce n'est plus à l'Explorateur.
        let s = GetShellWindow();
        if !s.is_invalid() && interface::a_nous(s) {
            return Ok(true);
        }
        let ecrans = Ecrans::ici();
        let vue = match vue_de_l_explorateur() {
            Ok(v) => v,
            // Il revient à peine : son bureau s'ouvre après sa barre.
            Err(_) if debut.elapsed() < Duration::from_secs(40) => continue,
            Err(e) => return Err(e),
        };
        n += 1;
        let Some(mut bon) = garde_pour(&ecrans) else { continue };
        let lu = relever(&vue)?;
        let ecart = plan(&bon.releve, &lu, &ecrans).len();
        // Déjà vues à leur place, la grille n'a pas changé, et une ou deux sont ailleurs : c'est la personne.
        if calmes > 0 && lu.pas == bon.releve.pas && (1..=2).contains(&ecart) {
            bon.releve = fondre(&bon.releve, &lu, true, existe);
            garder(bon.clone());
        } else if ecart > 0 || lu.pas != bon.releve.pas || (lu.taille, lu.drapeaux) != (bon.releve.taille, bon.releve.drapeaux) {
            remises += poser(&vue, &bon.releve, &ecrans)?.0;
            calmes = 0;
        } else {
            calmes += 1;
        }
        dernier = Some(bon);
    }
    let Some(bon) = dernier else { return Ok(true) };
    if remises > 0 {
        noter(&format!("Windows avait déplacé des icônes du bureau : {remises} déplacements défaits"));
    }
    if calmes == 0 {
        noter("les icônes du bureau ne tiennent pas à leur place : le bon relevé est gardé pour le prochain essai");
    }
    garder(Garde { sur: calmes > 0, ..bon });
    Ok(calmes > 0)
}
/// Remet les places gardées dans un fichier. Celles d'avant vont dans `icones-avant.tsv`, pour pouvoir revenir en arrière.
unsafe fn d_un_fichier(f: &str) -> Result<bool> {
    let ecrans = Ecrans::ici();
    let v = std::fs::read_to_string(f).map(|t| lire_gardes(&t)).unwrap_or_default();
    let Some(voulu) = v.iter().find(|g| g.ecrans == ecrans).or(v.first()) else {
        noter("--icones : ce fichier ne contient pas de places d'icônes");
        return Ok(false);
    };
    let mut r = adapter(voulu, &ecrans);
    let s = GetShellWindow();
    let la_notre = !s.is_invalid() && interface::a_nous(s);
    let maintenant = if la_notre { garde_pour(&ecrans).map(|g| g.releve) } else { Some(relever(&vue_de_l_explorateur()?)?) };
    let Some(m) = maintenant.filter(|m| std::fs::write(lieux::donnees().join("icones-avant.tsv"), m.texte()).is_ok()) else {
        noter("--icones : les places d'avant n'ont pas pu être gardées, rien n'est changé");
        return Ok(false);
    };
    // Celles que le fichier ne connaît pas iront sur une case libre si leur place est prise.
    let connues = r.icones.len();
    let prises: Vec<(i32, i32)> = r.icones.iter().map(|i| (i.1, i.2)).collect();
    for i in m.icones {
        if r.icones[..connues].iter().all(|x| x.0 != i.0) && !occupee(&prises, (i.1, i.2), r.pas) {
            r.icones.push(i);
        }
    }
    garder(Garde { ecrans, sur: true, releve: r });
    if la_notre {
        PostMessageW(Some(s), RELIRE, WPARAM(0), LPARAM(0))?;
        return Ok(true);
    }
    suivre()
}

#[cfg(test)]
mod essais {
    use super::*;
    fn e(v: &[(i32, i32, i32, i32)]) -> Ecrans {
        Ecrans(v.iter().map(|r| (RECT { left: r.0, top: r.1, right: r.2, bottom: r.3 }, 96)).collect())
    }
    fn r(pas: (i32, i32), v: &[(&str, i32, i32)]) -> Releve {
        Releve { mode: 1, taille: 48, drapeaux: 4, pas, icones: v.iter().map(|i| (i.0.to_string(), i.1, i.2)).collect() }
    }
    #[test]
    fn releve_garde() {
        let r = Releve { mode: 1, taille: 48, drapeaux: 5, pas: (78, 98), icones: vec![("C:\\é\\a b.lnk".into(), 21, -3), ("::{645FF040-5081-101B-9F08-00AA002F954E}".into(), 0, 98)] };
        assert_eq!(Releve::lire(&r.texte()), Some(r.clone()));
        assert_eq!(Releve::lire(""), None);
        assert_eq!(Releve::lire("vue\t1\t48"), None);
        let g = [Garde { ecrans: e(&[(0, 0, 2560, 1440), (-1920, 100, 0, 1180)]), sur: true, releve: r.clone() }, Garde { ecrans: e(&[(0, 0, 2560, 1440)]), sur: false, releve: r.clone() }];
        assert_eq!(lire_gardes(&ecrire_gardes(&g)), g);
        assert_eq!(lire_gardes(&r.texte())[0].releve, r, "le fichier d'avant se lit aussi");
        assert!(lire_gardes("").is_empty() && lire_gardes("n'importe quoi\n").is_empty());
    }
    #[test]
    fn un_releve_derange_n_efface_rien() {
        let bon = r((94, 85), &[("a", 0, 0), ("b", 0, 85), ("c", 94, 850)]);
        let derange = r((94, 83), &[("a", 0, 0), ("b", 0, 83), ("c", 94, 830), ("neuve", 188, 0)]);
        let m = fondre(&bon, &derange, true, |_| true);
        assert_eq!((m.pas, m.ou("c"), m.ou("neuve")), ((94, 85), Some((94, 850)), Some((188, 0))));
        // La même grille : c'est la personne qui a déplacé, supprimé, ajouté.
        let elle = r((94, 85), &[("a", 470, 85), ("b", 0, 85)]);
        let m = fondre(&bon, &elle, true, |n| n != "c");
        assert_eq!((m.ou("a"), m.ou("c")), (Some((470, 85)), None));
        assert_eq!(fondre(&bon, &elle, true, |_| true).ou("c"), Some((94, 850)), "la vue se remplit encore");
        assert_eq!(fondre(&bon, &elle, false, |_| true).ou("a"), Some((0, 0)), "places jamais vérifiées : le bon reste");
        // Elle a choisi de plus grandes icônes : la grille change avec.
        let grandes = Releve { taille: 96, ..r((150, 140), &[("a", 0, 0), ("b", 0, 140), ("c", 150, 0)]) };
        assert_eq!(fondre(&bon, &grandes, true, |_| true), grandes);
        assert_eq!(fondre(&bon, &Releve::default(), true, |_| true), bon, "rien de lu");
        assert_eq!(fondre(&bon, &r((94, 85), &[]), true, |_| true), bon, "bureau pas encore rempli");
        assert!(fondre(&r((94, 85), &[]), &r((94, 85), &[]), true, |_| true).icones.is_empty(), "bureau vide");
    }
    #[test]
    fn ce_qu_il_faut_deplacer() {
        let un = e(&[(0, 0, 1920, 1080)]);
        let bon = r((94, 85), &[("a", 0, 0), ("b", 0, 85)]);
        assert!(plan(&bon, &r((94, 85), &[("a", 0, 1), ("b", 0, 85)]), &un).is_empty());
        assert_eq!(plan(&bon, &r((94, 85), &[("a", 0, 0), ("b", 0, 83), ("n", 0, 83)]), &un), [("b".to_string(), (0, 85)), ("n".to_string(), (0, 170))], "l'icône nouvelle laisse la place");
        let auto = Releve { drapeaux: 5, ..bon.clone() };
        assert!(plan(&auto, &r((94, 83), &[("a", 0, 83)]), &un).is_empty(), "rangement automatique : rien à placer");
        assert!(plan(&r((94, 85), &[]), &r((94, 85), &[("n", 0, 0)]), &un).is_empty());
    }
    #[test]
    fn un_ecran_s_eteint() {
        // Le deuxième est à gauche, en négatif : les places se comptent depuis son coin à lui.
        let deux = e(&[(0, 0, 2560, 1440), (-1920, 0, 0, 1080)]);
        let un = e(&[(0, 0, 2560, 1440)]);
        let g = Garde { ecrans: deux.clone(), sur: true, releve: r((100, 100), &[("ici", 1920, 0), ("la", 100, 300)]) };
        let a = adapter(&g, &un);
        assert_eq!(a.ou("ici"), Some((0, 0)));
        let la = a.ou("la").unwrap();
        assert!(un.montre(la, a.pas) && la != (0, 0), "{la:?}");
        assert_eq!(adapter(&g, &deux), g.releve);
    }
    /// Lit seulement, et ne dit que des nombres.
    #[test]
    #[ignore = "demande le vrai bureau de Windows"]
    fn releve_du_vrai_bureau() {
        unsafe {
            OleInitialize(None).unwrap();
            let r = vue_de_l_explorateur().and_then(|v| relever(&v)).unwrap();
            println!("{} icônes, écart {:?}, taille {}, réglages {}", r.icones.len(), r.pas, r.taille, r.drapeaux);
            assert!(r.taille > 0);
        }
    }
}
