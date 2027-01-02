//! Dessin en mémoire, sans carte graphique : une image de 32 bits, des formes adoucies calculées ici, le texte par GDI.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

pub struct Toile {
    pub l: i32,
    pub h: i32,
    pub dc: HDC,
    bmp: HBITMAP,
    avant: HGDIOBJ,
    px: *mut u32,
    /// Rien ne se dessine en dehors : redessiner une seule ligne donne la même image que tout refaire.
    zone: RECT,
}

impl Toile {
    pub fn new(l: i32, h: i32) -> Option<Toile> {
        let (l, h) = (l.max(1), h.max(1));
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut px = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut px, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let avant = SelectObject(dc, bmp.into());
            SetBkMode(dc, TRANSPARENT);
            Some(Toile { l, h, dc, bmp, avant, px: px as *mut u32, zone: RECT { left: 0, top: 0, right: l, bottom: h } })
        }
    }

    pub fn px(&mut self) -> &mut [u32] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.px, (self.l * self.h) as usize)
        }
    }

    /// Ne dessine plus que dans cette zone ; rien : partout.
    pub fn limiter(&mut self, z: Option<RECT>) {
        let (l, h) = (self.l, self.h);
        self.zone = z.map_or(RECT { left: 0, top: 0, right: l, bottom: h }, |z| RECT { left: z.left.clamp(0, l), top: z.top.clamp(0, h), right: z.right.clamp(0, l), bottom: z.bottom.clamp(0, h) });
        unsafe {
            SelectClipRgn(self.dc, None);
            if z.is_some() {
                IntersectClipRect(self.dc, self.zone.left, self.zone.top, self.zone.right, self.zone.bottom);
            }
        }
    }

    pub fn fond(&mut self, c: u32) {
        let (z, w) = (self.zone, self.l);
        let px = self.px();
        for j in z.top..z.bottom {
            px[(j * w + z.left) as usize..(j * w + z.right.max(z.left)) as usize].fill(0xFF00_0000 | c);
        }
    }

    /// Rectangle aux coins arrondis, bords adoucis. `c` en 0xRRGGBB, `a` entre 0 et 1.
    pub fn rond(&mut self, x: f32, y: f32, l: f32, h: f32, r: f32, c: u32, a: f32) {
        if l <= 0.0 || h <= 0.0 || a <= 0.0 {
            return;
        }
        let r = r.min(l / 2.0).min(h / 2.0);
        let (cx, cy) = (x + l / 2.0, y + h / 2.0);
        let (z, w) = (self.zone, self.l);
        let (x0, x1) = ((x.floor() as i32 - 1).max(z.left), (((x + l).ceil() as i32) + 1).min(z.right));
        let (y0, y1) = ((y.floor() as i32 - 1).max(z.top), (((y + h).ceil() as i32) + 1).min(z.bottom));
        // Entre les deux coins, toute la ligne a la même couleur : c'est presque toute la surface, et ça se remplit d'un coup.
        let (d0, d1) = (((x + r).ceil() as i32 + 1).clamp(x0, x1.max(x0)), ((x + l - r).floor() as i32 - 1).clamp(x0, x1.max(x0)));
        let px = self.px();
        for j in y0..y1 {
            let qy = (j as f32 + 0.5 - cy).abs() - h / 2.0 + r;
            let force = |i: i32| {
                let qx = (i as f32 + 0.5 - cx).abs() - l / 2.0 + r;
                let d = if qx > 0.0 && qy > 0.0 { (qx * qx + qy * qy).sqrt() } else { qx.max(qy) } - r;
                (0.5 - d).clamp(0.0, 1.0) * a
            };
            let mut un = |i: i32| {
                let k = force(i);
                if k > 0.0 {
                    let p = &mut px[(j * w + i) as usize];
                    *p = meler(*p, c, k);
                }
            };
            if d0 >= d1 || r < 1.0 {
                (x0..x1).for_each(un);
                continue;
            }
            (x0..d0).chain(d1..x1).for_each(&mut un);
            let k = (0.5 - qy.max(-1.0) + r).clamp(0.0, 1.0) * a;
            let milieu = &mut px[(j * w + d0) as usize..(j * w + d1) as usize];
            if k >= 1.0 {
                milieu.fill(0xFF00_0000 | c);
            } else if k > 0.0 {
                milieu.iter_mut().for_each(|p| *p = meler(*p, c, k));
            }
        }
    }

    pub fn icone(&mut self, x: i32, y: i32, i: &Icone, a: f32) {
        let (w, z) = (self.l, self.zone);
        let px = self.px();
        for v in 0..i.cote {
            for u in 0..i.cote {
                let (dx, dy) = (x + u, y + v);
                if dx < z.left || dy < z.top || dx >= z.right || dy >= z.bottom {
                    continue;
                }
                let s = i.px[(v * i.cote + u) as usize];
                let k = 1.0 - (s >> 24) as f32 / 255.0 * a;
                let p = &mut px[(dy * w + dx) as usize];
                let f = |d: u32| ((((s >> d) & 255) as f32 * a + ((*p >> d) & 255) as f32 * k).round() as u32).min(255) << d;
                *p = 0xFF00_0000 | f(16) | f(8) | f(0);
            }
        }
    }

    pub fn texte(&mut self, t: &str, police: HFONT, c: u32, mut r: RECT, f: DRAW_TEXT_FORMAT) {
        let mut u: Vec<u16> = t.encode_utf16().collect();
        if u.is_empty() {
            return;
        }
        unsafe {
            let a = SelectObject(self.dc, police.into());
            SetTextColor(self.dc, COLORREF((c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16) & 0xFF));
            DrawTextW(self.dc, &mut u, &mut r, f | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            SelectObject(self.dc, a);
        }
    }

    pub fn vers_bmp(&mut self, chemin: &str) -> std::io::Result<()> {
        let (l, h) = (self.l, self.h);
        let n = (l * h * 4) as u32;
        let mut o = Vec::with_capacity(54 + n as usize);
        o.extend(b"BM");
        for v in [54 + n, 0, 54, 40, l as u32, (-h) as u32, 1 | 32 << 16, 0, n, 2835, 2835, 0, 0] {
            o.extend(v.to_le_bytes());
        }
        for p in self.px().iter() {
            o.extend(p.to_le_bytes());
        }
        std::fs::write(chemin, o)
    }
}

