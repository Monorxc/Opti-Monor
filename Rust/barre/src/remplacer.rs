//! Prendre la place de la barre de Windows, et la lui rendre.
//!
//! Ici, l'Explorateur n'est ni arrêté, ni modifié : c'est la première étape, et le repli (la suite est dans `interface`). Sa barre est découpée jusqu'au vide, la méthode déjà éprouvée par les logos de
//! batterie : pour lui elle est toujours là, il n'a rien à remontrer. La place en bas de l'écran reste réservée par lui ; la barre
//! demande seulement ce qui lui manque, par la voie prévue pour ça (SHAppBarMessage). La rendre ne laisse donc rien derrière.
//! Rien ici ne s'exécute tant que « Remplacer la barre de Windows » n'a pas été demandé.
//!
//! Un écran où il n'y a pas la nôtre garde celle de Windows. La fenêtre du plateau (voir `plateau`) est ouverte avant de cacher quoi que
//! ce soit, et retirée une fois tout remis : pour l'application et les logos, elle veut dire « une barre remplace celle de Windows ».
use crate::explorateur::*;
use crate::plateau::Plateau;
use crate::{interface, lieux, noter, secours, M_SECOURS};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ACTIF: AtomicBool = AtomicBool::new(false);
/// La barre tient-elle la place de celle de Windows en ce moment ? Oui jusqu'à ce que celle-ci soit vraiment revenue.
pub fn actif() -> bool {
    ACTIF.load(Ordering::Relaxed)
}

/// Remet les barres de Windows, d'où que l'on soit : la barre, le secours ou « --rendre ». `sauf` : à ne pas toucher.
/// Vrai si elles sont toutes là, avec leur réglage d'avant. Faux aussi quand il n'y en a aucune : l'Explorateur est absent, il faudra revenir.
pub fn remettre(auto_avant: Option<u32>, ms: u64, sauf: &[isize]) -> bool {
    if !permis() {
        return true;
    }
    // La découpe d'abord : c'est elle qui laisse la personne sans barre. Le reste attend une réponse de l'Explorateur.
    let v: Vec<isize> = barres().into_iter().filter(|f| !sauf.contains(f)).collect();
    let entieres = rendre_entieres(&v, ms);
    let etat = auto_avant.is_none_or(mettre_etat);
    entieres && etat && !barres().is_empty()
}
/// Une barre, la nôtre ou une autre, tient la place en ce moment.
pub fn tenue() -> bool {
    crate::plateau::ouvert().is_some()
}

// ------------------------------------------------------------ Tenir la place ------

/// Ce que la barre a à faire après une vérification.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Suite {
    Rien,
    /// L'Explorateur a refait ses barres : la place est à redemander.
    Neuves,
    /// Le secours ne reste pas ouvert : pas de remplacement sans lui.
    Abandon,
}
struct Remplacement {
    chef: HWND,
    crochet: HWINEVENTHOOK,
    connues: Vec<isize>,
    /// Les écrans où il y a la nôtre : ailleurs, celle de Windows reste.
    ecrans: Vec<isize>,
    /// Pour chaque barre, pas plus de cinq fois en dix secondes, sinon c'est un bras de fer avec un autre programme.
    reprises: HashMap<isize, (Instant, u32)>,
    haut: bool,
    libre: bool,
    /// L'Explorateur doit partir aussi.
    seul: bool,
    auto_avant: Option<u32>,
    gardien: Option<secours::Gardien>,
    /// Combien de fois le secours a été rouvert depuis cette heure.
    rouvert: (Option<Instant>, u32),
    plateau: Option<Plateau>,
    /// On la rend, mais l'Explorateur n'a pas encore répondu.
    rend: bool,
}
thread_local! { static ICI: RefCell<Option<Remplacement>> = const { RefCell::new(None) }; }

unsafe extern "system" fn regarder(_: HWINEVENTHOOK, quoi: u32, f: HWND, objet: i32, enfant: i32, _: u32, _: u32) {
    if objet != 0 || enfant != 0 {
        return;
    }
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return };
        let Some(r) = i.as_mut() else { return };
        let n = f.0 as isize;
        if !r.connues.contains(&n) {
            // L'Explorateur relancé fait naître ses barres une à une, parfois longtemps après avoir prévenu.
            if quoi != EVENT_OBJECT_SHOW || !est_une_barre(f) {
                return;
            }
            r.connues.push(n);
        }
        if r.rend || vide(n) || !r.ecrans.contains(&ecran_de(n)) {
            return;
        }
        let la = r.reprises.entry(n).or_insert((Instant::now(), 0));
        if la.0.elapsed() > Duration::from_secs(10) {
            *la = (Instant::now(), 0);
        }
        la.1 += 1;
        if la.1 <= 5 {
            decouper(n, false);
        }
    });
}

