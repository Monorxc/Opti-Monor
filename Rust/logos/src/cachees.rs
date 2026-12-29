//! Les barres des tâches cachées, écran par écran.
//! Windows ne sait cacher que toutes les barres des autres écrans à la fois. Ici, la fenêtre de la barre choisie est découpée jusqu'au vide, et sa place rendue aux autres fenêtres.
//! Pour l'Explorateur, elle est toujours là : il n'a rien à remontrer. Avant la 1.3.2, elle était cachée tout à fait et sa place rendue en prévenant tout Windows :
//! l'Explorateur la remontrait 0,3 seconde après, sans fin, et avec Wallpaper Engine le fond d'origine clignotait en même temps.
//! S'il change lui-même la découpe (écran rebranché, taille changée), elle est refaite aussitôt. Il n'est ni modifié, ni relancé.
//! Personne ne reste sans barre : elle revient quand ce programme s'arrête. S'il est arrêté de force, un gardien, le même programme en plus petit, la remet.
//!   Batteries.exe gardien <numéro>   attend la fin de ce programme, puis remet les barres notées dans ..\Donnees\barres.txt
use crate::win::{self, h, n, Fen};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, MonitorFromPoint, SetWindowRgn, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_GETTASKBARPOS, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tout ce qui touche Windows passe par là : les essais le remplacent.
pub trait Monde {
    fn visible(&mut self, f: Fen) -> bool;
    fn montrer(&mut self, f: Fen, oui: bool);
    /// L'écran, la place des fenêtres, la barre.
    fn mesurer(&mut self, f: Fen) -> Option<[RECT; 3]>;
    /// La place laissée aux fenêtres agrandies.
    fn placer(&mut self, f: Fen, avant: RECT, apres: RECT);
    /// Réglée pour se cacher toute seule ?
    fn escamotable(&mut self) -> bool;
    fn gardee(&mut self) -> bool;
    fn garder(&mut self, oui: bool);
}
struct Etat {
    barre: Fen,
    /// La dernière fois que sa place a été regardée.
    quand: Option<Instant>,
    /// Combien de fois de suite il a fallu la rendre aux fenêtres.
    prises: u32,
}
pub struct Cachees<M> {
    pub monde: M,
    cachees: Vec<Etat>,
    note: String,
}

/// Ce qui reste libre au bord, là où est la barre cachée. Sans ce pixel, une fenêtre agrandie recouvre tout l'écran, comme un jeu : avec celle de Claude,
/// une carte AMD et le HDR, le curseur ne se voyait plus (29/12/2026).
const MARGE: i32 = 1;
/// La place des fenêtres, avec ou sans celle de la barre. Seul le bord où elle est posée change : une autre barre, ailleurs, garde sa place.
fn place(ecran: RECT, mut travail: RECT, barre: RECT, avec_barre: bool) -> RECT {
    let couchee = barre.right - barre.left >= barre.bottom - barre.top;
    // Un bord : si la place s'arrête bien à la barre, là où il est, celui de l'écran (moins la marge), celui de la barre.
    let bord = |au_dela: bool, ici: &mut i32, ecran: i32, barre: i32| {
        if if avec_barre { (*ici - ecran).abs() <= MARGE } else { au_dela } {
            *ici = if avec_barre { barre } else { ecran + (barre - ecran).signum() * MARGE };
        }
    };
    if couchee && barre.top - ecran.top > ecran.bottom - barre.bottom {
        bord(travail.bottom >= barre.top, &mut travail.bottom, ecran.bottom, barre.top);
    } else if couchee {
        bord(travail.top <= barre.bottom, &mut travail.top, ecran.top, barre.bottom);
    } else if barre.left - ecran.left > ecran.right - barre.right {
        bord(travail.right >= barre.left, &mut travail.right, ecran.right, barre.left);
    } else {
        bord(travail.left <= barre.right, &mut travail.left, ecran.left, barre.right);
    }
    travail
}
/// Une fenêtre agrandie déborde un peu de sa place : chaque bord qui suivait l'ancienne place suit la nouvelle, du même débord.
fn suivante(f: RECT, avant: RECT, apres: RECT) -> RECT {
    let bord = |b: i32, a: i32, n: i32| if (b - a).abs() <= 24 { b + n - a } else { b };
    RECT { left: bord(f.left, avant.left, apres.left), top: bord(f.top, avant.top, apres.top), right: bord(f.right, avant.right, apres.right), bottom: bord(f.bottom, avant.bottom, apres.bottom) }
}
/// Windows reprend parfois la place de la barre. Si un autre programme la lui rend sans arrêt, ne pas se battre :
/// dix secondes après la première fois, puis une minute, puis six, puis dix. Dès que la place tient, de nouveau dix secondes.
fn patience(prises: u32) -> Duration {
    Duration::from_secs(if prises == 0 { 0 } else { 600.min(10 * 6u64.pow((prises - 1).min(4))) })
}
/// Le point d'une barre qui reste sur son écran, même quand elle se cache toute seule : elle glisse alors presque entière sur l'écran d'à côté.
/// `bord` : 0 à gauche, 1 en haut, 2 à droite, 3 en bas.
fn ancre(r: RECT, bord: u32) -> POINT {
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    match bord {
        0 => POINT { x: r.right - 1, y },
        1 => POINT { x, y: r.bottom - 1 },
        2 => POINT { x: r.left, y },
        _ => POINT { x, y: r.top },
    }
}

