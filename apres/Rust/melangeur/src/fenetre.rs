//! L'icône, la fenêtre et ses messages. Ne parle jamais à un appareil pendant que le panneau est ouvert : c'est le travail de `fil`.
use crate::audio::*;
use crate::fil::*;
use crate::langue::{t, tf};
use crate::modele::*;
use crate::panneau::*;
use crate::toile::*;
use std::cell::RefCell;
use std::sync::atomic::Ordering::SeqCst;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback};
use windows::Win32::Media::Audio::IMMNotificationClient;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASSE: PCWSTR = w!("Monorxc.Melangeur");
const M_ICONE: u32 = WM_APP + 1;
const M_VOLUME: u32 = WM_APP + 2;
const M_APPAREILS: u32 = WM_APP + 3;
/// Le fil du son a du nouveau.
const M_SON: u32 = WM_APP + 4;
/// Pour les essais : la hauteur de la ligne d'un programme (son numéro ; 0 : le volume général ; -1 : « Tout afficher »).
const M_OU: u32 = WM_APP + 9;
const T_MENAGE: usize = 2;
const T_APPAREILS: usize = 3;
const PAS: f32 = 0.02;
/// Entrée ou Espace sur l'icône.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

/// Ce qui n'existe que panneau ouvert.
struct Ouvert {
    fil: Fil,
    vue: Vue,
    generation: u32,
    /// La liste a changé sous nos pieds : la ranger avant de redessiner.
    a_ranger: bool,
    /// La vue vient de changer : la montrer depuis le haut.
    du_haut: bool,
    panneau: Panneau,
    toile: Toile,
    mains: Mains,
    /// Les lignes à redessiner. Le dessin attend que Windows le demande : dix mouvements de souris n'en font qu'un.
    sales: Vec<Cible>,
    tout_sale: bool,
    image: Instant,
    /// Dernier mouvement dans le panneau, et où : une ligne nouvelle attend que la souris soit calme.
    bouge: Option<Instant>,
    souris: (i32, i32),
    menu: bool,
    /// Le dernier menu de sortie fermé, et quand.
    menu_ferme: Option<(Cible, u32)>,
    ancre: POINT,
    /// Le panneau est posé sur le bas de l'écran : il grandit vers le haut.
    en_bas: bool,
    /// Le haut de la fenêtre à l'écran.
    haut: i32,
}

struct Appli {
    f: HWND,
    fabrique: Fabrique,
    son: Son,
    volume: Option<(IAudioEndpointVolume, String)>,
    rappel_volume: IAudioEndpointVolumeCallback,
    ouvert: Option<Ouvert>,
    /// Le fil d'un panneau qu'on vient de fermer : il envoie peut-être encore le dernier réglage.
    dernier: Option<JoinHandle<()>>,
    souvenirs: Vec<Souvenir>,
    ferme_a: u64,
    icone: (HICON, usize),
    /// Ce que dit déjà l'icône.
    icone_dit: Option<(i32, bool, String)>,
    molette: bool,
    reste: i32,
    barre_creee: u32,
}

thread_local!(static APPLI: RefCell<Option<Appli>> = const { RefCell::new(None) });

/// Windows peut nous rappeler pendant qu'on lui parle : dans ce cas on passe son tour.
fn avec<R>(f: impl FnOnce(&mut Appli) -> R) -> Option<R> {
    APPLI.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

fn reglage(cle: PCWSTR, nom: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, cle, nom, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
const THEME: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

fn couleurs() -> Couleurs {
    let a = reglage(w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor")).unwrap_or(0xFFD47800);
    Couleurs::new(reglage(THEME, w!("AppsUseLightTheme")) == Some(1), (a & 255) << 16 | a & 0xFF00 | a >> 16 & 255)
}

impl Appli {
    fn lier_volume(&mut self) {
        if let Some((v, _)) = self.volume.take() {
            let _ = unsafe { v.UnregisterControlChangeNotify(&self.rappel_volume) };
        }
        self.volume = self.son.volume_defaut();
        if let Some((v, _)) = &self.volume {
            let _ = unsafe { v.RegisterControlChangeNotify(&self.rappel_volume) };
        }
    }

    fn etat(&self) -> Option<(f32, bool, String)> {
        // Panneau ouvert, on le sait déjà : inutile de déranger l'appareil.
        if let Some(o) = &self.ouvert {
            if let Some(x) = o.fil.partage.lire().appareils.first().filter(|x| !x.entree) {
                return Some((x.vol, x.muet, x.nom.clone()));
            }
        }
        let (v, n) = self.volume.as_ref()?;
        unsafe { Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool(), n.clone())) }
    }

    fn fiche(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.f, uID: 1, ..Default::default() }
    }

    fn montrer_icone(&mut self, nouvelle: bool) {
        let etat = self.etat();
        let dit = etat.as_ref().map(|(v, m, n)| ((v * 100.0).round() as i32, *m, n.clone()));
        self.icone_dit = dit;
        let (crans_, texte) = match &etat {
            Some((v, m, n)) => (if *m || *v < 0.005 { 0 } else { crans(*v) }, if *m { tf("%1 : son coupé", &[n]) } else { tf("%1 : %2 %", &[n, &((v * 100.0).round() as i32).to_string()]) }),
            None => (0, t("Aucune sortie audio").into()),
        };
        let mut d = self.fiche();
        if nouvelle || self.icone.1 != crans_ {
            let avant = self.icone.0;
            self.icone = (image_plateau(crans_), crans_);
            if !avant.is_invalid() {
                let _ = unsafe { DestroyIcon(avant) };
            }
        }
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = M_ICONE;
        d.hIcon = self.icone.0;
        for (i, u) in texte.encode_utf16().take(127).enumerate() {
            d.szTip[i] = u;
        }
        unsafe {
            if nouvelle {
                let _ = Shell_NotifyIconW(NIM_DELETE, &d);
                let _ = Shell_NotifyIconW(NIM_ADD, &d);
                d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
            } else {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
            }
        }
    }

    /// Remet l'icône à jour si le volume général n'est plus celui qu'elle dit. Prévenir la barre des tâches coûte cher : jamais pendant qu'on glisse.
    fn suivre_icone(&mut self) {
        let Some(o) = &self.ouvert else { return };
        if o.mains.tenu.is_none() {
            let autre = o.fil.partage.lire().appareils.first().is_some_and(|x| !x.entree && self.icone_dit.as_ref().is_none_or(|d| d.0 != (x.vol * 100.0).round() as i32 || d.1 != x.muet || d.2 != x.nom));
            if autre {
                self.montrer_icone(false);
            }
        }
    }

    fn place_icone(&self) -> Option<RECT> {
        let n = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: self.f, uID: 1, ..Default::default() };
        unsafe { Shell_NotifyIconGetRect(&n).ok() }
    }

    fn molette_icone(&mut self, oui: bool) {
        if self.molette != oui {
            self.molette = oui;
            let r = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if oui { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if oui { self.f } else { HWND::default() } };
            let _ = unsafe { RegisterRawInputDevices(&[r], size_of::<RAWINPUTDEVICE>() as u32) };
        }
    }

    /// Le premier appareil du panneau est la sortie du PC, sauf quand il n'y en a aucune : c'est alors le micro, et l'icône ne le touche pas.
    fn volume_general(&mut self, d: f32) {
        if let Some(o) = &mut self.ouvert {
            if o.a_une_sortie() {
                o.bouger(Cible::Appareil(0), d);
            }
            return;
        }
        if let Some((v, m, _)) = self.etat() {
            let g = &self.volume.as_ref().unwrap().0;
            unsafe {
                let _ = g.SetMasterVolumeLevelScalar((v + d).clamp(0.0, 1.0), std::ptr::null());
                if m && d > 0.0 {
                    let _ = g.SetMute(false, std::ptr::null());
                }
            }
        }
    }

    fn couper_general(&mut self) {
        if let Some(o) = &mut self.ouvert {
            if o.a_une_sortie() {
                o.basculer_son(Cible::Appareil(0));
            }
            return;
        }
        if let Some((_, m, _)) = self.etat() {
            let _ = unsafe { self.volume.as_ref().unwrap().0.SetMute(!m, std::ptr::null()) };
        }
    }
}

