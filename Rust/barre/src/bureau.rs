//! Le bureau de Windows, tenu par nous pendant que l'Explorateur n'est plus là : le fond d'écran et les vraies icônes.
//!
//! C'est un programme à part (`--bureau`) : les menus du clic droit chargent les extensions d'autres programmes, et l'une d'elles peut
//! planter. La barre le rouvre alors, et ne tombe pas avec lui. Les icônes sont celles de Windows, montrées par sa propre vue de dossier
//! (`IShellView`) : ouvrir, clic droit, renommer, glisser et déposer sont les siens. Rien n'est écrit dans les réglages du bureau de Windows.
use crate::{dossier, lieux, noter, M_BUREAU};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Controls::TBBUTTON;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

windows_core::link!("user32.dll" "system" fn SetShellWindow(f: HWND) -> BOOL);

/// Ce que le bureau dit à la barre par `M_BUREAU`. Zéro : il s'est arrêté.
pub const PRET: usize = 1;
pub const TENU: usize = 2;
pub const REFUSE: usize = 3;
/// Par le même message, mais de Windows : l'Explorateur s'est arrêté.
pub const PLUS_D_EXPLORATEUR: usize = 4;
/// Windows relance l'Explorateur quand le programme qui tient l'interface s'arrête, sauf s'il finit avec ce code, comme l'Explorateur
/// quand on le quitte. Sans ça, deux Explorateurs s'ouvriraient à la fois : le sien et le nôtre.
pub const FIN_VOULUE: i32 = 1;
/// La barre : l'Explorateur est parti, à toi.
pub const PRENDRE: u32 = WM_APP + 1;
/// Ce qui le distingue de celui de l'Explorateur, vu d'un autre programme. Le nom de sa fenêtre est le même : beaucoup de programmes
/// reconnaissent le bureau à ce nom, les jeux en plein écran surtout.
pub const MARQUE: PCWSTR = w!("OptiMonor.Bureau");
const CLASSE: PCWSTR = w!("Progman");
const T_OUBLIER: usize = 1;
const T_RANGER: usize = 2;
/// Windows remplit la vue petit à petit : les icônes sont remises à leur place plusieurs fois, en millisecondes.
const RANGEMENTS: [u32; 4] = [150, 500, 1500, 4000];

/// Où est chaque icône, et comment elles sont montrées.
#[derive(Clone, Debug, Default, PartialEq)]
struct Releve {
    mode: i32,
    taille: i32,
    drapeaux: u32,
    /// D'une icône à la suivante. Le même que chez l'Explorateur, sinon la dixième colonne est déjà loin de sa place.
    pas: (i32, i32),
    icones: Vec<(String, i32, i32)>,
}
/// Alignées toutes seules, sur la grille, ou cachées : ce que la personne a choisi dans « Affichage ».
const CHOIX: u32 = (FWF_AUTOARRANGE.0 | FWF_SNAPTOGRID.0 | FWF_NOICONS.0) as u32;
impl Releve {
    fn texte(&self) -> String {
        let mut t = format!("vue\t{}\t{}\t{}\t{}\t{}\n", self.mode, self.taille, self.drapeaux, self.pas.0, self.pas.1);
        self.icones.iter().for_each(|(n, x, y)| t += &format!("{x}\t{y}\t{n}\n"));
        t
    }
    fn lire(t: &str) -> Option<Releve> {
        let mut l = t.lines();
        let mut v = l.next()?.strip_prefix("vue\t")?.split('\t');
        let mut r = Releve { mode: v.next()?.parse().ok()?, taille: v.next()?.parse().ok()?, drapeaux: v.next()?.parse().ok()?, ..Default::default() };
        let mut n = || v.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        r.pas = (n(), n());
        r.icones = l.filter_map(|l| { let mut c = l.splitn(3, '\t'); let (x, y) = (c.next()?.parse().ok()?, c.next()?.parse().ok()?); Some((c.next()?.to_string(), x, y)) }).collect();
        Some(r)
    }
}
fn fichier() -> std::path::PathBuf {
    lieux::donnees().join("bureau.tsv")
}

