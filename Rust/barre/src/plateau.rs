//! Toutes les icônes près de l'heure, même celles rangées derrière la flèche, pendant que la barre remplace celle de Windows.
//!
//! Les programmes donnent leurs icônes à la fenêtre nommée « Shell_TrayWnd » : une fenêtre de ce nom, invisible et devant celle de
//! l'Explorateur, les reçoit donc d'abord. Tout est transmis tel quel à l'Explorateur, qui garde ainsi sa liste à jour : quand la barre
//! rend sa place, aucune icône ne manque. La forme de ces messages est décrite par ManagedShell (Apache-2.0) ; aucun code n'en vient.
use crate::avis::{fiches_de_windows, Avis, Clic, Fiche, Source};
use crate::explorateur::barres;
use crate::noter;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{SHAllocShared, SHFreeShared, SHLockShared, SHUnlockShared};
use windows::Win32::UI::WindowsAndMessaging::*;

const SIGNATURE: u32 = 0x3475_3423;
/// Ce que porte un message : `NIF_*` et `NIM_*` de Microsoft.
const AJOUTER: u32 = 0;
const CHANGER: u32 = 1;
const RETIRER: u32 = 2;
const VERSION: u32 = 4;

/// Une icône telle que son programme la décrit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icone {
    pub f: isize,
    pub numero: u32,
    pub guid: Option<GUID>,
    pub message: u32,
    pub version: u32,
    pub texte: String,
    pub cachee: bool,
    pub image: Option<(u32, Arc<Vec<u8>>)>,
    pub chemin: String,
}

#[derive(Default)]
struct Etat {
    chef: isize,
    icones: Vec<Icone>,
    /// Où chacune est montrée à l'écran, pour les programmes qui le demandent.
    places: HashMap<(isize, u32), RECT>,
    prevenu: bool,
    /// Fenêtres qui changent une icône que nous n'avons jamais reçue.
    inconnues: HashSet<isize>,
    /// Celles à qui on l'a déjà redemandée.
    redemandees: HashSet<isize>,
    /// Ce que Windows sait de chaque icône : relu seulement quand il le change.
    fiches: Option<Vec<Fiche>>,
    /// Ce que la barre de Windows montrait juste avant, jusqu'à la comparaison.
    avant: Vec<Connue>,
    /// Celles dont le programme n'a pas redonné l'icône : montrées telles que Windows les a gardées.
    absentes: Vec<Connue>,
}
/// Une icône que la barre de Windows montrait.
struct Connue {
    f: isize,
    numero: u32,
    guid: Option<GUID>,
    avis: Avis,
}
impl Connue {
    fn est(&self, f: isize, numero: u32, guid: Option<GUID>) -> bool {
        match (self.guid, guid) {
            (Some(a), Some(b)) => a == b,
            (None, None) => self.f == f && self.numero == numero,
            _ => false,
        }
    }
    fn vit(&self) -> bool {
        unsafe { IsWindow(Some(HWND(self.f as _))) }.as_bool()
    }
}
thread_local! { static ICI: RefCell<Etat> = RefCell::default(); }

/// Ce qui distingue notre fenêtre de celle de l'Explorateur, même vue d'un autre programme.
const MARQUE: PCWSTR = w!("OptiMonor.Plateau");
pub fn a_nous(f: HWND) -> bool {
    !unsafe { GetPropW(f, MARQUE) }.is_invalid()
}
/// La fenêtre d'icônes ouverte sur ce bureau, par ce programme ou un autre : une barre remplace celle de Windows.
pub fn ouvert() -> Option<HWND> {
    let mut f = HWND::default();
    while let Ok(x) = unsafe { FindWindowExW(None, Some(f), w!("Shell_TrayWnd"), None) } {
        if a_nous(x) {
            return Some(x);
        }
        f = x;
    }
    None
}
/// Tant qu'il existe, les icônes sont suivies.
pub struct Plateau(());
// La fenêtre, ou zéro : effacée le temps qu'un Explorateur neuf s'installe.
thread_local! { static FENETRE: Cell<isize> = const { Cell::new(0) }; }
impl Plateau {
    pub fn ouvrir(chef: HWND) -> Result<Plateau> {
        // Tant que c'est encore elle qui répond. Celles de l'Explorateur (son, réseau) sont déjà dans la barre.
        let avant = if crate::interface::tenue() || barres().is_empty() { None } else { crate::avis::chez_windows(600) };
        let avant = avant.unwrap_or_default().into_iter().filter(|(a, ..)| a.double.is_none()).map(|(avis, f, i)| Connue { f, numero: i.numero, guid: i.guid, avis: Avis { rangee: !i.montree, ..avis } }).collect();
        ouvrir_la_fenetre()?;
        ICI.with(|i| *i.borrow_mut() = Etat { chef: chef.0 as isize, avant, ..Default::default() });
        MANQUES.store(0, Ordering::Relaxed);
        Ok(Plateau(()))
    }
    /// Les programmes parlent à la première fenêtre de ce nom : elle doit rester devant celle de l'Explorateur.
    pub fn rester_devant(&self) {
        let ici = HWND(FENETRE.get() as _);
        if !ici.is_invalid() && unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok_and(|f| f != ici) {
            let _ = unsafe { SetWindowPos(ici, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }
}
fn ouvrir_la_fenetre() -> Result<()> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let c = WNDCLASSW { lpfnWndProc: Some(recevoir), hInstance: module.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&c); // déjà connue si on a déjà remplacé une fois
        let r = barres().first().and_then(|f| { let mut r = RECT::default(); GetWindowRect(HWND(*f as _), &mut r).ok().map(|_| r) }).unwrap_or_default();
        let f = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(module.into()), None)?;
        // Un programme ordinaire doit pouvoir nous parler même si Opti Monor a été ouvert en administrateur.
        let _ = ChangeWindowMessageFilterEx(f, WM_COPYDATA, MSGFLT_ALLOW, None);
        FENETRE.set(f.0 as isize);
        let _ = (crate::taches::ouvrir(f), crate::repere::ouvrir(f));
        // Sans cette marque, notre fenêtre passerait pour la barre de Windows.
        if let Err(e) = SetPropW(f, MARQUE, Some(HANDLE(1 as _))) {
            fermer_la_fenetre();
            return Err(e);
        }
    }
    Ok(())
}
fn fermer_la_fenetre() {
    let f = HWND(FENETRE.replace(0) as _);
    if !f.is_invalid() {
        let _ = unsafe { DestroyWindow(f) };
    }
    EN_ATTENTE.with(|e| *e.borrow_mut() = EnAttente::default());
}
/// Un Explorateur neuf va s'ouvrir. En s'installant, il se parle à lui-même par la première fenêtre de ce nom : si c'est la nôtre, il lui
/// arrive de ne jamais finir (ni son, ni réseau, ni bureau connu des autres programmes). La nôtre s'efface donc, et revient ensuite.
pub fn laisser_naitre() {
    if FENETRE.get() == 0 {
        return;
    }
    fermer_la_fenetre();
    let depuis = Instant::now();
    DEPUIS.set(Some(depuis));
    unsafe { SetTimer(None, 0, 250, Some(revenir)) };
}
// Quand la nôtre s'est effacée.
thread_local! { static DEPUIS: Cell<Option<Instant>> = const { Cell::new(None) }; }
const INSTALLE: i64 = 6;
extern "system" fn revenir(_: HWND, _: u32, minuterie: usize, _: u32) {
    let Some(depuis) = DEPUIS.get() else {
        let _ = unsafe { KillTimer(None, minuterie) };
        return;
    };
    let pret = barres().first().is_some_and(|f| crate::traycompact::age(crate::interface::programme(HWND(*f as _))).is_some_and(|a| a >= INSTALLE));
    if !pret && !crate::interface::tenue() && depuis.elapsed() < Duration::from_secs(30) {
        return;
    }
    let _ = unsafe { KillTimer(None, minuterie) };
    DEPUIS.set(None);
    match ouvrir_la_fenetre() {
        // Ce que les programmes ont dit entre-temps est allé à lui seul.
        Ok(()) => demander_les_icones(),
        Err(e) => noter(&format!("icônes près de l'heure : {e}")),
    }
}
impl Drop for Plateau {
    fn drop(&mut self) {
        fermer_la_fenetre();
        DEPUIS.set(None);
        ICI.with(|i| *i.borrow_mut() = Etat::default());
    }
}
/// Le message par lequel Windows dit aux programmes que la barre vient de naître : chacun redonne ses icônes.
pub fn demander_les_icones() {
    let _ = unsafe { SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0)) };
}