impl Ouvert {
    fn a_une_sortie(&self) -> bool {
        self.fil.partage.lire().appareils.first().is_some_and(|x| !x.entree)
    }
    fn preparer(son: Fabrique, souvenirs: Vec<Souvenir>, ancre: POINT, couleurs: Couleurs, prevenir: impl Fn() + Send + 'static) -> Option<(Ouvert, RECT)> {
        unsafe {
            let m = MonitorFromPoint(ancre, MONITOR_DEFAULTTONEAREST);
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let panneau = Panneau::new(x as f32 / 96.0, couleurs);
            let fil = Fil::lancer(son, panneau.cote_icone(), souvenirs, prevenir);
            fil.attendre(Duration::from_secs(3));
            let mut o = Ouvert {
                fil,
                vue: Vue::default(),
                generation: 0,
                a_ranger: false,
                du_haut: true,
                panneau,
                toile: Toile::new(1, 1)?,
                mains: Mains::default(),
                sales: vec![],
                tout_sale: true,
                image: Instant::now(),
                bouge: None,
                souris: (-1, -1),
                menu: false,
                menu_ferme: None,
                ancre,
                en_bas: true,
                haut: 0,
            };
            let p = o.fil.partage.clone();
            o.synchroniser(&mut p.lire());
            let r = o.ranger();
            Some((o, r))
        }
    }

    /// Après un appareil branché ou parti, les anciens numéros de ligne ne valent plus rien. À appeler avant de s'en servir ;
    /// tant que `a_ranger` est vrai, ce qui est sous la souris date d'avant : ne rien régler.
    fn synchroniser(&mut self, e: &mut Etat) {
        if e.generation != self.generation {
            self.generation = e.generation;
            self.vue.refaire(&e.appareils);
            self.vue.marquer(&mut e.appareils);
            self.mains = Mains::default();
            self.a_ranger = true;
        }
    }

