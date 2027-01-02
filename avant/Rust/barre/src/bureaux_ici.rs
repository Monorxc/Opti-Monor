//! Les bureaux de la barre, branchés sur les vraies fenêtres. Les règles sont dans `bureaux`, la sûreté dans `cachette`.
//!
//! Ils n'existent que pendant le vrai remplacement : tant que l'Explorateur est là, ceux de Windows restent les seuls. Une fois ouverts, ils
//! tiennent aussi pendant ses courts retours (les Paramètres, le Store), et s'en vont quand la barre rend la place.
use crate::bureaux::{Bureaux, Monde, Ou, Refus, Vue};
use crate::bureaux_windows::{self, Anciens};
use crate::cachette::{self, Fiche};
use crate::fenetres::{self, h};
use crate::langue::t;
use crate::{capture, evenements, interface, noter, remplacer};
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    static ICI: RefCell<(Bureaux, Reel)> = RefCell::default();
    /// Ceux de Windows, lus juste avant le départ de l'Explorateur.
    static ANCIENS: RefCell<Option<Anciens>> = RefCell::default();
    static RAMENER: RefCell<Etape> = RefCell::default();
    /// Celles que Windows n'a pas voulu nous laisser ramener : l'Explorateur garde sa place tant qu'elles sont masquées.
    static RETIVES: RefCell<Vec<isize>> = RefCell::default();
}
/// Les fenêtres des autres bureaux, pour qui les demande de n'importe quel fil. `UN_SEUL` évite de regarder pour rien.
static AILLEURS: Mutex<Option<HashSet<isize>>> = Mutex::new(None);
static PLUSIEURS: AtomicBool = AtomicBool::new(false);

/// Ce que Windows ouvre et referme en un instant : remontré plus tard, il n'aurait plus de sens.
const DE_PASSAGE: [&str; 5] = ["#32768", "tooltips_class32", "ComboLBox", "SysShadow", "Ghost"];

#[derive(Default)]
struct Reel {
    /// La liste déjà sur le disque.
    notees: Vec<isize>,
}
impl Monde for Reel {
    fn fenetres(&mut self) -> Vec<Vue> {
        let mut v = vec![];
        let mut chefs = HashSet::new();
        let toutes = fenetres::toutes();
        let voir = |f: isize, chef: isize, visible: bool| unsafe {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let ecran = visible && GetMonitorInfoW(MonitorFromWindow(h(f), MONITOR_DEFAULTTONEAREST), &mut i).as_bool();
            Vue {
                f,
                chef,
                fil: GetWindowThreadProcessId(h(f), None),
                visible,
                reduite: IsIconic(h(f)).as_bool(),
                compte: fenetres::pour_alt_tab(h(f)),
                plein: ecran && fenetres::plein_ecran(h(f), i.rcMonitor),
                figee: IsHungAppWindow(h(f)).as_bool(),
            }
        };
        for f in &toutes {
            let visible = unsafe { IsWindowVisible(h(*f)) }.as_bool();
            // Celles que nous avons cachées ; une fenêtre cachée par son programme ne nous regarde pas.
            if !visible && !cachette::marquee(*f) || !a_ranger(*f) {
                continue;
            }
            let chef = fenetres::chef(*f);
            chefs.insert(chef);
            v.push(voir(*f, chef, visible));
        }
        // Le chef d'une famille est parfois une fenêtre que son programme garde cachée.
        chefs.iter().filter(|c| !v.iter().any(|x| x.f == **c)).copied().collect::<Vec<_>>().into_iter().for_each(|c| v.push(voir(c, c, unsafe { IsWindowVisible(h(c)) }.as_bool())));
        v
    }
    fn noter(&mut self, v: &[isize]) -> bool {
        let mut v = v.to_vec();
        v.sort();
        if v == self.notees {
            return true;
        }
        // Une fenêtre dont on ne peut pas lire le programme ne se reconnaîtrait pas ensuite : sa marque suffit à la remontrer.
        let fiches: Vec<Fiche> = v.iter().filter_map(|f| Fiche::de(*f)).collect();
        let fait = cachette::noter(&fiches);
        if fait {
            self.notees = v;
        }
        fait
    }
    fn cacher(&mut self, f: isize) -> bool {
        cachette::cacher(f)
    }
    fn montrer(&mut self, f: isize) -> bool {
        cachette::montrer(f)
    }
    fn oublier(&mut self, f: isize) {
        cachette::oublier(f);
    }
    fn devant(&self) -> isize {
        unsafe { GetForegroundWindow() }.0 as isize
    }
    fn donner(&mut self, f: isize) {
        // Un bureau vide : le clavier va à notre bureau, même pendant que l'hôte des applications du Store tient la place de celui de Windows.
        let but = if f == 0 { interface::nos_bureaux().first().copied().unwrap_or_else(|| unsafe { GetShellWindow() }) } else { h(f) };
        // Elle vient d'être remontrée : le temps qu'elle le soit vraiment, sans attendre un programme lent.
        let limite = Instant::now() + Duration::from_millis(120);
        while f != 0 && !unsafe { IsWindowVisible(but) }.as_bool() && Instant::now() < limite {
            std::thread::sleep(Duration::from_millis(4));
        }
        if !but.is_invalid() && !crate::jeu::donner_le_clavier(but) && f != 0 {
            noter("bureaux : la fenêtre n'a pas pris le clavier");
        }
    }
    fn la(&self) -> Instant {
        Instant::now()
    }
}
/// Les nôtres, celles de l'interface de Windows et les applications du Store restent partout : l'hôte de ces dernières gère lui-même ce qui se voit.
fn a_ranger(f: isize) -> bool {
    let c = fenetres::classe(h(f));
    !(fenetres::a_nous(h(f)) || c.starts_with("OptiMonor") || interface::a_nous(h(f)) || fenetres::est_le_bureau(h(f)) || fenetres::masquee(h(f)))
        && !DE_PASSAGE.contains(&c.as_str())
        && !matches!(c.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "ApplicationFrameWindow" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "ForegroundStaging")
}

