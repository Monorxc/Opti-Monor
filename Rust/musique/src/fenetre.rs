//! La fenêtre : elle traduit les messages de Windows en gestes, et ne fait rien d'autre. Sans clic, sans touche et sans musique, elle dort.
use crate::appli::*;
use crate::fichiers;
use crate::reglages::{Module, Reglages};
use crate::travail::{Messager, M_NOUVELLE};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASSE: PCWSTR = w!("OptiMonorMusique");
const MINI: (i32, i32) = (400, 112);

thread_local! {
    static APPLI: RefCell<Option<Appli>> = const { RefCell::new(None) };
    static NOUVELLES: RefCell<Option<Receiver<Nouvelle>>> = const { RefCell::new(None) };
    /// Où était la fenêtre avant le petit lecteur ou le cinéma.
    static PLACE: Cell<Option<WINDOWPLACEMENT>> = const { Cell::new(None) };
    /// Première moitié d'un caractère en deux morceaux (un émoji).
    static MOITIE: Cell<u16> = const { Cell::new(0) };
    static SUIVIE: Cell<bool> = const { Cell::new(false) };
}
fn avec<T>(f: impl FnOnce(&mut Appli) -> T) -> Option<T> {
    APPLI.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}
/// Rend à Windows ce que le tas garde sans s'en servir.
pub fn rendre_la_memoire() {
    unsafe {
        if let Ok(h) = GetProcessHeap() {
            HeapCompact(h, HEAP_FLAGS(0));
        }
    }
}
/// Ce que la ligne de commande demande.
#[derive(Default)]
pub struct Depart {
    pub donnees: PathBuf,
    pub demo: bool,
    pub fichier: Option<PathBuf>,
    /// Sans les touches multimédia de Windows : pour les essais.
    pub sans_touches: bool,
}

