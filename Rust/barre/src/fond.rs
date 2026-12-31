//! Le fond d'écran de chaque écran, même quand l'Explorateur n'est plus là.
//!
//! Windows ne sait le dire en détail que par l'Explorateur. Ce qu'il a dit en dernier est donc gardé dans `fond.tsv` : sans ça, un écran
//! branché ou débranché pendant son absence donnait un bureau noir.
use crate::lieux;
use verre::optique::Image;
use verre::papier::{Papier, PAS};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fonds {
    pub couleur: u32,
    pub place: DESKTOP_WALLPAPER_POSITION,
    pub ecrans: Vec<(RECT, String)>,
}
/// Ce que l'Explorateur a dit en dernier, écrans débranchés compris.
#[derive(Clone, Debug, Default, PartialEq)]
struct Garde {
    place: i32,
    /// L'image que Windows donne à tout le monde. Si elle a changé depuis, le reste ne vaut plus rien.
    commune: String,
    ecrans: Vec<(String, String)>,
}
impl Garde {
    fn texte(&self) -> String {
        let mut t = format!("fond\t{}\t{}\n", self.place, self.commune);
        self.ecrans.iter().for_each(|(e, f)| t += &format!("{e}\t{f}\n"));
        t
    }
    fn lire(t: &str) -> Option<Garde> {
        let mut l = t.lines();
        let (place, commune) = l.next()?.strip_prefix("fond\t")?.split_once('\t')?;
        Some(Garde { place: place.parse().ok()?, commune: commune.into(), ecrans: l.filter_map(|l| l.split_once('\t').map(|(e, f)| (e.into(), f.into()))).collect() })
    }
    /// L'image de cet écran, et comment elle se place. `None` : la personne en a changé sans l'Explorateur, c'est la commune pour tous.
    fn pour(&self, ecran: &str, commune: &str) -> Option<String> {
        if self.commune != commune {
            return None;
        }
        Some(self.ecrans.iter().find(|(e, _)| e.eq_ignore_ascii_case(ecran)).map_or(commune, |(_, f)| f).to_string())
    }
}

pub fn lire() -> Fonds {
    unsafe { par_l_explorateur().ok().filter(|f| !f.ecrans.is_empty()).unwrap_or_else(|| sans_lui()) }
}
/// Pour le verre de la barre : les mêmes, en petit.
pub fn petits() -> Vec<Papier> {
    let f = lire();
    let usine: Option<IWICImagingFactory> = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok();
    let tout = f.ecrans.iter().map(|e| e.0).reduce(|a, r| RECT { left: a.left.min(r.left), top: a.top.min(r.top), right: a.right.max(r.right), bottom: a.bottom.max(r.bottom) }).unwrap_or_default();
    f.ecrans
        .iter()
        .map(|(r, fichier)| {
            let (l, h) = ((r.right - r.left) / PAS, (r.bottom - r.top) / PAS);
            let mut image = Image::unie(l as usize, h as usize, [(f.couleur >> 16) as u8, (f.couleur >> 8) as u8, f.couleur as u8]);
            if let Some(u) = usine.as_ref().filter(|_| !fichier.is_empty()) {
                let (c, d) = if f.place == DWPOS_SPAN { (tout, ((r.left - tout.left) / PAS, (r.top - tout.top) / PAS)) } else { (*r, (0, 0)) };
                // Fichier supprimé depuis : la couleur unie reste.
                let _ = unsafe { poser(u, fichier, f.place, PAS, (((c.right - c.left) / PAS) as f32, ((c.bottom - c.top) / PAS) as f32), d, (l, h), &mut image.px) };
            }
            Papier { ecran: *r, image }
        })
        .collect()
}

