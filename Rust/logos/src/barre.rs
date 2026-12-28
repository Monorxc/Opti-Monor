//! Les logos posés sur une barre des tâches, et le nom de l'appareil au survol. Ce sont des fenêtres de l'Explorateur : le fil qui les tient ne doit jamais attendre.
use crate::base::{large, p};
use crate::dessin::{self, Allure, Couleur, Image};
use crate::langue::{self, t, tf, traduite};
use crate::reperes::{position, Reperes};
use crate::sources::Batterie;
use crate::win::{self, h, n, Fen};
use std::cell::RefCell;
use std::sync::Once;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Reponse = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;
/// Une fenêtre invisible au départ, qui ne prend jamais le clavier.
pub fn fenetre(classe: &str, titre: &str, parent: Option<Fen>, plus: WINDOW_EX_STYLE, reponse: Reponse) -> Option<Fen> {
    unsafe {
        let (c, i) = (large(classe), GetModuleHandleW(None).ok()?);
        // Déjà connue à partir de la deuxième : sans effet.
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(reponse), hInstance: i.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: p(&c), ..Default::default() });
        let style = if parent.is_some() { WS_CHILD } else { WS_POPUP };
        CreateWindowExW(plus, p(&c), p(&large(titre)), style, 0, 0, 1, 1, parent.map(h), None, Some(i.into()), None).ok().map(n)
    }
}
fn rgb(c: Couleur) -> COLORREF {
    COLORREF(c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16)
}

