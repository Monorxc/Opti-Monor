//! La capture d'un écran en HDR. Windows y compose le bureau en lumière linéaire, où 1 vaut 80 nits ; le blanc des fenêtres ordinaires y est plus haut,
//! là où la personne a mis son réglage « Luminosité du contenu SDR ». La vieille copie d'écran peut alors sortir délavée. Ici, l'image est lue telle
//! quelle, puis divisée par ce blanc : une fenêtre ordinaire retrouve ses couleurs exactes, et ce qui brille plus que le blanc devient blanc.
use crate::noter;
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

/// Remplace dans l'image de l'ensemble `tout` la part de chaque écran en HDR. Un écran qui refuse garde la copie ordinaire.
pub fn corriger(points: &mut [u32], tout: RECT) {
    if let Err(e) = tenter(points, tout, false) {
        noter(&format!("capture en HDR : {e}"));
    }
}
/// `aussi` : même les écrans ordinaires, pour l'essai.
fn tenter(points: &mut [u32], tout: RECT, aussi: bool) -> Result<usize> {
    let l = (tout.right - tout.left) as usize;
    let mut faits = 0;
    let f: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
    for a in (0..).map_while(|n| unsafe { f.EnumAdapters1(n) }.ok()) {
        let mut carte = None;
        for o in (0..).map_while(|n| unsafe { a.EnumOutputs(n) }.ok()) {
            let d = unsafe { o.cast::<IDXGIOutput6>()?.GetDesc1()? };
            if !d.AttachedToDesktop.as_bool() || d.ColorSpace != DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 && !aussi {
                continue;
            }
            let r = d.DesktopCoordinates;
            let lue = (|| {
                if carte.is_none() {
                    unsafe { D3D11CreateDevice(&a, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut carte), None, None)? };
                }
                let blanc = if aussi { 1.0 } else { blanc(&d.DeviceName)? };
                lire(carte.as_ref().ok_or_else(Error::empty)?, &o.cast()?, &d, blanc)
            })();
            match lue {
                Ok(v) => {
                    let large = (r.right - r.left) as usize;
                    for (n, ligne) in v.chunks_exact(large).enumerate() {
                        let ou = (r.top - tout.top) as usize * l + n * l + (r.left - tout.left) as usize;
                        points[ou..ou + large].copy_from_slice(ligne);
                    }
                    faits += 1;
                }
                Err(e) => noter(&format!("cet écran en HDR garde la copie ordinaire : {e}")),
            }
        }
    }
    Ok(faits)
}
/// Le blanc des fenêtres ordinaires sur cet écran ; 1 pour 80 nits.
fn blanc(nom: &[u16; 32]) -> Result<f32> {
    unsafe {
        let (mut n, mut m) = (0, 0);
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m).ok()?;
        let (mut chemins, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
        QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, chemins.as_mut_ptr(), &mut m, modes.as_mut_ptr(), None).ok()?;
        for c in &chemins[..n as usize] {
            let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            s.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&s) as u32, adapterId: c.sourceInfo.adapterId, id: c.sourceInfo.id };
            if DisplayConfigGetDeviceInfo(&mut s.header) != 0 || s.viewGdiDeviceName != *nom {
                continue;
            }
            let mut b = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
            b.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, size: size_of_val(&b) as u32, adapterId: c.targetInfo.adapterId, id: c.targetInfo.id };
            if DisplayConfigGetDeviceInfo(&mut b.header) == 0 && b.SDRWhiteLevel > 0 {
                return Ok(b.SDRWhiteLevel as f32 / 1000.0);
            }
        }
    }
    Err(Error::new(E_FAIL, "la luminosité du blanc n'est pas connue"))
}
fn lire(carte: &ID3D11Device, o: &IDXGIOutput5, d: &DXGI_OUTPUT_DESC1, blanc: f32) -> Result<Vec<u32>> {
    let (l, h) = ((d.DesktopCoordinates.right - d.DesktopCoordinates.left) as usize, (d.DesktopCoordinates.bottom - d.DesktopCoordinates.top) as usize);
    unsafe {
        let c = carte.GetImmediateContext()?;
        let copie = o.DuplicateOutput1(carte, 0, &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM])?;
        let mut image: Option<ID3D11Texture2D> = None;
        // La première image arrive parfois avant que Windows ne l'ait remplie.
        for _ in 0..5 {
            let (mut i, mut r) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match copie.AcquireNextFrame(200, &mut i, &mut r) {
                Ok(()) => {}
                Err(_) if image.is_some() => break,
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                Err(e) => return Err(e),
            }
            let t: ID3D11Texture2D = r.ok_or_else(Error::empty)?.cast()?;
            if image.is_none() {
                let mut q = D3D11_TEXTURE2D_DESC::default();
                t.GetDesc(&mut q);
                q = D3D11_TEXTURE2D_DESC { Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..q };
                carte.CreateTexture2D(&q, None, Some(&mut image))?;
            }
            c.CopyResource(image.as_ref().ok_or_else(Error::empty)?, &t);
            copie.ReleaseFrame()?;
            if i.LastPresentTime != 0 {
                break;
            }
        }
        let image = image.ok_or_else(|| Error::from(DXGI_ERROR_WAIT_TIMEOUT))?;
        let mut q = D3D11_TEXTURE2D_DESC::default();
        image.GetDesc(&mut q);
        // Un écran debout est rendu couché.
        let couche = matches!(d.Rotation, DXGI_MODE_ROTATION_ROTATE90 | DXGI_MODE_ROTATION_ROTATE270);
        if (q.Width as usize, q.Height as usize) != if couche { (h, l) } else { (l, h) } {
            return Err(Error::new(E_FAIL, "taille inattendue"));
        }
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        c.Map(&image, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let mut v = Vec::with_capacity(l * h);
        let fin = q.Format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        let table = if fin { table(blanc) } else { vec![] };
        for y in 0..h {
            let ou = |x| {
                let (x, y) = couchee(d.Rotation, (x, y), (l, h));
                (m.pData as *const u8).add(y * m.RowPitch as usize + x * if fin { 8 } else { 4 })
            };
            v.extend((0..l).map(|x| {
                if fin {
                    let p = (ou(x) as *const [u16; 4]).read().map(|c| table[c as usize]);
                    (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32
                } else {
                    (ou(x) as *const u32).read() & 0xff_ffff
                }
            }));
        }
        c.Unmap(&image, 0);
        if v.iter().all(|p| *p == 0) {
            return Err(Error::new(E_FAIL, "image vide"));
        }
        Ok(v)
    }
}
/// Ce point de l'écran, dans l'image couchée que rend Windows.
fn couchee(tourne: DXGI_MODE_ROTATION, (x, y): (usize, usize), (l, h): (usize, usize)) -> (usize, usize) {
    match tourne {
        DXGI_MODE_ROTATION_ROTATE90 => (y, l - 1 - x),
        DXGI_MODE_ROTATION_ROTATE180 => (l - 1 - x, h - 1 - y),
        DXGI_MODE_ROTATION_ROTATE270 => (h - 1 - y, x),
        _ => (x, y),
    }
}
/// Chaque nombre court de Windows, en une couleur ordinaire.
fn table(blanc: f32) -> Vec<u8> {
    (0..=u16::MAX)
        .map(|n| {
            let v = (court(n) / blanc).clamp(0.0, 1.0);
            let v = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            // Ce qui n'est pas un nombre devient noir.
            (v * 255.0).round() as u8
        })
        .collect()
}
fn court(n: u16) -> f32 {
    let (e, m) = ((n >> 10 & 31) as i32, (n & 1023) as f32 / 1024.0);
    let v = match e {
        0 => m * 2f32.powi(-14),
        31 if m == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + m) * 2f32.powi(e - 15),
    };
    if n >> 15 == 1 { -v } else { v }
}