pub fn ouvrir(d: Depart) -> Result<()> {
    unsafe {
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        let c = WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: i, lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: LoadIconW(Some(i), PCWSTR(1 as _)).unwrap_or_default(), style: CS_HREDRAW | CS_VREDRAW, ..Default::default() };
        RegisterClassW(&c);
        let reglages = Reglages::lire(&d.donnees);
        let titre = HSTRING::from(format!("{} · Opti Monor", crate::langue::t("Musique")));
        let f = CreateWindowExW(Default::default(), CLASSE, &titre, WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 1180, 760, None, None, Some(i), None)?;
        let k = GetDpiForWindow(f) as f32 / 96.0;
        let place = reglages.fenetre.and_then(|p| {
            let e = MonitorFromPoint(POINT { x: p[0] + p[2] / 2, y: p[1] + 20 }, MONITOR_DEFAULTTONULL);
            (!e.is_invalid()).then(|| tenir(p, &place_libre(e)))
        });
        let t = place_libre(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST));
        let p = place.unwrap_or_else(|| {
            let (w, h) = (((1180.0 * k) as i32).min(t.right - t.left), ((760.0 * k) as i32).min(t.bottom - t.top));
            [(t.left + t.right - w) / 2, (t.top + t.bottom - h) / 2, w, h]
        });
        let (messager, nouvelles) = Messager::nouveau(f);
        let mut a = Appli::nouvelle(f, k, d.donnees, reglages, messager)?;
        a.sans_touches = d.sans_touches;
        if d.demo {
            a.faire(Geste::Demo);
        } else if a.reglages.compte && crate::SPOTIFY {
            // Déjà connecté la dernière fois : rien ne part sur Internet avant un clic.
            (a.compte, a.page) = (Compte::Garde, Page::Accueil);
        }
        if crate::SPOTIFY && crate::coffre::connexion_finie(&a.donnees) && !d.demo {
            let _ = crate::coffre::effacer(&a.donnees);
            (a.page, a.reglages.compte) = (Page::Connexion, false);
            a.compte = Compte::Souci(pas_premium().into());
        }
        if a.reglages.allume(Module::Touches) {
            a.module(Module::Touches, true);
        }
        if let Some(x) = &d.fichier {
            a.ouvrir_fichier(x);
        }
        NOUVELLES.with(|n| *n.borrow_mut() = Some(nouvelles));
        APPLI.with(|x| *x.borrow_mut() = Some(a));
        // Deux fois : en arrivant sur un écran d'une autre échelle, Windows propose une taille agrandie d'autant. Celle gardée est déjà la bonne.
        for _ in 0..2 {
            let _ = SetWindowPos(f, None, p[0], p[1], p[2], p[3], SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
        habiller(f);
        let _ = ShowWindow(f, SW_SHOW);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        // Avant de rendre COM : les touches multimédia s'y débranchent. Spotify a une seconde pour finir ; la fenêtre, elle, est déjà partie.
        if let Some(mut a) = APPLI.with(|a| a.borrow_mut().take()) {
            a.fermer();
        }
        Ok(())
    }
}
pub fn pas_premium() -> &'static str {
    crate::langue::t("La dernière fois, la connexion à Spotify a fermé le lecteur. C'est ce qui arrive quand le compte n'est pas, ou n'est plus, Premium.")
}
/// La partie de l'écran que la barre des tâches laisse libre.
fn place_libre(e: HMONITOR) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(e, &mut m) };
    m.rcWork
}
/// Une place gardée sur un écran plus grand, ou à une autre échelle, tient quand même sur celui-ci.
fn tenir(p: [i32; 4], t: &RECT) -> [i32; 4] {
    let (w, h) = (p[2].min(t.right - t.left), p[3].min(t.bottom - t.top));
    // Seulement si elle est trop grande : une fenêtre laissée à moitié dehors reste où on l'a mise.
    let x = if w < p[2] { t.left } else { p[0] };
    let y = if h < p[3] { t.top } else { p[1] };
    [x, y, w, h]
}
/// La plus petite taille permise, à cette échelle : jamais plus grande que l'écran.
fn taille_min(k: f32, t: &RECT) -> POINT {
    POINT { x: ((720.0 * k) as i32).min(t.right - t.left), y: ((520.0 * k) as i32).min(t.bottom - t.top) }
}
/// Retient la place de la fenêtre et les réglages.
fn garder_la_place(f: HWND) {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let _ = unsafe { GetWindowPlacement(f, &mut p) };
    let avant = PLACE.get();
    avec(|a| {
        let e = avant.filter(|_| a.forme != Forme::Normale).unwrap_or(p).rcNormalPosition;
        a.reglages.fenetre = Some([e.left, e.top, e.right - e.left, e.bottom - e.top]);
        a.garder_maintenant();
    });
}
/// Le cadre de Windows, clair ou sombre comme le thème, et ses coins ronds.
fn habiller(f: HWND) {
    let sombre = BOOL::from(avec(|a| a.teintes.sombre).unwrap_or(true));
    let rond = DWMWCP_ROUND;
    unsafe {
        let _ = DwmSetWindowAttribute(f, DWMWA_USE_IMMERSIVE_DARK_MODE, &sombre as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(f, DWMWA_WINDOW_CORNER_PREFERENCE, &rond as *const _ as _, 4);
    }
}
fn epaisseur(f: HWND) -> i32 {
    unsafe {
        let d = GetDpiForWindow(f);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
fn mots(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}
fn appuyee(v: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(v.0 as i32) < 0 }
}

/// Ce qui doit attendre que l'état soit rendu : Windows répond à ces appels par d'autres messages.
fn finir(f: HWND) {
    while let Some(x) = avec(|a| if a.apres.is_empty() { None } else { Some(a.apres.remove(0)) }).flatten() {
        unsafe {
            match x {
                Apres::Reduire => drop(ShowWindow(f, SW_MINIMIZE)),
                Apres::Agrandir => drop(ShowWindow(f, if IsZoomed(f).as_bool() { SW_RESTORE } else { SW_MAXIMIZE })),
                Apres::Fermer => drop(PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0))),
                Apres::Forme(n) => changer_forme(f, n),
                Apres::Habiller => habiller(f),
                Apres::Ouvrir(page) => {
                    windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(page), None, None, SW_SHOWNORMAL);
                }
                Apres::CollerCle => {
                    let s = presse_papiers(f, crate::soloist::MAX_CLE + 200);
                    avec(|a| a.coller_cle(s));
                }
                Apres::ChoisirArchive => {
                    if let Some(p) = fichiers::choisir_archive(f) {
                        avec(|a| a.archive(p));
                    }
                }
                Apres::ChoisirDossier => {
                    if let Some(d) = fichiers::choisir(f) {
                        avec(|a| {
                            a.reglages.dossier = Some(d);
                            a.garder();
                            a.regarder_fichiers();
                            a.tout();
                        });
                    }
                }
            }
        }
    }
}
fn changer_forme(f: HWND, n: Forme) {
    let Some((avant, k)) = avec(|a| (std::mem::replace(&mut a.forme, n), a.k)) else { return };
    unsafe {
        if avant == Forme::Normale {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(f, &mut p);
            PLACE.set(Some(p));
        }
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST), &mut m);
        let visible = if IsWindowVisible(f).as_bool() { WS_VISIBLE.0 } else { 0 };
        let libre = (WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU).0 | visible;
        match n {
            Forme::Normale => {
                SetWindowLongPtrW(f, GWL_STYLE, (WS_OVERLAPPEDWINDOW.0 | visible) as isize);
                let _ = SetWindowPos(f, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_NOACTIVATE);
                if let Some(p) = PLACE.take() {
                    let _ = SetWindowPlacement(f, &p);
                }
            }
            Forme::Mini => {
                SetWindowLongPtrW(f, GWL_STYLE, libre as isize);
                let (w, h, t) = ((MINI.0 as f32 * k) as i32, (MINI.1 as f32 * k) as i32, m.rcWork);
                let b = (16.0 * k) as i32;
                let _ = SetWindowPos(f, Some(HWND_TOPMOST), t.right - w - b, t.bottom - h - b, w, h, SWP_FRAMECHANGED);
            }
            Forme::Cinema => {
                SetWindowLongPtrW(f, GWL_STYLE, libre as isize);
                let t = m.rcMonitor;
                let _ = SetWindowPos(f, Some(HWND_NOTOPMOST), t.left, t.top, t.right - t.left, t.bottom - t.top, SWP_FRAMECHANGED);
            }
        }
    }
    avec(|a| {
        a.survol = None;
        a.chercher_paroles();
        a.battre();
        a.tout();
    });
}
fn presse_papiers(f: HWND, max: usize) -> String {
    unsafe {
        if OpenClipboard(Some(f)).is_err() {
            return String::new();
        }
        let s = GetClipboardData(13).ok().and_then(|h| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let n = (0..GlobalSize(g) / 2).take_while(|i| *p.add(*i) != 0).count().min(max);
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(g);
            Some(s)
        });
        let _ = CloseClipboard();
        s.unwrap_or_default().replace(['\r', '\n', '\t'], " ")
    }
}

