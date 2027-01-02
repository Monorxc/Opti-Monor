//! Les fenêtres de la barre. Chacune est double : une que le compositeur de Windows dessine et que la souris traverse toujours,
//! et par-dessus une autre, invisible, découpée exactement à la forme du verre, qui reçoit la souris. Hors du verre, les clics
//! vont à la fenêtre de derrière, et la barre n'a pas besoin de surveiller la souris.
use crate::decor::{Bord, Decor};
use smooth_compose::*;
use smooth_motion::Motion;
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionBrush, ContainerVisual};

pub const CLASSE: PCWSTR = w!("OptiMonor.Barre");
/// Place autour du verre, pour son ombre.
pub const MARGE: f32 = 36.0;

pub struct Surface {
    pub f: HWND,
    /// Celle qui reçoit la souris, et le clavier si on le lui demande.
    pub saisie: HWND,
    cible: DesktopWindowTarget,
    pub racine: ContainerVisual,
    /// Elle doit être à l'écran.
    montree: Cell<bool>,
    /// Juste au-dessus du bureau : les autres fenêtres passent devant elle.
    derriere: Cell<bool>,
}

/// Depuis le fond : la fenêtre ordinaire la plus basse (rien s'il n'y en a pas), et si le bureau est levé devant des fenêtres (Windows + D).
/// `sauf` : les nôtres, qui ne comptent pas.
fn sur_le_bureau(sauf: [HWND; 2]) -> (Option<HWND>, bool) {
    let mut basse = None;
    unsafe {
        let mut f = GetTopWindow(None).and_then(|f| GetWindow(f, GW_HWNDLAST)).unwrap_or_default();
        for _ in 0..2000 {
            if f.is_invalid() {
                break;
            }
            if !sauf.contains(&f) && IsWindowVisible(f).as_bool() {
                match (crate::fenetres::est_le_bureau(f), basse) {
                    (true, Some(_)) => return (basse, true),
                    (false, None) if !IsIconic(f).as_bool() => basse = Some(f),
                    _ => {}
                }
            }
            f = GetWindow(f, GW_HWNDPREV).unwrap_or_default();
        }
    }
    (basse, false)
}

