//! La capture d'écran pendant le remplacement. L'outil de Microsoft est une application du Store : sans l'Explorateur, Windows répond « Classe non
//! enregistrée », et la barre devait faire revenir l'Explorateur plusieurs secondes. Celle-ci s'ouvre tout de suite : une zone, une fenêtre ou un écran,
//! dans le presse-papiers et dans le dossier « Captures d'écran » de Windows.
//!
//! C'est un second exemplaire de la barre, ouvert le temps de la capture : l'image de tous les écrans n'entre jamais dans la mémoire de la barre.
//! Rien n'est envoyé nulle part.
use crate::langue::{anglais, t};
use crate::{fenetres, noter};
use std::cell::RefCell;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{FOLDERID_Screenshots, SHGetKnownFolderPath, KF_FLAG_CREATE};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const COMMANDE: &str = "--capture";
/// La personne choisit : elle glisse pour une zone, clique pour une fenêtre, Entrée pour l'écran.
pub const CHOISIR: &str = "choisir";
/// Tous les écrans, tout de suite, comme Windows + Impr. écran.
pub const TOUT: &str = "tout";
/// La fenêtre de devant, tout de suite.
pub const DEVANT: &str = "devant";
/// Suivi d'un texte : seulement le montrer un instant.
const DIRE: &str = "dire:";

/// Ouvre la capture. La barre a reçu la touche : elle laisse le programme neuf passer devant.
pub fn demander(quoi: &str) {
    #[cfg(feature = "scenario")]
    crate::scenario::noter_ouverture(&format!("capture {quoi}"));
    #[cfg(not(feature = "scenario"))]
    {
        let r = std::env::current_exe().and_then(|e| std::process::Command::new(e).args([COMMANDE, quoi, "--langue", if anglais() { "en" } else { "fr" }, "--donnees"]).arg(crate::lieux::donnees()).spawn());
        match r {
            Ok(p) => drop(unsafe { AllowSetForegroundWindow(p.id()) }),
            Err(e) => noter(&format!("la capture ne s'ouvre pas : {e}")),
        }
    }
}

/// Un mot au bas de l'écran, sans que la barre ait à l'attendre.
pub fn dire_a_part(mot: &str) {
    demander(&format!("{DIRE}{mot}"));
}