/// Le nom complet d'un élément : le même d'une vue à l'autre.
unsafe fn nom_de(d: &IShellFolder, p: *const ITEMIDLIST) -> Option<String> {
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

// ------------------------------------------------------------------ La vue ------

/// Le bureau est aussi la racine de tout : ce PC, les bibliothèques, l'accueil… Comme chez l'Explorateur, seuls s'y voient les fichiers des
/// deux dossiers « Bureau », et ce que la personne a choisi d'y mettre, connu par le relevé.
struct Tri {
    dossiers: Vec<String>,
    choisis: std::collections::HashSet<String>,
}
const CORBEILLE: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
impl Tri {
    unsafe fn nouveau(r: &Releve) -> Tri {
        let dossier = |id: &GUID| SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().and_then(|p| crate::fenetres::prendre(p));
        Tri::de([&FOLDERID_Desktop, &FOLDERID_PublicDesktop].into_iter().filter_map(dossier).collect(), r)
    }
    fn de(dossiers: Vec<String>, r: &Releve) -> Tri {
        let choisis = if r.icones.is_empty() { [CORBEILLE.to_string()].into() } else { r.icones.iter().map(|i| i.0.to_uppercase()).collect() };
        Tri { dossiers: dossiers.iter().map(|d| d.trim_end_matches('\\').to_uppercase()).collect(), choisis }
    }
    fn montre(&self, nom: &str) -> bool {
        let nom = nom.to_uppercase();
        nom.rsplit_once('\\').is_some_and(|(d, _)| self.dossiers.iter().any(|x| x == d)) || self.choisis.contains(&nom)
    }
}
/// Ce que la vue de Windows attend de la fenêtre qui la porte.
#[implement(IShellBrowser, ICommDlgBrowser, IServiceProvider)]
struct Hote {
    f: HWND,
    tri: Tri,
}
#[allow(non_snake_case)]
impl ICommDlgBrowser_Impl for Hote_Impl {
    /// Ouvrir : comme Windows le fait d'habitude.
    fn OnDefaultCommand(&self, _: Ref<IShellView>) -> Result<()> {
        Err(S_FALSE.into())
    }
    fn OnStateChange(&self, _: Ref<IShellView>, _: u32) -> Result<()> {
        Ok(())
    }
    fn IncludeObject(&self, _: Ref<IShellView>, p: *const ITEMIDLIST) -> Result<()> {
        let nom = unsafe { SHGetDesktopFolder().ok().and_then(|d| nom_de(&d, p)) };
        if nom.is_none_or(|n| self.tri.montre(&n)) { Ok(()) } else { Err(S_FALSE.into()) }
    }
}
impl IOleWindow_Impl for Hote_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(self.f)
    }
    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}
