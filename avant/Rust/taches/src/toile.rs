//! Le dessin, fait par le processeur dans une image de la taille de ce qui change. Les formes sont calculées ici, les textes par DirectWrite.
//! Pas de carte graphique : son pilote prendrait à lui seul plusieurs fois la mémoire de tout le programme. L'image est rendue à Windows dès que rien ne bouge.
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}
impl R {
    pub fn droite(&self) -> f32 {
        self.x + self.w
    }
    pub fn bas(&self) -> f32 {
        self.y + self.h
    }
    pub fn contient(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.droite() && y >= self.y && y < self.bas()
    }
    pub fn dedans(&self, m: f32) -> R {
        r(self.x + m, self.y + m, self.w - 2.0 * m, self.h - 2.0 * m)
    }
}
/// Rouge, vert, bleu, opacité : de 0 à 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C(pub f32, pub f32, pub f32, pub f32);
pub const fn rvb(v: u32) -> C {
    C((v >> 16 & 255) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0, 1.0)
}
impl C {
    pub const BLANC: C = C(1.0, 1.0, 1.0, 1.0);
    pub const NOIR: C = C(0.0, 0.0, 0.0, 1.0);
    pub fn a(self, a: f32) -> C {
        C(self.0, self.1, self.2, a)
    }
    pub fn vers(self, o: C, x: f32) -> C {
        let m = |a: f32, b: f32| a + (b - a) * x;
        C(m(self.0, o.0), m(self.1, o.1), m(self.2, o.2), m(self.3, o.3))
    }
    /// Cette couleur posée sur `fond`.
    pub fn sur(self, fond: C) -> C {
        fond.vers(self.a(1.0), self.3).a(1.0)
    }
    pub fn clarte(self) -> f32 {
        let f = |c: f32| if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.0) + 0.7152 * f(self.1) + 0.0722 * f(self.2)
    }
    pub fn contraste(self, o: C) -> f32 {
        let (a, b) = (self.clarte(), o.clarte());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    fn gdi(self) -> COLORREF {
        let o = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        COLORREF(o(self.0) | o(self.1) << 8 | o(self.2) << 16)
    }
}

/// Des points « bleu, vert, rouge, opacité » (déjà multipliés par l'opacité), prêts à poser.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cote {
    Gauche,
    Centre,
    Droite,
}
/// Une façon d'écrire. `taille` en dixièmes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Police {
    pub taille: u16,
    pub graisse: u16,
    pub cote: Cote,
    /// Sur plusieurs lignes, depuis le haut. Sinon une seule, au milieu, coupée par « … ».
    pub plusieurs: bool,
    pub picto: bool,
}
pub const fn police(taille: f32, graisse: u16) -> Police {
    Police { taille: (taille * 10.0) as u16, graisse, cote: Cote::Gauche, plusieurs: false, picto: false }
}
impl Police {
    pub const fn centre(self) -> Police {
        Police { cote: Cote::Centre, ..self }
    }
    pub const fn droite(self) -> Police {
        Police { cote: Cote::Droite, ..self }
    }
    pub const fn plusieurs(self) -> Police {
        Police { plusieurs: true, ..self }
    }
}

struct Cible {
    rt: IDWriteBitmapRenderTarget,
    w: i32,
    h: i32,
    bits: *mut u32,
}
/// Le lien entre DirectWrite et l'image : il reçoit chaque morceau de texte mis en page.
#[implement(IDWriteTextRenderer)]
struct Rendu {
    usine: IDWriteFactory2,
    params: IDWriteRenderingParams,
    ou: Cell<Option<(*const Cible, COLORREF)>>,
}
impl IDWritePixelSnapping_Impl for Rendu_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(FALSE)
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, m: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *m = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.0)
    }
}
#[allow(non_snake_case)]
impl IDWriteTextRenderer_Impl for Rendu_Impl {
    fn DrawGlyphRun(&self, _: *const core::ffi::c_void, x: f32, y: f32, mode: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, desc: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<IUnknown>) -> Result<()> {
        let Some((cible, couleur)) = self.ou.get() else { return Ok(()) };
        unsafe {
            let rt = &(*cible).rt;
            // Les émojis des noms de fichiers sont en couleurs : plusieurs couches à la suite.
            if let Ok(couches) = self.usine.TranslateColorGlyphRun(x, y, run, Some(desc), mode, None, 0) {
                while couches.MoveNext()?.as_bool() {
                    let c = &*couches.GetCurrentRun()?;
                    let teinte = if c.paletteIndex == 0xffff { couleur } else { C(c.runColor.r, c.runColor.g, c.runColor.b, 1.0).gdi() };
                    rt.DrawGlyphRun(c.baselineOriginX, c.baselineOriginY, mode, &c.glyphRun, &self.params, teinte, None)?;
                }
                return Ok(());
            }
            rt.DrawGlyphRun(x, y, mode, run, &self.params, couleur, None)
        }
    }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    /// Les trois points d'un texte trop long arrivent par ici.
    fn DrawInlineObject(&self, _: *const core::ffi::c_void, x: f32, y: f32, o: Ref<IDWriteInlineObject>, cote: BOOL, sens: BOOL, _: Ref<IUnknown>) -> Result<()> {
        unsafe { o.ok()?.Draw(None, &self.to_interface::<IDWriteTextRenderer>(), x, y, cote.as_bool(), sens.as_bool(), None) }
    }
}

