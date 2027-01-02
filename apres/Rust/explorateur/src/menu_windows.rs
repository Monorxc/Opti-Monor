//! Le menu du clic droit de Windows et des programmes, vu de l'aide : lu ligne par ligne pour que la fenêtre le dessine, ou montré tel quel.
//! Tout ce qui est chargé ici appartient à d'autres : une ligne qui plante ou qui traîne n'emporte que l'aide, jamais la fenêtre.
use crate::aide::*;
use crate::chemins;
use crate::lien::*;
#[cfg(any(test, feature = "scenario"))]
use crate::operations;
use crate::toile::Image;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// Le menu ouvert dans ce fil : ses sous-menus se remplissent, et se dessinent, pendant qu'il est montré.
    static MENU: RefCell<Option<(Option<IContextMenu2>, Option<IContextMenu3>)>> = const { RefCell::new(None) };
    /// Ce que la fenêtre demande au menu de ce fil.
    static ORDRES: RefCell<Vec<(u32, u32)>> = const { RefCell::new(vec![]) };
}
/// Combien de fois la fenêtre a demandé que tout menu se ferme : un menu demandé avant ne s'ouvre plus.
pub static MENUS_FERMES: AtomicU32 = AtomicU32::new(0);
/// Une ligne choisie que son menu n'a pas encore prise : l'aide ne part pas entre les deux.
pub static A_PRENDRE: AtomicUsize = AtomicUsize::new(0);
/// Les menus ouverts : leur fenêtre invisible, et leur numéro.
static MENUS: Mutex<Vec<(isize, u32)>> = Mutex::new(vec![]);
const M_FIN: u32 = WM_APP + 1;
pub const M_DEPLIER: u32 = WM_APP + 2;
pub const M_CHOISIR: u32 = WM_APP + 3;
fn menus() -> std::sync::MutexGuard<'static, Vec<(isize, u32)>> {
    MENUS.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn fermer_les_menus() {
    MENUS_FERMES.fetch_add(1, Ordering::SeqCst);
    for (f, _) in menus().iter() {
        let _ = unsafe { PostMessageW(Some(HWND(*f as _)), M_FIN, WPARAM(0), LPARAM(0)) };
    }
}
pub fn ordonner(id: u32, quoi: u32, n: u32) {
    if let Some((f, _)) = menus().iter().find(|m| m.1 == id) {
        A_PRENDRE.fetch_add((quoi == M_CHOISIR) as usize, Ordering::SeqCst);
        if unsafe { PostMessageW(Some(HWND(*f as _)), quoi, WPARAM(n as usize), LPARAM(0)) }.is_err() {
            A_PRENDRE.fetch_sub((quoi == M_CHOISIR) as usize, Ordering::SeqCst);
        }
    }
}
/// Le menu est fini : dit une seule fois à la fenêtre, même si tout s'arrête en route.
pub struct Fin(Option<(u32, Sortie)>);
impl Fin {
    pub fn nouvelle(id: u32, s: Sortie) -> Fin {
        Fin(Some((id, s)))
    }
    fn dire(&mut self, verbe: String) {
        if let Some((id, s)) = self.0.take() {
            dire(&s, &Reponse::Menu { id, verbe });
        }
    }
}
impl Drop for Fin {
    fn drop(&mut self) {
        self.dire(String::new());
    }
}
/// Tenu tant que ce menu est ouvert.
struct Inscrit(isize);
impl Inscrit {
    fn nouveau(f: HWND, id: u32) -> Inscrit {
        menus().push((f.0 as isize, id));
        Inscrit(f.0 as isize)
    }
}
impl Drop for Inscrit {
    fn drop(&mut self) {
        menus().retain(|m| m.0 != self.0);
    }
}
/// Montre un menu de Windows et attend le choix. Il ne reste jamais seul à l'écran : ni sans sa fenêtre, ni devant un autre programme.
#[cfg(not(feature = "scenario"))]
unsafe fn suivre_menu(h: HMENU, f: HWND, id: u32, tour: u32, c: &Clic) -> u32 {
    let maitre = HWND(c.fenetre as _);
    let mut oui = 0;
    SendMessageTimeoutW(maitre, crate::fenetre::M_DEVANT, WPARAM(std::process::id() as usize), LPARAM(id as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut oui));
    if oui == 0 || tour != MENUS_FERMES.load(Ordering::SeqCst) {
        return 0;
    }
    let _ = SetForegroundWindow(f);
    DEVANT.set((c.fenetre, GetForegroundWindow() == f));
    SetTimer(Some(f), 1, 150, None);
    let choix = TrackPopupMenuEx(h, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, c.x, c.y, f, None).0 as u32;
    let _ = KillTimer(Some(f), 1);
    // Conseil de Windows : sans ce message, un deuxième clic droit peut refermer le menu aussitôt.
    let _ = PostMessageW(Some(f), WM_NULL, WPARAM(0), LPARAM(0));
    choix
}
thread_local! {
    /// La fenêtre du menu ouvert dans ce fil, et s'il avait le premier plan en s'ouvrant.
    static DEVANT: std::cell::Cell<(isize, bool)> = const { std::cell::Cell::new((0, false)) };
}
/// Rend le premier plan à la fenêtre, si la personne n'est pas déjà ailleurs.
unsafe fn rendre_la_main(f: HWND, maitre: isize) {
    if GetForegroundWindow() == f {
        let _ = SetForegroundWindow(HWND(maitre as _));
    }
}
extern "system" fn recevoir_menu(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let (maitre, devant) = DEVANT.get();
        let maitre = HWND(maitre as _);
        if matches!(m, M_FIN | M_DEPLIER | M_CHOISIR) {
            ORDRES.with(|o| o.borrow_mut().push((m, w.0 as u32)));
        }
        if m == M_FIN || m == WM_TIMER && (!IsWindow(Some(maitre)).as_bool() || IsIconic(maitre).as_bool() || devant && GetForegroundWindow() != f) {
            let _ = EndMenu();
            return LRESULT(0);
        }
    }
    if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
        let (m2, m3) = MENU.with(|x| x.borrow().clone()).unwrap_or_default();
        unsafe {
            if let Some(x) = m3 {
                let mut r = LRESULT(0);
                if x.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok() {
                    return if m == WM_MENUCHAR { r } else { LRESULT((m != WM_INITMENUPOPUP) as isize) };
                }
            } else if let Some(x) = m2.filter(|_| m != WM_MENUCHAR) {
                if x.HandleMenuMsg(m, w, l).is_ok() {
                    return LRESULT((m != WM_INITMENUPOPUP) as isize);
                }
            }
        }
    }
    unsafe { DefWindowProcW(f, m, w, l) }
}
/// Une liste d'identifiants de Windows, rendue toute seule.
struct Pidl(*mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}
fn pidl(p: &Path) -> Result<Pidl> {
    let mut x = std::ptr::null_mut();
    unsafe { SHParseDisplayName(PCWSTR(chemins::large(p).as_ptr()), None, &mut x, 0, None)? };
    Ok(Pidl(x))
}
/// `T` : le menu de ces éléments, ou de quoi les donner à un programme.
unsafe fn objet_de<T: Interface>(c: &Clic, f: HWND) -> Result<T> {
    if c.dossier.as_os_str().is_empty() {
        // Un disque : son parent est « Ce PC ».
        let p = pidl(Path::new(c.noms.first().ok_or(E_INVALIDARG)?))?;
        let mut seul = std::ptr::null_mut();
        let d: IShellFolder = SHBindToParent(p.0, Some(&mut seul))?;
        return d.GetUIObjectOf(f, &[seul as *const _], None);
    }
    let p = pidl(&c.dossier)?;
    let d: IShellFolder = SHBindToObject(None, p.0, None)?;
    if c.noms.is_empty() {
        return d.CreateViewObject(f);
    }
    let mut v = vec![];
    for n in &c.noms {
        let mut x = std::ptr::null_mut();
        d.ParseDisplayName(f, None, PCWSTR(chemins::large(n).as_ptr()), None, &mut x, std::ptr::null_mut())?;
        v.push(Pidl(x));
    }
    let adresses: Vec<*const ITEMIDLIST> = v.iter().map(|x| x.0 as *const _).collect();
    d.GetUIObjectOf(f, &adresses, None)
}
/// Un seul des modules que Windows charge pour son menu.
unsafe fn module(clsid: &GUID, c: &Clic, f: HWND) -> Result<IContextMenu> {
    let x: IShellExtInit = CoCreateInstance(clsid, None, CLSCTX_INPROC_SERVER)?;
    let d = if c.dossier.as_os_str().is_empty() { None } else { Some(pidl(&c.dossier)?) };
    let v: Option<IDataObject> = if c.noms.is_empty() { None } else { Some(objet_de(c, f)?) };
    x.Initialize(d.as_ref().map(|d| d.0 as *const _), v.as_ref(), None)?;
    x.cast()
}
/// Ceux de « Nouveau » et de « Ouvrir avec » : ils sont à Windows.
const NOUVEAU: GUID = GUID::from_u128(0xD969A300_E7FF_11d0_A93B_00A0C90F2719);
const AVEC: GUID = GUID::from_u128(0x09799AFB_AD67_11d1_ABCD_00C04FC30936);
/// Ceux qui épinglent, à Windows aussi : au menu Démarrer, puis à la barre des tâches. Le second ne propose rien hors de l'Explorateur de Windows.
const EPINGLER: [GUID; 2] = [GUID::from_u128(0x470C0EBD_5D73_4d58_9CED_E91E22E23282), GUID::from_u128(0x90AA3A4E_1CBA_4233_B8BB_535773D48449)];
/// Les commandes du deuxième module sont décalées d'autant.
const DEUXIEME: u32 = 0x4000;
fn verbe(m: &IContextMenu, n: usize) -> String {
    let mut o = [0u16; 128];
    let ok = unsafe { m.GetCommandString(n, GCS_VERBW, None, PSTR(o.as_mut_ptr().cast()), 128) }.is_ok();
    if ok { String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(0)]).to_lowercase() } else { String::new() }
}
/// Ce que la fenêtre fait elle-même : ses gardes, son Annuler et ses onglets passent d'abord.
fn pour_la_fenetre(v: &str, un_dossier: bool) -> bool {
    ["delete", "rename", "cut", "copy", "paste", "newfolder"].contains(&v) || un_dossier && ["open", "explore", "opennewwindow", "opennewtab", "opennewprocess"].contains(&v)
}
/// Cette commande est-elle dans le sous-menu « Nouveau » de Windows ? Il se reconnaît à sa commande « nouveau dossier ».
unsafe fn dans_nouveau(h: HMENU, m: &IContextMenu, choix: u32) -> bool {
    (0..GetMenuItemCount(Some(h))).map(|n| GetSubMenu(h, n)).filter(|s| !s.is_invalid()).any(|s| {
        let v: Vec<u32> = (0..GetMenuItemCount(Some(s))).map(|n| GetMenuItemID(s, n)).filter(|i| (1..EN_PLUS).contains(i)).collect();
        v.contains(&choix) && v.iter().any(|i| verbe(m, *i as usize - 1) == "newfolder")
    })
}
fn dedans(d: &Path) -> std::collections::HashSet<std::ffi::OsString> {
    std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.file_name()).collect()).unwrap_or_default()
}