impl<M: Monde> Cachees<M> {
    pub fn neuves(monde: M) -> Self {
        Cachees { monde, cachees: vec![], note: String::new() }
    }
    pub fn une(&self) -> bool {
        !self.cachees.is_empty()
    }
    pub fn est_cachee(&self, f: Fen) -> bool {
        self.cachees.iter().any(|c| c.barre == f)
    }
    /// Oui : la place des fenêtres a dû être changée.
    fn etendre(&mut self, f: Fen, avec_barre: bool) -> bool {
        let Some([ecran, travail, barre]) = self.monde.mesurer(f) else { return false };
        if self.monde.escamotable() {
            return false; // elle ne prend déjà aucune place
        }
        let voulue = place(ecran, travail, barre, avec_barre);
        let change = voulue != travail;
        if change {
            self.monde.placer(f, travail, voulue);
        }
        change
    }
    /// Chaque seconde : les barres avec leur écran, la principale d'abord, et les écrans où elle ne doit pas être.
    /// `partout` : c'est bien sur tous les écrans qu'elle a été cachée. Sinon il en reste toujours une : un écran débranché déplace la barre principale sur un écran où elle
    /// était cachée, et il n'y aurait plus ni barre, ni horloge.
    pub fn suivre(&mut self, barres: &[(Fen, String)], ecrans: &[String], partout: bool, donnees: &Path) {
        let voulue = |e: &str| ecrans.iter().any(|x| x.to_lowercase() == e.to_lowercase());
        let laissee = if !partout && barres.iter().all(|b| voulue(&b.1)) { barres.first().map(|b| b.0) } else { None };
        self.cachees.retain(|c| barres.iter().any(|b| b.0 == c.barre)); // l'Explorateur a refait ses barres
        for (f, ecran) in barres {
            let cacher = Some(*f) != laissee && voulue(ecran);
            let connue = self.est_cachee(*f);
            if !cacher {
                if connue {
                    self.rendre(*f);
                }
                continue;
            }
            if !connue {
                self.cachees.push(Etat { barre: *f, quand: None, prises: 0 });
                self.noter(donnees);
            }
            if self.monde.visible(*f) {
                self.monde.montrer(*f, false);
                continue;
            }
            let i = self.cachees.iter().position(|c| c.barre == *f).unwrap_or_default();
            let (quand, prises) = (self.cachees[i].quand, self.cachees[i].prises);
            if quand.is_none_or(|q| q.elapsed() > patience(prises)) {
                let prises = if self.etendre(*f, false) { prises + 1 } else { 1 };
                self.cachees[i] = Etat { barre: *f, quand: Some(Instant::now()), prises };
            }
        }
        self.noter(donnees);
        if self.une() && !self.monde.gardee() {
            self.monde.garder(true);
        }
    }
    fn rendre(&mut self, f: Fen) {
        self.cachees.retain(|c| c.barre != f);
        self.monde.montrer(f, true);
        self.etendre(f, true);
    }
    /// Remet toutes les barres. Reste à noter quand l'Explorateur a tout fait.
    fn rendre_tout(&mut self) {
        while let Some(c) = self.cachees.first() {
            self.rendre(c.barre);
        }
    }
    /// Les barres cachées, pour que le gardien ou l'application les retrouvent. Le gardien n'est là que tant qu'il y en a une.
    fn noter(&mut self, donnees: &Path) {
        let texte = self.cachees.iter().map(|c| c.barre.to_string()).collect::<Vec<_>>().join("\n");
        if texte == self.note {
            return;
        }
        let f = donnees.join("barres.txt");
        let fait = if texte.is_empty() { std::fs::remove_file(f) } else { std::fs::write(f, &texte) };
        // Pas écrit : réessayé à la seconde suivante.
        if fait.map_or_else(|e| e.kind() == ErrorKind::NotFound && texte.is_empty(), |_| true) {
            self.note = texte.clone();
        }
        if texte.is_empty() {
            self.monde.garder(false);
        }
    }
    /// Les barres laissées cachées par un programme arrêté de force. Une fenêtre qui n'est plus une barre n'est pas touchée.
    pub fn reprendre(&mut self, donnees: &Path, barres: &[Fen]) {
        let f = donnees.join("barres.txt");
        if !f.exists() {
            return;
        }
        let lue = (0..10).find_map(|i| {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(100));
            }
            std::fs::read_to_string(&f).ok()
        });
        for b in barres {
            // La liste reste illisible : toutes celles qui sont cachées. Mieux vaut une barre de trop que pas de barre.
            let sienne = match &lue {
                Some(t) => t.lines().any(|l| l.trim() == b.to_string()),
                None => !self.monde.visible(*b),
            };
            if sienne {
                self.rendre(*b);
            }
        }
        let _ = std::fs::remove_file(f);
    }
}

