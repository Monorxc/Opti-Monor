//! Ce que les émojis (Windows + point) et le presse-papiers (Windows + V) ont en commun : un petit panneau de verre près de l'endroit où l'on
//! écrit, tout au clavier, puis le clavier rendu à la bonne fenêtre et le résultat écrit dedans. Celui de Windows demandait l'Explorateur : quatre
//! à cinq secondes, et parfois rien.
//!
//! Le clavier n'est jamais écouté : le panneau le reçoit parce qu'il est devant, et le rend en se fermant. Rien n'existe en mémoire tant qu'il est
//! fermé. Ce qui se garde (émojis récents, teinte de peau, historique allumé ou non) est dans `saisie.tsv` ; jamais rien de copié.
use crate::barre::{en_rect, infos};
use crate::fenetres::{self, h};
use crate::langue::t;
use crate::panneau::{entre, Leger};
use crate::raccourcis::{au_bureau, taper, une};
use crate::surface::{Plaquette, MARGE};
use crate::{avec, barre_a, capture, chef, droits, emojis, jeu, lieux, noter, presse, verifier, T_MENAGE};
use smooth_compose::*;
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{ClientToScreen, MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, IAccessible};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sorte {
    Emojis,
    Presse,
}
/// Ce qui part vers la fenêtre où l'on écrivait.
pub enum Envoi {
    Ecrire(String),
    /// Cette entrée de l'historique.
    Coller(u64),
}
/// Ce qu'il faut faire après un geste.
pub enum Suite {
    Rien,
    Peindre,
    /// Le même, refait : il change de taille.
    Refaire,
    Fermer,
    Envoyer(Envoi),
}
/// Le contenu d'un panneau. Il ne connaît ni sa fenêtre, ni celle où l'on écrit.
pub trait Page {
    fn dim(&self) -> (f32, f32);
    /// Peint, et dit où sont les endroits qui se cliquent. `survol` : celui sous la souris.
    fn peindre(&mut self, p: &mut Painter, pal: &Palette, survol: Option<u32>) -> Vec<(Rect, u32)>;
    fn touche(&mut self, k: VIRTUAL_KEY, ctrl: bool, maj: bool) -> Suite;
    fn lettre(&mut self, _: char) -> Suite {
        Suite::Rien
    }
    fn clic(&mut self, quoi: u32, maj: bool) -> Suite;
    fn molette(&mut self, crans: i32) -> Suite;
}

struct Ouvert {
    sorte: Sorte,
    page: Box<dyn Page>,
    p: Plaquette,
    /// La fenêtre où l'on écrivait. 0 : aucune.
    cible: isize,
    /// La ligne où l'on écrivait, à l'écran.
    ancre: RECT,
    k: f32,
    pal: Palette,
    zones: Vec<(Rect, u32)>,
    survol: Option<u32>,
    appui: Option<u32>,
    /// Où était la souris à l'ouverture : tant qu'elle n'a pas bougé, elle ne montre rien du doigt.
    souris: Option<POINT>,
    molette: i32,
    /// Elle a eu le clavier : si une autre fenêtre le prend, elle se ferme.
    active: bool,
}
/// La fenêtre du panneau ouvert, pour les fils qui préparent ce qu'il montre.
static OUVERTE: AtomicIsize = AtomicIsize::new(0);
const M_PEINDRE: u32 = WM_APP + 1;
/// Quelque chose est arrivé d'un autre fil.
pub fn repeindre() {
    let f = OUVERTE.load(Ordering::Relaxed);
    if f != 0 {
        let _ = unsafe { PostMessageW(Some(h(f)), M_PEINDRE, WPARAM(0), LPARAM(0)) };
    }
}
thread_local! {
    static ICI: RefCell<Option<Ouvert>> = const { RefCell::new(None) };
}

