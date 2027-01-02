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
use crate::{interface, lieux, noter, secours, M_SECOURS, T_GARDE};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ACTIF: AtomicBool = AtomicBool::new(false);
/// Elle est en train de la rendre : celle de Windows revient.
pub fn rend() -> bool {
    ICI.with(|i| i.try_borrow().is_ok_and(|i| i.as_ref().is_some_and(|r| r.rend)))
}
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
    // Ce que la personne a déplacé entre-temps chez l'Explorateur doit rester où elle l'a mis.
    crate::icones::avant(1200);
    // La découpe d'abord : c'est elle qui laisse la personne sans barre. Le reste attend une réponse de l'Explorateur.
    let v: Vec<isize> = barres().into_iter().filter(|f| !sauf.contains(f)).collect();
    let entieres = rendre_entieres(&v, ms);
    let etat = auto_avant.is_none_or(mettre_etat);
    entieres && etat && !barres().is_empty()
}
/// Le secours est là : l'Explorateur peut laisser sa place.
pub fn gardee() -> bool {
    ICI.with(|i| i.try_borrow().is_ok_and(|i| i.as_ref().and_then(|r| r.gardien.as_ref()).is_some_and(|g| g.vivant())))
}
/// Une barre, la nôtre ou une autre, tient la place en ce moment.
pub fn tenue() -> bool {
    crate::plateau::ouvert().is_some()
}

// ------------------------------------------------------------ Tenir la place ------

