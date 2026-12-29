//! Les pochettes : demandées à la taille où elles se voient, gardées sous une limite, jetées quand la fenêtre est cachée.
use crate::catalogue::Mot;
use crate::toile::Image;
use crate::{demo, web};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

pub type Cle = (Mot, u16);
enum Etat {
    EnRoute,
    /// Quand elle a servi pour la dernière fois, et à quel dessin de la fenêtre.
    Prete(Rc<Image>, u64, u64),
    Ratee(Instant),
}
/// Internet a pu manquer un moment : une pochette ratée se redemande, mais pas à chaque dessin.
const ENCORE: Duration = Duration::from_secs(60);
#[derive(Default)]
pub struct Images {
    cache: HashMap<Cle, Etat>,
    pub a_demander: Vec<Cle>,
    horloge: u64,
    /// Compte les dessins de toute la fenêtre.
    dessin: u64,
    pub poids: usize,
    pub budget: usize,
}
impl Images {
    pub fn obtenir(&mut self, uri: &Mot, px: u16) -> Option<Rc<Image>> {
        if uri.is_empty() {
            return None;
        }
        self.horloge += 1;
        let cle = (uri.clone(), px);
        match self.cache.get_mut(&cle) {
            Some(Etat::Prete(i, vue, dessin)) => {
                (*vue, *dessin) = (self.horloge, self.dessin);
                Some(i.clone())
            }
            // Celle d'un fichier manque pour de bon : seules celles d'Internet valent un autre essai.
            Some(Etat::Ratee(quand)) if uri.starts_with("image:") && quand.elapsed() > ENCORE => {
                self.cache.insert(cle.clone(), Etat::EnRoute);
                self.a_demander.push(cle);
                None
            }
            Some(_) => None,
            None => {
                self.a_demander.push(cle.clone());
                self.cache.insert(cle, Etat::EnRoute);
                None
            }
        }
    }
    pub fn arrivee(&mut self, cle: Cle, i: Option<Image>) {
        self.horloge += 1;
        // Jetée entre-temps : la fenêtre a été cachée.
        if !matches!(self.cache.get(&cle), Some(Etat::EnRoute)) {
            return;
        }
        let e = match i {
            Some(i) => {
                self.poids += i.poids();
                Etat::Prete(Rc::new(i), self.horloge, self.dessin)
            }
            None => Etat::Ratee(Instant::now()),
        };
        self.cache.insert(cle, e);
        self.alleger();
    }
    /// Toute la fenêtre va être redessinée : ce qui ne sera pas redemandé ne se voit plus.
    pub fn nouveau_dessin(&mut self) {
        self.dessin += 1;
    }
    /// Revient sous la limite, en commençant par celles qui n'ont pas servi depuis longtemps. Jamais une image du dernier dessin : elle serait redemandée aussitôt, sans fin.
    pub fn alleger(&mut self) {
        while self.poids > self.budget {
            let vieille = self.cache.iter().filter_map(|(k, e)| if let Etat::Prete(_, v, d) = e { (*d < self.dessin).then(|| (*v, k.clone())) } else { None }).min_by_key(|x| x.0);
            let Some((_, k)) = vieille else { break };
            if let Some(Etat::Prete(i, ..)) = self.cache.remove(&k) {
                self.poids -= i.poids();
            }
        }
    }
    pub fn ratee(&self, uri: &Mot, px: u16) -> bool {
        matches!(self.cache.get(&(uri.clone(), px)), Some(Etat::Ratee(_)))
    }
    pub fn vider(&mut self) {
        self.cache = HashMap::new();
        self.a_demander = vec![];
        self.poids = 0;
    }
}