// ---------------------------------------------------------------------- Dans Windows ------

/// Les découpes que l'Explorateur n'a pas encore faites : entière ou vide.
static VOULUES: Mutex<Option<HashMap<Fen, bool>>> = Mutex::new(None);
fn voulues<T>(quoi: impl FnOnce(&mut HashMap<Fen, bool>) -> T) -> T {
    quoi(VOULUES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}
/// L'Explorateur doit répondre pour changer la découpe : jamais plus d'une demi-seconde d'attente ici, et une seule demande à la fois par barre.
/// La dernière volonté compte : remise pendant qu'il était occupé, la barre revient dès qu'il répond.
fn decouper(barre: Fen, entiere: bool) {
    if voulues(|v| v.insert(barre, entiere)).is_none() {
        std::thread::spawn(move || loop {
            let Some(voulue) = voulues(|v| v.get(&barre).copied()) else { return };
            tailler(barre, voulue);
            let finie = voulues(|v| {
                let finie = v.get(&barre) == Some(&voulue);
                if finie {
                    v.remove(&barre);
                }
                finie
            });
            if finie {
                return;
            }
        });
    }
    finir(500);
}
fn tailler(barre: Fen, entiere: bool) {
    let r = if entiere { win::place(barre) } else { Some(RECT::default()) };
    let Some(r) = r else { return }; // elle n'existe plus
    unsafe {
        // Entière : la même découpe que celle de l'Explorateur, tout le tour de la fenêtre.
        let d = CreateRectRgn(0, 0, r.right - r.left, r.bottom - r.top);
        if SetWindowRgn(h(barre), Some(d), true) == 0 {
            let _ = DeleteObject(d.into()); // sinon elle est à Windows
        }
    }
}
/// Attend que l'Explorateur ait tout fait. Non : il ne répond pas.
fn finir(ms: u64) -> bool {
    let debut = Instant::now();
    loop {
        if voulues(|v| v.is_empty()) {
            return true;
        }
        if debut.elapsed().as_millis() as u64 >= ms {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn escamotable() -> bool {
    const TOUTE_SEULE: usize = 1;
    let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut a) & TOUTE_SEULE != 0 }
}
/// L'écran d'une barre.
pub fn ecran_de(barre: Fen) -> String {
    let m = match win::place(barre).filter(|_| escamotable()) {
        Some(r) => unsafe {
            let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
            let bord = if SHAppBarMessage(ABM_GETTASKBARPOS, &mut a) == 0 { 3 } else { a.uEdge };
            MonitorFromPoint(ancre(r, bord), MONITOR_DEFAULTTONEAREST)
        },
        None => win::moniteur(barre),
    };
    win::nom_ecran(m)
}
/// Le vrai Windows, et le gardien.
#[derive(Default)]
pub struct Vrai {
    gardien: Option<Child>,
}
impl Monde for Vrai {
    fn visible(&mut self, f: Fen) -> bool {
        win::visible(f) && !win::vide(f)
    }
    fn montrer(&mut self, f: Fen, oui: bool) {
        decouper(f, oui);
        // Cachée par une version d'avant la 1.3.2.
        if oui && !win::visible(f) {
            unsafe { _ = ShowWindowAsync(h(f), SW_SHOWNA) };
        }
    }
    fn mesurer(&mut self, f: Fen) -> Option<[RECT; 3]> {
        let (ecran, travail) = win::ecran(win::moniteur(f))?;
        Some([ecran, travail, win::place(f)?])
    }
    /// Sans l'annoncer à tout Windows : l'Explorateur remontrerait la barre et reprendrait sa place, et un fond d'écran animé se rechargerait.
    fn placer(&mut self, f: Fen, avant: RECT, mut apres: RECT) {
        if unsafe { SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut apres as *mut RECT as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.is_err() {
            return;
        }
        // Les fenêtres agrandies de cet écran, une par une, sans attendre leur réponse. Une fenêtre en plein écran n'est pas « agrandie », elle n'est pas touchée.
        let ecran = win::moniteur(f);
        win::chaque_fenetre(|g| {
            if !win::visible(g) || !unsafe { IsZoomed(h(g)) }.as_bool() || win::moniteur(g) != ecran {
                return;
            }
            let Some(r) = win::place(g) else { return };
            let s = suivante(r, avant, apres);
            if s != r {
                let _ = unsafe { SetWindowPos(h(g), None, s.left, s.top, s.right - s.left, s.bottom - s.top, SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_NOZORDER) };
            }
        });
    }
    fn escamotable(&mut self) -> bool {
        escamotable()
    }
    fn gardee(&mut self) -> bool {
        self.gardien.as_mut().is_some_and(|g| matches!(g.try_wait(), Ok(None)))
    }
    fn garder(&mut self, oui: bool) {
        if !oui || !self.gardee() {
            if let Some(mut g) = self.gardien.take() {
                let _ = g.kill();
                let _ = g.wait();
            }
        }
        if oui && self.gardien.is_none() {
            self.gardien = std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["gardien", &std::process::id().to_string()]).spawn()).ok();
        }
    }
}

/// L'Explorateur refait la découpe d'une barre : recachée tout de suite, sans attendre la prochaine seconde.
struct Oreille {
    explorateur: u32,
    crochet: HWINEVENTHOOK,
    /// Pas plus de cinq fois en dix secondes, sinon c'est un bras de fer avec un autre programme.
    depuis: Option<Instant>,
    reprises: u32,
}
thread_local! {
    /// Tout se passe sur le fil des fenêtres.
    static ICI: RefCell<(Cachees<Vrai>, Oreille)> = RefCell::new((Cachees::neuves(Vrai::default()), Oreille { explorateur: 0, crochet: HWINEVENTHOOK::default(), depuis: None, reprises: 0 }));
}
unsafe extern "system" fn regarder(_: HWINEVENTHOOK, _: u32, f: HWND, objet: i32, enfant: i32, _: u32, _: u32) {
    if objet != 0 || enfant != 0 {
        return;
    }
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return };
        let (c, o) = &mut *i;
        if !c.est_cachee(n(f)) || !c.monde.visible(n(f)) {
            return;
        }
        if o.depuis.is_none_or(|d| d.elapsed() > Duration::from_secs(10)) {
            (o.depuis, o.reprises) = (Some(Instant::now()), 0);
        }
        o.reprises += 1;
        if o.reprises <= 5 {
            c.monde.montrer(n(f), false);
        }
    });
}
fn ecouter(une: bool, barre: Option<Fen>, o: &mut Oreille) {
    let mut qui = 0;
    if let Some(b) = barre.filter(|_| une) {
        unsafe { GetWindowThreadProcessId(h(b), Some(&mut qui)) };
    }
    if qui == o.explorateur {
        return;
    }
    unsafe {
        if !o.crochet.is_invalid() {
            let _ = UnhookWinEvent(o.crochet);
        }
        // Montrée, déplacée ou changée de taille.
        o.crochet = if qui == 0 { HWINEVENTHOOK::default() } else { SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE, None, Some(regarder), qui, 0, WINEVENT_OUTOFCONTEXT) };
    }
    o.explorateur = qui;
}
pub fn suivre(barres: &[(Fen, String)], ecrans: &[String], partout: bool, donnees: &Path) {
    ICI.with_borrow_mut(|(c, o)| {
        c.suivre(barres, ecrans, partout, donnees);
        ecouter(c.une(), barres.first().map(|b| b.0), o);
    });
}
pub fn une() -> bool {
    ICI.with_borrow(|i| i.0.une())
}
pub fn est_cachee(f: Fen) -> bool {
    ICI.with_borrow(|i| i.0.est_cachee(f))
}
pub fn rendre_tout(donnees: &Path) {
    ICI.with_borrow_mut(|(c, o)| {
        c.rendre_tout();
        ecouter(false, None, o);
        // L'Explorateur ne répond pas : la liste et le gardien restent, il les remettra.
        if finir(2000) {
            c.noter(donnees);
        }
    });
}
/// Une barre de Windows vidée par celle d'Opti Monor (Rust/barre), dont tous les programmes ont été arrêtés d'un coup : elle ne tient plus la place, et personne n'est là
/// pour la rendre. Deux regards de suite, à cinq secondes : pendant un échange normal, elle revient bien avant. Une barre vidée par un autre programme n'est pas touchée.
pub fn secourir(donnees: &Path) {
    thread_local!(static VUES: RefCell<(Option<Instant>, Vec<Fen>)> = const { RefCell::new((None, vec![])) });
    VUES.with_borrow_mut(|(quand, vues)| {
        if quand.is_some_and(|q| q.elapsed() < Duration::from_secs(5)) {
            return;
        }
        *quand = Some(Instant::now());
        let seules: Vec<Fen> = if donnees.join("barre").is_dir() && !win::remplacee() { win::barres().into_iter().filter(|b| win::vide(*b) && !est_cachee(*b)).collect() } else { vec![] };
        for b in seules.iter().filter(|b| vues.contains(b)) {
            decouper(*b, true);
        }
        *vues = seules;
    });
}
pub fn reprendre(donnees: &Path) {
    ICI.with_borrow_mut(|i| i.0.reprendre(donnees, &win::barres()));
}
/// Le gardien.
pub fn attendre(donnees: &Path, numero: &str) {
    let Ok(numero) = numero.parse::<u32>() else { return };
    crate::systeme::attendre_fin(numero, u32::MAX);
    std::thread::sleep(Duration::from_millis(200));
    reprendre(donnees);
    finir(60_000);
}