pub struct Logos {
    pub fen: Fen,
    pub barre: Fen,
    etat: String,
    montrees: Vec<Batterie>,
    cellule: i32,
    /// Le fondu, avant le premier logo.
    decalage: i32,
    survol: Option<usize>,
    echelle: f32,
    clair: bool,
    fond: Option<Couleur>,
    lecture: Option<Instant>,
}
impl Drop for Logos {
    fn drop(&mut self) {
        // Partie avec sa barre quand l'Explorateur a été relancé : sans effet.
        unsafe { _ = DestroyWindow(h(self.fen)) };
    }
}
impl Logos {
    pub fn neufs(barre: Fen, reponse: Reponse) -> Option<Logos> {
        // Enfant de la barre, transparent, sans jamais prendre le clavier.
        let fen = fenetre("OptiMonor.Logos", "Opti Monor Batteries", Some(barre), WS_EX_LAYERED | WS_EX_NOACTIVATE, reponse)?;
        Some(Logos { fen, barre, etat: String::new(), montrees: vec![], cellule: 44, decalage: 0, survol: None, echelle: 1.0, clair: false, fond: None, lecture: None })
    }
    /// Le logo à cet endroit de la fenêtre.
    fn rang(&self, x: i32) -> usize {
        ((x - self.decalage).max(0) / self.cellule.max(1)) as usize
    }
    /// La manette dont c'est le logo.
    pub fn manette(&self, x: i32) -> Option<&str> {
        self.montrees.get(self.rang(x)).filter(|b| b.genre == "manette").map(|b| b.nom.as_str())
    }
    pub fn est_clair(&self) -> bool {
        self.clair
    }
    /// `None` : la souris est partie.
    pub fn survoler(&mut self, x: Option<i32>) {
        let i = x.map(|x| self.rang(x));
        if i == self.survol || i.is_some_and(|i| i >= self.montrees.len()) {
            return;
        }
        self.survol = i;
        let Some(i) = i else { return cacher_etiquette() };
        let mut suivi = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h(self.fen), dwHoverTime: 0 };
        unsafe { _ = TrackMouseEvent(&mut suivi) };
        if let Some(r) = win::place(self.fen) {
            montrer_etiquette(&decrire(&self.montrees[i]), r.left + self.decalage + i as i32 * self.cellule + self.cellule / 2, r.top, self.echelle, self.clair);
        }
    }

    /// Ce qui est dessiné sous les logos quand ils passent sur le dernier bouton : la couleur de la barre, lue dans un coin qu'aucun
    /// bouton n'éclaire. On garde la dernière connue si une autre fenêtre (un jeu) couvre cet endroit.
    fn lire_fond(&mut self, x: i32, y: i32, clair: bool) -> Couleur {
        const LONGTEMPS: Duration = Duration::from_secs(30);
        let mut fond = self.fond.unwrap_or_default();
        if self.fond.is_none() || clair != self.clair {
            fond = if clair { (238, 238, 238) } else { (28, 28, 28) };
            if clair != self.clair {
                self.lecture = Instant::now().checked_sub(LONGTEMPS - Duration::from_secs(2)); // la barre se repeint un instant après le changement de thème
            }
        }
        if self.lecture.is_none_or(|l| l.elapsed() >= LONGTEMPS) {
            self.lecture = Some(Instant::now());
            unsafe {
                if n(GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT)) == self.barre {
                    let ecran = GetDC(None);
                    let c = GetPixel(ecran, x, y).0;
                    ReleaseDC(None, ecran);
                    let lue = (c as u8, (c >> 8) as u8, (c >> 16) as u8);
                    if c != u32::MAX && lisible(lue, clair) {
                        fond = lue;
                    }
                }
            }
        }
        self.fond = Some(fond);
        fond
    }

    /// `droite` : là où les logos doivent s'arrêter, `horloge` : bord gauche de la zone de l'horloge. Redessine seulement si quelque chose a changé.
    #[allow(clippy::too_many_arguments)]
    pub fn placer(&mut self, batteries: &[Batterie], reperes: &Reperes, droite: i32, horloge: i32, place: &str, decale: i32, clair: bool, allure: &Allure) {
        let Some(r) = win::place(self.barre) else { return };
        let (hauteur, e, combien) = (r.bottom - r.top, win::echelle(self.barre), batteries.len() as i32);
        let marge = (4.0 * e) as i32;
        // D'abord à leur taille normale. S'ils cachent un bouton, ils se resserrent, et le fond couvre un peu plus à gauche pour le fondu.
        let mut largeur = dessin::cellule(allure, hauteur, e, false) * combien;
        let mut x = position(r, reperes, droite, largeur, marge, place, (decale as f32 * e).round_ties_even() as i32);
        let dessus = x < reperes.fin && x + largeur > reperes.debut;
        self.cellule = dessin::cellule(allure, hauteur, e, dessus);
        self.decalage = dessin::fondu(e, dessus);
        self.echelle = e;
        if self.montrees != batteries {
            self.montrees = batteries.to_vec();
        }
        if dessus {
            largeur = self.decalage + self.cellule * combien;
            x = r.left.max(droite - largeur - marge);
        }
        let fond = Some(self.lire_fond(horloge + (2.0 * e) as i32, r.top + (3.0 * e) as i32, clair)).filter(|_| dessus);
        self.clair = clair;
        let vues: Vec<_> = batteries.iter().map(|b| (&b.genre, b.pourcent, b.charge, b.veille())).collect();
        let etat = format!("{vues:?} {x} {fond:?} {r:?} {e} {clair} {} {}", allure.icone, allure.vide);
        if etat == self.etat {
            return;
        }
        self.etat = etat;
        unsafe {
            if batteries.is_empty() || r.right - r.left < hauteur {
                // Rien à montrer, ou barre verticale.
                let _ = SetWindowPos(h(self.fen), None, 0, 0, 0, 0, SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
                return;
            }
            afficher(self.fen, &dessin::dessiner(batteries, hauteur, e, clair, fond, allure));
            let _ = SetWindowPos(h(self.fen), None, x - r.left, 0, largeur, hauteur, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        }
    }
}
/// Toujours lisible sous le texte : ni trop sombre pour du noir, ni trop clair pour du blanc.
fn lisible(c: Couleur, clair: bool) -> bool {
    let l = (c.0.max(c.1).max(c.2) as f32 + c.0.min(c.1).min(c.2) as f32) / 510.0;
    if clair { l > 0.5 } else { l < 0.6 }
}
fn afficher(fen: Fen, image: &Image) {
    unsafe {
        let ecran = GetDC(None);
        let dc = CreateCompatibleDC(Some(ecran));
        let forme = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: image.largeur, biHeight: -image.hauteur, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut points = std::ptr::null_mut();
        if let Ok(b) = CreateDIBSection(Some(ecran), &forme, DIB_RGB_COLORS, &mut points, None, 0) {
            std::ptr::copy_nonoverlapping(image.pixels.as_ptr(), points as *mut u32, image.pixels.len());
            let avant = SelectObject(dc, b.into());
            let taille = SIZE { cx: image.largeur, cy: image.hauteur };
            let melange = BLENDFUNCTION { SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = UpdateLayeredWindow(h(fen), Some(ecran), None, Some(&taille), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&melange), ULW_ALPHA);
            SelectObject(dc, avant);
            let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, ecran);
    }
}
pub fn decrire(b: &Batterie) -> String {
    let age = b.age();
    let reste = crate::autonomie::duree(b.reste);
    let suite = if b.coupee {
        t("déconnectée").into()
    } else if b.veille() {
        tf("mesuré il y a %1", &[&if age < 90 { format!("{age} min") } else { format!("{} h", (age as f64 / 60.0).round_ties_even()) }])
    } else if b.en_charge() && (b.pourcent >= 100 || b.reste == 0) {
        t(if b.pourcent >= 100 { "chargé" } else { "en charge" }).into()
    } else if b.en_charge() {
        tf("en charge, pleine dans %1 environ", &[&reste])
    } else if b.reste > 0 {
        tf("encore %1 environ", &[&reste])
    } else {
        String::new()
    };
    let (environ, unite, virgule) = (if b.environ { t("environ ") } else { "" }, if traduite() { "%" } else { " %" }, if suite.is_empty() { "" } else { ", " });
    format!("{}\n{environ}{}{unite}{virgule}{suite}", langue::lire(&b.nom), b.pourcent)
}

// ------------------------------------------------------------------------ Étiquette ------

#[derive(Default)]
struct Etiquette {
    fen: Fen,
    texte: String,
    echelle: f32,
    clair: bool,
}
thread_local!(static ETIQUETTE: RefCell<Etiquette> = RefCell::default());
fn police(e: f32) -> HFONT {
    unsafe { CreateFontW(-(12.0 * e).round() as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, p(&large("Segoe UI"))) }
}
/// Écrit le texte, ou le mesure seulement.
fn ecrire(dc: HDC, texte: &str, e: f32, r: &mut RECT, mesurer: bool) {
    unsafe {
        let f = police(e);
        let avant = SelectObject(dc, f.into());
        let mut mots: Vec<u16> = texte.encode_utf16().collect();
        DrawTextW(dc, &mut mots, r, DT_CENTER | DT_NOPREFIX | if mesurer { DT_CALCRECT } else { DRAW_TEXT_FORMAT(0) });
        SelectObject(dc, avant);
        let _ = DeleteObject(f.into());
    }
}
/// Au-dessus de ce point.
fn montrer_etiquette(texte: &str, milieu: i32, haut: i32, e: f32, clair: bool) {
    let fen = ETIQUETTE.with_borrow_mut(|x| {
        if !win::existe(x.fen) {
            x.fen = fenetre("OptiMonor.Etiquette", "", None, WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, peindre).unwrap_or_default();
        }
        *x = Etiquette { fen: x.fen, texte: texte.into(), echelle: e, clair };
        x.fen
    });
    let mut r = RECT::default();
    unsafe {
        let ecran = GetDC(None);
        ecrire(ecran, texte, e, &mut r, true);
        ReleaseDC(None, ecran);
        let (l, t) = (r.right - r.left + (20.0 * e) as i32, r.bottom - r.top + (12.0 * e) as i32);
        let (mut x, mut y) = (milieu - l / 2, haut - t - (8.0 * e) as i32);
        if let Some((zone, _)) = win::ecran(MonitorFromPoint(POINT { x: milieu, y: haut }, MONITOR_DEFAULTTONEAREST)) {
            x = x.min(zone.right - l).max(zone.left);
            if y < zone.top {
                y = haut + (56.0 * e) as i32; // barre en haut de l'écran : dessous
            }
        }
        let _ = SetWindowPos(h(fen), Some(HWND_TOPMOST), x, y, l, t, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        let _ = InvalidateRect(Some(h(fen)), None, false);
    }
}
fn cacher_etiquette() {
    let fen = ETIQUETTE.with_borrow(|x| x.fen);
    if fen != 0 {
        unsafe { _ = ShowWindow(h(fen), SW_HIDE) };
    }
}
unsafe extern "system" fn peindre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m != WM_PAINT {
        return DefWindowProcW(f, m, w, l);
    }
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(f, &mut ps);
    ETIQUETTE.with(|x| {
        if let Ok(x) = x.try_borrow() {
            let (fond, bord, texte) = if x.clair { ((249, 249, 249), (200, 200, 200), (26, 26, 26)) } else { ((44, 44, 44), (75, 75, 75), (255, 255, 255)) };
            let mut r = RECT::default();
            let _ = GetClientRect(f, &mut r);
            for (couleur, plein) in [(fond, true), (bord, false)] {
                let b = CreateSolidBrush(rgb(couleur));
                if plein { FillRect(dc, &r, b) } else { FrameRect(dc, &r, b) };
                let _ = DeleteObject(b.into());
            }
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, rgb(texte));
            r.top += (6.0 * x.echelle) as i32;
            ecrire(dc, &x.texte, x.echelle, &mut r, false);
        }
    });
    let _ = EndPaint(f, &ps);
    LRESULT(0)
}

