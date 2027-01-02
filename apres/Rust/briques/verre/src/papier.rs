//! Le fond d'écran de chaque écran, tel que Windows le place, en petit et prêt à être vu à travers du verre.
use crate::optique::Image;
use windows::core::*;
use windows::Win32::Foundation::{GENERIC_READ, RECT};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

/// Un point de l'image pour deux pixels de l'écran : le flou efface la différence.
pub const PAS: i32 = 2;

pub struct Papier {
    pub ecran: RECT,
    pub image: Image,
}

/// À appeler hors du fil de la fenêtre : lire une grande image prend quelques dizaines de millisecondes.
pub fn lire() -> Result<Vec<Papier>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let bureau: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let usine: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let uni = bureau.GetBackgroundColor().map_or([0; 3], |c| [(c.0 >> 16) as u8, (c.0 >> 8) as u8, c.0 as u8]);
        let place = bureau.GetPosition().unwrap_or(DWPOS_FILL);
        let ecrans = chercher(&bureau)?;
        let tout = ecrans.iter().fold(RECT { left: i32::MAX, top: i32::MAX, right: i32::MIN, bottom: i32::MIN }, |a, (r, _)| RECT { left: a.left.min(r.left), top: a.top.min(r.top), right: a.right.max(r.right), bottom: a.bottom.max(r.bottom) });
        Ok(ecrans
            .into_iter()
            .map(|(r, f)| {
                let (l, h) = (((r.right - r.left) / PAS) as usize, ((r.bottom - r.top) / PAS) as usize);
                let mut image = Image::unie(l, h, uni);
                if !f.is_empty() {
                    let (cadre, decale) = if place == DWPOS_SPAN { (tout, (r.left - tout.left, r.top - tout.top)) } else { (r, (0, 0)) };
                    let cadre = ((cadre.right - cadre.left) / PAS, (cadre.bottom - cadre.top) / PAS);
                    if let Err(e) = poser(&usine, &f, place, cadre, (decale.0 / PAS, decale.1 / PAS), &mut image) {
                        let _ = e; // fichier supprimé depuis : la couleur unie reste
                    }
                }
                Papier { ecran: r, image }
            })
            .collect())
    }
}

/// L'écran et le fichier de chaque fond d'écran.
unsafe fn chercher(bureau: &IDesktopWallpaper) -> Result<Vec<(RECT, String)>> {
    let mut ecrans = vec![];
    for i in 0..bureau.GetMonitorDevicePathCount()? {
        let Ok(id) = bureau.GetMonitorDevicePathAt(i) else { continue };
        let Ok(r) = bureau.GetMonitorRECT(PCWSTR(id.0)) else { continue }; // débranché : Windows s'en souvient encore
        let f = bureau.GetWallpaper(PCWSTR(id.0)).ok().and_then(|f| {
            let t = f.to_string().ok();
            CoTaskMemFree(Some(f.0 as _));
            t
        });
        CoTaskMemFree(Some(id.0 as _));
        if r.right > r.left && r.bottom > r.top {
            ecrans.push((r, f.unwrap_or_default()));
        }
    }
    Ok(ecrans)
}

/// Le fond d'écran de l'écran où est ce point, net, à la taille voulue : il la remplit sans être déformé. À appeler hors du fil de la fenêtre.
pub fn remplir(l: usize, h: usize, coin: (i32, i32)) -> Result<Image> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let bureau: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let usine: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let uni = bureau.GetBackgroundColor().map_or([0; 3], |c| [(c.0 >> 16) as u8, (c.0 >> 8) as u8, c.0 as u8]);
        let ecrans = chercher(&bureau)?;
        let ici = ecrans.iter().find(|(r, _)| coin.0 >= r.left && coin.0 < r.right && coin.1 >= r.top && coin.1 < r.bottom).or(ecrans.first());
        let mut image = Image::unie(l, h, uni);
        if let Some((_, f)) = ici.filter(|e| !e.1.is_empty()) {
            let _ = poser(&usine, f, DWPOS_FILL, (l as i32, h as i32), (0, 0), &mut image); // fichier supprimé depuis : la couleur unie reste
        }
        Ok(image)
    }
}