// ------------------------------------------------------------------ Lire un menu ------
fn sans_souligne(s: &str) -> String {
    // « &Ouvrir » souligne le O ; « && » est un vrai « & ».
    let mut r = String::with_capacity(s.len());
    let mut c = s.chars().peekable();
    while let Some(x) = c.next() {
        if x != '&' || c.next_if_eq(&'&').is_some() {
            r.push(x);
        }
    }
    r.trim().into()
}
/// Une image sans opacité a un fond uni : il disparaît.
fn sans_fond(mut i: Image) -> Image {
    let fond = i.px.first().copied().unwrap_or(0);
    if i.px.iter().all(|p| p >> 24 == 255) && [i.w - 1, (i.h - 1) * i.w].iter().all(|c| i.px[*c as usize] == fond) {
        i.px.iter_mut().filter(|p| **p == fond).for_each(|p| *p = 0);
    }
    i
}
/// Une icône que le programme veut dessiner lui-même : sur du blanc puis sur du noir, la différence donne son opacité.
unsafe fn dessinee(h: HMENU, i: &MENUITEMINFOW, f: HWND) -> Option<Image> {
    let mut m = MEASUREITEMSTRUCT { CtlType: ODT_MENU, itemID: i.wID, itemData: i.dwItemData, ..Default::default() };
    recevoir_menu(f, WM_MEASUREITEM, WPARAM(0), LPARAM(&raw mut m as isize));
    let normal = GetSystemMetrics(SM_CXSMICON);
    let taille = |n: u32| if (8..=64).contains(&n) { n as i32 } else { normal };
    let (w, ht) = (taille(m.itemWidth), taille(m.itemHeight));
    let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -ht, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut vues = [0x00ff_ffffu32, 0].map(|fond| {
        let mut px = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let image = CreateDIBSection(Some(dc), &b, DIB_RGB_COLORS, &mut px, None, 0).ok()?;
        let avant = SelectObject(dc, image.into());
        let v = std::slice::from_raw_parts_mut(px.cast::<u32>(), (w * ht) as usize);
        v.fill(fond);
        let mut d = DRAWITEMSTRUCT { CtlType: ODT_MENU, itemID: i.wID, itemAction: ODA_DRAWENTIRE, hwndItem: HWND(h.0), hDC: dc, rcItem: RECT { left: 0, top: 0, right: w, bottom: ht }, itemData: i.dwItemData, ..Default::default() };
        recevoir_menu(f, WM_DRAWITEM, WPARAM(0), LPARAM(&raw mut d as isize));
        let _ = GdiFlush();
        let r = v.to_vec();
        SelectObject(dc, avant);
        let _ = DeleteObject(image.into());
        let _ = DeleteDC(dc);
        Some(r)
    });
    let (blanc, noir) = (vues[0].take()?, vues[1].take()?);
    let px: Vec<u32> = blanc.iter().zip(&noir).map(|(b, n)| {
        let ecart = [16, 8, 0].map(|s| (b >> s & 255).saturating_sub(n >> s & 255)).into_iter().max().unwrap_or(255);
        let a = 255 - ecart;
        let m = |s: u32| (n >> s & 255).min(a) << s;
        a << 24 | m(16) | m(8) | m(0)
    }).collect();
    px.iter().any(|p| p >> 24 > 0).then_some(Image { w: w as u32, h: ht as u32, px })
}
/// Les lignes de ce menu. `sous` : les sous-menus déjà vus, dans l'ordre de leurs numéros. Rend aussi vrai si une ligne n'a pas de texte à nous donner.
unsafe fn lignes_de(h: HMENU, m: &IContextMenu, f: HWND, sous: &mut Vec<HMENU>) -> (Vec<LigneWin>, bool) {
    let (mut v, mut manque) = (vec![], false);
    for n in 0..GetMenuItemCount(Some(h)).max(0) {
        let mut b = [0u16; 512];
        let mut i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_BITMAP | MIIM_DATA | MIIM_STRING, dwTypeData: PWSTR(b.as_mut_ptr()), cch: b.len() as u32, ..Default::default() };
        if GetMenuItemInfoW(h, n as u32, true, &mut i).is_err() {
            manque = true;
            continue;
        }
        if i.fType.contains(MFT_SEPARATOR) {
            v.push(LigneWin::default());
            continue;
        }
        let lance = i.hSubMenu.is_invalid() && (1..EN_PLUS).contains(&i.wID);
        let mut texte = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
        if texte.trim().is_empty() && lance {
            // Elle se dessine elle-même : elle a parfois dit ailleurs ce qu'elle fait.
            let mut b = [0u16; 256];
            if m.GetCommandString(i.wID as usize - 1, GCS_HELPTEXTW, None, PSTR(b.as_mut_ptr().cast()), 256).is_ok() {
                texte = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            }
        }
        // Notre propre action, quand les dossiers s'ouvrent ici : dans notre menu, c'est « Ouvrir ».
        if lance && verbe(m, i.wID as usize - 1).eq_ignore_ascii_case(crate::defaut::VERBE) {
            continue;
        }
        let (texte, touche) = texte.split_once('\t').map_or((texte.as_str(), ""), |x| x);
        let texte = sans_souligne(texte);
        if texte.is_empty() {
            manque = true;
            continue;
        }
        let image = match i.hbmpItem.0 as isize {
            -1 => dessinee(h, &i, f),
            // Vide, ou un signe de Windows (fermer, réduire...).
            0..=11 => None,
            _ => points(i.hbmpItem).ok().map(sans_fond),
        }.filter(|i| i.w <= 64 && i.h <= 64);
        if !i.hSubMenu.is_invalid() {
            sous.push(i.hSubMenu);
        }
        v.push(LigneWin { verbe: if lance { verbe(m, i.wID as usize - 1) } else { String::new() }, texte, touche: touche.trim().into(), commande: if lance { i.wID } else { 0 }, sous: if i.hSubMenu.is_invalid() { 0 } else { sous.len() as u32 }, gris: i.fState.0 & MFS_DISABLED.0 != 0, coche: i.fState.contains(MFS_CHECKED), fort: i.fState.contains(MFS_DEFAULT), image, dessous: vec![] });
    }
    (v, manque)
}