    /// Place les lignes et refait la toile. La ligne sous la souris (sinon la première) reste où elle était à l'écran, si c'est possible.
    fn ranger(&mut self) -> RECT {
        let p = self.fil.partage.clone();
        let mut e = p.lire();
        self.synchroniser(&mut e);
        let temoin = self.mains.survol.map(|s| s.0).filter(|c| *c != Cible::Pied).or(self.mains.clavier).or_else(|| self.panneau.premiere());
        let avant = temoin.and_then(|c| self.panneau.repere(c));
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(self.ancre, MONITOR_DEFAULTTONEAREST), &mut i) };
        self.en_bas = self.ancre.y > (i.rcMonitor.top + i.rcMonitor.bottom) / 2;
        let r = placer(&mut self.panneau, &e.appareils, &self.vue, &i, self.ancre, self.en_bas);
        if std::mem::take(&mut self.du_haut) {
            self.panneau.defiler(i32::MIN / 2);
        } else if let (Some(avant), Some(ici)) = (avant, temoin.and_then(|c| self.panneau.repere(c))) {
            let glisse = ((r.top - self.haut) as f32 / self.panneau.ech).round() as i32;
            self.panneau.defiler(ici + glisse - avant);
        }
        self.haut = r.top;
        if (self.toile.l, self.toile.h) != (r.right - r.left, r.bottom - r.top) {
            if let Some(t) = Toile::new(r.right - r.left, r.bottom - r.top) {
                self.toile = t;
            }
        }
        (self.a_ranger, self.tout_sale) = (false, true);
        r
    }

    fn salir(&mut self, c: Cible) {
        if !self.sales.contains(&c) {
            self.sales.push(c);
        }
    }

    /// Met la toile à jour : les lignes salies, ou tout.
    fn dessiner(&mut self) {
        let p = self.fil.partage.clone();
        let mut e = p.lire();
        self.synchroniser(&mut e);
        if self.a_ranger {
            // M_SON est en route et rangera d'abord ; d'ici là, l'ancienne image reste.
            return;
        }
        let sales = std::mem::take(&mut self.sales);
        if std::mem::take(&mut self.tout_sale) {
            self.panneau.dessiner(&mut self.toile, &e.appareils, &self.vue, &self.mains, None);
        } else {
            for c in sales {
                self.panneau.dessiner(&mut self.toile, &e.appareils, &self.vue, &self.mains, Some(c));
            }
        }
    }

    /// Les nouvelles du fil du son. Vrai s'il faut refaire la fenêtre.
    fn apprendre(&mut self) -> bool {
        let p = self.fil.partage.clone();
        p.dit.store(false, SeqCst);
        let mut e = p.lire();
        self.synchroniser(&mut e);
        if self.vue.tout != e.tout && (e.tout_pret || !e.tout) {
            self.vue.tout = e.tout;
            self.vue.refaire(&e.appareils);
            self.vue.marquer(&mut e.appareils);
            let clavier = self.mains.clavier.filter(|c| *c == Cible::Pied);
            self.mains = Mains { clavier, ..Mains::default() };
            (self.a_ranger, self.du_haut) = (true, true);
        }
        let mut v = self.vue.clone();
        if v.completer(&e.appareils, self.en_bas) {
            // Rien ne bouge sous la main : la nouvelle ligne attend que la souris soit au repos.
            if self.mains.tenu.is_none() && !self.mains.barre && !self.menu && self.bouge.is_none_or(|b| b.elapsed().as_millis() > 800) {
                self.vue = v;
                self.vue.marquer(&mut e.appareils);
                self.a_ranger = true;
            } else {
                e.redire = true;
            }
        }
        for (i, x) in e.appareils.iter_mut().enumerate() {
            if std::mem::take(&mut x.sale) {
                self.salir(Cible::Appareil(i));
            }
            for (j, y) in x.apps.iter_mut().enumerate() {
                if std::mem::take(&mut y.sale) {
                    if let Some(r) = self.vue.blocs.iter().flat_map(|b| &b.1).find(|r| r.membres.contains(&(i, j))) {
                        self.salir(Cible::App(r.membres[0].0, r.membres[0].1));
                    }
                }
            }
        }
        self.a_ranger
    }

    /// Le volume et la coupure d'une ligne ; rien si son programme s'est fermé.
    fn lire(&mut self, c: Cible) -> Option<(f32, bool)> {
        let p = self.fil.partage.clone();
        let mut e = p.lire();
        self.synchroniser(&mut e);
        if self.a_ranger {
            return None;
        }
        match c {
            Cible::Appareil(i) => e.appareils.get(i).map(|a| (a.vol, a.muet)),
            Cible::App(i, j) => {
                let r = self.vue.rang((i, j))?;
                r.membres.iter().any(|(i, j)| e.appareils[*i].apps[*j].la).then(|| (e.appareils[i].apps[j].vol, e.appareils[i].apps[j].muet))
            }
            Cible::Pied => None,
        }
    }
    /// Note le réglage et le montre ; le fil du son l'envoie.
    fn changer(&mut self, c: Cible, vol: Option<f32>, muet: Option<bool>) {
        let p = self.fil.partage.clone();
        let mut e = p.lire();
        self.synchroniser(&mut e);
        if self.a_ranger {
            return;
        }
        let noter = |v: &mut f32, m: &mut bool, o: &mut Ordre| {
            if let Some(x) = vol {
                (*v, o.vol) = (x, Some(x));
            }
            if let Some(x) = muet {
                (*m, o.muet) = (x, Some(x));
            }
            o.quand = Some(Instant::now());
        };
        match c {
            Cible::Appareil(i) => {
                if let Some(x) = e.appareils.get_mut(i) {
                    noter(&mut x.vol, &mut x.muet, &mut x.ordre);
                }
            }
            Cible::App(i, j) => {
                for (i, j) in self.vue.rang((i, j)).map_or(vec![], |r| r.membres.clone()) {
                    let y = &mut e.appareils[i].apps[j];
                    noter(&mut y.vol, &mut y.muet, &mut y.ordre);
                    y.coupe = y.eteint();
                }
            }
            Cible::Pied => {}
        }
        drop(e);
        p.regler();
        self.salir(c);
    }
    fn regler(&mut self, c: Cible, v: f32) {
        if let Some((_, muet)) = self.lire(c) {
            self.changer(c, Some(v.clamp(0.0, 1.0)), (muet && v > 0.0).then_some(false));
        }
    }
    fn basculer_son(&mut self, c: Cible) {
        if let Some((_, muet)) = self.lire(c) {
            self.changer(c, None, Some(!muet));
        }
    }
    fn bouger(&mut self, c: Cible, d: f32) {
        if let Some((v, _)) = self.lire(c) {
            self.regler(c, (((v + d) * 100.0).round() / 100.0).clamp(0.0, 1.0));
        }
    }
    /// « Tout afficher », et retour. Les noms et les images qui manquent arrivent par M_SON.
    fn basculer_tout(&mut self) {
        let p = self.fil.partage.clone();
        let mut e = p.lire();
        (e.tout, e.tout_pret, e.redire) = (!e.tout, false, true);
        drop(e);
        p.reveiller();
    }
}