impl Remplacement {
    /// Cache les barres de Windows là où il y a la nôtre, remet les autres, et écoute celles qui viennent de naître. Vrai si l'Explorateur a redémarré.
    fn cacher(&mut self) -> bool {
        let v = barres();
        for f in &v {
            let la_notre = self.ecrans.contains(&ecran_de(*f));
            if vide(*f) != la_notre || en_route(*f) {
                decouper(*f, !la_notre);
            }
        }
        let premiere = v.first() != self.connues.first();
        if premiere {
            self.ecouter(v.first().copied());
        }
        self.reprises.retain(|f, _| v.contains(f));
        self.connues = v;
        premiere
    }
    fn ecouter(&mut self, barre: Option<isize>) {
        unsafe {
            if !self.crochet.is_invalid() {
                let _ = UnhookWinEvent(self.crochet);
                self.crochet = HWINEVENTHOOK::default();
            }
            if let Some(f) = barre {
                let mut pid = 0;
                GetWindowThreadProcessId(HWND(f as _), Some(&mut pid));
                // Montrée, déplacée ou changée de taille : l'Explorateur refait alors sa découpe. Celles des autres écrans peuvent avoir leur propre fil.
                self.crochet = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE, None, Some(regarder), pid, 0, WINEVENT_OUTOFCONTEXT);
            }
        }
    }
    /// La nôtre en haut, celle de Windows en bas : la place de celle-ci ne se libère que si elle se cache toute seule.
    /// La même chose quand la nôtre se cache : aucune des deux ne garde de place.
    fn ranger_l_autre(&mut self, haut: bool, libre: bool) {
        // Sans l'Explorateur, il n'y a pas d'autre barre à ranger. Ce qui a été noté lui sera remis à son retour.
        if interface::tenue() {
            (self.haut, self.libre) = (haut, libre);
            return;
        }
        // Pas de réponse : ce sera pour la prochaine minute. Surtout ne rien effacer de ce qui a été noté.
        let Some(bord) = bord_de_windows() else { return };
        (self.haut, self.libre) = (haut, libre);
        // S'il part, sa place s'en va avec lui : son réglage reste celui de la personne, même si tout s'arrête d'un coup.
        let partira = self.seul && interface::va_partir();
        if partira || !libre && bord == if haut { ABE_TOP } else { ABE_BOTTOM } {
            if self.auto_avant.is_some_and(mettre_etat) {
                self.auto_avant = None;
                secours::noter_etat(None);
            }
        } else if let Some(e) = self.auto_avant.or_else(etat) {
            if e & ABS_AUTOHIDE == 0 {
                self.auto_avant = Some(e);
                secours::noter_etat(Some(e));
                mettre_etat(e | ABS_AUTOHIDE);
            }
        }
    }
    /// Le secours est là, ou vient d'être rouvert. Non : il s'arrête sans cesse.
    fn garder(&mut self) -> bool {
        if self.gardien.as_ref().is_some_and(|g| g.vivant()) {
            return true;
        }
        if self.rouvert.0.is_none_or(|d| d.elapsed() > Duration::from_secs(60)) {
            self.rouvert = (Some(Instant::now()), 0);
        }
        self.rouvert.1 += 1;
        self.gardien = None;
        if self.rouvert.1 <= 5 {
            self.gardien = secours::Gardien::ouvrir(self.chef, M_SECOURS, self.seul);
        }
        self.gardien.is_some()
    }
}