/// Un programme occupé au mauvais moment n'a pas entendu : son icône manquerait. Ceux dont Windows connaît une icône, qui tournent et
/// qui n'en ont donné aucune, sont redemandés un par un. Rend leur nombre.
pub fn redemander_les_manquantes(tous: bool) -> usize {
    let programme = |f: isize| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(HWND(f as _), Some(&mut pid)) };
        pid
    };
    let (la, inconnues) = ICI.with(|i| {
        let Ok(mut e) = i.try_borrow_mut() else { return Default::default() };
        let la: HashSet<u32> = e.icones.iter().map(|i| programme(i.f)).collect();
        let inconnues: HashSet<u32> = std::mem::take(&mut e.inconnues).into_iter().map(programme).collect();
        (la, inconnues)
    });
    if !tous && inconnues.is_subset(&la) {
        return 0;
    }
    let connus: HashSet<String> = if tous { fiches_de_windows().into_iter().map(|f| f.chemin.to_lowercase()).collect() } else { HashSet::new() };
    let explorateur = barres().first().map_or(0, |f| programme(*f));
    let mut voulus: HashMap<u32, bool> = HashMap::new();
    let mut combien = HashSet::new();
    for f in crate::fenetres::toutes() {
        let pid = programme(f);
        let voulu = *voulus.entry(pid).or_insert_with(|| {
            let attendue = |c: String| connus.contains(&c.to_lowercase()) || cfg!(feature = "scenario") && c.ends_with("faux-bureau.exe");
            pid != 0 && pid != explorateur && pid != std::process::id() && !la.contains(&pid) && (inconnues.contains(&pid) || tous && crate::fenetres::chemin(pid).is_some_and(attendue))
        });
        // Une fenêtre qui change son icône sans jamais la donner n'est redemandée qu'une fois.
        let neuve = || ICI.with(|i| i.try_borrow_mut().is_ok_and(|mut e| e.redemandees.insert(f)));
        if voulu && (tous || neuve()) {
            combien.insert(pid);
            let _ = unsafe { PostMessageW(Some(HWND(f as _)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0)) };
        }
    }
    combien.len()
}

/// Une fois les programmes redemandés : toutes les icônes d'avant sont-elles là ? Celles qui manquent sont montrées quand même.
pub fn comparer() {
    let dire = ICI.with(|i| {
        let mut e = i.try_borrow_mut().ok()?;
        let avant = std::mem::take(&mut e.avant);
        if avant.is_empty() {
            return None;
        }
        let combien = avant.len();
        let la = |c: &Connue| e.icones.iter().any(|i| c.est(i.f, i.numero, i.guid));
        let absentes: Vec<Connue> = avant.into_iter().filter(|c| c.vit() && !la(c)).collect();
        let noms: Vec<&str> = absentes.iter().map(|c| c.avis.chemin.rsplit('\\').next().unwrap_or_default()).collect();
        noter(&if noms.is_empty() { format!("icônes près de l'heure : les {combien} de Windows sont là") } else { format!("icônes près de l'heure : {} sur {combien} non redonnées par leur programme ({}), montrées telles que Windows les a gardées", noms.len(), noms.join(", ")) });
        let neuf = !absentes.is_empty();
        e.absentes = absentes;
        neuf.then(|| prevenir(&mut e)).flatten()
    });
    if let Some(chef) = dire {
        crate::rythme::prevenir(chef);
    }
}

