//! Le bureau de Windows, tenu par nous pendant que l'Explorateur n'est plus là : le fond d'écran et les vraies icônes.
//!
//! C'est un programme à part (`--bureau`) : les menus du clic droit chargent les extensions d'autres programmes, et l'une d'elles peut
//! planter. La barre le rouvre alors, et ne tombe pas avec lui. Les icônes sont celles de Windows, montrées par sa propre vue de dossier
//! (`IShellView`) : ouvrir, clic droit, renommer, glisser et déposer sont les siens. Rien n'est écrit dans les réglages du bureau de Windows.
use crate::fond::{self, Fonds};
use crate::icones::{self, nom_de, Ecrans, Releve, RELIRE};
use crate::evenements::Dossiers;
use crate::{dossier, lieux, noter, M_BUREAU, M_FICHIERS};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::TBBUTTON;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, SetFocus, VK_LBUTTON};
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
/// Un fond d'écran animé cherche où se dessiner.
pub const FOND_ANIME: usize = 5;
/// De Windows aussi : le programme qui montre les applications du Store s'est arrêté.
pub const PLUS_D_HOTE: usize = 6;
/// Ses icônes et son fond sont dessinés pour la première fois : jusque-là, sa fenêtre est ouverte et Windows n'en montre rien.
pub const PEINT: usize = 7;
/// Ce que ces programmes envoient tous au bureau de l'Explorateur, pour qu'il leur fasse une place derrière les icônes.
const FAIS_UNE_PLACE: u32 = 0x052C;
/// Windows relance l'Explorateur quand le programme qui tient l'interface s'arrête, sauf s'il finit avec ce code, comme l'Explorateur
/// quand on le quitte. Sans ça, deux Explorateurs s'ouvriraient à la fois : le sien et le nôtre.
pub const FIN_VOULUE: i32 = 1;
/// La barre : l'Explorateur est parti, à toi.
pub const PRENDRE: u32 = WM_APP + 1;
/// La barre : fais le travail du bureau, sans en prendre la place. Elle est prêtée (voir `magasin`).
pub const ACCOMPAGNER: u32 = WM_APP + 3;
/// La barre : un autre bureau s'ouvre, note tout de suite où sont les icônes.
pub const GARDER: u32 = WM_APP + 4;
/// Ce qui le distingue de celui de l'Explorateur, vu d'un autre programme. Le nom de sa fenêtre est le même : beaucoup de programmes
/// reconnaissent le bureau à ce nom, les jeux en plein écran surtout.
pub const MARQUE: PCWSTR = w!("OptiMonor.Bureau");
/// Le nom que l'Explorateur cherche sur une fenêtre grande comme l'écran qui n'est ni un jeu ni une vidéo.
const PAS_UN_PLEIN_ECRAN: PCWSTR = w!("NonRudeHWND");
const CLASSE: PCWSTR = w!("Progman");
const T_OUBLIER: usize = 1;
const T_RANGER: usize = 2;
const T_PEINT: usize = 5;
const T_GARDER: usize = 3;
const T_NEUFS: usize = 4;
/// Windows remplit la vue petit à petit : les icônes sont remises à leur place plusieurs fois, en millisecondes.
const RANGEMENTS: [u32; 4] = [150, 500, 1500, 4000];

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
    /// Une icône choisie a peut-être été déplacée : ses places sont gardées un peu plus tard, une seule fois.
    fn OnStateChange(&self, _: Ref<IShellView>, _: u32) -> Result<()> {
        unsafe { SetTimer(Some(self.f), T_GARDER, 4000, None) };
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
        vue().ok_or(E_FAIL.into())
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
/// La vue du bureau, celle de Windows.
pub fn vue() -> Option<IShellView> {
    ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().and_then(|b| b.vue.clone())))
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
/// Une image à la taille de l'écran, prête à être posée.
unsafe fn image(usine: &IWICImagingFactory, p: &Fonds, tout: RECT, r: RECT, fichier: &str) -> Result<HBITMAP> {
    let (l, h) = (r.right - r.left, r.bottom - r.top);
    let e = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = std::ptr::null_mut();
    let b = CreateDIBSection(None, &e, DIB_RGB_COLORS, &mut px, None, 0)?;
    let v = std::slice::from_raw_parts_mut(px as *mut [u8; 4], (l * h) as usize);
    v.fill([(p.couleur >> 16) as u8, (p.couleur >> 8) as u8, p.couleur as u8, 255]);
    if !fichier.is_empty() {
        let (cadre, decale) = if p.place == DWPOS_SPAN { (tout, (r.left - tout.left, r.top - tout.top)) } else { (r, (0, 0)) };
        if let Err(e) = fond::poser(usine, fichier, p.place, 1, ((cadre.right - cadre.left) as f32, (cadre.bottom - cadre.top) as f32), decale, (l, h), v) {
            noter(&format!("fond d'écran illisible, la couleur unie reste : {e}"));
        }
    }
    Ok(b)
}