/// Range les lignes et donne la place de la fenêtre : au-dessus de l'icône, sans sortir de l'écran.
fn placer(p: &mut Panneau, a: &[Appareil], vue: &Vue, i: &MONITORINFO, ancre: POINT, en_bas: bool) -> RECT {
    let marge = (12.0 * p.ech) as i32;
    let w = i.rcWork;
    p.ranger(a, vue, w.bottom - w.top - 2 * marge);
    let (l, h) = ((LARGEUR as f32 * p.ech).round() as i32, ((p.hauteur as f32 * p.ech).round() as i32).min(w.bottom - w.top - 2 * marge));
    let x = (ancre.x - l / 2).clamp(w.left + marge, (w.right - marge - l).max(w.left + marge));
    let ecart = (30.0 * p.ech) as i32;
    let y = if en_bas { (w.bottom - marge).min(ancre.y - ecart) - h } else { (w.top + marge).max(ancre.y + ecart) };
    let y = y.clamp(w.top + marge, (w.bottom - marge - h).max(w.top + marge));
    RECT { left: x, top: y, right: x + l, bottom: y + h }
}

fn image_plateau(crans_: usize) -> HICON {
    unsafe {
        let cote = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem());
        let clair = reglage(THEME, w!("SystemUsesLightTheme")) == Some(1);
        let code = ['\u{E74F}', '\u{E993}', '\u{E994}', '\u{E995}'][crans_.min(3)];
        let Some(i) = signe(code, cote, if clair { 0 } else { 0xFFFFFF }) else { return HICON::default() };
        // CreateIcon attend des couleurs simples : elles sont toutes blanches (ou noires), seule la transparence compte.
        let couleur = CreateBitmap(cote, cote, 1, 32, Some(i.px.as_ptr() as _));
        let vide = vec![0u8; (((cote + 15) / 16) * 2 * cote) as usize];
        let masque = CreateBitmap(cote, cote, 1, 1, Some(vide.as_ptr() as _));
        let h = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: masque, hbmColor: couleur }).unwrap_or_default();
        let _ = DeleteObject(couleur.into());
        let _ = DeleteObject(masque.into());
        h
    }
}

// ---- Ouvrir, fermer

fn basculer(f: HWND) {
    let Some(fait) = avec(|a| {
        if a.ouvert.is_some() {
            return None;
        }
        // Cliquer sur l'icône ferme d'abord le panneau, parce qu'il perd la main : ce clic-là ne doit pas le rouvrir.
        if unsafe { GetTickCount64() } - a.ferme_a < 300 {
            return Some(None);
        }
        let mut souris = POINT::default();
        let _ = unsafe { GetCursorPos(&mut souris) };
        let but = f.0 as isize;
        let prevenir = move || {
            let _ = unsafe { PostMessageW(Some(HWND(but as _)), M_SON, WPARAM(0), LPARAM(0)) };
        };
        let (o, r) = Ouvert::preparer(a.fabrique, std::mem::take(&mut a.souvenirs), souris, couleurs(), prevenir)?;
        a.ouvert = Some(o);
        a.ouvert.as_mut().unwrap().dessiner();
        Some(Some(r))
    }) else {
        return;
    };
    match fait {
        None => fermer(f),
        Some(None) => {}
        Some(Some(r)) => unsafe {
            let _ = KillTimer(Some(f), T_MENAGE);
            let _ = SetWindowPos(f, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(f);
            let _ = InvalidateRect(Some(f), None, false);
        },
    }
}

fn fermer(f: HWND) {
    unsafe {
        let _ = ShowWindow(f, SW_HIDE);
        avec(|a| {
            if let Some(o) = &mut a.ouvert {
                o.mains.tenu = None;
            }
            a.suivre_icone();
            if let Some(o) = a.ouvert.take() {
                a.ferme_a = GetTickCount64();
                a.souvenirs = retenir(std::mem::take(&mut a.souvenirs), &o.fil.partage.lire().appareils);
                a.dernier = o.fil.finir();
            }
        });
        SetTimer(Some(f), T_MENAGE, 1500, None);
    }
}

/// Refait la fenêtre après un changement d'appareils ou de lignes.
fn retailler(f: HWND) {
    if let Some(Some(r)) = avec(|a| a.ouvert.as_mut().map(Ouvert::ranger)) {
        unsafe {
            let _ = SetWindowPos(f, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS);
            let _ = InvalidateRect(Some(f), None, false);
            let _ = UpdateWindow(f);
        }
    }
}

/// Demande à Windows de repeindre ce qui a changé. `vite` : sans attendre que la souris s'arrête. Windows ne peint une fenêtre que
/// quand aucun mouvement n'attend ; avec une souris rapide, il en attend toujours un, et l'image resterait figée.
fn redessiner(f: HWND, vite: bool) {
    let presse = avec(|a| {
        let o = a.ouvert.as_mut()?;
        if o.tout_sale {
            let _ = unsafe { InvalidateRect(Some(f), None, false) };
        }
        for c in &o.sales {
            if let Some(r) = o.panneau.bande(*c) {
                let _ = unsafe { InvalidateRect(Some(f), Some(&r), false) };
            }
        }
        Some(vite && o.image.elapsed() > Duration::from_millis(2))
    });
    if presse.flatten() == Some(true) {
        let _ = unsafe { UpdateWindow(f) };
    }
}

// ---- Le menu du clic droit

const CLE_DEMARRAGE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NOM_DEMARRAGE: PCWSTR = w!("Melangeur");

fn demarrage() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, CLE_DEMARRAGE, NOM_DEMARRAGE, RRF_RT_REG_SZ, None, None, None).is_ok() }
}
fn changer_demarrage() {
    unsafe {
        if demarrage() {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, CLE_DEMARRAGE, NOM_DEMARRAGE);
        } else if let Ok(p) = std::env::current_exe() {
            let t: Vec<u16> = format!("\"{}\"\0", p.display()).encode_utf16().collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, CLE_DEMARRAGE, NOM_DEMARRAGE, REG_SZ.0, Some(t.as_ptr() as _), (t.len() * 2) as u32);
        }
    }
}