#[cfg(test)]
mod essais {
    use super::*;
    /// En HDR, Windows éclaire une couleur ordinaire jusqu'au blanc choisi : la capture doit rendre exactement la même.
    #[test]
    fn une_couleur_ordinaire_revient_la_meme() {
        let en_court = |v: f32| (0..0x7c00u16).min_by(|a, b| (court(*a) - v).abs().total_cmp(&(court(*b) - v).abs())).unwrap();
        for blanc in [1.0, 2.5, 6.0] {
            let t = table(blanc);
            for c in (0..=255u8).step_by(5) {
                let s = c as f32 / 255.0;
                let clair = if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) };
                assert_eq!(t[en_court(clair * blanc) as usize], c, "blanc {blanc}");
            }
            assert_eq!((t[0x7bff], t[0x7c00], t[0xbc00], t[0x7e00]), (255, 255, 0, 0), "au-delà du blanc, sous le noir, pas un nombre");
        }
    }
    #[test]
    fn ecran_debout() {
        // Debout, 2 de large et 3 de haut ; l'image couchée en fait 3 sur 2.
        let t = (2, 3);
        assert_eq!((couchee(DXGI_MODE_ROTATION_ROTATE90, (0, 0), t), couchee(DXGI_MODE_ROTATION_ROTATE90, (1, 2), t)), ((0, 1), (2, 0)));
        assert_eq!((couchee(DXGI_MODE_ROTATION_ROTATE270, (0, 0), t), couchee(DXGI_MODE_ROTATION_ROTATE270, (1, 2), t)), ((2, 0), (0, 1)));
        assert_eq!(couchee(DXGI_MODE_ROTATION_ROTATE180, (0, 0), t), (1, 2));
        assert_eq!(couchee(DXGI_MODE_ROTATION_IDENTITY, (1, 2), t), (1, 2));
    }
    /// Sur une machine d'essai avec plusieurs écrans : les deux façons de lire l'écran donnent la même image.
    #[test]
    #[ignore]
    fn comme_la_copie_ordinaire() {
        use windows::Win32::UI::HiDpi::*;
        let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let (a, tout) = crate::capture::pour_l_essai();
        let mut b = vec![0xff00ffu32; a.len()];
        let n = tenter(&mut b, tout, true).unwrap();
        let l = (tout.right - tout.left) as usize;
        let ecrans: Vec<RECT> = crate::barre::ecrans().into_iter().map(|m| crate::barre::infos(m).rcMonitor).collect();
        println!("écrans {ecrans:?}, lus {n}");
        for e in ecrans {
            let loin = |p: u32, q: u32| (0..3).any(|k| ((p >> (k * 8) & 0xff) as i32 - (q >> (k * 8) & 0xff) as i32).abs() > 3);
            let (mut faux, mut tous) = (0, 0);
            for y in e.top..e.bottom {
                for x in e.left..e.right {
                    let i = (y - tout.top) as usize * l + (x - tout.left) as usize;
                    (faux, tous) = (faux + loin(a[i], b[i]) as usize, tous + 1);
                }
            }
            println!("ECRAN {e:?} : {faux} points différents sur {tous}");
        }
        assert!(n > 0);
    }
}