/// Une image en mémoire, une case de 32 bits par point, de haut en bas.
struct Image {
    dc: HDC,
    carte: HBITMAP,
    avant: HGDIOBJ,
    points: *mut u32,
    l: i32,
    h: i32,
}
impl Image {
    fn nouvelle(l: i32, h: i32) -> Result<Image> {
        let i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut points = std::ptr::null_mut();
        unsafe {
            let carte = CreateDIBSection(None, &i, DIB_RGB_COLORS, &mut points, None, 0)?;
            let dc = CreateCompatibleDC(None);
            let avant = SelectObject(dc, carte.into());
            Ok(Image { dc, carte, avant, points: points as _, l, h })
        }
    }
    fn points(&mut self) -> &mut [u32] {
        let _ = unsafe { GdiFlush() };
        unsafe { std::slice::from_raw_parts_mut(self.points, (self.l * self.h) as usize) }
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.avant);
            let _ = (DeleteObject(self.carte.into()), DeleteDC(self.dc));
        }
    }
}
/// Tous les écrans, comme Windows les range.
fn ensemble() -> RECT {
    let m = |n| unsafe { GetSystemMetrics(n) };
    let (x, y) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
    RECT { left: x, top: y, right: x + m(SM_CXVIRTUALSCREEN), bottom: y + m(SM_CYVIRTUALSCREEN) }
}
fn photographier(r: RECT) -> Result<Image> {
    let i = Image::nouvelle(r.right - r.left, r.bottom - r.top)?;
    unsafe {
        let e = GetDC(None);
        let fait = BitBlt(i.dc, 0, 0, i.l, i.h, Some(e), r.left, r.top, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, e);
        fait?;
    }
    Ok(i)
}
/// Plus clair que le fond, un peu plus d'un tiers de blanc : trois additions par point, pour trois grands écrans d'un coup.
fn eclaircir(p: u32) -> u32 {
    (p >> 1 & 0x7f7f7f) + (p >> 3 & 0x1f1f1f) + 0x5f5f5f
}
/// Une étiquette claire aux bouts ronds, avec son texte sombre. `seule` : le reste de l'image devient transparent.
fn etiquette(i: &mut Image, r: RECT, texte: &str, k: f32, seule: bool) {
    let (l, rayon) = (i.l, (r.bottom - r.top) as f32 / 2.0);
    let part = |x: i32, y: i32| {
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (r.left as f32 + rayon - cx).max(cx - (r.right as f32 - rayon)).max(0.0);
        (rayon - dx.hypot(cy - (r.top as f32 + rayon)) + 0.5).clamp(0.0, 1.0)
    };
    const CLAIR: u32 = 0xfb;
    let points = i.points();
    for y in r.top..r.bottom {
        for x in r.left..r.right {
            let (p, a) = (&mut points[(y * l + x) as usize], part(x, y));
            let m = |d: u32| (((*p >> d & 0xff) as f32) * (1.0 - a) + CLAIR as f32 * a).round() as u32;
            *p = m(16) << 16 | m(8) << 8 | m(0);
        }
    }
    unsafe {
        let f = police(k);
        let avant = SelectObject(i.dc, f.into());
        SetBkMode(i.dc, TRANSPARENT);
        SetTextColor(i.dc, COLORREF(0x24201e));
        let mut m: Vec<u16> = texte.encode_utf16().collect();
        DrawTextW(i.dc, &mut m, &mut r.clone(), DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(i.dc, avant);
        let _ = DeleteObject(f.into());
    }
    if seule {
        // Le texte de Windows efface la transparence : elle est reposée après lui, et les couleurs suivent.
        let points = i.points();
        for y in r.top..r.bottom {
            for x in r.left..r.right {
                let (p, a) = (&mut points[(y * l + x) as usize], part(x, y));
                let m = |d: u32| if a >= 1.0 { *p >> d & 0xff } else { (CLAIR as f32 * a) as u32 };
                *p = ((a * 255.0) as u32) << 24 | m(16) << 16 | m(8) << 8 | m(0);
            }
        }
    }
}
fn police(k: f32) -> HFONT {
    unsafe { CreateFontW(-(15.0 * k).round() as i32, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI")) }
}
/// Ce qu'il faut de place à ce texte, bouts ronds compris.
fn place_du_texte(texte: &str, k: f32) -> (i32, i32) {
    unsafe {
        let (dc, f) = (CreateCompatibleDC(None), police(k));
        let avant = SelectObject(dc, f.into());
        let mut t = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &texte.encode_utf16().collect::<Vec<_>>(), &mut t);
        SelectObject(dc, avant);
        let _ = (DeleteObject(f.into()), DeleteDC(dc));
        (t.cx + (36.0 * k) as i32, (40.0 * k) as i32)
    }
}

struct Choix {
    image: Image,
    claire: Image,
    /// Le coin des écrans.
    coin: (i32, i32),
    fenetres: Vec<RECT>,
    ecrans: Vec<RECT>,
    depart: Option<POINT>,
    glisse: bool,
    vise: Option<RECT>,
    trait_: i32,
    active: bool,
    pris: Option<RECT>,
}
thread_local! { static ICI: RefCell<Option<Choix>> = const { RefCell::new(None) }; }
const CLASSE: PCWSTR = w!("OptiMonor.Capture");
const T_BARRE: usize = 1;

fn dans(r: &RECT, p: POINT) -> bool {
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}
fn croiser(a: RECT, b: RECT) -> Option<RECT> {
    let r = RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) };
    (r.left < r.right && r.top < r.bottom).then_some(r)
}
/// Le rectangle entre deux points, dans n'importe quel sens ; les deux points en font partie.
fn entre(a: POINT, b: POINT) -> RECT {
    RECT { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x) + 1, bottom: a.y.max(b.y) + 1 }
}
/// Ce qui serait pris sans glisser : la fenêtre la plus haute sous la souris, sinon l'écran.
fn sous(p: POINT, fenetres: &[RECT], ecrans: &[RECT]) -> Option<RECT> {
    fenetres.iter().chain(ecrans).find(|r| dans(r, p)).copied()
}
/// Glisser commence après quelques points : un clic qui tremble reste un clic.
const TREMBLE: i32 = 4;