fn menu(f: HWND) {
    let Some((sorties, entrees)) = avec(|a| (a.son.noms(false), a.son.noms(true))) else { return };
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let ajouter = |id: usize, t: &str, o: MENU_ITEM_FLAGS| {
            let _ = AppendMenuW(m, MF_STRING | o, id, &HSTRING::from(t.replace('&', "&&")));
        };
        let separer = || {
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        };
        for (titre, base, v) in [(t("Sortie du son"), 100, &sorties), (t("Micro"), 200, &entrees)] {
            if !v.is_empty() {
                ajouter(0, titre, MF_GRAYED);
                for (n, (_, nom, choisi)) in v.iter().take(99).enumerate() {
                    ajouter(base + n, nom, if *choisi { MF_CHECKED } else { MF_UNCHECKED });
                }
                separer();
            }
        }
        ajouter(1, t("Choisir la sortie de chaque application…"), MF_UNCHECKED);
        ajouter(5, t("Fenêtre « Son » (lecture, enregistrement)…"), MF_UNCHECKED);
        ajouter(2, t("Paramètres du son…"), MF_UNCHECKED);
        separer();
        ajouter(3, t("Lancer au démarrage de Windows"), if demarrage() { MF_CHECKED } else { MF_UNCHECKED });
        ajouter(4, t("Quitter"), MF_UNCHECKED);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(f);
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, None, f, None).0 as usize;
        let _ = DestroyMenu(m);
        let ouvrir = |u: PCWSTR| {
            ShellExecuteW(None, w!("open"), u, None, None, SW_SHOWNORMAL);
        };
        match n {
            1 => ouvrir(w!("ms-settings:apps-volume")),
            2 => ouvrir(w!("ms-settings:sound")),
            5 => fenetre_son(),
            3 => changer_demarrage(),
            4 => {
                let _ = DestroyWindow(f);
            }
            100..=198 => choisir(&sorties[n - 100].0),
            200..=298 => choisir(&entrees[n - 200].0),
            _ => {}
        }
        SetTimer(Some(f), T_MENAGE, 1500, None);
    }
}

/// L'ancienne fenêtre « Son » de Windows, onglet Lecture : la seule qui montre aussi les appareils désactivés.
fn fenetre_son() {
    unsafe {
        ShellExecuteW(None, w!("open"), w!("rundll32.exe"), w!("shell32.dll,Control_RunDLL mmsys.cpl,,0"), None, SW_SHOWNORMAL);
    }
}

/// Le bouton de droite d'une ligne.
fn bouton_droite(f: HWND, c: Cible) {
    match c {
        Cible::Appareil(0) => {
            // Ouvrir d'abord : tant que le panneau a la main, Windows laisse la fenêtre passer devant.
            fenetre_son();
            fermer(f);
        }
        Cible::Appareil(_) => {}
        Cible::Pied => {
            avec(|a| a.ouvert.as_mut().map(Ouvert::basculer_tout));
        }
        Cible::App(..) => menu_sortie(f, c),
    }
}

/// La sortie et le micro d'une seule application, comme dans le mélangeur de Windows.
fn menu_sortie(f: HWND, c: Cible) {
    let Cible::App(i, j) = c else { return };
    let Some(Some((nom, pids, place, listes))) = avec(|a| {
        let o = a.ouvert.as_mut()?;
        let p = o.fil.partage.clone();
        let mut e = p.lire();
        o.synchroniser(&mut e);
        if o.a_ranger {
            return None;
        }
        let place = o.panneau.bouton(c)?;
        let membres = &o.vue.rang((i, j))?.membres;
        // Fermé : ses anciens numéros sont peut-être ceux d'un autre programme.
        let mut pids: Vec<u32> = membres.iter().map(|(i, j)| &e.appareils[*i].apps[*j]).filter(|y| y.la).flat_map(|y| y.pids.clone()).collect();
        pids.sort_unstable();
        pids.dedup();
        if pids.is_empty() {
            return None;
        }
        let nom = e.appareils[i].apps[j].nom.clone();
        drop(e);
        (o.mains.tenu, o.mains.survol, o.menu) = (None, Some((c, Partie::Droite)), true);
        o.salir(c);
        let routes = Routes::new();
        let listes = [false, true].map(|e| (a.son.noms(e), pids.iter().find_map(|p| routes.lire(*p, e))));
        Some((nom, pids, place, listes))
    }) else {
        return;
    };
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let ajouter = |id: usize, t: &str, o: MENU_ITEM_FLAGS| {
            let _ = AppendMenuW(m, MF_STRING | o, id, &HSTRING::from(t.replace('&', "&&")));
        };
        for (e, (v, choix)) in listes.iter().enumerate() {
            if v.is_empty() {
                continue;
            }
            if e == 1 && !listes[0].0.is_empty() {
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
            }
            let base = 100 * (e + 1);
            let coche = |oui: bool| if oui { MF_CHECKED } else { MF_UNCHECKED };
            ajouter(0, &if e == 0 { tf("Sortie du son : %1", &[&nom]) } else { tf("Micro : %1", &[&nom]) }, MF_GRAYED);
            let defaut = v.iter().find(|x| x.2).map_or(t("aucun"), |x| court(&x.1));
            ajouter(base, &tf("Par défaut (%1)", &[defaut]), coche(choix.is_none()));
            for (n, (_, nom, _)) in v.iter().take(98).enumerate() {
                ajouter(base + 1 + n, nom, coche(choix.as_ref().is_some_and(|c| c.eq_ignore_ascii_case(&v[n].0))));
            }
            if choix.as_ref().is_some_and(|c| !v.iter().any(|x| x.0.eq_ignore_ascii_case(c))) {
                ajouter(0, t("Appareil choisi, débranché"), MF_GRAYED | MF_CHECKED);
            }
        }
        // À gauche du bouton et vers le bas. S'il manque de la place, Windows retournerait le menu vers le haut :
        // on le remonte juste assez. Une ligne de menu fait 22 points, un trait 9, le bord 6, et on garde un peu de marge.
        let mut p = POINT { x: place.left, y: place.top };
        let _ = ClientToScreen(f, &mut p);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut i);
        let traits = listes.iter().all(|l| !l.0.is_empty()) as i32;
        let lignes = GetMenuItemCount(Some(m)) - traits;
        let haut = ((lignes * 23 + traits * 9 + 6) as f32 * GetDpiForWindow(f) as f32 / 96.0).ceil() as i32;
        p.y = p.y.min(i.rcWork.bottom - haut).max(i.rcWork.top);
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_RIGHTALIGN, p.x, p.y, None, f, None).0 as usize;
        let _ = DestroyMenu(m);
        if n >= 100 {
            let (e, k) = (n / 100 - 1, n % 100);
            let id = k.checked_sub(1).map(|k| listes[e].0[k].0.as_str());
            let bon = Routes::new().ecrire(&pids, e == 1, id);
            avec(|a| {
                let p = &a.ouvert.as_ref()?.fil.partage;
                p.lire().routes = true;
                p.reveiller();
                Some(())
            });
            if !bon {
                let _ = MessageBeep(MB_ICONWARNING);
            }
        }
        avec(|a| {
            let o = a.ouvert.as_mut()?;
            (o.mains.survol, o.menu, o.menu_ferme, o.bouge) = (None, false, Some((c, GetTickCount64() as u32)), Some(Instant::now()));
            o.salir(c);
            Some(())
        });
        redessiner(f, false);
    }
}