unsafe fn par_l_explorateur() -> Result<Fonds> {
    let b: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
    let place = b.GetPosition().unwrap_or(DWPOS_FILL);
    let mut g = Garde { place: place.0, commune: commune(), ecrans: vec![] };
    let mut f = Fonds { couleur: b.GetBackgroundColor().map_or_else(|_| GetSysColor(COLOR_BACKGROUND), |c| c.0), place, ecrans: vec![] };
    for i in 0..b.GetMonitorDevicePathCount()? {
        let Ok(id) = b.GetMonitorDevicePathAt(i) else { continue };
        let r = b.GetMonitorRECT(PCWSTR(id.0));
        let image = b.GetWallpaper(PCWSTR(id.0)).ok().and_then(crate::fenetres::prendre).unwrap_or_default();
        if let Some(nom) = crate::fenetres::prendre(id) {
            g.ecrans.push((nom, image.clone()));
        }
        // Débranché : Windows s'en souvient encore.
        if let Some(r) = r.ok().filter(|r| r.right > r.left && r.bottom > r.top) {
            f.ecrans.push((r, image));
        }
    }
    if !f.ecrans.is_empty() && garde().as_ref() != Some(&g) {
        let a_cote = fichier().with_extension(format!("{}.neuf", std::process::id()));
        if std::fs::write(&a_cote, g.texte()).is_ok() && std::fs::rename(&a_cote, fichier()).is_err() {
            let _ = std::fs::remove_file(&a_cote);
        }
    }
    Ok(f)
}
fn sans_lui() -> Fonds {
    let (g, commune) = (garde().unwrap_or_default(), commune());
    let connu = g.commune == commune && !g.ecrans.is_empty();
    let ecrans = crate::barre::ecrans().into_iter().map(|m| {
        let (nom, r) = nom_et_place(m);
        (r, g.pour(&nom, &commune).unwrap_or_else(|| commune.clone()))
    });
    Fonds { couleur: unsafe { GetSysColor(COLOR_BACKGROUND) }, place: if connu { DESKTOP_WALLPAPER_POSITION(g.place) } else { place_choisie() }, ecrans: ecrans.collect() }
}
/// Les fonds animés connus. Les autres se reconnaissent à leur fenêtre, accrochée au bureau de l'Explorateur.
const ANIMES: [&str; 5] = ["wallpaper32.exe", "wallpaper64.exe", "webwallpaper32.exe", "Lively.exe", "Livelywpf.exe"];
/// Un programme dessine-t-il sur le bureau de Windows ? Sans l'Explorateur, il n'aurait plus où le faire.
pub fn anime() -> bool {
    accroche() || ANIMES.iter().any(|n| !crate::fenetres::du_nom_de(n).is_empty())
}
/// Une fenêtre visible d'un autre programme, à l'intérieur du bureau de l'Explorateur.
fn accroche() -> bool {
    unsafe extern "system" fn une(f: HWND, l: LPARAM) -> BOOL {
        let r = unsafe { &mut *(l.0 as *mut (u32, bool)) };
        let mut place = RECT::default();
        let vue = unsafe { IsWindowVisible(f).as_bool() && GetWindowRect(f, &mut place).is_ok() } && place.right > place.left && place.bottom > place.top;
        r.1 |= vue && crate::interface::programme(f) != r.0;
        (!r.1).into()
    }
    crate::fenetres::toutes().into_iter().map(crate::fenetres::h).filter(|f| crate::fenetres::est_le_bureau(*f) && !crate::interface::a_nous(*f)).any(|f| {
        let mut r = (crate::interface::programme(f), false);
        let _ = unsafe { EnumChildWindows(Some(f), Some(une), LPARAM(&mut r as *mut _ as isize)) };
        r.1
    })
}
fn fichier() -> std::path::PathBuf {
    lieux::donnees().join("fond.tsv")
}
fn garde() -> Option<Garde> {
    Garde::lire(&std::fs::read_to_string(fichier()).ok()?)
}
pub fn commune() -> String {
    let mut t = [0u16; 1024];
    let _ = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, t.len() as u32, Some(t.as_mut_ptr() as _), Default::default()) };
    jusqu_au_bout(&t)
}
fn jusqu_au_bout(t: &[u16]) -> String {
    String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())])
}
/// Le nom d'un écran, le même que chez l'Explorateur, et où il est.
fn nom_et_place(m: HMONITOR) -> (String, RECT) {
    unsafe {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let _ = GetMonitorInfoW(m, &mut i as *mut _ as *mut MONITORINFO);
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let _ = EnumDisplayDevicesW(PCWSTR(i.szDevice.as_ptr()), 0, &mut d, EDD_GET_DEVICE_INTERFACE_NAME);
        (jusqu_au_bout(&d.DeviceID), i.monitorInfo.rcMonitor)
    }
}
/// « Ajustement » dans les réglages de Windows.
fn place_choisie() -> DESKTOP_WALLPAPER_POSITION {
    let lire = |nom: PCWSTR| {
        let (mut t, mut n) = ([0u16; 16], 32u32);
        let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Desktop"), nom, RRF_RT_REG_SZ, None, Some(t.as_mut_ptr() as _), Some(&mut n)) };
        jusqu_au_bout(&t)
    };
    match lire(w!("WallpaperStyle")).as_str() {
        "0" if lire(w!("TileWallpaper")) == "1" => DWPOS_TILE,
        "0" => DWPOS_CENTER,
        "2" => DWPOS_STRETCH,
        "6" => DWPOS_FIT,
        "22" => DWPOS_SPAN,
        _ => DWPOS_FILL,
    }
}
/// Pose une image à sa place dans `v`. `pas` : un point de `v` pour combien de pixels de l'écran.
#[allow(clippy::too_many_arguments)]
pub unsafe fn poser(usine: &IWICImagingFactory, fichier: &str, place: DESKTOP_WALLPAPER_POSITION, pas: i32, cadre: (f32, f32), decale: (i32, i32), (l, h): (i32, i32), v: &mut [[u8; 4]]) -> Result<()> {
    let s = usine.CreateDecoderFromFilename(&HSTRING::from(fichier), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut sl, mut sh) = (0, 0);
    s.GetSize(&mut sl, &mut sh)?;
    // La brique du verre compte un point pour deux pixels quand l'image garde sa taille.
    let k = if matches!(place, DWPOS_CENTER | DWPOS_TILE) { verre::papier::PAS as f32 / pas as f32 } else { 1.0 };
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

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn chaque_ecran_garde_le_sien() {
        let g = Garde { place: 4, commune: "C:\\é\\a.jpg".into(), ecrans: vec![(r"\\?\DISPLAY#A#1".into(), "C:\\b c.png".into()), (r"\\?\DISPLAY#B#2".into(), String::new())] };
        assert_eq!(Garde::lire(&g.texte()), Some(g.clone()));
        assert_eq!(g.pour(r"\\?\display#a#1", "C:\\é\\a.jpg").as_deref(), Some("C:\\b c.png"));
        assert_eq!(g.pour(r"\\?\DISPLAY#B#2", "C:\\é\\a.jpg").as_deref(), Some("")); // une couleur unie
        assert_eq!(g.pour("un écran jamais vu", "C:\\é\\a.jpg").as_deref(), Some("C:\\é\\a.jpg"));
        assert_eq!(g.pour(r"\\?\DISPLAY#A#1", "une autre"), None);
    }
    /// Lit seulement. Les noms d'écrans doivent être ceux de l'Explorateur, et les deux lectures d'accord.
    #[test]
    #[ignore]
    fn comme_l_explorateur() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let b: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).unwrap();
            let mut siens: Vec<String> = (0..b.GetMonitorDevicePathCount().unwrap()).filter_map(|i| b.GetMonitorDevicePathAt(i).ok()).filter(|id| b.GetMonitorRECT(PCWSTR(id.0)).is_ok_and(|r| r.right > r.left)).filter_map(|i| i.to_string().ok()).map(|s| s.to_lowercase()).collect();
            let mut notres: Vec<String> = crate::barre::ecrans().into_iter().map(|m| nom_et_place(m).0.to_lowercase()).collect();
            siens.sort();
            notres.sort();
            println!("{} écrans, mêmes noms : {}", siens.len(), siens == notres);
            assert_eq!(b.GetPosition().unwrap(), place_choisie());
            assert_eq!(siens, notres);
        }
    }
}