/// Quand recacher une barre de Windows que l'Explorateur remontre. Jamais d'abandon : si elle revient sans cesse (une touche martelée, un autre
/// programme qui insiste), les reprises s'espacent, et une dernière vérification suit toujours, une fois le calme revenu.
#[derive(Default)]
struct Reprises {
    /// La dernière, et combien d'affilée sans deux secondes de calme.
    derniere: Option<Instant>,
    suite: u32,
    /// Combien depuis le dernier mot dans le journal, et combien où elle pouvait se voir : restée transparente, elle n'a que refait sa découpe.
    total: u32,
    vues: u32,
    /// La vérification prévue.
    minuteur: usize,
}
/// Les premières se font tout de suite, puis tous les dixièmes de seconde, et une fois par seconde au bout d'une vingtaine de secondes.
const TOUT_DE_SUITE: u32 = 20;
const CALME: Duration = Duration::from_secs(2);
impl Reprises {
    /// Combien attendre avant de recacher.
    fn attente(&mut self, la: Instant) -> Duration {
        let depuis = self.derniere.map_or(CALME, |d| la.saturating_duration_since(d));
        if depuis >= CALME {
            self.suite = 0;
        }
        let pause = match self.suite {
            n if n < TOUT_DE_SUITE => 0,
            n if n < TOUT_DE_SUITE + 200 => 100,
            _ => 1000,
        };
        Duration::from_millis(pause).saturating_sub(depuis)
    }
    fn faite(&mut self, la: Instant, vue: bool) {
        self.derniere = Some(la);
        self.suite += 1;
        self.total += 1;
        self.vues += vue as u32;
    }
    /// Le calme est revenu : combien de fois a-t-il fallu recommencer, si c'est beaucoup ? Et combien de fois a-t-elle pu se voir ?
    fn calme(&mut self, la: Instant) -> Option<(u32, u32)> {
        if self.derniere.is_some_and(|d| la.saturating_duration_since(d) < CALME) {
            return None;
        }
        Some((std::mem::take(&mut self.total), std::mem::take(&mut self.vues))).filter(|n| n.0 > TOUT_DE_SUITE)
    }
}
/// Rouvrir le secours quand il s'arrête. Une ouverture ratée (un antivirus qui le retient, un fichier qu'on remplace, Windows qui se ferme)
/// n'est pas un renoncement : elle est retentée. Cinq fois en une minute, c'est trop.
#[derive(Default)]
struct Ouvertures {
    debut: Option<Instant>,
    fois: u32,
    /// Le dernier essai raté.
    ratee: Option<Instant>,
}
const FOIS: u32 = 5;
/// Entre deux essais ratés. Un essai qui a figé la barre tout ce temps en vaut trois.
const ENTRE_ESSAIS: Duration = Duration::from_secs(1);
const TRES_LONG: Duration = Duration::from_secs(3);
impl Ouvertures {
    /// Trop tôt après un essai raté : la barre demande souvent plusieurs fois par seconde, et les cinq essais y passeraient d'un coup.
    fn trop_tot(&self, la: Instant) -> bool {
        self.ratee.is_some_and(|r| la.saturating_duration_since(r) < ENTRE_ESSAIS * 9 / 10)
    }
    /// Peut-on en ouvrir encore un ?
    fn encore(&mut self, la: Instant) -> bool {
        if self.debut.is_none_or(|d| la.saturating_duration_since(d) > Duration::from_secs(60)) {
            (self.debut, self.fois) = (Some(la), 0);
        }
        self.fois += 1;
        self.fois <= FOIS
    }
    fn rater(&mut self, debut: Instant, duree: Duration) {
        self.ratee = Some(debut + duree);
        self.fois += if duree >= TRES_LONG { 2 } else { 0 };
    }
    /// Un essai de plus, si ce n'est ni trop tôt, ni un de trop.
    fn essayer<T>(&mut self, la: Instant, quoi: impl FnOnce() -> Option<T>) -> std::result::Result<T, Garde> {
        if self.trop_tot(la) {
            return Err(Garde::Bientot);
        }
        if !self.encore(la) {
            return Err(Garde::Jamais);
        }
        quoi().ok_or_else(|| {
            self.rater(la, la.elapsed());
            Garde::Bientot
        })
    }
}
/// Ce que `prendre` a obtenu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Accord {
    Pris,
    /// Pas cette fois : redemander dans `REDEMANDER` millisecondes. Ce que la personne a choisi ne change pas.
    Bientot,
    /// Impossible ici, ou raté trop de fois de suite.
    Jamais,
}
impl Accord {
    /// Ce qui s'écrit dans les réglages. Rien : ils restent comme la personne les a laissés. `deja` : la place a déjà été tenue depuis l'ouverture
    /// de la barre. Sinon, c'est peut-être seulement cette ouverture-ci qui va mal.
    pub fn a_garder(self, deja: bool) -> Option<bool> {
        match self {
            Accord::Pris => Some(true),
            Accord::Bientot => None,
            Accord::Jamais => deja.then_some(false),
        }
    }
}
static DEJA: AtomicBool = AtomicBool::new(false);
pub fn deja_tenue() -> bool {
    DEJA.load(Ordering::Relaxed)
}
const PAS_CETTE_FOIS: &str = "La barre n'a pas pu prendre la place de celle de Windows, peut-être à cause d'un antivirus. Ton réglage est gardé : elle réessaiera à sa prochaine ouverture. Pour réessayer maintenant, éteins-le puis rallume-le.";
const SECOURS_TOMBE: &str = "Le programme qui surveille la barre s'arrête sans cesse, peut-être à cause d'un antivirus : la barre de Windows est revenue. Tu peux réessayer.";
/// Pourquoi la barre n'est pas à la place de celle de Windows, jusqu'à ce qu'elle la prenne.
static RAISON: Mutex<Option<&str>> = Mutex::new(None);
pub fn mot() -> Option<&'static str> {
    *RAISON.lock().unwrap_or_else(|e| e.into_inner())
}
/// Elle n'y arrive pas. `deja` : elle y était, et les réglages s'éteignent.
pub fn renoncer(deja: bool) {
    *RAISON.lock().unwrap_or_else(|e| e.into_inner()) = Some(if deja { SECOURS_TOMBE } else { PAS_CETTE_FOIS });
}
/// Elle n'essaie plus d'elle-même : ce sera à sa prochaine ouverture, ou quand la personne le redemandera.
pub fn pas_cette_fois() -> bool {
    mot() == Some(PAS_CETTE_FOIS)
}
/// La personne l'a éteint, ou redemandé. Ce qui a éteint les réglages tout seul reste dit.
pub fn redemander() {
    RAISON.lock().unwrap_or_else(|e| e.into_inner()).take_if(|r| *r == PAS_CETTE_FOIS);
}
pub const REDEMANDER: u32 = ENTRE_ESSAIS.as_millis() as u32;
/// Les essais ratés d'affilée, d'une demande à la suivante : rien d'autre ne reste d'une place qui n'a pas été prise.
#[derive(Default)]
struct Demandes(Ouvertures);
impl Demandes {
    /// `quoi` ouvre tout ce qu'il faut pour prendre la place, le secours d'abord. Réussi, le compte suit le remplacement.
    fn demander<T>(&mut self, la: Instant, quoi: impl FnOnce() -> Option<T>) -> std::result::Result<(T, Ouvertures), Accord> {
        match self.0.essayer(la, quoi) {
            Ok(x) => Ok((x, std::mem::take(&mut self.0))),
            Err(Garde::Jamais) => {
                // La personne pourra le redemander : ce sera un nouveau départ.
                self.0 = Ouvertures::default();
                Err(Accord::Jamais)
            }
            Err(_) => Err(Accord::Bientot),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Garde {
    La,
    /// Pas cette fois : à retenter bientôt.
    Bientot,
    /// Il s'arrête sans cesse, ou ne s'ouvre jamais.
    Jamais,
}
/// Une vérification un peu plus tard, si aucune n'est déjà prévue.
fn revenir_voir(r: &mut Reprises, dans: Duration) {
    if r.minuteur == 0 {
        r.minuteur = unsafe { SetTimer(None, 0, dans.as_millis().clamp(20, 3000) as u32, Some(plus_tard)) };
    }
}
unsafe extern "system" fn plus_tard(_: HWND, _: u32, n: usize, _: u32) {
    let _ = KillTimer(None, n);
    ICI.with(|i| {
        let Ok(mut i) = i.try_borrow_mut() else { return };
        let Some(r) = i.as_mut() else { return };
        if r.reprises.minuteur == n {
            r.reprises.minuteur = 0;
        }
        r.recacher();
    });
}
/// Une autre fenêtre est passée devant, le menu Démarrer peut-être : la barre de Windows est-elle toujours cachée ?
pub fn jeter_un_oeil() {
    ICI.with(|i| {
        if let Some(r) = i.try_borrow_mut().ok().as_mut().and_then(|i| i.as_mut()) {
            r.recacher();
        }
    });
}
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
    /// Le programme qu'il écoute.
    ecoute: u32,
    connues: Vec<isize>,
    /// L'Explorateur est revenu, et sa barre a été cachée avant qu'il l'annonce : la place est quand même à redemander.
    renee: bool,
    /// Les écrans où il y a la nôtre : ailleurs, celle de Windows reste.
    ecrans: Vec<isize>,
    reprises: Reprises,
    haut: bool,
    libre: bool,
    /// L'Explorateur doit partir aussi.
    seul: bool,
    auto_avant: Option<u32>,
    gardien: Option<secours::Gardien>,
    rouvert: Ouvertures,
    plateau: Option<Plateau>,
    /// On la rend, mais l'Explorateur n'a pas encore répondu.
    rend: bool,
}
thread_local! {
    static ICI: RefCell<Option<Remplacement>> = const { RefCell::new(None) };
    static DEMANDES: RefCell<Demandes> = RefCell::default();
}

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
            r.renee |= crate::fenetres::classe(f) == "Shell_TrayWnd";
            r.connues.push(n);
        }
        if r.rend || vide(n) || !r.ecrans.contains(&ecran_de(n)) {
            return;
        }
        r.recacher();
    });
}

