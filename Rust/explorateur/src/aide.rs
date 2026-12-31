//! L'aide : lancée par la fenêtre avec « --aide », elle répond sur ses entrée et sortie, sans rien montrer d'autre que les fenêtres de Windows (menu, questions, avancement).
//! Quand la fenêtre n'a plus besoin d'elle, ou se ferme, elle finit ce qui est commencé (une copie, une fenêtre de propriétés) puis s'en va.
use crate::chemins;
use crate::langue::t;
use crate::lien::*;
use crate::menu_windows::*;
use crate::liste::EN_LIGNE;
use crate::operations;
use crate::toile::Image;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::File;
use std::os::windows::io::AsHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Ce qui doit être fini avant de partir.
pub static TRAVAUX: AtomicUsize = AtomicUsize::new(0);
pub type Sortie = Arc<Mutex<File>>;
pub fn dire(s: &Sortie, r: &Reponse) {
    let _ = envoyer(&mut *s.lock().unwrap_or_else(|e| e.into_inner()), &r.ecrire());
}
/// Ce que Windows, ou un logiciel ajouté à son menu, fait encore dans un fil à lui : « Envoyer vers », un dossier compressé. Partir le couperait.
/// Un compteur par menu ouvert : à 1, il n'y a plus que nous.
static PRETS: Mutex<Vec<&'static AtomicI32>> = Mutex::new(vec![]);
pub fn preter() -> Result<IUnknown> {
    let n: &'static AtomicI32 = Box::leak(Box::default());
    let mut u = None;
    unsafe { SHCreateThreadRef(n.as_ptr(), &mut u)? };
    PRETS.lock().unwrap_or_else(|e| e.into_inner()).push(n);
    u.ok_or(E_FAIL.into())
}
fn windows_travaille() -> bool {
    PRETS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|n| n.load(Ordering::SeqCst) > 1) || une_fenetre(None)
}
/// Ce programme montre-t-il une fenêtre ? `fil` : seulement celles de ce fil.
pub fn une_fenetre(fil: Option<u32>) -> bool {
    unsafe extern "system" fn voir(f: HWND, l: LPARAM) -> BOOL {
        let mut n = 0;
        GetWindowThreadProcessId(f, Some(&mut n));
        let mut z = RECT::default();
        let _ = GetWindowRect(f, &mut z);
        // Certains logiciels gardent une fenêtre d'un point, « visible » mais que personne ne voit.
        if n == std::process::id() && IsWindowVisible(f).as_bool() && z.right - z.left > 1 && z.bottom - z.top > 1 {
            *(l.0 as *mut bool) = true;
        }
        true.into()
    }
    let mut une = false;
    let l = LPARAM(&mut une as *mut _ as isize);
    unsafe {
        match fil {
            Some(n) => drop(EnumThreadWindows(n, Some(voir), l)),
            None => drop(EnumWindows(Some(voir), l)),
        }
    }
    une
}
/// Un travail à part, dans un appartement à lui, comme Windows le veut pour ses menus et ses copies.
/// `sinon` part à sa place s'il tombe en route : la fenêtre n'attend jamais une réponse qui ne viendra pas.
fn a_part(s: &Sortie, sinon: Reponse, f: impl FnOnce() + Send + 'static) {
    struct Secours(Option<(Sortie, Reponse)>);
    impl Drop for Secours {
        fn drop(&mut self) {
            if let Some((s, r)) = self.0.take() {
                dire(&s, &r);
            }
        }
    }
    let secours = Secours(Some((s.clone(), sinon)));
    TRAVAUX.fetch_add(1, Ordering::SeqCst);
    let r = std::thread::Builder::new().stack_size(1 << 20).spawn(move || {
        struct Fini;
        impl Drop for Fini {
            fn drop(&mut self) {
                TRAVAUX.fetch_sub(1, Ordering::SeqCst);
            }
        }
        let _fini = Fini;
        let mut secours = secours;
        unsafe {
            let _ = OleInitialize(None);
            f();
            secours.0 = None;
            OleUninitialize();
        }
    });
    if r.is_err() {
        TRAVAUX.fetch_sub(1, Ordering::SeqCst);
    }
}
pub fn servir() {
    let (Ok(e), Ok(s)) = (std::io::stdin().as_handle().try_clone_to_owned(), std::io::stdout().as_handle().try_clone_to_owned()) else { return };
    let (mut entree, sortie): (File, Sortie) = (e.into(), Arc::new(Mutex::new(s.into())));
    let images = Arc::new((Mutex::new(VecDeque::new()), Condvar::new()));
    let mut ouvriers = 0;
    while let Some(d) = recevoir(&mut entree).and_then(|o| Demande::lire(&o)) {
        let s = sortie.clone();
        let tour = MENUS_FERMES.load(Ordering::SeqCst);
        match d {
            Demande::Image { .. } => {
                images.0.lock().unwrap_or_else(|e| e.into_inner()).push_back(d);
                images.1.notify_one();
                if ouvriers < 3 {
                    ouvriers += 1;
                    let i = images.clone();
                    let _ = std::thread::Builder::new().stack_size(1 << 20).spawn(move || dessiner(&i, &s));
                }
            }
            Demande::Operation { id, op } => a_part(&sortie, Reponse::Operation { id, bilan: operations::Bilan { arrete: true, souci: t("L'opération s'est arrêtée en route : vérifie le dossier avant de recommencer.").into(), reste: op.a_defaire(), ..Default::default() } }, move || dire(&s, &Reponse::Operation { id, bilan: operations::faire(&op, &espace::corbeille::Garde::new) })),
            Demande::Ouvrir { id, chemin } => a_part(&sortie, Reponse::Ouvrir { id, dossier: None, souci: t("Windows n'a pas pu l'ouvrir.").into() }, move || {
                let (dossier, souci) = ouvrir(&chemin);
                dire(&s, &Reponse::Ouvrir { id, dossier, souci });
            }),
            Demande::FermerMenu => fermer_les_menus(),
            Demande::Menu { id, clic } => {
                let fin = Fin::nouvelle(id, s.clone());
                a_part(&sortie, Reponse::Menu { id, verbe: String::new() }, move || montrer(tour, &clic, fin));
            }
            Demande::Lister { id, quoi, clic } => lire_a_part(id, quoi, clic, s),
            Demande::Deplier { id, sous } => ordonner(id, M_DEPLIER, sous),
            Demande::Choisir { id, commande } => ordonner(id, M_CHOISIR, commande),
        }
    }
    // La fenêtre est partie, même brutalement : son menu aussi.
    fermer_les_menus();
    // Un logiciel qui ne rend jamais son prêt ne nous garde pas pour toujours : une minute sans rien montrer suffit.
    let mut calme = 0;
    let depart = std::time::Instant::now();
    // Une ligne choisie juste avant : son menu la prend, sauf s'il est figé.
    while TRAVAUX.load(Ordering::SeqCst) > 0 || A_PRENDRE.load(Ordering::SeqCst) > 0 && depart.elapsed().as_secs() < 5 || windows_travaille() && calme < 600 {
        calme = if TRAVAUX.load(Ordering::SeqCst) > 0 || une_fenetre(None) { 0 } else { calme + 1 };
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

// ------------------------------------------------------------------------- Images ------
type Pile = (Mutex<VecDeque<Demande>>, Condvar);
fn dessiner(pile: &Pile, s: &Sortie) {
    unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    loop {
        let d = {
            let mut v = pile.0.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                match v.pop_front() {
                    Some(d) => break d,
                    None => v = pile.1.wait(v).unwrap_or_else(|e| e.into_inner()),
                }
            }
        };
        if let Demande::Image { id, voulu, px, attributs, chemin } = d {
            let (image, nom, vraie) = image(voulu, px, attributs, &chemin);
            dire(s, &Reponse::Image { id, image, nom, vraie });
        }
    }
}
fn attributs_de(p: &Path) -> u32 {
    unsafe { GetFileAttributesW(PCWSTR(chemins::long(p).as_ptr())) }
}
fn image(voulu: Voulu, px: u32, attributs: u32, p: &Path) -> (Option<Image>, String, (u32, u32)) {
    let rien = (None, String::new(), (0, 0));
    if matches!(voulu, Voulu::Vignette | Voulu::Grande) {
        // Regardé à l'instant : il a pu partir sur Internet depuis que le dossier a été lu. L'ouvrir le ferait revenir.
        let a = attributs_de(p);
        if a == INVALID_FILE_ATTRIBUTES || a & EN_LIGNE != 0 {
            return rien;
        }
    }
    let i = match voulu {
        Voulu::Genre => return (dossier(px, attributs).or_else(|_| suppose(p, attributs).and_then(|i| du_shell(&i, px, SIIGBF_ICONONLY))).ok(), genre(p, attributs), (0, 0)),
        Voulu::Icone => operations::objet(p).and_then(|i| du_shell(&i, px, SIIGBF_ICONONLY)),
        Voulu::Vignette => operations::objet(p).and_then(|i| du_shell(&i, px, SIIGBF_THUMBNAILONLY)),
        Voulu::Grande => match decoder(p, px) {
            Ok((i, vraie)) => return (Some(i), String::new(), vraie),
            Err(_) => operations::objet(p).and_then(|i| du_shell(&i, px, SIIGBF_THUMBNAILONLY)),
        },
    };
    (i.ok(), String::new(), (0, 0))
}
/// Un dossier ordinaire. Lu dans le fichier de Windows : juste après un changement de réglage, sa réserve d'icônes répond parfois par une feuille blanche.
fn dossier(px: u32, attributs: u32) -> Result<Image> {
    if attributs & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
        return Err(E_FAIL.into());
    }
    unsafe {
        let mut o = SHSTOCKICONINFO { cbSize: size_of::<SHSTOCKICONINFO>() as u32, ..Default::default() };
        SHGetStockIconInfo(SIID_FOLDER, SHGSI_ICONLOCATION, &mut o)?;
        let mut h = HICON::default();
        SHDefExtractIconW(PCWSTR(o.szPath.as_ptr()), o.iIcon, 0, Some(&mut h), None, px).ok()?;
        let mut i = ICONINFO::default();
        let r = GetIconInfo(h, &mut i).and_then(|_| {
            let r = points(i.hbmColor);
            let _ = (DeleteObject(i.hbmColor.into()), DeleteObject(i.hbmMask.into()));
            r
        });
        let _ = DestroyIcon(h);
        r
    }
}
/// Ce que Windows écrit dans sa colonne « Type ».
fn genre(p: &Path, attributs: u32) -> String {
    let mut i = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(PCWSTR(chemins::large(p).as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(attributs), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES) };
    String::from_utf16_lossy(&i.szTypeName[..i.szTypeName.iter().position(|c| *c == 0).unwrap_or(0)])
}
#[implement(IFileSystemBindData)]
struct Suppose(RefCell<WIN32_FIND_DATAW>);
impl IFileSystemBindData_Impl for Suppose_Impl {
    fn SetFindData(&self, p: *const WIN32_FIND_DATAW) -> Result<()> {
        *self.0.borrow_mut() = unsafe { *p };
        Ok(())
    }
    fn GetFindData(&self, p: *mut WIN32_FIND_DATAW) -> Result<()> {
        unsafe { *p = *self.0.borrow() };
        Ok(())
    }
}
/// Dit à Windows ce qu'est un chemin au lieu de le laisser regarder : le disque n'est pas touché, et il n'a même pas besoin d'exister.
pub fn sans_regarder(attributs: u32) -> Result<IBindCtx> {
    unsafe {
        let b = CreateBindCtx(0)?;
        b.SetBindOptions(&BIND_OPTS { cbStruct: size_of::<BIND_OPTS>() as u32, grfMode: STGM_CREATE.0, ..Default::default() })?;
        let d: IFileSystemBindData = Suppose(RefCell::new(WIN32_FIND_DATAW { dwFileAttributes: attributs, ..Default::default() })).into();
        b.RegisterObjectParam(STR_FILE_SYS_BIND_DATA, &d)?;
        Ok(b)
    }
}
fn suppose(p: &Path, attributs: u32) -> Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(PCWSTR(chemins::large(p).as_ptr()), &sans_regarder(attributs)?) }
}
/// « Pas encore prêt » : `E_PENDING`, que la bibliothèque ne nomme pas.
const PAS_ENCORE: HRESULT = HRESULT(0x8000_000A_u32 as i32);
fn du_shell(i: &IShellItem, px: u32, quoi: SIIGBF) -> Result<Image> {
    unsafe {
        let f = i.cast::<IShellItemImageFactory>()?;
        // Plusieurs demandes en même temps : Windows répond parfois « pas encore », le temps de ranger une icône.
        let b = (0..60).find_map(|_| match f.GetImage(SIZE { cx: px as i32, cy: px as i32 }, quoi | SIIGBF_RESIZETOFIT) {
            Err(e) if e.code() == PAS_ENCORE => {
                std::thread::sleep(std::time::Duration::from_millis(15));
                None
            }
            r => Some(r),
        }).unwrap_or_else(|| Err(PAS_ENCORE.into()))?;
        let r = points(b);
        let _ = DeleteObject(b.into());
        r
    }
}
/// Les points d'une image de Windows, de haut en bas.
pub unsafe fn points(b: HBITMAP) -> Result<Image> {
    let mut d = BITMAP::default();
    GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut d as *mut _ as _));
    let (w, h) = (d.bmWidth, d.bmHeight.abs());
    if w <= 0 || h <= 0 || w > 8192 || h > 8192 {
        return Err(E_FAIL.into());
    }
    let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = vec![0u32; (w * h) as usize];
    let dc = CreateCompatibleDC(None);
    let n = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS);
    let _ = DeleteDC(dc);
    if n == 0 {
        return Err(E_FAIL.into());
    }
    // Sans opacité écrite, elle est pleine. Une couleur plus forte que son opacité trahit une image pas encore multipliée.
    if d.bmBitsPixel < 32 || px.iter().all(|p| p >> 24 == 0) {
        px.iter_mut().for_each(|p| *p |= 0xff00_0000);
    } else if px.iter().any(|p| [16, 8, 0].iter().any(|s| (p >> s & 255) > (p >> 24))) {
        px.iter_mut().for_each(|p| {
            let a = *p >> 24;
            let m = |s: u32| ((*p >> s & 255) * a + 127) / 255;
            *p = a << 24 | m(16) << 16 | m(8) << 8 | m(0);
        });
    }
    Ok(Image { w: w as u32, h: h as u32, px })
}
/// Une image entière, réduite dès sa lecture, dans le bon sens. Et sa vraie taille.
fn decoder(p: &Path, px: u32) -> Result<(Image, (u32, u32))> {
    unsafe {
        let u: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let c = if p.as_os_str().len() > 250 { chemins::long(p) } else { chemins::large(p) };
        let f = u.CreateDecoderFromFilename(PCWSTR(c.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        f.GetSize(&mut w, &mut h)?;
        // Une photo prise debout est rangée couchée, avec une note qui le dit.
        let sens = f.GetMetadataQueryReader().and_then(|m| {
            let mut v = Default::default();
            m.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut v)?;
            u16::try_from(&v)
        }).unwrap_or(1);
        let k = (px as f32 / w.max(h).max(1) as f32).min(1.0);
        let r = |n: u32| ((n as f32 * k).round() as u32).max(1);
        let petite = u.CreateBitmapScaler()?;
        petite.Initialize(&f, r(w), r(h), WICBitmapInterpolationModeFant)?;
        let c = u.CreateFormatConverter()?;
        c.Initialize(&petite, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let entiere = u.CreateBitmapFromSource(&c, WICBitmapCacheOnLoad)?;
        let tour = u.CreateBitmapFlipRotator()?;
        tour.Initialize(&entiere, match sens {
            2 => WICBitmapTransformFlipHorizontal,
            3 => WICBitmapTransformRotate180,
            4 => WICBitmapTransformFlipVertical,
            5 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
            6 => WICBitmapTransformRotate90,
            7 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
            8 => WICBitmapTransformRotate270,
            _ => WICBitmapTransformRotate0,
        })?;
        let (mut iw, mut ih) = (0, 0);
        tour.GetSize(&mut iw, &mut ih)?;
        let mut o = vec![0u32; (iw * ih) as usize];
        tour.CopyPixels(std::ptr::null(), iw * 4, std::slice::from_raw_parts_mut(o.as_mut_ptr().cast(), o.len() * 4))?;
        Ok((Image { w: iw, h: ih, px: o }, if sens >= 5 { (h, w) } else { (w, h) }))
    }
}

// ------------------------------------------------------------------------- Ouvrir ------
/// Où mène un raccourci, sans rien demander ni chercher ailleurs s'il est cassé.
fn cible(p: &Path) -> Option<PathBuf> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(PCWSTR(chemins::large(p).as_ptr()), STGM_READ).ok()?;
        let mut o = [0u16; 1024];
        l.GetPath(&mut o, std::ptr::null_mut(), 0).ok()?;
        chemins::net(Path::new(&String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0)?])))
    }
}
fn ouvrir(p: &Path) -> (Option<PathBuf>, String) {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
        if let Some(c) = cible(p).filter(|c| { let a = attributs_de(c); a != INVALID_FILE_ATTRIBUTES && a & 16 != 0 }) {
            return (Some(c), String::new());
        }
    }
    if cfg!(feature = "scenario") {
        return (None, format!("essai : {}", p.display()));
    }
    let (c, d) = (chemins::large(p), chemins::large(p.parent().unwrap_or(p)));
    unsafe {
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC, lpFile: PCWSTR(c.as_ptr()), lpDirectory: PCWSTR(d.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        match ShellExecuteExW(&mut i) {
            Err(e) if e.code() != ERROR_CANCELLED.to_hresult() => (None, t("Windows n'a pas pu l'ouvrir.").into()),
            _ => (None, String::new()),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::liste::essais::Bac;
    fn com() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
    }
    #[test]
    fn icones() {
        com();
        // Ces fichiers n'existent pas : seul leur nom compte.
        for (n, a) in [("Q:\\rien\\x.txt", 128u32), ("Q:\\rien\\x.zzqq", 128), ("Q:\\rien\\dossier", 16)] {
            let (i, nom, _) = image(Voulu::Genre, 32, a, Path::new(n));
            let i = i.unwrap();
            assert!(i.w == 32 && i.h == 32 && i.px.iter().any(|p| p >> 24 == 255) && i.px[0] >> 24 < 255 && !nom.is_empty(), "{n} {nom} {}x{}", i.w, i.h);
        }
        let w = std::env::var("WINDIR").unwrap();
        assert!(image(Voulu::Icone, 48, 0, &Path::new(&w).join("notepad.exe")).0.is_some_and(|i| i.w == 48));
    }
    #[test]
    fn photos() {
        com();
        let b = Bac::new("photos");
        // Une image BMP de 4 sur 2, faite à la main.
        let mut o = vec![0x42, 0x4d, 86, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0, 4, 0, 0, 0, 2, 0, 0, 0, 1, 0, 32, 0];
        o.resize(54, 0);
        o.extend([10u8, 20, 30, 255].repeat(8));
        let p = b.fichier("é.bmp", &o);
        let (i, vraie) = decoder(&p, 100).unwrap();
        assert_eq!((i.w, i.h, i.px[0], vraie), (4, 2, 0xff1e_140a, (4, 2)));
        assert_eq!(decoder(&p, 2).unwrap().0.w, 2);
        assert!(image(Voulu::Vignette, 64, 0, &b.fichier("a.zzqq", b"x")).0.is_none());
        // Un fichier marqué « seulement sur Internet » n'est jamais ouvert.
        unsafe { SetFileAttributesW(PCWSTR(chemins::long(&p).as_ptr()), FILE_ATTRIBUTE_OFFLINE).unwrap() };
        assert!(image(Voulu::Grande, 64, 0, &p).0.is_none() && image(Voulu::Vignette, 64, 0, &p).0.is_none());
    }
}