/// L'adresse d'une pochette Spotify à la bonne taille. `ids` : « 64=ab12,300=cd34,640=ef56 ».
pub fn adresse_spotify(ids: &str, px: u16) -> Option<String> {
    let mut v: Vec<(u16, &str)> = ids.split(',').filter_map(|x| x.split_once('=')).filter_map(|(t, i)| Some((t.parse().ok()?, i))).filter(|(_, i)| !i.is_empty() && i.bytes().all(|c| c.is_ascii_alphanumeric())).collect();
    v.sort();
    let i = v.iter().find(|x| x.0 as u32 * 5 / 4 >= px as u32).or(v.last())?;
    Some(format!("https://i.scdn.co/image/{}", i.1))
}
/// Va chercher une pochette. Peut prendre du temps : jamais depuis la fenêtre.
pub fn charger(uri: &str, px: u16) -> Option<Image> {
    if let Some(n) = uri.strip_prefix("demo:") {
        return Some(demo::pochette(n.parse().ok()?, px as u32));
    }
    if let Some(f) = uri.strip_prefix("fichier:") {
        return vignette(f, px).ok();
    }
    let o = web::prendre(&adresse_spotify(uri.strip_prefix("image:")?, px)?, "", 15, 4 << 20).ok()?;
    decoder(&o, px).ok()
}
fn usine() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}
/// Décode en la réduisant tout de suite : jamais de grande image en mémoire plus longtemps qu'il ne faut.
pub fn decoder(o: &[u8], px: u16) -> Result<Image> {
    unsafe {
        let f = usine()?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(o)?;
        let image = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        image.GetSize(&mut w, &mut h)?;
        let k = (px as f32 / w.min(h).max(1) as f32).min(1.0);
        let (w, h) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
        let petite = f.CreateBitmapScaler()?;
        petite.Initialize(&image, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&petite, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u32; (w * h) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, std::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut u8, px.len() * 4))?;
        Ok(Image { w, h, px })
    }
}
/// La pochette rangée dans un fichier de musique, comme l'explorateur la montre.
fn vignette(f: &str, px: u16) -> Result<Image> {
    unsafe {
        let e: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(f), None)?;
        let b = e.GetImage(SIZE { cx: px as i32, cy: px as i32 }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK)?;
        let mut d = BITMAP::default();
        GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut d as *mut _ as _));
        let (w, h) = (d.bmWidth, d.bmHeight);
        let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut p = vec![0u32; (w * h).max(0) as usize];
        let dc = CreateCompatibleDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(p.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(b.into());
        if n == 0 { Err(Error::empty()) } else { Ok(Image { w: w as u32, h: h as u32, px: p }) }
    }
}
/// Enregistre une image, pour les photos des essais.
pub fn en_png(i: &Image, f: &std::path::Path) -> Result<()> {
    unsafe {
        let u = usine()?;
        let s = u.CreateStream()?;
        s.InitializeFromFilename(&HSTRING::from(f.as_os_str()), windows::Win32::Foundation::GENERIC_WRITE.0)?;
        let e = u.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let mut c = None;
        e.CreateNewFrame(&mut c, std::ptr::null_mut())?;
        let c = c.ok_or_else(Error::empty)?;
        c.Initialize(None)?;
        c.SetSize(i.w, i.h)?;
        let mut g = GUID_WICPixelFormat32bppBGRA;
        c.SetPixelFormat(&mut g)?;
        c.WritePixels(i.h, i.w * 4, std::slice::from_raw_parts(i.px.as_ptr() as *const u8, i.px.len() * 4))?;
        c.Commit()?;
        e.Commit()
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn i(n: u32) -> Option<Image> {
        Some(Image { w: n, h: 1, px: vec![0; n as usize] })
    }
    #[test]
    fn limite_de_memoire() {
        let mut c = Images { budget: 1000, ..Default::default() };
        let u = |n: &str| -> Mot { n.into() };
        assert!(c.obtenir(&u(""), 10).is_none() && c.a_demander.is_empty());
        for n in ["a", "b"] {
            assert!(c.obtenir(&u(n), 10).is_none() && c.obtenir(&u(n), 10).is_none());
            c.arrivee((u(n), 10), i(100));
        }
        assert_eq!((c.a_demander.len(), c.poids), (2, 800), "demandée une seule fois");
        c.nouveau_dessin();
        assert!(c.obtenir(&u("a"), 10).is_some());
        c.obtenir(&u("c"), 10);
        c.arrivee((u("c"), 10), i(100));
        assert_eq!(c.poids, 800);
        assert!(c.obtenir(&u("a"), 10).is_some() && c.obtenir(&u("b"), 10).is_none(), "la moins regardée s'en va");
        c.vider();
        c.arrivee((u("z"), 10), i(100));
        assert_eq!(c.poids, 0, "arrivée après la fermeture : ignorée");
    }
    /// Plus d'images à l'écran que la limite n'en permet : elles restent toutes, et rien n'est redemandé.
    #[test]
    fn rien_ne_se_chasse_a_l_ecran() {
        let mut c = Images { budget: 1000, ..Default::default() };
        let u = |n: usize| -> Mot { format!("image:{n}").into() };
        for tour in 0..4 {
            c.nouveau_dessin();
            for n in 0..6 {
                c.obtenir(&u(n), 10);
            }
            c.alleger();
            let v = std::mem::take(&mut c.a_demander);
            assert_eq!(v.len(), if tour == 0 { 6 } else { 0 }, "tour {tour}");
            v.into_iter().for_each(|k| c.arrivee(k, i(100)));
        }
        assert_eq!(c.poids, 2400);
        // Une autre page : les anciennes s'en vont.
        c.nouveau_dessin();
        c.obtenir(&u(0), 10);
        c.alleger();
        assert_eq!(c.poids, 800);
        assert!(c.obtenir(&u(0), 10).is_some(), "celle qui se voit est restée");
    }
    #[test]
    fn ratee_puis_redemandee() {
        let mut c = Images { budget: 1000, ..Default::default() };
        for (n, encore) in [("image:64=a", true), ("fichier:x.mp3", false)] {
            let k: Mot = n.into();
            c.obtenir(&k, 10);
            c.arrivee((k.clone(), 10), None);
            c.a_demander.clear();
            assert!(c.obtenir(&k, 10).is_none() && c.ratee(&k, 10) && c.a_demander.is_empty(), "pas tout de suite");
            let Some(hier) = Instant::now().checked_sub(ENCORE * 2) else { return };
            c.cache.insert((k.clone(), 10), Etat::Ratee(hier));
            c.obtenir(&k, 10);
            assert_eq!(c.a_demander.len(), encore as usize, "{n}");
        }
    }
    #[test]
    fn adresses() {
        let ids = "300=cd34,64=ab12,640=ef56";
        assert_eq!([40, 64, 80, 200, 640, 900].map(|p| adresse_spotify(ids, p).unwrap().rsplit('/').next().unwrap().to_string()), ["ab12", "ab12", "ab12", "cd34", "ef56", "ef56"]);
        assert!(adresse_spotify("", 40).is_none() && adresse_spotify("64=../x", 40).is_none());
    }
    #[test]
    fn aller_retour_png() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let f = std::env::temp_dir().join(format!("opti-musique-{}.png", std::process::id()));
        en_png(&demo::pochette(3, 64), &f).unwrap();
        let o = std::fs::read(&f).unwrap();
        std::fs::remove_file(&f).unwrap();
        let d = decoder(&o, 32).unwrap();
        assert_eq!((d.w, d.h, d.px.len()), (32, 32, 1024));
        assert!(decoder(b"rien", 32).is_err());
    }
}