// ---------------------------------------------------------------- L'icône de l'horloge ------

/// L'icône d'Opti Monor à côté de l'horloge. Sans les raccourcis, elle n'apparaît que le temps d'une notification.
pub struct Icone {
    fen: Fen,
    message: u32,
    image: HICON,
    texte: String,
    pub visible: bool,
}
use windows::Win32::UI::Shell::*;
impl Icone {
    pub fn neuve(fen: Fen, message: u32) -> Icone {
        Icone { fen, message, image: HICON::default(), texte: "Opti Monor".into(), visible: false }
    }
    fn dire(&mut self, quoi: NOTIFY_ICON_MESSAGE, annonce: Option<(&str, &str)>) -> bool {
        // Toujours le numéro 1 : Windows retient par ce numéro si elle doit rester visible.
        let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h(self.fen), uID: 1, uCallbackMessage: self.message, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, ..Default::default() };
        if self.image.is_invalid() {
            let cote = (16.0 * win::barres().first().map_or(1.0, |b| win::echelle(*b))).round() as i32;
            self.image = unsafe { GetModuleHandleW(None).and_then(|i| LoadImageW(Some(i.into()), PCWSTR(1 as _), IMAGE_ICON, cote, cote, LR_DEFAULTCOLOR)) }.map_or(HICON::default(), |i| HICON(i.0));
        }
        d.hIcon = self.image;
        copier(&mut d.szTip, &self.texte);
        if let Some((titre, texte)) = annonce {
            d.uFlags |= NIF_INFO;
            copier(&mut d.szInfoTitle, titre);
            copier(&mut d.szInfo, texte);
            d.Anonymous.uTimeout = 10_000;
        }
        unsafe { Shell_NotifyIconW(quoi, &d) }.as_bool()
    }
    /// Refusée (la barre des tâches n'est pas prête) : réessayée à la seconde suivante.
    pub fn montrer(&mut self, texte: &str) {
        if self.visible && self.texte == texte {
            return;
        }
        self.texte = texte.into();
        self.visible = !self.visible && self.dire(NIM_ADD, None) || self.dire(NIM_MODIFY, None);
    }
    pub fn cacher(&mut self) {
        if self.visible {
            self.dire(NIM_DELETE, None);
            self.visible = false;
        }
    }
    /// Windows retient les notifications tout seul pendant un jeu en plein écran.
    pub fn annoncer(&mut self, titre: &str, texte: &str) {
        let ici = self.texte.clone();
        self.montrer(&ici);
        self.dire(NIM_MODIFY, Some((titre, texte)));
    }
}
impl Drop for Icone {
    fn drop(&mut self) {
        self.cacher();
    }
}
/// Coupé s'il est trop long, sans couper un caractère en deux.
fn copier(vers: &mut [u16], texte: &str) {
    let mut n = 0;
    for c in texte.chars() {
        if n + c.len_utf16() >= vers.len() {
            break;
        }
        c.encode_utf16(&mut vers[n..]);
        n += c.len_utf16();
    }
    vers[n] = 0;
}
/// Une seule fois : ce programme sait à quelle taille dessiner sur chaque écran, même sans son manifeste (essais).
pub fn net() {
    static UNE: Once = Once::new();
    UNE.call_once(|| unsafe {
        use windows::Win32::UI::HiDpi::*;
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    });
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::base::maintenant;
    use crate::dessin::essais::batterie;
    use crate::langue::essais::en;
    #[test]
    fn survol() {
        let b = |plus: &dyn Fn(&mut Batterie)| {
            let mut b = Batterie { nom: "Manette Xbox".into(), ..batterie("manette", 60, false, 0) };
            plus(&mut b);
            decrire(&b)
        };
        en(false, || {
            assert_eq!(b(&|_| {}), "Manette Xbox\n60 %");
            assert_eq!(b(&|b| b.reste = 744), "Manette Xbox\n60 %, encore 12 h environ");
            assert_eq!(b(&|b| (b.reste, b.charge) = (85, true)), "Manette Xbox\n60 %, en charge, pleine dans 1 h 30 environ");
            assert_eq!(b(&|b| b.charge = true), "Manette Xbox\n60 %, en charge");
            assert_eq!(b(&|b| (b.charge, b.pourcent) = (true, 100)), "Manette Xbox\n100 %, chargé");
            assert_eq!(b(&|b| b.environ = true), "Manette Xbox\nenviron 60 %");
            assert_eq!(b(&|b| b.coupee = true), "Manette Xbox\n60 %, déconnectée");
            assert_eq!(b(&|b| b.mesure = maintenant() - 62 * 60_000), "Manette Xbox\n60 %, mesuré il y a 62 min");
            assert_eq!(b(&|b| b.mesure = maintenant() - 150 * 60_000), "Manette Xbox\n60 %, mesuré il y a 2 h");
        });
        en(true, || assert_eq!(b(&|b| b.reste = 300), "Xbox controller\n60%, about 5 h left"));
    }
    #[test]
    fn coupes() {
        let mut v = [9u16; 6];
        copier(&mut v, "abcd😀");
        assert_eq!(&v[..5], &[97, 98, 99, 100, 0], "pas la moitié d'un caractère");
        assert!(lisible((30, 30, 30), false) && !lisible((200, 200, 200), false) && lisible((230, 230, 230), true) && !lisible((40, 60, 90), true));
    }
}