/// Combien de messages l'Explorateur n'a pas reçus à temps depuis que la place est prise.
static MANQUES: AtomicU32 = AtomicU32::new(0);
pub fn manques() -> u32 {
    MANQUES.load(Ordering::Relaxed)
}
/// Le temps passé à attendre l'Explorateur, tous messages compris, dans la période en cours.
#[derive(Clone, Copy)]
struct Budget {
    depuis: Instant,
    pris: Duration,
}
const AU_PLUS: Duration = Duration::from_millis(200);
const PERIODE: Duration = Duration::from_secs(5);
impl Budget {
    /// Ce qu'on peut encore attendre. Dix programmes qui parlent d'un coup à un Explorateur figé ne figent pas la barre avec lui.
    fn reste(&mut self, la: Instant) -> Duration {
        if la - self.depuis > PERIODE {
            *self = Budget { depuis: la, pris: Duration::ZERO };
        }
        (AU_PLUS * 2).saturating_sub(self.pris).min(AU_PLUS)
    }
}
/// L'Explorateur n'est plus là : la réponse est la nôtre.
fn repondre_nous(f: HWND, o: &[u8]) -> Option<LRESULT> {
    if o.len() != 64 {
        return None;
    }
    let (quoi, la, pour) = (n4(o, 40), u64::from_le_bytes(o[48..56].try_into().unwrap()), n4(o, 56));
    let mut q = crate::bords::Question::lire(o)?;
    let mut nous = RECT::default();
    reperer();
    let _ = unsafe { GetWindowRect(f, &mut nous) };
    let r = crate::bords::repondre(quoi, &mut q, nous);
    if la != 0 {
        unsafe {
            let ici = HANDLE(la as usize as _);
            let p = SHLockShared(ici, pour) as *mut u8;
            if !p.is_null() {
                q.ecrire(std::slice::from_raw_parts_mut(p, 40));
                let _ = SHUnlockShared(p as _);
            }
        }
    }
    Some(LRESULT(r as isize))
}
/// Comment un message est arrivé, d'après `InSendMessageEx`.
#[derive(Debug, PartialEq)]
enum Voie {
    /// Posé dans la file : personne n'attend.
    Pose,
    /// Annoncé : l'autre n'attend pas de réponse non plus.
    Annonce,
    Attendu,
}
fn voie(f: u32) -> Voie {
    match f {
        ISMEX_NOSEND => Voie::Pose,
        f if f & (ISMEX_NOTIFY | ISMEX_CALLBACK) != 0 => Voie::Annonce,
        _ => Voie::Attendu,
    }
}
/// Ce que l'Explorateur s'est dit à lui-même en s'ouvrant, avant que sa barre existe : gardé, puis rendu dès qu'elle est là. C'est ainsi que
/// son bureau annonce à sa barre qu'il est prêt. Perdu, elle l'attend toujours : ni son, ni réseau, ni bureau connu des autres programmes.
#[derive(Default)]
struct EnAttente {
    depuis: Option<Instant>,
    messages: Vec<(u32, WPARAM, LPARAM)>,
}
const T_ATTENTE: usize = 1;
const ATTENTE: Duration = Duration::from_secs(30);
/// Sans l'Explorateur, ils viennent plutôt d'un programme quelconque : vite oubliés.
const ATTENTE_SANS_LUI: Duration = Duration::from_secs(5);
thread_local! { static EN_ATTENTE: RefCell<EnAttente> = RefCell::default(); }
fn garder(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> bool {
    let garde = EN_ATTENTE.with(|e| {
        let mut e = e.borrow_mut();
        if e.messages.len() >= 64 {
            return false;
        }
        e.depuis.get_or_insert_with(Instant::now);
        e.messages.push((m, w, l));
        true
    });
    garde && unsafe { SetTimer(Some(f), T_ATTENTE, if crate::interface::tenue() { 100 } else { 15 }, None) } != 0
}
/// La barre de Windows est-elle née ? Alors elle reçoit tout, dans l'ordre.
fn rendre_les_gardes(f: HWND) {
    let vraie = barres().first().copied();
    let sans_lui = crate::interface::tenue();
    let perdu = EN_ATTENTE.with(|e| e.borrow().depuis.is_none_or(|d| d.elapsed() > if sans_lui { ATTENTE_SANS_LUI } else { ATTENTE }));
    if vraie.is_none() && !perdu {
        return;
    }
    let _ = unsafe { KillTimer(Some(f), T_ATTENTE) };
    let v = EN_ATTENTE.with(|e| std::mem::take(&mut *e.borrow_mut())).messages;
    let quels = v.iter().map(|m| format!("{:#x}", m.0)).collect::<Vec<_>>().join(" ");
    let rendus = vraie.map_or(0, |b| v.into_iter().filter(|(m, w, l)| unsafe { PostMessageW(Some(HWND(b as _)), *m, *w, *l) }.is_ok()).count());
    if vraie.is_some() || !sans_lui {
        noter(&format!("{rendus} messages rendus à la barre de Windows, née après eux ({quels})"));
    }
}
/// La même demande, à la vraie barre de Windows, par la même voie et sans l'attendre longtemps.
fn transmettre(ici: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if crate::interface::tenue() {
        // Il redemandera toutes les icônes à son retour. Mais il est peut-être en train de revenir sans que nous l'ayons demandé.
        if a_transmettre(m) && voie(unsafe { InSendMessageEx(None) }) == Voie::Pose {
            garder(ici, m, w, l);
        }
        return LRESULT(0);
    }
    thread_local! { static BUDGET: Cell<Option<Budget>> = const { Cell::new(None) }; }
    let Some(f) = barres().first().copied() else {
        // Personne n'attend de réponse : elle l'aura en naissant.
        if m == WM_COPYDATA || voie(unsafe { InSendMessageEx(None) }) == Voie::Attendu || !garder(ici, m, w, l) {
            MANQUES.fetch_add(1, Ordering::Relaxed);
        }
        return LRESULT(0);
    };
    // Les gardés passent avant celui-ci.
    if EN_ATTENTE.with(|e| !e.borrow().messages.is_empty()) {
        rendre_les_gardes(ici);
    }
    // L'Explorateur se parle ainsi à lui-même en s'ouvrant, et trouve notre fenêtre avant la sienne. Un message posé qu'on lui enverrait en
    // attendant sa réponse lui interdirait d'appeler ses propres services pendant qu'il le traite : il s'arrêterait aussitôt (0x8001010D).
    let sans_attendre = match voie(unsafe { InSendMessageEx(None) }) {
        _ if m == WM_COPYDATA => None,
        Voie::Pose => Some(unsafe { PostMessageW(Some(HWND(f as _)), m, w, l) }),
        Voie::Annonce => Some(unsafe { SendNotifyMessageW(HWND(f as _), m, w, l) }),
        Voie::Attendu => None,
    };
    if let Some(r) = sans_attendre {
        if r.is_err() {
            MANQUES.fetch_add(1, Ordering::Relaxed);
        }
        return LRESULT(0);
    }
    let debut = Instant::now();
    let mut b = BUDGET.get().unwrap_or(Budget { depuis: debut, pris: Duration::ZERO });
    let reste = b.reste(debut).as_millis() as u32;
    let mut r = 0usize;
    // À bout de budget, il faut quand même qu'il réponde vite pour être entendu.
    let entendu = unsafe { SendMessageTimeoutW(HWND(f as _), m, w, l, SMTO_ABORTIFHUNG, reste.max(5), Some(&mut r)) }.0 != 0;
    if !entendu {
        MANQUES.fetch_add(1, Ordering::Relaxed);
    }
    b.pris += debut.elapsed();
    BUDGET.set(Some(b));
    LRESULT(if entendu { r as isize } else { 0 })
}

/// Une question sur les barres (`SHAppBarMessage`) attend sa réponse dans une mémoire que Windows a préparée pour le programme de la
/// première « Shell_TrayWnd » : le nôtre. L'Explorateur ne sait pas l'ouvrir. Il en reçoit donc une à lui, recopiée ensuite dans la première.
fn relayer(ici: HWND, o: &[u8], w: WPARAM) -> Option<LRESULT> {
    // APPBARDATA sur 40 octets, la demande, puis la mémoire (à 48) et le programme pour qui elle est faite (à 56).
    const TAILLE: usize = 40;
    if o.len() != 64 {
        return None;
    }
    let (la, pour) = (u64::from_le_bytes(o[48..56].try_into().unwrap()), n4(o, 56));
    if la == 0 || pour != std::process::id() {
        return None;
    }
    let f = barres().first().copied()?;
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(HWND(f as _), Some(&mut pid));
        let p = SHLockShared(HANDLE(la as usize as _), pour);
        if p.is_null() {
            return None;
        }
        let neuve = SHAllocShared(Some(p), TAILLE as u32, pid);
        let r = (!neuve.is_invalid()).then(|| {
            let mut copie: [u8; 64] = o.try_into().unwrap();
            copie[48..56].copy_from_slice(&(neuve.0 as usize as u64).to_le_bytes());
            copie[56..60].copy_from_slice(&pid.to_le_bytes());
            let c = COPYDATASTRUCT { dwData: 0, cbData: 64, lpData: copie.as_mut_ptr() as _ };
            let r = transmettre(ici, WM_COPYDATA, w, LPARAM(&c as *const _ as isize));
            let q = SHLockShared(neuve, pid);
            if !q.is_null() {
                std::ptr::copy_nonoverlapping(q as *const u8, p as *mut u8, TAILLE);
                let _ = SHUnlockShared(q);
            }
            let _ = SHFreeShared(neuve, pid);
            r
        });
        let _ = SHUnlockShared(p);
        r
    }
}