#[allow(non_snake_case)]
impl IShellBrowser_Impl for Hote_Impl {
    fn InsertMenusSB(&self, _: HMENU, _: *mut OLEMENUGROUPWIDTHS) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SetMenuSB(&self, _: HMENU, _: isize, _: HWND) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn RemoveMenusSB(&self, _: HMENU) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn SetStatusTextSB(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn EnableModelessSB(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
    fn TranslateAcceleratorSB(&self, _: *const MSG, _: u16) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    /// Un dossier ouvert depuis le bureau : par le même chemin que partout ailleurs.
    fn BrowseObject(&self, p: *const ITEMIDLIST, _: u32) -> Result<()> {
        unsafe {
            let i: IShellItem = SHCreateItemFromIDList(p)?;
            let nom = crate::fenetres::prendre(i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?).ok_or(E_FAIL)?;
            ouvrir(&nom);
        }
        Ok(())
    }
    /// Ses réglages ne sont ni lus ni écrits chez Windows : ils viennent de notre relevé.
    fn GetViewStateStream(&self, _: u32) -> Result<IStream> {
        Err(E_NOTIMPL.into())
    }
    fn GetControlWindow(&self, _: u32) -> Result<HWND> {
        Err(E_NOTIMPL.into())
    }
    fn SendControlMsg(&self, _: u32, _: u32, _: WPARAM, _: LPARAM, _: *mut LRESULT) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn QueryActiveShellView(&self) -> Result<IShellView> {
        ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().and_then(|b| b.vue.clone()))).ok_or(E_FAIL.into())
    }
    fn OnViewWindowActive(&self, _: Ref<IShellView>) -> Result<()> {
        Ok(())
    }
    fn SetToolbarItems(&self, _: *const TBBUTTON, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
}
#[allow(non_snake_case)]
impl IServiceProvider_Impl for Hote_Impl {
    fn QueryService(&self, quoi: *const GUID, riid: *const GUID, vers: *mut *mut core::ffi::c_void) -> Result<()> {
        unsafe {
            if !vers.is_null() {
                *vers = std::ptr::null_mut();
            }
            if *quoi == SID_STopLevelBrowser || *quoi == IShellBrowser::IID {
                return self.QueryInterface(riid, vers).ok();
            }
            if *quoi == ICommDlgBrowser::IID {
                return self.QueryInterface(riid, vers).ok();
            }
        }
        Err(E_NOINTERFACE.into())
    }
}
fn ouvrir(quoi: &str) {
    let r = crate::reglages::Reglages::lire(lieux::reglages());
    let quoi = quoi.to_string();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        if !dossier::ouvrir(&quoi, r.dossiers.as_deref()) {
            noter("bureau : ce dossier ne s'est pas ouvert");
        }
    });
}

// ----------------------------------------------------------- Le fond d'écran ------