impl Surface {
    pub fn nouvelle(gfx: &Rc<Gfx>, titre: PCWSTR, clavier: bool) -> Result<Surface> {
        unsafe {
            let module = Some(GetModuleHandleW(None)?.into());
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
            let f = CreateWindowExW(ex, CLASSE, titre, WS_POPUP, 0, 0, 1, 1, None, None, module, None)?;
            SetLayeredWindowAttributes(f, COLORREF(0), 255, LWA_ALPHA)?;
            let oui = BOOL(1);
            let _ = DwmSetWindowAttribute(f, DWMWA_USE_HOSTBACKDROPBRUSH, &oui as *const _ as _, 4);
            let cible = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(f, false)?;
            let racine = gfx.compositor.CreateContainerVisual()?;
            cible.SetRoot(&racine)?;
            let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED | if clavier { WINDOW_EX_STYLE(0) } else { WS_EX_NOACTIVATE };
            let nom = HSTRING::from(format!("{} - souris", titre.to_string().unwrap_or_default()));
            let saisie = CreateWindowExW(ex, CLASSE, &nom, WS_POPUP, 0, 0, 1, 1, Some(f), None, module, None)?;
            // Un deux-cent-cinquante-cinquième d'opacité : invisible, mais la souris la trouve.
            SetLayeredWindowAttributes(saisie, COLORREF(0), 1, LWA_ALPHA)?;
            Ok(Surface { f, saisie, cible, racine, montree: Cell::new(false), derriere: Cell::new(false) })
        }
    }
    pub fn placer(&self, x: i32, y: i32, l: i32, h: i32) {
        for f in [self.f, self.saisie] {
            let _ = unsafe { SetWindowPos(f, None, x, y, l, h, SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER) };
        }
    }
    /// Où la souris est prise, en pixels de la fenêtre, avec l'arrondi. Partout ailleurs, elle passe au travers.
    pub fn prendre(&self, zones: &[(Rect, f32)]) {
        unsafe {
            let tout = CreateRectRgn(0, 0, 0, 0);
            for (r, rayon) in zones {
                let d = (rayon * 2.0).round() as i32;
                let une = CreateRoundRectRgn(r.x as i32, r.y as i32, r.right() as i32 + 1, r.bottom() as i32 + 1, d, d);
                CombineRgn(Some(tout), Some(tout), Some(une), RGN_OR);
                let _ = DeleteObject(une.into());
            }
            // Windows garde cette forme : elle n'est plus à nous, sauf s'il l'a refusée.
            if SetWindowRgn(self.saisie, Some(tout), false) == 0 {
                let _ = DeleteObject(tout.into());
            }
        }
    }
    pub fn montrer(&self, oui: bool) {
        self.montree.set(oui);
        // Pour les photos, tout reste sous les autres fenêtres : rien ne gêne personne.
        #[cfg(feature = "scenario")]
        if crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed) {
            let quoi = if oui { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
            let _ = unsafe { SetWindowPos(self.f, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | quoi) };
            return;
        }
        for f in [self.f, self.saisie] {
            let _ = unsafe { ShowWindow(f, if oui { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
        if oui && self.derriere.get() {
            self.revenir();
        }
    }
    /// Elle devrait se voir, et ne se voit plus : cachée ou réduite par un autre programme, ou passée sous le bureau (Windows + D).
    pub fn perdue(&self) -> bool {
        #[cfg(feature = "scenario")]
        if crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        if !self.montree.get() {
            return false;
        }
        unsafe {
            let devant = |f| WINDOW_EX_STYLE(GetWindowLongPtrW(f, GWL_EXSTYLE) as u32).contains(WS_EX_TOPMOST);
            // Derrière les fenêtres, elle ne passe devant que pour suivre le bureau.
            let voulu = !self.derriere.get() || sur_le_bureau([self.f, self.saisie]).1;
            if [self.f, self.saisie].iter().any(|f| !IsWindowVisible(*f).as_bool() || IsIconic(*f).as_bool() || devant(*f) != voulu) {
                return true;
            }
            // Ce qui est au-dessus : quelques fenêtres « toujours devant », et parfois le bureau, que Windows vient de lever.
            let mut f = self.f;
            for _ in 0..400 {
                match GetWindow(f, GW_HWNDPREV) {
                    Ok(p) if !p.is_invalid() => f = p,
                    _ => break,
                }
                if crate::fenetres::est_le_bureau(f) && IsWindowVisible(f).as_bool() {
                    return true;
                }
            }
            false
        }
    }
    /// La remet devant, sans prendre le clavier. Jamais pendant un plein écran : c'est ce qui ferait sortir d'un jeu.
    pub fn revenir(&self) {
        let (basse, leve) = if self.derriere.get() { sur_le_bureau([self.f, self.saisie]) } else { (None, true) };
        // Celle de la souris d'abord : elle reste juste au-dessus de l'autre.
        for (f, apres) in [(self.saisie, basse), (self.f, Some(self.saisie))] {
            unsafe {
                if !IsWindowVisible(f).as_bool() || IsIconic(f).as_bool() {
                    let _ = ShowWindow(f, SW_SHOWNOACTIVATE);
                }
                let poser = |apres| {
                    let _ = SetWindowPos(f, Some(apres), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER);
                };
                poser(if leve { HWND_TOPMOST } else { HWND_NOTOPMOST });
                if let Some(a) = apres.filter(|_| !leve) {
                    poser(a);
                }
            }
        }
    }
    /// Les fenêtres passent devant elle, ou elle devant les fenêtres.
    pub fn passer_derriere(&self, oui: bool) {
        #[cfg(feature = "scenario")]
        if crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        if self.derriere.replace(oui) != oui && self.montree.get() {
            self.revenir();
        }
    }
    /// Windows + D : le bureau est devant les fenêtres.
    pub fn bureau_leve(&self) -> bool {
        sur_le_bureau([self.f, self.saisie]).1
    }
    #[cfg(feature = "scenario")]
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.f) }.as_bool()
    }
    pub fn a_moi(&self, f: HWND) -> bool {
        f == self.f || f == self.saisie
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // Un écran débranché : sa barre s'en va pour de bon.
        let _ = self.cible.Close();
        for f in [self.saisie, self.f] {
            let _ = unsafe { DestroyWindow(f) };
        }
    }
}

/// Une plaque de verre qui s'ouvre au-dessus de la barre : détail d'un îlot, aperçu des fenêtres, recherche.
pub struct Plaquette {
    pub s: Surface,
    pub verre: Glass,
    pub bord: Bord,
    /// Sa fenêtre à l'écran, en pixels.
    pub fenetre: Rect,
    /// Le fond d'écran montré derrière son verre, s'il n'est pas prêt là où elle est : il est étiré.
    pub regarde: Option<Rect>,
    fond: Option<(u32, Layer)>,
    pub boite: ContainerVisual,
    pub calque: Layer,
    pub ouverte: bool,
    ferme_depuis: Instant,
}

impl Plaquette {
    pub fn nouvelle(gfx: &Rc<Gfx>, titre: PCWSTR, clavier: bool) -> Result<Plaquette> {
        let s = Surface::nouvelle(gfx, titre, clavier)?;
        let verre = Glass::new(gfx, (1.0, 1.0))?;
        let (boite, calque) = (gfx.compositor.CreateContainerVisual()?, gfx.layer()?);
        boite.Children()?.InsertAtTop(&calque.visual)?;
        verre.content.Children()?.InsertAtTop(&boite)?;
        let bord = Bord::nouveau(gfx, &verre)?;
        s.racine.Children()?.InsertAtTop(&verre.root)?;
        Ok(Plaquette { s, verre, bord, fenetre: rect(0.0, 0.0, 1.0, 1.0), regarde: None, fond: None, boite, calque, ouverte: false, ferme_depuis: Instant::now() })
    }
    /// Met sa fenêtre à cet endroit de l'écran, avec le fond d'écran qui va derrière le verre.
    pub fn poser(&mut self, fenetre: Rect, gfx: &Rc<Gfx>, decor: &Decor, style: &GlassStyle, pal: &Palette) -> Result<()> {
        if fenetre != self.fenetre {
            self.s.placer(fenetre.x as i32, fenetre.y as i32, fenetre.w as i32, fenetre.h as i32);
            self.verre.resize_overlay(fenetre.w, fenetre.h)?;
        }
        if fenetre != self.fenetre || self.fond.as_ref().is_none_or(|f| f.0 != decor.serie) {
            self.fenetre = fenetre;
            self.tapisser(gfx, decor, style, pal)?;
        }
        Ok(())
    }
    pub fn tapisser(&mut self, gfx: &Rc<Gfx>, decor: &Decor, style: &GlassStyle, pal: &Palette) -> Result<()> {
        let f = self.regarde.unwrap_or(self.fenetre);
        let fond = decor.fond(gfx, (f.x, f.y), (f.w, f.h))?;
        let style = GlassStyle { backdrop: Backdrop::Wallpaper(fond.brush().cast::<CompositionBrush>()?), shadow: style.shadow.clone(), shadow_reach: style.shadow_reach };
        self.verre.style(&style, pal)?;
        self.fond = Some((decor.serie, fond));
        self.bord.oublier();
        Ok(())
    }
    /// Une fenêtre fermée ne garde pas ses images : tout est repeint à l'ouverture.
    pub fn alleger(&mut self) {
        if !self.ouverte && !self.verre.leaving() {
            // Le verre tenait encore ce fond : sans ça, l'image restait en mémoire.
            let _ = self.verre.forget_backdrop();
            self.fond = None;
            self.calque.drop_pixels();
            self.bord.alleger();
        }
    }
    /// S'ouvre, ou glisse vers sa nouvelle forme si elle est déjà là. `depuis` : ce dont elle sort.
    pub fn aller(&mut self, depuis: Rect, but: Shape, ancre: (f32, f32), m: &Motion) -> Result<()> {
        let deja = self.ouverte && self.verre.visible();
        self.verre.set_anchor(ancre.0, ancre.1)?;
        if !deja {
            self.verre.move_to(Shape { rect: depuis, radius: depuis.h.min(depuis.w) / 2.0 }, None)?;
            self.verre.show()?;
        }
        self.verre.pin(&self.boite, but.rect.w, but.rect.h)?;
        if !deja {
            glass::fade(&self.boite, Some(0.0), 1.0, m.content_in(), Duration::from_millis(if m.reduced { 0 } else { 40 }))?;
        }
        self.s.prendre(&[(but.rect, but.radius)]);
        if !self.ouverte {
            self.ouverte = true;
            self.s.montrer(true);
        }
        self.verre.move_to(but, m.panel())
    }
    pub fn fermer(&mut self, m: &Motion) -> Result<()> {
        if std::mem::take(&mut self.ouverte) {
            self.ferme_depuis = Instant::now();
            self.s.prendre(&[]);
            // Le clavier et la souris reviennent tout de suite à la fenêtre d'avant, pendant que la plaque s'efface.
            let _ = unsafe { ShowWindow(self.s.saisie, SW_HIDE) };
            self.verre.pop_out(m.popover())?;
        }
        Ok(())
    }
    pub fn disparaitre(&mut self) -> Result<()> {
        self.ouverte = false;
        self.s.prendre(&[]);
        self.verre.hide()?;
        self.s.montrer(false);
        Ok(())
    }
    /// Range la fenêtre une fois la plaque effacée. Vrai s'il faut encore attendre.
    pub fn finir(&mut self) -> Result<bool> {
        // Sans animations dans Windows, la plaque s'efface d'un coup, mais sa fenêtre reste à ranger.
        if self.ouverte || !self.s.montree.get() {
            return Ok(false);
        }
        if self.ferme_depuis.elapsed() < Duration::from_millis(260) {
            return Ok(true);
        }
        self.verre.hide()?;
        self.s.montrer(false);
        self.alleger();
        Ok(false)
    }
    /// Un point de l'écran, en unités de la plaque.
    pub fn dedans(&self, p: POINT, k: f32) -> (f32, f32) {
        let r = self.verre.target().rect;
        ((p.x as f32 - self.fenetre.x - r.x) / k, (p.y as f32 - self.fenetre.y - r.y) / k)
    }
    /// Sa forme finale, à l'écran.
    #[cfg(feature = "scenario")]
    pub fn a_l_ecran(&self) -> Rect {
        self.verre.target().rect.offset(self.fenetre.x, self.fenetre.y)
    }
}