/// Peut-on en ouvrir ? Une fois ouverts, ils servent jusqu'à ce que la place soit rendue.
fn permis() -> bool {
    cfg!(feature = "scenario") || interface::tenue() || PLUSIEURS.load(Ordering::Relaxed) && remplacer::actif()
}
fn avec<T>(f: impl FnOnce(&mut Bureaux, &mut Reel) -> T) -> Option<T> {
    ICI.with(|i| {
        let mut i = i.try_borrow_mut().ok()?;
        let (b, m) = &mut *i;
        let r = f(b, m);
        *AILLEURS.lock().unwrap_or_else(|e| e.into_inner()) = Some(b.ailleurs().clone());
        PLUSIEURS.store(b.nombre() > 1 || b.cachees() > 0, Ordering::Relaxed);
        Some(r)
    })
}
/// Fait ce qui est demandé, dit ce qui n'a pas marché, puis la barre se relit.
fn demander(f: impl FnOnce(&mut Bureaux, &mut Reel) -> Result<(), Refus>) {
    if !permis() {
        return;
    }
    let mot = match avec(f) {
        None | Some(Ok(()) | Err(Refus::Rien)) => None,
        Some(Err(Refus::Disque)) => Some("Le bureau n'a pas changé : la liste des fenêtres n'a pas pu s'écrire sur le disque"),
        Some(Err(Refus::Fenetre)) => Some("Cette fenêtre reste sur tous les bureaux : son programme est administrateur, en plein écran ou ne répond pas"),
        Some(Err(Refus::Trop)) => Some("Neuf bureaux au plus"),
    };
    if let Some(m) = mot {
        capture::dire_a_part(t(m));
    }
    evenements::bientot(10);
}