impl Appli {
    fn point(&self, l: LPARAM) -> (f32, f32) {
        let (x, y) = mots(l);
        (x as f32 / self.k, y as f32 / self.k)
    }
    fn bouger(&mut self, x: f32, y: f32) {
        self.souris = (x, y);
        if let Some((g, z)) = self.tenu.clone() {
            return self.glisser(&g, (x - z.x) / z.w, (y - z.y) / z.h, false);
        }
        let ici = self.trouver(x, y).map(|z| (z.geste.clone(), z.r, z.aide));
        if self.survol.as_ref().map(|s| (&s.0, s.1)) == ici.as_ref().map(|s| (&s.0, s.1)) {
            return;
        }
        if self.menu.is_some() || self.aide.take().is_some() {
            self.tout();
        }
        for z in [self.survol.as_ref().map(|s| s.1), ici.as_ref().map(|s| s.1)].into_iter().flatten() {
            self.redire(Some(z.dedans(-8.0)));
        }
        self.minuteur(T_AIDE, if ici.as_ref().is_some_and(|i| !i.2.is_empty()) { 600 } else { 0 });
        self.survol = ici.map(|i| (i.0, i.1));
    }
    pub fn appuyer(&mut self, x: f32, y: f32) -> bool {
        self.souris = (x, y);
        let ici = self.trouver(x, y).map(|z| (z.geste.clone(), z.r));
        let voulu = ici.as_ref().map(|i| i.0.clone()).filter(|g| matches!(g, Geste::Champ | Geste::Cle));
        if self.focus != voulu || self.aide.take().is_some() {
            self.focus = voulu;
            self.tout();
        }
        self.minuteur(T_AIDE, 0);
        let Some((g, z)) = ici else { return false };
        let glisse = matches!(g, Geste::Position | Geste::Volume | Geste::Bande(_) | Geste::Defiler | Geste::DefilerPanneau);
        self.enfonce = Some(g.clone());
        if glisse && !(g == Geste::Position && self.duree() == 0) {
            self.tenu = Some((g.clone(), z));
            self.glisser(&g, (x - z.x) / z.w, (y - z.y) / z.h, false);
            self.tout();
        }
        true
    }
    pub fn relacher(&mut self, x: f32, y: f32) {
        self.souris = (x, y);
        let enfonce = self.enfonce.take();
        if let Some((g, z)) = self.tenu.take() {
            self.glisser(&g, (x - z.x) / z.w, (y - z.y) / z.h, true);
            return self.tout();
        }
        if let Some(g) = self.trouver(x, y).map(|z| z.geste.clone()).filter(|g| Some(g) == enfonce.as_ref()) {
            self.faire(g);
        }
    }
    /// Rend vrai si la touche a servi. `repetee` : elle est restée enfoncée, Windows la répète.
    pub fn clavier(&mut self, v: VIRTUAL_KEY, repetee: bool, f: HWND) -> bool {
        let ctrl = appuyee(VK_CONTROL);
        // Celles qui allument ou éteignent clignoteraient. Défiler, effacer, avancer ou monter le son se répètent.
        const UNE_FOIS: [VIRTUAL_KEY; 8] = [VK_SPACE, VK_RETURN, VK_F11, VK_M, VK_S, VK_R, VK_L, VK_Q];
        if repetee && !matches!(self.focus, Some(Geste::Champ | Geste::Cle)) && UNE_FOIS.contains(&v) {
            return true;
        }
        if ctrl && (v.0 == b'K' as u16 || v.0 == b'F' as u16) {
            if self.forme == Forme::Normale && self.page != Page::Connexion {
                (self.focus, self.champ_tout) = (Some(Geste::Champ), !self.champ.is_empty());
                self.tout();
            }
            return true;
        }
        if v == VK_TAB {
            self.tabuler(appuyee(VK_SHIFT));
            return true;
        }
        if self.focus == Some(Geste::Champ) {
            return self.ecrire_touche(v, ctrl, f);
        }
        if self.focus == Some(Geste::Cle) {
            match v {
                VK_RETURN => self.faire(Geste::Soloist(Pas::Valider)),
                VK_ESCAPE if self.cle.is_empty() => self.focus = None,
                VK_ESCAPE => self.oublier_cle(),
                VK_BACK if ctrl => self.oublier_cle(),
                VK_BACK => drop(self.cle.pop()),
                VIRTUAL_KEY(0x56) if ctrl => self.faire(Geste::Soloist(Pas::Coller)),
                _ => return false,
            }
            self.tout();
            return true;
        }
        let pas = 90.0;
        match v {
            VK_ESCAPE => {
                if self.menu.take().is_some() || self.focus.take().is_some() {
                    self.tout();
                } else if self.forme != Forme::Normale {
                    self.apres.push(Apres::Forme(Forme::Normale));
                }
            }
            VK_RETURN | VK_SPACE if self.focus.is_some() => {
                let g = self.focus.clone().unwrap();
                self.faire(g);
            }
            VK_SPACE => self.lire_ou_pause(),
            VK_LEFT | VK_RIGHT => {
                let plus = v == VK_RIGHT;
                match self.focus {
                    _ if ctrl => if plus { self.suivant() } else { self.precedent() },
                    Some(Geste::Volume) => self.volume(self.reglages.volume + if plus { 0.05 } else { -0.05 }),
                    _ if self.duree() > 0 => self.aller_a((self.position() as i64 + if plus { 5000 } else { -5000 }).max(0) as u32),
                    _ => {}
                }
            }
            VK_UP | VK_DOWN => {
                let haut = v == VK_UP;
                match self.focus {
                    _ if ctrl => self.volume(self.reglages.volume + if haut { 0.05 } else { -0.05 }),
                    Some(Geste::Bande(n)) => {
                        let y = (12.0 - (self.reglages.bandes[n] + if haut { 1.0 } else { -1.0 })) / 24.0;
                        self.glisser(&Geste::Bande(n), 0.0, y, true);
                    }
                    _ => self.defiler(0.0, if haut { -pas } else { pas }),
                }
            }
            VK_PRIOR => self.defiler(0.0, -self.taille.1 * 0.7),
            VK_NEXT => self.defiler(0.0, self.taille.1 * 0.7),
            VK_HOME => self.defiler(0.0, -1e9),
            VK_END => self.defiler(0.0, 1e9),
            VK_BACK => self.faire(Geste::Retour),
            VK_F11 if self.reglages.allume(Module::Cinema) && self.page != Page::Connexion => self.faire(Geste::Forme(Forme::Cinema)),
            _ if ctrl => return false,
            VK_M => self.faire(Geste::Muet),
            VK_S => self.faire(Geste::Hasard),
            VK_R => self.faire(Geste::Repeter),
            VK_L if self.reglages.allume(Module::Paroles) => self.faire(Geste::Montrer(Panneau::Paroles)),
            VK_Q => self.faire(Geste::Montrer(Panneau::File)),
            _ => return false,
        }
        true
    }
    fn tabuler(&mut self, arriere: bool) {
        let v: Vec<&Zone> = self.zones.iter().filter(|z| !matches!(z.geste, Geste::Rien | Geste::Defiler | Geste::DefilerPanneau | Geste::Fermer | Geste::Agrandir | Geste::Reduire)).collect();
        if v.is_empty() {
            return;
        }
        let ici = self.focus.as_ref().and_then(|f| v.iter().position(|z| z.geste == *f));
        let n = match (ici, arriere) {
            (None, false) => 0,
            (None, true) => v.len() - 1,
            (Some(i), false) => (i + 1) % v.len(),
            (Some(i), true) => (i + v.len() - 1) % v.len(),
        };
        self.focus = Some(v[n].geste.clone());
        self.champ_tout = false;
        self.tout();
    }
    fn ecrire_touche(&mut self, v: VIRTUAL_KEY, ctrl: bool, f: HWND) -> bool {
        match v {
            VK_RETURN => {
                self.minuteur(T_CHERCHE, 0);
                self.lancer_recherche();
            }
            VK_ESCAPE => {
                if self.champ.is_empty() { self.focus = None } else { self.champ.clear() }
                self.champ_tout = false;
                self.champ_change();
            }
            VK_BACK => {
                if std::mem::take(&mut self.champ_tout) || ctrl { self.champ.clear() } else { self.champ.pop(); }
                self.champ_change();
            }
            VK_LEFT | VK_RIGHT | VK_END | VK_HOME => {
                self.champ_tout = false;
                self.tout();
            }
            VIRTUAL_KEY(0x41) if ctrl => {
                self.champ_tout = !self.champ.is_empty();
                self.tout();
            }
            VIRTUAL_KEY(0x56) if ctrl => {
                let s = presse_papiers(f, 300);
                self.ecrire(&s);
            }
            _ => return false,
        }
        true
    }
    pub fn ecrire(&mut self, s: &str) {
        if std::mem::take(&mut self.champ_tout) {
            self.champ.clear();
        }
        self.champ.extend(s.chars().filter(|c| !c.is_control()));
        self.champ = self.champ.chars().take(200).collect();
        self.champ_change();
    }
    /// Seulement les signes qu'une clé peut contenir. Sa place est déjà réservée : elle n'est jamais recopiée ailleurs en mémoire.
    pub fn ecrire_cle(&mut self, s: &str) {
        let reste = crate::soloist::MAX_CLE - self.cle.len();
        self.cle.extend(s.bytes().filter(u8::is_ascii_graphic).take(reste));
        self.tout();
    }
    fn coller_cle(&mut self, s: String) {
        self.oublier_cle();
        // Un texte de plusieurs mots n'est pas une clé : autant le dire que d'en garder un morceau.
        if s.trim().contains(' ') || !s.is_ascii() {
            self.souci_soloist = crate::langue::t("Ce qui est copié n'est pas une clé : elle tient en un seul mot, sans espace ni accent.").into();
        } else {
            self.souci_soloist.clear();
            self.ecrire_cle(&s);
        }
        crate::soloist::oublier(&mut s.into_bytes());
        self.focus = Some(Geste::Cle);
        self.tout();
    }
    fn champ_change(&mut self) {
        // La recherche part quand on s'arrête d'écrire, pas à chaque lettre.
        self.minuteur(T_CHERCHE, if self.champ.trim().is_empty() { 0 } else { 350 });
        self.tout();
    }
    pub fn ouvrir_fichier(&mut self, x: &std::path::Path) {
        let t = fichiers::lire(x);
        if self.page == Page::Connexion {
            self.page = Page::Accueil;
        }
        self.jouer_titres("fichier-seul", &t.nom.clone(), vec![t]);
    }
}

extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_NCCALCSIZE if w.0 == 1 => {
                if avec(|a| a.forme).is_some_and(|x| x != Forme::Normale) {
                    return LRESULT(0);
                }
                // Les bords de Windows restent, sauf celui du haut : le bandeau est dessiné ici.
                let p = l.0 as *mut NCCALCSIZE_PARAMS;
                let haut = (*p).rgrc[0].top;
                DefWindowProcW(f, m, w, l);
                (*p).rgrc[0].top = haut + if IsZoomed(f).as_bool() { epaisseur(f) } else { 0 };
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let n = DefWindowProcW(f, m, w, l);
                if n.0 != HTCLIENT as isize {
                    return n;
                }
                let (x, y) = mots(l);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(f, &mut p);
                let entiere = IsZoomed(f).as_bool();
                return LRESULT(avec(|a| {
                    let (x, y) = (p.x as f32 / a.k, p.y as f32 / a.k);
                    if a.forme == Forme::Normale && y < 5.0 && !entiere {
                        return HTTOP;
                    }
                    match a.trouver(x, y).map(|z| &z.geste) {
                        // Windows 11 montre ses dispositions de fenêtres sur ce bouton.
                        Some(Geste::Agrandir) => HTMAXBUTTON,
                        Some(_) => HTCLIENT,
                        None if a.forme == Forme::Mini || (a.forme == Forme::Normale && y < crate::pages::HAUT) => HTCAPTION,
                        None => HTCLIENT,
                    }
                }).unwrap_or(HTCLIENT) as isize);
            }
            WM_NCMOUSEMOVE => {
                let (x, y) = mots(l);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(f, &mut p);
                avec(|a| a.bouger(p.x as f32 / a.k, p.y as f32 / a.k));
                suivre(f, true);
            }
            WM_NCLBUTTONDOWN if w.0 == HTMAXBUTTON as usize => return LRESULT(0),
            WM_NCLBUTTONUP if w.0 == HTMAXBUTTON as usize => {
                avec(|a| a.faire(Geste::Agrandir));
                finir(f);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(f, &mut p);
                avec(|a| {
                    let z = p.rcPaint;
                    if a.cachee || z.right <= z.left || z.bottom <= z.top || a.peindre(z).is_err() {
                        return;
                    }
                    if let Some(t) = &a.toile {
                        t.montrer(dc, z);
                    }
                    a.charger_images();
                    a.minuteur(T_REPOS, 1500);
                });
                let _ = EndPaint(f, &p);
                return LRESULT(0);
            }
            WM_SIZE => {
                let (x, y) = mots(l);
                avec(|a| {
                    if w.0 as u32 != SIZE_MINIMIZED {
                        a.taille = (x as f32 / a.k, y as f32 / a.k);
                        a.grande = w.0 as u32 == SIZE_MAXIMIZED;
                    }
                    a.cacher(w.0 as u32 == SIZE_MINIMIZED);
                    a.tout();
                });
            }
            WM_SHOWWINDOW => {
                avec(|a| a.cacher(w.0 == 0));
            }
            WM_ACTIVATE => {
                avec(|a| {
                    a.active = w.0 & 0xffff != 0;
                    if a.focus.is_some() {
                        a.tout();
                    }
                });
            }
            WM_DPICHANGED => {
                avec(|a| a.k = (w.0 & 0xffff) as f32 / 96.0);
                let p = *(l.0 as *const RECT);
                let _ = SetWindowPos(f, None, p.left, p.top, p.right - p.left, p.bottom - p.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(f) as f32 / 96.0;
                let p = l.0 as *mut MINMAXINFO;
                if avec(|a| a.forme == Forme::Normale).unwrap_or(false) {
                    (*p).ptMinTrackSize = taille_min(k, &place_libre(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST)));
                }
            }
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
                let texte = avec(|a| matches!(a.survol, Some((Geste::Champ | Geste::Cle, _)))).unwrap_or(false);
                if let Ok(c) = LoadCursorW(None, if texte { IDC_IBEAM } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_MOUSEMOVE => {
                avec(|a| {
                    let (x, y) = a.point(l);
                    a.bouger(x, y);
                });
                suivre(f, false);
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
                SUIVIE.set(false);
                avec(|a| if a.tenu.is_none() { a.bouger(-1.0, -1.0) });
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let tient = avec(|a| {
                    let (x, y) = a.point(l);
                    a.appuyer(x, y)
                });
                if tient == Some(true) {
                    SetCapture(f);
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                // D'abord le geste : perdre la capture annule une réglette tenue.
                avec(|a| {
                    let (x, y) = a.point(l);
                    a.relacher(x, y);
                });
                let _ = ReleaseCapture();
                finir(f);
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => {
                avec(|a| if a.tenu.take().is_some() { a.tout() });
            }
            WM_RBUTTONUP => {
                avec(|a| {
                    a.souris = a.point(l);
                    if let Some(geste) = a.menu_sous(a.souris) {
                        a.faire(geste);
                    }
                });
            }
            WM_XBUTTONUP => {
                avec(|a| a.faire(Geste::Retour));
            }
            WM_MOUSEWHEEL => {
                let cran = (w.0 >> 16) as i16 as f32 / 120.0;
                avec(|a| {
                    if matches!(a.survol, Some((Geste::Volume, _))) {
                        a.volume(a.reglages.volume + cran * 0.05);
                    } else {
                        a.defiler(a.souris.0, -cran * 100.0);
                    }
                });
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                let servi = avec(|a| a.clavier(VIRTUAL_KEY(w.0 as u16), l.0 & 1 << 30 != 0, f)).unwrap_or(false);
                finir(f);
                if servi {
                    return LRESULT(0);
                }
            }
            WM_SYSKEYDOWN if w.0 as u16 == VK_LEFT.0 => {
                avec(|a| a.faire(Geste::Retour));
                return LRESULT(0);
            }
            WM_CHAR => {
                let c = w.0 as u16;
                let s = match c {
                    0xD800..=0xDBFF => {
                        MOITIE.set(c);
                        String::new()
                    }
                    0xDC00..=0xDFFF => String::from_utf16_lossy(&[MOITIE.replace(0), c]),
                    0x20.. if c != 0x7f => String::from_utf16_lossy(&[c]),
                    _ => String::new(),
                };
                if !s.is_empty() {
                    avec(|a| match a.focus {
                        Some(Geste::Champ) => a.ecrire(&s),
                        Some(Geste::Cle) => a.ecrire_cle(&s),
                        _ => {}
                    });
                }
                return LRESULT(0);
            }
            // Quand le module des touches multimédia est allumé, elles arrivent par Windows, pas par ici.
            WM_APPCOMMAND => {
                let g = match (l.0 >> 16) as u32 & 0xfff {
                    11 => Some(Geste::Suivant),
                    12 => Some(Geste::Precedent),
                    14 => Some(Geste::Lire),
                    46 => Some(Geste::Reprise),
                    47 => Some(Geste::Pause),
                    _ => None,
                };
                if let (Some(g), Some(true)) = (g, avec(|a| a.touches.is_none())) {
                    avec(|a| a.faire(g));
                    return LRESULT(1);
                }
            }
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == 1 && c.cbData < 70_000 && !c.lpData.is_null() {
                    let p = PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2)));
                    if fichiers::est_musique(&p) && p.is_file() {
                        avec(|a| a.ouvrir_fichier(&p));
                    }
                }
                return LRESULT(1);
            }
            M_NOUVELLE => {
                while let Some(n) = NOUVELLES.with(|n| n.borrow().as_ref().and_then(|n| n.try_recv().ok())) {
                    avec(|a| a.recevoir(n));
                }
                finir(f);
                return LRESULT(0);
            }
            WM_TIMER => {
                // Sur un autre bureau virtuel, Windows voile la fenêtre : rien n'est repeint.
                let mut voilee = 0u32;
                if w.0 == T_SECONDE {
                    let _ = DwmGetWindowAttribute(f, DWMWA_CLOAKED, &mut voilee as *mut _ as _, 4);
                }
                if voilee != 0 { avec(|a| a.battre()) } else { avec(|a| a.minuterie(w.0)) };
                finir(f);
                return LRESULT(0);
            }
            // Le PC se met en veille : au réveil, la musique attend qu'on la relance, là où elle en était.
            WM_POWERBROADCAST => {
                if w.0 as u32 == PBT_APMSUSPEND {
                    avec(|a| a.en_pause());
                }
                return LRESULT(1);
            }
            // Windows se ferme : le programme sera arrêté dès cette réponse.
            WM_ENDSESSION => {
                if w.0 != 0 {
                    garder_la_place(f);
                    avec(|a| a.fermer());
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                garder_la_place(f);
                avec(|a| a.se_taire());
                let _ = DestroyWindow(f);
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(f, m, w, l)
    }
}
fn suivre(f: HWND, cadre: bool) {
    if !SUIVIE.replace(true) {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: if cadre { TME_LEAVE | TME_NONCLIENT } else { TME_LEAVE }, hwndTrack: f, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut t) };
    }
}
/// Une page de la taille voulue, sans fenêtre : pour les photos des essais.
pub fn photographier(a: &mut Appli, w: f32, h: f32) -> Option<crate::toile::Image> {
    a.taille = (w, h);
    let (pw, ph) = ((w * a.k) as i32, (h * a.k) as i32);
    for _ in 0..4 {
        a.peindre(RECT { left: 0, top: 0, right: pw, bottom: ph }).ok()?;
        if !a.charger_images() {
            break;
        }
    }
    a.toile.as_ref().and_then(|t| t.copie(pw, ph))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn toujours_dans_l_ecran() {
        let t = |w, h| RECT { left: 0, top: 0, right: w, bottom: h };
        let m = |k, w, h| { let p = taille_min(k, &t(w, h)); (p.x, p.y) };
        assert_eq!(m(1.0, 1920, 1032), (720, 520));
        assert_eq!(m(1.5, 1366, 696), (1080, 696), "1366 × 768 à 150 %");
        assert_eq!(m(2.0, 1920, 984), (1440, 984), "1080p à 200 %");
        assert_eq!(tenir([100, 50, 1180, 760], &t(1920, 1032)), [100, 50, 1180, 760]);
        assert_eq!(tenir([1500, 50, 1180, 760], &t(1920, 1032)), [1500, 50, 1180, 760], "à moitié dehors : la personne l'a voulu");
        assert_eq!(tenir([-300, 90, 2360, 1520], &t(1920, 1032)), [0, 0, 1920, 1032]);
    }
}