extern "system" fn recevoir(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COPYDATA => {
            let Some(c) = (unsafe { (l.0 as *const COPYDATASTRUCT).as_ref() }) else { return LRESULT(0) };
            let o = if c.lpData.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) } };
            // Où est cette icône ? Chez nous, puisque celle de Windows ne se voit plus.
            if c.dwData == 3 {
                if let Some(r) = ou_est(o) {
                    return LRESULT(r);
                }
            }
            if c.dwData == 0 && crate::interface::tenue() {
                return repondre_nous(f, o).unwrap_or_default();
            }
            let la_bas = if c.dwData == 0 { relayer(f, o, w) } else { None }.unwrap_or_else(|| transmettre(f, m, w, l));
            if c.dwData == 1 {
                if let Some(r) = Demande::lire(o).map(|d| {
                    let bulle = Bulle::lire(o, &d);
                    let r = appliquer(d);
                    bulle.into_iter().for_each(Bulle::dire);
                    r
                }) {
                    return LRESULT(r as isize);
                }
            }
            la_bas
        }
        // La touche Windows, ou un programme qui demande le menu Démarrer.
        WM_SYSCOMMAND if crate::interface::tenue() && w.0 & 0xfff0 == SC_TASKLIST as usize => {
            let _ = unsafe { PostMessageW(Some(crate::chef()), m, w, l) };
            LRESULT(0)
        }
        // Ce que des programmes envoient à la barre de Windows elle-même.
        WM_COMMAND if crate::interface::tenue() && crate::coulisses::commande(w.0 & 0xffff) => LRESULT(0),
        WM_COMMAND | WM_SYSCOMMAND => transmettre(f, m, w, l),
        crate::annonces::EPROUVER => {
            crate::annonces::eprouver();
            LRESULT(0)
        }
        SERVICE => {
            servir(f, w, l);
            LRESULT(0)
        }
        // « Puis-je montrer une notification ? » Sans réponse, des programmes n'en envoient plus.
        crate::notifications::QUESTION if crate::interface::tenue() => LRESULT(crate::notifications::reponse()),
        m if a_transmettre(m) => transmettre(f, m, w, l),
        WM_TIMER if w.0 == T_ATTENTE => {
            rendre_les_gardes(f);
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(f, m, w, l) },
    }
}
/// `SHEnableServiceObject` : un programme demande à la barre de Windows d'ouvrir ou de fermer un de ses services. La demande voyage dans une
/// mémoire faite pour nous, et que nous devons rendre : 300 demandes laissaient 300 noms dans une table commune à tout Windows, qui n'en a
/// que 16 000 (mesuré le 31/12/2026). L'Explorateur, s'il est là, en reçoit une à lui.
const SERVICE: u32 = WM_USER + 238;
fn servir(ici: HWND, w: WPARAM, l: LPARAM) {
    const TAILLE: u32 = 20;
    let (la, nous) = (HANDLE(l.0 as _), std::process::id());
    if l.0 == 0 {
        return;
    }
    unsafe {
        let p = SHLockShared(la, nous);
        if p.is_null() {
            return; // pas pour nous, ou n'importe quoi
        }
        if !crate::interface::tenue() {
            if let Some(b) = barres().first() {
                let neuve = SHAllocShared(Some(p), TAILLE, crate::interface::programme(HWND(*b as _)));
                if !neuve.is_invalid() {
                    transmettre(ici, SERVICE, w, LPARAM(neuve.0 as isize));
                }
            }
        }
        let _ = SHUnlockShared(p);
        let _ = SHFreeShared(la, nous);
    }
}
/// Les messages enregistrés par leur nom (à partir de 0xC000) sont envoyés à toutes les fenêtres : l'Explorateur les a déjà reçus.
fn a_transmettre(m: u32) -> bool {
    (WM_USER..0xC000).contains(&m)
}