/// Prend la place de la barre de Windows. `chef` : la fenêtre de notre première barre ; `ecrans` : ceux où il y en a une à nous.
/// `libre` : elle se cache toute seule, et ne prend donc aucune place.
pub fn prendre(chef: HWND, haut: bool, libre: bool, seul: bool, ecrans: &[isize]) -> bool {
    if actif() {
        return true;
    }
    if !permis() {
        noter("remplacement refusé : ce programme n'est pas sur un bureau où il peut le faire");
        return false;
    }
    // Ce qu'une barre d'avant n'a pas pu remettre reste dû : c'est ce réglage-là qui est celui de la personne.
    let auto_avant = secours::etat_note();
    let mut r = Remplacement { chef, crochet: HWINEVENTHOOK::default(), connues: vec![], ecrans: ecrans.to_vec(), reprises: HashMap::new(), haut, libre, seul, auto_avant, gardien: None, rouvert: (None, 0), plateau: None, rend: false };
    // Le secours d'abord : si la suite se passe mal, il est déjà là.
    if !r.garder() {
        noter("remplacement refusé : le secours n'a pas pu s'ouvrir");
        return false;
    }
    // Puis la fenêtre des icônes, qui dit aussi aux logos et à l'application qui tient la place.
    match Plateau::ouvrir(chef) {
        Ok(p) => r.plateau = Some(p),
        Err(e) => {
            noter(&format!("remplacement refusé : icônes près de l'heure : {e}"));
            if let Some(g) = r.gardien.take() {
                g.congedier();
            }
            return false;
        }
    }
    ACTIF.store(true, Ordering::Relaxed);
    secours::noter_coupe();
    r.cacher();
    r.ranger_l_autre(haut, libre);
    ICI.with(|i| *i.borrow_mut() = Some(r));
    // Une fois la fenêtre rangée : les programmes répondent tout de suite, et il faut pouvoir les entendre.
    crate::plateau::demander_les_icones();
    true
}
/// Rend sa place à la barre de Windows, en l'attendant `ms` au plus. Faux : elle n'est pas encore revenue. Tout reste alors en place,
/// le secours compris, et il faut rappeler.
pub fn rendre(ms: u64) -> bool {
    if !actif() {
        return true;
    }
    let Some((auto, premiere)) = ICI.with(|i| {
        let mut i = i.try_borrow_mut().ok()?;
        let r = i.as_mut()?;
        r.ecouter(None);
        r.connues.clear();
        Some((r.auto_avant, !std::mem::replace(&mut r.rend, true)))
    }) else {
        return false; // déjà en train de le faire, plus haut
    };
    // L'Explorateur d'abord, s'il était parti.
    if !interface::rendre(ms) || !remettre(auto, ms, &[]) {
        if premiere {
            noter("la barre de Windows ne répond pas encore : elle sera rendue dès qu'elle le fera");
        }
        return false;
    }
    let Some(mut r) = ICI.with(|i| i.borrow_mut().take()) else { return false };
    secours::tout_rendu();
    // Des icônes que l'Explorateur n'a pas entendues manqueraient dans la sienne : chaque programme redonne les siennes.
    let sourd = crate::plateau::manques() > 0;
    r.plateau = None;
    ACTIF.store(false, Ordering::Relaxed);
    if sourd {
        crate::plateau::demander_les_icones();
    }
    if let Some(g) = r.gardien.take() {
        g.congedier();
    }
    true
}
/// La barre se ferme sans avoir pu tout rendre : le secours continue, et sait que ce départ est voulu.
pub fn laisser_au_secours() {
    let r = ICI.with(|i| i.borrow_mut().take());
    if let Some(g) = r.as_ref().and_then(|r| r.gardien.as_ref()) {
        g.partir();
    }
}
/// L'Explorateur remet parfois sa barre devant : les programmes parleraient alors à elle seule.
pub fn rester_devant() {
    ICI.with(|i| {
        if let Some(p) = i.try_borrow().ok().as_ref().and_then(|i| i.as_ref()).and_then(|r| r.plateau.as_ref()) {
            p.rester_devant();
        }
    });
}
/// Appelé après un réglage, quand Windows annonce une barre neuve, et chaque minute : la barre de Windows est-elle toujours cachée, le secours toujours là ?
pub fn verifier(haut: bool, libre: bool) -> Suite {
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return Suite::Rien };
        let Some(r) = i.as_mut() else { return Suite::Rien };
        // On la rendait, et la personne a changé d'avis avant la fin.
        r.rend = false;
        if !r.garder() {
            return Suite::Abandon;
        }
        let neuves = r.cacher();
        if (r.haut, r.libre) != (haut, libre) || neuves || r.auto_avant.is_some() != (haut || libre) {
            r.ranger_l_autre(haut, libre);
        }
        if let Some(p) = &r.plateau {
            p.rester_devant();
        }
        if neuves { Suite::Neuves } else { Suite::Rien }
    })
}
/// Les écrans où il y a la nôtre ont changé : celle de Windows revient sur les autres.
pub fn tenir(ecrans: &[isize]) {
    ICI.with(|i| {
        if let Some(r) = i.try_borrow_mut().ok().as_mut().and_then(|i| i.as_mut()).filter(|r| !r.rend) {
            r.ecrans = ecrans.to_vec();
            r.cacher();
        }
    });
}

// ------------------------------------------------------- La place réservée ------