/// À chaque relecture des fenêtres. Rien à faire tant qu'il n'y a qu'un bureau.
pub fn regarder() {
    if !PLUSIEURS.load(Ordering::Relaxed) {
        return;
    }
    if avec(|b, m| {
        b.regarder(m);
        b.a_revoir
    }) == Some(true)
    {
        // `relu` a déjà eu lieu : cette relecture-ci peut en prévoir une autre.
        evenements::bientot(450);
    }
}
/// Cette fenêtre est sur un autre bureau : cachée, ou réduite là-bas.
pub fn ailleurs(f: isize) -> bool {
    PLUSIEURS.load(Ordering::Relaxed) && AILLEURS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|a| a.contains(&f))
}
/// « Montrer les fenêtres de tous les bureaux » : dans la barre et dans Alt + Tab.
static TOUT: AtomicBool = AtomicBool::new(false);
pub fn tout_montrer(oui: bool) {
    TOUT.store(oui, Ordering::Relaxed);
}
pub fn a_montrer_aussi(f: isize) -> bool {
    TOUT.load(Ordering::Relaxed) && ailleurs(f) && cachette::ouverte(h(f))
}
/// Combien de bureaux, et lequel est à l'écran.
pub fn etat() -> (usize, usize) {
    ICI.with(|i| i.try_borrow().map_or((1, 0), |i| (i.0.nombre(), i.0.ici())))
}
/// Où est cette fenêtre.
pub fn de(f: isize) -> Ou {
    let chef = fenetres::chef(f);
    ICI.with(|i| i.try_borrow().map_or(Ou::Partout, |i| i.0.de(chef)))
}
/// Les bureaux peuvent servir : ce que les menus proposent.
pub fn possibles() -> bool {
    permis()
}
pub fn changer(n: usize) {
    demander(|b, m| b.changer(m, n));
}
/// Celui de gauche ou de droite. Au bout, rien, comme dans Windows.
pub fn a_cote(droite: bool) {
    demander(|b, m| match b.ici().checked_add_signed(if droite { 1 } else { -1 }) {
        Some(n) => b.changer(m, n),
        None => Err(Refus::Rien),
    });
}
pub fn creer() {
    demander(|b, m| b.creer(m));
}
/// Celui-là, ou celui qui est à l'écran.
pub fn fermer(n: Option<usize>) {
    demander(|b, m| b.fermer(m, n.unwrap_or(b.ici())));
}
pub fn envoyer(f: isize, vers: Ou) {
    demander(|b, m| b.envoyer(m, f, vers));
}
/// La fenêtre de devant, vers le bureau d'à côté, et on y va avec elle.
pub fn emporter(droite: bool) {
    demander(|b, m| {
        let n = b.ici().checked_add_signed(if droite { 1 } else { -1 }).ok_or(Refus::Rien)?;
        b.emporter(m, n)
    });
}
/// Avant de mettre devant une fenêtre d'un autre bureau : y aller.
pub fn rejoindre(f: isize) {
    if ailleurs(f) {
        if let Ou::Sur(n) = de(f) {
            changer(n);
        }
    }
}
#[derive(Default)]
enum Etape {
    #[default]
    Rien,
    /// Une autre s'est ouverte là-bas pendant ce temps : ce qui a déjà été lu reste vrai.
    Suite,
    /// Montrées depuis cet instant, après tant d'essais.
    Montrees(Vec<isize>, Instant, usize),
}
#[derive(Debug, PartialEq)]
pub enum Ramenees {
    /// Plus aucune fenêtre n'est sur un autre bureau de Windows.
    Toutes,
    Encore(u32),
    Jamais,
}
/// Combien de temps elles restent cachées, essai après essai. Mesuré : à 50 ms l'Explorateur n'a rien vu et les garde sur leur bureau, à 300 il
/// les ramène ici. Un PC chargé peut être plus lent.
const CACHEES: [u64; 3] = [350, 700, 1200];
/// D'un seul tenant : rien ne peut s'intercaler et les laisser cachées.
fn cacher_puis_montrer(v: &[isize], essai: usize) {
    v.iter().for_each(|f| _ = cachette::cacher(*f));
    let limite = Instant::now() + Duration::from_millis(300);
    while Instant::now() < limite && v.iter().any(|f| unsafe { IsWindowVisible(h(*f)) }.as_bool()) {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(CACHEES[essai]));
    v.iter().rev().for_each(|f| _ = cachette::montrer(*f));
}
/// L'Explorateur va partir, et les fenêtres de ses autres bureaux resteraient masquées. Cachées puis montrées pendant qu'il est encore là, elles
/// reviennent sur le bureau à l'écran. À rappeler jusqu'à une réponse ; une seule qui refuse, et rien n'est touché.
pub fn ramener_celles_de_windows() -> Ramenees {
    RAMENER.with(|r| {
        let mut r = r.borrow_mut();
        let ou = match std::mem::take(&mut *r) {
            // Restée d'une prise de place abandonnée : tout est à relire.
            Etape::Montrees(_, depuis, _) if depuis.elapsed() > Duration::from_secs(10) => Etape::Rien,
            e => e,
        };
        match ou {
            e @ (Etape::Rien | Etape::Suite) => {
                let v = bureaux_windows::masquees();
                // Avec leurs bureaux d'abord : une fois ramenées, Windows aurait oublié où elles étaient.
                if matches!(e, Etape::Rien) {
                    let anciens = if PLUSIEURS.load(Ordering::Relaxed) { None } else { bureaux_windows::lire() };
                    ANCIENS.with(|a| *a.borrow_mut() = anciens);
                }
                if v.is_empty() {
                    return Ramenees::Toutes;
                }
                let retives: Vec<isize> = v.iter().copied().filter(|f| unsafe { IsHungAppWindow(h(*f)) }.as_bool() || !cachette::a_nous_de_cacher(*f)).collect();
                let fiches: Vec<Fiche> = v.iter().filter_map(|f| Fiche::de(*f)).collect();
                if !retives.is_empty() || fiches.len() < v.len() || !cachette::ajouter(&fiches) {
                    noter(&format!("bureaux : {} fenêtres d'un autre bureau de Windows ne se laissent pas ramener, l'Explorateur reste", retives.len().max(1)));
                    RETIVES.with(|x| *x.borrow_mut() = if retives.is_empty() { v } else { retives });
                    return Ramenees::Jamais;
                }
                noter(&format!("bureaux : {} fenêtres ramenées d'un autre bureau de Windows", v.len()));
                cacher_puis_montrer(&v, 0);
                cachette::retirer(&v);
                *r = Etape::Montrees(v, Instant::now(), 0);
                Ramenees::Encore(100)
            }
            Etape::Montrees(v, depuis, essai) => {
                let reste: Vec<isize> = v.iter().copied().filter(|f| bureaux_windows::par_windows(h(*f))).collect();
                if reste.is_empty() {
                    // Une autre a pu s'ouvrir là-bas entre-temps.
                    if bureaux_windows::masquees().is_empty() {
                        return Ramenees::Toutes;
                    }
                    *r = Etape::Suite;
                    return Ramenees::Encore(50);
                }
                if depuis.elapsed() > Duration::from_millis(700) {
                    let fiches: Vec<Fiche> = reste.iter().filter_map(|f| Fiche::de(*f)).collect();
                    if essai + 1 < CACHEES.len() && fiches.len() == reste.len() && cachette::ajouter(&fiches) {
                        cacher_puis_montrer(&reste, essai + 1);
                        cachette::retirer(&reste);
                        *r = Etape::Montrees(v, Instant::now(), essai + 1);
                        return Ramenees::Encore(100);
                    }
                    noter(&format!("bureaux : {} fenêtres restent masquées par Windows, l'Explorateur reste", reste.len()));
                    RETIVES.with(|x| *x.borrow_mut() = reste);
                    return Ramenees::Jamais;
                }
                *r = Etape::Montrees(v, depuis, essai);
                Ramenees::Encore(100)
            }
        }
    })
}
/// L'une de celles qui ont refusé est encore masquée : essayer encore les ferait clignoter pour rien.
pub fn retives() -> bool {
    RETIVES.with(|r| {
        let mut r = r.borrow_mut();
        r.retain(|f| unsafe { IsWindowVisible(h(*f)) }.as_bool() && bureaux_windows::par_windows(h(*f)));
        !r.is_empty()
    })
}
/// Il est parti, et une fenêtre qu'il avait sur un autre bureau est encore masquée : il doit revenir.
pub fn perdue() -> bool {
    ANCIENS.with(|a| a.borrow().as_ref().is_some_and(|a| a.ou.iter().any(|(f, _)| unsafe { IsWindowVisible(h(*f)) }.as_bool() && bureaux_windows::par_windows(h(*f)))))
}
/// Il est parti, notre bureau tient : les mêmes, avec les mêmes fenêtres.
pub fn reprendre_ceux_de_windows() {
    let Some(a) = ANCIENS.with(|a| a.borrow_mut().take()) else { return };
    noter(&format!("bureaux : {} repris de Windows, {} fenêtres", a.nombre, a.ou.len()));
    demander(|b, m| b.reprendre(m, a.nombre, a.ici, &a.ou));
}
/// La place est rendue, la barre se ferme, la session finit : tout est remontré, un seul bureau. Sans effet s'il n'y a rien à faire.
pub fn tout_remontrer() {
    if !PLUSIEURS.load(Ordering::Relaxed) {
        return;
    }
    avec(|b, m| {
        b.oublier();
        m.notees.clear();
    });
    let n = cachette::tout_remontrer();
    noter(&format!("bureaux : la place est rendue, {n} fenêtres remontrées"));
}