/// Une demande de `Shell_NotifyIcon`, telle que Windows l'envoie : toujours sur 32 bits, quel que soit le programme.
#[derive(Debug, Default, PartialEq)]
struct Demande {
    quoi: u32,
    f: isize,
    numero: u32,
    quels: u32,
    message: u32,
    icone: u32,
    texte: String,
    etat: (u32, u32),
    version: u32,
    guid: Option<GUID>,
}
impl Demande {
    fn lire(o: &[u8]) -> Option<Demande> {
        let n = |a: usize| o.get(a..a + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        if n(0)? != SIGNATURE {
            return None;
        }
        let texte = |a: usize, max: usize| {
            let u: Vec<u16> = o.get(a..(a + max * 2).min(o.len())).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            String::from_utf16_lossy(&u)
        };
        let quels = n(20)?;
        let guid = (quels & 0x20 != 0).then(|| o.get(944..960)).flatten().map(|b| GUID::from_u128(((n4(b, 0) as u128) << 96) | ((u16::from_le_bytes([b[4], b[5]]) as u128) << 80) | ((u16::from_le_bytes([b[6], b[7]]) as u128) << 64) | u64::from_be_bytes(b[8..16].try_into().unwrap()) as u128));
        Some(Demande { quoi: n(4)?, f: n(12)? as i32 as isize, numero: n(16)?, quels, message: n(24)?, icone: n(28)?, texte: texte(32, 128), etat: (n(288).unwrap_or(0), n(292).unwrap_or(0)), version: n(808).unwrap_or(0), guid })
    }
}
fn n4(b: &[u8], a: usize) -> u32 {
    u32::from_le_bytes(b[a..a + 4].try_into().unwrap())
}

/// Ce qu'une icône veut dire à l'écran (`NIF_INFO`). Un texte vide retire la bulle.
#[derive(Debug, PartialEq)]
struct Bulle {
    f: isize,
    numero: u32,
    guid: Option<GUID>,
    titre: String,
    texte: String,
    drapeaux: u32,
    image: u32,
}
impl Bulle {
    fn lire(o: &[u8], d: &Demande) -> Option<Bulle> {
        const INFO: u32 = 0x10;
        if d.quels & INFO == 0 || !matches!(d.quoi, AJOUTER | CHANGER) || !crate::interface::tenue() {
            return None;
        }
        Self::de(o, d)
    }
    fn de(o: &[u8], d: &Demande) -> Option<Bulle> {
        let texte = |a: usize, max: usize| {
            let u: Vec<u16> = o.get(a..a + max * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            Some(String::from_utf16_lossy(&u))
        };
        // Son image à elle, seulement si elle en donne une ; sinon celle du programme suffit.
        const LA_SIENNE: u32 = 4;
        let drapeaux = n4(o.get(940..944)?, 0);
        let image = if drapeaux & 0xf == LA_SIENNE { o.get(960..964).map_or(0, |b| n4(b, 0)) } else { 0 };
        Some(Bulle { f: d.f, numero: d.numero, guid: d.guid, texte: texte(296, 256)?, titre: texte(812, 64)?, drapeaux, image })
    }
    /// Une fois l'icône rangée : c'est elle qui dit à quel programme rendre le clic.
    fn dire(self) {
        let i = ICI.with(|i| i.try_borrow().ok()?.icones.iter().find(|i| match (self.guid, i.guid) {
            (Some(a), Some(b)) => a == b,
            _ => (i.f, i.numero) == (self.f, self.numero),
        }).cloned());
        let Some(i) = i else { return };
        let image = pixels(HICON(self.image as i32 as isize as _)).map(|(c, px)| (c, c, px.to_vec()));
        crate::notifications::bulle(crate::notifications::Bulle { f: i.f, numero: i.numero, message: i.message, version: i.version }, &i.chemin, self.titre, self.texte, self.drapeaux, image);
    }
}

/// Range ce qu'un programme vient de dire. Vrai si la demande a un sens, comme le répondrait Windows.
fn appliquer(d: Demande) -> bool {
    const MESSAGE: u32 = 1;
    const IMAGE: u32 = 2;
    const TEXTE: u32 = 4;
    const ETAT: u32 = 8;
    let image = if d.quels & IMAGE != 0 && matches!(d.quoi, AJOUTER | CHANGER) { pixels(HICON(d.icone as i32 as isize as _)) } else { None };
    // Le programme en parle enfin : la vraie prend la place de l'image gardée, ou s'en va avec elle.
    let otee = ICI.with(|i| {
        let mut e = i.borrow_mut();
        let avant = e.absentes.len();
        e.absentes.retain(|c| !c.est(d.f, d.numero, d.guid));
        (e.absentes.len() != avant).then(|| prevenir(&mut e)).flatten()
    });
    let (r, dire) = ICI.with(|i| {
        let mut e = i.borrow_mut();
        let ou = e.icones.iter().position(|i| match (d.guid, i.guid) {
            (Some(a), Some(b)) => a == b,
            _ => i.f == d.f && i.numero == d.numero,
        });
        let (n, neuve) = match (d.quoi, ou) {
            (AJOUTER, None) => {
                e.fiches = None; // Windows vient peut-être de lui en faire une
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(HWND(d.f as _), Some(&mut pid)) };
                e.icones.push(Icone { f: d.f, numero: d.numero, guid: d.guid, chemin: crate::fenetres::chemin(pid).unwrap_or_default(), ..Default::default() });
                (e.icones.len() - 1, true)
            }
            // Un programme relancé redonne une icône à son nom : la nouvelle fenêtre remplace l'ancienne.
            (AJOUTER, Some(n)) if !unsafe { IsWindow(Some(HWND(e.icones[n].f as _))) }.as_bool() || e.icones[n].f != d.f => {
                (e.icones[n].f, e.icones[n].numero) = (d.f, d.numero);
                (n, true)
            }
            (AJOUTER | CHANGER, Some(n)) => (n, false),
            (RETIRER, Some(n)) => {
                let i = e.icones.remove(n);
                e.places.remove(&(i.f, i.numero));
                return (true, prevenir(&mut e));
            }
            (VERSION, Some(n)) => {
                e.icones[n].version = d.version;
                return (true, prevenir(&mut e));
            }
            // Inconnue ici : le programme l'ajoutera alors tout de suite, ou on la lui redemandera.
            (CHANGER | VERSION, None) => {
                e.inconnues.insert(d.f);
                return (false, None);
            }
            (_, None) => return (false, None),
            _ => return (true, None),
        };
        let avant = e.icones[n].clone();
        let i = &mut e.icones[n];
        if d.quels & MESSAGE != 0 {
            i.message = d.message;
        }
        if d.quels & TEXTE != 0 {
            i.texte = d.texte;
        }
        if d.quels & ETAT != 0 && d.etat.1 & 1 != 0 {
            i.cachee = d.etat.0 & 1 != 0;
        }
        if d.quels & IMAGE != 0 {
            i.image = image;
        }
        let change = neuve || *i != avant;
        // Déjà là : Windows répond non à un second ajout, et les programmes savent quoi en faire.
        (d.quoi != AJOUTER || neuve, if change { prevenir(&mut e) } else { None })
    });
    if let Some(chef) = dire.or(otee) {
        crate::rythme::prevenir(chef);
    }
    r
}
/// Dix icônes données d'un coup ne réveillent la barre qu'une fois.
fn prevenir(e: &mut Etat) -> Option<isize> {
    (!std::mem::replace(&mut e.prevenu, true)).then_some(e.chef)
}

/// La réponse à « où est cette icône ? » : un coin par question.
fn ou_est(o: &[u8]) -> Option<isize> {
    let n = |a: usize| o.get(a..a + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if n(0)? != SIGNATURE {
        return None;
    }
    let (quoi, f, numero) = (n(4)?, n(16)? as i32 as isize, n(20)?);
    let guid = o.get(24..40).filter(|b| b.iter().any(|x| *x != 0));
    ICI.with(|i| {
        let e = i.borrow();
        let i = e.icones.iter().find(|i| match (guid, i.guid) {
            (Some(b), Some(g)) => g.data1 == n4(b, 0) && g.data4 == b[8..16],
            _ => i.f == f && i.numero == numero,
        })?;
        let r = e.places.get(&(i.f, i.numero))?;
        let (x, y) = if quoi == 1 { (r.left, r.top) } else { (r.right, r.bottom) };
        Some(((y as u16 as u32) << 16 | x as u16 as u32) as i32 as isize)
    })
}
/// Où la barre vient de peindre ces icônes, en pixels de l'écran.
pub fn placer(v: &[(isize, u32, RECT)]) {
    ICI.with(|i| {
        if let Ok(mut e) = i.try_borrow_mut() {
            e.places = v.iter().map(|(f, n, r)| ((*f, *n), *r)).collect();
        }
    });
    reperer();
}
/// Les programmes qui cherchent la barre de Windows ou l'heure trouvent la nôtre.
pub fn reperer() {
    let autour = |a: RECT, b: RECT| RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) };
    let icones = ICI.with(|i| i.try_borrow().ok().and_then(|e| e.places.values().copied().reduce(autour)));
    crate::repere::suivre(HWND(FENETRE.get() as _), icones);
}