#[cfg(test)]
mod essais {
    use super::*;
    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }
    /// Deux barres imaginaires : la 1 à droite, la 2 à gauche. La 3 est celle de l'Explorateur relancé, sur l'écran de la 1 ou de la 2.
    #[derive(Default)]
    struct Faux {
        vues: HashMap<Fen, bool>,
        travail: HashMap<Fen, RECT>,
        faits: Vec<String>,
        sans_gardien: bool,
    }
    impl Monde for Faux {
        fn visible(&mut self, f: Fen) -> bool {
            self.vues.get(&f) == Some(&true)
        }
        fn montrer(&mut self, f: Fen, oui: bool) {
            self.vues.insert(f, oui);
            self.faits.push(format!("{} {f}", if oui { "montre" } else { "cache" }));
        }
        fn mesurer(&mut self, f: Fen) -> Option<[RECT; 3]> {
            let t = *self.travail.get(&f)?;
            Some(if f == 1 { [r(0, 0, 2560, 1440), t, r(0, 1392, 2560, 1440)] } else { [r(-1920, 0, 0, 1080), t, r(-1920, 1032, 0, 1080)] })
        }
        fn placer(&mut self, _: Fen, _: RECT, a: RECT) {
            self.travail.insert(if a.left == 0 { 1 } else { 2 }, a);
            self.faits.push(format!("place {},{},{},{}", a.left, a.top, a.right, a.bottom));
        }
        fn escamotable(&mut self) -> bool {
            false
        }
        fn gardee(&mut self) -> bool {
            !self.sans_gardien
        }
        fn garder(&mut self, oui: bool) {
            self.faits.push(format!("gardien {oui}"));
        }
    }
    #[test]
    fn places() {
        let p = |l, b, avec| place(r(0, 0, 2560, 1440), l, b, avec);
        let (tout, bas) = (r(0, 0, 2560, 1440), r(0, 1392, 2560, 1440));
        assert_eq!((p(r(0, 0, 2560, 1392), bas, false), p(tout, bas, true)), (r(0, 0, 2560, 1439), r(0, 0, 2560, 1392)), "en bas");
        assert_eq!((p(r(0, 0, 2560, 1439), bas, true), p(r(0, 0, 2560, 1439), bas, false)), (r(0, 0, 2560, 1392), r(0, 0, 2560, 1439)), "rendue, puis stable");
        assert_eq!(p(tout, bas, false), r(0, 0, 2560, 1439), "une version d'avant la 1.7.4 ne laissait rien");
        assert_eq!(p(r(0, 48, 2560, 1440), r(0, 0, 2560, 48), false), r(0, 1, 2560, 1440), "en haut");
        assert_eq!(p(r(60, 0, 2560, 1440), r(0, 0, 60, 1440), false), r(1, 0, 2560, 1440), "à gauche");
        assert_eq!(p(r(0, 0, 2500, 1440), r(2500, 0, 2560, 1440), false), r(0, 0, 2559, 1440), "à droite");
        assert_eq!((p(r(0, 0, 2560, 1300), bas, false), p(r(80, 0, 2560, 1392), bas, false)), (r(0, 0, 2560, 1300), r(80, 0, 2560, 1439)), "la place d'une autre barre n'est pas prise");
        let (a, b) = (r(0, 0, 2560, 1392), tout);
        assert_eq!((suivante(r(-8, -8, 2568, 1400), a, b), suivante(r(-8, -8, 2568, 1448), b, a)), (r(-8, -8, 2568, 1448), r(-8, -8, 2568, 1400)));
        assert_eq!(suivante(r(-8, -8, 2568, 1300), a, b), r(-8, -8, 2568, 1300), "elle ne suivait pas la place");
        assert_eq!([0, 1, 2, 3, 4, 5, 60].map(|n| patience(n).as_secs()), [0, 10, 60, 360, 600, 600, 600]);
        let p = |r, b| (ancre(r, b).x, ancre(r, b).y);
        assert_eq!([p(r(0, 1438, 2560, 1486), 3), p(r(0, -46, 2560, 2), 1), p(r(-58, 0, 2, 1440), 0), p(r(2558, 0, 2618, 1440), 2)], [(1280, 1438), (1280, 1), (1, 720), (2558, 720)]);
    }
    #[test]
    fn histoire() {
        let d = std::env::temp_dir().join(format!("opti-logos-barres-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let liste = d.join("barres.txt");
        let mut c = Cachees::neuves(Faux::default());
        c.monde.vues = [(1, true), (2, true)].into();
        c.monde.travail = [(1, r(0, 0, 2560, 1392)), (2, r(-1920, 0, 0, 1032))].into();
        type C = Cachees<Faux>;
        let dossier = d.clone();
        let suivre = move |c: &mut C, barres: &[(Fen, &str)], ecrans: &[&str], partout: bool| {
            c.suivre(&barres.iter().map(|b| (b.0, b.1.to_string())).collect::<Vec<_>>(), &ecrans.iter().map(|e| e.to_string()).collect::<Vec<_>>(), partout, &dossier);
            std::mem::take(&mut c.monde.faits).join(", ")
        };
        let deux = [(1, "E1"), (2, "E2")];
        assert_eq!(suivre(&mut c, &deux, &[], false), "", "rien à cacher : rien n'est touché");
        assert_eq!([suivre(&mut c, &deux, &["E2"], false), suivre(&mut c, &deux, &["e2"], false), suivre(&mut c, &deux, &["E2"], false)], ["cache 2", "place -1920,0,0,1079", ""]);
        assert_eq!(std::fs::read_to_string(&liste).unwrap(), "2", "notée pour le gardien");
        // Windows reprend sa place deux fois, puis elle tient.
        let encore = |c: &mut C, repris: bool| {
            c.cachees[0].quand = None;
            if repris {
                c.monde.travail.insert(2, r(-1920, 0, 0, 1032));
            }
            (suivre(c, &deux, &["E2"], false), c.cachees[0].prises)
        };
        assert_eq!([encore(&mut c, true), encore(&mut c, true), encore(&mut c, false)], [("place -1920,0,0,1079".into(), 2), ("place -1920,0,0,1079".into(), 3), (String::new(), 1)]);
        c.monde.vues.insert(2, true);
        assert_eq!(suivre(&mut c, &deux, &["E2"], false), "cache 2", "l'Explorateur la remontre");
        assert_eq!(suivre(&mut c, &deux, &["E1"], false), "cache 1, montre 2, place -1920,0,0,1032");
        assert!(liste.exists());
        c.monde.vues.insert(3, true);
        c.monde.travail.insert(3, r(-1920, 0, 0, 1032));
        let trois = [(3, "E3"), (2, "E2")];
        assert_eq!(suivre(&mut c, &trois, &["E3"], false), "cache 3", "l'Explorateur a redémarré");
        c.monde.sans_gardien = true;
        assert_eq!(suivre(&mut c, &trois, &["E3"], false), "place -1920,0,0,1079, gardien true");
        c.monde.sans_gardien = false;
        // L'écran 1, avec la barre principale, est débranché : elle passe sur l'écran 2, où elle était cachée.
        c.monde.vues.extend([(1, true), (2, true)]);
        c.monde.travail.extend([(2, r(-1920, 0, 0, 1032)), (1, r(0, 0, 2560, 1392))]);
        suivre(&mut c, &deux, &["E2"], false);
        assert_eq!((suivre(&mut c, &[(1, "E2")], &["E2"], false).as_str(), c.monde.vues[&1]), ("gardien false", true), "la dernière barre reste");
        c.monde.vues.insert(2, true);
        assert_eq!((suivre(&mut c, &deux, &["E2"], false).as_str(), c.monde.vues[&1]), ("cache 2", true));
        assert_eq!([suivre(&mut c, &deux, &["E1", "E2"], true), suivre(&mut c, &deux, &["E1", "E2"], false)], ["cache 1, place -1920,0,0,1079", "montre 1"], "partout seulement si c'est voulu");
        suivre(&mut c, &deux, &[], false);
        c.monde.vues.insert(3, true);
        suivre(&mut c, &trois, &["E3"], false);
        c.rendre_tout();
        c.noter(&d);
        assert_eq!((c.monde.faits.join(", ").as_str(), liste.exists()), ("montre 3, gardien false", false), "le programme s'arrête : tout revient");
        // Arrêté de force : le gardien remet ce qui était noté, et seulement ça.
        std::fs::write(&liste, "2\n77").unwrap();
        c.monde.faits.clear();
        c.reprendre(&d, &[1, 2]);
        assert_eq!((std::mem::take(&mut c.monde.faits).join(", ").as_str(), liste.exists()), ("montre 2", false));
        // Liste illisible : tout ce qui est caché revient.
        std::fs::write(&liste, "2").unwrap();
        c.monde.vues.extend([(1, false), (2, true)]);
        use std::os::windows::fs::OpenOptionsExt;
        let tenue = std::fs::OpenOptions::new().read(true).share_mode(0).open(&liste).unwrap();
        c.reprendre(&d, &[1, 2]);
        drop(tenue);
        assert_eq!(c.monde.faits.join(", "), "montre 1");
        std::fs::remove_dir_all(d).unwrap();
    }
}