impl Choix {
    fn bouger(&mut self, p: POINT) -> bool {
        if let Some(d) = self.depart {
            self.glisse |= (p.x - d.x).abs().max((p.y - d.y).abs()) > TREMBLE;
        }
        let v = match self.depart.filter(|_| self.glisse) {
            Some(d) => Some(entre(d, p)),
            None => sous(p, &self.fenetres, &self.ecrans),
        };
        std::mem::replace(&mut self.vise, v) != v
    }
    /// Chaque point n'est peint qu'une fois : rien ne clignote, sans garder une troisième image.
    fn peindre(&self, dc: HDC, sale: RECT) {
        let copier = |i: &Image, r: RECT| {
            if let Some(r) = croiser(r, sale) {
                let _ = unsafe { BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(i.dc), r.left, r.top, SRCCOPY) };
            }
        };
        if let Some(v) = self.vise {
            unsafe {
                let e = self.trait_.min((v.right - v.left) / 2).min((v.bottom - v.top) / 2);
                let bleu = CreateSolidBrush(COLORREF(0xe8_7a_1f));
                for c in [RECT { bottom: v.top + e, ..v }, RECT { top: v.bottom - e, ..v }, RECT { right: v.left + e, top: v.top + e, bottom: v.bottom - e, ..v }, RECT { left: v.right - e, top: v.top + e, bottom: v.bottom - e, ..v }] {
                    FillRect(dc, &c, bleu);
                }
                let _ = DeleteObject(bleu.into());
                copier(&self.image, RECT { left: v.left + e, top: v.top + e, right: v.right - e, bottom: v.bottom - e });
                ExcludeClipRect(dc, v.left, v.top, v.right, v.bottom);
            }
        }
        copier(&self.claire, sale);
    }
}
fn souris(l: LPARAM) -> POINT {
    POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 }
}
extern "system" fn fenetre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let avec = |g: &mut dyn FnMut(&mut Choix)| ICI.with(|c| if let Some(c) = c.try_borrow_mut().ok().as_mut().and_then(|c| c.as_mut()) { g(c) });
    let fermer = || drop(unsafe { DestroyWindow(f) });
    let bouger = |p: POINT| {
        let mut sales = [None; 2];
        avec(&mut |c| {
            let avant = c.vise;
            if c.bouger(p) {
                sales = [avant, c.vise];
            }
        });
        // Peint tout de suite, une fois l'emprunt rendu : le cadre colle à la souris.
        for r in sales.iter().flatten() {
            let _ = unsafe { InvalidateRect(Some(f), Some(r), false) };
        }
        let _ = unsafe { UpdateWindow(f) };
    };
    match m {
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(f, &mut p) };
            avec(&mut |c| c.peindre(dc, p.rcPaint));
            let _ = unsafe { EndPaint(f, &p) };
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SETCURSOR => {
            let _ = unsafe { LoadCursorW(None, IDC_CROSS).map(|c| SetCursor(Some(c))) };
            return LRESULT(1);
        }
        WM_MOUSEMOVE => bouger(souris(l)),
        WM_LBUTTONDOWN => {
            avec(&mut |c| (c.depart, c.glisse) = (Some(souris(l)), false));
            unsafe { SetCapture(f) };
        }
        WM_LBUTTONUP => {
            bouger(souris(l));
            let mut fini = false;
            avec(&mut |c| if c.depart.take().is_some() { (c.pris, fini) = (c.vise, true) });
            if fini {
                fermer();
            }
        }
        WM_RBUTTONUP => fermer(),
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => fermer(),
        WM_KEYDOWN if w.0 == VK_RETURN.0 as usize => {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            avec(&mut |c| {
                let p = POINT { x: p.x - c.coin.0, y: p.y - c.coin.1 };
                c.pris = c.ecrans.iter().find(|e| dans(e, p)).or(c.ecrans.first()).copied();
            });
            fermer();
        }
        // Une autre fenêtre passe devant : la personne est partie ailleurs.
        WM_ACTIVATE => {
            let ici = w.0 & 0xffff != WA_INACTIVE as usize;
            let mut parti = false;
            avec(&mut |c| (parti, c.active) = (c.active && !ici, c.active || ici));
            if parti {
                let _ = unsafe { PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }
        // La barre se ferme, pour une mise à jour peut-être : son fichier doit être libre.
        WM_TIMER if w.0 == T_BARRE && unsafe { FindWindowW(crate::surface::CLASSE, None) }.is_err() => fermer(),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(f, m, w, l) },
    }
    LRESULT(0)
}
/// Où est cette fenêtre dans l'image, sans ses bords invisibles.
fn cadre_de(f: HWND, tout: RECT) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { DwmGetWindowAttribute(f, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32) }.ok()?;
    croiser(r, tout).map(|r| RECT { left: r.left - tout.left, top: r.top - tout.top, right: r.right - tout.left, bottom: r.bottom - tout.top })
}
/// Les fenêtres qui se voient, de la plus haute à la plus basse, sans leurs bords invisibles. Lues avant que la nôtre ne couvre tout.
fn a_l_ecran(tout: RECT) -> Vec<RECT> {
    fenetres::toutes()
        .into_iter()
        .filter(|f| fenetres::visible(*f) && !fenetres::masquee(fenetres::h(*f)) && !fenetres::est_le_bureau(fenetres::h(*f)))
        .filter(|f| {
            // Ce que la souris traverse n'est pas une fenêtre pour la personne : les calques, les ombres, notre propre dessin.
            let ex = WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(fenetres::h(*f), GWL_EXSTYLE) } as u32);
            !ex.contains(WS_EX_TRANSPARENT) && !ex.contains(WS_EX_LAYERED | WS_EX_TOOLWINDOW) && fenetres::classe(fenetres::h(*f)) != "OptiMonor.Barre"
        })
        .filter_map(|f| cadre_de(fenetres::h(f), tout))
        .filter(|r| r.right - r.left > 8 && r.bottom - r.top > 8)
        .collect()
}
pub fn echelle(m: HMONITOR) -> f32 {
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x as f32 / 96.0
}
/// Laisse la personne choisir. Rien : elle a renoncé.
fn choisir(image: Image, tout: RECT) -> Result<(Image, Option<RECT>)> {
    let mut claire = Image::nouvelle(image.l, image.h)?;
    unsafe { BitBlt(claire.dc, 0, 0, image.l, image.h, Some(image.dc), 0, 0, SRCCOPY)? };
    claire.points().iter_mut().for_each(|p| *p = eclaircir(*p));
    let mot = t("Glisse pour une zone, clique pour une fenêtre, Entrée pour l'écran entier, Échap pour renoncer");
    let mut ecrans = vec![];
    for m in crate::barre::ecrans() {
        let e = crate::barre::infos(m).rcMonitor;
        let e = RECT { left: e.left - tout.left, top: e.top - tout.top, right: e.right - tout.left, bottom: e.bottom - tout.top };
        let k = echelle(m);
        let (l, h) = place_du_texte(mot, k);
        let l = l.min(e.right - e.left);
        let (x, y) = ((e.left + e.right - l) / 2, e.top + (28.0 * k) as i32);
        etiquette(&mut claire, RECT { left: x, top: y, right: x + l, bottom: y + h }, mot, k, false);
        ecrans.push(e);
    }
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    let k = echelle(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) });
    let mut c = Choix { image, claire, coin: (tout.left, tout.top), fenetres: a_l_ecran(tout), ecrans, depart: None, glisse: false, vise: None, trait_: (2.0 * k).round().max(2.0) as i32, active: false, pris: None };
    c.bouger(POINT { x: p.x - tout.left, y: p.y - tout.top });
    ICI.with(|i| *i.borrow_mut() = Some(c));
    unsafe {
        let h: HINSTANCE = GetModuleHandleW(None)?.into();
        let c = WNDCLASSW { lpfnWndProc: Some(fenetre), hInstance: h, lpszClassName: CLASSE, ..Default::default() };
        RegisterClassW(&c);
        // Ces deux styles ensemble disent à la barre que ce n'est pas un jeu en plein écran : elle ne s'efface pas.
        let f = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, CLASSE, &HSTRING::from(t("Capture d'écran")), WS_POPUP, tout.left, tout.top, tout.right - tout.left, tout.bottom - tout.top, None, None, Some(h), None)?;
        SetLayeredWindowAttributes(f, COLORREF(0), 255, LWA_ALPHA)?;
        let _ = ShowWindow(f, SW_SHOW);
        let _ = SetForegroundWindow(f);
        if FindWindowW(crate::surface::CLASSE, None).is_ok() {
            SetTimer(Some(f), T_BARRE, 1000, None);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    }
    let c = ICI.with(|i| i.borrow_mut().take()).ok_or_else(Error::empty)?;
    Ok((c.image, c.pris))
}
/// Les points de cette zone, opaques.
fn decouper(i: &mut Image, r: RECT) -> (u32, u32, Vec<u32>) {
    let l = i.l;
    let points = i.points();
    let v = (r.top..r.bottom).flat_map(|y| points[(y * l + r.left) as usize..(y * l + r.right) as usize].iter().map(|p| p | 0xff00_0000)).collect();
    ((r.right - r.left) as u32, (r.bottom - r.top) as u32, v)
}
pub fn en_png(l: u32, h: u32, v: &[u32]) -> Result<Vec<u8>> {
    unsafe {
        let u: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let e = u.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let mut i = None;
        e.CreateNewFrame(&mut i, std::ptr::null_mut())?;
        let i = i.ok_or_else(Error::empty)?;
        i.Initialize(None)?;
        i.SetSize(l, h)?;
        let mut sorte = GUID_WICPixelFormat24bppBGR;
        i.SetPixelFormat(&mut sorte)?;
        if sorte != GUID_WICPixelFormat24bppBGR {
            return Err(E_FAIL.into());
        }
        let ligne = (l as usize * 3).next_multiple_of(4);
        let mut o = vec![0u8; ligne * h as usize];
        for (o, v) in o.chunks_exact_mut(ligne).zip(v.chunks_exact(l as usize)) {
            o.chunks_exact_mut(3).zip(v).for_each(|(o, p)| o.copy_from_slice(&p.to_le_bytes()[..3]));
        }
        i.WritePixels(h, ligne as u32, &o)?;
        i.Commit()?;
        e.Commit()?;
        let g = GetHGlobalFromStream(&s)?;
        let mut fin = Default::default();
        s.Stat(&mut fin, windows::Win32::System::Com::STATFLAG_NONAME)?;
        let p = GlobalLock(g) as *const u8;
        let r = std::slice::from_raw_parts(p, fin.cbSize as usize).to_vec();
        let _ = GlobalUnlock(g);
        Ok(r)
    }
}
/// L'image sous deux formes : celle que tous les programmes lisent, et un PNG pour ceux qui le préfèrent.
pub fn copier(l: u32, h: u32, v: &[u32], png: &[u8]) -> Result<()> {
    let e = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 32, biSizeImage: l * h * 4, ..Default::default() };
    let donner = |sorte: u32, morceaux: &mut dyn Iterator<Item = &[u8]>, taille: usize| unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, taille)?;
        let mut p = GlobalLock(g) as *mut u8;
        for m in morceaux {
            std::ptr::copy_nonoverlapping(m.as_ptr(), p, m.len());
            p = p.add(m.len());
        }
        let _ = GlobalUnlock(g);
        // Accepté, ce bloc est à Windows : il ne se libère plus d'ici.
        SetClipboardData(sorte, Some(HANDLE(g.0))).map(|_| ())
    };
    const CF_DIB: u32 = 8;
    let octets = |v: &[u32]| unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, size_of_val(v)) };
    unsafe {
        let tete = std::slice::from_raw_parts(&e as *const _ as *const u8, size_of_val(&e));
        // Une fenêtre à nous : sans elle, Windows refuse ce qu'on lui donne.
        let f = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        // Un autre programme peut le tenir un instant.
        let mut essais = 0;
        while let Err(e) = OpenClipboard(Some(f)) {
            essais += 1;
            if essais == 20 {
                return Err(e);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let r = EmptyClipboard().and_then(|_| {
            // De bas en haut, comme le veut cette vieille forme.
            donner(CF_DIB, &mut std::iter::once(tete).chain(v.chunks_exact(l as usize).rev().map(octets)), tete.len() + size_of_val(v))?;
            donner(RegisterClipboardFormatW(w!("PNG")), &mut std::iter::once(png), png.len())
        });
        let _ = (CloseClipboard(), DestroyWindow(f));
        r
    }
}
fn dossier() -> Option<PathBuf> {
    fenetres::prendre(unsafe { SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None) }.ok()?).map(PathBuf::from)
}
/// Un nom qui n'existe pas encore : rien n'est jamais remplacé.
fn garder(d: &std::path::Path, png: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(d)?;
    let h = unsafe { GetLocalTime() };
    let nom = format!("{} {:04}-{:02}-{:02} {:02}{:02}{:02}", t("Capture d'écran"), h.wYear, h.wMonth, h.wDay, h.wHour, h.wMinute, h.wSecond);
    let mut n = 1;
    loop {
        let f = d.join(if n == 1 { format!("{nom}.png") } else { format!("{nom} ({n}).png") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&f) {
            Ok(mut o) => return o.write_all(png).map(|_| f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(e),
        }
    }
}
/// Deux secondes en bas de l'écran, que la souris traverse.
fn dire(mot: &str, ou: POINT) -> Result<()> {
    let m = unsafe { MonitorFromPoint(ou, MONITOR_DEFAULTTONEAREST) };
    let (k, e) = (echelle(m), crate::barre::infos(m).rcMonitor);
    let (l, h) = place_du_texte(mot, k);
    let mut i = Image::nouvelle(l, h)?;
    etiquette(&mut i, RECT { left: 0, top: 0, right: l, bottom: h }, mot, k, true);
    unsafe {
        let f = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)?;
        let melange = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        UpdateLayeredWindow(f, None, Some(&POINT { x: (e.left + e.right - l) / 2, y: e.bottom - (110.0 * k) as i32 - h }), Some(&SIZE { cx: l, cy: h }), Some(i.dc), Some(&POINT::default()), COLORREF(0), Some(&melange), ULW_ALPHA)?;
        let _ = ShowWindow(f, SW_SHOWNOACTIVATE);
        SetTimer(None, 0, 1800, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() && m.message != WM_TIMER {
            DispatchMessageW(&m);
        }
        DestroyWindow(f)
    }
}
/// `--capture choisir`, `tout`, `devant` ou `dire:…`.
pub fn tenir(quoi: &str) -> i32 {
    let mot = quoi.strip_prefix(DIRE);
    // Une seule à la fois : un second appui pendant le choix ne photographie pas le choix.
    let _seule = unsafe { CreateMutexW(None, true, if mot.is_some() { w!("Local\\OptiMonor.Barre.Mot") } else { w!("Local\\OptiMonor.Barre.Capture") }) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return 0;
    }
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let fait = match mot {
        Some(m) => {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            dire(m, p)
        }
        None => prendre(quoi),
    };
    match fait {
        Ok(()) => 0,
        Err(e) => {
            noter(&format!("capture d'écran : {e}"));
            1
        }
    }
}
fn prendre(quoi: &str) -> Result<()> {
    let tout = ensemble();
    let devant = cadre_de(unsafe { GetForegroundWindow() }, tout);
    let mut image = photographier(tout)?;
    crate::hdr::corriger(image.points(), tout);
    let entier = RECT { left: 0, top: 0, right: image.l, bottom: image.h };
    let tout_de_suite = quoi != CHOISIR;
    let (mut image, pris) = match quoi {
        TOUT => (image, Some(entier)),
        DEVANT => (image, devant),
        _ => choisir(image, tout)?,
    };
    let Some(r) = pris.and_then(|r| croiser(r, entier)) else { return Ok(()) };
    let (l, h, v) = decouper(&mut image, r);
    drop(image);
    let png = en_png(l, h, &v)?;
    let copie = copier(l, h, &v, &png);
    let garde = dossier().ok_or_else(|| std::io::Error::other("pas de dossier")).and_then(|d| garder(&d, &png));
    if let Err(e) = &copie {
        noter(&format!("capture non copiée : {e}"));
    }
    if let Err(e) = &garde {
        noter(&format!("capture non gardée : {e}"));
    }
    // Celles-là servent surtout en jeu : rien ne vient se poser dessus.
    if tout_de_suite {
        return copie;
    }
    let mot = match (copie.is_ok(), garde.is_ok()) {
        (true, true) => t("Copiée, et gardée dans Captures d'écran"),
        (true, false) => t("Copiée. Elle n'a pas pu être gardée dans Captures d'écran"),
        (false, true) => t("Gardée dans Captures d'écran. Un autre programme tient le presse-papiers"),
        (false, false) => t("La capture n'a pas pu être gardée"),
    };
    dire(mot, POINT { x: tout.left + (r.left + r.right) / 2, y: tout.top + (r.top + r.bottom) / 2 })
}

/// La copie ordinaire de tous les écrans, pour `hdr`.
#[cfg(test)]
pub fn pour_l_essai() -> (Vec<u32>, RECT) {
    let tout = ensemble();
    (photographier(tout).unwrap().points().iter().map(|p| p & 0xff_ffff).collect(), tout)
}

#[cfg(test)]
mod essais {
    use super::*;
    const E: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    const A: RECT = RECT { left: 100, top: 100, right: 500, bottom: 400 };
    const B: RECT = RECT { left: 0, top: 0, right: 900, bottom: 900 };
    #[test]
    fn plus_clair_et_sans_deborder() {
        assert_eq!((eclaircir(0), eclaircir(0xffffff)), (0x5f5f5f, 0xfdfdfd));
        for c in 0..=255u32 {
            let p = eclaircir(c << 16 | c << 8 | c);
            assert!(p >> 24 == 0 && (p & 0xff) + 2 >= c && p >> 16 == p & 0xff, "{c}");
        }
    }
    #[test]
    fn ce_qui_est_vise() {
        let p = |x, y| POINT { x, y };
        assert_eq!(sous(p(200, 200), &[A, B], &[E]), Some(A), "la plus haute");
        assert_eq!(sous(p(50, 50), &[A, B], &[E]), Some(B));
        assert_eq!(sous(p(1500, 50), &[A, B], &[E]), Some(E), "le bureau : tout l'écran");
        assert_eq!(sous(p(3000, 50), &[A, B], &[E]), None);
        assert_eq!(entre(p(9, 8), p(3, 2)), RECT { left: 3, top: 2, right: 10, bottom: 9 }, "dans n'importe quel sens");
        assert_eq!(croiser(A, RECT { left: 500, top: 0, right: 600, bottom: 600 }), None);
    }
    #[test]
    fn image_relue() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let mut i = Image::nouvelle(6, 4).unwrap();
        i.points().iter_mut().enumerate().for_each(|(n, p)| *p = n as u32);
        let (l, h, v) = decouper(&mut i, RECT { left: 1, top: 2, right: 4, bottom: 4 });
        assert_eq!((l, h, v.iter().map(|p| p & 0xffffff).collect::<Vec<_>>()), (3, 2, vec![13, 14, 15, 19, 20, 21]));
        let png = en_png(l, h, &v).unwrap();
        assert_eq!((&png[..4], &png[16..24]), (&b"\x89PNG"[..], &[0, 0, 0, 3, 0, 0, 0, 2][..]));
    }
    #[test]
    fn jamais_deux_fois_le_meme_nom() {
        let d = std::env::temp_dir().join(format!("opti-capture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let v: Vec<PathBuf> = (0..3).map(|n| garder(&d, &[n]).unwrap()).collect();
        assert!((0..3).all(|n| std::fs::read(&v[n as usize]).unwrap() == [n]), "{v:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