/// Un programme arrêté de force ne retire pas son icône. Vrai s'il y en avait.
fn balayer(e: &mut Etat) -> bool {
    let avant = e.icones.len();
    e.icones.retain(|i| unsafe { IsWindow(Some(HWND(i.f as _))) }.as_bool());
    let absentes = e.absentes.len();
    e.absentes.retain(Connue::vit);
    e.icones.len() != avant || e.absentes.len() != absentes
}
/// `fiches` : Windows a changé ce qu'il sait des icônes. Sinon, seulement chercher les programmes disparus. La barre est prévenue s'il y a du neuf.
pub fn verifier(fiches: bool) {
    let dire = ICI.with(|i| {
        let mut e = i.try_borrow_mut().ok()?;
        if fiches {
            e.fiches = None;
        }
        (balayer(&mut e) || fiches && !e.icones.is_empty()).then(|| prevenir(&mut e)).flatten()
    });
    if let Some(chef) = dire {
        crate::rythme::prevenir(chef);
    }
}

/// La liste pour la barre, dans l'ordre choisi dans Windows ; celles qu'il range derrière la flèche sont marquées.
pub fn liste() -> Vec<Avis> {
    let (icones, fiches, absentes) = ICI.with(|i| {
        let mut e = i.borrow_mut();
        e.prevenu = false;
        balayer(&mut e);
        // Une icône qui change toutes les secondes ne fait pas relire tout le registre à chaque fois.
        let fiches = e.fiches.get_or_insert_with(fiches_de_windows).clone();
        // Sans adresse où répondre : un clic ouvre le programme.
        let absentes: Vec<(usize, Avis)> = e.absentes.iter().map(|c| (fiches.iter().find(|f| f.numero == c.numero && f.guid == c.guid && f.chemin == c.avis.chemin).map_or(usize::MAX, |f| f.rang), Avis { source: Source::Programme { f: c.f, numero: c.numero, message: 0, version: 0 }, place: RECT::default(), ..c.avis.clone() })).collect();
        (e.icones.clone(), fiches, absentes)
    });
    let mut v: Vec<(usize, Avis)> = icones
        .into_iter()
        .filter(|i| !i.cachee)
        .map(|i| {
            let fiche = fiches.iter().find(|f| match (i.guid, f.guid) {
                (Some(a), Some(b)) => a == b,
                (None, None) => f.numero == i.numero && f.chemin.eq_ignore_ascii_case(&i.chemin),
                _ => false,
            });
            // Une icône que Windows ne connaît pas encore se montre : mieux vaut la voir une fois de trop.
            let rangee = fiche.is_some_and(|f| !f.montree);
            (fiche.map_or(usize::MAX, |f| f.rang), Avis { double: crate::avis::double(i.guid, &i.chemin, i.numero), id: format!("{:x}:{}", i.f, i.numero), chemin: i.chemin, texte: i.texte, image: i.image, place: RECT::default(), source: Source::Programme { f: i.f, numero: i.numero, message: i.message, version: i.version }, rangee })
        })
        .chain(absentes)
        .collect();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Ce que Windows enverrait au programme pour ce clic : message après message, dans l'ordre.
pub fn messages(c: Clic, version: u32) -> Vec<u32> {
    // `NIN_SELECT` et `WM_CONTEXTMENU` n'existent que depuis la version 3 du protocole.
    let recent = version >= 3;
    let (mut v, fin) = match c {
        Clic::Gauche => (vec![WM_LBUTTONDOWN, WM_LBUTTONUP], NIN_SELECT),
        Clic::Double => (vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP], NIN_SELECT),
        Clic::Milieu => (vec![WM_MBUTTONDOWN, WM_MBUTTONUP], 0),
        Clic::Droit => (vec![WM_RBUTTONDOWN, WM_RBUTTONUP], WM_CONTEXTMENU),
    };
    if recent && fin != 0 {
        v.push(fin);
    }
    v
}
const NIN_SELECT: u32 = WM_USER;
/// Ses deux paramètres, selon la version du protocole que le programme a demandée.
pub fn parametres(numero: u32, version: u32, m: u32, p: POINT) -> (WPARAM, LPARAM) {
    if version >= 4 {
        (WPARAM((p.x as u16 as usize) | (p.y as u16 as usize) << 16), LPARAM(((m & 0xffff) | (numero & 0xffff) << 16) as isize))
    } else {
        (WPARAM(numero as usize), LPARAM(m as isize))
    }
}
pub fn cliquer(f: isize, numero: u32, message: u32, version: u32, c: Clic, p: POINT) {
    let gardee = (message == 0).then(|| ICI.with(|i| i.try_borrow().ok()?.absentes.iter().find(|a| a.f == f && a.numero == numero).map(|a| a.avis.chemin.clone()))).flatten();
    if let Some(chemin) = gardee {
        if c != Clic::Droit {
            crate::fenetres::lancer(&chemin);
        }
        return;
    }
    let h = HWND(f as _);
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // Le programme doit pouvoir passer devant : son menu ne se fermerait pas sans ça.
        let _ = AllowSetForegroundWindow(pid);
        for m in messages(c, version) {
            let (w, l) = parametres(numero, version, m, p);
            if let Err(e) = PostMessageW(Some(h), message, w, l) {
                return noter(&format!("clic refusé par le programme de cette icône : {e}"));
            }
        }
    }
}