/// Une fenêtre vient de naître quelque part. L'Explorateur revient : il n'annonce sa barre qu'une fois prêt, et elle se verrait jusque-là.
/// Il est donc écouté dès maintenant, et elle est cachée dès qu'elle se montre. Rien ne lui est demandé avant.
pub fn naissance(f: HWND) {
    if !actif() || !est_une_barre(f) || !de_windows(f) {
        return;
    }
    ICI.with(|i| {
        if let Some(r) = i.try_borrow_mut().ok().as_mut().and_then(|i| i.as_mut()).filter(|r| !r.rend && !r.connues.contains(&(f.0 as isize))) {
            r.ecouter(Some(f.0 as isize));
            // Cette nouvelle arrive un peu après : elle est peut-être déjà à l'écran.
            if unsafe { IsWindowVisible(f) }.as_bool() {
                r.renee |= crate::fenetres::classe(f) == "Shell_TrayWnd";
                r.connues.push(f.0 as isize);
                r.recacher();
            }
        }
    });
}

impl Remplacement {
    /// Celles qui se remontrent sont cachées de nouveau, sans jamais laisser tomber.
    fn recacher(&mut self) {
        if self.rend {
            return;
        }
        let la = Instant::now();
        let v: Vec<isize> = self.connues.iter().copied().filter(|f| !vide(*f) && !en_route(*f) && unsafe { IsWindow(Some(HWND(*f as _))) }.as_bool() && self.ecrans.contains(&ecran_de(*f))).collect();
        if v.is_empty() {
            if let Some((n, vues)) = self.reprises.calme(la) {
                noter(&format!("l'Explorateur a refait la découpe de sa barre {n} fois de suite : vidée à chaque fois, {}", if vues == 0 { "elle est restée transparente".into() } else { format!("et elle a pu se voir {vues} fois") }));
            } else if self.reprises.total > 0 {
                revenir_voir(&mut self.reprises, CALME);
            }
            return;
        }
        let attente = self.reprises.attente(la);
        if attente.is_zero() {
            let vue = v.iter().any(|f| !transparente(*f));
            v.iter().for_each(|f| decouper(*f, false));
            self.reprises.faite(la, vue);
            revenir_voir(&mut self.reprises, Duration::from_millis(250));
        } else {
            revenir_voir(&mut self.reprises, attente);
        }
    }
    /// Cache les barres de Windows là où il y a la nôtre, remet les autres, et écoute celles qui viennent de naître. Vrai si l'Explorateur a redémarré.
    fn cacher(&mut self) -> bool {
        let v = barres();
        for f in &v {
            let la_notre = self.ecrans.contains(&ecran_de(*f));
            if vide(*f) != la_notre || transparente(*f) != la_notre || en_route(*f) {
                decouper(*f, !la_notre);
            }
        }
        let premiere = v.first() != self.connues.first();
        if premiere {
            self.ecouter(v.first().copied());
        }
        self.connues = v;
        std::mem::take(&mut self.renee) | premiere
    }
    fn ecouter(&mut self, barre: Option<isize>) {
        let pid = barre.map_or(0, |f| interface::programme(HWND(f as _)));
        // Poser de nouveau le même crochet perdrait ce qu'il était en train de dire.
        if pid != 0 && pid == self.ecoute && !self.crochet.is_invalid() {
            return;
        }
        self.ecoute = pid;
        unsafe {
            if !self.crochet.is_invalid() {
                let _ = UnhookWinEvent(self.crochet);
                self.crochet = HWINEVENTHOOK::default();
            }
            if pid != 0 {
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
    /// Le secours est là, ou vient d'être rouvert.
    fn garder(&mut self) -> Garde {
        if self.gardien.as_ref().is_some_and(|g| g.vivant()) {
            return Garde::La;
        }
        self.gardien = None;
        match self.rouvert.essayer(Instant::now(), || secours::Gardien::ouvrir(self.chef, M_SECOURS, self.seul)) {
            Ok(g) => {
                self.gardien = Some(g);
                Garde::La
            }
            Err(g) => g,
        }
    }
}

/// Prend la place de la barre de Windows. `chef` : la fenêtre de notre première barre ; `ecrans` : ceux où il y en a une à nous.
/// `libre` : elle se cache toute seule, et ne prend donc aucune place.
pub fn prendre(chef: HWND, haut: bool, libre: bool, seul: bool, ecrans: &[isize]) -> Accord {
    if actif() {
        return Accord::Pris;
    }
    if !permis() {
        noter("remplacement refusé : ce programme n'est pas sur un bureau où il peut le faire");
        return Accord::Jamais;
    }
    // Ce qu'une barre d'avant n'a pas pu remettre reste dû : c'est ce réglage-là qui est celui de la personne.
    let auto_avant = secours::etat_note();
    // Le secours d'abord : si la suite se passe mal, il est déjà là. Puis la fenêtre des icônes, qui dit aussi aux logos et à l'application qui
    // tient la place.
    let ouvrir = || {
        let gardien = secours::Gardien::ouvrir(chef, M_SECOURS, seul)?;
        match Plateau::ouvrir(chef) {
            Ok(p) => Some((gardien, p)),
            Err(e) => {
                noter(&format!("icônes près de l'heure : {e}"));
                gardien.congedier();
                None
            }
        }
    };
    let ((gardien, plateau), rouvert) = match DEMANDES.with(|d| d.borrow_mut().demander(Instant::now(), ouvrir)) {
        Ok(x) => x,
        Err(p) => {
            if p == Accord::Jamais {
                noter("remplacement refusé : le secours ou les icônes près de l'heure n'ont pas pu s'ouvrir, plusieurs fois de suite");
            }
            return p;
        }
    };
    let mut r = Remplacement { chef, crochet: HWINEVENTHOOK::default(), ecoute: 0, connues: vec![], renee: false, ecrans: ecrans.to_vec(), reprises: Reprises::default(), haut, libre, seul, auto_avant, gardien: Some(gardien), rouvert, plateau: Some(plateau), rend: false };
    // Tant que rien n'a changé : où sont les icônes du bureau.
    crate::icones::avant(1500);
    ACTIF.store(true, Ordering::Relaxed);
    DEJA.store(true, Ordering::Relaxed);
    *RAISON.lock().unwrap_or_else(|e| e.into_inner()) = None;
    secours::noter_coupe();
    r.cacher();
    r.ranger_l_autre(haut, libre);
    ICI.with(|i| *i.borrow_mut() = Some(r));
    // Une fois la fenêtre rangée : les programmes répondent tout de suite, et il faut pouvoir les entendre.
    crate::plateau::demander_les_icones();
    crate::taches::annoncer(crate::fenetres::toutes().into_iter().filter(|f| unsafe { IsWindowVisible(HWND(*f as _)) }.as_bool()));
    Accord::Pris
}
/// Rend sa place à la barre de Windows, en l'attendant `ms` au plus. Faux : elle n'est pas encore revenue. Tout reste alors en place,
/// le secours compris, et il faut rappeler.
pub fn rendre(ms: u64) -> bool {
    if !actif() {
        return true;
    }
    // Avant tout le reste : rien ne doit rester caché, même si l'Explorateur tarde.
    crate::bureaux_ici::tout_remontrer();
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
    crate::presse::oublier();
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
        match r.garder() {
            Garde::La => {}
            Garde::Bientot => _ = unsafe { SetTimer(Some(r.chef), T_GARDE, REDEMANDER, None) },
            Garde::Jamais => return Suite::Abandon,
        }
        let neuves = r.cacher();
        // Il part : ce réglage redevient celui de la personne avant, sinon il l'enregistrerait changé.
        let a_remettre = r.seul && r.auto_avant.is_some() && !interface::tenue() && interface::va_partir();
        if a_remettre || (r.haut, r.libre) != (haut, libre) || neuves || r.auto_avant.is_some() != (haut || libre) {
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
    if besoin <= 0 || !actif() || rend() {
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
        crate::icones::remettre();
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
        crate::icones::remettre();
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
    /// Une touche martelée, ou un programme qui s'obstine : jamais d'abandon, et jamais plus de dix fois par seconde très longtemps.
    #[test]
    fn jamais_d_abandon() {
        let t0 = Instant::now();
        let mut r = Reprises::default();
        let (mut t, mut fois) = (0u64, vec![]);
        while t < 120_000 {
            let la = t0 + Duration::from_millis(t);
            if r.attente(la).is_zero() {
                r.faite(la, t < 20);
                fois.push(t);
            }
            t += 10;
        }
        assert_eq!(fois[..20], (0..20).map(|n| n * 10).collect::<Vec<_>>()[..], "les premières tout de suite");
        assert!(fois.windows(2).all(|p| p[1] - p[0] <= 1000), "elle ne reste jamais plus d'une seconde");
        assert!(fois.iter().filter(|t| **t > 60_000).count() <= 61, "et l'obstination ne coûte presque rien");
        let fin = t0 + Duration::from_millis(*fois.last().unwrap());
        assert_eq!(r.calme(fin), None, "encore trop tôt");
        assert_eq!(r.calme(fin + CALME), Some((fois.len() as u32, 2)), "et seules deux ont pu se voir");
        assert_eq!(r.calme(fin + CALME), None, "dit une seule fois");
        assert!(r.attente(fin + CALME).is_zero(), "après le calme, tout de suite de nouveau");
        r.faite(fin + CALME, true);
        assert_eq!(r.calme(fin + CALME * 3), None, "une fois de temps en temps ne se dit pas");
    }
    /// Le 01/01/2027, à l'extinction du PC : une seule ouverture ratée, et la barre rendait la place pour de bon.
    #[test]
    fn un_secours_qui_ne_s_ouvre_pas_est_retente() {
        let t0 = Instant::now();
        // Un essai dure `duree` millisecondes, et la barre repasse toutes les `ecart` : quand renonce-t-elle ?
        let renonce = |duree: u64, ecart: u64| {
            let (mut o, mut t) = (Ouvertures::default(), 0);
            while t < 120_000 {
                let la = t0 + Duration::from_millis(t);
                if !o.trop_tot(la) {
                    if !o.encore(la) {
                        return Some(t);
                    }
                    o.rater(la, Duration::from_millis(duree));
                    t += duree;
                }
                t += ecart;
            }
            None
        };
        assert_eq!(renonce(10, 1000), Some(5050), "cinq essais, une seconde entre deux");
        assert!(renonce(10, 50).is_some_and(|t| t > 4500), "demandé vingt fois par seconde, il lui faut autant de temps");
        assert_eq!(renonce(6000, 1000), Some(14_000), "chacun fige la barre six secondes : deux suffisent");
        assert_eq!(renonce(10, 20_000), None, "trois par minute : il y a toujours un essai de plus");
    }
    /// À l'ouverture, un antivirus retient le secours une seconde : avant, la barre renonçait au premier essai, l'écrivait dans les réglages, et
    /// « Ouvrir Windows sans l'Explorateur » s'éteignait avec.
    #[test]
    fn un_premier_essai_rate_ne_change_pas_les_reglages() {
        let t0 = Instant::now();
        let a = |s: f64| t0 + Duration::from_secs_f64(s);
        let mut d = Demandes::default();
        let rate = d.demander(a(0.0), || None::<()>).err().unwrap();
        assert_eq!((rate, rate.a_garder(false)), (Accord::Bientot, None), "le choix de la personne reste");
        assert_eq!(d.demander(a(0.1), || -> Option<()> { panic!("trop tôt pour réessayer") }).err(), Some(Accord::Bientot));
        // La fois d'après, il s'ouvre. Le compte suit : un secours qui s'arrête sans cesse finit par se voir.
        let (x, compte) = d.demander(a(1.0), || Some(7)).ok().unwrap();
        assert_eq!((x, compte.fois, Accord::Pris.a_garder(false)), (7, 2, Some(true)));
        assert_eq!(d.0.fois, 0);
        // Jamais : cinq essais, puis la barre de Windows reste.
        let mut d = Demandes::default();
        let v: Vec<Accord> = (0..6).map(|n| d.demander(a(10.0 + n as f64), || None::<()>).err().unwrap()).collect();
        assert_eq!(v, [Accord::Bientot, Accord::Bientot, Accord::Bientot, Accord::Bientot, Accord::Bientot, Accord::Jamais]);
        // Jamais tenue depuis l'ouverture : pour cette fois seulement, et la raison est là. Déjà tenue : c'est écrit.
        assert_eq!([false, true].map(|deja| Accord::Jamais.a_garder(deja)), [None, Some(false)]);
        assert!(mot().is_none() && !pas_cette_fois());
        renoncer(false);
        assert!(pas_cette_fois() && mot() == Some(PAS_CETTE_FOIS));
        redemander();
        assert!(mot().is_none(), "éteint puis rallumé : elle réessaie");
        renoncer(true);
        redemander();
        assert!(!pas_cette_fois() && mot() == Some(SECOURS_TOMBE), "éteint tout seul : la raison reste, et rien n'empêche de redemander");
        *RAISON.lock().unwrap() = None;
        for m in [PAS_CETTE_FOIS, SECOURS_TOMBE] {
            assert!(include_str!("anglais.tsv").lines().any(|l| l.split_once('\t').is_some_and(|x| x.0 == m)), "{m}");
        }
        // Redemandé par la personne : un nouveau départ.
        assert!(d.demander(a(17.0), || Some(())).is_ok());
    }
    #[test]
    fn place_tenue() {
        let e = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
        assert!(tenue_par_windows(RECT { bottom: 1376, ..e }, e, false, 64) && tenue_par_windows(RECT { bottom: 1377, ..e }, e, false, 64));
        assert!(!tenue_par_windows(RECT { bottom: 1392, ..e }, e, false, 64), "seulement celle de la barre de Windows");
        assert!(tenue_par_windows(RECT { top: 64, ..e }, e, true, 64) && !tenue_par_windows(e, e, true, 64));
    }
}