// -------------------------------------------------------- À quel programme est-ce ------
/// Un programme, tel qu'il se présente lui-même dans son fichier.
#[derive(Clone, Debug, PartialEq)]
struct Programme {
    editeur: String,
    nom: String,
}
fn programme(p: &Path) -> Option<Programme> {
    let c = chemins::large(p);
    unsafe {
        let n = GetFileVersionInfoSizeW(PCWSTR(c.as_ptr()), None);
        let mut o = vec![0u8; n as usize];
        GetFileVersionInfoW(PCWSTR(c.as_ptr()), None, n, o.as_mut_ptr().cast()).ok()?;
        let lire = |q: &str| {
            let (mut a, mut n) = (std::ptr::null_mut(), 0u32);
            let ok = VerQueryValueW(o.as_ptr().cast(), PCWSTR(chemins::large(q).as_ptr()), &mut a, &mut n).as_bool() && n > 0;
            ok.then(|| (a, n as usize))
        };
        let (l, n) = lire("\\VarFileInfo\\Translation").filter(|x| x.1 >= 4)?;
        let _ = n;
        let l = std::slice::from_raw_parts(l as *const u16, 2);
        let texte = |q: &str| {
            let (a, n) = lire(&format!("\\StringFileInfo\\{:04x}{:04x}\\{q}", l[0], l[1]))?;
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(a as *const u16, n)).trim_matches(['\0', ' ']).to_string();
            Some(s).filter(|s| !s.is_empty())
        };
        Some(Programme { editeur: texte("CompanyName")?, nom: texte("ProductName")? })
    }
}
fn registre(cle: &str, valeur: &str) -> Option<String> {
    let mut o = vec![0u16; 1024];
    let mut n = 2048u32;
    let (c, v) = (chemins::large(cle), chemins::large(valeur));
    // Les variables comme %SystemRoot% sont remplacées par Windows.
    unsafe { RegGetValueW(HKEY_CLASSES_ROOT, PCWSTR(c.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ, None, Some(o.as_mut_ptr().cast()), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0)?])).filter(|s| !s.is_empty())
}
fn sous_cles(cle: &str) -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_CLASSES_ROOT, PCWSTR(chemins::large(cle).as_ptr()), None, KEY_READ, &mut h).is_ok() {
            loop {
                let (mut b, mut n) = ([0u16; 256], 256);
                if RegEnumKeyExW(h, v.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                    break;
                }
                v.push(String::from_utf16_lossy(&b[..n as usize]));
            }
            let _ = RegCloseKey(h);
        }
    }
    v
}
/// Où Windows range ce qui s'ajoute au menu de ces éléments.
fn classes(c: &Clic) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let Some(n) = c.noms.first() else { return s(&["Directory\\Background"]) };
    if c.dossier.as_os_str().is_empty() {
        return s(&["Drive", "Folder"]);
    }
    let p = c.dossier.join(n);
    if p.is_dir() {
        return s(&["Directory", "Folder", "AllFilesystemObjects"]);
    }
    let mut v = s(&["*", "AllFilesystemObjects"]);
    if let Some(e) = p.extension().map(|e| format!(".{}", e.to_string_lossy())) {
        v.extend(registre(&e, ""));
        v.push(format!("SystemFileAssociations\\{e}"));
        v.push(e);
    }
    v
}
/// Le programme d'une ligne de commande : « "C:\…\x.exe" -o "%1" ».
fn exe_de(commande: &str) -> Option<PathBuf> {
    let c = commande.trim_start();
    let e = match c.strip_prefix('"') {
        Some(r) => r.split('"').next()?,
        None => &c[..c.to_ascii_lowercase().find(".exe")? + 4],
    };
    Some(PathBuf::from(e)).filter(|p| p.is_absolute())
}
/// Ce qui est à Windows n'est pas « un programme ».
fn de_windows(p: &Path) -> bool {
    std::env::var_os("SystemRoot").is_some_and(|w| chemins::dedans(p, Path::new(&w)))
}
fn du_verbe(classes: &[String], v: &str) -> Option<Programme> {
    if v.is_empty() || v.contains('\\') {
        return None;
    }
    let e = exe_de(&classes.iter().find_map(|c| registre(&format!("{c}\\shell\\{v}\\command"), ""))?)?;
    if de_windows(&e) { None } else { programme(&e) }
}
/// Réunit sous une seule ligne celles d'un même programme. `v` : le programme, et où sont ses lignes.
fn reunir(lignes: Vec<LigneWin>, v: Vec<(Programme, Vec<usize>)>) -> Vec<LigneWin> {
    let mut lignes: Vec<Option<LigneWin>> = lignes.into_iter().map(Some).collect();
    for (p, ou) in v.into_iter().filter(|x| x.1.len() > 1) {
        let dessous: Vec<LigneWin> = ou.iter().filter_map(|n| lignes[*n].take()).collect();
        lignes[ou[0]] = Some(LigneWin { texte: p.nom, image: dessous.iter().find_map(|l| l.image.clone()), dessous, ..Default::default() });
    }
    lignes.into_iter().flatten().collect()
}
/// Où ces textes se suivent dans le menu, les traits mis à part. `None` : pas tous, ou deux fois. Alors rien n'est sûr.
fn suite(lignes: &[LigneWin], textes: &[String]) -> Option<Vec<usize>> {
    let ou: Vec<usize> = (0..lignes.len()).filter(|n| !lignes[*n].trait_()).collect();
    let mut la = ou.windows(textes.len().max(1)).filter(|w| w.iter().zip(textes).all(|(n, t)| lignes[*n].texte == *t));
    let un = la.next()?.to_vec();
    (textes.len() > 1 && la.next().is_none()).then_some(un)
}
unsafe fn textes_de(h: HMENU) -> Vec<String> {
    (0..GetMenuItemCount(Some(h)).max(0)).filter_map(|n| {
        let mut b = [0u16; 512];
        let k = GetMenuStringW(h, n as u32, Some(&mut b), MF_BYPOSITION).max(0) as usize;
        let s = String::from_utf16_lossy(&b[..k]);
        Some(sans_souligne(s.split('\t').next()?)).filter(|s| !s.is_empty())
    }).collect()
}
/// Quelles lignes sont au même programme : d'après leur commande dans le registre, ou d'après ce que son module ajoute quand il est seul.
unsafe fn programmes(lignes: &[LigneWin], c: &Clic, f: HWND) -> Vec<(Programme, Vec<usize>)> {
    let classes = classes(c);
    let mut v: Vec<(Programme, Vec<usize>)> = vec![];
    let mut ajouter = |p: Programme, ou: Vec<usize>| match v.iter_mut().find(|x| x.0 == p) {
        Some(x) => {
            x.1.extend(ou);
            x.1.sort();
            x.1.dedup();
        }
        None => v.push((p, ou)),
    };
    for (n, l) in lignes.iter().enumerate().filter(|x| x.1.commande > 0) {
        if let Some(p) = du_verbe(&classes, &l.verbe) {
            ajouter(p, vec![n]);
        }
    }
    let mut vus = vec![];
    for k in classes.iter().map(|c| format!("{c}\\shellex\\ContextMenuHandlers")) {
        for n in sous_cles(&k) {
            let id = registre(&format!("{k}\\{n}"), "").filter(|v| v.starts_with('{')).unwrap_or(n);
            if vus.contains(&id) {
                continue;
            }
            vus.push(id.clone());
            let Some(dll) = registre(&format!("CLSID\\{id}\\InprocServer32"), "").map(|d| PathBuf::from(d.trim_matches('"'))) else { continue };
            // Defender est à Windows, même rangé ailleurs.
            if !dll.is_absolute() || de_windows(&dll) || dll.components().any(|d| d.as_os_str().eq_ignore_ascii_case("Windows Defender")) {
                continue;
            }
            let Some(p) = programme(&dll) else { continue };
            let Ok(clsid) = CLSIDFromString(PCWSTR(chemins::large(&id).as_ptr())) else { continue };
            let Ok(seul) = module(&clsid, c, f) else { continue };
            let Ok(h) = CreatePopupMenu() else { continue };
            if seul.QueryContextMenu(h, 0, 1, EN_PLUS - 1, drapeaux(c)).is_ok() {
                let textes = textes_de(h);
                if let Some(ou) = suite(lignes, &textes) {
                    ajouter(p, ou);
                }
            }
            let _ = DestroyMenu(h);
        }
    }
    v
}