/// Les menus de Windows suivent le thème sombre par une fonction sans nom de uxtheme (n° 135).
fn menus_sombres() {
    unsafe {
        if let Ok(u) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) {
            if let Some(g) = GetProcAddress(u, PCSTR(135 as _)) {
                let g: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(g);
                g(1);
            }
        }
    }
}

// ---- Les messages de Windows

fn point(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

unsafe extern "system" fn messages(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        M_ICONE => {
            match l.0 as u32 & 0xFFFF {
                NIN_SELECT | NIN_KEYSELECT => basculer(f),
                WM_CONTEXTMENU => {
                    fermer(f);
                    menu(f);
                }
                WM_MBUTTONUP => {
                    avec(Appli::couper_general);
                }
                WM_MOUSEMOVE => {
                    avec(|a| a.molette_icone(true));
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_INPUT => {
            let (mut r, mut n) = (RAWINPUT::default(), size_of::<RAWINPUT>() as u32);
            if GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) != u32::MAX && r.header.dwType == RIM_TYPEMOUSE.0 {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let b = r.data.mouse.Anonymous.Anonymous;
                avec(|a| match a.place_icone() {
                    Some(i) if PtInRect(&i, p).as_bool() => {
                        if b.usButtonFlags as u32 & RI_MOUSE_WHEEL != 0 {
                            a.volume_general(b.usButtonData as i16 as f32 / 120.0 * PAS);
                        }
                    }
                    _ => a.molette_icone(false),
                });
            }
            DefWindowProcW(f, m, w, l)
        }
        M_VOLUME => {
            VOLUME_DIT.store(false, SeqCst);
            // Panneau ouvert, c'est le plus souvent notre propre réglage qui revient, cent fois par seconde pendant qu'on glisse.
            // Le fil du son relit de toute façon ce qui est à l'écran ; l'icône suivra.
            avec(|a| {
                if a.ouvert.is_none() {
                    a.montrer_icone(false);
                }
            });
            LRESULT(0)
        }
        M_SON => {
            match avec(|a| a.ouvert.as_mut().map(Ouvert::apprendre)).flatten() {
                Some(true) => retailler(f),
                Some(false) => redessiner(f, false),
                None => {}
            }
            avec(Appli::suivre_icone);
            LRESULT(0)
        }
        M_OU => {
            let y = avec(|a| {
                let o = a.ouvert.as_mut()?;
                let p = o.fil.partage.clone();
                let mut e = p.lire();
                o.synchroniser(&mut e);
                if o.a_ranger {
                    return None;
                }
                let c = match w.0 as u32 {
                    0 => Cible::Appareil(0),
                    u32::MAX => Cible::Pied,
                    n => o.vue.blocs.iter().flat_map(|b| &b.1).map(|r| r.membres[0]).find(|(i, j)| e.appareils[*i].apps[*j].pids.contains(&n)).map(|(i, j)| Cible::App(i, j))?,
                };
                o.tout_sale |= o.panneau.reveler(c);
                o.panneau.bande(c).map(|b| (b.top + b.bottom) / 2)
            });
            redessiner(f, true);
            LRESULT(y.flatten().unwrap_or(-1) as isize)
        }
        // Brancher un casque envoie plusieurs avis d'affilée : on attend qu'ils soient passés.
        M_APPAREILS => {
            SetTimer(Some(f), T_APPAREILS, 250, None);
            LRESULT(0)
        }
        WM_TIMER => {
            match w.0 {
                T_APPAREILS => {
                    let _ = KillTimer(Some(f), T_APPAREILS);
                    avec(|a| {
                        a.lier_volume();
                        if let Some(o) = &a.ouvert {
                            o.fil.partage.lire().relister = true;
                            o.fil.partage.reveiller();
                        }
                        a.montrer_icone(false);
                    });
                }
                // Une fois fermé, rendre à Windows la mémoire qui ne sert plus.
                T_MENAGE => {
                    let _ = KillTimer(Some(f), T_MENAGE);
                    let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => {
            if avec(|a| a.ouvert.is_some()) == Some(true) {
                fermer(f);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            avec(|a| a.ouvert.as_mut().map(Ouvert::dessiner));
            let dc = BeginPaint(f, &mut p);
            avec(|a| {
                if let Some(o) = &mut a.ouvert {
                    let r = p.rcPaint;
                    let _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(o.toile.dc), r.left, r.top, SRCCOPY);
                    o.image = Instant::now();
                }
            });
            let _ = EndPaint(f, &p);
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = point(l);
            let sous = avec(|a| {
                let o = a.ouvert.as_mut()?;
                o.bouge = Some(Instant::now());
                if o.panneau.dans_barre(x, y) {
                    (o.mains.barre, o.tout_sale) = (true, true);
                    o.panneau.tirer_barre(y);
                }
                o.panneau.sous(x, y)
            })
            .flatten();
            if let Some((c, Partie::Droite)) = sous {
                // Le clic qui vient de fermer ce menu arrive ici juste après : il ne doit pas le rouvrir.
                let ferme = avec(|a| a.ouvert.as_mut()?.menu_ferme.take()).flatten();
                if !ferme.is_some_and(|(x, t)| x == c && (GetMessageTime() as u32).wrapping_sub(t) as i32 <= 60) {
                    bouton_droite(f, c);
                }
                return LRESULT(0);
            }
            let tenu = avec(|a| {
                let o = a.ouvert.as_mut()?;
                if let Some(c) = o.mains.clavier.take() {
                    o.salir(c);
                }
                if let Some((c, p)) = sous {
                    match p {
                        _ if c == Cible::Pied => o.basculer_tout(),
                        Partie::Bouton => o.basculer_son(c),
                        Partie::Glissiere if o.lire(c).is_some() => {
                            o.mains.tenu = Some(c);
                            o.regler(c, o.panneau.valeur(x));
                        }
                        _ => {}
                    }
                }
                Some(o.mains.tenu.is_some() || o.mains.barre)
            });
            if tenu.flatten() == Some(true) {
                SetCapture(f);
            }
            redessiner(f, true);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(l);
            avec(|a| {
                let o = a.ouvert.as_mut()?;
                // Windows annonce aussi un « mouvement » quand c'est la fenêtre qui bouge.
                if std::mem::replace(&mut o.souris, (x, y)) != (x, y) {
                    o.bouge = Some(Instant::now());
                }
                if let Some(c) = o.mains.tenu {
                    o.regler(c, o.panneau.valeur(x));
                } else if o.mains.barre {
                    o.tout_sale |= o.panneau.tirer_barre(y);
                } else {
                    let s = o.panneau.sous(x, y);
                    if s != o.mains.survol {
                        let avant = std::mem::replace(&mut o.mains.survol, s);
                        avant.into_iter().chain(s).for_each(|s| o.salir(s.0));
                    }
                }
                Some(())
            });
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: f, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            redessiner(f, true);
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let tenait = avec(|a| {
                let o = a.ouvert.as_mut()?;
                let tenu = o.mains.tenu.take();
                if let Some(c) = tenu {
                    o.salir(c);
                }
                let barre = std::mem::take(&mut o.mains.barre);
                o.tout_sale |= barre;
                Some(tenu.is_some() || barre)
            });
            if m == WM_LBUTTONUP && GetCapture() == f {
                let _ = ReleaseCapture();
            }
            if tenait.flatten() == Some(true) {
                redessiner(f, false);
                avec(Appli::suivre_icone);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            avec(|a| {
                let o = a.ouvert.as_mut()?;
                o.bouge = None;
                let s = o.mains.survol.take()?;
                o.salir(s.0);
                Some(())
            });
            redessiner(f, false);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let (x, y) = point(l);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(f, &mut p);
            avec(|a| {
                a.reste += (w.0 >> 16) as i16 as i32;
                // Les pavés tactiles envoient des miettes de cran.
                let crans = a.reste / 40;
                a.reste -= crans * 40;
                let o = a.ouvert.as_mut()?;
                o.bouge = Some(Instant::now());
                if crans == 0 {
                    return None;
                }
                // Quand tout ne tient pas à l'écran, la molette fait défiler : elle changerait sinon chaque volume qui passe dessous.
                if o.panneau.deborde() {
                    if o.panneau.defiler(-crans * 24) {
                        (o.tout_sale, o.mains.survol) = (true, o.panneau.sous(p.x, p.y));
                    }
                } else if let Some((c, _)) = o.panneau.sous(p.x, p.y) {
                    o.bouger(c, crans as f32 * PAS / 3.0);
                }
                Some(())
            });
            redessiner(f, true);
            avec(Appli::suivre_icone);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let t = VIRTUAL_KEY(w.0 as u16);
            if t == VK_ESCAPE {
                fermer(f);
                return LRESULT(0);
            }
            if t == VK_RETURN {
                if let Some(c) = avec(|a| a.ouvert.as_ref()?.mains.clavier).flatten() {
                    bouton_droite(f, c);
                }
                return LRESULT(0);
            }
            avec(|a| {
                let o = a.ouvert.as_mut()?;
                o.bouge = Some(Instant::now());
                let v = o.panneau.cibles();
                let avant = o.mains.clavier;
                let ici = avant.and_then(|c| v.iter().position(|x| *x == c));
                match t {
                    VK_DOWN | VK_TAB => o.mains.clavier = v.get(ici.map_or(0, |i| (i + 1) % v.len().max(1))).copied(),
                    VK_UP => o.mains.clavier = v.get(ici.map_or(0, |i| (i + v.len() - 1) % v.len().max(1))).copied(),
                    _ => {
                        let c = avant.or_else(|| v.first().copied())?;
                        o.mains.clavier = Some(c);
                        match t {
                            VK_LEFT => o.bouger(c, -PAS),
                            VK_RIGHT => o.bouger(c, PAS),
                            VK_SPACE if c == Cible::Pied => o.basculer_tout(),
                            VK_SPACE | VK_M => o.basculer_son(c),
                            _ => {}
                        }
                    }
                }
                avant.into_iter().chain(o.mains.clavier).for_each(|c| o.salir(c));
                if let Some(c) = o.mains.clavier {
                    o.tout_sale |= o.panneau.reveler(c);
                }
                Some(())
            });
            redessiner(f, true);
            avec(Appli::suivre_icone);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let _ = SetCursor(LoadCursorW(None, IDC_ARROW).ok());
            LRESULT(1)
        }
        // Le thème a changé : l'icône doit rester lisible.
        WM_SETTINGCHANGE => {
            avec(|a| a.montrer_icone(true));
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(f);
            LRESULT(0)
        }
        WM_DESTROY => {
            fermer(f);
            let dernier = avec(|a| {
                a.molette_icone(false);
                let _ = Shell_NotifyIconW(NIM_DELETE, &a.fiche());
                a.dernier.take()
            });
            // Le dernier réglage part avant nous, sauf si l'appareil ne répond plus.
            if let Some(d) = dernier.flatten() {
                for _ in 0..100 {
                    if d.is_finished() {
                        break;
                    }
                    Sleep(10);
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => {
            // L'Explorateur a redémarré : il a oublié notre icône.
            if avec(|a| m == a.barre_creee && m != 0) == Some(true) {
                avec(|a| a.montrer_icone(true));
            }
            DefWindowProcW(f, m, w, l)
        }
    }
}

/// Comme un clic sur l'icône.
fn montrer(f: HWND) {
    unsafe {
        let mut n = 0;
        GetWindowThreadProcessId(f, Some(&mut n));
        let _ = AllowSetForegroundWindow(n);
        let _ = PostMessageW(Some(f), M_ICONE, WPARAM(0), LPARAM(NIN_SELECT as isize));
    }
}
/// Ferme celui qui tourne, et l'attend. 0 : fermé. 1 : toujours là après trois secondes.
fn quitter(f: HWND) -> i32 {
    unsafe {
        let mut n = 0;
        GetWindowThreadProcessId(f, Some(&mut n));
        let p = OpenProcess(PROCESS_SYNCHRONIZE, false, n);
        let _ = PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0));
        match p {
            Ok(p) => {
                let fini = WaitForSingleObject(p, 3000) == WAIT_OBJECT_0;
                let _ = CloseHandle(p);
                i32::from(!fini)
            }
            Err(_) => 0,
        }
    }
}

/// Tourne jusqu'à « Quitter ». `fabrique` : les appareils du PC, ou de faux pour les essais.
pub fn lancer(fabrique: Fabrique) {
    let ordres: Vec<String> = std::env::args().skip(1).collect();
    let ordre = |n: &str| ordres.iter().position(|o| o == n);
    unsafe {
        let deja = FindWindowW(CLASSE, None).ok();
        if ordre("--quitter").is_some() {
            std::process::exit(deja.map_or(0, quitter));
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let Ok(son) = fabrique() else { return };
        // Pour les essais : le panneau dans un fichier, sans rien montrer à l'écran.
        if let Some(n) = ordre("--photo") {
            let c = if ordre("--clair").is_some() { Couleurs::new(true, 0x0078D4) } else { couleurs() };
            if let (Some(chemin), Some((mut o, _))) = (ordres.get(n + 1), Ouvert::preparer(fabrique, vec![], POINT::default(), c, || {})) {
                if ordre("--tout").is_some() {
                    o.basculer_tout();
                }
                // Comme si la fenêtre était là : les niveaux montent, les images arrivent.
                for _ in 0..20 {
                    Sleep(33);
                    if o.apprendre() {
                        o.ranger();
                    }
                }
                o.tout_sale = true;
                o.dessiner();
                let _ = o.toile.vers_bmp(chemin);
            }
            return;
        }
        // Déjà là : le rouvrir montre son panneau.
        if let Some(d) = deja {
            montrer(d);
            return;
        }
        menus_sombres();
        let ici = GetModuleHandleW(None).unwrap_or_default().into();
        let classe = WNDCLASSW { lpfnWndProc: Some(messages), hInstance: ici, lpszClassName: CLASSE, style: CS_DROPSHADOW, ..Default::default() };
        RegisterClassW(&classe);
        let Ok(f) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASSE, &HSTRING::from(t("Mélangeur")), WS_POPUP, 0, 0, 10, 10, None, None, Some(ici), None) else { return };
        let rond = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(f, DWMWA_WINDOW_CORNER_PREFERENCE, &rond as *const _ as _, 4);
        let veilleur = Veilleur { fenetre: f.0 as isize, volume: M_VOLUME, appareils: M_APPAREILS };
        let rappel_volume: IAudioEndpointVolumeCallback = veilleur.into();
        if let Ok(c) = rappel_volume.cast::<IMMNotificationClient>() {
            son.suivre(&c);
        }
        let mut a = Appli { f, fabrique, son, volume: None, rappel_volume, ouvert: None, dernier: None, souvenirs: vec![], ferme_a: 0, icone: (HICON::default(), 9), icone_dit: None, molette: false, reste: 0, barre_creee: RegisterWindowMessageW(w!("TaskbarCreated")) };
        a.lier_volume();
        a.montrer_icone(true);
        APPLI.with(|x| *x.borrow_mut() = Some(a));
        SetTimer(Some(f), T_MENAGE, 1500, None);
        if ordre("--ouvrir").is_some() {
            montrer(f);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