// --------------------------------------------------------------- La fenêtre ------

struct Bureau {
    f: HWND,
    chef: HWND,
    vue: Option<IShellView>,
    fenetre: HWND,
    ecrans: Ecrans,
    releve: Releve,
    /// Ce qui se voit une fois tout rangé. Rien : le rangement n'est pas fini.
    vues: Option<Releve>,
    rangements: usize,
    papiers: Fonds,
    fond: Option<Fond>,
}
thread_local! {
    static ICI: RefCell<Option<Bureau>> = const { RefCell::new(None) };
    static DOSSIERS: RefCell<Option<Dossiers>> = const { RefCell::new(None) };
}
/// Les deux dossiers « Bureau » : le sien, et celui de tout le monde.
fn les_deux() -> Vec<PathBuf> {
    [FOLDERID_Desktop, FOLDERID_PublicDesktop].iter().filter_map(|d| unsafe { SHGetKnownFolderPath(d, KF_FLAG_DEFAULT, None) }.ok().and_then(|t| crate::fenetres::prendre(t))).map(PathBuf::from).collect()
}
/// La vue montre-t-elle tout ce qui est dans ces dossiers, et rien qui n'y est plus ?
fn a_jour(r: &Releve) -> bool {
    use std::os::windows::fs::MetadataExt;
    let montre = |p: &std::path::Path| r.icones.iter().any(|i| i.0.eq_ignore_ascii_case(&p.to_string_lossy()));
    let cache = |e: &std::fs::DirEntry| e.metadata().is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0 != 0);
    let tous = les_deux().iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).all(|e| cache(&e) || montre(&e.path()));
    tous && r.icones.iter().all(|i| i.0.starts_with("::") || std::path::Path::new(&i.0).exists())
}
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
    /// Remet les icônes là où elles étaient. Vrai si toutes y sont.
    unsafe fn ranger(&self) -> Result<bool> {
        let Some(v) = self.vue2() else { return Ok(true) };
        let (deplacees, toutes) = icones::poser(&v, &self.releve, &self.ecrans)?;
        Ok(deplacees == 0 && toutes)
    }
    /// Ce que la personne a déplacé reste à sa place la prochaine fois. Pas avant de les avoir toutes vues rangées : ce serait un relevé dérangé.
    unsafe fn garder(&mut self) {
        let Some(vues) = &self.vues else { return };
        if let Some((bon, vues)) = self.vue2().and_then(|v| icones::garder_la_notre(&v, &self.ecrans, &self.releve, vues)) {
            (self.releve, self.vues) = (bon, Some(vues));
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
/// Une copie, sans le fond : agir sur la vue fait redessiner, donc rappeler cette fenêtre pendant ce temps.
fn copie() -> Option<Bureau> {
    ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|b| Bureau { f: b.f, chef: b.chef, vue: b.vue.clone(), fenetre: b.fenetre, ecrans: b.ecrans.clone(), releve: b.releve.clone(), vues: b.vues.clone(), rangements: b.rangements, papiers: Fonds::default(), fond: None })))
}
fn dire(chef: HWND, quoi: usize, f: HWND) {
    let _ = unsafe { PostMessageW(Some(chef), M_BUREAU, WPARAM(quoi), LPARAM(f.0 as isize)) };
}
extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let avec = |g: &mut dyn FnMut(&mut Bureau)| ICI.with(|i| if let Ok(mut i) = i.try_borrow_mut() { if let Some(b) = i.as_mut() { g(b) } });
    unsafe {
        match m {
            WM_ERASEBKGND | WM_PRINTCLIENT => {
                let dc = HDC(w.0 as _);
                avec(&mut |b| b.peindre(dc));
                // La liste des icônes demande son fond : elle se dessine, ce qu'elle ne fait qu'une fois remplie. Encore deux images d'écran.
                let qui = WindowFromDC(dc);
                if (qui.is_invalid() || crate::fenetres::classe(qui) == "SysListView32") && !PEINTE.with(|p| p.replace(true)) {
                    SetTimer(Some(f), T_PEINT, 40, None);
                }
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
                let ok = GetShellWindow() == f || SetShellWindow(f).as_bool();
                if !ok {
                    noter(&format!("le bureau n'a pas pu devenir celui de Windows : {:?}", GetLastError()));
                }
                if ok {
                    crate::annonces::tenir(f);
                    crate::guichet::tenir(f);
                }
                dire(chef, if ok { TENU } else { REFUSE }, f);
                return LRESULT(0);
            }
            ACCOMPAGNER => {
                crate::annonces::tenir(f);
                crate::guichet::tenir(f);
                return LRESULT(0);
            }
            GARDER => {
                if let Some(mut b) = copie() {
                    b.garder();
                }
                return LRESULT(0);
            }
            m if crate::annonces::recevoir(f, m, w, l) || crate::guichet::recevoir(f, m, w) => return LRESULT(0),
            // La touche Windows seule : Windows la donne au bureau. C'est la barre qui a le menu.
            // Alt + F4 sur le bureau : elle propose d'éteindre le PC, comme Windows. Sans ça, c'est le bureau qui se fermerait.
            WM_SYSCOMMAND if matches!(w.0 as u32 & 0xfff0, SC_TASKLIST | SC_CLOSE) => {
                let chef = ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|b| b.chef))).unwrap_or_default();
                // Son menu doit pouvoir passer devant nous, sinon il n'aurait pas le clavier.
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(chef), m, w, l);
                return LRESULT(0);
            }
            FAIS_UNE_PLACE => {
                let chef = ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|b| b.chef))).unwrap_or_default();
                dire(chef, FOND_ANIME, f);
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_PEINT => {
                let _ = KillTimer(Some(f), T_PEINT);
                let chef = ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|b| b.chef))).unwrap_or_default();
                dire(chef, PEINT, f);
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_OUBLIER => {
                let _ = KillTimer(Some(f), T_OUBLIER);
                avec(&mut |b| b.fond = None);
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_RANGER => {
                let _ = KillTimer(Some(f), T_RANGER);
                if let Some(b) = copie() {
                    let n = b.rangements;
                    let bien = b.ranger().unwrap_or_else(|e| {
                        noter(&format!("icônes du bureau : {e}"));
                        false
                    });
                    let mut vues = b.vue2().and_then(|v| icones::voir(&v));
                    avec(&mut |b| {
                        b.rangements = n + 1;
                        // Une icône supprimée depuis ne reviendra pas : à la fin, ce qui est là suffit.
                        if bien || n + 1 >= RANGEMENTS.len() {
                            b.vues = vues.take();
                        }
                    });
                    if let Some(ms) = RANGEMENTS.get(n + 1) {
                        SetTimer(Some(f), T_RANGER, *ms, None);
                    }
                }
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_GARDER => {
                let _ = KillTimer(Some(f), T_GARDER);
                // Le bouton encore appuyé : elle n'est pas posée.
                if GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 {
                    SetTimer(Some(f), T_GARDER, 2000, None);
                } else if let Some(mut b) = copie() {
                    b.garder();
                    avec(&mut |ici| if ici.vues.is_some() && ici.ecrans == b.ecrans { (ici.releve, ici.vues) = (b.releve.clone(), b.vues.clone()) });
                }
                return LRESULT(0);
            }
            // Un fichier est arrivé sur le bureau, ou en est parti. C'est l'Explorateur qui le dit d'habitude à toutes les vues.
            M_FICHIERS => {
                DOSSIERS.with(|d| {
                    if let Some(d) = d.borrow_mut().as_mut() {
                        d.encore(w.0);
                    }
                });
                SetTimer(Some(f), T_NEUFS, 500, None);
                return LRESULT(0);
            }
            WM_TIMER if w.0 == T_NEUFS => {
                let _ = KillTimer(Some(f), T_NEUFS);
                if let Some(b) = copie() {
                    let en_retard = b.vue2().and_then(|v| icones::voir(&v)).is_some_and(|r| !a_jour(&r));
                    if let Some(v) = b.vue.as_ref().filter(|_| en_retard) {
                        let _ = v.Refresh();
                        avec(&mut |b| (b.vues, b.rangements) = (None, 0));
                        SetTimer(Some(f), T_RANGER, RANGEMENTS[0], None);
                    }
                }
                return LRESULT(0);
            }
            RELIRE => {
                avec(&mut |b| (b.releve, b.vues, b.rangements) = (icones::pour_ces_ecrans(&b.ecrans), None, 0));
                SetTimer(Some(f), T_RANGER, RANGEMENTS[0], None);
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                if m == WM_SETTINGCHANGE {
                    crate::environnement::change(l); // ce qu'on ouvre depuis le bureau en hérite aussi
                }
                // D'autres écrans, ou une autre échelle : les icônes y ont leurs propres places.
                let ici = Ecrans::ici();
                if copie().is_some_and(|b| b.ecrans != ici) {
                    let r = icones::pour_ces_ecrans(&ici);
                    avec(&mut |b| (b.releve, b.ecrans, b.vues, b.rangements) = (r.clone(), ici.clone(), None, 0));
                    SetTimer(Some(f), T_RANGER, RANGEMENTS[0], None);
                }
                let fond = m == WM_DISPLAYCHANGE || w.0 as u32 == SPI_SETDESKWALLPAPER.0;
                if fond {
                    let mut p = Some(fond::lire());
                    avec(&mut |b| {
                        b.papiers = p.take().unwrap_or_default();
                        b.fond = None;
                    });
                    if let Some(b) = copie() {
                        b.etaler();
                    }
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                crate::guichet::fermer(f);
                // Ce qui a été copié depuis le bureau doit pouvoir se coller après lui. Sans effet si ce n'est pas nous qui l'avons mis là.
                let _ = OleFlushClipboard();
                lacher_les_questions(f);
                let b = ICI.with(|i| i.borrow_mut().take());
                let dedans = DEDANS.with(|d| d.get());
                let occupe = dedans || RETENU.load(Ordering::Relaxed) > SEUL.load(Ordering::Relaxed) || crate::ancien::occupation(std::process::id()).is_some();
                if let Some(mut b) = b {
                    b.garder();
                    if let Some(v) = &b.vue {
                        let _ = v.UIActivate(SVUIA_DEACTIVATE.0 as u32);
                        // Une copie ou une question se sert encore de la vue : fermée, elle serait annulée. Elle attend la fin, sans être vue.
                        if occupe && mettre_a_part(b.fenetre) {
                            PLUS_TARD.with(|p| *p.borrow_mut() = Some(v.clone()));
                        } else {
                            let _ = v.DestroyViewWindow();
                        }
                    }
                }
                if dedans {
                    // Son menu, lui, n'a plus de raison d'être.
                    let _ = EndMenu();
                }
                let _ = DestroyWindow(f);
                return LRESULT(0);
            }
            WM_DESTROY => {
                let _ = (RemovePropW(f, MARQUE), RemovePropW(f, PAS_UN_PLEIN_ECRAN));
                PARTI.with(|p| p.set(true));
                // Au milieu d'une copie, « quitter » la couperait, et sa question avec : elle finit d'abord.
                if !DEDANS.with(|d| d.get()) {
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(f, m, w, l)
    }
}
/// Ce que ce programme a lu et écrit, il y a au moins trois secondes, puis plus récemment.
type Reperes = [(Instant, u64); 2];
fn reperer(r: Option<Reperes>, t: Instant, la: u64) -> Reperes {
    match r {
        Some(r) if t.duration_since(r[1].0) < Duration::from_secs(3) => r,
        Some(r) => [r[1], (t, la)],
        None => [(t, la); 2],
    }
}
thread_local! {
    /// Ses icônes se sont dessinées une première fois.
    static PEINTE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static REPERES: std::cell::Cell<Option<Reperes>> = const { std::cell::Cell::new(None) };
    /// Un message est en train d'être traité : Windows y fait parfois toute une copie, avec sa propre boucle.
    static DEDANS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Notre fenêtre est fermée : la place est rendue.
    static PARTI: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// La vue d'une copie en cours, fermée après elle.
    static PLUS_TARD: RefCell<Option<IShellView>> = const { RefCell::new(None) };
}
/// Sortie du bureau qui se ferme, dans une fenêtre jamais montrée.
unsafe fn mettre_a_part(vue: HWND) -> bool {
    let Ok(ailleurs) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return false };
    let _ = ShowWindow(vue, SW_HIDE);
    SetParent(vue, Some(ailleurs)).is_ok()
}

/// Notre bureau ne répond plus : a-t-il déjà copié depuis le geste qu'il traite ? Un disque lent peut rester plusieurs secondes sans rien
/// écrire, et une copie prise dans une simple liste de fichiers n'a pas toujours sa fenêtre : regarder un instant ne suffit pas.
/// Le disque peut s'arrêter dès le début : peu d'octets suffisent. Se tromper ne fait qu'attendre, l'inverse coupe une copie.
pub fn copie_figee(f: HWND, p: HANDLE) -> bool {
    let avant = unsafe { GetWindowLongPtrW(f, GWLP_USERDATA) } as u64;
    let la = crate::ancien::mesure(p).0;
    avant != 0 && la.saturating_sub(avant) > 1 << 18 && encore_utile(&mut SUIVI.lock().unwrap_or_else(|e| e.into_inner()), (f.0 as isize, la), Instant::now())
}
/// Ce qu'il avait lu et écrit la dernière fois que ce nombre a changé.
static SUIVI: std::sync::Mutex<Option<((isize, u64), Instant)>> = std::sync::Mutex::new(None);
/// Plus un octet depuis deux minutes : ce n'est plus une copie, il est vraiment figé.
fn encore_utile(suivi: &mut Option<((isize, u64), Instant)>, la: (isize, u64), t: Instant) -> bool {
    if suivi.is_none_or(|s| s.0 != la) {
        *suivi = Some((la, t));
    }
    suivi.is_some_and(|s| t.duration_since(s.1) < Duration::from_secs(120))
}
/// Une copie en cours, une question « Remplacer ? », des propriétés ouvertes : leurs fenêtres sont accrochées au bureau, et Windows les
/// fermerait avec lui.
unsafe fn lacher_les_questions(bureau: HWND) {
    for f in crate::fenetres::toutes() {
        let f = HWND(f as _);
        if GetWindow(f, GW_OWNER) == Ok(bureau) && crate::interface::programme(f) == std::process::id() {
            SetWindowLongPtrW(f, GWLP_HWNDPARENT, 0);
        }
    }
}
/// Ce que Windows compte pendant qu'il copie, déplace ou supprime pour le bureau : chacun de ces fils retient ce programme.
static RETENU: AtomicI32 = AtomicI32::new(0);
/// Le même compte quand le bureau ne fait rien.
static SEUL: AtomicI32 = AtomicI32::new(0);
/// Un travail qui ne fait plus rien depuis ce temps, sans fenêtre, n'en est plus un.
const PLUS_RIEN: Duration = Duration::from_secs(10);
/// La place est rendue, mais une copie faite depuis ce bureau tourne peut-être encore ici, avec ses questions : ce programme ne finit qu'après.
unsafe fn finir_ce_qui_reste(seul: i32) {
    let moi = GetCurrentProcess();
    let (mut avant, mut calme, mut dit) = (crate::ancien::mesure(moi).0, Instant::now(), false);
    // Il copiait encore il y a un instant : un disque lent s'arrête parfois plusieurs secondes, ce n'est pas la fin.
    let copiait = REPERES.with(|r| r.get()).is_some_and(|r| avant.saturating_sub(r[0].1) > 1 << 20);
    let mut m = MSG::default();
    loop {
        // Des morceaux de Windows ont ici leur fil principal : il leur répond jusqu'au bout.
        let tour = Instant::now();
        while tour.elapsed() < Duration::from_millis(250) {
            MsgWaitForMultipleObjects(None, false, 50, QS_ALLINPUT);
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        let la = crate::ancien::mesure(moi).0;
        let copie = la - std::mem::replace(&mut avant, la) > 1 << 20;
        if copie || crate::ancien::occupation(std::process::id()).is_some() {
            calme = Instant::now();
        } else {
            let attendre = if RETENU.load(Ordering::Relaxed) > seul { PLUS_RIEN } else if copiait { PLUS_RIEN / 2 } else { Duration::ZERO };
            if calme.elapsed() >= attendre {
                break;
            }
        }
        if !std::mem::replace(&mut dit, true) {
            noter("le bureau a rendu la place ; il finit d'abord la copie ou la question en cours");
        }
    }
    if dit {
        noter("la copie ou la question du bureau est finie");
    }
}

/// `--bureau <programme de la barre> <sa fenêtre>` : tient le bureau tant que la barre vit.
pub fn tenir(pid: u32, chef: isize) -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        // Avant d'ouvrir la vue : ses copies tiennent ce compte à jour.
        let mut retenue = None;
        if SHCreateThreadRef(RETENU.as_ptr(), &mut retenue).is_ok() {
            // Selon la copie, Windows retient le programme ou seulement ce fil.
            SHSetInstanceExplorer(retenue.as_ref());
            let _ = SHSetThreadRef(retenue.as_ref());
        }
        let seul = RETENU.load(Ordering::Relaxed);
        SEUL.store(seul, Ordering::Relaxed);
        let r = tenir_la_place(pid, chef);
        finir_ce_qui_reste(seul);
        if let Some(v) = PLUS_TARD.with(|p| p.borrow_mut().take()) {
            let _ = v.DestroyViewWindow();
        }
        r
    }
}
fn tenir_la_place(pid: u32, chef: isize) -> Result<()> {
    unsafe {
        let barre = OpenProcess(PROCESS_SYNCHRONIZE, false, pid)?;
        let chef = HWND(chef as _);
        let ecrans = Ecrans::ici();
        let releve = icones::pour_notre_bureau(&ecrans);
        let module = GetModuleHandleW(None)?;
        let c = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(recevoir), hInstance: module.into(), lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        if RegisterClassW(&c) == 0 {
            return Err(Error::from_thread());
        }
        let t = tout();
        let f = CreateWindowExW(WS_EX_TOOLWINDOW, CLASSE, w!("Program Manager"), WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, t.left, t.top, t.right - t.left, t.bottom - t.top, None, None, Some(module.into()), None)?;
        SetPropW(f, MARQUE, Some(HANDLE(1 as _)))?;
        // Elle couvre tout l'écran : sans ce mot, l'Explorateur y voit un plein écran en partant, met « Ne pas déranger », et plus rien ne l'enlève.
        SetPropW(f, PAS_UN_PLEIN_ECRAN, Some(HANDLE(1 as _)))?;
        crate::traycompact::repondre(module.into());
        let papiers = fond::lire();
        let rel = releve.clone();
        ICI.with(|i| *i.borrow_mut() = Some(Bureau { f, chef, vue: None, fenetre: HWND::default(), ecrans, releve, vues: None, rangements: 0, papiers, fond: None }));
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
        DOSSIERS.with(|d| *d.borrow_mut() = Some(Dossiers::suivre(f, &les_deux())));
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
                let vue = if (WM_KEYFIRST..=WM_KEYLAST).contains(&m.message) { vue() } else { None };
                DEDANS.with(|d| d.set(m.hwnd != f || m.message != WM_CLOSE));
                if !matches!(m.message, WM_MOUSEMOVE | WM_TIMER | WM_PAINT) {
                    // Lu de l'extérieur si ce message n'en finit pas : voir `copie_figee`.
                    let la = crate::ancien::mesure(GetCurrentProcess()).0;
                    SetWindowLongPtrW(f, GWLP_USERDATA, la as isize);
                    REPERES.with(|r| r.set(Some(reperer(r.get(), Instant::now(), la))));
                }
                // F2, Suppr, F5, Ctrl + C… sont ceux de la vue.
                if !vue.is_some_and(|v| v.TranslateAccelerator(&m) == S_OK) {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                DEDANS.with(|d| d.set(false));
                if PARTI.with(|p| p.get()) {
                    return Ok(());
                }
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn une_copie_ralentie_n_est_pas_un_plantage() {
        let (mut s, t) = (None, Instant::now());
        let apres = |s: u64| t + Duration::from_secs(s);
        assert!(encore_utile(&mut s, (1, 100), t) && encore_utile(&mut s, (1, 100), apres(60)), "un disque lent");
        assert!(encore_utile(&mut s, (1, 200), apres(110)) && encore_utile(&mut s, (1, 200), apres(200)), "elle avance encore");
        assert!(!encore_utile(&mut s, (1, 200), apres(240)), "plus rien depuis deux minutes");
        assert!(encore_utile(&mut s, (2, 200), apres(241)), "un autre bureau");
    }
    #[test]
    fn deux_reperes() {
        let t = Instant::now();
        let a = |s: u64| t + Duration::from_secs(s);
        let r = reperer(None, t, 5);
        assert_eq!(reperer(Some(r), a(1), 9), r, "trop tôt");
        let r = reperer(Some(r), a(4), 9);
        assert_eq!((r[0].1, r[1].1), (5, 9));
        assert_eq!(reperer(Some(r), a(9), 40)[0].1, 9);
    }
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
}