// --------------------------------------------------------------------- L'ouvrir ------
const EN_PLUS: u32 = 0x7ff0;
fn drapeaux(c: &Clic) -> u32 {
    CMF_NORMAL | CMF_EXPLORE | if c.etendu { CMF_EXTENDEDVERBS } else { 0 } | if c.noms.is_empty() { CMF_NODEFAULT } else { CMF_CANRENAME | CMF_ITEMMENU }
}
unsafe fn interroger(m: IContextMenu, c: &Clic) -> Result<(IContextMenu, HMENU)> {
    let h = CreatePopupMenu()?;
    m.QueryContextMenu(h, 0, 1, EN_PLUS - 1, drapeaux(c)).ok()?;
    Ok((m, h))
}
/// Le menu entier. Windows cherche à part, la première fois, les lignes du nouveau menu de Windows 11 (terminal, WinRAR, ChatGPT...) : il répond d'abord sans elles, alors on lui redemande.
unsafe fn complet(c: &Clic, f: HWND) -> Result<(IContextMenu, HMENU)> {
    static ENTIER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let mut v = interroger(objet_de(c, f)?, c)?;
    let debut = std::time::Instant::now();
    while !ENTIER.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let autre = interroger(objet_de(c, f)?, c)?;
        let plus = GetMenuItemCount(Some(autre.1)) > GetMenuItemCount(Some(v.1));
        let _ = DestroyMenu(std::mem::replace(&mut v, autre).1);
        if plus || debut.elapsed().as_millis() > 900 {
            ENTIER.store(true, Ordering::SeqCst);
        }
    }
    Ok(v)
}
/// La fenêtre invisible à qui Windows et les programmes parlent pendant que le menu est ouvert.
unsafe fn fenetre(c: &Clic) -> Result<HWND> {
    let i: HINSTANCE = GetModuleHandleW(None)?.into();
    let nom = w!("OptiMonorDossiersMenu");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(recevoir_menu), hInstance: i, lpszClassName: nom, ..Default::default() });
    CreateWindowExW(WS_EX_TOOLWINDOW, nom, w!("Opti Monor"), WS_POPUP, c.x, c.y, 0, 0, None, None, Some(i), None)
}
unsafe fn prendre(m: &IContextMenu) {
    MENU.with(|x| *x.borrow_mut() = Some((m.cast().ok(), m.cast().ok())));
}
/// Le menu de Windows tel quel, ou une action directe (« properties »). Dans un fil à lui.
pub fn montrer(tour: u32, c: &Clic, mut fin: Fin) {
    let id = fin.0.as_ref().map_or(0, |x| x.0);
    let _ = unsafe {
        (|| -> Result<()> {
            let f = fenetre(c)?;
            let (m, h) = if c.verbe.is_empty() { complet(c, f)? } else { interroger(objet_de(c, f)?, c)? };
            #[allow(unused_mut)]
            let mut choix = 0;
            if c.verbe.is_empty() {
                prendre(&m);
                let _inscrit = Inscrit::nouveau(f, id);
                #[cfg(not(feature = "scenario"))]
                {
                    choix = suivre_menu(h, f, id, tour, c);
                }
                let _ = tour;
            }
            conclure(choix, c, f, h, &m, &mut fin);
            Ok(())
        })()
    };
}
/// Lit un menu, répond à ce que la fenêtre en demande, puis lance la ligne choisie. Tant que rien n'est choisi, l'aide peut partir sans l'attendre : un module figé ne la retient pas.
pub fn lire_a_part(id: u32, quoi: Quoi, c: Clic, s: Sortie) {
    let tour = MENUS_FERMES.load(Ordering::SeqCst);
    let mut fin = Fin::nouvelle(id, s.clone());
    let _ = std::thread::Builder::new().stack_size(1 << 20).spawn(move || unsafe {
        let _ = OleInitialize(None);
        let _ = lire(tour, id, quoi, &c, &s, &mut fin);
        drop(fin);
        OleUninitialize();
    });
}
unsafe fn lire(tour: u32, id: u32, quoi: Quoi, c: &Clic, s: &Sortie, fin: &mut Fin) -> Result<()> {
    let f = fenetre(c)?;
    let inscrit = Inscrit::nouveau(f, id);
    if tour != MENUS_FERMES.load(Ordering::SeqCst) {
        return Ok(());
    }
    if quoi == Quoi::Epingler {
        let v: Vec<_> = EPINGLER.iter().map(|g| module(g, c, f).and_then(|m| interroger(m, c)).ok()).collect();
        let mut lignes = vec![];
        for (n, (m, h)) in v.iter().enumerate().filter_map(|(n, x)| Some((n, x.as_ref()?))) {
            let l = lignes_de(*h, m, f, &mut vec![]).0;
            lignes.extend(l.into_iter().filter(|l| l.commande > 0).map(|l| LigneWin { commande: l.commande + n as u32 * DEUXIEME, ..l }));
        }
        dire(s, &Reponse::Lignes { id, sous: 0, lignes, manque: false });
        let n = attendre_un_choix(|_| {});
        if n > 0 {
            let _fini = Fini::pris();
            drop(inscrit);
            if let Some(Some((m, h))) = v.get((n / DEUXIEME) as usize) {
                prendre(m);
                conclure(n % DEUXIEME, c, f, *h, m, fin);
            }
        }
        return Ok(());
    }
    let (m, h) = match quoi {
        Quoi::Nouveau => interroger(module(&NOUVEAU, c, f)?, c)?,
        Quoi::Avec => interroger(module(&AVEC, c, f)?, c)?,
        _ => complet(c, f)?,
    };
    prendre(&m);
    let remplir = |h: HMENU| recevoir_menu(f, WM_INITMENUPOPUP, WPARAM(h.0 as usize), LPARAM(0));
    let mut sous = vec![];
    let racine = if quoi == Quoi::Tout { h } else { (0..GetMenuItemCount(Some(h)).max(0)).map(|n| GetSubMenu(h, n)).find(|s| !s.is_invalid()).ok_or(E_FAIL)? };
    remplir(racine);
    let (mut v, manque) = lignes_de(racine, &m, f, &mut sous);
    match quoi {
        Quoi::Tout => {
            #[cfg(feature = "scenario")]
            if let Some(r) = operations::ESSAI.get() {
                let l = |l: &LigneWin| format!("{}\t{}\n", l.texte, l.verbe);
                let _ = std::fs::write(r.join("menu.txt"), v.iter().map(l).collect::<String>());
            }
            let p = programmes(&v, c, f);
            v = reunir(v, p);
        }
        // « Dossier » est déjà dans le menu de la fenêtre, avec son nom à écrire et son Annuler.
        Quoi::Nouveau => v.retain(|l| l.verbe != "newfolder"),
        _ => {}
    }
    dire(s, &Reponse::Lignes { id, sous: 0, lignes: v, manque });
    let n = attendre_un_choix(|n| {
        let (lignes, manque) = match sous.get((n as usize).wrapping_sub(1)).copied() {
            Some(h) => {
                remplir(h);
                lignes_de(h, &m, f, &mut sous)
            }
            None => (vec![], true),
        };
        dire(s, &Reponse::Lignes { id, sous: n, lignes, manque });
    });
    if n > 0 {
        let _fini = Fini::pris();
        drop(inscrit);
        conclure(n, c, f, h, &m, fin);
    }
    Ok(())
}
/// Une ligne est choisie : jusqu'à la fin, l'aide ne part plus.
struct Fini;
impl Fini {
    fn pris() -> Fini {
        TRAVAUX.fetch_add(1, Ordering::SeqCst);
        A_PRENDRE.fetch_sub(1, Ordering::SeqCst);
        Fini
    }
}
impl Drop for Fini {
    fn drop(&mut self) {
        TRAVAUX.fetch_sub(1, Ordering::SeqCst);
    }
}
/// Répond aux sous-menus demandés, et rend la ligne choisie. 0 : le menu est fermé.
unsafe fn attendre_un_choix(mut deplier: impl FnMut(u32)) -> u32 {
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
        for (o, n) in ORDRES.with(|o| std::mem::take(&mut *o.borrow_mut())) {
            match o {
                M_DEPLIER => deplier(n),
                M_CHOISIR => return n,
                _ => return 0,
            }
        }
    }
    0
}
/// La ligne choisie : à la fenêtre si c'est à elle, sinon lancée ici. 0 : l'action directe, ou rien.
unsafe fn conclure(choix: u32, c: &Clic, f: HWND, h: HMENU, m: &IContextMenu, fin: &mut Fin) {
    let v = match choix {
        0 => c.verbe.clone(),
        n => verbe(m, n as usize - 1),
    };
    if choix == 0 && v.is_empty() || pour_la_fenetre(&v, c.un_dossier) {
        // Avant de répondre : un nom à écrire a besoin du clavier.
        rendre_la_main(f, c.fenetre);
        return fin.dire(v);
    }
    if cfg!(feature = "scenario") {
        // Rien n'est lancé : ce qui l'aurait été est écrit à côté, pour l'essai.
        if let Some(r) = operations_essai() {
            let _ = std::fs::write(r.join("lance.txt"), format!("{choix} {v}"));
        }
        return fin.dire(String::new());
    }
    // Windows continue parfois dans un fil à lui : ce prêt lui dit de nous compter jusqu'au bout.
    let pret = preter();
    if let Ok(p) = &pret {
        let _ = SHSetThreadRef(p);
        SHSetInstanceExplorer(p);
    }
    let avant = (c.noms.is_empty() && dans_nouveau(h, m, choix)).then(|| dedans(&c.dossier));
    if avant.is_none() {
        fin.dire(String::new());
    }
    let (a, w) = (std::ffi::CString::new(c.verbe.clone()).unwrap_or_default(), chemins::large(&c.verbe));
    let (da, dw) = (std::ffi::CString::new(c.dossier.to_string_lossy().as_bytes()).unwrap_or_default(), chemins::large(&c.dossier));
    let mut x = CMINVOKECOMMANDINFOEX { cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32, fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE | SEE_MASK_ASYNCOK, hwnd: f, nShow: SW_SHOWNORMAL.0, ptInvoke: POINT { x: c.x, y: c.y }, ..Default::default() };
    if choix == 0 {
        (x.lpVerb, x.lpVerbW) = (PCSTR(a.as_ptr().cast()), PCWSTR(w.as_ptr()));
    } else {
        (x.lpVerb, x.lpVerbW) = (PCSTR((choix as usize - 1) as _), PCWSTR((choix as usize - 1) as _));
    }
    if !c.dossier.as_os_str().is_empty() {
        (x.lpDirectory, x.lpDirectoryW) = (PCSTR(da.as_ptr().cast()), PCWSTR(dw.as_ptr()));
    }
    let _ = m.InvokeCommand((&raw const x).cast());
    // Un fichier vient d'être créé : la fenêtre le choisit, et son nom s'écrit tout de suite.
    if let Some(avant) = avant {
        let mut neufs: Vec<_> = vec![];
        for n in 0..20 {
            if n > 0 {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            neufs = dedans(&c.dossier).into_iter().filter(|n| !avant.contains(n)).collect();
            if !neufs.is_empty() {
                break;
            }
        }
        rendre_la_main(f, c.fenetre);
        // Deux à la fois : un autre programme écrit aussi ici, et rien ne dit lequel est le nôtre. Un raccourci a déjà sa fenêtre pour choisir son nom.
        fin.dire(match &neufs[..] {
            [n] if !Path::new(n).extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) => format!("neuf:{}", c.dossier.join(n).display()),
            _ => String::new(),
        });
    }
    MENU.with(|x| x.borrow_mut().take());
    let _ = DestroyMenu(h);
    // La fenêtre invisible reste tant que ce fil vit : une fenêtre ouverte par le menu peut dépendre d'elle.
    rester(c.fenetre);
    // Windows garde ce prêt pour ses prochains travaux : il nous compte jusqu'au bout.
    std::mem::forget(pret);
}
#[cfg(any(test, feature = "scenario"))]
fn operations_essai() -> Option<&'static PathBuf> {
    operations::ESSAI.get()
}
#[cfg(not(any(test, feature = "scenario")))]
fn operations_essai() -> Option<&'static PathBuf> {
    None
}
/// Certaines actions du menu ouvrent une fenêtre dans ce fil : il reste tant qu'elle est là, et un instant de plus.
fn rester(maitre: isize) {
    let mut calme = 0;
    while calme < 15 {
        unsafe {
            MsgWaitForMultipleObjects(None, false, 200, QS_ALLINPUT);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if calme == 2 {
                // Rien ne s'est ouvert devant : le clavier revient à la fenêtre.
                let f = GetForegroundWindow();
                if GetWindowThreadProcessId(f, None) == GetCurrentThreadId() && !IsWindowVisible(f).as_bool() {
                    let _ = SetForegroundWindow(HWND(maitre as _));
                }
            }
            calme = if une_fenetre(Some(GetCurrentThreadId())) { 0 } else { calme + 1 };
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn l(texte: &str) -> LigneWin {
        LigneWin { texte: texte.into(), ..Default::default() }
    }
    fn p(nom: &str) -> Programme {
        Programme { editeur: "x".into(), nom: nom.into() }
    }
    #[test]
    fn ce_que_la_fenetre_garde() {
        assert!(pour_la_fenetre("delete", false) && pour_la_fenetre("open", true) && !pour_la_fenetre("open", false) && !pour_la_fenetre("properties", true));
    }
    #[test]
    fn textes() {
        assert_eq!(sans_souligne("Open Git Ba&sh here"), "Open Git Bash here");
        assert_eq!(sans_souligne("A && B"), "A & B");
        assert_eq!(exe_de("\"C:\\Program Files\\Git\\git-bash.exe\" \"--cd=%1\""), Some("C:\\Program Files\\Git\\git-bash.exe".into()));
        assert_eq!(exe_de("C:\\a b\\x.EXE /s"), Some("C:\\a b\\x.EXE".into()));
        assert_eq!((exe_de("cmd.exe /s"), exe_de("rien")), (None, None));
    }
    #[test]
    fn regrouper() {
        let v = vec![l("Ouvrir"), l("Git GUI"), l("Git Bash"), l(""), l("Code"), l("Partager"), l(""), l("Copier le lien")];
        // Les lignes d'un module se suivent, un trait entre elles ne compte pas.
        assert_eq!(suite(&v, &["Partager".into(), "Copier le lien".into()]), Some(vec![5, 7]));
        // Une seule, une absente, ou deux endroits possibles : rien n'est sûr.
        assert_eq!(suite(&v, &["Code".into()]), None);
        assert_eq!(suite(&v, &["Partager".into(), "Autre".into()]), None);
        assert_eq!(suite(&[l("a"), l("b"), l("a"), l("b")], &["a".into(), "b".into()]), None);
        let r = reunir(v, vec![(p("Git"), vec![1, 2]), (p("Code"), vec![4]), (p("Drive"), vec![5, 7])]);
        assert_eq!(r.iter().map(|l| l.texte.as_str()).collect::<Vec<_>>(), ["Ouvrir", "Git", "", "Code", "Drive", ""]);
        assert_eq!(r[1].dessous.iter().map(|l| l.texte.as_str()).collect::<Vec<_>>(), ["Git GUI", "Git Bash"]);
        assert!(r[3].dessous.is_empty(), "une ligne seule reste une ligne");
    }
    #[test]
    fn fond_retire() {
        let i = sans_fond(Image { w: 2, h: 2, px: vec![0xffff_ffff, 0xffff_ffff, 0xffff_ffff, 0xff00_00ff] });
        assert_eq!(i.px, [0, 0, 0, 0xff00_00ff]);
    }
    /// Une fausse extension : quatre lignes et un trait, comme Google Drive. Rien d'elle n'est dans Windows.
    #[implement(IContextMenu)]
    struct Fausse;
    impl IContextMenu_Impl for Fausse_Impl {
        fn QueryContextMenu(&self, h: HMENU, ou: u32, un: u32, _: u32, _: u32) -> HRESULT {
            for (n, s) in [w!("&Partager avec Nuage"), w!(""), w!("&Copier le lien"), w!("Ouvrir &dans Nuage"), w!("Ajouter un raccourci")].into_iter().enumerate() {
                let f = if n == 1 { MF_SEPARATOR } else { MF_STRING };
                let _ = unsafe { InsertMenuW(h, ou + n as u32, MF_BYPOSITION | f, un as usize + n, s) };
            }
            HRESULT(5)
        }
        fn InvokeCommand(&self, _: *const CMINVOKECOMMANDINFO) -> Result<()> {
            Err(E_NOTIMPL.into())
        }
        fn GetCommandString(&self, _: usize, _: u32, _: *const u32, _: PSTR, _: u32) -> Result<()> {
            Err(E_NOTIMPL.into())
        }
    }
    #[test]
    fn quatre_lignes_d_un_meme_programme() {
        unsafe {
            let m: IContextMenu = Fausse.into();
            // Dans le menu entier, entre les lignes des autres.
            let h = CreatePopupMenu().unwrap();
            for (n, s) in [w!("&Ouvrir"), w!("Envoyer &vers")].into_iter().enumerate() {
                AppendMenuW(h, MF_STRING, 100 + n, s).unwrap();
            }
            let _ = m.QueryContextMenu(h, 1, 200, 300, 0);
            let (v, manque) = lignes_de(h, &m, HWND::default(), &mut vec![]);
            // Toute seule.
            let seule = CreatePopupMenu().unwrap();
            let _ = m.QueryContextMenu(seule, 0, 1, 300, 0);
            let ou = suite(&v, &textes_de(seule)).unwrap();
            let r = reunir(v, vec![(p("Google Drive"), ou)]);
            let t: Vec<&str> = r.iter().map(|l| l.texte.as_str()).filter(|t| !t.is_empty()).collect();
            assert_eq!((t, manque), (vec!["Ouvrir", "Google Drive", "Envoyer vers"], false));
            let g = r.iter().find(|l| l.texte == "Google Drive").unwrap();
            // Chacune garde sa commande dans le menu entier : c'est elle qui sera lancée.
            assert_eq!(g.dessous.iter().map(|l| (l.texte.as_str(), l.commande)).collect::<Vec<_>>(), [("Partager avec Nuage", 200), ("Copier le lien", 202), ("Ouvrir dans Nuage", 203), ("Ajouter un raccourci", 204)]);
            let _ = (DestroyMenu(h), DestroyMenu(seule));
        }
    }
}