/// La place obtenue au bord de l'écran.
#[derive(Default)]
pub struct Prise {
    pub place: Option<RECT>,
    /// Combien de fois elle a été redemandée sans que Windows la donne.
    refus: u32,
}
/// Demande au bord de l'écran la place qui manque à la barre, celle de Windows gardant la sienne.
pub fn reserver(f: HWND, ecran: RECT, haut: bool, besoin: i32, deja: &mut Prise) {
    if besoin <= 0 || !actif() || ICI.with(|i| i.try_borrow().is_ok_and(|i| i.as_ref().is_some_and(|r| r.rend))) {
        liberer(f, deja);
        return;
    }
    let (n, bord) = (f.0 as isize, if haut { ABE_TOP } else { ABE_BOTTOM });
    if deja.place.is_none() {
        // Une demande restée d'avant ferait refuser celle-ci.
        if !retirer(n) || demander(ABM_NEW, n, bord, RECT::default(), 0).is_none_or(|r| r.oui == 0) {
            return; // refusée ou pas de réponse : redemandée à la prochaine minute
        }
        secours::noter_place(n, true);
        deja.place = Some(RECT::default());
    }
    let voulue = if haut { RECT { bottom: ecran.top + besoin, ..ecran } } else { RECT { top: ecran.bottom - besoin, ..ecran } };
    let Some(r) = demander(ABM_QUERYPOS, n, bord, voulue, 0).filter(|r| r.oui != 0) else { return };
    let mut p = r.place;
    // Ce que Windows a déjà réservé à ce bord compte dans notre place.
    let pris = if haut { p.top - ecran.top } else { ecran.bottom - p.bottom };
    let reste = besoin - pris;
    if reste <= 0 {
        liberer(f, deja);
        return;
    }
    if haut {
        p.bottom = p.top + reste;
    } else {
        p.top = p.bottom - reste;
    }
    if deja.place != Some(p) && demander(ABM_SETPOS, n, bord, p, 0).is_some_and(|r| r.oui != 0) {
        deja.place = Some(p);
    }
}
impl Prise {
    /// Les écrans viennent de changer : ce que Windows a refusé avant ne compte plus.
    pub fn oublier_les_refus(&mut self) {
        self.refus = 0;
    }
}
/// Chaque minute : les fenêtres s'arrêtent-elles bien à la barre ? Sinon, la place est redemandée depuis le début.
pub fn tenir_la_place(f: HWND, moniteur: isize, ecran: RECT, haut: bool, besoin: i32, deja: &mut Prise) {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !actif() || !unsafe { GetMonitorInfoW(HMONITOR(moniteur as _), &mut i) }.as_bool() {
        return;
    }
    if tenue_par_windows(i.rcWork, ecran, haut, besoin) {
        deja.refus = 0;
    } else if deja.refus < 3 {
        // Trois fois de suite pour rien : un autre programme la prend, ne pas faire bouger les fenêtres de la personne sans fin.
        deja.refus += 1;
        liberer(f, deja);
        reserver(f, ecran, haut, besoin, deja);
    }
}
fn tenue_par_windows(travail: RECT, ecran: RECT, haut: bool, besoin: i32) -> bool {
    if haut { travail.top - ecran.top >= besoin - 1 } else { ecran.bottom - travail.bottom >= besoin - 1 }
}
/// Vrai s'il ne reste rien à rendre.
pub fn liberer(f: HWND, deja: &mut Prise) -> bool {
    // Pas entendu : elle reste notée, le secours ou la prochaine ouverture la retirera.
    if deja.place.is_some() && retirer(f.0 as isize) {
        deja.place = None;
        secours::noter_place(f.0 as isize, false);
    }
    deja.place.is_none()
}

/// Le raccourci qui rend la barre, écrit à côté des réglages, dans chaque langue.
pub const RACCOURCIS: [&str; 2] = ["Rendre la barre de Windows.lnk", "Give back the Windows taskbar.lnk"];
pub fn raccourci() -> std::path::PathBuf {
    lieux::donnees().join(RACCOURCIS[crate::langue::anglais() as usize])
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn place_tenue() {
        let e = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
        assert!(tenue_par_windows(RECT { bottom: 1376, ..e }, e, false, 64) && tenue_par_windows(RECT { bottom: 1377, ..e }, e, false, 64));
        assert!(!tenue_par_windows(RECT { bottom: 1392, ..e }, e, false, 64), "seulement celle de la barre de Windows");
        assert!(tenue_par_windows(RECT { top: 64, ..e }, e, true, 64) && !tenue_par_windows(e, e, true, 64));
    }
}