/// Windows + point ou Windows + V. Un second appui referme.
pub fn basculer(sorte: Sorte) -> Result<()> {
    let avant = fermer(true);
    if avant.is_some_and(|a| a.0 == sorte) {
        return Ok(());
    }
    let mut cible = avant.map_or_else(|| unsafe { GetForegroundWindow() }.0 as isize, |a| a.1);
    if au_bureau(h(cible)) {
        cible = 0;
    } else if fenetres::a_nous(h(cible)) {
        // La recherche ou un panneau de la barre : la dernière fenêtre d'avant.
        cible = avec(chef(), |b| b.c.recentes.borrow().first().copied()).flatten().unwrap_or(0);
    }
    // Réduite, elle prendrait ce qu'on lui écrit sans que rien ne se voie.
    if !fenetres::visible(cible) {
        cible = 0;
    }
    montrer(sorte, cible, None)
}
fn montrer(sorte: Sorte, cible: isize, ancre: Option<RECT>) -> Result<()> {
    let mut souris = POINT::default();
    let _ = unsafe { GetCursorPos(&mut souris) };
    let ancre = ancre.or_else(|| curseur(cible)).unwrap_or(RECT { left: souris.x, top: souris.y, right: souris.x, bottom: souris.y + 18 });
    let ici = POINT { x: ancre.left, y: (ancre.top + ancre.bottom) / 2 };
    let m = unsafe { MonitorFromPoint(ici, MONITOR_DEFAULTTONEAREST) };
    let (k, e) = (capture::echelle(m), en_rect(infos(m).rcWork));
    let mut page: Box<dyn Page> = match sorte {
        Sorte::Emojis => Box::new(emojis::Emojis::nouveau()),
        Sorte::Presse => Box::new(presse::Presse::nouveau()),
    };
    let Some(pret) = avec(barre_a(ici), |b| {
        let _ = (b.fermer_apercu(), b.fermer_panneau(), b.fermer_recherche(), b.fermer_bascule());
        let style = b.style.clone_leger().ok_or_else(Error::empty)?;
        let dim = page.dim();
        let (l, ht, bord) = ((dim.0 * k).round(), (dim.1 * k).round(), (MARGE * k).round());
        let (x, y) = poser((ancre.left as f32, ancre.top as f32, ancre.bottom as f32), (l, ht), e, k);
        let place = rect(x - bord, y - bord, l + 2.0 * bord, ht + 2.0 * bord);
        let titre = if sorte == Sorte::Emojis { w!("Barre Opti Monor - émojis") } else { w!("Barre Opti Monor - presse-papiers") };
        let mut p = Plaquette::nouvelle(&b.gfx, titre, true)?;
        // Le fond d'écran n'est préparé que près de la barre : ce morceau-là est montré derrière.
        let bande = b.decor.bande();
        let vu = rect(entre(place.x, bande.x, (bande.right() - place.w).max(bande.x)), bande.y, place.w, bande.h);
        p.regarde = Some(vu);
        p.poser(place, &b.gfx, &b.decor, &style, &b.palette)?;
        let but = Shape { rect: rect(bord, bord, l, ht), radius: 20.0 * k };
        // Un geste du clavier : là tout de suite, sans mouvement.
        p.verre.move_to(but, None)?;
        p.verre.pin(&p.boite, l, ht)?;
        // Presque toujours posé sur une fenêtre : le verre est épais, le texte se lit.
        (p.bord.voile, p.bord.couvert) = (1.0, true);
        let matiere = b.decor.matiere(1.0, true, &b.palette);
        if let Some(t) = p.bord.travail(but.rect, but.radius, k, b.decor.serie, matiere) {
            let (doux, net) = b.decor.vue((vu.x, vu.y));
            verre::eclairer(vec![t], &doux, &net);
            p.bord.poser(&p.verre, but.rect, &matiere)?;
        }
        let zones = peindre(&p, page.as_mut(), k, &b.palette, None)?;
        p.s.prendre(&[(but.rect, but.radius)]);
        Ok::<_, Error>((p, b.palette, zones))
    }) else {
        return Ok(());
    };
    let (mut p, pal, zones) = pret?;
    let f = p.s.saisie;
    unsafe { SetWindowLongPtrW(f, GWLP_WNDPROC, fenetre as *const () as isize) };
    p.verre.show()?;
    p.bord.suivre(&p.verre, false)?;
    p.ouverte = true;
    p.s.montrer(true);
    ICI.with(|i| *i.borrow_mut() = Some(Ouvert { sorte, page, p, cible, ancre, k, pal, zones, survol: None, appui: None, souris: Some(souris), molette: 0, active: false }));
    OUVERTE.store(f.0 as isize, Ordering::Relaxed);
    // Ce qui est arrivé avant que la fenêtre soit connue.
    repeindre();
    #[cfg(feature = "scenario")]
    if crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(());
    }
    let active = jeu::donner_le_clavier(f);
    let _ = unsafe { SetFocus(Some(f)) };
    ICI.with(|i| i.borrow_mut().as_mut().map(|o| o.active = active));
    if !active {
        noter("le panneau ouvert au clavier n'a pas reçu le clavier");
    }
    Ok(())
}
/// Sous la ligne où l'on écrit, au-dessus s'il n'y a pas la place, à côté si l'écran est trop petit, et toujours en entier dessus.
fn poser(ancre: (f32, f32, f32), dim: (f32, f32), e: Rect, k: f32) -> (f32, f32) {
    let jour = 8.0 * k;
    let (dessous, dessus) = (ancre.2 + jour + dim.1 <= e.bottom() - jour, ancre.1 - jour - dim.1 >= e.y + jour);
    if !dessous && !dessus {
        // La ligne reste lisible : ce qui vient d'être écrit est à gauche du trait.
        let droite = ancre.0 + 3.0 * jour;
        let x = if droite + dim.0 + jour <= e.right() { droite } else { ancre.0 - 3.0 * jour - dim.0 };
        return (entre(x, e.x + jour, e.right() - dim.0 - jour).round(), entre(ancre.2 - dim.1 / 2.0, e.y + jour, e.bottom() - dim.1 - jour).round());
    }
    let y = if dessous { ancre.2 + jour } else { ancre.1 - jour - dim.1 };
    (entre(ancre.0 - 20.0 * k, e.x + jour, e.right() - dim.0 - jour).round(), entre(y, e.y + jour, e.bottom() - dim.1 - jour).round())
}
/// Le trait qui clignote dans cette fenêtre, à l'écran. Beaucoup de programmes le dessinent eux-mêmes, et ne le disent pas toujours.
fn curseur(cible: isize) -> Option<RECT> {
    if cible == 0 || unsafe { IsHungAppWindow(h(cible)) }.as_bool() {
        return None;
    }
    let bon = |r: &RECT| {
        let f = fenetres::place(cible);
        r.bottom > r.top && r.left >= f.left && r.left <= f.right && r.top >= f.top && r.bottom <= f.bottom + 4
    };
    unsafe {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(GetWindowThreadProcessId(h(cible), None), &mut g).ok()?;
        if !g.hwndCaret.is_invalid() {
            let (mut a, mut b) = (POINT { x: g.rcCaret.left, y: g.rcCaret.top }, POINT { x: g.rcCaret.right, y: g.rcCaret.bottom });
            let _ = (ClientToScreen(g.hwndCaret, &mut a), ClientToScreen(g.hwndCaret, &mut b));
            let r = RECT { left: a.x, top: a.y, right: b.x, bottom: b.y };
            if bon(&r) {
                return Some(r);
            }
        }
        // Les navigateurs et d'autres le disent seulement aux outils d'accessibilité.
        let f = if g.hwndFocus.is_invalid() { h(cible) } else { g.hwndFocus };
        let mut a: Option<IAccessible> = None;
        AccessibleObjectFromWindow(f, OBJID_CARET.0 as u32, &IAccessible::IID, &mut a as *mut _ as _).ok()?;
        let (mut x, mut y, mut l, mut ht) = (0, 0, 0, 0);
        a?.accLocation(&mut x, &mut y, &mut l, &mut ht, &VARIANT::from(0i32)).ok()?;
        Some(RECT { left: x, top: y, right: x + l, bottom: y + ht }).filter(bon)
    }
}
fn peindre(p: &Plaquette, page: &mut dyn Page, k: f32, pal: &Palette, survol: Option<u32>) -> Result<Vec<(Rect, u32)>> {
    let (dim, mut zones) = (page.dim(), vec![]);
    p.calque.paint(dim.0, dim.1, k, |p| zones = page.peindre(p, pal, survol))?;
    Ok(zones)
}
/// Referme, et rend le clavier si on le demande. Donne ce qui était ouvert, et la fenêtre où l'on écrivait.
fn fermer(rendre: bool) -> Option<(Sorte, isize)> {
    let mut o = ICI.with(|i| i.try_borrow_mut().ok()?.take())?;
    OUVERTE.store(0, Ordering::Relaxed);
    // D'abord l'autre fenêtre : tant que nous sommes devant, Windows nous laisse la choisir.
    if rendre && o.cible != 0 && unsafe { GetForegroundWindow() } == o.p.s.saisie {
        let _ = unsafe { SetForegroundWindow(h(o.cible)) };
    }
    verifier("panneau", o.p.disparaitre());
    let r = (o.sorte, o.cible);
    drop(o);
    // Ce qui vient d'être lâché est rendu à Windows un peu après.
    unsafe { SetTimer(Some(chef()), T_MENAGE, 1500, None) };
    Some(r)
}
fn suivre(s: Suite) -> Result<()> {
    match s {
        Suite::Rien => Ok(()),
        Suite::Peindre => ICI.with(|i| match i.try_borrow_mut().ok().as_deref_mut() {
            Some(Some(o)) => {
                o.zones = peindre(&o.p, o.page.as_mut(), o.k, &o.pal, o.survol)?;
                Ok(())
            }
            _ => Ok(()),
        }),
        Suite::Refaire => {
            let ancre = ICI.with(|i| i.try_borrow().ok().and_then(|i| i.as_ref().map(|o| o.ancre)));
            fermer(true).map_or(Ok(()), |(sorte, cible)| montrer(sorte, cible, ancre))
        }
        Suite::Fermer => {
            fermer(true);
            Ok(())
        }
        Suite::Envoyer(e) => {
            if let Some((_, cible)) = fermer(true) {
                // À part : la barre n'attend ni l'autre fenêtre, ni le presse-papiers.
                std::thread::spawn(move || envoyer(e, cible));
            }
            Ok(())
        }
    }
}
/// L'écrit dans la fenêtre d'avant. Ce qui n'a pas pu se faire est toujours dit.
fn envoyer(e: Envoi, cible: isize) {
    let protegee = cible != 0 && droits::protegee(h(cible));
    let mot = match &e {
        Envoi::Ecrire(_) if cible == 0 => t("Clique d'abord là où tu veux écrire"),
        Envoi::Ecrire(_) if protegee => t("Cette fenêtre est ouverte en administrateur : Windows refuse qu'on y écrive à ta place"),
        Envoi::Ecrire(s) => match attendre(cible) && taper(&en_touches(s)) {
            true => return,
            false => t("L'émoji n'a pas pu être écrit : clique là où tu écris, et recommence"),
        },
        Envoi::Coller(n) if !presse::remettre(*n) => t("Un autre programme tient le presse-papiers : recommence"),
        Envoi::Coller(_) if cible == 0 => t("Copié : Ctrl + V le colle où tu veux"),
        Envoi::Coller(_) if protegee => t("Copié. Cette fenêtre est ouverte en administrateur : appuie toi-même sur Ctrl + V"),
        Envoi::Coller(_) => match attendre(cible) && taper(&[une(VK_CONTROL, false), une(VK_V, false), une(VK_V, true), une(VK_CONTROL, true)]) {
            true => return,
            false => t("Copié. Clique là où tu écris, puis Ctrl + V"),
        },
    };
    capture::dire_a_part(mot);
}
/// La fenêtre a le clavier, et la personne ne tient plus aucune touche qui changerait les nôtres.
fn attendre(cible: isize) -> bool {
    let fin = Instant::now() + Duration::from_millis(1500);
    let devant = || unsafe { GetForegroundWindow() }.0 as isize == cible;
    // Elle est devant avant que son champ de texte ait repris le clavier : ce qui part entre les deux se perd. Quelques programmes ne disent
    // jamais où il est : ils ne sont pas attendus longtemps.
    let assez = Instant::now() + Duration::from_millis(300);
    let champ = || {
        let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        Instant::now() > assez || unsafe { GetGUIThreadInfo(0, &mut g) }.is_ok() && !g.hwndFocus.is_invalid()
    };
    while Instant::now() < fin {
        if devant() && champ() && ![VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0) {
            // Le temps que son champ de texte reprenne le clavier.
            std::thread::sleep(Duration::from_millis(60));
            return devant();
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    false
}
/// Un texte en touches : chaque signe tel quel, sans passer par le presse-papiers.
fn en_touches(s: &str) -> Vec<INPUT> {
    let une = |c, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: c, dwFlags: KEYEVENTF_UNICODE | f, ..Default::default() } } };
    s.encode_utf16().flat_map(|c| [une(c, KEYBD_EVENT_FLAGS(0)), une(c, KEYEVENTF_KEYUP)]).collect()
}

