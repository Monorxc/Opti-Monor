//! Les icônes des programmes, d'après leur .exe ou un raccourci. Lues à part (`lire_icones`), rangées par la fenêtre (`garder_icones`), puis données à chaque dessin (`icone`) sans rien relire.
use crate::fond::Vignette;
use crate::pc;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;

/// Assez grande pour un écran agrandi à 200 % : une ligne en montre 28 points.
const COTE: i32 = 56;
/// Une image lue : sa largeur, sa hauteur et ses points. `None` : ce programme n'en a pas, inutile de le relire.
type Lue = Option<(u32, u32, Vec<u8>)>;
#[derive(Default)]
pub struct Icones(Vec<(String, Lue)>);

thread_local! {
    static RANGEES: RefCell<HashMap<String, Option<Vignette>>> = RefCell::default();
}
/// À la fermeture, avant que Windows ne reprenne la partie graphique : sans ça, l'application plante en se fermant.
pub fn oublier() {
    RANGEES.with_borrow_mut(HashMap::clear);
}
fn cle(chemin: &str) -> String {
    chemin.to_lowercase()
}

/// À part : lit l'icône de chacun de ces fichiers.
pub fn lire_icones(chemins: &[String]) -> Icones {
    pc::com();
    Icones(chemins.iter().map(|c| (cle(c), une(c).ok())).collect())
}
/// Dans la fenêtre, quand `lire_icones` a fini.
pub fn garder_icones(v: Icones) {
    RANGEES.with_borrow_mut(|r| r.extend(v.0.into_iter().map(|(c, i)| (c, i.map(|(l, h, o)| Vignette::pixels(l, h, o))))));
}
/// L'icône de ce programme, si elle est déjà lue. `Err` : jamais demandée, à passer à `lire_icones`.
pub fn icone(chemin: &str) -> std::result::Result<Option<Vignette>, ()> {
    RANGEES.with_borrow(|r| r.get(&cle(chemin)).cloned().ok_or(()))
}

fn une(chemin: &str) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(chemin), None)?;
        let image = f.GetImage(SIZE { cx: COTE, cy: COTE }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)?;
        let r = points(image);
        let _ = DeleteObject(image.into());
        r
    }
}
/// Les points de l'image, de haut en bas, multipliés par leur transparence.
unsafe fn points(image: HBITMAP) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(image.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 || b.bmWidth <= 0 || b.bmHeight == 0 {
            return Err(Error::from_thread());
        }
        let (l, h) = (b.bmWidth, b.bmHeight.abs());
        let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut o = vec![0u8; (l * h * 4) as usize];
        let ecran = GetDC(None);
        let n = GetDIBits(ecran, image, 0, h as u32, Some(o.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS);
        ReleaseDC(None, ecran);
        if n == 0 {
            return Err(Error::from_thread());
        }
        // Une vieille icône n'a pas de transparence : tout y est à zéro, et rien ne se verrait.
        if o.chunks_exact(4).all(|p| p[3] == 0) {
            o.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        }
        Ok((l as u32, h as u32, o))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn programmes_icones() {
        let exe = pc::systeme32("notepad.exe");
        assert!(icone(&exe).is_err());
        garder_icones(lire_icones(&[exe.clone(), "C:\\rien\\du\\tout.exe".into()]));
        let v = icone(&exe.to_uppercase()).unwrap().unwrap();
        assert!(v.0.w >= 32 && v.0.w == v.0.h);
        assert_eq!(icone("C:\\rien\\du\\tout.exe"), Ok(None));
    }
}