/// L'image de chaque écran, gardée quelques secondes seulement : elle ne resservira qu'au prochain dessin.
struct Fond {
    images: Vec<(RECT, HBITMAP)>,
}
impl Drop for Fond {
    fn drop(&mut self) {
        for (_, b) in &self.images {
            let _ = unsafe { DeleteObject((*b).into()) };
        }
    }
}
/// Ce que Windows sait des fonds d'écran : lu une fois, puis à chaque changement.
#[derive(Default)]
struct Papiers {
    couleur: u32,
    place: DESKTOP_WALLPAPER_POSITION,
    ecrans: Vec<(RECT, String)>,
}
unsafe fn papiers() -> Result<Papiers> {
    let b: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
    let mut p = Papiers { couleur: b.GetBackgroundColor().map_or(0, |c| c.0), place: b.GetPosition().unwrap_or(DWPOS_FILL), ecrans: vec![] };
    for i in 0..b.GetMonitorDevicePathCount()? {
        let Ok(id) = b.GetMonitorDevicePathAt(i) else { continue };
        let r = b.GetMonitorRECT(PCWSTR(id.0));
        let f = b.GetWallpaper(PCWSTR(id.0)).ok().and_then(crate::fenetres::prendre);
        CoTaskMemFree(Some(id.0 as _));
        if let Some(r) = r.ok().filter(|r| r.right > r.left && r.bottom > r.top) {
            p.ecrans.push((r, f.unwrap_or_default()));
        }
    }
    Ok(p)
}
/// Une image à la taille de l'écran, prête à être posée.
unsafe fn image(usine: &IWICImagingFactory, p: &Papiers, tout: RECT, r: RECT, fichier: &str) -> Result<HBITMAP> {
    let (l, h) = (r.right - r.left, r.bottom - r.top);
    let e = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = std::ptr::null_mut();
    let b = CreateDIBSection(None, &e, DIB_RGB_COLORS, &mut px, None, 0)?;
    let v = std::slice::from_raw_parts_mut(px as *mut [u8; 4], (l * h) as usize);
    v.fill([(p.couleur >> 16) as u8, (p.couleur >> 8) as u8, p.couleur as u8, 255]);
    if !fichier.is_empty() {
        let (cadre, decale) = if p.place == DWPOS_SPAN { (tout, (r.left - tout.left, r.top - tout.top)) } else { (r, (0, 0)) };
        if let Err(e) = poser(usine, fichier, p.place, ((cadre.right - cadre.left) as f32, (cadre.bottom - cadre.top) as f32), decale, (l, h), v) {
            noter(&format!("fond d'écran illisible, la couleur unie reste : {e}"));
        }
    }
    Ok(b)
}
unsafe fn poser(usine: &IWICImagingFactory, fichier: &str, place: DESKTOP_WALLPAPER_POSITION, cadre: (f32, f32), decale: (i32, i32), (l, h): (i32, i32), v: &mut [[u8; 4]]) -> Result<()> {
    let s = usine.CreateDecoderFromFilename(&HSTRING::from(fichier), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut sl, mut sh) = (0, 0);
    s.GetSize(&mut sl, &mut sh)?;
    // La brique du verre compte un point pour deux pixels quand l'image garde sa taille : ici, un pour un.
    let k = if matches!(place, DWPOS_CENTER | DWPOS_TILE) { verre::papier::PAS as f32 } else { 1.0 };
    let (x, y, pl, ph) = verre::papier::placer(place, (sl as f32 * k, sh as f32 * k), cadre);
    let (pl, ph) = (pl.round().max(1.0) as i32, ph.round().max(1.0) as i32);
    let (x, y) = (x.round() as i32 - decale.0, y.round() as i32 - decale.1);
    let a_taille = usine.CreateBitmapScaler()?;
    a_taille.Initialize(&s, pl as u32, ph as u32, WICBitmapInterpolationModeFant)?;
    let c = usine.CreateFormatConverter()?;
    c.Initialize(&a_taille, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    // Par bandes : une grande image n'est jamais toute en mémoire deux fois.
    let mut bande = vec![[0u8; 4]; (pl * 64) as usize];
    for haut in (0..ph).step_by(64) {
        let n = (ph - haut).min(64);
        let octets = std::slice::from_raw_parts_mut(bande.as_mut_ptr() as *mut u8, (pl * n * 4) as usize);
        c.CopyPixels(&WICRect { X: 0, Y: haut, Width: pl, Height: n }, pl as u32 * 4, octets)?;
        let mut ligne = |dy: i32, sy: i32| {
            if !(0..h).contains(&dy) {
                return;
            }
            for dx in 0..l {
                let sx = if place == DWPOS_TILE { (dx - x).rem_euclid(pl) } else { dx - x };
                if (0..pl).contains(&sx) {
                    let (p, d) = (bande[(sy * pl + sx) as usize], &mut v[(dy * l + dx) as usize]);
                    let a = p[3] as u32;
                    (0..3).for_each(|i| d[i] = ((p[i] as u32 * a + d[i] as u32 * (255 - a)) / 255) as u8);
                }
            }
        };
        for sy in 0..n {
            let mut dy = y + haut + sy;
            if place == DWPOS_TILE {
                dy = dy.rem_euclid(ph);
                while dy < h {
                    ligne(dy, sy);
                    dy += ph;
                }
            } else {
                ligne(dy, sy);
            }
        }
    }
    Ok(())
}

// --------------------------------------------------------------- La fenêtre ------

struct Bureau {
    f: HWND,
    chef: HWND,
    vue: Option<IShellView>,
    fenetre: HWND,
    releve: Releve,
    rangements: usize,
    papiers: Papiers,
    fond: Option<Fond>,
}
thread_local! { static ICI: RefCell<Option<Bureau>> = const { RefCell::new(None) }; }
fn tout() -> RECT {
    let n = |i| unsafe { GetSystemMetrics(i) };
    let (x, y) = (n(SM_XVIRTUALSCREEN), n(SM_YVIRTUALSCREEN));
    RECT { left: x, top: y, right: x + n(SM_CXVIRTUALSCREEN), bottom: y + n(SM_CYVIRTUALSCREEN) }
}
impl Bureau {
    fn peindre(&mut self, dc: HDC) {
        unsafe {
            let t = tout();
            if self.fond.is_none() {
                let usine: Result<IWICImagingFactory> = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER);
                let images = usine.map(|u| self.papiers.ecrans.iter().filter_map(|(r, f)| Some((*r, image(&u, &self.papiers, t, *r, f).ok()?))).collect()).unwrap_or_default();
                self.fond = Some(Fond { images });
            }
            let Some(fond) = &self.fond else { return };
            if fond.images.is_empty() {
                let _ = PaintDesktop(dc); // ce que Windows garde lui-même, faute de mieux
                return;
            }
            let m = CreateCompatibleDC(Some(dc));
            for (r, b) in &fond.images {
                let avant = SelectObject(m, (*b).into());
                let _ = BitBlt(dc, r.left - t.left, r.top - t.top, r.right - r.left, r.bottom - r.top, Some(m), 0, 0, SRCCOPY);
                SelectObject(m, avant);
            }
            let _ = DeleteDC(m);
            // Rendue dès que plus rien ne se dessine : c'est la plus grosse part de la mémoire de ce programme.
            SetTimer(Some(self.f), T_OUBLIER, 4000, None);
        }
    }
    unsafe fn vue2(&self) -> Option<IFolderView2> {
        self.vue.as_ref()?.cast().ok()
    }
    /// Remet les icônes là où elles étaient. Vrai si toutes celles du relevé sont là.
    unsafe fn ranger(&self) -> Result<bool> {
        let Some(v) = self.vue2() else { return Ok(true) };
        let r = &self.releve;
        if r.taille > 0 {
            v.SetCurrentFolderFlags(CHOIX, r.drapeaux)?;
            v.SetViewModeAndIconSize(FOLDERVIEWMODE(r.mode), r.taille)?;
        }
        let mut pas = POINT::default();
        if r.pas.0 > 0 && r.pas.1 > 0 && v.GetSpacing(&mut pas).is_ok() && (pas.x, pas.y) != r.pas {
            const ECARTER: u32 = 0x1000 + 53; // LVM_SETICONSPACING
            let vue = self.vue.as_ref().and_then(|v| v.GetWindow().ok()).unwrap_or_default();
            if let Ok(l) = FindWindowExW(Some(vue), None, w!("SysListView32"), None) {
                SendMessageW(l, ECARTER, None, Some(LPARAM((r.pas.0 | r.pas.1 << 16) as isize)));
            }
        }
        let voulues: HashMap<&str, POINT> = r.icones.iter().map(|(n, x, y)| (n.as_str(), POINT { x: *x, y: *y })).collect();
        let d: IShellFolder = v.GetFolder()?;
        let (mut ids, mut ou): (Vec<*const ITEMIDLIST>, Vec<POINT>) = (vec![], vec![]);
        for n in 0..v.ItemCount(SVGIO_ALLVIEW)? {
            let Ok(p) = v.Item(n) else { continue };
            match nom_de(&d, p).and_then(|n| voulues.get(n.as_str()).copied()) {
                Some(la) => {
                    ids.push(p);
                    ou.push(la);
                }
                None => CoTaskMemFree(Some(p as _)),
            }
        }
        // Alignées toutes seules, Windows les range lui-même.
        if !ids.is_empty() && r.drapeaux & FWF_AUTOARRANGE.0 as u32 == 0 {
            v.SelectAndPositionItems(ids.len() as u32, ids.as_ptr(), Some(ou.as_ptr()), SVSI_POSITIONITEM.0 as u32)?;
        }
        ids.iter().for_each(|p| CoTaskMemFree(Some(*p as _)));
        Ok(ids.len() >= voulues.len())
    }
    /// Ce que la personne a déplacé reste à sa place la prochaine fois.
    unsafe fn garder(&self) {
        let r = self.vue2().and_then(|v| relever(&v).ok()).filter(|r| !r.icones.is_empty());
        if let Some(Err(e)) = r.map(|r| std::fs::write(fichier(), r.texte())) {
            noter(&format!("places des icônes du bureau non gardées : {e}"));
        }
    }
    unsafe fn etaler(&self) {
        let t = tout();
        let (l, h) = (t.right - t.left, t.bottom - t.top);
        let _ = SetWindowPos(self.f, Some(HWND_BOTTOM), t.left, t.top, l, h, SWP_NOACTIVATE);
        if !self.fenetre.is_invalid() {
            let _ = SetWindowPos(self.fenetre, None, 0, 0, l, h, SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = RedrawWindow(Some(self.fenetre), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        }
        let _ = InvalidateRect(Some(self.f), None, true);
    }
}
/// La vue des icônes, posée sur le fond. Créée sans tenir `ICI` : Windows nous rappelle pendant ce temps.
unsafe fn ouvrir_la_vue(f: HWND, r: &Releve) -> Result<(IShellView, HWND)> {
    let v: IShellView = SHGetDesktopFolder()?.CreateViewObject(f)?;
    let hote: IShellBrowser = Hote { f, tri: Tri::nouveau(r) }.into();
    let t = tout();
    let drapeaux = (FWF_DESKTOP | FWF_TRANSPARENT | FWF_NOCLIENTEDGE | FWF_NOSCROLL).0 as u32 | r.drapeaux;
    let s = FOLDERSETTINGS { ViewMode: FVM_ICON.0 as u32, fFlags: drapeaux };
    let vf = v.CreateViewWindow(None, &s, &hote, &RECT { left: 0, top: 0, right: t.right - t.left, bottom: t.bottom - t.top })?;
    let _ = v.UIActivate(SVUIA_ACTIVATE_NOFOCUS.0 as u32);
    let _ = ShowWindow(vf, SW_SHOWNA);
    Ok((v, vf))
}
fn dire(chef: HWND, quoi: usize, f: HWND) {
    let _ = unsafe { PostMessageW(Some(chef), M_BUREAU, WPARAM(quoi), LPARAM(f.0 as isize)) };
}
extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let avec = |g: &mut dyn FnMut(&mut Bureau)| ICI.with(|i| if let Ok(mut i) = i.try_borrow_mut() { if let Some(b) = i.as_mut() { g(b) } });
    unsafe {
        match m {
            WM_ERASEBKGND | WM_PRINTCLIENT => {
                avec(&mut |b| b.peindre(HDC(w.0 as _)));
                return LRESULT(1);
            }
            // Toujours tout au fond, quoi qu'on demande.
            WM_WINDOWPOSCHANGING => {
                let p = &mut *(l.0 as *mut WINDOWPOS);
                p.hwndInsertAfter = HWND_BOTTOM;
                p.flags &= !SWP_NOZORDER;
            }
            WM_SETFOCUS => {
                let v = ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|b| b.fenetre)));
                if let Some(v) = v.filter(|v| !v.is_invalid()) {
                    let _ = SetFocus(Some(v));
                }
                return LRESULT(0);
            }
            m if m == PRENDRE => {
                let chef = ICI.with(|i| i.borrow().as_ref().map(|b| b.chef)).unwrap_or_default();
                let ok = SetShellWindow(f).as_bool();
                if !ok {
                    noter(&format!("le bureau n'a pas pu devenir celui de Windows : {:?}", GetLastError()));
                }
                dire(chef, if ok { TENU } else { REFUSE }, f);
                return LRESULT(0);
            }
            // La touche Windows seule : Windows la donne au bureau. C'est la barre qui a le menu.
            WM_SYSCOMMAND if w.0 & 0xfff0 == SC_TASKLIST as usize => {
                let chef = ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|b| b.chef))).unwrap_or_default();
                let _ = PostMessageW(Some(chef), m, w, l);
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_OUBLIER => {
                let _ = KillTimer(Some(f), T_OUBLIER);
                avec(&mut |b| b.fond = None);
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_RANGER => {
                let _ = KillTimer(Some(f), T_RANGER);
                let b = ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|b| (b.vue.clone(), b.releve.clone(), b.rangements))));
                if let Some((vue, releve, n)) = b {
                    // Une copie : ranger fait redessiner, donc rappeler cette fenêtre.
                    let copie = Bureau { f, chef: HWND::default(), vue, fenetre: HWND::default(), releve, rangements: 0, papiers: Papiers::default(), fond: None };
                    if let Err(e) = copie.ranger() {
                        noter(&format!("icônes du bureau : {e}"));
                    }
                    avec(&mut |b| b.rangements = n + 1);
                    if let Some(ms) = RANGEMENTS.get(n + 1) {
                        SetTimer(Some(f), T_RANGER, *ms, None);
                    }
                }
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                let fond = m == WM_DISPLAYCHANGE || w.0 as u32 == SPI_SETDESKWALLPAPER.0;
                if fond {
                    let p = papiers().unwrap_or_default();
                    let mut p = Some(p);
                    avec(&mut |b| {
                        b.papiers = p.take().unwrap_or_default();
                        b.fond = None;
                    });
                    let copie = ICI.with(|i| i.borrow().as_ref().map(|b| b.fenetre)).unwrap_or_default();
                    Bureau { f, chef: HWND::default(), vue: None, fenetre: copie, releve: Releve::default(), rangements: 0, papiers: Papiers::default(), fond: None }.etaler();
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                let b = ICI.with(|i| i.borrow_mut().take());
                if let Some(b) = b {
                    b.garder();
                    if let Some(v) = &b.vue {
                        let _ = (v.UIActivate(SVUIA_DEACTIVATE.0 as u32), v.DestroyViewWindow());
                    }
                }
                let _ = DestroyWindow(f);
                return LRESULT(0);
            }
            WM_DESTROY => {
                let _ = RemovePropW(f, MARQUE);
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(f, m, w, l)
    }
}