/// Le fond de la fenêtre : quelques lueurs très douces, gardées en tout petit et étirées au moment de peindre.
pub const LUEURS: (usize, usize) = (40, 26);
pub type Fond = Vec<[f32; 3]>;

pub struct Toile {
    usine: IDWriteFactory2,
    /// Des chiffres tous de la même largeur.
    chiffres: Option<IDWriteTypography>,
    interop: IDWriteGdiInterop,
    rendu: IDWriteTextRenderer,
    lien: ComObject<Rendu>,
    formats: Vec<(Police, IDWriteTextFormat)>,
    cible: Option<Box<Cible>>,
    /// Le coin de l'image dans la fenêtre, en points de l'écran.
    coin: (i32, i32),
    /// Ce qu'on a le droit de toucher : gauche, haut, droite, bas.
    clip: [i32; 4],
    pile: Vec<[i32; 4]>,
    pub k: f32,
    texte: &'static str,
    titres: &'static str,
    pictos: &'static str,
    pub textes: u32,
}
fn police_presente(c: &IDWriteFontCollection, n: &str) -> bool {
    let (mut i, mut oui) = (0, FALSE);
    unsafe { c.FindFamilyName(&HSTRING::from(n), &mut i, &mut oui).is_ok() && oui.as_bool() }
}
impl Toile {
    pub fn nouvelle(k: f32) -> Result<Toile> {
        unsafe {
            let usine: IDWriteFactory2 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let interop = usine.GetGdiInterop()?;
            let base: IDWriteFactory = usine.cast()?;
            let d = base.CreateRenderingParams()?;
            let params = base.CreateCustomRenderingParams(d.GetGamma(), d.GetEnhancedContrast(), 0.0, DWRITE_PIXEL_GEOMETRY_FLAT, DWRITE_RENDERING_MODE_CLEARTYPE_NATURAL_SYMMETRIC)?;
            let lien = ComObject::new(Rendu { usine: usine.clone(), params, ou: Cell::new(None) });
            let mut c = None;
            base.GetSystemFontCollection(&mut c, false)?;
            let c = c.ok_or_else(Error::empty)?;
            let choisir = |a: &'static str, b: &'static str| if police_presente(&c, a) { a } else { b };
            Ok(Toile { interop, rendu: lien.to_interface(), lien, formats: vec![], cible: None, coin: (0, 0), clip: [0; 4], pile: vec![], k, texte: choisir("Segoe UI Variable Text", "Segoe UI"), titres: choisir("Segoe UI Variable Display", "Segoe UI"), pictos: choisir("Segoe Fluent Icons", "Segoe MDL2 Assets"), usine, chiffres: None, textes: 0 })
        }
    }
    pub fn echelle(&mut self, k: f32) {
        if k != self.k {
            self.k = k;
            self.formats.clear();
        }
    }
    /// Prépare l'image pour cette partie de la fenêtre (en points de l'écran).
    pub fn commencer(&mut self, zone: RECT) -> Result<()> {
        let (w, h) = (zone.right - zone.left, zone.bottom - zone.top);
        if self.cible.as_ref().is_none_or(|c| c.w < w || c.h < h || c.w * c.h > (w * h * 4).max(1 << 19)) {
            self.cible = None;
            unsafe {
                let rt = self.interop.CreateBitmapRenderTarget(None, w as u32, h as u32)?;
                rt.SetPixelsPerDip(1.0)?;
                rt.cast::<IDWriteBitmapRenderTarget1>()?.SetTextAntialiasMode(DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE)?;
                let mut d = DIBSECTION::default();
                let b = GetCurrentObject(rt.GetMemoryDC(), OBJ_BITMAP);
                if GetObjectW(b, size_of::<DIBSECTION>() as i32, Some(&mut d as *mut _ as _)) == 0 || d.dsBm.bmBits.is_null() || d.dsBm.bmBitsPixel != 32 || d.dsBm.bmWidthBytes != w * 4 {
                    return Err(E_UNEXPECTED.into());
                }
                self.cible = Some(Box::new(Cible { rt, w, h, bits: d.dsBm.bmBits as _ }));
            }
        }
        self.coin = (zone.left, zone.top);
        self.clip = [zone.left, zone.top, zone.right, zone.bottom];
        self.pile.clear();
        Ok(())
    }
    /// Montre ce qui vient d'être peint.
    pub fn montrer(&self, dc: HDC, zone: RECT) {
        if let Some(c) = &self.cible {
            unsafe {
                let _ = GdiFlush();
                let _ = BitBlt(dc, zone.left, zone.top, zone.right - zone.left, zone.bottom - zone.top, Some(c.rt.GetMemoryDC()), zone.left - self.coin.0, zone.top - self.coin.1, SRCCOPY);
            }
        }
    }
    /// Ne garde que cette forme, avec son ombre autour : ce qu'il faut à une petite fenêtre qui n'a pas de coins.
    pub fn detourer(&mut self, zone: RECT, z: R, rayon: f32, flou: f32, force: f32) {
        let Some(c) = &self.cible else { return };
        let k = self.k;
        let _ = unsafe { GdiFlush() };
        let (cx, cy, w, h) = ((z.x + z.w / 2.0) * k, (z.y + z.h / 2.0) * k, z.w * k, z.h * k);
        let loin = |x: f32, y: f32, ray: f32| {
            let (qx, qy) = (x.abs() - (w / 2.0 - ray), y.abs() - (h / 2.0 - ray));
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - ray
        };
        let (ray, f) = (rayon * k, flou * k);
        for y in zone.top..zone.bottom {
            let ligne = unsafe { c.bits.offset(((y - self.coin.1) * c.w - self.coin.0) as isize) };
            let py = y as f32 + 0.5 - cy;
            for x in zone.left..zone.right {
                let px = x as f32 + 0.5 - cx;
                // Au milieu, rien à enlever.
                if px.abs() < w / 2.0 - ray && py.abs() < h / 2.0 - 1.0 || py.abs() < h / 2.0 - ray && px.abs() < w / 2.0 - 1.0 {
                    continue;
                }
                let dedans = (0.5 - loin(px, py, ray)).clamp(0.0, 1.0);
                let d = ((f - loin(px, py - flou * 0.25 * k, ray)) / (2.0 * f)).clamp(0.0, 1.0);
                let ombre = d * d * (3.0 - 2.0 * d) * force * (1.0 - dedans);
                unsafe {
                    let p = ligne.offset(x as isize);
                    let v = *p;
                    let m = |s: u32| ((v >> s & 255) as f32 * dedans + 0.5) as u32;
                    *p = (((dedans + ombre) * 255.0 + 0.5) as u32).min(255) << 24 | m(16) << 16 | m(8) << 8 | m(0);
                }
            }
        }
    }
    /// Donne l'image, coins et ombre compris, à une fenêtre sans fond.
    pub fn poser_sur(&self, f: HWND, zone: RECT) {
        if let Some(c) = &self.cible {
            let (t, o) = (SIZE { cx: zone.right - zone.left, cy: zone.bottom - zone.top }, POINT { x: zone.left - self.coin.0, y: zone.top - self.coin.1 });
            let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = unsafe { UpdateLayeredWindow(f, None, None, Some(&t), Some(c.rt.GetMemoryDC()), Some(&o), COLORREF(0), Some(&b), ULW_ALPHA) };
        }
    }
    /// Rend l'image à Windows : rien n'a bougé depuis un moment, ou la fenêtre est cachée.
    pub fn liberer(&mut self) {
        self.cible = None;
    }
    pub fn tout_liberer(&mut self) {
        self.cible = None;
        self.formats = vec![];
    }
    /// Les points de l'image, pour les photos des essais.
    #[cfg(any(test, feature = "scenario"))]
    pub fn copie_brute(&self, w: i32, h: i32) -> Option<Image> {
        let c = self.cible.as_ref()?;
        let px = (0..h).flat_map(|y| (0..w).map(move |x| unsafe { *c.bits.add((y * c.w + x) as usize) })).collect();
        Some(Image { w: w as u32, h: h as u32, px })
    }
    #[cfg(any(test, feature = "scenario"))]
    pub fn copie(&self, w: i32, h: i32) -> Option<Image> {
        let c = self.cible.as_ref()?;
        let px = (0..h).flat_map(|y| (0..w).map(move |x| unsafe { *c.bits.add((y * c.w + x) as usize) } | 0xff00_0000)).collect();
        Some(Image { w: w as u32, h: h as u32, px })
    }