/// Où va une image de cette taille dans un cadre : gauche, haut, largeur, hauteur.
pub fn placer(place: DESKTOP_WALLPAPER_POSITION, image: (f32, f32), cadre: (f32, f32)) -> (f32, f32, f32, f32) {
    let (a, b) = (cadre.0 / image.0, cadre.1 / image.1);
    let k = match place {
        DWPOS_STRETCH => return (0.0, 0.0, cadre.0, cadre.1),
        DWPOS_FIT => a.min(b),
        DWPOS_CENTER | DWPOS_TILE => 1.0 / PAS as f32,
        _ => a.max(b),
    };
    let (l, h) = (image.0 * k, image.1 * k);
    if place == DWPOS_TILE {
        return (0.0, 0.0, l, h);
    }
    ((cadre.0 - l) / 2.0, (cadre.1 - h) / 2.0, l, h)
}

fn poser(usine: &IWICImagingFactory, fichier: &str, place: DESKTOP_WALLPAPER_POSITION, cadre: (i32, i32), decale: (i32, i32), vers: &mut Image) -> Result<()> {
    unsafe {
        let d = usine.CreateDecoderFromFilename(&HSTRING::from(fichier), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let source = d.GetFrame(0)?;
        let (mut l, mut h) = (0, 0);
        source.GetSize(&mut l, &mut h)?;
        let (x, y, pl, ph) = placer(place, (l as f32, h as f32), (cadre.0 as f32, cadre.1 as f32));
        let (pl, ph) = (pl.round().max(1.0) as u32, ph.round().max(1.0) as u32);
        let petit = usine.CreateBitmapScaler()?;
        petit.Initialize(&source, pl, ph, WICBitmapInterpolationModeFant)?;
        let c = usine.CreateFormatConverter()?;
        c.Initialize(&petit, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (pl * ph * 4) as usize];
        c.CopyPixels(std::ptr::null(), pl * 4, &mut px)?;
        let (x, y) = (x.round() as i32 - decale.0, y.round() as i32 - decale.1);
        for ly in 0..vers.h as i32 {
            for lx in 0..vers.l as i32 {
                let (mut sx, mut sy) = (lx - x, ly - y);
                if place == DWPOS_TILE {
                    (sx, sy) = (sx.rem_euclid(pl as i32), sy.rem_euclid(ph as i32));
                }
                if sx >= 0 && sy >= 0 && sx < pl as i32 && sy < ph as i32 {
                    let o = ((sy as u32 * pl + sx as u32) * 4) as usize;
                    let a = px[o + 3] as u32;
                    let p = &mut vers.px[ly as usize * vers.l + lx as usize];
                    (0..3).for_each(|i| p[i] = ((px[o + i] as u32 * a + p[i] as u32 * (255 - a)) / 255) as u8);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn places() {
        assert_eq!(placer(DWPOS_FILL, (200.0, 100.0), (100.0, 100.0)), (-50.0, 0.0, 200.0, 100.0));
        assert_eq!(placer(DWPOS_FIT, (200.0, 100.0), (100.0, 100.0)), (0.0, 25.0, 100.0, 50.0));
        assert_eq!(placer(DWPOS_STRETCH, (200.0, 100.0), (30.0, 40.0)), (0.0, 0.0, 30.0, 40.0));
    }
    #[test]
    fn vrai_fond() {
        let p = lire().unwrap();
        assert!(!p.is_empty() && p.iter().all(|p| p.image.px.len() == p.image.l * p.image.h && p.image.l > 100));
        let r = remplir(320, 200, (0, 0)).unwrap();
        assert!(r.px.len() == 320 * 200 && r.px.iter().all(|p| p[3] == 255));
    }
}