/// `--bureau <programme de la barre> <sa fenêtre>` : tient le bureau tant que la barre vit.
pub fn tenir(pid: u32, chef: isize) -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        let barre = OpenProcess(PROCESS_SYNCHRONIZE, false, pid)?;
        let chef = HWND(chef as _);
        // Tant que l'Explorateur est là, c'est lui qui sait où sont les icônes. Sinon, le dernier relevé.
        let mut releve = vue_de_l_explorateur().and_then(|v| relever(&v)).unwrap_or_else(|e| {
            noter(&format!("icônes de l'Explorateur non lues, le dernier relevé sert : {e}"));
            Releve::default()
        });
        if releve.taille > 0 {
            let _ = std::fs::write(fichier(), releve.texte());
        } else {
            releve = std::fs::read_to_string(fichier()).ok().and_then(|t| Releve::lire(&t)).unwrap_or_default();
        }
        let module = GetModuleHandleW(None)?;
        let c = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(recevoir), hInstance: module.into(), lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        if RegisterClassW(&c) == 0 {
            return Err(Error::from_thread());
        }
        let t = tout();
        let f = CreateWindowExW(WS_EX_TOOLWINDOW, CLASSE, w!("Program Manager"), WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, t.left, t.top, t.right - t.left, t.bottom - t.top, None, None, Some(module.into()), None)?;
        SetPropW(f, MARQUE, Some(HANDLE(1 as _)))?;
        crate::traycompact::repondre(module.into());
        let papiers = papiers().unwrap_or_else(|e| {
            noter(&format!("fond d'écran inconnu : {e}"));
            Papiers::default()
        });
        let rel = releve.clone();
        ICI.with(|i| *i.borrow_mut() = Some(Bureau { f, chef, vue: None, fenetre: HWND::default(), releve, rangements: 0, papiers, fond: None }));
        match ouvrir_la_vue(f, &rel) {
            Ok((v, vf)) => ICI.with(|i| {
                if let Some(b) = i.borrow_mut().as_mut() {
                    (b.vue, b.fenetre) = (Some(v), vf);
                }
            }),
            // Sans icônes, le bureau reste utile : le fond, et la place de l'interface.
            Err(e) => noter(&format!("les icônes du bureau ne s'affichent pas : {e}")),
        }
        // Montré dès maintenant, juste au-dessus de celui de l'Explorateur : quand il s'en va, rien ne clignote.
        let _ = ShowWindow(f, SW_SHOWNA);
        let _ = SetWindowPos(f, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        SetTimer(Some(f), T_RANGER, RANGEMENTS[0], None);
        dire(chef, PRET, f);
        let mut m = MSG::default();
        loop {
            let r = MsgWaitForMultipleObjects(Some(&[barre]), false, INFINITE, QS_ALLINPUT);
            if r == WAIT_OBJECT_0 {
                // La barre n'est plus là : le secours va remettre l'Explorateur, et notre fenêtre l'en empêcherait.
                let _ = SendMessageW(f, WM_CLOSE, None, None);
                return Ok(());
            }
            if r == WAIT_FAILED {
                std::thread::sleep(Duration::from_millis(200));
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                let vue = if (WM_KEYFIRST..=WM_KEYLAST).contains(&m.message) { ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().and_then(|b| b.vue.clone()))) } else { None };
                // F2, Suppr, F5, Ctrl + C… sont ceux de la vue.
                if vue.is_some_and(|v| v.TranslateAccelerator(&m) == S_OK) {
                    continue;
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn seulement_le_bureau() {
        let icone = |n: &str| (n.to_string(), 0, 0);
        let dossiers = || vec!["C:\\Users\\a\\Desktop".to_string(), "C:\\Users\\Public\\Desktop\\".into()];
        let t = Tri::de(dossiers(), &Releve { icones: vec![icone("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), icone("C:\\Users\\a")], ..Default::default() });
        assert!(t.montre("c:\\users\\A\\desktop\\é.txt") && t.montre("C:\\Users\\Public\\Desktop\\b.lnk"), "ses fichiers, même arrivés depuis");
        assert!(t.montre("::{20d04fe0-3aea-1069-a2d8-08002b30309d}") && t.montre("C:\\Users\\a"), "ce qu'elle a choisi d'y mettre");
        assert!(!t.montre(CORBEILLE) && !t.montre("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}") && !t.montre("C:\\Users\\a\\Music"));
        let t = Tri::de(dossiers(), &Releve::default());
        assert!(t.montre(CORBEILLE) && !t.montre("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), "sans relevé : la corbeille, comme un Windows neuf");
    }
    /// Lit seulement, et ne dit que des nombres.
    #[test]
    #[ignore = "demande le vrai bureau de Windows"]
    fn releve_du_vrai_bureau() {
        unsafe {
            OleInitialize(None).unwrap();
            let r = vue_de_l_explorateur().and_then(|v| relever(&v)).unwrap();
            let t = Tri::nouveau(&r);
            println!("{} icônes, écart {:?}, taille {}, réglages {}, toutes gardées : {}", r.icones.len(), r.pas, r.taille, r.drapeaux, r.icones.iter().all(|i| t.montre(&i.0)));
            assert!(r.taille > 0);
        }
    }
    #[test]
    fn releve_garde() {
        let r = Releve { mode: 1, taille: 48, drapeaux: 5, pas: (78, 98), icones: vec![("C:\\é\\a b.lnk".into(), 21, -3), ("::{645FF040-5081-101B-9F08-00AA002F954E}".into(), 0, 98)] };
        assert_eq!(Releve::lire(&r.texte()), Some(r));
        assert_eq!(Releve::lire(""), None);
        assert_eq!(Releve::lire("vue\t1\t48"), None);
    }
}