    // ---------------------------------------------------------------- Découper ------
    fn ecran(&self, z: R) -> [i32; 4] {
        let p = |v: f32| (v * self.k).round() as i32;
        [p(z.x), p(z.y), p(z.droite()), p(z.bas())]
    }
    pub fn decouper(&mut self, z: R) {
        let e = self.ecran(z);
        self.pile.push(self.clip);
        let c = self.clip;
        self.clip = [c[0].max(e[0]), c[1].max(e[1]), c[2].min(e[2]), c[3].min(e[3])];
    }
    pub fn rendre(&mut self) {
        if let Some(c) = self.pile.pop() {
            self.clip = c;
        }
    }
    /// Cette zone sera-t-elle vue ? Sinon, inutile de la préparer.
    pub fn visible(&self, z: R) -> bool {
        let e = self.ecran(z);
        e[0] < self.clip[2] && e[2] > self.clip[0] && e[1] < self.clip[3] && e[3] > self.clip[1]
    }

    // ------------------------------------------------------------------ Formes ------
    /// `teinte` donne la couleur d'un point (x et y de 0 à 1 dans la forme) ; `part` sa part, d'après la distance au bord (négative : dedans).
    fn forme(&mut self, z: R, rayon: f32, marge: f32, plein: bool, teinte: impl Fn(f32, f32) -> C, part: impl Fn(f32) -> f32) {
        let Some(c) = &self.cible else { return };
        let k = self.k;
        let (x0, y0, x1, y1) = (z.x * k, z.y * k, z.droite() * k, z.bas() * k);
        let (w, h) = (x1 - x0, y1 - y0);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let ray = (rayon * k).min(w / 2.0).min(h / 2.0);
        let m = marge * k;
        let (ga, ha) = (((x0 - m).floor() as i32).max(self.clip[0]), ((y0 - m).floor() as i32).max(self.clip[1]));
        let (dr, ba) = (((x1 + m).ceil() as i32).min(self.clip[2]), ((y1 + m).ceil() as i32).min(self.clip[3]));
        let (cx, cy, dx, dy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, w / 2.0 - ray, h / 2.0 - ray);
        let bord = ray.max(1.0) + 2.0;
        for y in ha..ba {
            let ligne = unsafe { c.bits.offset(((y - self.coin.1) * c.w - self.coin.0) as isize) };
            let py = y as f32 + 0.5;
            let qy = (py - cy).abs() - dy;
            let ty = (py - y0) / h;
            // Loin des coins et des bords, la part ne dépend plus de x.
            let (milieu_g, milieu_d) = ((x0 + bord).ceil() as i32, (x1 - bord).floor() as i32);
            let mut x = ga;
            while x < dr {
                if x >= milieu_g && x < milieu_d {
                    let fin = milieu_d.min(dr);
                    let p = part(qy - ray);
                    if p > 0.0 && (plein || qy > ray - bord) {
                        let ici = teinte(0.5, ty);
                        let autre = teinte(0.0, ty) != ici;
                        for x in x..fin {
                            let t = if autre { teinte((x as f32 + 0.5 - x0) / w, ty) } else { ici };
                            unsafe { poser(ligne.offset(x as isize), t, p) };
                        }
                    }
                    x = fin;
                    continue;
                }
                let px = x as f32 + 0.5;
                let qx = (px - cx).abs() - dx;
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - ray;
                let p = part(d);
                if p > 0.0 {
                    unsafe { poser(ligne.offset(x as isize), teinte((px - x0) / w, ty), p) };
                }
                x += 1;
            }
        }
    }
    pub fn plein(&mut self, z: R, rayon: f32, c: C) {
        if c.3 > 0.0 && self.visible(z) {
            self.forme(z, rayon, 1.0, true, |_, _| c, |d| (0.5 - d).clamp(0.0, 1.0));
        }
    }
    /// Du haut vers le bas.
    pub fn degrade(&mut self, z: R, rayon: f32, haut: C, bas: C) {
        if self.visible(z) {
            self.forme(z, rayon, 1.0, true, |_, y| haut.vers(bas, y.clamp(0.0, 1.0)), |d| (0.5 - d).clamp(0.0, 1.0));
        }
    }
    pub fn bord(&mut self, z: R, rayon: f32, trait_: f32, haut: C, bas: C) {
        if self.visible(z) {
            let e = (trait_ * self.k).max(1.0);
            self.forme(z, rayon, 1.0, false, |_, y| haut.vers(bas, y.clamp(0.0, 1.0)), move |d| (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - e).clamp(0.0, 1.0));
        }
    }
    /// Une ombre très douce sous une forme.
    pub fn ombre(&mut self, z: R, rayon: f32, flou: f32, force: f32) {
        let f = flou * self.k;
        let z = r(z.x, z.y + flou * 0.35, z.w, z.h);
        if self.visible(z.dedans(-flou)) {
            self.forme(z, rayon + flou * 0.3, flou, true, |_, _| C::NOIR, move |d| {
                let x = ((f - d) / (2.0 * f)).clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x) * force
            });
        }
    }
    /// Une courbe : `v` de 0 à 1, du plus ancien au plus récent, collée à droite. `pas` : la largeur entre deux points. `sous` : la couleur en dessous, qui s'efface vers le bas.
    pub fn courbe(&mut self, z: R, v: &[f32], pas: f32, trait_: f32, c: C, sous: f32) {
        let Some(cible) = &self.cible else { return };
        if v.len() < 2 || !self.visible(z) {
            return;
        }
        let k = self.k;
        let (demi, pas) = ((trait_ * k / 2.0).max(0.5), pas * k);
        let (droite, haut, h) = (z.droite() * k, z.y * k + demi, z.h * k - 2.0 * demi);
        let y_de = |i: usize| haut + (1.0 - v[i].clamp(0.0, 1.0)) * h;
        let debut = droite - (v.len() - 1) as f32 * pas;
        let (g, d) = (((z.x * k).max(debut).floor() as i32).max(self.clip[0]), (droite.ceil() as i32).min(self.clip[2]));
        let (ha, ba) = (((z.y * k).floor() as i32).max(self.clip[1]), ((z.bas() * k).ceil() as i32).min(self.clip[3]));
        for x in g..d {
            let px = (x as f32 + 0.5 - debut).clamp(0.0, (v.len() - 1) as f32 * pas);
            let i = ((px / pas) as usize).min(v.len() - 2);
            let (a, b) = (y_de(i), y_de(i + 1));
            let y = a + (b - a) * (px / pas - i as f32);
            // La distance à ce morceau et à ses deux voisins : les angles restent nets.
            let voisins = [i.checked_sub(1), Some(i), (i + 2 < v.len()).then_some(i + 1)];
            let loin = |py: f32| voisins.iter().flatten().map(|i| {
                let (ya, yb, xa) = (y_de(*i), y_de(*i + 1), *i as f32 * pas);
                let (dx, dy) = (pas, yb - ya);
                let t = (((px - xa) * dx + (py - ya) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (px - xa - t * dx).hypot(py - ya - t * dy)
            }).fold(f32::MAX, f32::min);
            let raide = (b - a).abs() / pas;
            let marge = (demi + 1.5) * (1.0 + raide);
            for ly in ha..ba {
                let py = ly as f32 + 0.5;
                let p = unsafe { cible.bits.offset(((ly - self.coin.1) * cible.w - self.coin.0 + x) as isize) };
                if sous > 0.0 && py > y {
                    unsafe { poser(p, c, sous * (1.0 - (py - haut) / (h + 2.0 * demi)).clamp(0.12, 1.0) * (py - y).clamp(0.0, 1.0)) };
                }
                if (py - y).abs() <= marge.max(demi + pas) {
                    let part = (demi + 0.5 - loin(py)).clamp(0.0, 1.0);
                    if part > 0.0 {
                        unsafe { poser(p, c, part) };
                    }
                }
            }
        }
    }
    /// Pose une image au milieu de sa place, point pour point : elle a été demandée à la bonne taille. `part` : son opacité.
    pub fn image(&mut self, i: &Image, z: R, part: f32) {
        let Some(c) = &self.cible else { return };
        if i.px.len() < (i.w * i.h) as usize {
            return;
        }
        let x0 = ((z.x + z.w / 2.0) * self.k - i.w as f32 / 2.0).round() as i32;
        let y0 = ((z.y + z.h / 2.0) * self.k - i.h as f32 / 2.0).round() as i32;
        let (g, d) = (x0.max(self.clip[0]), (x0 + i.w as i32).min(self.clip[2]));
        let force = (part.clamp(0.0, 1.0) * 256.0) as u32;
        for y in y0.max(self.clip[1])..(y0 + i.h as i32).min(self.clip[3]) {
            let ligne = unsafe { c.bits.offset(((y - self.coin.1) * c.w - self.coin.0) as isize) };
            for x in g..d {
                let mut s = i.px[(y - y0) as usize * i.w as usize + (x - x0) as usize];
                if force < 256 {
                    s = ((s & 0xff00ff) * force >> 8 & 0xff00ff) | ((s >> 8 & 0xff00ff) * force & 0xff00ff00);
                }
                let a = 255 - (s >> 24);
                unsafe {
                    let p = ligne.offset(x as isize);
                    let v = *p;
                    let rb = ((v & 0xff00ff) * a + 0x800080) >> 8 & 0xff00ff;
                    let vert = ((v >> 8 & 0xff) * a + 0x80) >> 8 & 0xff;
                    *p = 0xff00_0000 | (rb + (s & 0xff00ff)) | (vert << 8) + (s & 0xff00);
                }
            }
        }
    }
    /// Le fond, étiré sur une fenêtre de `w` sur `h`. Un grain d'un demi-ton évite les marches entre deux couleurs proches.
    pub fn fond(&mut self, f: &Fond, w: f32, h: f32) {
        let Some(c) = &self.cible else { return };
        let (lw, lh) = LUEURS;
        const GRAIN: [[f32; 4]; 4] = [[0.03, 0.53, 0.16, 0.66], [0.78, 0.28, 0.91, 0.41], [0.22, 0.72, 0.09, 0.59], [0.97, 0.47, 0.84, 0.34]];
        let (px, py) = ((lw - 1) as f32 / (w * self.k), (lh - 1) as f32 / (h * self.k));
        let mut rang = vec![[0f32; 3]; lw];
        for y in self.clip[1]..self.clip[3] {
            let v = (y as f32 * py).clamp(0.0, lh as f32 - 1.001);
            let (l, fy) = (v as usize, v.fract());
            for (i, o) in rang.iter_mut().enumerate() {
                let (a, b) = (f[l * lw + i], f[(l + 1) * lw + i]);
                *o = std::array::from_fn(|n| a[n] + (b[n] - a[n]) * fy);
            }
            let ligne = unsafe { c.bits.offset(((y - self.coin.1) * c.w - self.coin.0) as isize) };
            for x in self.clip[0]..self.clip[2] {
                let u = (x as f32 * px).clamp(0.0, lw as f32 - 1.001);
                let (i, fx) = (u as usize, u.fract());
                let (a, b) = (&rang[i], &rang[i + 1]);
                let g = GRAIN[(y & 3) as usize][(x & 3) as usize];
                let o = |n: usize| (a[n] + (b[n] - a[n]) * fx + g) as u32;
                unsafe { *ligne.offset(x as isize) = 0xff00_0000 | o(0) << 16 | o(1) << 8 | o(2) };
            }
        }
    }

    // ------------------------------------------------------------------ Textes ------
    fn format(&mut self, p: Police) -> Result<IDWriteTextFormat> {
        if let Some(f) = self.formats.iter().find(|f| f.0 == p) {
            return Ok(f.1.clone());
        }
        unsafe {
            let nom = HSTRING::from(if p.picto { self.pictos } else if p.taille >= 200 { self.titres } else { self.texte });
            let f = self.usine.CreateTextFormat(&nom, None, DWRITE_FONT_WEIGHT(p.graisse as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, p.taille as f32 / 10.0 * self.k, w!(""))?;
            f.SetTextAlignment(match p.cote {
                Cote::Gauche => DWRITE_TEXT_ALIGNMENT_LEADING,
                Cote::Centre => DWRITE_TEXT_ALIGNMENT_CENTER,
                Cote::Droite => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            if !p.plusieurs {
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            }
            if !p.picto {
                let points = self.usine.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &points)?;
            }
            self.formats.push((p, f.clone()));
            Ok(f)
        }
    }
    fn page(&mut self, t: &str, p: Police, w: f32, h: f32) -> Result<IDWriteTextLayout> {
        let f = self.format(p)?;
        let u: Vec<u16> = t.encode_utf16().collect();
        unsafe {
            let l = self.usine.CreateTextLayout(&u, &f, (w * self.k).max(0.0), (h * self.k).max(0.0))?;
            // Le « 1 » de Windows 11 est plus étroit que les autres chiffres : une colonne danserait.
            if !p.picto && t.bytes().next().is_some_and(|c| c.is_ascii_digit()) {
                if self.chiffres.is_none() {
                    let y = self.usine.CreateTypography()?;
                    y.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
                    self.chiffres = Some(y);
                }
                l.SetTypography(self.chiffres.as_ref(), DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 })?;
            }
            Ok(l)
        }
    }
    pub fn texte(&mut self, t: &str, z: R, p: Police, c: C) {
        if t.is_empty() || !self.visible(z) || self.cible.is_none() {
            return;
        }
        if let Ok(l) = self.page(t, p, z.w, z.h) {
            self.poser_page(&l, z, c);
        }
    }
    fn poser_page(&mut self, l: &IDWriteTextLayout, z: R, c: C) {
        self.textes += 1;
        let Some(cible) = self.cible.as_deref() else { return };
        // DirectWrite ne connaît pas notre découpe : ce qui dépasse est remis comme avant.
        let e = self.ecran(z.dedans(-4.0));
        let image = [self.coin.0, self.coin.1, self.coin.0 + cible.w, self.coin.1 + cible.h];
        let b = [e[0].max(image[0]), e[1].max(image[1]), e[2].min(image[2]), e[3].min(image[3])];
        let c4 = self.clip;
        let hors = [[b[0], b[1], b[2], b[3].min(c4[1])], [b[0], b[1].max(c4[3]), b[2], b[3]], [b[0], b[1], b[2].min(c4[0]), b[3]], [b[0].max(c4[2]), b[1], b[2], b[3]]];
        let ligne = |x: i32, y: i32| unsafe { cible.bits.offset(((y - image[1]) * cible.w + x - image[0]) as isize) };
        let garde: Vec<(usize, Vec<u32>)> = hors.iter().enumerate().filter(|(_, h)| h[0] < h[2] && h[1] < h[3]).map(|(i, h)| {
            (i, (h[1]..h[3]).flat_map(|y| unsafe { std::slice::from_raw_parts(ligne(h[0], y), (h[2] - h[0]) as usize) }.iter().copied()).collect())
        }).collect();
        self.lien.ou.set(Some((cible, c.gdi())));
        let _ = unsafe { l.Draw(None, &self.rendu, z.x * self.k - image[0] as f32, z.y * self.k - image[1] as f32) };
        self.lien.ou.set(None);
        for (i, v) in garde {
            let h = hors[i];
            for (y, r) in (h[1]..h[3]).zip(v.chunks_exact((h[2] - h[0]) as usize)) {
                unsafe { std::ptr::copy_nonoverlapping(r.as_ptr(), ligne(h[0], y), r.len()) };
            }
        }
    }
    /// Un pictogramme au milieu de sa place.
    pub fn picto(&mut self, p: char, z: R, taille: f32, c: C) {
        let mut b = [0; 4];
        self.texte(p.encode_utf8(&mut b), z, Police { picto: true, ..police(taille, 400).centre() }, c);
    }
    pub fn largeur(&mut self, t: &str, p: Police) -> f32 {
        self.taille(t, p, 1e5).0
    }
    pub fn hauteur(&mut self, t: &str, p: Police, w: f32) -> f32 {
        self.taille(t, p, w).1
    }
    fn taille(&mut self, t: &str, p: Police, w: f32) -> (f32, f32) {
        let mut m = DWRITE_TEXT_METRICS::default();
        match self.page(t, p, w, 1e5) {
            Ok(l) if unsafe { l.GetMetrics(&mut m) }.is_ok() => (m.widthIncludingTrailingWhitespace / self.k, m.height / self.k),
            _ => (0.0, 0.0),
        }
    }
}
/// Pose une couleur sur un point, selon sa part.
#[inline(always)]
unsafe fn poser(p: *mut u32, c: C, part: f32) {
    let a = c.3 * part;
    let v = *p;
    let m = |s: u32, n: f32| {
        let d = (v >> s & 255) as f32;
        (d + (n * 255.0 - d) * a + 0.5) as u32
    };
    *p = 0xff00_0000 | m(16, c.0) << 16 | m(8, c.1) << 8 | m(0, c.2);
}

#[cfg(test)]
mod essais {
    use super::*;
    fn toile(w: i32, h: i32) -> Toile {
        let mut t = Toile::nouvelle(1.0).unwrap();
        t.commencer(RECT { left: 0, top: 0, right: w, bottom: h }).unwrap();
        t.fond(&vec![[0.0; 3]; LUEURS.0 * LUEURS.1], w as f32, h as f32);
        t
    }
    #[test]
    fn formes() {
        let mut t = toile(40, 40);
        t.plein(r(10.0, 10.0, 20.0, 20.0), 6.0, C::BLANC);
        let i = t.copie(40, 40).unwrap();
        let p = |x: usize, y: usize| i.px[y * 40 + x] & 255;
        assert_eq!((p(20, 20), p(5, 5), p(9, 20), p(10, 20), p(29, 20), p(30, 20)), (255, 0, 0, 255, 255, 0));
        assert!(p(10, 10) < 30 && p(12, 12) > 100, "les coins sont ronds : {} {}", p(10, 10), p(12, 12));
        assert_eq!(p(20, 10), 255);
        let mut t = toile(40, 40);
        t.decouper(r(0.0, 0.0, 40.0, 15.0));
        t.bord(r(10.0, 10.0, 20.0, 20.0), 0.0, 1.0, C::BLANC, C::BLANC);
        t.texte("MMMMMMMMMMMM", r(0.0, 5.0, 200.0, 20.0), police(16.0, 700), C::BLANC);
        t.rendre();
        let i = t.copie(40, 40).unwrap();
        let p = |x: usize, y: usize| i.px[y * 40 + x] & 255;
        assert!((0..40).any(|x| p(x, 14) > 150) && (0..40).all(|x| p(x, 15) == 0 && p(x, 20) == 0), "rien ne dépasse de la découpe");
    }
    #[test]
    fn courbes() {
        let mut t = toile(41, 41);
        // Plate au milieu, puis tout en haut.
        t.courbe(r(0.0, 0.0, 41.0, 41.0), &[0.5, 0.5, 0.5, 1.0, 1.0], 10.0, 2.0, C::BLANC, 0.0);
        let i = t.copie(41, 41).unwrap();
        let p = |x: usize, y: usize| i.px[y * 41 + x] & 255;
        assert!(p(10, 20) == 255 && p(10, 10) == 0 && p(10, 30) == 0 && p(38, 1) == 255 && p(38, 20) == 0, "{} {}", p(10, 20), p(38, 1));
        // Elle ne se coupe nulle part, même dans la montée.
        assert!((1..41).all(|x| (0..41).any(|y| p(x, y) > 120)), "un trou");
        t.courbe(r(0.0, 0.0, 41.0, 41.0), &[0.3], 10.0, 2.0, C::BLANC, 0.0);
    }
    /// Une colonne de nombres ne danse pas. Dans la police grasse de Windows 11, le « 7 » reste plus étroit d'un quart de point : cela ne se voit pas.
    #[test]
    fn chiffres_alignes() {
        let mut t = toile(10, 10);
        for p in [police(13.0, 400), police(13.0, 600), police(12.0, 400), police(26.0, 600)] {
            let l: Vec<f32> = (0..10).map(|n| t.largeur(&n.to_string().repeat(20), p)).collect();
            assert!(l.iter().all(|x| (x - l[0]).abs() / 20.0 < 0.03 * p.taille as f32 / 10.0), "{p:?} {l:?}");
        }
    }
    #[test]
    fn detoure() {
        let mut t = toile(60, 60);
        t.plein(r(0.0, 0.0, 60.0, 60.0), 0.0, C::BLANC);
        t.detourer(RECT { left: 0, top: 0, right: 60, bottom: 60 }, r(12.0, 12.0, 36.0, 36.0), 10.0, 12.0, 0.4);
        let i = t.copie_brute(60, 60).unwrap();
        let p = |x: usize, y: usize| i.px[y * 60 + x];
        assert_eq!((p(30, 30), p(30, 12), p(12, 30)), (0xffff_ffff, 0xffff_ffff, 0xffff_ffff));
        // Dans l'angle : plus rien du menu, seulement l'ombre, douce et sans couleur.
        assert!(p(12, 12) & 0xffffff == 0 && (1..110).contains(&(p(12, 12) >> 24)), "{:x}", p(12, 12));
        assert!(p(30, 49) >> 24 > p(30, 55) >> 24 && p(0, 0) >> 24 < 4, "elle s'efface en s'éloignant");
        assert!(i.px.iter().all(|v| [16, 8, 0].iter().all(|s| v >> s & 255 <= v >> 24)), "couleurs déjà multipliées");
    }
    #[test]
    fn textes() {
        let mut t = toile(100, 30);
        let (a, b) = (t.largeur("Musique", police(14.0, 400)), t.largeur("Musique", police(28.0, 400)));
        assert!(a > 30.0 && b > a * 1.7, "{a} {b}");
        assert!(t.hauteur("un deux trois quatre cinq", police(14.0, 400).plusieurs(), 40.0) > 50.0);
        t.texte("🎵é", r(0.0, 0.0, 100.0, 30.0), police(20.0, 400), C::BLANC);
        assert!(t.copie(100, 30).unwrap().px.iter().any(|p| p & 0xffffff != 0));
        let blanc = rvb(0xffffff);
        assert!((blanc.contraste(rvb(0)) - 21.0).abs() < 0.01);
    }
}