extern "system" fn fenetre(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let tenue = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    // Rien pendant qu'elle se ferme ou se dessine : Windows peut rappeler la fenêtre au milieu d'un appel.
    let page = |g: &mut dyn FnMut(&mut Ouvert) -> Suite| ICI.with(|i| i.try_borrow_mut().ok().and_then(|mut i| i.as_mut().map(g)));
    // Ce qui est sous la souris. Les petits boutons sont donnés après la ligne qui les porte.
    let vise = |o: &Ouvert| {
        let mut p = POINT { x: (l.0 & 0xffff) as i16 as i32, y: (l.0 >> 16 & 0xffff) as i16 as i32 };
        let _ = unsafe { ClientToScreen(f, &mut p) };
        let (x, y) = o.p.dedans(p, o.k);
        o.zones.iter().rev().find(|z| z.0.contains(x, y)).map(|z| z.1)
    };
    let suite = match m {
        WM_KEYDOWN => page(&mut |o| o.page.touche(VIRTUAL_KEY(w.0 as u16), tenue(VK_CONTROL), tenue(VK_SHIFT))),
        WM_CHAR => char::from_u32(w.0 as u32).filter(|c| !c.is_control()).and_then(|c| page(&mut |o| o.page.lettre(c))),
        WM_ACTIVATE if w.0 & 0xffff == WA_INACTIVE as usize => {
            if page(&mut |o| if o.active { Suite::Fermer } else { Suite::Rien }).is_some_and(|s| matches!(s, Suite::Fermer)) {
                fermer(false);
            }
            return LRESULT(0);
        }
        WM_MOUSEMOVE | WM_MOUSELEAVE => page(&mut |o| {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            if o.souris.is_some_and(|s| s == p) {
                return Suite::Rien;
            }
            o.souris = None;
            if m == WM_MOUSEMOVE {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: f, ..Default::default() };
                let _ = unsafe { TrackMouseEvent(&mut t) };
            }
            let s = if m == WM_MOUSEMOVE { vise(o) } else { None };
            if std::mem::replace(&mut o.survol, s) == s { Suite::Rien } else { Suite::Peindre }
        }),
        WM_LBUTTONDOWN => page(&mut |o| {
            o.appui = vise(o);
            Suite::Rien
        }),
        WM_LBUTTONUP => page(&mut |o| {
            let s = vise(o);
            o.appui.take().filter(|a| Some(*a) == s).map_or(Suite::Rien, |a| o.page.clic(a, tenue(VK_SHIFT)))
        }),
        WM_MOUSEWHEEL => page(&mut |o| {
            o.molette += (w.0 >> 16) as i16 as i32;
            let crans = o.molette / WHEEL_DELTA as i32;
            o.molette -= crans * WHEEL_DELTA as i32;
            if crans == 0 { Suite::Rien } else { o.page.molette(crans) }
        }),
        WM_SETCURSOR => {
            unsafe { SetCursor(LoadCursorW(None, IDC_ARROW).ok()) };
            return LRESULT(1);
        }
        M_PEINDRE => Some(Suite::Peindre),
        // L'écran a changé : il n'est plus à sa place.
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_CLOSE => Some(Suite::Fermer),
        _ => return unsafe { DefWindowProcW(f, m, w, l) },
    };
    if let Some(s) = suite {
        verifier("panneau", suivre(s));
    }
    LRESULT(0)
}