/// Les couleurs d'une icône, à sa taille, en BGRA prémultiplié.
pub fn pixels(i: HICON) -> Option<(u32, Arc<Vec<u8>>)> {
    if i.is_invalid() {
        return None;
    }
    unsafe {
        let mut d = ICONINFO::default();
        GetIconInfo(i, &mut d).ok()?;
        let lire = |b: HBITMAP| -> Option<(i32, i32, Vec<u8>)> {
            let mut x = BITMAP::default();
            if b.is_invalid() || GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut x as *mut _ as _)) == 0 || !(1..=256).contains(&x.bmWidth) || !(1..=512).contains(&x.bmHeight) {
                return None;
            }
            let (l, h) = (x.bmWidth, x.bmHeight);
            let mut px = vec![0u8; (l * h * 4) as usize];
            let mut e = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let dc = GetDC(None);
            let n = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr() as _), &mut e, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            (n > 0).then_some((l, h, px))
        };
        let (couleur, masque) = (lire(d.hbmColor), lire(d.hbmMask));
        let _ = (DeleteObject(d.hbmColor.into()), DeleteObject(d.hbmMask.into()));
        let (l, h, px) = assembler(couleur, masque?)?;
        // Au carré, centrée : quelques programmes donnent une image plus large que haute.
        let c = l.max(h);
        let mut o = vec![0u8; (c * c * 4) as usize];
        for y in 0..h {
            let (de, vers) = ((y * l * 4) as usize, (((y + (c - h) / 2) * c + (c - l) / 2) * 4) as usize);
            o[vers..vers + (l * 4) as usize].copy_from_slice(&px[de..de + (l * 4) as usize]);
        }
        Some((c as u32, Arc::new(o)))
    }
}
/// Une icône est faite de deux images : ses couleurs, et un masque pour celles qui n'ont pas de transparence à elles.
fn assembler(couleur: Option<(i32, i32, Vec<u8>)>, masque: (i32, i32, Vec<u8>)) -> Option<(i32, i32, Vec<u8>)> {
    let (ml, mh, m) = masque;
    match couleur {
        Some((l, h, mut px)) => {
            if px.iter().skip(3).step_by(4).any(|a| *a != 0) {
                for p in px.chunks_exact_mut(4) {
                    (0..3).for_each(|n| p[n] = (p[n] as u32 * p[3] as u32 / 255) as u8);
                }
            } else {
                for (n, p) in px.chunks_exact_mut(4).enumerate() {
                    let trou = (l, h) == (ml, mh) && m[n * 4] != 0;
                    p[3] = if trou { 0 } else { 255 };
                    if trou {
                        p[..3].fill(0);
                    }
                }
            }
            Some((l, h, px))
        }
        // Noir et blanc : le masque en haut, le dessin en bas.
        None => {
            let h = mh / 2;
            let n = (ml * h * 4) as usize;
            let mut px = m.get(n..2 * n)?.to_vec();
            for (p, m) in px.chunks_exact_mut(4).zip(m.chunks_exact(4)) {
                p[3] = if m[0] != 0 { 0 } else { 255 };
                if p[3] == 0 {
                    p[..3].fill(0);
                }
            }
            Some((ml, h, px))
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn demande(quoi: u32, f: u32, numero: u32, quels: u32, texte: &str) -> Vec<u8> {
        let mut o = vec![0u8; 964];
        let mut mettre = |a: usize, v: u32| o[a..a + 4].copy_from_slice(&v.to_le_bytes());
        mettre(0, SIGNATURE);
        mettre(4, quoi);
        mettre(12, f);
        mettre(16, numero);
        mettre(20, quels);
        mettre(24, 0x8001);
        mettre(808, 4);
        texte.encode_utf16().enumerate().for_each(|(n, c)| o[32 + n * 2..34 + n * 2].copy_from_slice(&c.to_le_bytes()));
        o
    }
    #[test]
    fn lire_une_demande() {
        let d = Demande::lire(&demande(1, 0x1234, 7, 5, "Bonjour é")).unwrap();
        assert_eq!((d.quoi, d.f, d.numero, d.message, d.texte.as_str(), d.guid), (1, 0x1234, 7, 0x8001, "Bonjour é", None));
        let mut o = demande(0, 1, 1, 0x20, "");
        o[944..960].copy_from_slice(&[0x67, 0x45, 0x23, 0x01, 0xab, 0x89, 0xef, 0xcd, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(Demande::lire(&o).unwrap().guid, Some(GUID::from_u128(0x01234567_89ab_cdef_0102030405060708)));
        assert_eq!(Demande::lire(&[0; 964]), None, "sans la signature, ce n'est pas une icône");
        assert_eq!(Demande::lire(&o[..20]), None, "un message coupé ne fait rien planter");
    }
    #[test]
    fn suivre_une_icone() {
        // La fenêtre du bureau existe toujours : elle tient lieu de programme.
        let f = unsafe { GetDesktopWindow() }.0 as usize as u32;
        let faire = |q, n, quels, t: &str| appliquer(Demande::lire(&demande(q, f, n, quels, t)).unwrap());
        assert!(!faire(CHANGER, 1, 4, "x"), "inconnue : le programme doit d'abord l'ajouter");
        assert!(faire(AJOUTER, 1, 5, "un") && faire(AJOUTER, 2, 5, "deux"));
        assert!(!faire(AJOUTER, 1, 5, "encore"), "deux fois la même");
        assert!(faire(CHANGER, 2, 4, "deux bis") && faire(VERSION, 2, 0, ""));
        let v = liste();
        assert_eq!(v.iter().map(|a| a.texte.as_str()).collect::<Vec<_>>(), ["encore", "deux bis"]);
        assert!(matches!(v[1].source, Source::Programme { version: 4, numero: 2, message: 0x8001, .. }), "{:?}", v[1].source);
        assert!(faire(RETIRER, 1, 0, "") && !faire(RETIRER, 1, 0, ""));
        assert_eq!(liste().len(), 1);
    }
    #[test]
    fn budget_commun() {
        let d = Instant::now();
        let mut b = Budget { depuis: d, pris: Duration::ZERO };
        assert_eq!(b.reste(d), AU_PLUS);
        b.pris = Duration::from_millis(350);
        assert_eq!(b.reste(d), Duration::from_millis(50), "le reste, pas plus");
        b.pris = Duration::from_millis(900);
        assert_eq!(b.reste(d), Duration::ZERO);
        assert_eq!(b.reste(d + Duration::from_secs(6)), AU_PLUS, "une nouvelle période");
    }
    #[test]
    fn par_la_meme_voie() {
        assert_eq!([voie(0), voie(ISMEX_NOTIFY), voie(ISMEX_CALLBACK), voie(ISMEX_SEND), voie(ISMEX_SEND | ISMEX_REPLIED)], [Voie::Pose, Voie::Annonce, Voie::Annonce, Voie::Attendu, Voie::Attendu]);
    }
    #[test]
    fn deja_recus() {
        assert!(a_transmettre(WM_USER) && a_transmettre(0xBFFF));
        assert!(!a_transmettre(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }), "envoyé à tout le monde, donc aussi à l'Explorateur");
    }
    #[test]
    fn bulle_lue() {
        let mut o = vec![0u8; 968];
        let mut mettre = |a: usize, v: &[u8]| o[a..a + v.len()].copy_from_slice(v);
        let u = |t: &str| t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        mettre(0, &SIGNATURE.to_le_bytes());
        mettre(4, &1u32.to_le_bytes());
        mettre(20, &0x10u32.to_le_bytes());
        mettre(296, &u("Un texte"));
        mettre(812, &u("Un titre"));
        mettre(940, &0x14u32.to_le_bytes());
        mettre(960, &77u32.to_le_bytes());
        let d = Demande::lire(&o).unwrap();
        let b = Bulle::de(&o, &d).unwrap();
        assert_eq!((b.titre.as_str(), b.texte.as_str(), b.drapeaux, b.image), ("Un titre", "Un texte", 0x14, 77));
        assert_eq!(Bulle::de(&o[..900], &d), None, "un message trop court");
        assert_eq!(Bulle::lire(&o, &d), None, "l'Explorateur est là : c'est à lui de la montrer");
    }
    #[test]
    fn clics() {
        assert_eq!(messages(Clic::Gauche, 0), [WM_LBUTTONDOWN, WM_LBUTTONUP]);
        assert_eq!(messages(Clic::Droit, 4), [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU]);
        let p = POINT { x: -200, y: 1430 };
        assert_eq!(parametres(9, 0, WM_LBUTTONUP, p), (WPARAM(9), LPARAM(WM_LBUTTONUP as isize)));
        assert_eq!(parametres(9, 4, WM_CONTEXTMENU, p), (WPARAM(0x0596_ff38), LPARAM(0x0009_007b)), "un écran à gauche du principal a des positions négatives");
    }
    #[test]
    fn icones_sans_transparence() {
        // Deux pixels : le premier est un trou du masque, le second est rouge.
        let c = assembler(Some((2, 1, vec![9, 9, 9, 0, 0, 0, 200, 0])), (2, 1, vec![255, 255, 255, 0, 0, 0, 0, 0])).unwrap();
        assert_eq!(c.2, [0, 0, 0, 0, 0, 0, 200, 255]);
        let nb = assembler(None, (1, 2, vec![0, 0, 0, 0, 255, 255, 255, 0])).unwrap();
        assert_eq!(nb, (1, 1, vec![255, 255, 255, 255]));
        let a = assembler(Some((1, 1, vec![100, 200, 255, 128])), (1, 1, vec![0; 4])).unwrap();
        assert_eq!(a.2, [50, 100, 128, 128]);
    }
    #[test]
    fn vraie_icone_de_windows() {
        let i = unsafe { LoadIconW(None, IDI_SHIELD) }.unwrap();
        let (c, px) = pixels(i).unwrap();
        assert!(c >= 16 && px.len() == (c * c * 4) as usize && px.iter().skip(3).step_by(4).any(|a| *a == 255) && px.iter().skip(3).step_by(4).any(|a| *a == 0));
    }
}
