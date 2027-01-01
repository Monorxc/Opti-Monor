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
    fn cachees(&self) -> bool {
        self.drapeaux & FWF_NOICONS.0 as u32 != 0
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
    /// Le bon : là où la personne les a mises.
    releve: Releve,
    /// Ce que montrait la vue la dernière fois, une fois remise. Une icône restée là n'a pas été touchée ; une autre l'a été par la personne.
    vues: Option<Releve>,
    /// Faux pendant une remise : ce que montre la vue ne veut encore rien dire.
    sur: bool,
}
fn fichier() -> std::path::PathBuf {
    lieux::donnees().join("icones.tsv")
}
fn lire_gardes(t: &str) -> Vec<Garde> {
    if t.starts_with("vue\t") {
        // Celui d'avant la 0.5.3 : une seule disposition, sans dire laquelle.
        return Releve::lire(t).map(|releve| Garde { ecrans: Ecrans::default(), releve, vues: None, sur: false }).into_iter().collect();
    }
    format!("\n{t}").split("\necrans\t").skip(1).filter_map(|p| {
        let (tete, reste) = p.split_once('\n')?;
        let (e, sur) = tete.split_once('\t')?;
        let (bon, vues) = reste.split_once("\nvue\t").map_or((reste, None), |(a, b)| (a, Releve::lire(&format!("vue\t{b}"))));
        Some(Garde { ecrans: Ecrans::lire(e), releve: Releve::lire(bon)?, vues, sur: sur.trim() == "1" })
    }).collect()
}
fn ecrire_gardes(v: &[Garde]) -> String {
    v.iter().map(|g| format!("ecrans\t{}\t{}\n{}{}", g.ecrans.texte(), g.sur as u8, g.releve.texte(), g.vues.as_ref().map(Releve::texte).unwrap_or_default())).collect()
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

/// Le bon relevé, mis à jour par ce qu'on lit maintenant. `vues` : où elles étaient la dernière fois, si c'est sûr. Une grille changée depuis,
/// sans que la taille des icônes le soit, ne vient pas de la personne : seules les icônes nouvelles sont alors prises.
fn fondre(bon: &Releve, vues: Option<&Releve>, lu: &Releve, existe: impl Fn(&str) -> bool) -> Releve {
    // Rien de lu, ou un bureau pas encore rempli.
    if lu.taille <= 0 || lu.icones.is_empty() {
        return bon.clone();
    }
    // Cachées, elles n'ont plus de place : seul ce choix est retenu.
    if lu.cachees() {
        return Releve { drapeaux: lu.drapeaux, ..bon.clone() };
    }
    // Elle a choisi des icônes plus grandes ou plus petites.
    let mut r = if lu.taille != bon.taille { lu.clone() } else { Releve { drapeaux: lu.drapeaux, ..bon.clone() } };
    for (n, x, y) in &lu.icones {
        let ici = (*x, *y);
        let touchee = vues.filter(|v| v.pas == lu.pas && !v.cachees()).is_some_and(|v| v.ou(n).is_none_or(|la| loin(la, ici)));
        match r.icones.iter_mut().find(|i| i.0 == *n) {
            Some(i) if touchee => (i.1, i.2) = ici,
            Some(_) => {}
            None => r.icones.push((n.clone(), *x, *y)),
        }
    }
    // Une vue qui se remplit encore n'a pas tout : ce qui manque est gardé, sauf ce qui a été supprimé.
    r.icones.retain(|i| lu.ou(&i.0).is_some() || existe(&i.0));
    r
}
/// Absent, mais avec un dossier « Bureau » qui répond : il a été supprimé. Sinon c'est son disque qui manque, le temps d'un instant peut-être.
fn existe(nom: &str) -> bool {
    let f = std::path::Path::new(nom);
    nom.starts_with("::") || f.try_exists().unwrap_or(true) || !f.parent().is_some_and(|d| d.is_dir())
}
const TOLERE: i32 = 1;
fn loin(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() > TOLERE || (a.1 - b.1).abs() > TOLERE
}
/// Ce qu'il faut déplacer pour retrouver le bon relevé. Une icône nouvelle qui occupe la place d'une ancienne va sur une case libre.
fn plan(bon: &Releve, lu: &Releve, ecrans: &Ecrans) -> Vec<(String, (i32, i32))> {
    if bon.alignees() || bon.cachees() || lu.cachees() {
        return vec![]; // Windows les range lui-même, ou rien ne se voit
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
/// La liste des fenêtres de l'Explorateur, tenue par un petit programme de Windows (`rundll32`) qui s'arrête quand plus personne ne s'en sert.
/// Ouverte puis lâchée pendant que l'Explorateur s'ouvre, elle peut s'arrêter au moment où il s'y inscrit : il ne le refait pas.
unsafe fn fenetres_de_l_explorateur() -> Result<IShellWindows> {
    CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)
}
/// La vue du bureau de l'Explorateur, tant qu'il est là.
unsafe fn vue_de_l_explorateur() -> Result<IFolderView2> {
    let debut = Instant::now();
    while !inscrit() {
        if !interface::explorateur_la() || debut.elapsed() > Duration::from_secs(8) {
            return Err(Error::new(E_FAIL, "l'Explorateur n'est pas là"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    vue_parmi(&fenetres_de_l_explorateur()?)
}
unsafe fn vue_parmi(f: &IShellWindows) -> Result<IFolderView2> {
    let (rien, mut h) = (VARIANT::default(), 0);
    let d = f.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &rien, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH).map_err(|e| {
        // Il répond « rien trouvé » sans erreur.
        if e.code().is_ok() { Error::new(E_FAIL, format!("l'Explorateur n'annonce pas son bureau ({} fenêtres connues)", f.Count().unwrap_or(-1))) } else { e }
    })?;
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
    if let Some(b) = bon.as_ref().filter(|_| en_cours()) {
        return b.releve.clone();
    }
    // Un autre bureau à nous est devant : il vient de noter les siennes, et l'Explorateur n'est pas là.
    if !interface::nos_bureaux().is_empty() {
        return pour_ces_ecrans(ecrans);
    }
    let lu = vue_de_l_explorateur().and_then(|v| relever(&v)).map_err(|e| noter(&format!("icônes de l'Explorateur non lues, le dernier relevé sert : {e}"))).ok().filter(|l| l.taille > 0);
    let Some(lu) = lu else { return pour_ces_ecrans(ecrans) };
    let releve = bon.map_or_else(|| lu.clone(), |b| fondre(&b.releve, b.vues.as_ref().filter(|_| b.sur), &lu, existe));
    garder(Garde { ecrans: ecrans.clone(), releve: releve.clone(), vues: Some(lu), sur: true });
    releve
}
/// Le relevé de ces écrans-là, ou le dernier, adapté.
pub fn pour_ces_ecrans(ecrans: &Ecrans) -> Releve {
    garde_pour(ecrans).map(|g| g.releve).or_else(|| gardes().first().map(|g| adapter(g, ecrans))).unwrap_or_default()
}
/// Ce que montre notre bureau maintenant.
pub unsafe fn voir(v: &IFolderView2) -> Option<Releve> {
    relever(v).ok()
}
/// Ce que la personne a déplacé dans notre bureau reste à sa place, et l'Explorateur le retrouvera à son retour. Le bon relevé, et ce qui se voit.
pub unsafe fn garder_la_notre(v: &IFolderView2, ecrans: &Ecrans, bon: &Releve, vues: &Releve) -> Option<(Releve, Releve)> {
    let lu = relever(v).ok()?;
    let r = fondre(bon, Some(vues), &lu, existe);
    garder(Garde { ecrans: ecrans.clone(), releve: r.clone(), vues: Some(lu.clone()), sur: true });
    Some((r, lu))
}

// ------------------------------------------------------- Le programme à part ------

fn partage(quoi: &str) -> HSTRING {
    HSTRING::from(format!("Local\\OptiMonor.Icones.{quoi}"))
}
/// Des icônes sont en train d'être remises.
fn en_cours() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &partage("seul")).map(|m| CloseHandle(m)).is_ok() }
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
/// Le temps laissé à l'Explorateur, depuis son lancement, pour s'inscrire dans la liste des fenêtres. En secondes.
const INSCRIT: i64 = 5;
/// Il est là, et depuis assez longtemps pour qu'on ouvre cette liste sans gêner son inscription.
fn inscrit() -> bool {
    interface::explorateur_la() && crate::traycompact::age(interface::programme(unsafe { GetShellWindow() })).is_some_and(|a| a >= INSCRIT)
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
    let releve = match garde_pour(&ecrans) {
        None => lu.clone(),
        // Une remise coupée net, il y a peu : ces places-là peuvent être dérangées.
        Some(b) if !b.sur && !ancien_de(Duration::from_secs(86400)) => fondre(&b.releve, None, &lu, existe),
        // Sa grille a changé sans nous.
        Some(b) if propre && b.vues.as_ref().is_none_or(|v| v.pas != lu.pas) => lu.clone(),
        Some(b) => fondre(&b.releve, b.vues.as_ref(), &lu, existe),
    };
    garder(Garde { ecrans, releve, vues: Some(lu), sur: true });
    Ok(true)
}
fn ancien_de(d: Duration) -> bool {
    std::fs::metadata(fichier()).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e > d))
}
/// « --quitter » attend que plus rien d'ici ne tourne, pour qu'une mise à jour puisse remplacer le programme. Les icônes sont alors remises
/// avec une surveillance plus courte ; et si l'Explorateur tarde trop, le bon relevé reste gardé pour la prochaine fois.
pub struct Presse {
    presse: HANDLE,
    fini: HANDLE,
}
impl Presse {
    pub fn nouveau() -> Result<Presse> {
        unsafe { Ok(Presse { presse: CreateEventW(None, true, false, &partage("presse"))?, fini: CreateEventW(None, true, false, &partage("fini"))? }) }
    }
    pub fn presser(&self) {
        let _ = unsafe { SetEvent(self.presse) };
    }
    pub fn finir(&self) {
        let _ = unsafe { SetEvent(self.fini) };
    }
    fn est_presse(&self) -> bool {
        unsafe { WaitForSingleObject(self.presse, 0) == WAIT_OBJECT_0 }
    }
}
impl Drop for Presse {
    fn drop(&mut self) {
        let _ = unsafe { (CloseHandle(self.presse), CloseHandle(self.fini)) };
    }
}
/// Un seul à la fois : un second dit au premier de recommencer.
unsafe fn suivre() -> Result<bool> {
    let encore = CreateEventW(None, false, false, &partage("encore"))?;
    let presse = Presse::nouveau()?;
    // Un Explorateur occupé ne répond pas, et nous resterions à l'attendre.
    std::thread::spawn(|| {
        if let Ok(p) = Presse::nouveau() {
            unsafe { WaitForSingleObject(p.fini, INFINITE) };
            std::thread::sleep(Duration::from_millis(250));
            std::process::exit(1);
        }
    });
    let _seul = CreateMutexW(None, true, &partage("seul"))?;
    if GetLastError() == ERROR_ALREADY_EXISTS {
        return SetEvent(encore).map(|_| true);
    }
    let debut = Instant::now();
    let (mut n, mut remises, mut calmes, mut dernier) = (0, 0, 0, None::<Garde>);
    // La liste des fenêtres de l'Explorateur, gardée d'un regard à l'autre.
    let mut liste = None::<(IShellWindows, Instant)>;
    // Ce qui n'a pas voulu prendre sa place, et combien de fois de suite.
    let (mut reste, mut refus): (Vec<(String, (i32, i32))>, u32) = (vec![], 0);
    if let Some(g) = garde_pour(&Ecrans::ici()).filter(|g| g.sur) {
        garder(Garde { sur: false, ..g });
    }
    while n < REGARDS.len() {
        if presse.est_presse() && calmes > 3 {
            break;
        }
        let attente = if presse.est_presse() { REGARDS[n].min(250) } else { REGARDS[n] };
        match WaitForMultipleObjects(&[presse.fini, encore], false, attente) {
            WAIT_OBJECT_0 if calmes > 0 => break,
            // Le relevé reste marqué comme à remettre.
            WAIT_OBJECT_0 => return Ok(false),
            e if e.0 == WAIT_OBJECT_0.0 + 1 => {
                (n, calmes, refus) = (0, 0, 0);
                continue;
            }
            _ => {}
        }
        // Notre bureau tient les icônes : ce n'est plus à l'Explorateur.
        let s = GetShellWindow();
        if !s.is_invalid() && interface::a_nous(s) {
            return Ok(true);
        }
        // Il revient à peine : son bureau s'ouvre après sa barre, et il s'inscrit ensuite.
        if !inscrit() {
            liste = None;
            if debut.elapsed() < Duration::from_secs(40) {
                continue;
            }
            return Err(Error::new(E_FAIL, "l'Explorateur n'est pas revenu"));
        }
        let ecrans = Ecrans::ici();
        // Celle-là ne le connaît pas : peut-être que la suivante, si.
        if liste.as_ref().is_some_and(|l| l.1.elapsed() > Duration::from_secs(8)) {
            liste = None;
        }
        if liste.is_none() {
            liste = fenetres_de_l_explorateur().ok().map(|f| (f, Instant::now()));
        }
        let (vue, lu) = match liste.as_ref().ok_or_else(Error::empty).and_then(|l| vue_parmi(&l.0)).and_then(|v| relever(&v).map(|l| (v, l))) {
            Ok(v) => v,
            Err(_) if debut.elapsed() < Duration::from_secs(40) => continue,
            Err(e) => return Err(e),
        };
        if let Some(l) = liste.as_mut() {
            l.1 = Instant::now();
        }
        n += 1;
        let Some(mut bon) = garde_pour(&ecrans) else { continue };
        let ecart = plan(&bon.releve, &lu, &ecrans);
        let grille = lu.pas != bon.releve.pas || (lu.taille, lu.drapeaux) != (bon.releve.taille, bon.releve.drapeaux);
        let bougees = dernier.as_ref().and_then(|d| d.vues.as_ref()).map_or(0, |v| lu.icones.iter().filter(|i| v.ou(&i.0).is_some_and(|la| loin(la, (i.1, i.2)))).count());
        if calmes > 0 && !grille && (1..=2).contains(&bougees) {
            // Plus rien ne bougeait, et une ou deux viennent d'aller ailleurs : c'est la personne.
            bon.releve = fondre(&bon.releve, dernier.as_ref().and_then(|d| d.vues.as_ref()), &lu, existe);
        } else if grille || !ecart.is_empty() && !(ecart == reste && refus >= 2) {
            refus = if !grille && ecart == reste { refus + 1 } else { 0 };
            remises += poser(&vue, &bon.releve, &ecrans).unwrap_or_default().0;
            (reste, calmes) = (ecart, 0);
        } else {
            calmes += 1;
        }
        bon.vues = Some(lu);
        garder(bon.clone());
        dernier = Some(bon);
    }
    let Some(bon) = dernier else { return Ok(true) };
    if remises > 0 {
        noter(&format!("Windows avait déplacé des icônes du bureau : {remises} déplacements défaits"));
    }
    if refus >= 2 && !reste.is_empty() {
        noter(&format!("{} icônes du bureau ne tiennent pas exactement à leur place chez l'Explorateur : elle est gardée pour la suite", reste.len()));
    } else if calmes == 0 {
        noter("les icônes du bureau bougent encore : leurs places sont gardées pour le prochain essai");
    }
    garder(Garde { sur: true, ..bon });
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
    garder(Garde { ecrans, releve: r, vues: None, sur: true });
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
        let g = [Garde { ecrans: e(&[(0, 0, 2560, 1440), (-1920, 100, 0, 1180)]), releve: r.clone(), vues: Some(Releve { taille: 32, ..r.clone() }), sur: true }, Garde { ecrans: e(&[(0, 0, 2560, 1440)]), releve: r.clone(), vues: None, sur: false }];
        assert_eq!(lire_gardes(&ecrire_gardes(&g)), g);
        assert_eq!(lire_gardes(&r.texte())[0].releve, r, "le fichier d'avant se lit aussi");
        assert!(lire_gardes("").is_empty() && lire_gardes("n'importe quoi\n").is_empty());
    }
    #[test]
    fn un_disque_absent_un_instant_n_efface_rien() {
        let ici = std::env::temp_dir().join(format!("optimonor-icones-{}", std::process::id()));
        std::fs::create_dir_all(&ici).unwrap();
        std::fs::write(ici.join("la"), "x").unwrap();
        let dedans = |n: &str| ici.join(n).to_string_lossy().into_owned();
        let (la, partie, corbeille) = (dedans("la"), dedans("partie"), "::{645FF040-5081-101B-9F08-00AA002F954E}");
        let bon = r((94, 85), &[(&la, 0, 0), (&partie, 0, 85), (corbeille, 0, 170)]);
        let vue = r((94, 85), &[(corbeille, 0, 170)]);
        let m = fondre(&bon, Some(&bon), &vue, existe);
        assert_eq!((m.ou(&la), m.ou(&partie)), (Some((0, 0)), None), "son dossier répond : absente, elle a été supprimée");
        std::fs::remove_dir_all(&ici).unwrap();
        let m = fondre(&bon, Some(&bon), &vue, existe);
        assert_eq!((m.ou(&la), m.ou(&partie)), (Some((0, 0)), Some((0, 85))), "le dossier Bureau lui-même manque : rien n'est supprimé");
    }
    #[test]
    fn un_releve_derange_n_efface_rien() {
        let bon = r((94, 85), &[("a", 0, 0), ("b", 0, 85), ("c", 94, 850)]);
        let derange = r((94, 83), &[("a", 0, 0), ("b", 0, 83), ("c", 94, 830), ("neuve", 188, 0)]);
        let m = fondre(&bon, Some(&bon), &derange, |_| true);
        assert_eq!((m.pas, m.ou("c"), m.ou("neuve")), ((94, 85), Some((94, 850)), Some((188, 0))));
        // La même grille : c'est la personne qui a déplacé, supprimé, ajouté.
        let elle = r((94, 85), &[("a", 470, 85), ("b", 0, 85)]);
        let m = fondre(&bon, Some(&bon), &elle, |n| n != "c");
        assert_eq!((m.ou("a"), m.ou("c")), (Some((470, 85)), None));
        assert_eq!(fondre(&bon, Some(&bon), &elle, |_| true).ou("c"), Some((94, 850)), "la vue se remplit encore");
        assert_eq!(fondre(&bon, None, &elle, |_| true).ou("a"), Some((0, 0)), "rien de sûr : le bon reste");
        // « b » n'avait pas pu prendre sa place chez l'Explorateur, et n'a pas été touchée depuis : sa bonne place reste la sienne.
        let vues = r((94, 85), &[("a", 0, 0), ("b", 94, 0), ("c", 94, 850)]);
        let m = fondre(&bon, Some(&vues), &r((94, 85), &[("a", 0, 0), ("b", 94, 0), ("c", 188, 850)]), |_| true);
        assert_eq!((m.ou("b"), m.ou("c")), (Some((0, 85)), Some((188, 850))));
        // Elle a choisi de plus grandes icônes : la grille change avec.
        let grandes = Releve { taille: 96, ..r((150, 140), &[("a", 0, 0), ("b", 0, 140), ("c", 150, 0)]) };
        assert_eq!(fondre(&bon, Some(&bon), &grandes, |_| true), grandes);
        assert_eq!(fondre(&bon, None, &Releve::default(), |_| true), bon, "rien de lu");
        let cachees = Releve { drapeaux: 4 | FWF_NOICONS.0 as u32, ..elle.clone() };
        assert_eq!(fondre(&bon, Some(&bon), &cachees, |_| true), Releve { drapeaux: cachees.drapeaux, ..bon.clone() }, "cachées : leurs places ne veulent rien dire");
        assert!(plan(&bon, &cachees, &e(&[(0, 0, 1000, 1000)])).is_empty());
        assert_eq!(fondre(&bon, Some(&bon), &r((94, 85), &[]), |_| true), bon, "bureau pas encore rempli");
        assert!(fondre(&r((94, 85), &[]), None, &r((94, 85), &[]), |_| true).icones.is_empty(), "bureau vide");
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
        let g = Garde { ecrans: deux.clone(), vues: None, sur: true, releve: r((100, 100), &[("ici", 1920, 0), ("la", 100, 300)]) };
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