impl Drop for Toile {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.avant);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

fn meler(p: u32, c: u32, k: f32) -> u32 {
    let f = |d: u32| {
        let (a, b) = (((p >> d) & 255) as f32, ((c >> d) & 255) as f32);
        ((a + (b - a) * k).round() as u32) << d
    };
    0xFF00_0000 | f(16) | f(8) | f(0)
}

/// Une petite image carrée, couleurs prémultipliées.
pub struct Icone {
    pub cote: i32,
    pub px: Vec<u32>,
}

impl Icone {
    pub fn de_hbitmap(b: HBITMAP) -> Option<Icone> {
        unsafe {
            let mut m = BITMAP::default();
            if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as _)) == 0 || m.bmWidth != m.bmHeight || m.bmWidth > 256 {
                return None;
            }
            let cote = m.bmWidth;
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: cote, biHeight: -cote, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut px = vec![0u32; (cote * cote) as usize];
            let dc = CreateCompatibleDC(None);
            let n = GetDIBits(dc, b, 0, cote as u32, Some(px.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
            let _ = DeleteDC(dc);
            (n == cote).then_some(Icone { cote, px })
        }
    }
}

pub fn police(nom: PCWSTR, taille: i32, gras: i32) -> HFONT {
    unsafe { CreateFontW(-taille, 0, 0, 0, gras, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, nom) }
}

/// Un signe de la police d'icônes de Windows, en image blanche ou noire avec sa transparence.
pub fn signe(code: char, cote: i32, couleur: u32) -> Option<Icone> {
    let mut t = Toile::new(cote, cote)?;
    t.px().fill(0);
    let f = unsafe { CreateFontW(-cote, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe Fluent Icons")) };
    t.texte(&code.to_string(), f, 0xFFFFFF, RECT { left: 0, top: 0, right: cote, bottom: cote }, DT_CENTER);
    let px = t.px().iter().map(|p| {
        let a = (p >> 8) & 255;
        let k = |d: u32| (((couleur >> d) & 255) * a / 255) << d;
        a << 24 | k(16) | k(8) | k(0)
    });
    let px = px.collect();
    unsafe {
        let _ = DeleteObject(f.into());
    }
    Some(Icone { cote, px })
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Le raccourci de `rond` donne la même image que le calcul point par point.
    #[test]
    fn rond_rapide_et_exact() {
        for (x, y, l, h, r, a) in [(3.0, 2.0, 60.0, 40.0, 8.0, 1.0), (3.5, 2.25, 61.5, 40.75, 7.0, 0.55), (10.0, 10.0, 16.0, 16.0, 8.0, 1.0), (5.25, 20.0, 50.0, 4.0, 2.0, 0.5), (4.0, 4.0, 3.0, 4.0, 2.0, 1.0)] {
            let mut t = Toile::new(80, 60).unwrap();
            t.fond(0x204060);
            t.rond(x, y, l, h, r, 0xE0A010, a);
            let r = r.min(l / 2.0).min(h / 2.0);
            for j in 0..60 {
                for i in 0..80 {
                    let qx = (i as f32 + 0.5 - x - l / 2.0).abs() - l / 2.0 + r;
                    let qy = (j as f32 + 0.5 - y - h / 2.0).abs() - h / 2.0 + r;
                    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                    let k = (0.5 - d).clamp(0.0, 1.0) * a;
                    let attendu = if k > 0.0 { meler(0xFF204060, 0xE0A010, k) } else { 0xFF204060 };
                    let vu = t.px()[(j * 80 + i) as usize];
                    assert!([16, 8, 0].iter().all(|d| ((vu >> d & 255) as i32 - (attendu >> d & 255) as i32).abs() <= 1), "{i},{j} : {vu:08x} au lieu de {attendu:08x}");
                }
            }
        }
    }
}