// --------------------------------------------------------------- Ce qui se garde ------

fn fichier() -> std::path::PathBuf {
    lieux::donnees().join("saisie.tsv")
}
pub fn garde(cle: &str) -> Option<String> {
    std::fs::read_to_string(fichier()).ok()?.lines().find_map(|l| l.split_once('\t').filter(|l| l.0 == cle).map(|l| l.1.to_string()))
}
pub fn garder(cle: &str, v: &str) {
    let avant = std::fs::read_to_string(fichier()).unwrap_or_default();
    let mut s: String = avant.lines().filter(|l| l.split_once('\t').is_some_and(|l| l.0 != cle)).flat_map(|l| [l, "\n"]).collect();
    s += &format!("{cle}\t{v}\n");
    if let Err(e) = std::fs::write(fichier(), s) {
        noter(&format!("saisie.tsv non gardé : {e}"));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn toujours_en_entier() {
        let (e, d) = (rect(0.0, 0.0, 1920.0, 1040.0), (384.0, 420.0));
        // Sous la ligne, puis au-dessus près du bas.
        assert_eq!(poser((500.0, 300.0, 320.0), d, e, 1.0), (480.0, 328.0));
        assert_eq!(poser((500.0, 900.0, 920.0), d, e, 1.0), (480.0, 472.0));
        // Trop petit pour les deux : à côté, la ligne reste visible.
        let petit = rect(0.0, 0.0, 1366.0, 720.0);
        assert_eq!(poser((300.0, 360.0, 380.0), d, petit, 1.0), (324.0, 170.0));
        assert_eq!(poser((1200.0, 360.0, 380.0), d, petit, 1.0), (792.0, 170.0));
        for (x, y) in [(-50.0, -50.0), (1915.0, 1035.0), (0.0, 500.0), (900.0, 2000.0)] {
            for e in [e, rect(-1280.0, 200.0, 1280.0, 440.0)] {
                let (a, b) = poser((x, y, y + 20.0), d, e, 1.0);
                assert!(a >= e.x && a + d.0 <= e.right() && b >= e.y && b + d.1 <= e.bottom(), "{x} {y} : {a} {b}");
            }
        }
    }
    #[test]
    fn emoji_en_touches() {
        let v = en_touches("👍🏽");
        assert_eq!(v.len(), 8);
        let c: Vec<u16> = v.iter().step_by(2).map(|i| unsafe { i.Anonymous.ki.wScan }).collect();
        assert_eq!(String::from_utf16_lossy(&c), "👍🏽");
    }
}
